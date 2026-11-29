//! Batches (P1.19a and P1.19b) on the virtual instrument at 10×, over HTTP through the
//! `pipeline` Thing: a 5 × 5 scan's dataset run through a recipe saved from
//! `recipes/denoise-and-colour.json`, its dark taken away, demosaicked, denoised by the
//! bilateral filter, white-balanced and colour-corrected, as compute jobs:
//!
//! - **the calibration first,** the master darks and the colour on the chart, so that the
//!   scan's dataset names a set with a dark and a CCM for the batch to take;
//! - **the recipe saved** through the Thing, its bilateral filter a little stronger;
//! - **whole frames, then tiles of 1,024,** each kept as a result beside the scan, the tiled
//!   one checked against the whole, sample for sample;
//! - **then again, reused:** the same recipe and inputs find the result there; and the scan's
//!   results, as the Thing lists them;
//! - **the result exported** through the `datasets` Thing (P1.19c), as an OME-TIFF of every
//!   frame and its first as a TIFF and a PNG, each downloaded and read back: into
//!   `target/batch/`, `result.ome.tif` for Fiji.
//!
//! It prints the provenance, and writes the first result frame as a JPEG to `target/batch/`.
//!
//! Run it with `cargo run --release -p tetera-api --features cuda --example batch`; `-- --smoke`
//! does the same, smaller, with a small sensor on the CPU.

use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tetera_api::instrument::{
    Instrument, ObjectivesConfig, SensorSize, SimulatorConfig, TargetKind,
};
use tetera_api::server::{Roots, build};
use tetera_hal::Stage;
use tetera_hal::camera::{Camera, CameraConfig};
use tetera_hal::objective::ObjectiveMount;
use tetera_imaging::correct::DarkLibrary;
use tetera_sim::light::CHANNEL;
use tetera_store::Samples;
use tetera_store::calibration::Measurement;
use tetera_workflows::calibrate::{
    CalibrationRig, Chart, ColourRequest, DarkRequest, colour, master_dark,
};
use tetera_workflows::scan::{AutofocusAt, Pattern, ScanControl, ScanRequest, ScanRig, scan};

