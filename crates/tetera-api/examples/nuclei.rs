//! Object recognition (P3.08): `ext-py-nuclei`'s `nuclei.find` in a batch, on frames of the
//! virtual instrument at 20× and 50× through `raw-to-colour`, its nuclei against the
//! simulator's ground truth (P3.05a′).
//!
//! 1. `ext-py-nuclei` is installed: uv makes its environment, from the network the first
//!    time.
//! 2. A field near the simulator's start that is all tissue, at 20×'s size.
//! 3. At each magnification: the objective fitted, and calibrated as `raw-to-colour` needs, the
//!    dark and the flat on the blank slide; the section back, autofocus on the field, and a
//!    frame of it. A recipe of `raw-to-colour` then the node, given the dataset's pixel, saved,
//!    and run in a batch over the frame, whole; its table read back.
//! 4. The truth's nuclei placed on the frame. Those in focus, their centres within half a depth
//!    of field of the focal plane (λ / NA², λ 0.55 µm), matched with those found, within 4 µm,
//!    the nearest pairs first; those within 4 µm of the frame's edge left out. A nucleus found
//!    that matches none of the truth's, in focus or not, is a false one. F1 must be 0.8 or
//!    more, and the median area of those found within 25 % of their matches', πab.
//! 5. The batch's time at each magnification, as `perf:` lines for `cargo xtask perf` (P3.10).
//!
//! Run it with `cargo run --release -p tetera-api --features cuda --example nuclei`, for the
//! MIChrome 20's 5,472 × 3,648 on the GPU; it needs uv. `-- --smoke` runs only with
//! `TETERA_PYTHON=1`, on a 96 × 72 sensor on the CPU: its frames hold too few nuclei to judge,
//! so it checks the batch and its artifacts, and prints what it matched.

use serde_json::{Value, json};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;
use tetera_api::instrument::{Instrument, ObjectivesConfig, SensorSize, SimulatorConfig};
use tetera_ext::Writer;
use tetera_hal::objective::ObjectiveMount;

#[allow(
    dead_code,
    reason = "the example takes what it needs of the loader's library builder"
)]
#[path = "../../tetera-ext/src/tests/libraries.rs"]
mod libraries;

#[allow(dead_code, reason = "each example takes what it needs of the helpers")]
#[path = "http/mod.rs"]
mod http;
use http::{Fallible, Server, download, get, invoke, put, upload};

#[allow(dead_code, reason = "each example takes what it needs of the helpers")]
#[path = "stitched/mod.rs"]
mod stitched;
use stitched::job;

/// The simulator's start, µm.
const START: [f64; 3] = [5_800.0, 6_100.0, 1_002.0];
/// A nucleus found and one of the truth match if their centres are within it, µm; and nuclei
/// within it of the frame's edge are left out.
const MATCH_UM: f64 = 4.0;
/// The least F1 at each magnification.
const LEAST_F1: f64 = 0.8;
/// How far the median area found may be from the truth's, as a fraction of it.
const AREA: f64 = 0.25;
/// The light's wavelength for the depth of field, µm.
const WAVELENGTH_UM: f64 = 0.55;
/// The extension's files, as its package holds them.
const FILES: [&str; 7] = [
    "manifest.toml",
    "pyproject.toml",
    "uv.lock",
    "nuclei.py",
    "stains.py",
    "segment.py",
    "measures.py",
];
/// The recipe the node follows.
const RAW_TO_COLOUR: &str = include_str!("../../tetera-pipeline/recipes/raw-to-colour.json");

