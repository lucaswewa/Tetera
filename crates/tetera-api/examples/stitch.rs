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
//! 6. The tiles stitched a second, as a `perf:` line for `cargo xtask perf` (P3.10).
//!
//! Run it with `cargo run --release -p tetera-api --features cuda --example stitch`, for tiles
//! of the MIChrome 20's 5,472 × 3,648 on the GPU; without CUDA they are 912 × 608. `-- --smoke`
//! takes 2 × 2 tiles of 912 × 608, on the CPU, and doesn't focus: the simulator starts in focus.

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
use http::Fallible;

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
    if !smoke {
        let tiles = stitched["places"].as_array().map_or(0, Vec::len);
        println!("perf: stitch.tiles {:.3} tiles/s", tiles as f64 / seconds);
    }

    let placed = stitched::placed(addr, instrument, &dataset, stitched)?;
    println!(
        "\nEach tile against its truth, in pixels: where the stage put it, and where the stitch did."
    );
    println!("  tile   the stage          the stitch");
    for (i, (s, f)) in placed.stage.iter().zip(&placed.stitched).enumerate() {
        println!(
            "  {:>4}   ({:+6.2}, {:+6.2})   ({:+6.2}, {:+6.2}){}",
            i,
            s[0],
            s[1],
            f[0],
            f[1],
            if placed.on_tissue.contains(&i) {
                ""
            } else {
                "   glass: where the stage put it"
            }
        );
    }
    let [worst, stage_worst] = placed.worst();
    let on_tissue = placed.on_tissue.len();
    println!(
        "The {on_tissue} tiles on tissue: within {worst:.2} pixel of their truths, stitched; within {stage_worst:.2} where the stage put them."
    );
    if on_tissue < 2 || worst > 1.0 {
        return Err(format!("{on_tissue} tiles on tissue, the worst {worst} pixels off").into());
    }
    server.stop(runtime)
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
