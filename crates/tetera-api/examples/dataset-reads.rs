//! Workflows that read datasets (P3.02a): a workflow reads a saved scan while the microscope is
//! busy with something else.
//!
//! 1. A test extension, `ext-fixture-reader`, is installed on a server and loaded at its next
//!    start. Its manifest doesn't ask for the `instrument` permission.
//! 2. A 5 × 5 snake scan is taken, through the `scan` Thing.
//! 3. A long capture starts: a hardware job, which holds the microscope.
//! 4. While it runs, the extension's workflow `fixture.reads` reads the scan: every frame, and
//!    where the stage was for each. It runs as a compute job, so it doesn't wait for the
//!    capture. It keeps a table of the positions with the scan.
//! 5. With `--python` (P3.02a′), a Python workflow, `fixture.py_reads`, does the same while the
//!    capture still runs. Its code is in `examples/python/reader.py`.
//!
//! Run it with `cargo run --release -p tetera-api --example dataset-reads`; `-- --smoke` takes a
//! small sensor and a shorter capture, and runs the Python workflow only with `TETERA_PYTHON=1`.

use serde_json::{Value, json};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tetera_api::instrument::{Instrument, ObjectivesConfig, SensorSize, SimulatorConfig};
use tetera_ext::Writer;
use tetera_hal::Stage;
use tetera_hal::camera::Camera;
use tetera_hal::objective::ObjectiveMount;
use tetera_workflows::scan::Pattern;

#[allow(
    dead_code,
    reason = "the example takes what it needs of the loader's library builder"
)]
#[path = "../../tetera-ext/src/tests/libraries.rs"]
mod libraries;

#[allow(dead_code, reason = "each example takes what it needs of the helpers")]
#[path = "http/mod.rs"]
mod http;
use http::{Fallible, Server, invoke, upload, wait_job};

/// The reader's manifest: no permissions, and the extension API 1.1, whose calls it uses.
const MANIFEST: &str = r#"id = "org.example.reader"
name = "Reader"
publisher = "Example"
version = "0.1.0"
license = "MIT"
description = "A workflow that reads saved datasets."
extension-api = "^1.1"
kind = "rust"

[provides]
workflows = ["fixture.reads"]

[rust]
library = "lib/libext_fixture_reader.so"
"#;

