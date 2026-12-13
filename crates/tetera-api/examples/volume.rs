//! A 3D volume (P3.07b): `ext-volume`'s `volume.make` on a z-stack at 50×, its voxel and its
//! voxels read through P3.07a′'s routes, and the simulator's nuclei found at their true depths.
//!
//! 1. `ext-volume` is installed, and 50× fitted and calibrated as `raw-to-colour` needs: the
//!    dark, and the flat on the blank slide.
//! 2. The section back, a field near the simulator's start that is all tissue; autofocus
//!    there, then a stock z-scan of 21 planes 0.5 µm apart about the focus.
//! 3. `volume.make` on its dataset, as absorbance and in colour. Each volume's `meta`: its
//!    voxel must be the dataset's pixel across and the scan's step deep.
//! 4. The nuclei in the field, from the simulator's ground truth (P3.05a′), those whose depth
//!    is in the stack with 4 planes to spare either side. About each, a brick of absorbance
//!    through every plane, at the finest level; in each plane, how sharp the nucleus's edge
//!    is, its gradient's energy. Its slice at its true depth must show it sharper than 4
//!    planes either side, for nine in ten; and three in four must be sharpest within a plane
//!    of it.
//! 5. A slice along z through the colour volume, at the first nucleus's depth, and the whole
//!    at the routes' default budget: their times.
//! 6. The page (P3.07b′), on a port of its own with the routes behind it on the same origin:
//!    it, and the colour volume's `meta` through it, checked; its addresses printed, for the
//!    colour volume and for the absorbance. `-- --page` holds it open until Enter, for a look
//!    in a browser on Windows.
//!
//! Run it with `cargo run --release -p tetera-api --features cuda --example volume`, for the
//! MIChrome 20's 5,472 × 3,648 on the GPU. `-- --smoke` takes 9 planes on a 96 × 72 sensor on
//! the CPU, its field too small for a nucleus: it checks the voxel, the routes and the page.

use serde_json::{Value, json};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;
use tetera_api::instrument::{Instrument, ObjectivesConfig, SensorSize, SimulatorConfig};
use tetera_api::volume::{HEADER, Header, Meta, volume_path};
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
use http::{Fallible, download, download_with_head, get, invoke, put};

#[allow(dead_code, reason = "each example takes what it needs of the helpers")]
#[path = "stitched/mod.rs"]
mod stitched;
use stitched::{job, workflow};

/// The simulator's start, µm.
const START: [f64; 3] = [5_800.0, 6_100.0, 1_002.0];
/// From one plane to the next, µm.
const STEP: f64 = 0.5;
/// How many planes a nucleus's depth must be from the stack's ends.
const SPARE: usize = 4;
/// The most nuclei looked at, the nearest the field's middle.
const MOST_NUCLEI: usize = 40;
/// How many of the nuclei must be sharper at their true depth than [`SPARE`] planes either
/// side.
const SHARPER: f64 = 0.9;
/// How many of the nuclei must be sharpest within a plane of their true depth.
const NEAR: f64 = 0.75;
/// A nucleus's edge, from its centre, as a fraction of its semi-axes.
const EDGE: [f64; 2] = [0.8, 1.2];

/// The page, written without a library.
const PAGE: &str = include_str!("volume.html");

