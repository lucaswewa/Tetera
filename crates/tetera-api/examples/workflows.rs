//! Workflows over HTTP (P2.06a″): `ext-spiral-scan` installed on a server and loaded at its next
//! start; its workflow in the catalogue; bad parameters refused; a run as a job, its progress
//! followed, into a dataset; then a run cancelled half-way, its frames kept. What it asks is
//! shown as `curl` would ask it.
//!
//! The dataset's frames are written behind the run (P3.04a): each `add` took a fraction of a
//! frame's write, which the store is timed at here. Each frame is named for its point on the
//! spiral, and the dataset keeps the spiral as its plan.
//!
//! With `--python` (P2.06b′), the same again with `ext-py-spiral-scan`, written in Python. That
//! needs uv, and the network the first time.
//!
//! Run it with `cargo run --release -p tetera-api --example workflows`; `-- --smoke` runs it on
//! a tiny sensor, with fewer frames, and runs Python too with `TETERA_PYTHON=1`.

use serde_json::{Value, json};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tetera_api::instrument::{Instrument, ObjectivesConfig, SensorSize, SimulatorConfig};
use tetera_ext::Writer;
use tetera_store::{DatasetSpec, Samples, Store};

#[allow(
    dead_code,
    reason = "the example takes what it needs of the loader's library builder"
)]
#[path = "../../tetera-ext/src/tests/libraries.rs"]
mod libraries;

#[allow(
    dead_code,
    reason = "the example takes what it needs of what the examples share"
)]
#[path = "http/mod.rs"]
mod http;
use http::{Fallible, Server, get, invoke, upload, wait_job};