fn main() -> Fallible<()> {
    let smoke = std::env::args().any(|a| a == "--smoke");
    if smoke && !std::env::var("TETERA_PYTHON").is_ok_and(|v| v == "1") {
        println!("Python skipped: set TETERA_PYTHON=1 to run it");
        return Ok(());
    }
    let simulator = SimulatorConfig {
        gpu: !smoke,
        sensor: if smoke {
            SensorSize::Tiny
        } else {
            SensorSize::Auto
        },
        // The smoke run's clock ten times as fast, as `autofocus`'s.
        clock_rate: if smoke { 10.0 } else { 1.0 },
        start: START,
        ..SimulatorConfig::default()
    };
    let instrument = Arc::new(Instrument::new(&simulator, &ObjectivesConfig::default())?);
    instrument.objectives.fit(Some("20x"))?;
    let root = std::env::temp_dir().join(format!("tetera-nuclei-{}", std::process::id()));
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
    root: &Path,
    smoke: bool,
) -> Fallible<()> {
    let server = Server::start(runtime, instrument, root)?;
    let began = Instant::now();
    let (status, done) = upload(server.addr, &package()?)?;
    println!(
        "Installed {} {}: {status}, its environment made in {:.1} s.",
        done["id"],
        done["version"],
        began.elapsed().as_secs_f64()
    );
    server.stop(runtime)?;
    let server = Server::start(runtime, instrument, root)?;
    let result = both(server.addr, instrument, smoke);
    let stopped = server.stop(runtime);
    result.and(stopped)
}

/// What was found at a magnification, against the truth.
#[derive(Debug, Clone, Copy)]
struct Judged {
    /// The nuclei in focus matched, those in focus not, and those found that match none.
    tp: usize,
    fn_: usize,
    fp: usize,
    /// The median area of those in focus found, and of their matches', µm².
    areas: [f64; 2],
}

impl Judged {
    fn f1(&self) -> f64 {
        let tp = self.tp as f64;
        2.0 * tp / (2.0 * tp + self.fp as f64 + self.fn_ as f64)
    }
}

/// At 20× and 50×, each judged: F1 and the median area.
fn both(addr: SocketAddr, instrument: &Instrument, smoke: bool) -> Fallible<()> {
    invoke(
        addr,
        "/datasets/create_project",
        json!({ "name": "Example" }),
    )?;
    let sensor = instrument.compute().sensor;
    let truths = instrument.truths();
    let wide = truths.objectives.iter().find(|o| o.name == "20x");
    let wide = wide.ok_or("no 20×")?.pixel_um;
    let field = sensor.map(|n| f64::from(n) * wide);
    let at = tissue(addr, field)?;
    println!(
        "\nA field of {:.0} × {:.0} µm at ({:.0}, {:.0}) µm, all tissue.",
        field[0], field[1], at[0], at[1]
    );
    let mut judged = Vec::new();
    for objective in ["20x", "50x"] {
        judged.push((objective, frame(addr, instrument, objective, at, smoke)?));
    }
    if smoke {
        println!("\nThe smoke run's frames hold too few nuclei to judge.");
        return Ok(());
    }
    for (objective, j) in judged {
        if j.f1() < LEAST_F1 {
            return Err(format!(
                "at {}, F1 {:.3}: below {LEAST_F1}",
                shown(objective),
                j.f1()
            )
            .into());
        }
        let off = j.areas[0] / j.areas[1] - 1.0;
        if off.abs() > AREA {
            return Err(format!(
                "at {}, the median area {:.1} µm² against the truth's {:.1}: {:+.0} %",
                shown(objective),
                j.areas[0],
                j.areas[1],
                100.0 * off
            )
            .into());
        }
    }
    Ok(())
}

