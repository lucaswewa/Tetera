//! Histo scan (P3.09b′, P3.09b″): `ext-histo`'s `histo.scan` on the virtual instrument, a slide from its
//! rectangle to a stitched picture of each region of its tissue, against the simulator's truth,
//! and shown on a page from the whole slide down to its nuclei: Checkpoint D's run.
//!
//! 1. `ext-histo` installed, and 10× calibrated: the dark, the flat, the pixel and the angle,
//!    the colour.
//! 2. The section loaded again with a stronger surface than the simulator's own, as
//!    `histo-overview`'s: tilted 2 µm a mm in x and −1 in y, and bowed 6 µm over a σ of 8 mm
//!    about (8,000, 5,000) µm. For the full run, in two pieces with glass about and between
//!    them (P3.09b″): about (5,000, 6,000) µm, 5 × 6 mm, and (10,000, 6,000) µm, 3 × 5 mm.
//! 3. A rectangle of 10 × 8 mm from (2,000, 2,000) µm, its focus found once, by autofocus, at
//!    the tissue nearest its middle.
//! 4. `histo.scan` over it: its overview binned 2 × 2, its pixel 10 µm, and its focus map at 16
//!    points; then, a region at a time, the tiles over the tissue at 10 % overlap, unbinned, each
//!    at the map's z, and their stitch. Its progress is printed as it goes.
//! 5. The tiles taken, against the whole grid's: fewer. The smoke run keeps the section whole,
//!    its window chosen on the whole section's tissue, two fifths of it.
//! 6. Each tile's z against the truth's focus, the section's middle, at the tissue nearest the
//!    tile's middle within its field: within a quarter of the depth of field.
//! 7. Each region's tiles, as the stitch placed them, against where the simulator says each
//!    truly was: within a pixel, those in a pair the stitch used.
//! 8. The page, `deep-zoom.html`, served on a port the system picks with the service behind it:
//!    the slide beneath, and each region's mosaic over it, placed by its corner on the stage and
//!    its geometry. `-- --page` holds it open until Enter, for a look in a browser: Checkpoint
//!    D's.
//!
//! Run it with `cargo run --release -p tetera-api --features cuda --example histo-scan`, for the
//! MIChrome 20's 5,472 × 3,648 on the GPU. `-- --smoke` takes 0.6 × 0.27 mm, two fifths of it
//! tissue, on a 912 × 608 sensor on the CPU, its pixel 5 µm, at the truth's focus rather than
//! autofocus's, and its focus map at 1 point searched ±1 depth of field, so that it keeps within
//! the gate's two minutes unoptimised.

use serde_json::{Value, json};
use std::net::SocketAddr;
use std::time::{Duration, Instant};
use tetera_api::instrument::Instrument;
use tetera_api::zoom::dzi_path;

#[allow(
    dead_code,
    reason = "the example takes what it needs of the loader's library builder"
)]
#[path = "../../tetera-ext/src/tests/libraries.rs"]
mod libraries;

#[allow(dead_code, reason = "each example takes what it needs of the helpers")]
#[path = "http/mod.rs"]
mod http;
use http::{Fallible, download, focus, get, invoke, nearest_tissue};

#[allow(dead_code, reason = "each example takes what it needs of the helpers")]
#[path = "stitched/mod.rs"]
mod stitched;
use stitched::job;

/// The page, written without a library, given layers (P3.09b′).
const PAGE: &str = include_str!("deep-zoom.html");

/// The most a tile's z misses the truth's focus by, in depths of field.
const MISS: f64 = 0.25;

/// The most a tile on tissue is off its truth, stitched, pixels.
const OFF: f64 = 1.0;

/// What a run covers: the rectangle's corners, µm; the overview's pixel, µm; how many focus
/// points; and how far each point's search reaches, in depths of field, the stock search's if
/// none.
struct Plan {
    rect: [f64; 4],
    pixel: f64,
    focus_points: u32,
    focus_range: Option<f64>,
}

