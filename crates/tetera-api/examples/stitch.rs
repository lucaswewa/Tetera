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
use tetera_api::instrument::Instrument;

#[allow(
    dead_code,
    reason = "the example takes what it needs of the loader's library builder"
)]
#[path = "../../tetera-ext/src/tests/libraries.rs"]
mod libraries;

#[allow(dead_code, reason = "each example takes what it needs of the helpers")]
#[path = "http/mod.rs"]
mod http;
use http::{Fallible, download, invoke};

#[path = "stitched/mod.rs"]
mod stitched;

fn main() -> Fallible<()> {
    let smoke = std::env::args().any(|a| a == "--smoke");
    let instrument = stitched::instrument(smoke)?;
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
    let server = stitched::serve(runtime, instrument, root)?;
    let addr = server.addr;
    let truths = instrument.truths();
    stitched::calibrate(addr, smoke)?;
    // The scan, over the section, focused at its first tile.
    let dataset = stitched::scan(addr, instrument, smoke)?;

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
    let ended = stitched::stitch(addr, &dataset);
    done.store(true, Ordering::Relaxed);
    sampler.join().map_err(|_| "the memory's sampler failed")?;
    let stitched = &ended?;
    let seconds = began.elapsed().as_secs_f64();
    let grew = f64::from_bits(most.load(Ordering::Relaxed)) - before;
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
