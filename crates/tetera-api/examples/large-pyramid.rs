//! Large pictures as artifacts (P3.02d): a workflow writes a pyramid far larger than the
//! server's memory, region by region, and the server's memory is printed as it goes.
//!
//! 1. A test extension, `ext-fixture-artifacts`, is installed on a server and loaded at its next
//!    start. Its manifest asks for no permission, so its workflow runs as a compute job.
//! 2. One frame is captured, for the pyramid to be kept with.
//! 3. The workflow `fixture.keeps` writes a 40,000 × 30,000 colour pyramid in tiles of 2,048
//!    pixels: 3.6 GB of pixels. Sample `c` at (x, y) is `x + 2 y + 85 c`, modulo 256. The host
//!    writes each tile to disk as it comes, and makes the smaller levels at the finish.
//! 4. The server's memory is read as it goes. It must grow by less than 512 MiB.
//! 5. Each level is checked: its size, each half the one before, rounded up, down to one that
//!    fits a 256-pixel tile; and its corners, its middle and 8 points between, against what
//!    halving the picture makes of them.
//!
//! Run it with `cargo run --release -p tetera-api --example large-pyramid`; `-- --smoke` writes
//! a 3,000 × 2,000 pyramid, in tiles of 512.
//!
//! `-- --python` writes the same pyramid from a Python workflow (P3.02d′), `fixture.py_mosaic`
//! in `examples/python/mosaic.py`, whose memory is read too: it must also grow by less than
//! 512 MiB. Each tile goes through shared memory made for it. With `--smoke`, the Python
//! workflow runs only with `TETERA_PYTHON=1`.
//!
//! `-- --volume` (P3.07a) writes a 2,048 × 2,048 × 200 colour volume instead, plane by plane:
//! 2.5 GB of voxels, more than a run may hold at once. Sample `c` at (x, y, z) is
//! `x + 2 y + 3 z + 85 c`, modulo 256; a voxel is 0.25 µm wide and 1 µm deep. The host writes
//! each plane as it comes, and makes the smaller levels at the finish: x and y halved at each,
//! and z too once the voxels are near cubes. The server's memory must grow by less than
//! 512 MiB, and each level is checked as the pyramid's are. With `--smoke`, it is
//! 1,200 × 800 × 24.

use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tetera_api::instrument::{Instrument, ObjectivesConfig, SensorSize, SimulatorConfig};
use tetera_ext::Writer;
use tetera_store::artifact::kinds::VolumeLevel;
use zarrs::array::{Array, ArraySubset};
use zarrs::filesystem::FilesystemStore;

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

/// The fixture's manifest: no permissions, and the extension API 1.1, whose call it uses.
const MANIFEST: &str = r#"id = "org.example.artifacts"
name = "Artifacts"
publisher = "Example"
version = "0.1.0"
license = "MIT"
description = "Makes the artifacts its parameters say."
extension-api = "^1.1"
kind = "rust"

[provides]
nodes = ["fixture.makes"]
workflows = ["fixture.keeps"]

[rust]
library = "lib/libext_fixture_artifacts.so"
"#;

/// The most the server's memory may grow by, MiB.
const MOST_MIB: f64 = 512.0;

/// A volume's voxel: its side and its depth, µm.
const VOXEL_UM: [f64; 2] = [0.25, 1.0];

/// What the workflow writes.
#[derive(Clone, Copy)]
enum Writes {
    /// A pyramid of this size, in tiles of this side.
    Pyramid([u32; 2], u32),
    /// A volume of this size, plane by plane.
    Volume([u32; 3]),
}