fn main() -> Fallible<()> {
    let smoke = std::env::args().any(|a| a == "--smoke");
    let hold = std::env::args().any(|a| a == "--page");
    let instrument = stitched::instrument(smoke)?;
    let root = std::env::temp_dir().join(format!("tetera-histo-scan-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let runtime = tokio::runtime::Runtime::new()?;
    let result = (|| {
        let server = stitched::serve_with(&runtime, &instrument, &root, &["ext-histo"])?;
        let result = scan(server.addr, &instrument, smoke, hold);
        let stopped = server.stop(&runtime);
        result.and(stopped)
    })();
    println!(
        "Its data root held {:.2} GB; removed.",
        held(&root) as f64 / 1e9
    );
    let _ = std::fs::remove_dir_all(&root);
    result?;
    if smoke {
        println!("\nsmoke: ok");
    }
    Ok(())
}

/// `n` `thing`s, in words: "1 region", "2 regions".
fn count(n: usize, thing: &str) -> String {
    format!("{n} {thing}{}", if n == 1 { "" } else { "s" })
}

/// The bytes the files under `path` hold.
fn held(path: &std::path::Path) -> u64 {
    std::fs::read_dir(path).map_or(0, |entries| {
        entries
            .flatten()
            .map(|e| match e.file_type() {
                Ok(t) if t.is_dir() => held(&e.path()),
                Ok(_) => e.metadata().map_or(0, |m| m.len()),
                Err(_) => 0,
            })
            .sum()
    })
}

/// The scan over the plan's rectangle, checked against the truth, and its page.
fn scan(addr: SocketAddr, instrument: &Instrument, smoke: bool, hold: bool) -> Fallible<()> {
    stitched::calibrate(addr, smoke)?;
    let surface = json!({
        "tilt_um_per_mm": [2.0, -1.0], "bow_um": 6.0, "bow_width_mm": 8.0,
        "bow_centre_um": [8_000.0, 5_000.0],
    });
    let mut sample = json!({ "seed": 7, "surface": surface });
    if !smoke {
        sample["pieces"] = pieces();
    }
    invoke(addr, "/simulation/load", sample)?;
    let plan = if smoke {
        Plan {
            rect: [SMOKE[0], SMOKE[1], SMOKE[0] + 600.0, SMOKE[1] + 270.0],
            pixel: 5.0,
            focus_points: 1,
            focus_range: Some(1.0),
        }
    } else {
        Plan {
            rect: [2_000.0, 2_000.0, 12_000.0, 10_000.0],
            pixel: 10.0,
            focus_points: 16,
            focus_range: None,
        }
    };
    let [x0, y0, x1, y1] = plan.rect;
    let middle = [f64::midpoint(x0, x1), f64::midpoint(y0, y1)];
    let at = nearest_tissue(addr, middle)?;
    let z = if smoke {
        focus(addr, at[0], at[1])?
    } else {
        let here = get(addr, "/stage/position")?["z"].as_f64().ok_or("no z")?;
        invoke(
            addr,
            "/stage/move_to",
            json!({ "x": at[0], "y": at[1], "z": here }),
        )?;
        let found = job(addr, "/autofocus/autofocus", json!({}))?;
        found["focus"]["z"]
            .as_f64()
            .ok_or_else(|| format!("no focus at {at:?}: {found}"))?
    };
    println!(
        "\nThe section tilted 2 µm a mm in x and −1 in y, and bowed 6 µm over a σ of 8 mm about (8,000, 5,000) µm. A rectangle of {:.2} × {:.2} mm from ({x0}, {y0}) µm; the focus found at ({:.0}, {:.0}) µm, the tissue nearest its middle: {z:.2} µm.",
        (x1 - x0) / 1e3,
        (y1 - y0) / 1e3,
        at[0],
        at[1]
    );

    invoke(
        addr,
        "/datasets/create_project",
        json!({ "name": "Example" }),
    )?;
    let began = Instant::now();
    let asked = json!({ "overview": {
        "project": "Example", "name": "a slide",
        "x0": x0, "y0": y0, "x1": x1, "y1": y1, "z": z,
        "binning": 2, "pixel_um": plan.pixel, "focus_points": plan.focus_points,
        "focus_range": plan.focus_range,
    } });
    let result = run_long(addr, "histo.scan", asked)?;
    let took = began.elapsed().as_secs_f64();
    let overview = &result["overview"];
    let regions = result["regions"].as_array().ok_or("no regions")?;
    let (taken, grid) = (
        result["tiles"].as_u64().ok_or("no tiles")?,
        result["grid"].as_u64().ok_or("no grid")?,
    );
    println!(
        "Scanned in {:.1} min: the overview's {} × {} tiles binned 2 × 2, its tissue {:.1} % of the rectangle in {}, and its focus map a {} through {} of {} points; then {taken} tiles over the tissue, of {grid} in the whole grid, {:.0} %.",
        took / 60.0,
        overview["tiles"][0],
        overview["tiles"][1],
        100.0 * overview["tissue_share"].as_f64().unwrap_or(f64::NAN),
        count(regions.len(), "region"),
        overview["focus"]["kind"].as_str().unwrap_or("?"),
        overview["focus"]["used"],
        overview["focus"]["points"],
        100.0 * taken as f64 / grid as f64,
    );
    if taken == 0 || taken >= grid {
        return Err(
            format!("{taken} tiles taken, of {grid}: more than none, fewer than all").into(),
        );
    }
    let depth = overview["focus"]["depth_of_field_um"]
        .as_f64()
        .ok_or("no depth of field")?;
    let sensor = instrument.compute().sensor;
    let (mut misses, mut glass, mut worst) = (Vec::new(), 0, 0.0f64);
    for region in regions {
        if region["tiles"] == 0 {
            println!(
                "  Region {}: no tile's field over its tissue.",
                region["region"]
            );
            continue;
        }
        let dataset = region["dataset"]
            .as_str()
            .ok_or("a region without its dataset")?;
        let pixel = region["pixel_size_um"].as_f64().ok_or("no pixel")?;
        let field = sensor.map(|s| f64::from(s) * pixel);
        for at in positions(addr, dataset)? {
            match miss(addr, at, field)? {
                Some(m) => misses.push(m),
                None => glass += 1,
            }
        }
        let placed = stitched::placed(addr, instrument, dataset, region)?;
        let [stitched, stage] = placed.worst();
        worst = worst.max(stitched);
        println!(
            "  Region {} at x {:.0} to {:.0}, y {:.0} to {:.0} µm: {} tiles, a mosaic of {} × {}; of its pairs {} used, {} unsure and {} missed. Its {} tiles on tissue within {stitched:.2} pixel of their truths, stitched; within {stage:.2} where the stage put them.",
            region["region"],
            region["x"][0].as_f64().unwrap_or(f64::NAN),
            region["x"][1].as_f64().unwrap_or(f64::NAN),
            region["y"][0].as_f64().unwrap_or(f64::NAN),
            region["y"][1].as_f64().unwrap_or(f64::NAN),
            region["tiles"],
            region["size"][0],
            region["size"][1],
            region["used"],
            region["unsure"],
            region["missed"],
            placed.on_tissue.len(),
        );
    }
    let most = misses.iter().copied().fold(0.0, f64::max);
    println!(
        "Each tile's z against the truth's focus at the tissue nearest its middle: {} tiles within {most:.2} µm, {:.2} of the depth of field, {depth:.2} µm; {glass} with no tissue in its field by the truth.",
        misses.len(),
        most / depth
    );
    if most > MISS * depth {
        return Err(format!(
            "a tile {most:.2} µm off the truth's focus, more than a quarter of the depth of field, {:.2} µm",
            MISS * depth
        )
        .into());
    }
    if worst > OFF {
        return Err(format!("a tile on tissue {worst:.2} pixel off its truth, stitched").into());
    }
    page(addr, &result, sensor, hold)
}

/// The full run's section, in two pieces within its rectangle (P3.09b″): about (5,000, 6,000)
/// µm, 5 × 6 mm, and about (10,000, 6,000) µm, 3 × 5 mm, with 1 mm of glass between them, less
/// their edges' wandering.
fn pieces() -> Value {
    json!([
        { "centre_um": [5_000.0, 6_000.0], "radii_um": [2_500.0, 3_000.0] },
        { "centre_um": [10_000.0, 6_000.0], "radii_um": [1_500.0, 2_500.0] },
    ])
}

/// Where the smoke run's rectangle, 0.6 × 0.27 mm, starts, µm: the truth's tissue is two fifths
/// of it, in its left two thirds, so that its one region takes 2 × 2 tiles of the 3 × 2 that
/// cover the rectangle.
const SMOKE: [f64; 2] = [3_800.0, 2_000.0];

/// Workflow `id` run with `parameters`, to its end, within an hour: its result. Its progress is
/// printed when it says something new, at most every 5 s.
fn run_long(addr: SocketAddr, id: &str, parameters: Value) -> Fallible<Value> {
    let asked = json!({ "workflow": id, "parameters": parameters });
    let run = invoke(addr, "/workflows/run", asked)?;
    let job = run["id"].as_str().ok_or("not a job")?.to_owned();
    let until = Instant::now() + Duration::from_secs(3_600);
    let (mut said, mut when) = (String::new(), Instant::now());
    while Instant::now() < until {
        let got = invoke(addr, "/jobs/get", json!({ "id": job }))?;
        match got["state"].as_str() {
            Some("succeeded") => {
                for line in got["log"].as_array().into_iter().flatten() {
                    println!("  {}", line["text"].as_str().unwrap_or(""));
                }
                return Ok(got["result"]["result"].clone());
            }
            Some("failed" | "cancelled") => return Err(format!("{id} ended {got}").into()),
            _ => {}
        }
        let message = got["message"].as_str().unwrap_or("");
        if message != said && when.elapsed() >= Duration::from_secs(5) {
            let done = got["progress"].as_f64().unwrap_or(0.0);
            println!("  {:>3.0} %: {message}", 100.0 * done);
            (said, when) = (message.to_owned(), Instant::now());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Err(format!("job {job} didn't end in an hour").into())
}

/// Where the stage was for each of dataset `dataset`'s frames, µm.
fn positions(addr: SocketAddr, dataset: &str) -> Fallible<Vec<[f64; 3]>> {
    let of = json!({ "id": dataset, "count": 1000 });
    let got = invoke(addr, "/datasets/frames", of)?;
    let frames = got.as_array().ok_or("the dataset's frames")?;
    frames
        .iter()
        .map(|f| {
            let p = &f["meta"]["position"];
            match (p["x"].as_f64(), p["y"].as_f64(), p["z"].as_f64()) {
                (Some(x), Some(y), Some(z)) => Ok([x, y, z]),
                _ => Err(format!("a frame without its position: {f}").into()),
            }
        })
        .collect()
}

/// How far a tile's z, `at`'s, misses the truth's focus at the tissue nearest its middle
/// within its `field`, on a grid of 11 points across it: none if the truth has no tissue there.
fn miss(addr: SocketAddr, [x, y, z]: [f64; 3], field: [f64; 2]) -> Fallible<Option<f64>> {
    let step = field[0] / 10.0;
    let region = json!({
        "x": [x - field[0] / 2.0, x + field[0] / 2.0],
        "y": [y - field[1] / 2.0, y + field[1] / 2.0],
    });
    let truth = invoke(
        addr,
        "/simulation/ground_truth",
        json!({ "region": region, "step": step, "nuclei": false }),
    )?;
    let along = truth["size"][0].as_u64().ok_or("no size")? as usize;
    let tissue = truth["tissue"].as_array().ok_or("no tissue")?;
    let middle = truth["middle_z_um"].as_array().ok_or("no focus")?;
    let nearest = (0..tissue.len())
        .filter(|&i| tissue[i].as_f64().is_some_and(|t| t >= 0.5))
        .min_by(|&a, &b| {
            let d = |i: usize| {
                let px = x - field[0] / 2.0 + (i % along) as f64 * step;
                let py = y - field[1] / 2.0 + (i / along) as f64 * step;
                (px - x).hypot(py - y)
            };
            d(a).total_cmp(&d(b))
        });
    Ok(nearest
        .and_then(|i| middle[i].as_f64())
        .map(|m| (z - m).abs()))
}

/// The page, with the service at `addr` behind it: the slide beneath, each region's mosaic over
/// it, placed by its corner on the stage and its geometry, its tiles of `sensor` pixels. Held
/// open until Enter if `hold`.
fn page(addr: SocketAddr, result: &Value, sensor: [u32; 2], hold: bool) -> Fallible<()> {
    let slide = result["slide"].as_str().ok_or("no slide")?;
    let overview = &result["overview"]["overview"];
    let origin: [f64; 2] = serde_json::from_value(overview["origin_um"].clone())?;
    let pixel = overview["pixel_um"].as_f64().ok_or("no pixel")?;
    let size: [f64; 2] = serde_json::from_value(overview["size"].clone())?;
    let mut ids = vec![slide.to_owned()];
    let mut address = format!("/?dzi={}", dzi_path(slide));
    for region in result["regions"].as_array().ok_or("no regions")? {
        if region["tiles"] == 0 {
            continue;
        }
        let mosaic = region["mosaic"]
            .as_str()
            .ok_or("a region without its mosaic")?;
        let corner: [f64; 2] = serde_json::from_value(region["corner_um"].clone())?;
        let [[a, b], [c, d]]: [[f64; 2]; 2] =
            serde_json::from_value(region["camera_to_stage"].clone())?;
        let [w, h]: [f64; 2] = serde_json::from_value(region["size"].clone())?;
        // From the mosaic's pixels to the slide's: on the stage by the geometry, from its corner.
        let at = [
            a / pixel,
            c / pixel,
            b / pixel,
            d / pixel,
            (corner[0] - origin[0]) / pixel,
            (corner[1] - origin[1]) / pixel,
        ];
        // Its corners on the slide, which they lie within, give or take a field.
        let margin = f64::from(sensor[0].max(sensor[1])) * a.hypot(c) / pixel;
        for [u, v] in [[0.0, 0.0], [w, 0.0], [0.0, h], [w, h]] {
            let p = [at[0] * u + at[2] * v + at[4], at[1] * u + at[3] * v + at[5]];
            if (0..2).any(|k| p[k] < -margin || p[k] > size[k] + margin) {
                return Err(format!(
                    "region {}'s corner ({u}, {v}) at {p:?} on a slide of {size:?}",
                    region["region"]
                )
                .into());
            }
        }
        let placed: Vec<String> = at.iter().map(|v| format!("{v:.6}")).collect();
        address.push_str(&format!(
            "&dzi={}&at={}",
            dzi_path(mosaic),
            placed.join(",")
        ));
        ids.push(mosaic.to_owned());
    }
    let page = http::serve_page(addr, PAGE)?;
    if download(page, "/")? != PAGE.as_bytes() {
        return Err("the page's server doesn't serve the page".into());
    }
    for id in &ids {
        let dzi = String::from_utf8(download(page, &dzi_path(id))?)?;
        if !dzi.contains("<Image") {
            return Err(format!("{id}'s DZI file through the page: {dzi}").into());
        }
    }
    println!(
        "\nThe page, the slide and its {} over it: http://localhost:{}{address}",
        count(ids.len() - 1, "region"),
        page.port()
    );
    if hold {
        println!("Open it in a browser; Enter ends.");
        std::io::stdin().read_line(&mut String::new())?;
    }
    Ok(())
}