const RECIPE: &str = include_str!("../../tetera-pipeline/recipes/denoise-and-colour.json");

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let smoke = std::env::args().any(|a| a == "--smoke");
    let simulator = SimulatorConfig {
        gpu: !smoke,
        // The smoke's on the CPU: the smallest sensor the colour chart's patches fit.
        sensor: if smoke {
            SensorSize::Small
        } else {
            SensorSize::Auto
        },
        ..SimulatorConfig::default()
    };
    let instrument = Arc::new(Instrument::new(&simulator, &ObjectivesConfig::default())?);
    instrument.objectives.fit(Some("10x"))?;
    let root = std::env::temp_dir().join(format!("tetera-batch-{}", std::process::id()));
    let service = build(
        instrument.clone(),
        Roots::make(root.join("data"), root.join("scratch"))?,
    )?;
    let store = service.store().clone();
    store.create_project("Example")?;
    let compute = instrument.compute().clone();
    println!(
        "The virtual instrument: the camera on the {} ({} × {}), at 10×.",
        compute.backend, compute.sensor[0], compute.sensor[1]
    );
    let calibration = instrument
        .calibration()
        .ok_or("the server attaches the calibration sets")?
        .clone();

    // The calibration: the darks at the live view's exposure, then the colour on the chart.
    instrument.camera.configure(&CameraConfig {
        exposure: Duration::from_millis(5),
        ..instrument.camera.config()
    })?;
    let rig = CalibrationRig {
        camera: instrument.camera.as_ref(),
        stage: instrument.stage.as_ref(),
        light: instrument.light.as_ref(),
        channel: CHANNEL,
        bus: &instrument.bus,
        live: None,
        objective: instrument.objectives.fitted(),
        sensor_pixel_um: instrument.sensor_pixel_um(),
    };
    let mut quiet = |_: f64, _: &str| Ok(());
    let darks = master_dark(
        &rig,
        &DarkRequest {
            frames: Some(if smoke { 2 } else { 8 }),
            configurations: None,
        },
        &mut quiet,
    )?;
    let library = DarkLibrary::new(darks.darks.clone());
    let reports = darks
        .reports
        .iter()
        .map(|r| serde_json::to_value(r).unwrap_or_default());
    calibration.record(
        "10x",
        Measurement::Darks(darks.darks.clone().into_iter().zip(reports).collect()),
    )?;
    let here = instrument.stage.reading()?.position;
    let truths = instrument.truths();
    instrument.load_target(TargetKind::ColourChart, None)?;
    let chart = colour(
        &rig,
        &ColourRequest {
            chart: Chart {
                columns: truths.chart.columns,
                rows: truths.chart.rows,
                pitch_um: truths.chart.pitch_um,
                references: truths.chart.patches.clone(),
            },
            measured_um: if smoke { Some(20.0) } else { None },
        },
        &library,
        None,
        &mut quiet,
    )?;
    let set = calibration.record(
        "10x",
        Measurement::Colour {
            white_balance: chart.white_balance,
            ccm: chart.ccm,
            error: chart.ccm_error.mean,
            report: serde_json::json!({}),
        },
    )?;
    println!(
        "Calibrated 10× to version {}: {} master darks, {:.1} s; white balance ({:.3}, 1, {:.3}) and the CCM, ΔE00 {:.2}, {:.1} s.",
        set.version,
        darks.darks.len(),
        darks.seconds,
        chart.white_balance[0],
        chart.white_balance[2],
        chart.ccm_error.mean,
        chart.seconds
    );

    // The scan, on H&E: its dataset names the set.
    instrument.load(simulator.sample.unwrap_or_default())?;
    instrument.stage.move_to(here, None)?;
    instrument.stage.wait(Duration::from_secs(30))?;
    let scan_rig = ScanRig {
        camera: instrument.camera.as_ref(),
        stage: instrument.stage.as_ref(),
        bus: &instrument.bus,
        store: &store,
        live: None,
        objective: instrument.objectives.fitted(),
        sensor_pixel_um: instrument.sensor_pixel_um(),
        pixel_size_um: None,
        instrument: instrument.describe(),
    };
    let n = if smoke { 2.0 } else { 5.0 };
    let pixel = instrument.sensor_pixel_um() / 10.0;
    let (fw, fh) = (
        f64::from(compute.sensor[0]) * pixel,
        f64::from(compute.sensor[1]) * pixel,
    );
    let (cx, cy) = if smoke {
        (here.x.um(), here.y.um())
    } else {
        (8_000.0, 6_000.0)
    };
    let (w, h) = (fw + (n - 1.0) * 0.9 * fw, fh + (n - 1.0) * 0.9 * fh);
    let scanned = scan(
        &scan_rig,
        &ScanRequest {
            project: "Example".into(),
            name: "a scan".into(),
            pattern: Pattern::Snake {
                x0: cx - w / 2.0,
                y0: cy - h / 2.0,
                x1: cx + w / 2.0,
                y1: cy + h / 2.0,
                overlap: 0.1,
            },
            autofocus: AutofocusAt::Never,
            settle_ms: None,
            exposure_ms: None,
            write_mb_s: None,
        },
        &ScanControl::default(),
        &mut quiet,
    )?;
    let dataset = scanned.dataset.id.clone();
    println!(
        "\nThe scan: {} tiles of {} × {} in {:.1} s, dataset {dataset}.",
        scanned.tiles.len(),
        compute.sensor[0],
        compute.sensor[1],
        scanned.seconds
    );

    // The batch over HTTP, through the `pipeline` Thing: a recipe saved, then run on the
    // scan's dataset as compute jobs: whole frames, then tiles, then again.
    let runtime = tokio::runtime::Runtime::new()?;
    let listener = runtime.block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))?;
    let addr = listener.local_addr()?;
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let serving = runtime.spawn(service.serve(listener, async {
        let _ = stopped.await;
    }));
    let mut recipe: Value = serde_json::from_str(RECIPE)?;
    recipe["name"] = json!("denoise and colour, smoother");
    recipe["nodes"][2]["params"]["sigma_range"] = json!(160);
    let name = recipe["name"].clone();
    let saved = invoke(addr, "/pipeline/save_recipe", json!({ "recipe": recipe }))?;
    let recipes = get(addr, "/pipeline/recipes")?;
    println!(
        "\nThrough the `pipeline` Thing at {addr}: recipe `{}` saved, beside {} of Tetera's own.",
        saved["name"].as_str().unwrap_or_default(),
        recipes
            .as_array()
            .map_or(0, |r| r.iter().filter(|r| r["stock"] == true).count())
    );
    let read = |r: &Value| -> Result<Vec<Samples>, Box<dyn std::error::Error>> {
        let id = r["results"][0]["dataset"]["id"]
            .as_str()
            .unwrap_or_default();
        let reader = store.read(id)?;
        Ok((0..reader.frames())
            .map(|t| reader.read(t))
            .collect::<tetera_core::Result<_>>()?)
    };
    let seconds = |r: &Value| r["seconds"].as_f64().unwrap_or(0.0);
    let whole = run(
        addr,
        json!({ "dataset": dataset, "recipe": name, "whole": true }),
    )?;
    let p = &whole["provenance"];
    let frames = whole["frames"].as_f64().unwrap_or(1.0);
    println!(
        "The batch, whole frames on the {}: {frames} frames in {:.2} s, {:.2} s a frame.",
        p["backend"].as_str().unwrap_or_default(),
        seconds(&whole),
        seconds(&whole) / frames
    );
    println!(
        "  Its provenance, key {}:",
        p["key"].as_str().unwrap_or_default()
    );
    for node in p["nodes"].as_array().into_iter().flatten() {
        let text = |k: &str| node[k].as_str().unwrap_or_default().to_string();
        println!("    {} ({} v{})", text("id"), text("node"), node["version"]);
    }
    println!(
        "    on {}, Tetera {}; given {}.",
        p["inputs"]["dataset"].as_str().unwrap_or_default(),
        p["tetera"].as_str().unwrap_or_default(),
        p["inputs"]["given"]
    );
    let colour_node = p["recipe"]["nodes"]
        .as_array()
        .and_then(|n| n.iter().find(|n| n["id"] == "colour"))
        .cloned()
        .unwrap_or_default();
    println!(
        "    the colour from calibration {}: white balance {}, the CCM {}.",
        p["inputs"]["calibration"],
        colour_node["params"]["white_balance"],
        colour_node["params"]["matrix"]
    );
    let first = read(&whole)?;
    for o in whole["results"].as_array().into_iter().flatten() {
        invoke(
            addr,
            "/datasets/delete",
            json!({ "id": o["dataset"]["id"] }),
        )?;
    }
    let tile = if smoke { [256, 256] } else { [1_024, 1_024] };
    let tiled = run(
        addr,
        json!({ "dataset": dataset, "recipe": name, "tile": tile }),
    )?;
    let same = read(&tiled)? == first;
    println!(
        "The batch in tiles of {} × {}: {:.2} s; the same as whole, sample for sample: {same}.",
        tile[0],
        tile[1],
        seconds(&tiled)
    );
    if !same {
        return Err("a tiled batch gave something else than the whole one".into());
    }
    let again = run(
        addr,
        json!({ "dataset": dataset, "recipe": name, "tile": tile }),
    )?;
    let made = tiled["results"][0]["dataset"]["id"].clone();
    println!(
        "Again, the same recipe and inputs: reused {} in {:.3} s, the result {}.",
        again["reused"],
        seconds(&again),
        made.as_str().unwrap_or_default()
    );
    if again["reused"] != true || again["results"][0]["dataset"]["id"] != made {
        return Err("the same recipe and inputs ran again".into());
    }
    let listed = invoke(addr, "/pipeline/results", json!({ "dataset": dataset }))?;
    println!(
        "The scan's results, as `pipeline/results` lists them: {}, each with its provenance.",
        listed.as_array().map_or(0, Vec::len)
    );
    let info = store.dataset(made.as_str().unwrap_or_default())?;
    println!(
        "The result: {}, {} frames, {:.1} MB, in {}.",
        info.name,
        info.frames,
        info.bytes as f64 / 1e6,
        root.join("data").join(&info.path).display()
    );

    // The result exported through the `datasets` Thing, as compute jobs, and downloaded: an
    // OME-TIFF of every frame, and the first as a TIFF and a PNG, each read back.
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/batch");
    std::fs::create_dir_all(&out)?;
    let first_frame = store.read(&info.id)?.read(0)?;
    for (format, local) in [
        ("ome_tiff", "result.ome.tif"),
        ("tiff", "first.tif"),
        ("png", "first.png"),
    ] {
        let began = std::time::Instant::now();
        let exported = follow(
            addr,
            "/datasets/export",
            json!({ "id": info.id, "format": format }),
        )?;
        let file = &exported["file"];
        let bytes = download(addr, exported["download"].as_str().unwrap_or_default())?;
        if bytes.len() as u64 != file["bytes"].as_u64().unwrap_or(0) {
            return Err(format!(
                "{format}: downloaded {} bytes of {}",
                bytes.len(),
                file["bytes"]
            )
            .into());
        }
        let path = out.join(local);
        std::fs::write(&path, &bytes)?;
        let (pages, back, said) = if format == "png" {
            (
                1,
                tetera_store::export::png::decode(&bytes)?.samples,
                String::new(),
            )
        } else {
            let mut r = tetera_store::export::tiff::TiffReader::open(&path)?;
            let said = r.pages[0]
                .description
                .as_deref()
                .map_or(String::new(), |xml| {
                    let size = |k: &str| {
                        xml.split(&format!(" {k}=\""))
                            .nth(1)
                            .and_then(|v| v.split('"').next())
                            .unwrap_or("?")
                            .to_string()
                    };
                    format!(
                        "; its OME-XML {} × {} × {} channels × {} frames, {} µm a pixel{}",
                        size("SizeX"),
                        size("SizeY"),
                        size("SizeC"),
                        size("SizeT"),
                        size("PhysicalSizeX"),
                        if r.big { ", BigTIFF" } else { "" }
                    )
                });
            (r.pages.len(), r.read(0)?, said)
        };
        if back != first_frame {
            return Err(format!("{format}: its first frame read back otherwise").into());
        }
        println!(
            "Exported as {format} in {:.1} s, {} in {}: {:.1} MB downloaded to {}, {pages} page{}, the first frame read back the same{said}.",
            began.elapsed().as_secs_f64(),
            file["path"].as_str().unwrap_or_default(),
            info.name,
            bytes.len() as f64 / 1e6,
            path.display(),
            if pages == 1 { "" } else { "s" }
        );
    }
    let _ = stop.send(());
    runtime.block_on(serving)??;

    // A look at its first frame.
    let reader = store.read(&info.id)?;
    let spec = reader.metadata().spec.clone();
    if let Samples::U8(rgb) = reader.read(0)? {
        let image = tetera_imaging::Image::new(spec.width, spec.height, 3, rgb)?;
        let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/batch");
        std::fs::create_dir_all(&out)?;
        std::fs::write(
            out.join("first.jpg"),
            tetera_imaging::jpeg::encode(&image, 90)?,
        )?;
        println!("Its first frame: {}.", out.join("first.jpg").display());
    }
    drop(store);
    drop(runtime);
    std::fs::remove_dir_all(&root)?;
    if smoke {
        println!("\nsmoke: ok");
    }
    Ok(())
}