/// At `objective`: calibrated, a frame of the field at `at`, the node in a batch over it, and
/// its nuclei against the truth.
fn frame(
    addr: SocketAddr,
    instrument: &Instrument,
    objective: &str,
    at: [f64; 2],
    smoke: bool,
) -> Fallible<Judged> {
    put(addr, "/objective/fitted", json!(objective))?;
    put(addr, "/camera/exposure", json!(5.0))?;
    invoke(addr, "/camera/start_streaming", json!({}))?;
    let frames = if smoke { 2 } else { 16 };
    job(addr, "/calibration/dark", json!({ "frames": frames }))?;
    invoke(addr, "/simulation/unload", json!({}))?;
    job(addr, "/calibration/flat", json!({ "frames": frames }))?;
    invoke(addr, "/simulation/load", json!({ "seed": 7 }))?;
    let z = get(addr, "/stage/position")?["z"].as_f64().ok_or("no z")?;
    invoke(
        addr,
        "/stage/move_to",
        json!({ "x": at[0], "y": at[1], "z": z }),
    )?;
    let focus = job(addr, "/autofocus/autofocus", json!({}))?;
    let pattern = json!({ "kind": "z_around", "planes": 1, "step": 1.0 });
    let name = format!("a frame at {objective}");
    let scan = json!({ "project": "Example", "name": name, "pattern": pattern });
    let scanned = job(addr, "/scan/scan", scan)?;
    invoke(addr, "/camera/stop_streaming", json!({}))?;
    let dataset = scanned["dataset"]["id"].as_str().ok_or("no dataset")?;
    let got = invoke(addr, "/datasets/get", json!({ "id": dataset }))?;
    let pixel = got["metadata"]["spec"]["pixel_size_um"]
        .as_f64()
        .ok_or("no pixel size")?;
    println!(
        "\nAt {}: calibrated, the dark and the flat; autofocus found {:.2} µm; a frame, its pixel {pixel:.4} µm.",
        shown(objective),
        focus["focus"]["z"].as_f64().unwrap_or(f64::NAN)
    );

    // The node in a batch, after `raw-to-colour`, over the whole frame.
    let mut recipe: Value = serde_json::from_str(RAW_TO_COLOUR)?;
    let recipe_name = format!("nuclei at {objective}");
    recipe["name"] = json!(recipe_name);
    recipe["nodes"]
        .as_array_mut()
        .ok_or("no nodes")?
        .push(json!({
            "id": "find",
            "node": "nuclei.find",
            "params": { "pixel_size_um": pixel },
            "inputs": { "image": "colour.image" }
        }));
    recipe["outputs"] = json!({ "image": "find.image" });
    invoke(addr, "/pipeline/save_recipe", json!({ "recipe": recipe }))?;
    let run = json!({ "dataset": dataset, "recipe": recipe_name, "whole": true });
    let began = Instant::now();
    let batch = job(addr, "/pipeline/run", run)?;
    let took = began.elapsed().as_secs_f64();
    let result = batch["results"][0]["dataset"]["id"]
        .as_str()
        .ok_or("no result")?;
    let found = table(addr, result)?;
    println!("The batch: {} nuclei found in {took:.1} s.", found.len());
    if !smoke {
        println!("perf: nuclei.{objective} {took:.2} s");
    }

    // The truth, on the frame.
    let truths = instrument.truths();
    let objective_truth = truths.objectives.iter().find(|o| o.name == objective);
    let objective_truth = objective_truth.ok_or("no such objective")?;
    let fitted = get(addr, "/objective/objective")?;
    let na = fitted["numerical_aperture"].as_f64().ok_or("no NA")?;
    let truth = Truth::new(
        addr,
        &got,
        objective_truth.pixel_um,
        instrument.compute().sensor,
        truths.truths.mounting_angle_deg,
    )?;
    let half_depth = WAVELENGTH_UM / (na * na) / 2.0;
    let judged = truth.judge(&found, half_depth);
    println!(
        "{} nuclei of the truth on the frame, {} in focus, within ±{half_depth:.2} µm of the focal plane; {MATCH_UM} µm from the edge: {} matched, {} missed, {} found that are none of the truth's. F1 {:.3}; the median area {:.1} µm² against the truth's {:.1}.",
        truth.nuclei.len(),
        truth.in_focus(half_depth),
        judged.tp,
        judged.fn_,
        judged.fp,
        judged.f1(),
        judged.areas[0],
        judged.areas[1]
    );
    Ok(judged)
}

/// An objective's name as people write it: `20x` as 20×.
fn shown(objective: &str) -> String {
    objective.replace('x', "×")
}

/// A nucleus found: its centre on the frame, pixels from its left and top edges, and its
/// area, µm².
#[derive(Debug, Clone, Copy)]
struct Found {
    centre: [f64; 2],
    area: f64,
}

