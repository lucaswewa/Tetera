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

use serde_json::json;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tetera_api::instrument::{Instrument, ObjectivesConfig, SensorSize, SimulatorConfig};
use tetera_api::media::MJPEG;
use tetera_ext::Writer;

#[allow(
    dead_code,
    reason = "the example takes what it needs of the loader's library builder"
)]
#[path = "../../tetera-ext/src/tests/libraries.rs"]
mod libraries;

#[allow(dead_code, reason = "each example takes what it needs of the helpers")]
#[path = "http/mod.rs"]
mod http;
use http::{Fallible, Server, get, invoke, mean, mjpeg_frame, upload, wait_job};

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
