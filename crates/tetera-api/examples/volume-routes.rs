//! Volumes over HTTP (P3.07a′): a volume's slices and bricks, as VTK.js would ask for them.
//!
//! 1. A test extension, `ext-fixture-artifacts`, is installed on a server and loaded at its next
//!    start. Its workflow writes a 512 × 512 × 512 colour volume, plane by plane: sample `c` at
//!    (x, y, z) is x + 2y + 3z + 85c, modulo 256, and a voxel is 0.25 µm wide and 0.5 deep.
//! 2. Its `meta` is fetched, and its levels printed.
//! 3. A slice along each axis, through the middle of the finest level, is fetched and checked
//!    against the planes written, every voxel.
//! 4. A brick of the whole, at up to 512³ voxels, comes at the finest level: its header is
//!    printed, every voxel checked, and its time on the server and for the round trip. It must
//!    come back in under a second in a release build. Both times are printed as `perf:` lines,
//!    for `cargo xtask perf` (P3.10).
//! 5. A brick of the whole at the default, 256³ voxels, comes at the finest level that holds it
//!    in so many, and a box past the volume's edge, cut. Each is checked at points against the
//!    volume halved.
//!
//! The page that shows a volume's slices comes with P3.07b′.
//!
//! Run it with `cargo run --release -p tetera-api --example volume-routes`. `-- --smoke` writes
//! a 512 × 128 × 64 volume, of two levels; asks for the whole in its second level's voxels, as
//! the volume fits 256³; and only prints the times, as it isn't optimised.

use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;
use tetera_api::instrument::{Instrument, ObjectivesConfig, SensorSize, SimulatorConfig};
use tetera_api::volume::{HEADER, Header, Meta, volume_path};
use tetera_ext::Writer;
use tetera_store::artifact::kinds::VolumeLevel;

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

/// A voxel's width and depth, µm.
const VOXEL_UM: [f64; 2] = [0.25, 0.5];

/// A brick's most voxels.
const MOST: u64 = 512 * 512 * 512;