fn main() -> Fallible<()> {
    let asked = |option| std::env::args().any(|a| a == option);
    let smoke = asked("--smoke");
    let with_python = std::env::var("TETERA_PYTHON").is_ok_and(|v| v == "1");
    let python = asked("--python") || smoke && with_python;
    let simulator = SimulatorConfig {
        gpu: false,
        sensor: if smoke {
            SensorSize::Small
        } else {
            SensorSize::Auto
        },
        ..SimulatorConfig::default()
    };
    let instrument = Arc::new(Instrument::new(&simulator, &ObjectivesConfig::default())?);
    instrument.objectives.fit(Some("10x"))?;
    let root = std::env::temp_dir().join(format!("tetera-dataset-reads-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let runtime = tokio::runtime::Runtime::new()?;
    let result = run(&runtime, &instrument, &root, smoke, python);
    let _ = std::fs::remove_dir_all(&root);
    result?;
    if smoke {
        println!("\nsmoke: ok");
    }
    Ok(())
}

fn run(
    runtime: &tokio::runtime::Runtime,
    instrument: &Arc<Instrument>,
    root: &std::path::Path,
    smoke: bool,
    python: bool,
) -> Fallible<()> {
    // Installed, then loaded at the next start, as any extension is.
    let server = Server::start(runtime, instrument, root)?;
    let mut packages = vec![package()?];
    if python {
        packages.push(python_package()?);
    }
    for package in &packages {
        let (status, done) = upload(server.addr, package)?;
        println!("Installed {} {}: {status}", done["id"], done["version"]);
    }
    server.stop(runtime)?;
    let server = Server::start(runtime, instrument, root)?;
    let addr = server.addr;
    invoke(
        addr,
        "/datasets/create_project",
        json!({ "name": "Example" }),
    )?;
    invoke(addr, "/camera/start_streaming", json!({}))?;

    // A 5 × 5 snake, its tiles overlapping by a tenth, around where the stage is.
    let here = instrument.stage.reading()?.position;
    let mode = instrument.camera.capabilities().modes[0].clone();
    let pixel = instrument.sensor_pixel_um() / 10.0;
    let (fw, fh) = (
        f64::from(mode.width) * pixel,
        f64::from(mode.height) * pixel,
    );
    let n = 5.0;
    let (w, h) = (fw + (n - 1.0) * 0.9 * fw, fh + (n - 1.0) * 0.9 * fh);
    let pattern = Pattern::Snake {
        x0: here.x.um() - w / 2.0,
        y0: here.y.um() - h / 2.0,
        x1: here.x.um() + w / 2.0,
        y1: here.y.um() + h / 2.0,
        overlap: 0.1,
    };
    let scan = json!({ "project": "Example", "name": "a snake", "pattern": pattern });
    let job = invoke(addr, "/scan/scan", scan)?;
    let scanned = wait_job(addr, id(&job)?)?;
    if scanned["state"] != "succeeded" {
        return Err(format!("the scan ended {scanned}").into());
    }
    let dataset = scanned["result"]["dataset"]["id"]
        .as_str()
        .ok_or("the scan made no dataset")?
        .to_owned();
    let tiles = scanned["result"]["tiles"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    println!(
        "\nA 5 × 5 snake: dataset {dataset}, {} frames.",
        tiles.len()
    );

    // A long capture holds the microscope.
    let count = if smoke { 200 } else { 600 };
    let series = json!({ "kind": "series", "count": count, "interval_ms": 50.0 });
    let capture = json!({ "project": "Example", "name": "a series", "kind": series });
    let capture = id(&invoke(addr, "/capture/capture", capture)?)?.to_owned();
    until_running(addr, &capture)?;
    println!("A capture of {count} frames, 50 ms apart, runs: job {capture}.");

    // The reader runs beside it. What it read is checked against where the scan says each
    // tile was.
    let reads = json!({ "does": "reads", "dataset": dataset, "table": true });
    let result = read_beside(addr, "fixture.reads", reads, &capture)?;
    let about = &result["about"];
    println!(
        "It read {} frames of {} × {}, {} in {} bits, taken with the {} objective.",
        about["frames"],
        about["width"],
        about["height"],
        about["bayer"].as_str().unwrap_or("grey"),
        about["bits"],
        about["objective"].as_str().unwrap_or("unknown")
    );
    against_the_scan(&result["positions"], &tiles, smoke)?;
    let mut tables = vec!["positions"];

    // The Python reader, the same in Python, while the capture still runs.
    if python {
        let reads = json!({ "dataset": dataset, "table": true });
        let result = read_beside(addr, "fixture.py_reads", reads, &capture)?;
        println!(
            "In Python, it read {} frames, {}, taken with the {} objective.",
            result["frames"],
            result["bayer"].as_str().unwrap_or("grey"),
            result["objective"].as_str().unwrap_or("unknown")
        );
        against_the_scan(&result["positions"], &tiles, smoke)?;
        tables.push("positions, from Python");
    }
    let listed = invoke(addr, "/datasets/artifacts", json!({ "id": dataset }))?;
    let names: Vec<&str> = listed
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|i| i["info"]["name"].as_str())
                .collect()
        })
        .unwrap_or_default();
    println!("\nThe scan's artifacts now: {names:?}.");
    if names != tables {
        return Err("the tables of positions weren't kept with the scan".into());
    }

    // The capture is cancelled, as nothing more needs it.
    invoke(addr, "/jobs/cancel", json!({ "id": capture }))?;
    let ended = wait_job(addr, &capture)?;
    println!("\nThe capture, cancelled: {}.", ended["state"]);
    server.stop(runtime)?;
    instrument.unload()?;
    Ok(())
}

/// A job's ID, as an action gives it.
fn id(job: &Value) -> Fallible<&str> {
    Ok(job["id"]
        .as_str()
        .ok_or_else(|| format!("not a job: {job}"))?)
}

fn number(value: &Value) -> f64 {
    value.as_f64().unwrap_or(f64::NAN)
}