/// A sample: its workflow, and its package.
type Sample = (&'static str, fn() -> Fallible<Vec<u8>>);

const RUST: Sample = ("samples.spiral_scan", package);
const PYTHON: Sample = ("samples.py_spiral_scan", python_package);

fn main() -> Fallible<()> {
    let asked = |option| std::env::args().any(|a| a == option);
    let smoke = asked("--smoke");
    let with_python = std::env::var("TETERA_PYTHON").is_ok_and(|v| v == "1");
    let python = asked("--python") || smoke && with_python;
    let simulator = SimulatorConfig {
        gpu: !smoke,
        sensor: if smoke {
            SensorSize::Tiny
        } else {
            SensorSize::Auto
        },
        ..SimulatorConfig::default()
    };
    let instrument = Arc::new(Instrument::new(&simulator, &ObjectivesConfig::default())?);
    let root = std::env::temp_dir().join(format!("tetera-workflows-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let runtime = tokio::runtime::Runtime::new()?;
    let frames = if smoke { 6 } else { 25 };
    let mut result = run(&runtime, &instrument, &root.join("rust"), RUST, frames);
    if result.is_ok() && python {
        println!("In Python:");
        result = run(&runtime, &instrument, &root.join("python"), PYTHON, frames);
    }
    let _ = std::fs::remove_dir_all(&root);
    result?;
    if smoke {
        println!("smoke: ok");
    }
    Ok(())
}

fn run(
    runtime: &tokio::runtime::Runtime,
    instrument: &Arc<Instrument>,
    root: &Path,
    (workflow, package): Sample,
    frames: u64,
) -> Fallible<()> {
    let body = |name: &str, frames: u64| body(workflow, name, frames);
    let start = |addr, name: &str, frames| start(addr, body(name, frames));
    let server = Server::start(runtime, instrument, root)?;
    let (status, done) = upload(server.addr, &package()?)?;
    println!("Installed {} {}: {status}", done["id"], done["version"]);
    server.stop(runtime)?;

    let server = Server::start(runtime, instrument, root)?;
    let addr = server.addr;
    println!("Started again on {addr}.");
    for workflow in get(addr, "/workflows/catalogue")?
        .as_array()
        .ok_or("no catalogue")?
    {
        println!(
            "  in the catalogue: {}, from {} {}: {}",
            workflow["id"],
            workflow["extension"]["id"],
            workflow["extension"]["version"],
            workflow["summary"]
        );
    }
    invoke(
        addr,
        "/datasets/create_project",
        json!({ "name": "spirals" }),
    )?;

    let refused = start(addr, "nothing", 0)
        .err()
        .ok_or("0 frames were taken")?;
    println!("  0 frames: refused, {}", why(&refused.to_string())?);

    println!(
        "A spiral of {frames} frames, as\n  curl -X POST http://{addr}/workflows/run -H 'Content-Type: application/json' \\\n    -d '{}'",
        body("a spiral", frames)
    );
    let id = start(addr, "a spiral", frames)?;
    let job = follow(addr, &id)?;
    if job["state"] != "succeeded" {
        return Err(format!("the spiral didn't succeed: {job}").into());
    }
    let dataset = &job["result"]["datasets"][0];
    println!(
        "  {}: dataset {}, {} frames, in {:.1} s",
        job["state"],
        dataset["id"],
        dataset["frames"],
        job["result"]["seconds"].as_f64().unwrap_or_default()
    );
    if dataset["frames"] != frames {
        return Err(format!("{frames} frames were asked for: {dataset}").into());
    }
    let got = invoke(addr, "/datasets/get", json!({ "id": dataset["id"] }))?;
    let metadata = &got["metadata"];
    let each = json!({ "id": dataset["id"], "count": 1000 });
    let each = invoke(addr, "/datasets/frames", each)?;
    let each = each.as_array().ok_or("no frames")?;
    let names: Vec<&Value> = each.iter().map(|f| &f["name"]).collect();
    let plan = &metadata["spec"]["instrument"]["plan"];
    println!(
        "  its frames named {}, {} … {}; its plan a {} {:.2} µm apart",
        names[0],
        names[1],
        names[names.len() - 1],
        plan["kind"],
        plan["spacing_um"].as_f64().unwrap_or(f64::NAN)
    );
    if names.len() as u64 != frames || plan["frames"] != frames {
        return Err(format!("names and a plan for {frames} frames: {metadata}").into());
    }
    let adds = &job["result"]["result"]["add_ms"];
    let (median, longest) = (adds["median"].as_f64(), adds["longest"].as_f64());
    let (median, longest) = median.zip(longest).ok_or("no times")?;
    let write = write_ms(&root.join("timing"), &metadata["spec"])?;
    println!(
        "  written behind the run: an add took {median:.2} ms, at most {longest:.2}; the store writes such a frame in {write:.1} ms"
    );
    if median > write / 2.0 {
        return Err(format!("an add took {median} ms, against {write} ms for a write").into());
    }

    println!("The same, cancelled half-way:");
    let id = start(addr, "half a spiral", frames)?;
    let half = format!("frame {} of {frames}", frames / 2);
    wait(addr, &id, |job| job["message"] == half.as_str())?;
    let told = Instant::now();
    invoke(addr, "/jobs/cancel", json!({ "id": id }))?;
    let job = wait(addr, &id, |job| job["log"] != json!([]))?;
    let after = told.elapsed();
    println!(
        "  its frames kept {} ms after, those queued written first: {}",
        after.as_millis(),
        job["log"][0]["text"]
    );
    let job = wait_job(addr, &id)?;
    println!(
        "  {}, {} ms after, the camera put back",
        job["state"],
        told.elapsed().as_millis()
    );
    // Heard within a second, then the frames still queued written: one, and two waiting.
    let most = Duration::from_secs(1) + Duration::from_secs_f64(3.0 * write / 1e3);
    if job["state"] != "cancelled" || after > most {
        return Err(format!("the cancel took {after:?}, against {most:?}: {job}").into());
    }
    server.stop(runtime)
}

/// How long the store takes to write a frame as `spec`'s are, of noise, as a camera's: ms, the
/// median of five.
fn write_ms(root: &Path, spec: &Value) -> Fallible<f64> {
    let mut spec: DatasetSpec = serde_json::from_value(spec.clone())?;
    spec.frames = 5;
    let store = Store::open(root)?;
    store.create_project("timing")?;
    let mut writer = store.create_dataset("timing", spec.clone())?;
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    let mut times = Vec::new();
    for _ in 0..spec.frames {
        let noise = (0..spec.width as usize * spec.height as usize)
            .map(|_| {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                1_000 + (state % 256) as u16
            })
            .collect();
        let began = Instant::now();
        writer.append_samples(Samples::U16(noise), tetera_core::FrameMeta::default())?;
        times.push(began.elapsed().as_secs_f64() * 1e3);
    }
    times.sort_by(f64::total_cmp);
    Ok(times[times.len() / 2])
}

/// The request for a spiral of `frames` frames.
fn body(workflow: &str, name: &str, frames: u64) -> Value {
    json!({
        "workflow": workflow,
        "parameters": { "project": "spirals", "name": name, "frames": frames }
    })
}

/// Starts a spiral: its job's ID.
fn start(addr: SocketAddr, body: Value) -> Fallible<String> {
    let job = invoke(addr, "/workflows/run", body)?;
    Ok(job["id"].as_str().ok_or("no job")?.to_owned())
}

/// Why a run was refused, from the invocation that `refused` says.
fn why(refused: &str) -> Fallible<String> {
    let json = refused.split_once(": ").ok_or("no invocation")?.1;
    let invocation: Value = serde_json::from_str(json)?;
    Ok(invocation["error"]["detail"].to_string())
}

/// Job `id`, once it is as `is` says, within a minute.
fn wait(addr: SocketAddr, id: &str, is: impl Fn(&Value) -> bool) -> Fallible<Value> {
    let until = Instant::now() + Duration::from_secs(60);
    while Instant::now() < until {
        let job = invoke(addr, "/jobs/get", json!({ "id": id }))?;
        if is(&job) {
            return Ok(job);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Err(format!("job {id} isn't as it should be").into())
}

/// Job `id`, once it has ended, each tenth of its progress said.
fn follow(addr: SocketAddr, id: &str) -> Fallible<Value> {
    let mut said = -1;
    loop {
        let job = invoke(addr, "/jobs/get", json!({ "id": id }))?;
        let tenth = (job["progress"].as_f64().unwrap_or_default() * 10.0) as i64;
        if tenth > said && job["state"] == "running" {
            said = tenth;
            println!("  {:>3} %, {}", tenth * 10, job["message"]);
        }
        if job["state"] != "running" && job["state"] != "queued" {
            return Ok(job);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// `ext-py-spiral-scan`'s package.
fn python_package() -> Fallible<Vec<u8>> {
    let sample = libraries::workspace().join("extensions/samples/python/ext-py-spiral-scan");
    let mut writer = Writer::new();
    for name in [
        "manifest.toml",
        "pyproject.toml",
        "uv.lock",
        "spiral_scan.py",
    ] {
        writer.file(name, &std::fs::read(sample.join(name))?)?;
    }
    Ok(writer.finish()?)
}

/// `ext-spiral-scan`'s package, built by cargo the first time.
fn package() -> Fallible<Vec<u8>> {
    let manifest = std::fs::read_to_string(
        libraries::workspace().join("extensions/samples/rust/ext-spiral-scan/manifest.toml"),
    )?;
    let library = std::fs::read(libraries::library("ext-spiral-scan"))?;
    let mut writer = Writer::new();
    writer
        .file("manifest.toml", manifest.as_bytes())?
        .file("lib/libext_spiral_scan.so", &library)?;
    Ok(writer.finish()?)
}
