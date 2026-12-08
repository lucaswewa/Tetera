//! Histo overview (P3.09a, P3.09a′): `ext-histo`'s `histo.overview` on the virtual instrument,
//! a slide's rectangle in one binned pass, and the tissue it finds and its focus map against
//! the simulator's truth.
//!
//! 1. `ext-histo` installed, and 10× calibrated: the dark, the live view's and each of the
//!    camera's modes at 12 bits, so that a binned frame has its own; the flat; the pixel and
//!    the angle; the colour.
//! 2. The section loaded again with a stronger surface than the simulator's own: tilted 2 µm a
//!    mm in x and −1 in y, and bowed 6 µm over a σ of 8 mm about (8,000, 5,000) µm.
//! 3. A rectangle of 10 × 8 mm from (2,000, 2,000) µm. The focus found once, by autofocus, at
//!    the tissue nearest its middle, by the ground truth's mask (P3.05a′).
//! 4. `histo.overview` over it at that z, binned 2 × 2, its pixel 10 µm, and its focus map at
//!    16 points.
//! 5. Its `tissue`, read back, against the ground truth's tissue over the rectangle on a grid
//!    20 µm apart from the middle of its first pixel, tissue where the truth's is a half or
//!    more: they agree at 95 % of its points or more. The truth's tissue holds fat and the
//!    lumens of vessels and glands, which take little or no stain: the overview finds them by
//!    what is about them, its closing and its holes filled.
//! 6. Its `focus_map`, read back, against the ground truth's focus, the section's middle, on a
//!    grid 100 µm apart, where the truth has tissue: within a quarter of the depth of field at
//!    every point. And what the overview's one z would miss by.
//!
//! Run it with `cargo run --release -p tetera-api --features cuda --example histo-overview`, for
//! the MIChrome 20's 5,472 × 3,648 on the GPU. `-- --smoke` takes 0.6 × 0.4 mm on a 912 × 608
//! sensor on the CPU, its pixel 5 µm, at the truth's focus rather than autofocus's, and its
//! focus map at 3 points, each searched ±1 depth of field, so that it keeps within the gate's
//! two minutes unoptimised: there, each frame takes some 2 s to draw on the CPU, and the stock
//! search's 26 frames would take a minute a point. Its rectangle rises by under 1 µm.

use serde_json::{Value, json};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;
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
use http::{Fallible, focus, get, invoke};

#[allow(dead_code, reason = "each example takes what it needs of the helpers")]
#[path = "stitched/mod.rs"]
mod stitched;
use stitched::job;

/// The least share of the truth's points the overview's tissue agrees with.
const AGREE: f64 = 0.95;

/// The most the focus map misses the truth by, in depths of field.
const MISS: f64 = 0.25;

/// What a run covers: the rectangle's corners, µm; the overview's pixel, µm; the truth's step
/// for the tissue and for the focus, µm; how many focus points; and how far each point's
/// search reaches, in depths of field, the stock search's if none.
struct Plan {
    rect: [f64; 4],
    pixel: f64,
    step: f64,
    focus_step: f64,
    focus_points: u32,
    focus_range: Option<f64>,
}