fn main() -> Fallible<()> {
    let asked = |flag: &str| std::env::args().any(|a| a == flag);
    let smoke = asked("--smoke");
    let size = if smoke {
        [512, 128, 64]
    } else {
        [512, 512, 512]
    };
    let simulator = SimulatorConfig {
        gpu: false,
        sensor: SensorSize::Small,
        ..SimulatorConfig::default()
    };
    let instrument = Arc::new(Instrument::new(&simulator, &ObjectivesConfig::default())?);
    let root = std::env::temp_dir().join(format!("tetera-volume-routes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let runtime = tokio::runtime::Runtime::new()?;
    let result = run(&runtime, &instrument, &root, size, smoke);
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
    size: [u32; 3],
    smoke: bool,
) -> Fallible<()> {
    // Installed, then loaded at the next start, as any extension is.
    let server = Server::start(runtime, instrument, root)?;
    let (status, done) = upload(server.addr, &package()?)?;
    println!("Installed {} {}: {status}", done["id"], done["version"]);
    server.stop(runtime)?;
    let server = Server::start(runtime, instrument, root)?;
    let addr = server.addr;

    // One frame, for the volume to be kept with; then the volume.
    invoke(
        addr,
        "/datasets/create_project",
        json!({ "name": "volumes" }),
    )?;
    invoke(addr, "/camera/start_streaming", json!({}))?;
    let one = json!({ "project": "volumes", "name": "one", "kind": { "kind": "single" } });
    let captured = wait_job(addr, id(&invoke(addr, "/capture/capture", one)?)?)?;
    invoke(addr, "/camera/stop_streaming", json!({}))?;
    let dataset = &captured["result"]["dataset"]["id"];
    let volume = json!({
        "name": "stack", "size": size, "channels": 3, "sample": "u8",
        "pixel_size_um": VOXEL_UM[0], "z_step_um": VOXEL_UM[1], "dataset": dataset,
    });
    let asked = json!({
        "workflow": "fixture.keeps",
        "parameters": { "acts": [{ "planes": volume }] },
    });
    let began = Instant::now();
    let ended = wait_job(addr, id(&invoke(addr, "/workflows/run", asked)?)?)?;
    if ended["state"] != "succeeded" {
        return Err(format!("the workflow ended {ended}").into());
    }
    let id = ended["result"]["result"][0]
        .as_str()
        .ok_or("the workflow made nothing")?
        .to_owned();
    let [w, h, d] = size;
    println!(
        "\n`fixture.keeps` wrote a {w} × {h} × {d} colour volume, artifact {id}, in {:.1} s.",
        began.elapsed().as_secs_f64()
    );

    // What it is.
    let meta: Meta = serde_json::from_slice(&http::download(addr, &volume_path(&id, "meta"))?)?;
    println!(
        "\nGET {}: {} levels",
        volume_path(&id, "meta"),
        meta.levels.len()
    );
    for (k, level) in meta.levels.iter().enumerate() {
        println!("  {k}: {:?} voxels, scale {:?}", level.size, level.scale);
    }
    if meta.levels[0].size != size || meta.channels != 3 {
        return Err(format!("the volume is {meta:?}").into());
    }

    // A slice along each axis through the middle, every voxel against the planes written.
    let middle = size.map(|n| n / 2);
    for (n, axis) in ["x", "y", "z"].into_iter().enumerate() {
        let path = format!("{}?axis={axis}&at={}", volume_path(&id, "slice"), middle[n]);
        let (header, voxels, _) = fetched(addr, &path)?;
        let mut at = [0; 3];
        at[n] = middle[n];
        let mut boxed = size;
        boxed[n] = 1;
        expect(&header, 0, at, boxed)?;
        check_every(&voxels, at, boxed)?;
        println!(
            "The slice along {axis} at {}: {:?} voxels, each as written.",
            middle[n], header.size
        );
    }

    // A brick of the whole, at up to 512³ voxels: the finest level, every voxel.
    let path = format!("{}?voxels={MOST}", volume_path(&id, "brick"));
    let (header, voxels, (on_server, trip)) = fetched(addr, &path)?;
    println!("\nGET {path}\n  {header:?}");
    expect(&header, 0, [0; 3], size)?;
    check_every(&voxels, [0; 3], size)?;
    println!(
        "  {:.0} MB, each voxel as written: {on_server:.0} ms on the server, {trip:.0} ms the round trip.",
        voxels.len() as f64 / 1e6
    );
    if !smoke {
        println!(
            "perf: volume.brick.512 {trip:.1} ms\nperf: volume.brick.512.server {on_server:.1} ms"
        );
    }
    if !smoke && trip > 1_000.0 {
        return Err(format!("a brick of 512³ voxels took {trip:.0} ms, not under 1,000").into());
    }

    // The whole at 256³ voxels, the default, at the finest level that holds it so (in a smoke
    // run, in the second level's voxels); and a box past the edge.
    let count = |level: &VolumeLevel| level.size.iter().map(|&n| u64::from(n)).product::<u64>();
    let (query, budget) = match smoke {
        true => (
            format!("?voxels={}", count(&meta.levels[1])),
            count(&meta.levels[1]),
        ),
        false => (String::new(), 1 << 24),
    };
    let k = meta
        .levels
        .iter()
        .position(|level| count(level) <= budget)
        .ok_or("no level holds the whole in so few voxels")?;
    for (path, at, boxed) in [
        (
            format!("{}{query}", volume_path(&id, "brick")),
            [0; 3],
            meta.levels[k].size,
        ),
        (
            format!(
                "{}?x={}&y={}&z={}&w={w}",
                volume_path(&id, "brick"),
                w - 40,
                h - 30,
                d - 20
            ),
            [w - 40, h - 30, d - 20],
            [40, 30, 20],
        ),
    ] {
        let (header, voxels, (on_server, _)) = fetched(addr, &path)?;
        let level = if at == [0; 3] { k } else { 0 };
        expect(&header, level as u32, at, boxed)?;
        let points = check_points(&meta.levels, level, &voxels, at, boxed)?;
        println!(
            "GET {path}: level {level}, {:?} voxels, {points} points as halving makes them, {on_server:.0} ms.",
            header.size
        );
    }

    server.stop(runtime)?;
    Ok(())
}

/// `GET path`: its header, its voxels, and its time on the server, from `Server-Timing`, and
/// for the round trip, ms.
fn fetched(addr: std::net::SocketAddr, path: &str) -> Fallible<(Header, Vec<u8>, (f64, f64))> {
    let began = Instant::now();
    let (head, body) = http::download_with_head(addr, path)?;
    let trip = began.elapsed().as_secs_f64() * 1e3;
    let server = head
        .lines()
        .find_map(|l| {
            l.to_ascii_lowercase()
                .strip_prefix("server-timing: ")
                .map(str::to_owned)
        })
        .and_then(|t| t.split("dur=").nth(1).and_then(|d| d.trim().parse().ok()))
        .unwrap_or(f64::NAN);
    let header = Header::from_bytes(&body)?;
    Ok((header, body[HEADER..].to_vec(), (server, trip)))
}

/// Refused unless `header` is of level `level`'s box of `size` at `at`, in 8-bit colour.
fn expect(header: &Header, level: u32, at: [u32; 3], size: [u32; 3]) -> Fallible<()> {
    let got = (header.level, header.at, header.size, header.channels);
    if got != (level, at, size, 3) {
        return Err(format!("{header:?}, not level {level}'s {size:?} at {at:?}").into());
    }
    Ok(())
}

/// Refused unless `voxels`, the finest level's box of `size` at `at`, are each as written.
fn check_every(voxels: &[u8], at: [u32; 3], [w, h, d]: [u32; 3]) -> Fallible<()> {
    let mut k = 0;
    for z in at[2]..at[2] + d {
        for y in at[1]..at[1] + h {
            for x in at[0]..at[0] + w {
                for c in 0..3 {
                    let want = ((x + 2 * y + 3 * z + 85 * c) % 256) as u8;
                    if voxels.get(k) != Some(&want) {
                        return Err(format!(
                            "({x}, {y}, {z}) channel {c}: {:?}, not {want}",
                            voxels.get(k)
                        )
                        .into());
                    }
                    k += 1;
                }
            }
        }
    }
    match k == voxels.len() {
        true => Ok(()),
        false => Err(format!("{} samples, not {k}", voxels.len()).into()),
    }
}

/// Checks `voxels`, level `level`'s box of `size` at `from`, at its 8 corners and middle, against
/// halving: how many points.
fn check_points(
    levels: &[VolumeLevel],
    level: usize,
    voxels: &[u8],
    from: [u32; 3],
    [w, h, d]: [u32; 3],
) -> Fallible<usize> {
    let corner = |i: u32| {
        [
            (w - 1) * (i & 1),
            (h - 1) * (i >> 1 & 1),
            (d - 1) * (i >> 2),
        ]
    };
    let points: Vec<[u32; 3]> = (0..8).map(corner).chain([[w / 2, h / 2, d / 2]]).collect();
    for [x, y, z] in &points {
        let k = 3 * ((*z as usize * h as usize + *y as usize) * w as usize + *x as usize);
        let at = [from[0] + x, from[1] + y, from[2] + z];
        let want: Vec<u8> = (0..3).map(|c| voxel(levels, level, at, c)).collect();
        if voxels[k..k + 3] != want[..] {
            return Err(format!(
                "level {level} at {at:?}: {:?}, not {want:?}",
                &voxels[k..k + 3]
            )
            .into());
        }
    }
    Ok(points.len())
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

/// A job's ID, as an action gives it.
fn id(job: &Value) -> Fallible<&str> {
    Ok(job["id"]
        .as_str()
        .ok_or_else(|| format!("not a job: {job}"))?)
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