fn main() -> Fallible<()> {
    let smoke = std::env::args().any(|a| a == "--smoke");
    let hold = std::env::args().any(|a| a == "--page");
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
    instrument.objectives.fit(Some("50x"))?;
    let root = std::env::temp_dir().join(format!("tetera-volume-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let runtime = tokio::runtime::Runtime::new()?;
    let result = run(&runtime, &instrument, &root, [smoke, hold]);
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
    [smoke, hold]: [bool; 2],
) -> Fallible<()> {
    let server = stitched::serve_with(runtime, instrument, root, &["ext-volume"])?;
    let result = volume(server.addr, instrument, [smoke, hold]);
    let stopped = server.stop(runtime);
    result.and(stopped)
}

/// The stack, its volumes, and both checked; then the page, held open if `hold`.
fn volume(addr: SocketAddr, instrument: &Instrument, [smoke, hold]: [bool; 2]) -> Fallible<()> {
    // 50× calibrated: the dark at the scan's exposure, and the flat on the blank slide.
    put(addr, "/camera/exposure", json!(5.0))?;
    invoke(addr, "/camera/start_streaming", json!({}))?;
    let frames = if smoke { 2 } else { 16 };
    job(addr, "/calibration/dark", json!({ "frames": frames }))?;
    invoke(addr, "/simulation/unload", json!({}))?;
    job(addr, "/calibration/flat", json!({ "frames": frames }))?;
    invoke(addr, "/simulation/load", json!({ "seed": 7 }))?;
    println!("\nCalibrated 50×: the dark and the flat.");

    // A field of tissue, its focus, and the stack about it.
    let sensor = instrument.compute().sensor;
    let truths = instrument.truths();
    let truly = truths.objectives.iter().find(|o| o.name == "50x");
    let true_pixel = truly.ok_or("no 50×")?.pixel_um;
    let field = sensor.map(|n| f64::from(n) * true_pixel);
    let [x, y] = tissue(addr, field)?;
    let z = get(addr, "/stage/position")?["z"].as_f64().ok_or("no z")?;
    invoke(addr, "/stage/move_to", json!({ "x": x, "y": y, "z": z }))?;
    let focus = job(addr, "/autofocus/autofocus", json!({}))?;
    let planes: usize = if smoke { 9 } else { 21 };
    invoke(
        addr,
        "/datasets/create_project",
        json!({ "name": "Example" }),
    )?;
    let pattern = json!({ "kind": "z_around", "planes": planes, "step": STEP });
    let scan = json!({ "project": "Example", "name": "a z-stack", "pattern": pattern });
    let scanned = job(addr, "/scan/scan", scan)?;
    let dataset = scanned["dataset"]["id"].as_str().ok_or("no dataset")?;
    let got = invoke(addr, "/datasets/get", json!({ "id": dataset }))?;
    let pixel = got["metadata"]["spec"]["pixel_size_um"]
        .as_f64()
        .ok_or("no pixel size")?;
    println!(
        "\nA field of {:.0} × {:.0} µm at ({x:.0}, {y:.0}) µm, all tissue; autofocus found {:.2} µm. A z-stack of {planes} planes {STEP} µm apart about it, its pixel {pixel:.5} µm (truly {true_pixel:.5}).",
        field[0],
        field[1],
        focus["focus"]["z"].as_f64().unwrap_or(f64::NAN),
    );

    // Its volumes, each one's voxel against the stack's geometry.
    let mut made = Vec::new();
    for values in ["absorbance", "colour"] {
        let began = Instant::now();
        let params = json!({ "dataset": dataset, "values": values });
        let result = workflow(addr, "volume.make", params)?;
        let took = began.elapsed().as_secs_f64();
        let id = result["volume"].as_str().ok_or("no volume")?.to_owned();
        let meta: Meta = serde_json::from_slice(&download(addr, &volume_path(&id, "meta"))?)?;
        let levels: Vec<String> = meta
            .levels
            .iter()
            .map(|l| format!("{:?}", l.size))
            .collect();
        println!(
            "\n`volume.make` as {values}: {} × {} × {} voxels in {took:.1} s; its levels {}; its voxel {:.5} × {:.3} µm.",
            meta.levels[0].size[0],
            meta.levels[0].size[1],
            meta.levels[0].size[2],
            levels.join(", "),
            meta.pixel_size_um.unwrap_or(f64::NAN),
            meta.z_step_um.unwrap_or(f64::NAN)
        );
        let deep = meta.z_step_um.unwrap_or(f64::NAN);
        if meta.pixel_size_um != Some(pixel) || (deep - STEP).abs() > 0.01 * STEP {
            return Err(format!(
                "a voxel {:?} × {deep} µm, not the stack's {pixel} × {STEP}",
                meta.pixel_size_um
            )
            .into());
        }
        if meta.levels[0].size != [sensor[0], sensor[1], planes as u32] {
            return Err(format!("a volume of {:?}", meta.levels[0].size).into());
        }
        made.push((id, result));
    }
    let [(absorbance, stacked), (colour, _)] = <[_; 2]>::try_from(made).map_err(|_| "two")?;
    let z_um: Vec<f64> = serde_json::from_value(stacked["z_um"].clone())?;

    // The nuclei, each as sharp as it is in each plane against where it truly is; the smoke
    // run's field is too small for one.
    let angle = truths.truths.mounting_angle_deg;
    let shown = if smoke {
        println!("\nThe smoke run's field is too small for a nucleus.");
        None
    } else {
        let nuclei = Nuclei::new(addr, &got, true_pixel, sensor, angle)?;
        Some(nuclei.shown(addr, &absorbance, &z_um)?)
    };

    // A slice along z, through the colour volume, and the whole at the default budget.
    let k = shown.map_or(planes as u32 / 2, |s| s.plane);
    let path = format!("{}?axis=z&at={k}", volume_path(&colour, "slice"));
    let (header, bytes, took) = fetched(addr, &path)?;
    println!(
        "\nA slice along z at plane {k}, in colour: {} × {} pixels, {:.2} MB, {:.0} ms on the server and {:.0} the round trip.",
        header.size[0],
        header.size[1],
        bytes.len() as f64 / 1e6,
        took[0],
        took[1]
    );
    let size = [sensor[0], sensor[1], planes as u32];
    let path = format!(
        "{}?x=0&y=0&z=0&w={}&h={}&d={}",
        volume_path(&colour, "brick"),
        size[0],
        size[1],
        size[2]
    );
    let (header, bytes, took) = fetched(addr, &path)?;
    println!(
        "The whole at the default budget: level {}, {:?} voxels, {:.1} MB, {:.0} ms on the server and {:.0} the round trip.",
        header.level,
        header.size,
        bytes.len() as f64 / 1e6,
        took[0],
        took[1]
    );

    show(addr, [&colour, &absorbance], hold)?;

    match shown {
        Some(s) if (s.sharper as f64) < SHARPER * s.of as f64 => Err(format!(
            "{} of {} nuclei sharper at their true depth than {SPARE} planes either side: fewer than {:.0} %",
            s.sharper,
            s.of,
            100.0 * SHARPER
        )
        .into()),
        Some(s) if (s.near as f64) < NEAR * s.of as f64 => Err(format!(
            "{} of {} nuclei sharpest within a plane of their true depth: fewer than {:.0} %",
            s.near,
            s.of,
            100.0 * NEAR
        )
        .into()),
        _ => Ok(()),
    }
}

/// The page, with the service at `addr` behind it, for volumes `colour` and `absorbance`: it
/// and a volume's `meta` checked through its server, its addresses printed, and held open
/// until Enter if `hold`.
fn show(addr: SocketAddr, [colour, absorbance]: [&str; 2], hold: bool) -> Fallible<()> {
    let page = http::serve_page(addr, PAGE)?;
    let meta = volume_path(colour, "meta");
    if download(page, "/")? != PAGE.as_bytes() || download(page, &meta)? != download(addr, &meta)? {
        return Err("the page's server doesn't serve the page and the service".into());
    }
    // The absorbance's look: black and white at its 1st and 99th percentiles, through the
    // middle of its coarsest level.
    let meta: Meta = serde_json::from_slice(&download(addr, &volume_path(absorbance, "meta"))?)?;
    let coarsest = meta.levels.len() - 1;
    let middle = format!(
        "{}?axis=z&at={}&level={coarsest}&raw=true",
        volume_path(absorbance, "slice"),
        meta.levels[coarsest].size[2] / 2
    );
    if download(page, &middle)? != download(addr, &middle)? {
        return Err("the page's server doesn't pass a slice on whole".into());
    }
    let (_, voxels, _) = fetched(addr, &middle)?;
    let samples = voxels.as_chunks::<4>().0;
    let mut densities: Vec<f32> = samples.iter().map(|&b| f32::from_le_bytes(b)).collect();
    densities.sort_by(f32::total_cmp);
    let at = |q: f64| densities[((densities.len() - 1) as f64 * q).round() as usize];
    let [black, white] = [at(0.01), at(0.99)];
    let url = |query: &str| format!("http://localhost:{}/?{query}", page.port());
    println!(
        "\nThe page: {} in colour, and {} as absorbance, its densities from {black:.2} to {white:.2} shown black to white.",
        url(&format!("volume={colour}")),
        url(&format!(
            "volume={absorbance}&black={black:.2}&white={white:.2}"
        ))
    );
    if hold {
        println!("Open it in a browser; press Enter to stop.");
        std::io::stdin().read_line(&mut String::new())?;
    }
    Ok(())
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

/// A nucleus, as the ground truth has it, on the frame.
struct Nucleus {
    /// Its centre, pixels.
    centre: [f64; 2],
    /// Its semi-axes across the frame, pixels, and its angle on it, radians.
    axes: [f64; 2],
    angle: f64,
    /// The stage's z at which it is in focus, µm.
    z_um: f64,
}

/// Of how many nuclei, how many are sharper at their true depth than [`SPARE`] planes either
/// side, and how many sharpest within a plane of it; and the plane at the first's depth.
#[derive(Debug, Clone, Copy)]
struct Shown {
    of: usize,
    sharper: usize,
    near: usize,
    plane: u32,
}

/// The nuclei in a stack's field, from the ground truth.
struct Nuclei {
    nuclei: Vec<Nucleus>,
    sensor: [u32; 2],
}

impl Nuclei {
    /// Those in dataset `got`'s field, the simulator's true `pixel` and `angle_deg` placing
    /// them on its frames, `sensor` pixels.
    fn new(
        addr: SocketAddr,
        got: &Value,
        pixel: f64,
        sensor: [u32; 2],
        angle_deg: f64,
    ) -> Fallible<Self> {
        // The middle one of its frames.
        let middle = got["info"]["frames"].as_u64().ok_or("no frames")? / 2;
        let of = json!({ "id": got["info"]["id"], "from": middle, "count": 1 });
        let frames = invoke(addr, "/datasets/frames", of)?;
        let truly = &frames[0]["meta"]["truth"];
        let centre = [truly["x"].as_f64(), truly["y"].as_f64()];
        let [Some(cx), Some(cy)] = centre else {
            return Err("no truth".into());
        };
        let half = sensor.map(|n| f64::from(n) * pixel / 2.0);
        let region =
            json!({ "x": [cx - half[0], cx + half[0]], "y": [cy - half[1], cy + half[1]] });
        let asked = json!({ "region": region, "step": 2.0 * half[0].max(half[1]), "nuclei": true });
        let truth = invoke(addr, "/simulation/ground_truth", asked)?;
        let (c, s) = (angle_deg.to_radians().cos(), angle_deg.to_radians().sin());
        let middle = sensor.map(|n| f64::from(n - 1) / 2.0);
        let mut nuclei: Vec<Nucleus> = truth["nuclei"]
            .as_array()
            .ok_or("no nuclei")?
            .iter()
            .filter_map(|n| {
                let [x, y]: [f64; 2] = serde_json::from_value(n["centre_um"].clone()).ok()?;
                let axes: [f64; 3] = serde_json::from_value(n["axes_um"].clone()).ok()?;
                // From the slide to the frame: the inverse of the frame's turn and pixel.
                let (dx, dy) = (x - cx, y - cy);
                Some(Nucleus {
                    centre: [
                        middle[0] + (c * dx + s * dy) / pixel,
                        middle[1] + (-s * dx + c * dy) / pixel,
                    ],
                    axes: [axes[0] / pixel, axes[1] / pixel],
                    angle: n["angle_rad"].as_f64()? - angle_deg.to_radians(),
                    z_um: n["z_um"].as_f64()?,
                })
            })
            .collect();
        let off = |n: &Nucleus| (n.centre[0] - middle[0]).hypot(n.centre[1] - middle[1]);
        nuclei.sort_by(|a, b| off(a).total_cmp(&off(b)));
        Ok(Self { nuclei, sensor })
    }

    /// Those whose brick is on the frame and whose depth is [`SPARE`] planes from the stack's
    /// ends, its planes at `z_um`: at most [`MOST_NUCLEI`].
    fn within<'a>(&'a self, z_um: &'a [f64]) -> impl Iterator<Item = &'a Nucleus> + 'a {
        let ends = [
            z_um[0] + SPARE as f64 * STEP,
            z_um[z_um.len() - 1] - SPARE as f64 * STEP,
        ];
        self.nuclei
            .iter()
            .filter(move |n| {
                let r = n.reach();
                let on = |k: usize| {
                    n.centre[k] - r >= 0.0 && n.centre[k] + r < f64::from(self.sensor[k])
                };
                on(0) && on(1) && (ends[0]..=ends[1]).contains(&n.z_um)
            })
            .take(MOST_NUCLEI)
    }

    /// How sharp each nucleus is in each plane of volume `absorbance`, its planes at `z_um`,
    /// against the plane nearest its true depth.
    fn shown(&self, addr: SocketAddr, absorbance: &str, z_um: &[f64]) -> Fallible<Shown> {
        let planes = z_um.len();
        let mut found = Vec::new();
        for nucleus in self.within(z_um) {
            let sharp = sharpness(addr, absorbance, nucleus, planes)?;
            let best = (0..planes).max_by(|&a, &b| sharp[a].total_cmp(&sharp[b]));
            let truly = (nucleus.z_um - z_um[0]) / STEP;
            found.push((best.ok_or("no planes")? as f64 - truly, truly, sharp));
        }
        if found.is_empty() {
            return Err("no nucleus in the field within the stack".into());
        }
        let near = found.iter().filter(|(off, ..)| off.abs() <= 1.0).count();
        // At the true depth against 4 planes either side: each nucleus's lesser ratio.
        let mut ratios: Vec<f64> = found
            .iter()
            .map(|(_, truly, sharp)| {
                let k = truly.round() as usize;
                sharp[k] / sharp[k - SPARE].max(sharp[k + SPARE])
            })
            .collect();
        let sharper = ratios.iter().filter(|&&r| r > 1.0).count();
        ratios.sort_by(f64::total_cmp);
        let mut offs: Vec<f64> = found.iter().map(|(off, ..)| *off).collect();
        offs.sort_by(f64::total_cmp);
        let offs: Vec<String> = offs.iter().map(|o| format!("{o:+.1}")).collect();
        println!(
            "\n{} nuclei within the stack, {SPARE} planes from its ends. At its true depth, {sharper} are sharper than {SPARE} planes either side, by {:.2} times at the median and {:.2} at the least. {near} are sharpest within a plane of it; from it, in planes: {}.",
            found.len(),
            ratios[ratios.len() / 2],
            ratios[0],
            offs.join(", ")
        );
        Ok(Shown {
            of: found.len(),
            sharper,
            near,
            plane: found[0].1.round() as u32,
        })
    }
}

impl Nucleus {
    /// How far its brick reaches from its centre, pixels: past its edge.
    fn reach(&self) -> f64 {
        (1.5 * self.axes[0].max(self.axes[1])).ceil()
    }
}

/// How sharp `nucleus`'s edge is in each of volume `absorbance`'s `planes`: the mean of the
/// squared gradient of its absorbance, by central differences, from [`EDGE`]'s first fraction
/// of its semi-axes to its second: the gradient's energy, a focus measure (Groen, Young and
/// Ligthart, 1985).
fn sharpness(
    addr: SocketAddr,
    absorbance: &str,
    nucleus: &Nucleus,
    planes: usize,
) -> Fallible<Vec<f64>> {
    let r = nucleus.reach();
    let at = nucleus.centre.map(|c| (c - r).floor() as u32);
    let side = 2 * r as u32 + 1;
    let path = format!(
        "{}?x={}&y={}&z=0&w={side}&h={side}&d={planes}&raw=true",
        volume_path(absorbance, "brick"),
        at[0],
        at[1]
    );
    let (header, voxels, _) = fetched(addr, &path)?;
    let [w, h, d] = header.size.map(|n| n as usize);
    if header.level != 0 || d != planes {
        return Err(format!("the brick about a nucleus: {header:?}").into());
    }
    let samples = voxels.as_chunks::<4>().0;
    let density: Vec<f32> = samples.iter().map(|&b| f32::from_le_bytes(b)).collect();
    let (c, s) = (nucleus.angle.cos(), nucleus.angle.sin());
    let mut sharp = Vec::with_capacity(d);
    for k in 0..d {
        let at_voxel = |u: usize, v: usize| f64::from(density[(k * h + v) * w + u]);
        let (mut sum, mut n) = (0.0, 0usize);
        for v in 1..h - 1 {
            for u in 1..w - 1 {
                let dx = f64::from(at[0]) + u as f64 - nucleus.centre[0];
                let dy = f64::from(at[1]) + v as f64 - nucleus.centre[1];
                let (a, b) = (
                    (c * dx + s * dy) / nucleus.axes[0],
                    (-s * dx + c * dy) / nucleus.axes[1],
                );
                if (EDGE[0]..=EDGE[1]).contains(&a.hypot(b)) {
                    let gx = (at_voxel(u + 1, v) - at_voxel(u - 1, v)) / 2.0;
                    let gy = (at_voxel(u, v + 1) - at_voxel(u, v - 1)) / 2.0;
                    (sum, n) = (sum + gx * gx + gy * gy, n + 1);
                }
            }
        }
        sharp.push(sum / n.max(1) as f64);
    }
    Ok(sharp)
}

/// `GET path`: its header, its voxels' bytes, and its time on the server, from
/// `Server-Timing`, and for the round trip, ms.
fn fetched(addr: SocketAddr, path: &str) -> Fallible<(Header, Vec<u8>, [f64; 2])> {
    let began = Instant::now();
    let (head, body) = download_with_head(addr, path)?;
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
    Ok((header, body[HEADER..].to_vec(), [server, trip]))
}
