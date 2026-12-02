//! Extension nodes in recipes (P2.03a): `ext-invert` installed on a server and loaded at its
//! next start, its node in the catalogue with its extension and its backends; the live view
//! through MJPEG, plain and through a recipe with the node, its image inverted; then a batch
//! with it.
//!
//! On the GPU (P2.03c, `--gpu`): the server's node runs there, and a recipe of a resize on the
//! GPU, the node, and another resize runs on the server's own registry, its frames staying on
//! the GPU between them: one copy up, one down, and the CPU's result exactly.
//!
//! Run it with `cargo run --release -p tetera-api --example ext-nodes`; `-- --smoke` runs it
//! on a tiny sensor, without the GPU, and `-- --gpu` on the GPU, which needs
//! `--features cuda`. Open `http://<address>/api/v1/preview/mjpeg` and the same with
//! `?recipe=inverted_view` in a browser while it waits, to see both.

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tetera_api::extensions::PACKAGES;
use tetera_api::instrument::{Instrument, ObjectivesConfig, SensorSize, SimulatorConfig};
use tetera_api::media::MJPEG;
use tetera_api::server::{Options, Roots, build_from};
use tetera_ext::Writer;

#[allow(
    dead_code,
    reason = "the example takes what it needs of the loader's library builder"
)]
#[path = "../../tetera-ext/src/tests/libraries.rs"]
mod libraries;

type Fallible<T> = Result<T, Box<dyn std::error::Error>>;