/// Runs a batch through `pipeline/run` with `body`, and follows its job to its end through
/// the `jobs` Thing: the batch's result.
fn run(addr: SocketAddr, body: Value) -> Result<Value, Box<dyn std::error::Error>> {
    follow(addr, "/pipeline/run", body)
}

/// Invokes the action at `path`, which answers with a job, and follows the job to its end
/// through the `jobs` Thing: its result.
fn follow(addr: SocketAddr, path: &str, body: Value) -> Result<Value, Box<dyn std::error::Error>> {
    let job = invoke(addr, path, body)?;
    let id = job["id"].clone();
    loop {
        let now = invoke(addr, "/jobs/get", json!({ "id": id }))?;
        match now["state"].as_str() {
            Some("succeeded") => return Ok(now["result"].clone()),
            Some("failed" | "cancelled") => return Err(format!("{path}'s job: {now}").into()),
            _ => std::thread::sleep(Duration::from_millis(20)),
        }
    }
}

/// Invokes the action at `path` with `body`, and follows its invocation to its end: its output.
fn invoke(addr: SocketAddr, path: &str, body: Value) -> Result<Value, Box<dyn std::error::Error>> {
    let started = http(addr, "POST", path, Some(&body))?;
    let href = started["href"]
        .as_str()
        .unwrap_or_default()
        .replace(&format!("http://{addr}"), "");
    loop {
        let now = http(addr, "GET", &href, None)?;
        match now["status"].as_str() {
            Some("pending" | "running") => std::thread::sleep(Duration::from_millis(10)),
            Some("completed") => return Ok(now["output"].clone()),
            _ => return Err(format!("{path}: {now}").into()),
        }
    }
}