fn main() -> Fallible<()> {
    let asked = |flag: &str| std::env::args().any(|a| a == flag);
    let smoke = asked("--smoke");
    let with_python = std::env::var("TETERA_PYTHON").is_ok_and(|v| v == "1");
    let volume = asked("--volume");
    let python = asked("--python") || smoke && with_python && !volume;
    if python && volume {
        return Err("a volume is written from Rust alone".into());
    }
    let writes = match (volume, smoke) {
        (true, true) => Writes::Volume([1_200, 800, 24]),
        (true, false) => Writes::Volume([2_048, 2_048, 200]),
        (false, true) => Writes::Pyramid([3_000, 2_000], 512),
        (false, false) => Writes::Pyramid([40_000, 30_000], 2_048),
    };
    let simulator = SimulatorConfig {
        gpu: false,
        sensor: SensorSize::Small,
        ..SimulatorConfig::default()
    };
    let instrument = Arc::new(Instrument::new(&simulator, &ObjectivesConfig::default())?);
    let root = std::env::temp_dir().join(format!("tetera-large-pyramid-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let runtime = tokio::runtime::Runtime::new()?;
    let result = run(&runtime, &instrument, &root, writes, python);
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
    root: &Path,
    writes: Writes,
    python: bool,
) -> Fallible<()> {
    // Installed, then loaded at the next start, as any extension is.
    let server = Server::start(runtime, instrument, root)?;
    let package = if python {
        python_package()?
    } else {
        package()?
    };
    let (status, done) = upload(server.addr, &package)?;
    println!("Installed {} {}: {status}", done["id"], done["version"]);
    server.stop(runtime)?;
    let server = Server::start(runtime, instrument, root)?;
    let addr = server.addr;

    // One frame, for the pyramid to be kept with.
    invoke(addr, "/datasets/create_project", json!({ "name": "large" }))?;
    invoke(addr, "/camera/start_streaming", json!({}))?;
    let one = json!({ "project": "large", "name": "one", "kind": { "kind": "single" } });
    let captured = wait_job(addr, id(&invoke(addr, "/capture/capture", one)?)?)?;
    invoke(addr, "/camera/stop_streaming", json!({}))?;
    let dataset = captured["result"]["dataset"]["id"]
        .as_str()
        .ok_or("the capture made no dataset")?
        .to_owned();

    // The pyramid or the volume, the server's memory read as it goes.
    let before = memory()?.0;
    let peak_reset = std::fs::write("/proc/self/clear_refs", "5").is_ok();
    let (workflow, parameters, what) = match writes {
        Writes::Pyramid([w, h], tile) if python => {
            let asked = json!({ "width": w, "height": h, "tile": tile, "dataset": dataset });
            let what = format!("a {w} × {h} colour pyramid in tiles of {tile}");
            ("fixture.py_mosaic", asked, what)
        }
        Writes::Pyramid(size, tile) => {
            let pyramid = json!({
                "name": "mosaic", "size": size, "channels": 3, "sample": "u8", "tiles": tile,
                "dataset": dataset,
            });
            let what = format!(
                "a {} × {} colour pyramid in tiles of {tile}",
                size[0], size[1]
            );
            (
                "fixture.keeps",
                json!({ "acts": [{ "regions": pyramid }] }),
                what,
            )
        }
        Writes::Volume(size) => {
            let volume = json!({
                "name": "stack", "size": size, "channels": 3, "sample": "u8",
                "pixel_size_um": VOXEL_UM[0], "z_step_um": VOXEL_UM[1], "dataset": dataset,
            });
            let [w, h, d] = size;
            let what = format!("a {w} × {h} × {d} colour volume plane by plane");
            (
                "fixture.keeps",
                json!({ "acts": [{ "planes": volume }] }),
                what,
            )
        }
    };
    let samples: f64 = match writes {
        Writes::Pyramid(size, _) => size.iter().map(|&s| f64::from(s)).product(),
        Writes::Volume(size) => size.iter().map(|&s| f64::from(s)).product(),
    };
    println!(
        "\n`{workflow}` writes {what}: {:.2} GB of samples. The server holds {before:.0} MiB \
         before it.\n",
        samples * 3.0 / 1e9
    );
    let asked = json!({ "workflow": workflow, "parameters": parameters });
    let began = Instant::now();
    let job = id(&invoke(addr, "/workflows/run", asked)?)?.to_owned();
    let (ended, most, tiled, worker) = watched(addr, &job, before)?;
    let took = began.elapsed().as_secs_f64();
    let tiled = (tiled - began).as_secs_f64();
    if ended["state"] != "succeeded" {
        return Err(format!("the workflow ended {ended}").into());
    }
    let peak = if peak_reset {
        memory()?.1.max(most)
    } else {
        most
    };
    let grew = peak - before;
    let made = ended["result"]["result"][0]
        .as_str()
        .ok_or("the workflow made nothing")?
        .to_owned();

    // What was kept.
    let listed = invoke(addr, "/datasets/artifacts", json!({ "id": dataset }))?;
    let info = listed
        .as_array()
        .and_then(|a| a.iter().find(|i| i["info"]["id"] == made))
        .map(|i| i["info"].clone())
        .ok_or("what was made isn't listed with its dataset")?;
    let sides = |s: &[u32]| s.iter().map(u32::to_string).collect::<Vec<_>>().join(" × ");
    let levels: Vec<Vec<u32>> = match writes {
        Writes::Pyramid(..) => serde_json::from_value(info["about"]["levels"].clone())?,
        Writes::Volume(_) => {
            let levels: Vec<VolumeLevel> = serde_json::from_value(info["about"]["levels"].clone())?;
            levels.iter().map(|l| l.size.to_vec()).collect()
        }
    };
    let on_disk: u64 = info["files"]
        .as_array()
        .map(|f| f.iter().filter_map(|f| f["bytes"].as_u64()).sum())
        .unwrap_or(0);
    println!(
        "\nWritten in {took:.1} s: the {} in {tiled:.1} s, then the finish, which made the \
         smaller levels, in {:.1} s. {} levels, from {} to {}; {:.1} MB on disk.",
        if matches!(writes, Writes::Volume(_)) {
            "planes"
        } else {
            "tiles"
        },
        took - tiled,
        levels.len(),
        sides(&levels[0]),
        sides(&levels[levels.len() - 1]),
        on_disk as f64 / 1e6
    );
    println!(
        "The server's memory grew by at most {grew:.0} MiB{} (the aim: under {MOST_MIB:.0}).",
        if peak_reset { "" } else { ", as sampled" }
    );
    if python {
        let held = worker.ok_or("the worker wasn't seen")?;
        println!(
            "The Python worker held at most {held:.0} MiB in all, Python and NumPy among it (the \
             aim: under {MOST_MIB:.0} more)."
        );
        if held >= MOST_MIB {
            return Err(format!("the worker held {held:.0} MiB").into());
        }
    }
    server.stop(runtime)?;
    instrument.unload()?;

    // Each level, against halving.
    let image = find(root, &made)?.join("image.ome.zarr");
    let checked = match writes {
        Writes::Pyramid(size, _) => {
            let levels: Vec<[u32; 2]> = serde_json::from_value(info["about"]["levels"].clone())?;
            if levels != halving(size) {
                return Err(format!("levels {levels:?}, not {:?}", halving(size)).into());
            }
            check_levels(&image, &levels)?
        }
        Writes::Volume(size) => {
            let levels: Vec<VolumeLevel> = serde_json::from_value(info["about"]["levels"].clone())?;
            for level in &levels {
                println!(
                    "  {:<18} each voxel {} of the finest",
                    sides(&level.size),
                    sides(&level.scale)
                );
            }
            if levels != volume_levels(size) {
                return Err(format!("levels {levels:?}, not {:?}", volume_levels(size)).into());
            }
            check_volume(&image, &levels)?
        }
    };
    println!("Each level checked at {checked} points, in each channel: all as halving makes them.");
    if grew >= MOST_MIB {
        return Err(format!("the server's memory grew by {grew:.0} MiB").into());
    }
    Ok(())
}

/// The server's memory now, and at its most since it was last reset, MiB.
fn memory() -> Fallible<(f64, f64)> {
    let status = std::fs::read_to_string("/proc/self/status")?;
    let field = |name: &str| {
        status
            .lines()
            .find_map(|l| l.strip_prefix(name))
            .and_then(|l| l.trim().trim_end_matches("kB").trim().parse::<f64>().ok())
            .map_or(0.0, |kb| kb / 1024.0)
    };
    Ok((field("VmRSS:"), field("VmHWM:")))
}

/// The most memory that any Python worker this process started has held since it started,
/// MiB, if there is one. A workflow's run has a worker of its own, beside those that are idle.
fn worker_memory() -> Option<f64> {
    let me = format!("PPid:\t{}", std::process::id());
    let mut most: Option<f64> = None;
    for dir in std::fs::read_dir("/proc").ok()?.flatten() {
        let Ok(status) = std::fs::read_to_string(dir.path().join("status")) else {
            continue;
        };
        let python = status.lines().any(|l| l.starts_with("Name:\tpython"));
        if !python || !status.lines().any(|l| l == me) {
            continue;
        }
        let peak = status.lines().find_map(|l| l.strip_prefix("VmHWM:"));
        let kb = peak.and_then(|p| p.trim().trim_end_matches("kB").trim().parse::<f64>().ok());
        if let Some(kb) = kb {
            most = Some(most.map_or(kb, |m| m.max(kb)));
        }
    }
    most.map(|kb| kb / 1024.0)
}

/// Watches job `id` until it ends, printing its progress and the server's memory against
/// `before`: the job, the most memory seen, when its progress last changed, to a quarter of a
/// second, and the most a Python worker held, if there was one.
fn watched(
    addr: std::net::SocketAddr,
    id: &str,
    before: f64,
) -> Fallible<(Value, f64, Instant, Option<f64>)> {
    let most = Arc::new(AtomicU64::new(before.to_bits()));
    let worker = Arc::new(AtomicU64::new(f64::NAN.to_bits()));
    let done = Arc::new(AtomicBool::new(false));
    // Read often, so that a short peak is seen. A worker keeps its own peak.
    let sampler = {
        let (most, worker, done) = (most.clone(), worker.clone(), done.clone());
        std::thread::spawn(move || {
            while !done.load(Ordering::Relaxed) {
                if let Ok((now, _)) = memory() {
                    let seen = f64::from_bits(most.load(Ordering::Relaxed));
                    most.store(seen.max(now).to_bits(), Ordering::Relaxed);
                }
                if let Some(held) = worker_memory() {
                    let seen = f64::from_bits(worker.load(Ordering::Relaxed));
                    worker.store(held.max(seen).to_bits(), Ordering::Relaxed);
                }
                std::thread::sleep(Duration::from_millis(20));
            }
        })
    };
    println!("  {:<22} {:>8}  {:>8}", "progress", "memory", "more");
    let (mut said, mut changed) = (String::new(), Instant::now());
    let ended = loop {
        let job = invoke(addr, "/jobs/get", json!({ "id": id }))?;
        let message = job["message"].as_str().unwrap_or("").to_owned();
        if matches!(
            job["state"].as_str(),
            Some("succeeded" | "failed" | "cancelled")
        ) {
            break job;
        }
        if message != said {
            let now = memory()?.0;
            println!("  {message:<22} {now:>4.0} MiB  {:>+4.0} MiB", now - before);
            (said, changed) = (message, Instant::now());
        }
        std::thread::sleep(Duration::from_millis(250));
    };
    done.store(true, Ordering::Relaxed);
    sampler.join().map_err(|_| "the memory's sampler failed")?;
    // A worker that ended was seen while it ran.
    let seen = f64::from_bits(worker.load(Ordering::Relaxed));
    let held = match (worker_memory(), (!seen.is_nan()).then_some(seen)) {
        (Some(now), Some(seen)) => Some(now.max(seen)),
        (now, seen) => now.or(seen),
    };
    Ok((
        ended,
        f64::from_bits(most.load(Ordering::Relaxed)),
        changed,
        held,
    ))
}

/// The levels of a pyramid whose largest is `size`: each half the one before, rounded up, until
/// one fits a 256-pixel tile.
fn halving(size: [u32; 2]) -> Vec<[u32; 2]> {
    let mut levels = vec![size];
    while let Some(&[w, h]) = levels.last().filter(|[w, h]| *w.max(h) > 256) {
        levels.push([w.div_ceil(2), h.div_ceil(2)]);
    }
    levels
}

/// The levels of a volume of `size` voxels 0.25 µm wide and 1 µm deep, as the example's sizes
/// make them: x and y halved, and z too from the level whose voxels are 1 µm wide.
fn volume_levels([w, h, d]: [u32; 3]) -> Vec<VolumeLevel> {
    let level = |k: u32, deeper: bool| {
        let z = u32::from(deeper);
        VolumeLevel {
            size: [w >> k, h >> k, d.div_ceil(1 << z)],
            scale: [1 << k, 1 << k, 1 << z],
        }
    };
    vec![
        level(0, false),
        level(1, false),
        level(2, false),
        level(3, true),
    ]
}

/// Sample `c` at (x, y, z) of level `k` of `levels`, as halving the volume makes it: the mean of
/// the two by two it halves, and of two planes too where z is halved, rounded, or of fewer at an
/// odd edge.
fn voxel(levels: &[VolumeLevel], k: usize, [x, y, z]: [u32; 3], c: u32) -> u8 {
    if k == 0 {
        return ((x + 2 * y + 3 * z + 85 * c) % 256) as u8;
    }
    let VolumeLevel {
        size: [w, h, d],
        scale,
    } = levels[k - 1];
    let deep = if levels[k].scale[2] > scale[2] { 2 } else { 1 };
    let (mut sum, mut n) = (0.0, 0.0);
    for zz in deep * z..(deep * z + deep).min(d) {
        for yy in 2 * y..(2 * y + 2).min(h) {
            for xx in 2 * x..(2 * x + 2).min(w) {
                sum += f64::from(voxel(levels, k - 1, [xx, yy, zz], c));
                n += 1.0;
            }
        }
    }
    (sum / n).round() as u8
}

/// Checks each level of a colour volume in `image`, an OME-Zarr folder, at its corners, its
/// middle and 8 points between: how many points.
fn check_volume(image: &Path, levels: &[VolumeLevel]) -> Fallible<usize> {
    let store = Arc::new(FilesystemStore::new(image)?);
    let mut checked = 0;
    let mut seed = 0x2545_f491_u64;
    for (k, level) in levels.iter().enumerate() {
        let array = Array::open(store.clone(), &format!("/{k}"))?;
        let [w, h, d] = level.size;
        let shape = [3, d, h, w].map(u64::from);
        if array.shape() != shape {
            return Err(format!("level {k} is {:?}, not {shape:?}", array.shape()).into());
        }
        let corners = (0..8).map(|i| {
            [
                (w - 1) * (i & 1),
                (h - 1) * (i >> 1 & 1),
                (d - 1) * (i >> 2),
            ]
        });
        let mut points: Vec<[u32; 3]> = corners.chain([[w / 2, h / 2, d / 2]]).collect();
        for _ in 0..8 {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let (a, b, c) = (
                (seed >> 33) as u32,
                (seed >> 17) as u32 & 0xffff,
                seed as u32 & 0xffff,
            );
            points.push([a % w, b % h, c % d]);
        }
        for [x, y, z] in points {
            let [x64, y64, z64] = [x, y, z].map(u64::from);
            let at =
                ArraySubset::new_with_ranges(&[0..3, z64..z64 + 1, y64..y64 + 1, x64..x64 + 1]);
            let read: Vec<u8> = array.retrieve_array_subset(&at)?;
            let want: Vec<u8> = (0..3).map(|c| voxel(levels, k, [x, y, z], c)).collect();
            if read != want {
                return Err(format!("level {k} at ({x}, {y}, {z}): {read:?}, not {want:?}").into());
            }
            checked += 1;
        }
    }
    Ok(checked)
}

/// Sample `c` at (x, y) of level `k` of `levels`, as halving the picture makes it: the mean of
/// the two by two it halves, rounded, or of fewer at an odd edge.
fn expected(levels: &[[u32; 2]], k: usize, x: u32, y: u32, c: u32) -> u8 {
    if k == 0 {
        return ((x + 2 * y + 85 * c) % 256) as u8;
    }
    let [w, h] = levels[k - 1];
    let (mut sum, mut n) = (0.0, 0.0);
    for yy in 2 * y..(2 * y + 2).min(h) {
        for xx in 2 * x..(2 * x + 2).min(w) {
            sum += f64::from(expected(levels, k - 1, xx, yy, c));
            n += 1.0;
        }
    }
    (sum / n).round() as u8
}

/// Checks each level in `image`, an OME-Zarr folder, at its corners, its middle and 8 points
/// between: how many points.
fn check_levels(image: &Path, levels: &[[u32; 2]]) -> Fallible<usize> {
    let store = Arc::new(FilesystemStore::new(image)?);
    let mut checked = 0;
    let mut seed = 0x2545_f491_u64;
    for (k, &[w, h]) in levels.iter().enumerate() {
        let array = Array::open(store.clone(), &format!("/{k}"))?;
        if array.shape() != [3, u64::from(h), u64::from(w)] {
            return Err(format!("level {k} is {:?}, not {w} × {h}", array.shape()).into());
        }
        let mut points = vec![
            (0, 0),
            (w - 1, 0),
            (0, h - 1),
            (w - 1, h - 1),
            (w / 2, h / 2),
        ];
        for _ in 0..8 {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            let (a, b) = ((seed >> 33) as u32, (seed >> 17) as u32 & 0xffff);
            points.push((a % w, b % h));
        }
        for (x, y) in points {
            let (x64, y64) = (u64::from(x), u64::from(y));
            let at = ArraySubset::new_with_ranges(&[0..3, y64..y64 + 1, x64..x64 + 1]);
            let read: Vec<u8> = array.retrieve_array_subset(&at)?;
            let want: Vec<u8> = (0..3).map(|c| expected(levels, k, x, y, c)).collect();
            if read != want {
                return Err(format!("level {k} at ({x}, {y}): {read:?}, not {want:?}").into());
            }
            checked += 1;
        }
    }
    Ok(checked)
}

/// The folder named `name` under `dir`.
fn find(dir: &Path, name: &str) -> Fallible<PathBuf> {
    for path in std::fs::read_dir(dir)?.flatten().map(|e| e.path()) {
        if path.file_name() == Some(name.as_ref()) {
            return Ok(path);
        }
        if path.is_dir()
            && let Ok(found) = find(&path, name)
        {
            return Ok(found);
        }
    }
    Err(format!("no folder {name} in {}", dir.display()).into())
}

/// A job's ID, as an action gives it.
fn id(job: &Value) -> Fallible<&str> {
    Ok(job["id"]
        .as_str()
        .ok_or_else(|| format!("not a job: {job}"))?)
}

/// `fixture.py_mosaic`'s package. It borrows `ext-py-spiral-scan`'s `pyproject.toml` and
/// `uv.lock`, as it too needs only NumPy.
fn python_package() -> Fallible<Vec<u8>> {
    let sample = libraries::workspace().join("extensions/samples/python/ext-py-spiral-scan");
    let mut writer = Writer::new();
    writer
        .file("manifest.toml", include_bytes!("python/mosaic.toml"))?
        .file("mosaic.py", include_bytes!("python/mosaic.py"))?;
    for name in ["pyproject.toml", "uv.lock"] {
        writer.file(name, &std::fs::read(sample.join(name))?)?;
    }
    Ok(writer.finish()?)
}

/// The fixture, as a package.
fn package() -> Fallible<Vec<u8>> {
    let library = std::fs::read(libraries::library("ext-fixture-artifacts"))?;
    let mut writer = Writer::new();
    writer
        .file("manifest.toml", MANIFEST.as_bytes())?
        .file("lib/libext_fixture_artifacts.so", &library)?;
    Ok(writer.finish()?)
}
