//! Tetera's own steps, a Rust extension's and a Python extension's in one recipe (P2.05):
//! `ext-invert` and `ext-py-threshold` are installed on a server; the live view is read through
//! a recipe with both; then a batch runs both on a capture. Last, the time that a frame takes
//! to cross to Python and back, apart from the node's own work, at 1920 × 1280 and at the full
//! frame.
//!
//! Run it with `cargo run --release -p tetera-api --example mixed-recipe`; it needs uv. While
//! it waits, both views can be seen in a browser. `-- --smoke` takes a tiny sensor on the CPU,
//! and runs only with `TETERA_PYTHON=1`.

use serde_json::json;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tetera_api::instrument::{Instrument, ObjectivesConfig, SensorSize, SimulatorConfig};
use tetera_api::media::MJPEG;
use tetera_ext::{Data, Extensions, Writer};

#[allow(dead_code, reason = "each example takes what it needs of the helpers")]
#[path = "http/mod.rs"]
mod http;
use http::{Fallible, Server, get, invoke, mean, mjpeg_frame, mjpeg_rate, upload, wait_job};

#[allow(
    dead_code,
    reason = "the example takes what it needs of the loader's library builder"
)]
#[path = "../../tetera-ext/src/tests/libraries.rs"]
mod libraries;