/// The `nuclei` table that the batch's result `result` keeps, its columns checked.
fn table(addr: SocketAddr, result: &str) -> Fallible<Vec<Found>> {
    let listed = invoke(addr, "/datasets/artifacts", json!({ "id": result }))?;
    let listed = listed.as_array().ok_or("a list")?;
    let named = |name: &str| {
        listed
            .iter()
            .find(|a| a["info"]["name"] == name)
            .ok_or(format!("no artifact `{name}`"))
    };
    for (name, kind) in [
        ("nuclei", "table"),
        ("outlines", "annotations"),
        ("labels", "image"),
        ("cells", "image"),
        ("summary", "report"),
    ] {
        if named(name)?["info"]["kind"] != kind {
            return Err(format!("`{name}` isn't a {kind}").into());
        }
    }
    let url = named("nuclei")?["downloads"][0]
        .as_str()
        .ok_or("no download")?;
    let csv = String::from_utf8(download(addr, url)?)?;
    let mut lines = csv.lines();
    let header = lines.next().ok_or("no header")?;
    if !header.starts_with("nucleus,x,y,area,perimeter,eccentricity,haematoxylin,cell_area,edge") {
        return Err(format!("the table's columns: {header}").into());
    }
    lines
        .map(|line| {
            let cells: Vec<f64> = line.split(',').map(str::parse).collect::<Result<_, _>>()?;
            Ok(Found {
                centre: [cells[1], cells[2]],
                area: cells[3],
            })
        })
        .collect()
}

/// A nucleus of the truth, on the frame.
#[derive(Debug, Clone, Copy)]
struct True {
    /// Its centre, pixels from the frame's left and top edges.
    centre: [f64; 2],
    /// Its area across the slide, πab, µm².
    area: f64,
    /// Its centre's distance from the focal plane, µm.
    off_focus: f64,
}

/// The truth's nuclei on a frame.
struct Truth {
    nuclei: Vec<True>,
    /// The frame's size, µm, and its pixel.
    size_um: [f64; 2],
    pixel: f64,
}

impl Truth {
    /// Those on dataset `got`'s frame, the simulator's true `pixel` and `angle_deg` placing
    /// them on its `sensor` pixels.
    fn new(
        addr: SocketAddr,
        got: &Value,
        pixel: f64,
        sensor: [u32; 2],
        angle_deg: f64,
    ) -> Fallible<Self> {
        let of = json!({ "id": got["info"]["id"], "count": 1 });
        let frames = invoke(addr, "/datasets/frames", of)?;
        let truly = &frames[0]["meta"]["truth"];
        let (Some(cx), Some(cy), Some(cz)) = (
            truly["x"].as_f64(),
            truly["y"].as_f64(),
            truly["z"].as_f64(),
        ) else {
            return Err("a frame without its truth".into());
        };
        // Enough of the slide to hold the frame, however it is turned.
        let half = sensor.map(|n| f64::from(n) * pixel / 2.0);
        let reach = half[0].hypot(half[1]);
        let region = json!({ "x": [cx - reach, cx + reach], "y": [cy - reach, cy + reach] });
        let asked = json!({ "region": region, "step": 2.0 * reach, "nuclei": true });
        let truth = invoke(addr, "/simulation/ground_truth", asked)?;
        let (c, s) = (angle_deg.to_radians().cos(), angle_deg.to_radians().sin());
        let size = sensor.map(f64::from);
        let nuclei = truth["nuclei"]
            .as_array()
            .ok_or("no nuclei")?
            .iter()
            .filter_map(|n| {
                let [x, y]: [f64; 2] = serde_json::from_value(n["centre_um"].clone()).ok()?;
                let axes: [f64; 3] = serde_json::from_value(n["axes_um"].clone()).ok()?;
                // From the slide to the frame: the inverse of the frame's turn and pixel, about
                // the frame's middle, from its edges.
                let (dx, dy) = (x - cx, y - cy);
                let centre = [
                    size[0] / 2.0 + (c * dx + s * dy) / pixel,
                    size[1] / 2.0 + (-s * dx + c * dy) / pixel,
                ];
                let on = (0..2).all(|k| (0.0..size[k]).contains(&centre[k]));
                on.then(|| True {
                    centre,
                    area: std::f64::consts::PI * axes[0] * axes[1],
                    off_focus: n["z_um"].as_f64().map_or(f64::INFINITY, |z| z - cz),
                })
            })
            .collect();
        Ok(Self {
            nuclei,
            size_um: size.map(|n| n * pixel),
            pixel,
        })
    }

