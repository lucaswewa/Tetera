//! What the examples that stitch a scan share (P3.02e, P3.03a): the virtual instrument at 10×,
//! a server with `ext-stitch` installed, or other extensions of the workspace's (P3.03b), the
//! calibration, a snake over the section, and its stitch.

use super::http::{Fallible, Server, get, invoke, put, upload, wait_job};
use super::libraries;
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tetera_api::instrument::{Instrument, ObjectivesConfig, SensorSize, SimulatorConfig};
use tetera_ext::Writer;
use tetera_hal::Stage;
use tetera_hal::camera::Camera;
use tetera_hal::objective::ObjectiveMount;
use tetera_workflows::scan::Pattern;

/// The virtual instrument, at 10×: the MIChrome 20's sensor on the GPU, or 912 × 608 on the
/// CPU; for a smoke run, 912 × 608 on the CPU.
pub fn instrument(smoke: bool) -> Fallible<Arc<Instrument>> {
    let simulator = SimulatorConfig {
        gpu: !smoke,
        sensor: if smoke {
            SensorSize::Small
        } else {
            SensorSize::Auto
        },
        ..SimulatorConfig::default()
    };
    let instrument = Arc::new(Instrument::new(&simulator, &ObjectivesConfig::default())?);
    instrument.objectives.fit(Some("10x"))?;
    Ok(instrument)
}

/// A server on `root`, `ext-stitch` installed and loaded: installed, then loaded at the next
/// start, as any extension is.
pub fn serve(
    runtime: &tokio::runtime::Runtime,
    instrument: &Arc<Instrument>,
    root: &std::path::Path,
) -> Fallible<Server> {
    serve_with(runtime, instrument, root, &["ext-stitch"])
}

/// The same, with each of `extensions`, crates of the workspace's, installed and loaded.
pub fn serve_with(
    runtime: &tokio::runtime::Runtime,
    instrument: &Arc<Instrument>,
    root: &std::path::Path,
    extensions: &[&str],
) -> Fallible<Server> {
    let server = Server::start(runtime, instrument, root)?;
    for name in extensions {
        let (status, done) = upload(server.addr, &package(name)?)?;
        println!("Installed {} {}: {status}", done["id"], done["version"]);
    }
    server.stop(runtime)?;
    let server = Server::start(runtime, instrument, root)?;
    let compute = instrument.compute().clone();
    let truths = instrument.truths();
    println!(
        "The virtual instrument: the camera on the {} ({} × {}), at 10×; the stage's backlash {} µm, and each move off by σ {} µm.",
        compute.backend,
        compute.sensor[0],
        compute.sensor[1],
        truths.truths.stage_backlash_um,
        truths.truths.stage_move_um
    );
    Ok(server)
}

/// 10× calibrated: the dark at the scan's exposure, the flat on the blank slide, the pixel's
/// size and the camera's angle on the section in focus, the colour on the chart; then the
/// section back.
pub fn calibrate(addr: std::net::SocketAddr, smoke: bool) -> Fallible<()> {
    put(addr, "/camera/exposure", json!(5.0))?;
    invoke(addr, "/camera/start_streaming", json!({}))?;
    let frames = if smoke { 2 } else { 16 };
    print!("\nCalibrating 10×:");
    job(addr, "/calibration/dark", json!({ "frames": frames }))?;
    print!(" the dark,");
    invoke(addr, "/simulation/unload", json!({}))?;
    job(addr, "/calibration/flat", json!({ "frames": frames }))?;
    print!(" the flat,");
    invoke(addr, "/simulation/load", json!({ "seed": 7 }))?;
    if !smoke {
        job(
            addr,
            "/autofocus/autofocus",
            json!({ "measure": "brenner" }),
        )?;
    }
    job(addr, "/calibration/pixel_size", json!({}))?;
    let measured = &get(addr, "/calibration/current")?["geometry"];
    print!(
        " the pixel ({:.5} µm) and the angle ({:.3}°),",
        measured["pixel_um"].as_f64().unwrap_or(f64::NAN),
        measured["angle_deg"].as_f64().unwrap_or(f64::NAN)
    );
    let chart = json!({ "kind": "colour_chart" });
    invoke(addr, "/simulation/load_target", chart)?;
    let measured = if smoke { json!(40.0) } else { Value::Null };
    job(
        addr,
        "/calibration/colour",
        json!({ "measured_um": measured }),
    )?;
    println!(" the colour.");
    invoke(addr, "/simulation/load", json!({ "seed": 7 }))?;
    Ok(())
}