fn main() -> Fallible<()> {
    let smoke = std::env::args().any(|a| a == "--smoke");
    if smoke && !std::env::var("TETERA_PYTHON").is_ok_and(|v| v == "1") {
        println!("Python skipped: set TETERA_PYTHON=1 to run it");
        return Ok(());
    }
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
    let root = std::env::temp_dir().join(format!("tetera-mixed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let runtime = tokio::runtime::Runtime::new()?;
    let result = run(&runtime, &instrument, &root, smoke)
        .and_then(|()| crossing(&root.join("data/extensions"), smoke));
    let _ = std::fs::remove_dir_all(&root);
    result
}

/// The packages of `ext-invert` and `ext-py-threshold`.
fn packages() -> Fallible<[Vec<u8>; 2]> {
    let samples = libraries::workspace().join("extensions/samples");
    let rust = samples.join("rust/ext-invert");
    let mut invert = Writer::new();
    invert
        .file("manifest.toml", &std::fs::read(rust.join("manifest.toml"))?)?
        .file(
            "lib/libext_invert.so",
            &std::fs::read(libraries::library("ext-invert"))?,
        )?;
    let python = samples.join("python/ext-py-threshold");
    let mut threshold = Writer::new();
    for name in ["manifest.toml", "pyproject.toml", "uv.lock", "threshold.py"] {
        threshold.file(name, &std::fs::read(python.join(name))?)?;
    }
    Ok([invert.finish()?, threshold.finish()?])
}

fn run(
    runtime: &tokio::runtime::Runtime,
    instrument: &Arc<Instrument>,
    root: &Path,
    smoke: bool,
) -> Fallible<()> {
    let server = Server::start(runtime, instrument, root)?;
    for package in packages()? {
        let (status, done) = upload(server.addr, &package)?;
        println!("Installed {} {}: {status}", done["id"], done["version"]);
    }
    server.stop(runtime)?;

    let server = Server::start(runtime, instrument, root)?;
    let addr = server.addr;
    let catalogue = get(addr, "/pipeline/catalogue")?;
    for id in ["samples.invert", "samples.threshold"] {
        let node = catalogue
            .as_array()
            .and_then(|a| a.iter().find(|d| d["id"] == id))
            .ok_or_else(|| format!("{id} isn't in the catalogue"))?;
        println!("In the catalogue: {id}, from {}", node["extension"]["id"]);
    }

    // Live: the view, which Tetera's own steps make, inverted in Rust, its bright part kept in
    // Python, and inverted back.
    let live = json!({
        "name": "mixed_view",
        "summary": "The dark part of the live view, the rest white.",
        "inputs": { "image": { "kind": "image", "channels": 3, "sample": "u8" } },
        "nodes": [
            { "id": "invert", "node": "samples.invert", "inputs": { "image": "image" } },
            { "id": "keep", "node": "samples.threshold", "params": { "level": 100 }, "inputs": { "image": "invert.image" } },
            { "id": "back", "node": "samples.invert", "inputs": { "image": "keep.image" } }
        ],
        "outputs": { "image": "back.image" }
    });
    invoke(addr, "/pipeline/save_recipe", json!({ "recipe": live }))?;
    let bad = live.to_string().replace("\"level\":100", "\"level\":999");
    let bad: serde_json::Value = serde_json::from_str(&bad)?;
    match invoke(addr, "/pipeline/save_recipe", json!({ "recipe": bad })) {
        Ok(_) => return Err("a level of 999 was saved".into()),
        Err(why) if why.to_string().contains("between 0 and 255") => {
            println!("A recipe with a level of 999: refused when it is saved");
        }
        Err(why) => return Err(why),
    }
    invoke(addr, "/camera/start_streaming", json!({}))?;
    let plain = mean(&mjpeg_frame(
        addr,
        &format!("{MJPEG}?width=320&height=240"),
    )?)?;
    let mixed = mean(&mjpeg_frame(
        addr,
        &format!("{MJPEG}?width=320&height=240&recipe=mixed_view"),
    )?)?;
    println!("The live view's mean: {plain:.1} plain, {mixed:.1} through `mixed_view`");
    if !smoke {
        println!(
            "  see both at http://{addr}{MJPEG} and http://{addr}{MJPEG}?recipe=mixed_view, for 10 s"
        );
        for (name, recipe) in [("plain", ""), ("mixed", "&recipe=mixed_view")] {
            let view = format!("{MJPEG}?width=1920&height=1280{recipe}");
            let rate = mjpeg_rate(addr, &view, Duration::from_secs(5))?;
            println!("perf: live.{name} {rate:.2} fps");
        }
        println!("  the camera's mode: {}", get(addr, "/camera/mode")?);
    }
    invoke(addr, "/camera/stop_streaming", json!({}))?;
    // What was bright is white now, and nothing is darker than it was.
    if mixed < plain - 1.0 {
        return Err(format!("the view got darker: {plain} and {mixed}").into());
    }

    // A batch: a capture, demosaicked, shown in 8 bits, then the same two extensions.
    invoke(addr, "/datasets/create_project", json!({ "name": "mixed" }))?;
    invoke(addr, "/camera/start_streaming", json!({}))?;
    let captured = invoke(
        addr,
        "/capture/capture",
        json!({ "project": "mixed", "name": "one", "kind": { "kind": "single" } }),
    )?;
    let job = wait_job(addr, captured["id"].as_str().unwrap_or_default())?;
    invoke(addr, "/camera/stop_streaming", json!({}))?;
    let dataset = job["result"]["dataset"]["id"].clone();
    let batch = json!({
        "name": "mixed_batch",
        "inputs": { "raw": { "kind": "raw" } },
        "nodes": [
            { "id": "rgb", "node": "tetera.demosaic", "inputs": { "raw": "raw" } },
            { "id": "show", "node": "tetera.display",
              "params": { "levels": [{ "black": 0, "white": 4095 }] }, "inputs": { "image": "rgb.image" } },
            { "id": "invert", "node": "samples.invert", "inputs": { "image": "show.image" } },
            { "id": "keep", "node": "samples.threshold", "inputs": { "image": "invert.image" } }
        ],
        "outputs": { "kept": "keep.image" }
    });
    invoke(addr, "/pipeline/save_recipe", json!({ "recipe": batch }))?;
    let started = invoke(
        addr,
        "/pipeline/run",
        json!({ "dataset": dataset, "recipe": "mixed_batch" }),
    )?;
    let job = wait_job(addr, started["id"].as_str().unwrap_or_default())?;
    println!(
        "A batch of `mixed_batch` on a capture: {}, {} frame(s)",
        job["state"], job["result"]["frames"]
    );
    if job["state"] != "succeeded" {
        return Err(format!("the batch failed: {job}").into());
    }
    server.stop(runtime)
}

/// The time a grey frame takes to cross to Python and back, apart from the node's own work.
fn crossing(extensions: &Path, smoke: bool) -> Fallible<()> {
    let mut extensions = Extensions::open(extensions)?;
    extensions.load();
    let worker = extensions.python().first().ok_or("no Python extension")?;
    println!("To Python and back, the middle of 15 frames:");
    let sizes = if smoke {
        vec![("smoke", 64, 48)]
    } else {
        vec![("1920x1280", 1920, 1280), ("full", 5472, 3648)]
    };
    for (name, width, height) in sizes {
        let frame = [Data::U8 {
            width,
            height,
            channels: 1,
            samples: (0..width * height).map(|i| i as u8).collect(),
        }];
        let mut times = Vec::new();
        for _ in 0..16 {
            worker.run("samples.threshold", json!({}), &frame)?;
            let cost = worker.state().cost.ok_or("no time was kept")?;
            let ms = |d: Duration| d.as_secs_f64() * 1e3;
            times.push((ms(cost.crossing()), ms(cost.work)));
        }
        // The first makes the memory.
        times.remove(0);
        times.sort_by(|a, b| a.0.total_cmp(&b.0));
        let (crossing, work) = times[times.len() / 2];
        println!("  {width} × {height}: {crossing:.2} ms, and {work:.2} ms of the node's own work");
        println!("perf: python.crossing.{name} {crossing:.3} ms");
    }
    Ok(())
}