/// The property at `path`.
fn get(addr: SocketAddr, path: &str) -> Result<Value, Box<dyn std::error::Error>> {
    http(addr, "GET", path, None)
}

/// `method path`, with a JSON `body` if given, over a plain socket: the answer's JSON.
fn http(
    addr: SocketAddr,
    method: &str,
    path: &str,
    body: Option<&Value>,
) -> Result<Value, Box<dyn std::error::Error>> {
    Ok(serde_json::from_slice(&raw(addr, method, path, body)?)?)
}

/// The file at `path`, downloaded.
fn download(addr: SocketAddr, path: &str) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    raw(addr, "GET", path, None)
}

/// `method path`, with a JSON `body` if given, over a plain socket: the answer's body.
fn raw(
    addr: SocketAddr,
    method: &str,
    path: &str,
    body: Option<&Value>,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let body = body.map(Value::to_string).unwrap_or_default();
    let mut s = std::net::TcpStream::connect(addr)?;
    write!(
        s,
        "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )?;
    let mut answer = Vec::new();
    s.read_to_end(&mut answer)?;
    let end = answer
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map_or(answer.len(), |at| at + 4);
    let head = String::from_utf8_lossy(&answer[..end]);
    if !head.starts_with("HTTP/1.1 2") {
        return Err(format!("{head}{}", String::from_utf8_lossy(&answer[end..])).into());
    }
    Ok(answer[end..].to_vec())
}