fn main() -> Fallible<()> {
    let smoke = std::env::args().any(|a| a == "--smoke");
    let gpu = std::env::args().any(|a| a == "--gpu");
    let simulator = SimulatorConfig {
        gpu: gpu || !smoke,
        sensor: if smoke {
            SensorSize::Tiny
        } else {
            SensorSize::Auto
        },
        ..SimulatorConfig::default()
    };
    let instrument = Arc::new(Instrument::new(&simulator, &ObjectivesConfig::default())?);
    let root = std::env::temp_dir().join(format!("tetera-ext-nodes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let runtime = tokio::runtime::Runtime::new()?;
    let result = run(&runtime, &instrument, &root, smoke, gpu);
    let _ = std::fs::remove_dir_all(&root);
    result
}

fn run(
    runtime: &tokio::runtime::Runtime,
    instrument: &Arc<Instrument>,
    root: &Path,
    smoke: bool,
    gpu: bool,
) -> Fallible<()> {
    let server = Server::start(runtime, instrument, root)?;
    let (status, done) = upload(server.addr, &package()?)?;
    println!("Installed {} {}: {status}", done["id"], done["version"]);
    server.stop(runtime)?;

    let server = Server::start(runtime, instrument, root)?;
    let addr = server.addr;
    println!(
        "Started again on {addr}: the plan {}",
        get(addr, "/extensions/plan")?
    );
    let catalogue = get(addr, "/pipeline/catalogue")?;
    let node = catalogue
        .as_array()
        .and_then(|a| a.iter().find(|d| d["id"] == "samples.invert"))
        .ok_or("samples.invert isn't in the catalogue")?;
    println!(
        "  in the catalogue: samples.invert, from {} {}, on {}",
        node["extension"]["id"], node["extension"]["version"], node["backends"]
    );

    // Live: the preview's image through a recipe with the node.
    let view = json!({
        "name": "inverted_view",
        "summary": "The live view, inverted.",
        "inputs": { "image": { "kind": "image", "channels": 3, "sample": "u8" } },
        "nodes": [{ "id": "invert", "node": "samples.invert", "inputs": { "image": "image" } }],
        "outputs": { "image": "invert.image" }
    });
    invoke(addr, "/pipeline/save_recipe", json!({ "recipe": view }))?;
    invoke(addr, "/camera/start_streaming", json!({}))?;
    let plain = mean(&mjpeg_frame(
        addr,
        &format!("{MJPEG}?width=320&height=240"),
    )?)?;
    let inverted = mean(&mjpeg_frame(
        addr,
        &format!("{MJPEG}?width=320&height=240&recipe=inverted_view"),
    )?)?;
    println!(
        "  the live view's mean: {plain:.1} plain, {inverted:.1} through `inverted_view` (their sum {:.1})",
        plain + inverted
    );
    if !smoke {
        println!(
            "  see both at http://{addr}{MJPEG} and http://{addr}{MJPEG}?recipe=inverted_view, for 10 s"
        );
        std::thread::sleep(Duration::from_secs(10));
    }
    invoke(addr, "/camera/stop_streaming", json!({}))?;
    if (plain + inverted - 255.0).abs() > 15.0 {
        return Err(format!("the view wasn't inverted: {plain} and {inverted}").into());
    }
    if gpu {
        on_the_gpu(instrument)?;
    }

    // A batch: a capture, demosaicked, shown in 8 bits, inverted.
    invoke(addr, "/datasets/create_project", json!({ "name": "nodes" }))?;
    invoke(addr, "/camera/start_streaming", json!({}))?;
    let captured = invoke(
        addr,
        "/capture/capture",
        json!({ "project": "nodes", "name": "one", "kind": { "kind": "single" } }),
    )?;
    let job = wait_job(addr, captured["id"].as_str().unwrap_or_default())?;
    invoke(addr, "/camera/stop_streaming", json!({}))?;
    let dataset = job["result"]["dataset"]["id"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    let batch = json!({
        "name": "inverted",
        "inputs": { "raw": { "kind": "raw" } },
        "nodes": [
            { "id": "rgb", "node": "tetera.demosaic", "inputs": { "raw": "raw" } },
            { "id": "show", "node": "tetera.display",
              "params": { "levels": [{ "black": 0, "white": 4095 }] }, "inputs": { "image": "rgb.image" } },
            { "id": "invert", "node": "samples.invert", "inputs": { "image": "show.image" } }
        ],
        "outputs": { "shown": "invert.image" }
    });
    invoke(addr, "/pipeline/save_recipe", json!({ "recipe": batch }))?;
    let started = invoke(
        addr,
        "/pipeline/run",
        json!({ "dataset": dataset, "recipe": "inverted" }),
    )?;
    let job = wait_job(addr, started["id"].as_str().unwrap_or_default())?;
    println!(
        "  a batch of `inverted` on the capture: {}, {} frame(s), kept as {}",
        job["state"], job["result"]["frames"], job["result"]["results"][0]["dataset"]["id"]
    );
    if job["state"] != "succeeded" {
        return Err(format!("the batch failed: {job}").into());
    }
    server.stop(runtime)
}

/// Between two resizes on the GPU, the node, on the server's registry: its frames stay on the
/// GPU, and its result is the CPU's.
fn on_the_gpu(instrument: &Instrument) -> Fallible<()> {
    use tetera_compute::{BackendKind, Compute};
    use tetera_pipeline::{Context, Plan, Recipe, Value as Port};
    let gpu = &instrument.previews;
    if gpu.kind() != BackendKind::Cuda {
        return Err(format!("--gpu, without a GPU: {}", gpu.why()).into());
    }
    let recipe = Recipe::from_json(
        &json!({
            "name": "between",
            "inputs": { "image": { "kind": "image", "channels": 1, "sample": "u16" } },
            "nodes": [
                { "id": "before", "node": "tetera.resize", "params": { "width": 640, "height": 480 }, "inputs": { "image": "image" } },
                { "id": "invert", "node": "samples.invert", "params": { "maximum": 4095 }, "inputs": { "image": "before.image" } },
                { "id": "after", "node": "tetera.resize", "params": { "width": 320, "height": 240 }, "inputs": { "image": "invert.image" } }
            ],
            "outputs": { "image": "after.image" }
        })
        .to_string(),
    )?;
    let (width, height) = (1280_u32, 960_u32);
    let samples = (0..width * height).map(|i| (i % 4_096) as u16).collect();
    let image = Port::U16(tetera_imaging::Image::new(width, height, 1, samples)?);
    let inputs = || BTreeMap::from([("image".to_owned(), image.clone())]);
    let registry = instrument.registry();
    let mut on_gpu = Plan::new(&recipe, &registry)?;
    let got = on_gpu.run(&Context { compute: gpu }, inputs())?;
    let cpu = Compute::cpu_only()?;
    let mut on_cpu = Plan::new(&recipe, &registry)?;
    let expected = on_cpu.run(&Context { compute: &cpu }, inputs())?;
    let copies = on_gpu.copies();
    println!(
        "  on the GPU, `tetera.resize`, `samples.invert` and `tetera.resize`: {} copy up, {} down, {} bytes; {} the CPU's",
        copies.uploads,
        copies.downloads,
        copies.bytes,
        if got == expected {
            "the same as"
        } else {
            "not"
        }
    );
    if got != expected || (copies.uploads, copies.downloads) != (1, 1) {
        return Err("the node on the GPU wasn't the CPU's, or copied to the host".into());
    }
    Ok(())
}

/// `ext-invert`'s package, built by cargo the first time.
fn package() -> Fallible<Vec<u8>> {
    let manifest = std::fs::read_to_string(
        libraries::workspace().join("extensions/samples/rust/ext-invert/manifest.toml"),
    )?;
    let library = std::fs::read(libraries::library("ext-invert"))?;
    let mut writer = Writer::new();
    writer
        .file("manifest.toml", manifest.as_bytes())?
        .file("lib/libext_invert.so", &library)?;
    Ok(writer.finish()?)
}

/// A server on `root`'s roots, on a loopback port the system picks.
struct Server {
    addr: SocketAddr,
    stop: tokio::sync::oneshot::Sender<()>,
    serving: tokio::task::JoinHandle<tetera_core::Result<()>>,
}

impl Server {
    fn start(
        runtime: &tokio::runtime::Runtime,
        instrument: &Arc<Instrument>,
        root: &Path,
    ) -> Fallible<Self> {
        let service = build_from(
            instrument.clone(),
            Roots::make(root.join("data"), root.join("scratch"))?,
            Options::default(),
        )?;
        let listener = runtime.block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))?;
        let addr = listener.local_addr()?;
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        let serving = runtime.spawn(service.serve(listener, async {
            let _ = stopped.await;
        }));
        Ok(Self {
            addr,
            stop,
            serving,
        })
    }

    fn stop(self, runtime: &tokio::runtime::Runtime) -> Fallible<()> {
        let _ = self.stop.send(());
        runtime.block_on(self.serving)??;
        Ok(())
    }
}

/// The first JPEG of the MJPEG stream at `path`.
fn mjpeg_frame(addr: SocketAddr, path: &str) -> Fallible<Vec<u8>> {
    let mut s = std::net::TcpStream::connect(addr)?;
    s.set_read_timeout(Some(Duration::from_secs(30)))?;
    write!(s, "GET {path} HTTP/1.1\r\nHost: {addr}\r\n\r\n")?;
    let mut got = Vec::new();
    let mut buffer = [0_u8; 1 << 16];
    loop {
        let n = match s.read(&mut buffer) {
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(format!("{path}: {e}").into()),
        };
        if n == 0 {
            return Err(format!("{path}: the stream ended before a frame").into());
        }
        got.extend_from_slice(&buffer[..n]);
        let text = String::from_utf8_lossy(&got);
        if let Some(at) = text.find("Content-Length: ")
            && let Some(end) = text[at..].find("\r\n\r\n")
        {
            let length: usize = text[at + 16..at + end].trim().parse()?;
            let start = at + end + 4;
            if got.len() >= start + length {
                return Ok(got[start..start + length].to_vec());
            }
        }
    }
}

/// A JPEG's mean sample.
fn mean(jpeg: &[u8]) -> Fallible<f64> {
    let image = tetera_imaging::jpeg::decode_rgb(jpeg)?;
    Ok(image.data().iter().map(|&v| f64::from(v)).sum::<f64>() / image.data().len() as f64)
}

/// `POST /extensions/packages`: the status and the answer.
fn upload(addr: SocketAddr, package: &[u8]) -> Fallible<(u16, Value)> {
    let head = format!(
        "POST {PACKAGES} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        package.len()
    );
    exchange(addr, &[head.as_bytes(), package].concat())
}

fn get(addr: SocketAddr, path: &str) -> Fallible<Value> {
    let head = format!("GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
    Ok(exchange(addr, head.as_bytes())?.1)
}

/// Invokes `path` with `body`, waiting for it to end: its output.
fn invoke(addr: SocketAddr, path: &str, body: Value) -> Fallible<Value> {
    let body = body.to_string();
    let head = format!(
        "POST {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let (_, started) = exchange(addr, head.as_bytes())?;
    let href = started["href"]
        .as_str()
        .unwrap_or_default()
        .replace(&format!("http://{addr}"), "");
    loop {
        let now = get(addr, &href)?;
        match now["status"].as_str() {
            Some("pending" | "running") => std::thread::sleep(Duration::from_millis(10)),
            Some("completed") => return Ok(now["output"].clone()),
            _ => return Err(format!("{path}: {now}").into()),
        }
    }
}

/// Job `id`, once it has ended, within two minutes.
fn wait_job(addr: SocketAddr, id: &str) -> Fallible<Value> {
    for _ in 0..12_000 {
        let job = invoke(addr, "/jobs/get", json!({ "id": id }))?;
        if matches!(
            job["state"].as_str(),
            Some("succeeded" | "failed" | "cancelled")
        ) {
            return Ok(job);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Err(format!("job {id} never ended").into())
}

/// Sends `request`: the answer's status and JSON.
fn exchange(addr: SocketAddr, request: &[u8]) -> Fallible<(u16, Value)> {
    let mut s = std::net::TcpStream::connect(addr)?;
    s.write_all(request)?;
    let mut answer = Vec::new();
    s.read_to_end(&mut answer)?;
    let end = answer
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map_or(answer.len(), |at| at + 4);
    let head = String::from_utf8_lossy(&answer[..end]);
    let status = head
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    Ok((
        status,
        serde_json::from_slice(&answer[end..]).unwrap_or(Value::Null),
    ))
}