/// A snake over the section, at 10 % overlap, into project `Example`: 5 × 5 tiles, focused at
/// the first; 2 × 2 where the stage is, unfocused, for a smoke run. Its dataset's id.
pub fn scan(addr: std::net::SocketAddr, instrument: &Instrument, smoke: bool) -> Fallible<String> {
    invoke(
        addr,
        "/datasets/create_project",
        json!({ "name": "Example" }),
    )?;
    let here = instrument.stage.reading()?.position;
    let (cx, cy) = if smoke {
        (here.x.um(), here.y.um())
    } else {
        (8_000.0, 6_000.0)
    };
    let n = if smoke { 2.0 } else { 5.0 };
    let mode = instrument.camera.capabilities().modes[0].clone();
    let pixel = instrument.sensor_pixel_um() / 10.0;
    let field = [mode.width, mode.height].map(|v| f64::from(v) * pixel);
    let [w, h] = field.map(|f| f + (n - 1.0) * 0.9 * f);
    let pattern = Pattern::Snake {
        x0: cx - w / 2.0,
        y0: cy - h / 2.0,
        x1: cx + w / 2.0,
        y1: cy + h / 2.0,
        overlap: 0.1,
    };
    let mut scan = json!({ "project": "Example", "name": "a snake", "pattern": pattern });
    if !smoke {
        scan["autofocus"] = json!({ "at": "first" });
    }
    let began = Instant::now();
    let scanned = job(addr, "/scan/scan", scan)?;
    let dataset = scanned["dataset"]["id"]
        .as_str()
        .ok_or("the scan made no dataset")?
        .to_owned();
    println!(
        "\nScanned {n} × {n} tiles of {:.0} × {:.0} µm in {:.1} s.",
        field[0],
        field[1],
        began.elapsed().as_secs_f64()
    );
    Ok(dataset)
}

/// Dataset `dataset` stitched by the workflow `stitch.mosaic`: its result, with the mosaic's ID.
pub fn stitch(addr: std::net::SocketAddr, dataset: &str) -> Fallible<Value> {
    workflow(addr, "stitch.mosaic", json!({ "dataset": dataset }))
}

/// Workflow `id` run with `parameters`, to its end: its result.
pub fn workflow(addr: std::net::SocketAddr, id: &str, parameters: Value) -> Fallible<Value> {
    let asked = json!({ "workflow": id, "parameters": parameters });
    let run = invoke(addr, "/workflows/run", asked)?;
    let ended = wait_long(addr, run["id"].as_str().ok_or("not a job")?)?;
    if ended["state"] != "succeeded" {
        return Err(format!("{id} ended {ended}").into());
    }
    Ok(ended["result"]["result"].clone())
}

/// Runs the action at `path` as a job, to its end: its result.
pub fn job(addr: std::net::SocketAddr, path: &str, body: Value) -> Fallible<Value> {
    let started = invoke(addr, path, body)?;
    let id = started["id"].as_str().ok_or("not a job")?;
    let ended = wait_job(addr, id)?;
    if ended["state"] != "succeeded" {
        return Err(format!("{path}: {ended}").into());
    }
    Ok(ended["result"].clone())
}

/// The package of `name`, a first-party extension's crate: its manifest, and its library, built
/// by cargo the first time.
fn package(name: &str) -> Fallible<Vec<u8>> {
    let crate_dir = libraries::workspace().join("extensions/rust").join(name);
    let library = std::fs::read(libraries::library(name))?;
    let mut writer = Writer::new();
    writer
        .file(
            "manifest.toml",
            &std::fs::read(crate_dir.join("manifest.toml"))?,
        )?
        .file(&format!("lib/lib{}.so", name.replace('-', "_")), &library)?;
    Ok(writer.finish()?)
}

/// Waits for job `id` to end, for up to 10 minutes: a stitch takes longer than most jobs, and
/// longer the larger its scan.
fn wait_long(addr: std::net::SocketAddr, id: &str) -> Fallible<Value> {
    let until = Instant::now() + Duration::from_secs(600);
    while Instant::now() < until {
        let job = invoke(addr, "/jobs/get", json!({ "id": id }))?;
        if matches!(
            job["state"].as_str(),
            Some("succeeded" | "failed" | "cancelled")
        ) {
            return Ok(job);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Err(format!("job {id} didn't end in 10 minutes").into())
}
