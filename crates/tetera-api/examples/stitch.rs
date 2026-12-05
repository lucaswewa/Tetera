//! The stitch workflow (P3.02e): a scan stitched into one picture, and each tile's place
//! checked against where the simulator says it truly was.
//!
//! 1. `ext-stitch` is installed on a server and loaded at its next start.
//! 2. The simulator's 10× is calibrated: the dark, the flat, the pixel's size and the camera's
//!    angle, and the colour.
//! 3. A 5 × 5 snake is scanned over the section, at 10 % overlap. The stage errs as the
//!    simulator's truths say, by default: backlash, and a small error on each move. Each frame
//!    records where the stage said it was, and where it truly was.
//! 4. The workflow `stitch.mosaic` reads each tile through `raw-to-colour`, places it by how its
//!    overlaps match its neighbours', and blends them into one picture, a pyramid in 8-bit
//!    sRGB, with a table of the tiles and one of the pairs, kept with the scan.
//! 5. Each tile's place is printed against its truth, beside where the stage put it: each tile
//!    on tissue must be within a pixel.
//!
//! Run it with `cargo run --release -p tetera-api --features cuda --example stitch`, for tiles
//! of the MIChrome 20's 5,472 × 3,648 on the GPU; without CUDA they are 912 × 608. `-- --smoke`
//! takes 2 × 2 tiles of 912 × 608, on the CPU, and doesn't focus: the simulator starts in focus.

use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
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
use http::{Fallible, Server, download, get, invoke, put, upload, wait_job};