fn main() -> Fallible<()> {
    let smoke = std::env::args().any(|a| a == "--smoke");
    let instrument = stitched::instrument(smoke)?;
    let root = std::env::temp_dir().join(format!("tetera-histo-overview-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let runtime = tokio::runtime::Runtime::new()?;
    let result = (|| {
        let server = stitched::serve_with(&runtime, &instrument, &root, &["ext-histo"])?;
        let result = overview(server.addr, &root, smoke);
        let stopped = server.stop(&runtime);
        result.and(stopped)
    })();
    let _ = std::fs::remove_dir_all(&root);
    result?;
    if smoke {
        println!("\nsmoke: ok");
    }
    Ok(())
}

/// The overview over the plan's rectangle, its tissue against the truth's.
fn overview(addr: SocketAddr, root: &Path, smoke: bool) -> Fallible<()> {
    stitched::calibrate(addr, smoke)?;
    let surface = json!({
        "tilt_um_per_mm": [2.0, -1.0], "bow_um": 6.0, "bow_width_mm": 8.0,
        "bow_centre_um": [8_000.0, 5_000.0],
    });
    invoke(
        addr,
        "/simulation/load",
        json!({ "seed": 7, "surface": surface }),
    )?;
    let plan = if smoke {
        Plan {
            rect: [4_000.0, 4_000.0, 4_600.0, 4_400.0],
            pixel: 5.0,
            step: 10.0,
            focus_step: 20.0,
            focus_points: 3,
            focus_range: Some(1.0),
        }
    } else {
        Plan {
            rect: [2_000.0, 2_000.0, 12_000.0, 10_000.0],
            pixel: 10.0,
            step: 20.0,
            focus_step: 100.0,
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
        "\nThe section tilted 2 µm a mm in x and −1 in y, and bowed 6 µm over a σ of 8 mm about (8,000, 5,000) µm. A rectangle of {:.1} × {:.1} mm from ({x0}, {y0}) µm; the focus found at ({:.0}, {:.0}) µm, the tissue nearest its middle: {z:.2} µm.",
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
    let asked = json!({
        "project": "Example", "name": "an overview",
        "x0": x0, "y0": y0, "x1": x1, "y1": y1, "z": z,
        "binning": 2, "pixel_um": plan.pixel, "focus_points": plan.focus_points,
        "focus_range": plan.focus_range,
    });
    let result = stitched::workflow(addr, "histo.overview", asked)?;
    let took = began.elapsed().as_secs_f64();
    let tiles = &result["tiles"];
    let size: Vec<usize> = result["overview"]["size"]
        .as_array()
        .ok_or("no size")?
        .iter()
        .filter_map(|v| v.as_u64().map(|n| n as usize))
        .collect();
    let regions = result["regions"].as_array().ok_or("no regions")?;
    println!(
        "The overview and its focus map in {took:.1} s: {} × {} tiles binned 2 × 2, {} × {} pixels of {} µm. Tissue {:.1} % of it, above an optical density of {:.3}, the glass's light {}; {} regions.",
        tiles[0],
        tiles[1],
        size[0],
        size[1],
        plan.pixel,
        100.0 * result["tissue_share"].as_f64().unwrap_or(f64::NAN),
        result["level"].as_f64().unwrap_or(f64::NAN),
        result["glass"],
        regions.len()
    );
    for (n, r) in regions.iter().enumerate().take(8) {
        println!(
            "  {}: x {:.0} to {:.0}, y {:.0} to {:.0} µm, {:.2} mm² of tissue",
            n + 1,
            r["x"][0].as_f64().unwrap_or(f64::NAN),
            r["x"][1].as_f64().unwrap_or(f64::NAN),
            r["y"][0].as_f64().unwrap_or(f64::NAN),
            r["y"][1].as_f64().unwrap_or(f64::NAN),
            r["tissue_um2"].as_f64().unwrap_or(f64::NAN) / 1e6
        );
    }

    let dataset = result["dataset"].as_str().ok_or("no dataset")?;
    let id = result["artifacts"][1]
        .as_str()
        .ok_or("no tissue artifact")?;
    let mask = tissue_mask(addr, root, dataset, id)?;
    if mask.len() != size[0] * size[1] {
        return Err(format!(
            "a mask of {} pixels, not {} × {}",
            mask.len(),
            size[0],
            size[1]
        )
        .into());
    }
    let (agree, [missed, extra], points) = judge(addr, &plan, &mask, size[0], size[1])?;
    println!(
        "Against the truth's tissue at {points} points {} µm apart: they agree at {:.2} %; tissue the overview calls glass {:.2} %, glass it calls tissue {:.2} %.",
        plan.step,
        100.0 * agree,
        100.0 * missed,
        100.0 * extra
    );
    if agree < AGREE {
        return Err(format!(
            "the overview agrees with the truth at {:.2} % of its points, under {:.0} %",
            100.0 * agree,
            100.0 * AGREE
        )
        .into());
    }
    focus_map(addr, root, &plan, &result, z, size)
}

/// The run's focus map against the truth's focus over tissue: within [`MISS`] of the depth of
/// field at every point; and what the overview's one `z` would miss by.
fn focus_map(
    addr: SocketAddr,
    root: &Path,
    plan: &Plan,
    result: &Value,
    z: f64,
    size: Vec<usize>,
) -> Fallible<()> {
    let focus = &result["focus"];
    let depth = focus["depth_of_field_um"]
        .as_f64()
        .ok_or_else(|| format!("no depth of field: {focus}"))?;
    println!(
        "The focus map: a {} through {} of {} points, {} without a focus and {} dropped; they miss it by {:.2} µm, root mean square. The depth of field is {depth:.2} µm.",
        focus["kind"].as_str().unwrap_or("?"),
        focus["used"],
        focus["points"],
        focus["skipped"],
        focus["dropped"],
        focus["rms_um"].as_f64().unwrap_or(f64::NAN)
    );
    let dataset = result["dataset"].as_str().ok_or("no dataset")?;
    let id = result["artifacts"][4]
        .as_str()
        .ok_or("no focus_map artifact")?;
    let zs: Vec<f32> = artifact(addr, root, dataset, id)?;
    let [width, height] = [size[0], size[1]];
    if zs.len() != width * height {
        return Err(format!("a focus map of {} pixels, not {width} × {height}", zs.len()).into());
    }
    let [x0, y0, x1, y1] = plan.rect;
    let half = plan.pixel / 2.0;
    let region = json!({ "x": [x0 + half, x1], "y": [y0 + half, y1] });
    let truth = invoke(
        addr,
        "/simulation/ground_truth",
        json!({ "region": region, "step": plan.focus_step, "nuclei": false }),
    )?;
    let along = truth["size"][0].as_u64().ok_or("no size")? as usize;
    let tissue = truth["tissue"].as_array().ok_or("no tissue")?;
    let middle = truth["middle_z_um"].as_array().ok_or("no focus")?;
    let (mut misses, mut flat) = (Vec::new(), Vec::new());
    for (i, (t, m)) in tissue.iter().zip(middle).enumerate() {
        let (Some(t), Some(m)) = (t.as_f64(), m.as_f64()) else {
            continue;
        };
        if t < 0.5 {
            continue;
        }
        let (x, y) = (
            half + (i % along) as f64 * plan.focus_step,
            half + (i / along) as f64 * plan.focus_step,
        );
        let col = ((x / plan.pixel) as usize).min(width - 1);
        let row = ((y / plan.pixel) as usize).min(height - 1);
        misses.push((f64::from(zs[row * width + col]) - m).abs());
        flat.push((z - m).abs());
    }
    if misses.is_empty() {
        return Err("no point of the truth's has tissue".into());
    }
    let worst = |v: &[f64]| v.iter().copied().fold(0.0, f64::max);
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    println!(
        "Against the truth's focus at {} points of tissue {} µm apart: the map misses by {:.2} µm at most, {:.2} on average, {:.2} of the depth of field at most; the overview's one z would miss by {:.2} µm at most, {:.2} on average.",
        misses.len(),
        plan.focus_step,
        worst(&misses),
        mean(&misses),
        worst(&misses) / depth,
        worst(&flat),
        mean(&flat)
    );
    if worst(&misses) > MISS * depth {
        return Err(format!(
            "the focus map misses the truth by {:.2} µm, more than a quarter of the depth of field, {:.2} µm",
            worst(&misses),
            MISS * depth
        )
        .into());
    }
    Ok(())
}

/// The truth's tissue on a grid `step` µm apart over the rectangle `[x0, y0, x1, y1]`: its
/// width, and its points row by row from the least y.
fn truth(addr: SocketAddr, [x0, y0, x1, y1]: [f64; 4], step: f64) -> Fallible<(usize, Vec<f64>)> {
    let region = json!({ "x": [x0, x1], "y": [y0, y1] });
    let truth = invoke(
        addr,
        "/simulation/ground_truth",
        json!({ "region": region, "step": step, "nuclei": false }),
    )?;
    let width = truth["size"][0]
        .as_u64()
        .ok_or_else(|| format!("no size: {truth}"))? as usize;
    let tissue: Vec<f64> = truth["tissue"]
        .as_array()
        .ok_or("no mask")?
        .iter()
        .filter_map(Value::as_f64)
        .collect();
    Ok((width, tissue))
}

/// The tissue nearest `middle`, on the truth's grid 50 µm apart within 1 mm of it: wholly
/// tissue, so that autofocus has something to find.
fn nearest_tissue(addr: SocketAddr, middle: [f64; 2]) -> Fallible<[f64; 2]> {
    let [mx, my] = middle;
    let step = 50.0;
    let (width, tissue) = truth(
        addr,
        [mx - 1_000.0, my - 1_000.0, mx + 1_000.0, my + 1_000.0],
        step,
    )?;
    (0..tissue.len())
        .filter(|&i| tissue[i] >= 0.99)
        .map(|i| {
            let x = mx - 1_000.0 + (i % width) as f64 * step;
            let y = my - 1_000.0 + (i / width) as f64 * step;
            [x, y]
        })
        .min_by(|a, b| {
            let d = |p: &[f64; 2]| (p[0] - mx).hypot(p[1] - my);
            d(a).total_cmp(&d(b))
        })
        .ok_or_else(|| format!("no tissue within 1 mm of {middle:?}").into())
}

/// The `tissue` artifact `id` of dataset `dataset`: its pixels, row by row, tissue or not.
fn tissue_mask(addr: SocketAddr, root: &Path, dataset: &str, id: &str) -> Fallible<Vec<bool>> {
    let samples: Vec<u8> = artifact(addr, root, dataset, id)?;
    Ok(samples.iter().map(|&s| s == 255).collect())
}

/// The picture of artifact `id` of dataset `dataset`: its samples, row by row.
fn artifact<T: zarrs::array::ElementOwned>(
    addr: SocketAddr,
    root: &Path,
    dataset: &str,
    id: &str,
) -> Fallible<Vec<T>> {
    let got = invoke(addr, "/datasets/get", json!({ "id": dataset }))?;
    let path = got["info"]["path"].as_str().ok_or("no path")?;
    let image = root
        .join("data")
        .join(path)
        .join("artifacts")
        .join(id)
        .join("image.ome.zarr");
    let store = Arc::new(FilesystemStore::new(&image)?);
    let array = Array::open(store, "/0")?;
    let all = ArraySubset::new_with_shape(array.shape().to_vec());
    Ok(array.retrieve_array_subset(&all)?)
}

/// The overview's `mask`, `width` × `height`, against the truth's tissue on its grid from the
/// middle of the overview's first pixel, so that each point is the middle of a pixel when the
/// step is a whole number of pixels: the share they agree at; the shares of the points of
/// tissue it calls glass, and of glass it calls tissue; and how many points.
fn judge(
    addr: SocketAddr,
    plan: &Plan,
    mask: &[bool],
    width: usize,
    height: usize,
) -> Fallible<(f64, [f64; 2], usize)> {
    let [x0, y0, x1, y1] = plan.rect;
    let half = plan.pixel / 2.0;
    let (along, tissue) = truth(addr, [x0 + half, y0 + half, x1, y1], plan.step)?;
    let (mut agree, mut missed, mut extra) = (0, 0, 0);
    for (i, &t) in tissue.iter().enumerate() {
        let (x, y) = (
            half + (i % along) as f64 * plan.step,
            half + (i / along) as f64 * plan.step,
        );
        let col = ((x / plan.pixel) as usize).min(width - 1);
        let row = ((y / plan.pixel) as usize).min(height - 1);
        let (truly, found) = (t >= 0.5, mask[row * width + col]);
        match (truly, found) {
            (a, b) if a == b => agree += 1,
            (true, false) => missed += 1,
            _ => extra += 1,
        }
    }
    let n = tissue.len().max(1) as f64;
    Ok((
        f64::from(agree) / n,
        [f64::from(missed) / n, f64::from(extra) / n],
        tissue.len(),
    ))
}