    /// Whether a centre on the frame, pixels, is at least [`MATCH_UM`] from its edges.
    fn inside(&self, centre: [f64; 2]) -> bool {
        (0..2).all(|k| {
            let um = centre[k] * self.pixel;
            um >= MATCH_UM && um <= self.size_um[k] - MATCH_UM
        })
    }

    /// How many are in focus, within `half_depth` µm of the focal plane, and inside.
    fn in_focus(&self, half_depth: f64) -> usize {
        let near = |t: &&True| t.off_focus.abs() <= half_depth && self.inside(t.centre);
        self.nuclei.iter().filter(near).count()
    }

    /// `found` against the truth: each of the truth's matched to one found within
    /// [`MATCH_UM`], the nearest pairs first.
    fn judge(&self, found: &[Found], half_depth: f64) -> Judged {
        let mut pairs = Vec::new();
        for (i, t) in self.nuclei.iter().enumerate() {
            for (k, f) in found.iter().enumerate() {
                let d = (t.centre[0] - f.centre[0]).hypot(t.centre[1] - f.centre[1]) * self.pixel;
                if d <= MATCH_UM {
                    pairs.push((d, i, k));
                }
            }
        }
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut truth_of = vec![None; found.len()];
        let mut taken = vec![false; self.nuclei.len()];
        for (_, i, k) in pairs {
            if !taken[i] && truth_of[k].is_none() {
                taken[i] = true;
                truth_of[k] = Some(i);
            }
        }
        let focused = |i: usize| {
            let t = &self.nuclei[i];
            t.off_focus.abs() <= half_depth && self.inside(t.centre)
        };
        let tp: Vec<(usize, usize)> = truth_of
            .iter()
            .enumerate()
            .filter_map(|(k, i)| i.filter(|&i| focused(i)).map(|i| (i, k)))
            .collect();
        let fp = found
            .iter()
            .zip(&truth_of)
            .filter(|(f, i)| i.is_none() && self.inside(f.centre))
            .count();
        let fn_ = (0..self.nuclei.len())
            .filter(|&i| focused(i) && !taken[i])
            .count();
        let median = |mut v: Vec<f64>| {
            v.sort_by(f64::total_cmp);
            v.get(v.len() / 2).copied().unwrap_or(f64::NAN)
        };
        Judged {
            tp: tp.len(),
            fn_,
            fp,
            areas: [
                median(tp.iter().map(|&(_, k)| found[k].area).collect()),
                median(tp.iter().map(|&(i, _)| self.nuclei[i].area).collect()),
            ],
        }
    }
}

/// The field nearest the start, on square rings a field's width apart, at most 30 out, all
/// tissue by the ground truth's mask: its middle.
fn tissue(addr: SocketAddr, field: [f64; 2]) -> Fallible<[f64; 2]> {
    let apart = field[0].max(field[1]);
    for ring in 0i32..=30 {
        for (i, j) in (-ring..=ring).flat_map(|i| (-ring..=ring).map(move |j| (i, j))) {
            if i.abs().max(j.abs()) != ring {
                continue;
            }
            let at = [
                START[0] + apart * f64::from(i),
                START[1] + apart * f64::from(j),
            ];
            let region = json!({
                "x": [at[0] - field[0] / 2.0, at[0] + field[0] / 2.0],
                "y": [at[1] - field[1] / 2.0, at[1] + field[1] / 2.0],
            });
            let asked = json!({ "region": region, "step": apart / 50.0, "nuclei": false });
            let truth = invoke(addr, "/simulation/ground_truth", asked)?;
            let mask = truth["tissue"].as_array().ok_or("no mask")?;
            if mask.iter().all(|t| t.as_f64().is_some_and(|t| t >= 0.99)) {
                return Ok(at);
            }
        }
    }
    Err("no field within 30 of the start is all tissue".into())
}

/// `ext-py-nuclei`'s package: its manifest, its lock and its code, not its tests.
fn package() -> Fallible<Vec<u8>> {
    let folder = libraries::workspace().join("extensions/python/ext-py-nuclei");
    let mut writer = Writer::new();
    for name in FILES {
        writer.file(name, &std::fs::read(folder.join(name))?)?;
    }
    Ok(writer.finish()?)
}