fn main() -> Fallible<()> {
    let smoke = std::env::args().any(|a| a == "--smoke");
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
    let root = std::env::temp_dir().join(format!("tetera-stitch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let runtime = tokio::runtime::Runtime::new()?;
    let result = run(&runtime, &instrument, &root, smoke);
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
) -> Fallible<()> {
    // Installed, then loaded at the next start, as any extension is.
    let server = Server::start(runtime, instrument, root)?;
    let (status, done) = upload(server.addr, &package()?)?;
    println!("Installed {} {}: {status}", done["id"], done["version"]);
    server.stop(runtime)?;
    let server = Server::start(runtime, instrument, root)?;
    let addr = server.addr;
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
    calibrate(addr, smoke)?;

    // The scan, over the section, focused at its first tile.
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

    // The stitch: a compute workflow, the server's memory watched.
    let before = resident()?;
    let most = Arc::new(AtomicU64::new(before.to_bits()));
    let done = Arc::new(AtomicBool::new(false));
    let sampler = {
        let (most, done) = (most.clone(), done.clone());
        std::thread::spawn(move || {
            while !done.load(Ordering::Relaxed) {
                if let Ok(now) = resident() {
                    let seen = f64::from_bits(most.load(Ordering::Relaxed));
                    most.store(seen.max(now).to_bits(), Ordering::Relaxed);
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        })
    };
    let began = Instant::now();
    let asked = json!({ "workflow": "stitch.mosaic", "parameters": { "dataset": dataset } });
    let run = invoke(addr, "/workflows/run", asked)?;
    let ended = wait_long(addr, run["id"].as_str().ok_or("not a job")?);
    done.store(true, Ordering::Relaxed);
    sampler.join().map_err(|_| "the memory's sampler failed")?;
    let ended = ended?;
    if ended["state"] != "succeeded" {
        return Err(format!("the stitch ended {ended}").into());
    }
    let seconds = began.elapsed().as_secs_f64();
    let grew = f64::from_bits(most.load(Ordering::Relaxed)) - before;
    let stitched = &ended["result"]["result"];
    let size: [u64; 2] = serde_json::from_value(stitched["size"].clone())?;
    println!(
        "Stitched in {seconds:.1} s, in {} band(s): a mosaic of {} × {} pixels, {:.0} MB in colour. Of the {} pairs, {} used, {} unsure (over glass), {} missed.",
        stitched["bands"],
        size[0],
        size[1],
        (size[0] * size[1] * 3) as f64 / 1e6,
        stitched["used"].as_u64().unwrap_or(0)
            + stitched["unsure"].as_u64().unwrap_or(0)
            + stitched["missed"].as_u64().unwrap_or(0),
        stitched["used"],
        stitched["unsure"],
        stitched["missed"],
    );
    println!(
        "The server held {before:.0} MiB before it, and at most {grew:.0} MiB more while it ran, as sampled."
    );

    // Where the stage truly was for each tile, as the dataset's frames record it.
    let got = invoke(addr, "/datasets/get", json!({ "id": dataset }))?;
    let frames = got["metadata"]["frames"]
        .as_array()
        .ok_or("the dataset's frames")?;
    let at = |frame: &Value, what: &str| -> Fallible<[f64; 2]> {
        let p = &frame[what];
        match (p["x"].as_f64(), p["y"].as_f64()) {
            (Some(x), Some(y)) => Ok([x, y]),
            _ => Err(format!("a frame without its {what}: {frame}").into()),
        }
    };
    let sent: Vec<[f64; 2]> = frames
        .iter()
        .map(|f| at(f, "position"))
        .collect::<Fallible<_>>()?;
    let truth: Vec<[f64; 2]> = frames
        .iter()
        .map(|f| at(f, "truth"))
        .collect::<Fallible<_>>()?;
    let places: Vec<[f64; 2]> = serde_json::from_value(stitched["places"].clone())?;
    let on_tissue = used(addr, &dataset)?;

    // The truth in the mosaic's pixels: by the simulator's true pixel and angle.
    let true_pixel = truths
        .objectives
        .iter()
        .find(|o| o.name == "10x")
        .ok_or("no 10×")?
        .pixel_um;
    let angle = truths.truths.mounting_angle_deg.to_radians();
    let to_pixels = |um: [f64; 2]| {
        let (c, s) = (angle.cos(), angle.sin());
        [
            (c * um[0] + s * um[1]) / true_pixel,
            (-s * um[0] + c * um[1]) / true_pixel,
        ]
    };
    // A mosaic is placed as a whole only by the stage, on average: each tile's error is from
    // the tiles on tissue's mean.
    let errors = |found: &dyn Fn(usize) -> [f64; 2]| -> Vec<[f64; 2]> {
        let raw: Vec<[f64; 2]> = (0..places.len())
            .map(|i| {
                let (f, t) = (found(i), to_pixels(truth[i]));
                [f[0] - t[0], f[1] - t[1]]
            })
            .collect();
        let count = on_tissue.len().max(1) as f64;
        let mean = [0, 1].map(|k| on_tissue.iter().map(|&i| raw[i][k]).sum::<f64>() / count);
        raw.iter()
            .map(|e| [e[0] - mean[0], e[1] - mean[1]])
            .collect()
    };
    let stitched_errors = errors(&|i| places[i]);
    let stage_errors = errors(&|i| to_pixels(sent[i]));
    println!(
        "\nEach tile against its truth, in pixels: where the stage put it, and where the stitch did."
    );
    println!("  tile   the stage          the stitch");
    let length = |e: [f64; 2]| e[0].hypot(e[1]);
    let mut worst: f64 = 0.0;
    for i in 0..places.len() {
        let (s, f) = (stage_errors[i], stitched_errors[i]);
        let tissue = on_tissue.contains(&i);
        if tissue {
            worst = worst.max(length(f));
        }
        println!(
            "  {:>4}   ({:+6.2}, {:+6.2})   ({:+6.2}, {:+6.2}){}",
            i,
            s[0],
            s[1],
            f[0],
            f[1],
            if tissue {
                ""
            } else {
                "   glass: where the stage put it"
            }
        );
    }
    let stage_worst = on_tissue
        .iter()
        .map(|&i| length(stage_errors[i]))
        .fold(0.0, f64::max);
    println!(
        "The {} tiles on tissue: within {worst:.2} pixel of their truths, stitched; within {stage_worst:.2} where the stage put them.",
        on_tissue.len()
    );
    if on_tissue.len() < 2 || worst > 1.0 {
        return Err(format!(
            "{} tiles on tissue, the worst {worst} pixels off",
            on_tissue.len()
        )
        .into());
    }
    server.stop(runtime)
}

/// The tiles in a pair the stitch used: those on tissue. From the pairs table, as CSV.
fn used(addr: std::net::SocketAddr, dataset: &str) -> Fallible<Vec<usize>> {
    let listed = invoke(addr, "/datasets/artifacts", json!({ "id": dataset }))?;
    let pairs = listed
        .as_array()
        .and_then(|l| l.iter().find(|a| a["info"]["name"] == "pairs"))
        .ok_or("no table of the pairs")?;
    let path = pairs["downloads"][0].as_str().ok_or("no download")?;
    let csv = String::from_utf8(download(addr, path)?)?;
    let mut tiles = Vec::new();
    for line in csv.lines().skip(1) {
        let cells: Vec<&str> = line.split(',').collect();
        if cells.get(5) == Some(&"used") {
            for cell in &cells[..2] {
                let tile: usize = cell.parse()?;
                if !tiles.contains(&tile) {
                    tiles.push(tile);
                }
            }
        }
    }
    tiles.sort_unstable();
    Ok(tiles)
}

/// 10× calibrated: the dark at the scan's exposure, the flat on the blank slide, the pixel's
/// size and the camera's angle on the section in focus, the colour on the chart; then the
/// section back.
fn calibrate(addr: std::net::SocketAddr, smoke: bool) -> Fallible<()> {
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

/// The server's resident memory now, MiB: this process's.
fn resident() -> Fallible<f64> {
    let status = std::fs::read_to_string("/proc/self/status")?;
    let kb = status
        .lines()
        .find_map(|l| l.strip_prefix("VmRSS:"))
        .and_then(|l| l.trim().trim_end_matches("kB").trim().parse::<f64>().ok())
        .ok_or("no VmRSS")?;
    Ok(kb / 1024.0)
}

/// Runs the action at `path` as a job, to its end: its result.
fn job(addr: std::net::SocketAddr, path: &str, body: Value) -> Fallible<Value> {
    let started = invoke(addr, path, body)?;
    let id = started["id"].as_str().ok_or("not a job")?;
    let ended = wait_job(addr, id)?;
    if ended["state"] != "succeeded" {
        return Err(format!("{path}: {ended}").into());
    }
    Ok(ended["result"].clone())
}

/// `ext-stitch`'s package: its manifest, and its library, built by cargo the first time.
fn package() -> Fallible<Vec<u8>> {
    let crate_dir = libraries::workspace().join("extensions/rust/ext-stitch");
    let library = std::fs::read(libraries::library("ext-stitch"))?;
    let mut writer = Writer::new();
    writer
        .file(
            "manifest.toml",
            &std::fs::read(crate_dir.join("manifest.toml"))?,
        )?
        .file("lib/libext_stitch.so", &library)?;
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