/// Runs `workflow` with `params` while job `capture` runs: its result, once it has succeeded
/// while the capture still ran.
fn read_beside(
    addr: std::net::SocketAddr,
    workflow: &str,
    params: Value,
    capture: &str,
) -> Fallible<Value> {
    let began = Instant::now();
    let asked = json!({ "workflow": workflow, "parameters": params });
    let reader = id(&invoke(addr, "/workflows/run", asked)?)?.to_owned();
    let read = wait_job(addr, &reader)?;
    let took = began.elapsed().as_secs_f64();
    let capturing = invoke(addr, "/jobs/get", json!({ "id": capture }))?;
    println!(
        "\n`{workflow}`, a {} job, {} in {took:.2} s, while the capture was {} ({:.0} % done).",
        read["kind"].as_str().unwrap_or("?"),
        read["state"].as_str().unwrap_or("?"),
        capturing["state"].as_str().unwrap_or("?"),
        capturing["progress"].as_f64().unwrap_or(0.0) * 100.0
    );
    if read["state"] != "succeeded" {
        return Err(format!("`{workflow}` ended {read}").into());
    }
    if capturing["state"] != "running" {
        return Err(format!("`{workflow}` didn't end while the capture ran").into());
    }
    Ok(read["result"]["result"].clone())
}

/// Prints `positions`, the first 3 in a smoke run, and checks each against where the scan
/// recorded its tile.
fn against_the_scan(positions: &Value, tiles: &[Value], smoke: bool) -> Fallible<()> {
    let positions = positions.as_array().cloned().unwrap_or_default();
    if positions.len() != tiles.len() {
        return Err(format!("{} positions for {} tiles", positions.len(), tiles.len()).into());
    }
    let mut worst: f64 = 0.0;
    println!("\n  frame       x µm       y µm");
    for (k, (at, tile)) in positions.iter().zip(tiles).enumerate() {
        let (x, y) = (number(&at[0]), number(&at[1]));
        let recorded = &tile["recorded"];
        worst = worst
            .max((x - number(&recorded["x"])).abs())
            .max((y - number(&recorded["y"])).abs());
        if !smoke || k < 3 {
            println!("  {k:>5} {x:>10.1} {y:>10.1}");
        }
    }
    println!("Each within {worst:.4} µm of the position the scan recorded for its tile.");
    if worst > 0.001 {
        return Err("the positions read aren't the scan's".into());
    }
    Ok(())
}

/// Waits until job `id` runs, within a minute.
fn until_running(addr: std::net::SocketAddr, id: &str) -> Fallible<()> {
    let until = Instant::now() + Duration::from_secs(60);
    while Instant::now() < until {
        let job = invoke(addr, "/jobs/get", json!({ "id": id }))?;
        match job["state"].as_str() {
            Some("running") => return Ok(()),
            Some("queued") => std::thread::sleep(Duration::from_millis(10)),
            _ => return Err(format!("job {id} ended before it ran: {job}").into()),
        }
    }
    Err(format!("job {id} never ran").into())
}

/// The Python reader's package: its manifest and code, with `ext-py-spiral-scan`'s
/// `pyproject.toml` and `uv.lock`, as it too needs only NumPy.
fn python_package() -> Fallible<Vec<u8>> {
    let sample = libraries::workspace().join("extensions/samples/python/ext-py-spiral-scan");
    let mut writer = Writer::new();
    writer
        .file("manifest.toml", include_bytes!("python/manifest.toml"))?
        .file("reader.py", include_bytes!("python/reader.py"))?;
    for name in ["pyproject.toml", "uv.lock"] {
        writer.file(name, &std::fs::read(sample.join(name))?)?;
    }
    Ok(writer.finish()?)
}

/// `ext-fixture-reader`'s package, its library built by cargo the first time.
fn package() -> Fallible<Vec<u8>> {
    let library = std::fs::read(libraries::library("ext-fixture-reader"))?;
    let mut writer = Writer::new();
    writer
        .file("manifest.toml", MANIFEST.as_bytes())?
        .file("lib/libext_fixture_reader.so", &library)?;
    Ok(writer.finish()?)
}
