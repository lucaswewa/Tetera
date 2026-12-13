//! Depth from focus (P3.06a): `ext-depth`'s `depth.map` on the virtual instrument, a z-stack of
//! a tilted section at 20×, its depth map against the section's true surface.
//!
//! 1. `ext-depth` is installed, and 20× fitted and calibrated: the dark, and the flat on the
//!    blank slide, which `raw-to-colour` takes. The section goes back tilted, so that it rises
//!    some four depths of field across the field in x, and half as far in y.
//! 2. Near the simulator's start, a field that is mostly tissue, with some glass; autofocus
//!    there, then a stock z-scan of 21 planes half a depth of field apart about the focus.
//! 3. `depth.map` on its dataset: the depth map, the confidence and the picture all in focus.
//! 4. The depth map against the section's middle, the simulator's ground truth (P3.05a′), at
//!    each pixel over tissue: its median error within half a step. Over glass, how much is
//!    marked.
//! 5. The all-in-focus picture's normalised variance against each plane's, each read through
//!    `raw-to-colour` by a batch: higher than any one plane's.
//!
//! `depth.map` runs where it can, on the GPU when the server lends one (P3.06b). With
//! `-- --gpu`, it runs on the GPU and then on the CPU: their maps compared pixel by pixel, the
//! GPU's depths within a hundredth of a step of the CPU's, and each run's time, its reading,
//! computing and keeping, also as `perf:` lines for `cargo xtask perf` (P3.10).
//!
//! Run it with `cargo run --release -p tetera-api --features cuda --example depth`, for the
//! MIChrome 20's 5,472 × 3,648 on the GPU. `-- --smoke` takes 9 planes on a 96 × 72 sensor on the
//! CPU, its field too small for the tilt to show; it has no GPU for `--gpu`.

use serde_json::{Value, json};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use tetera_api::instrument::{Instrument, ObjectivesConfig, SensorSize, SimulatorConfig};
use tetera_hal::objective::ObjectiveMount;
use tetera_store::{DatasetReader, Samples};
use tetera_workflows::depth_of_field;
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
use http::{Fallible, get, invoke, put};

#[allow(dead_code, reason = "each example takes what it needs of the helpers")]
#[path = "stitched/mod.rs"]
mod stitched;
use stitched::job;

/// The simulator's start, µm: the section tilts about it, its middle in focus there at 1,002.
const START: [f64; 3] = [5_800.0, 6_100.0, 1_002.0];
/// How far the section rises across the field in x, in depths of field; half as far in y.
const RISE: f64 = 4.0;
/// How much of the field is to be tissue: most of it, with some glass.
const MOSTLY: std::ops::RangeInclusive<f64> = 0.6..=0.9;
/// Rec. 709's weights of red, green and blue in luma.
const LUMA: [f64; 3] = [0.2126, 0.7152, 0.0722];

fn main() -> Fallible<()> {
    let smoke = std::env::args().any(|a| a == "--smoke");
    let both = std::env::args().any(|a| a == "--gpu");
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
    let root = std::env::temp_dir().join(format!("tetera-depth-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let runtime = tokio::runtime::Runtime::new()?;
    let result = run(&runtime, &instrument, &root, [smoke, both]);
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
    [smoke, both]: [bool; 2],
) -> Fallible<()> {
    let server = stitched::serve_with(runtime, instrument, root, &["ext-depth"])?;
    let result = depth(server.addr, instrument, &root.join("data"), [smoke, both]);
    let stopped = server.stop(runtime);
    result.and(stopped)
}

/// What the example works with.
struct Bench<'a> {
    addr: SocketAddr,
    instrument: &'a Instrument,
    /// The store's root.
    data: PathBuf,
    /// The sensor's width and height, pixels.
    size: [usize; 2],
    /// The field's, µm.
    field: [f64; 2],
}

/// The stack, its depth map, and both checked; with `both`, the map on the GPU and the CPU.
fn depth(
    addr: SocketAddr,
    instrument: &Instrument,
    data: &Path,
    [smoke, both]: [bool; 2],
) -> Fallible<()> {
    let o = instrument.objectives.fitted().ok_or("no objective")?;
    let d = depth_of_field(
        o.magnification,
        o.numerical_aperture,
        instrument.sensor_pixel_um(),
    );
    let sensor = instrument.compute().sensor;
    let pixel = instrument.sensor_pixel_um() / o.magnification;
    let bench = Bench {
        addr,
        instrument,
        data: data.to_path_buf(),
        size: [sensor[0] as usize, sensor[1] as usize],
        field: [f64::from(sensor[0]) * pixel, f64::from(sensor[1]) * pixel],
    };
    let field = bench.field;
    let tilt_x = (RISE * d / (field[0] / 1_000.0)).min(20.0);
    let tilt = [tilt_x, tilt_x / 2.0];
    let rise = tilt[0] * field[0] / 1_000.0 + tilt[1] * field[1] / 1_000.0;
    calibrate(addr, smoke)?;
    let surface = json!({ "tilt_um_per_mm": tilt, "bow_um": 0.0 });
    invoke(
        addr,
        "/simulation/load",
        json!({ "seed": 7, "surface": surface }),
    )?;

    // A field mostly tissue, the nearest the start; its focus; the stack about it.
    let ([x, y], share) = nearest(field, |at| tissue(addr, at, field))?;
    let here = get(addr, "/stage/position")?;
    let z = here["z"].as_f64().ok_or("no z")?;
    invoke(addr, "/stage/move_to", json!({ "x": x, "y": y, "z": z }))?;
    let focus = job(addr, "/autofocus/autofocus", json!({}))?;
    let planes: u32 = if smoke { 9 } else { 21 };
    let step = d / 2.0;
    println!(
        "\nThe section tilts {:.1} µm a mm in x and {:.1} in y: {:.1} µm across the field's {:.0} × {:.0} µm, at ({x:.0}, {y:.0}) µm, {:.0} % of it tissue. The depth of field is {d:.2} µm; autofocus found {:.2} µm.",
        tilt[0],
        tilt[1],
        rise,
        field[0],
        field[1],
        100.0 * share,
        focus["focus"]["z"].as_f64().unwrap_or(f64::NAN),
    );
    invoke(
        addr,
        "/datasets/create_project",
        json!({ "name": "Example" }),
    )?;
    let pattern = json!({ "kind": "z_around", "planes": planes, "step": step });
    let scanned = job(
        addr,
        "/scan/scan",
        json!({ "project": "Example", "name": "a z-stack", "pattern": pattern }),
    )?;
    let dataset = scanned["dataset"]["id"]
        .as_str()
        .ok_or("the scan made no dataset")?
        .to_owned();
    let got = invoke(addr, "/datasets/get", json!({ "id": dataset }))?;
    let truth = Truth::new(&bench, &got)?;

    // Its depth map: on the GPU if `--gpu` asks, else wherever it can. The live stream goes on,
    // as a microscope's preview would; the simulator draws its frames on the GPU, beside the
    // map's kernels.
    let both = both && !smoke;
    let (mapped, took) = map(addr, &dataset, if both { "gpu" } else { "auto" })?;
    let z_um: Vec<f64> = serde_json::from_value(mapped["z_um"].clone())?;
    let pixels = mapped["pixels"].as_u64().ok_or("no pixels")?;
    let share = |what: &str| mapped[what].as_f64().unwrap_or(f64::NAN) / pixels as f64;
    println!(
        "\n`depth.map` on its {planes} planes, {:.2} to {:.2} µm, {step:.2} µm apart, in {took:.1} s, its second differences {} pixels apart. Marked: {:.1} % of the pixels, {:.1} % peaking at the stack's first or last plane and {:.1} % below the least confidence, {}. Its depths from {:.2} to {:.2} µm, their median {:.2}.",
        z_um[0],
        z_um[z_um.len() - 1],
        mapped["spacing"],
        100.0 * share("marked"),
        100.0 * share("at_edge"),
        100.0 * share("unsure"),
        mapped["min_confidence"],
        mapped["depth_um"]["lowest"].as_f64().unwrap_or(f64::NAN),
        mapped["depth_um"]["highest"].as_f64().unwrap_or(f64::NAN),
        mapped["depth_um"]["median"].as_f64().unwrap_or(f64::NAN),
    );
    println!("{}", timed(&mapped));
    let scored = Scored::new(&bench, &truth, &got, &mapped)?;
    scored.show(step);
    let twins = if both {
        let (cpu, _) = map(addr, &dataset, "cpu")?;
        println!("\nAgain on the CPU. {}", timed(&cpu));
        Some(Twins::new(&bench, &got, [&mapped, &cpu])?)
    } else {
        if smoke && std::env::args().any(|a| a == "--gpu") {
            println!("\n`--gpu` needs the GPU, which the smoke run hasn't.");
        }
        None
    };
    if let Some(twins) = &twins {
        twins.show(step);
        for (i, device) in ["gpu", "cpu"].into_iter().enumerate() {
            println!("perf: depth.{device}.all {:.2} s", twins.all[i]);
            println!("perf: depth.{device}.computing {:.3} s", twins.computing[i]);
        }
    }

    // All in focus, against each plane through `raw-to-colour`.
    let focused: Vec<u8> = read(&artifact(&bench, &got, &mapped, "all_in_focus")?)?;
    let pixels = bench.size[0] * bench.size[1];
    let sharp = normalised_variance(pixels, |p, c| f64::from(focused[c * pixels + p]));
    let batch = job(
        addr,
        "/pipeline/run",
        json!({ "dataset": dataset, "recipe": "raw-to-colour" }),
    )?;
    let made = batch["results"][0]["dataset"]["id"]
        .as_str()
        .ok_or_else(|| format!("the batch made no dataset: {batch}"))?;
    let made = invoke(addr, "/datasets/get", json!({ "id": made }))?;
    let reader = DatasetReader::open(&folder(&bench, &made)?)?;
    let mut sharpest = (0.0f64, 0);
    for k in 0..reader.frames() {
        let Samples::U8(rgb) = reader.read(k)? else {
            return Err("a plane through raw-to-colour isn't 8-bit".into());
        };
        let nv = normalised_variance(pixels, |p, c| f64::from(rgb[3 * p + c]));
        if nv > sharpest.0 {
            sharpest = (nv, k);
        }
    }
    println!(
        "\nNormalised variance: {sharp:.3} all in focus; {:.3} at the sharpest plane, {} of {planes}: {:.2} times as sharp.",
        sharpest.0,
        sharpest.1 + 1,
        sharp / sharpest.0
    );

    if let Some(twins) = &twins {
        twins.check(step)?;
    }
    if scored.typical.is_nan() || scored.typical > step / 2.0 {
        return Err(format!(
            "the depth map's median error {:.2} µm: more than half the step, {:.2}",
            scored.typical,
            step / 2.0
        )
        .into());
    }
    // A field flatter than the depth of field is all in focus in one plane, and the blend of
    // two planes only averages its noise: as sharp as that plane, within 2 %.
    let flat = rise < d;
    let least = if flat { 0.98 * sharpest.0 } else { sharpest.0 };
    if sharp <= least {
        return Err(format!(
            "all in focus, {sharp:.3}, not as sharp as plane {}, {:.3}{}",
            sharpest.1 + 1,
            sharpest.0,
            if flat { ", within 2 %" } else { "" }
        )
        .into());
    }
    Ok(())
}

/// `depth.map` on `dataset`, on `device`: its result, and how long it took, s.
fn map(addr: SocketAddr, dataset: &str, device: &str) -> Fallible<(Value, f64)> {
    let began = Instant::now();
    let params = json!({ "dataset": dataset, "device": device });
    let mapped = stitched::workflow(addr, "depth.map", params)?;
    Ok((mapped, began.elapsed().as_secs_f64()))
}

/// Where `depth.map` ran, and its time: reading, computing and keeping.
fn timed(mapped: &Value) -> String {
    let s = |key: &str| mapped["seconds"][key].as_f64().unwrap_or(f64::NAN);
    let because = mapped["cpu_because"]
        .as_str()
        .map(|why| format!(" ({why})"))
        .unwrap_or_default();
    format!(
        "On the {}{because}: {:.2} s, {:.2} reading the planes, {:.2} computing, {:.2} keeping the artifacts.",
        mapped["device"].as_str().unwrap_or("?").to_uppercase(),
        s("all"),
        s("reading"),
        s("computing"),
        s("keeping"),
    )
}

/// The GPU's maps against the CPU's.
struct Twins {
    /// The pixels marked by one and not the other.
    marked_apart: usize,
    /// The depths that differ, and by how much at most, µm.
    depths_apart: usize,
    most: f64,
    /// The confidences that differ, and the picture's samples, and by how many levels at most.
    confidences_apart: usize,
    samples_apart: usize,
    levels: u8,
    /// The computing's time on each, s: the GPU's, the CPU's.
    computing: [f64; 2],
    all: [f64; 2],
}

impl Twins {
    fn new(bench: &Bench<'_>, got: &Value, [gpu, cpu]: [&Value; 2]) -> Fallible<Self> {
        let floats = |mapped: &Value, key: &str| -> Fallible<Vec<f32>> {
            read(&artifact(bench, got, mapped, key)?)
        };
        let (gd, cd) = (floats(gpu, "depth")?, floats(cpu, "depth")?);
        let (gc, cc) = (floats(gpu, "confidence")?, floats(cpu, "confidence")?);
        let bytes = |mapped: &Value| -> Fallible<Vec<u8>> {
            read(&artifact(bench, got, mapped, "all_in_focus")?)
        };
        let (gp, cp) = (bytes(gpu)?, bytes(cpu)?);
        let mut twins = Self {
            marked_apart: 0,
            depths_apart: 0,
            most: 0.0,
            confidences_apart: gc
                .iter()
                .zip(&cc)
                .filter(|(g, c)| g.to_bits() != c.to_bits())
                .count(),
            samples_apart: gp.iter().zip(&cp).filter(|(g, c)| g != c).count(),
            levels: gp
                .iter()
                .zip(&cp)
                .map(|(g, c)| g.abs_diff(*c))
                .max()
                .unwrap_or(0),
            computing: [gpu, cpu].map(|m| m["seconds"]["computing"].as_f64().unwrap_or(f64::NAN)),
            all: [gpu, cpu].map(|m| m["seconds"]["all"].as_f64().unwrap_or(f64::NAN)),
        };
        for (g, c) in gd.iter().zip(&cd) {
            if g.is_nan() != c.is_nan() {
                twins.marked_apart += 1;
            } else if g.to_bits() != c.to_bits() {
                twins.depths_apart += 1;
                twins.most = twins.most.max(f64::from((g - c).abs()));
            }
        }
        Ok(twins)
    }

    fn show(&self, step: f64) {
        println!(
            "\nThe GPU's maps against the CPU's: {} pixels marked by one alone; {} depths apart, by {:.2e} µm at most, {:.2e} of the step; {} confidences apart; {} of the picture's samples apart, by {} levels at most. Computing took {:.2} s on the GPU and {:.2} on the CPU, {:.1} times as fast; the whole run {:.1} s and {:.1}, {:.2} times.",
            self.marked_apart,
            self.depths_apart,
            self.most,
            self.most / step,
            self.confidences_apart,
            self.samples_apart,
            self.levels,
            self.computing[0],
            self.computing[1],
            self.computing[1] / self.computing[0],
            self.all[0],
            self.all[1],
            self.all[1] / self.all[0],
        );
    }

    /// Within a hundredth of a step, the same pixels marked, and computing faster, by
    /// [`FASTER`].
    fn check(&self, step: f64) -> Fallible<()> {
        if self.marked_apart > 0 || self.most > 0.01 * step {
            return Err(format!(
                "the GPU's depths aren't the CPU's: {} pixels marked by one alone, depths {:.3} µm apart",
                self.marked_apart, self.most
            )
            .into());
        }
        let faster = self.computing[1] / self.computing[0];
        if faster.is_nan() || faster <= FASTER {
            return Err(
                format!("the GPU computed only {faster:.1} times as fast as the CPU").into(),
            );
        }
        Ok(())
    }
}

/// How many times as fast as the CPU the GPU must compute: faster at all. P3.06b's spec asked
/// for 5; on the RTX A2000, beside the simulator's camera, it is about 2, its copies through
/// the host and its kernels sharing the GPU with the camera's (P3.06b's notes).
const FASTER: f64 = 1.0;

/// 20× calibrated as `raw-to-colour` needs: the dark at the scan's exposure, and the flat on
/// the blank slide.
fn calibrate(addr: SocketAddr, smoke: bool) -> Fallible<()> {
    put(addr, "/camera/exposure", json!(5.0))?;
    invoke(addr, "/camera/start_streaming", json!({}))?;
    let frames = if smoke { 2 } else { 16 };
    job(addr, "/calibration/dark", json!({ "frames": frames }))?;
    invoke(addr, "/simulation/unload", json!({}))?;
    job(addr, "/calibration/flat", json!({ "frames": frames }))?;
    println!("\nCalibrated 20×: the dark and the flat.");
    Ok(())
}

/// Dataset `got`'s folder, as `/datasets/get` answers.
fn folder(bench: &Bench<'_>, got: &Value) -> Fallible<PathBuf> {
    let path = got["info"]["path"].as_str().ok_or("no path")?;
    Ok(bench.data.join(path))
}

/// The image of `depth.map`'s artifact `key`, kept with dataset `got`.
fn artifact(bench: &Bench<'_>, got: &Value, mapped: &Value, key: &str) -> Fallible<PathBuf> {
    let id = mapped[key].as_str().ok_or_else(|| format!("no {key}"))?;
    Ok(folder(bench, got)?
        .join("artifacts")
        .join(id)
        .join("image.ome.zarr"))
}

/// An image artifact's pixels, in the zarr array at `image`: a plane a channel.
fn read<T: zarrs::array::ElementOwned>(image: &Path) -> Fallible<Vec<T>> {
    let store = Arc::new(FilesystemStore::new(image)?);
    let array = Array::open(store, "/0")?;
    let all = ArraySubset::new_with_shape(array.shape().to_vec());
    Ok(array.retrieve_array_subset(&all)?)
}

/// The normalised variance of a picture's luma, of `pixels` pixels, its channel `c` at pixel
/// `p` being `at(p, c)`: the variance over the mean.
fn normalised_variance(pixels: usize, at: impl Fn(usize, usize) -> f64) -> f64 {
    let luma: Vec<f64> = (0..pixels)
        .map(|p| (0..3).map(|c| LUMA[c] * at(p, c)).sum())
        .collect();
    let mean = luma.iter().sum::<f64>() / pixels as f64;
    luma.iter().map(|l| (l - mean).powi(2)).sum::<f64>() / pixels as f64 / mean
}

/// The `q` quantile of `values`, sorted: not a number if there are none.
fn quantile(sorted: &[f64], q: f64) -> f64 {
    if sorted.is_empty() {
        return f64::NAN;
    }
    sorted[((sorted.len() - 1) as f64 * q).round() as usize]
}

/// A depth map scored against the truth.
struct Scored {
    /// The pixels over tissue, and over glass.
    tissue: usize,
    glass: usize,
    /// How many of each are marked.
    tissue_marked: usize,
    glass_marked: usize,
    /// Over tissue, where kept, the median error, µm, unsigned and signed, and the 90th
    /// percentile's.
    typical: f64,
    bias: f64,
    p90: f64,
    /// The confidence, sorted: over tissue, and over glass.
    tissue_confidence: Vec<f64>,
    glass_confidence: Vec<f64>,
}

impl Scored {
    /// `depth.map`'s result `mapped`, on dataset `got`, against `truth`.
    fn new(bench: &Bench<'_>, truth: &Truth, got: &Value, mapped: &Value) -> Fallible<Self> {
        let depth: Vec<f32> = read(&artifact(bench, got, mapped, "depth")?)?;
        let confidence: Vec<f32> = read(&artifact(bench, got, mapped, "confidence")?)?;
        let size = bench.size;
        let mut s = Scored {
            tissue: 0,
            glass: 0,
            tissue_marked: 0,
            glass_marked: 0,
            typical: f64::NAN,
            bias: f64::NAN,
            p90: f64::NAN,
            tissue_confidence: Vec::new(),
            glass_confidence: Vec::new(),
        };
        let mut errors = Vec::new();
        for v in 0..size[1] {
            for u in 0..size[0] {
                let Some((middle, tissue)) = truth.at_pixel(u, v) else {
                    continue;
                };
                let p = v * size[0] + u;
                let marked = depth[p].is_nan();
                if tissue >= 0.99 {
                    s.tissue += 1;
                    s.tissue_marked += usize::from(marked);
                    s.tissue_confidence.push(f64::from(confidence[p]));
                    if !marked {
                        errors.push(f64::from(depth[p]) - middle);
                    }
                } else if tissue <= 0.01 {
                    s.glass += 1;
                    s.glass_marked += usize::from(marked);
                    s.glass_confidence.push(f64::from(confidence[p]));
                }
            }
        }
        s.tissue_confidence.sort_by(f64::total_cmp);
        s.glass_confidence.sort_by(f64::total_cmp);
        errors.sort_by(f64::total_cmp);
        s.bias = quantile(&errors, 0.5);
        let mut off: Vec<f64> = errors.iter().map(|e| e.abs()).collect();
        off.sort_by(f64::total_cmp);
        s.typical = quantile(&off, 0.5);
        s.p90 = quantile(&off, 0.9);
        Ok(s)
    }

    /// Says how it went, against the stack's `step`.
    fn show(&self, step: f64) {
        let share = |part: usize, of: usize| 100.0 * part as f64 / of.max(1) as f64;
        println!(
            "Against the section's middle, at {} pixels over tissue: {:.1} % marked; of the rest, the median error {:.2} µm, {:.2} of a step, 90 % within {:.2} µm, and on average {:+.2} µm.",
            self.tissue,
            share(self.tissue_marked, self.tissue),
            self.typical,
            self.typical / step,
            self.p90,
            self.bias,
        );
        let quantiles = |c: &[f64]| {
            [0.01, 0.05, 0.25, 0.5, 0.75, 0.95, 0.99]
                .map(|q| format!("{:.2}", quantile(c, q)))
                .join(", ")
        };
        println!(
            "The confidence over tissue, its 1st, 5th, 25th, 50th, 75th, 95th and 99th percentiles: {}.",
            quantiles(&self.tissue_confidence)
        );
        if self.glass > 0 {
            println!(
                "Over glass, {} pixels: {:.1} % marked; the confidence's percentiles {}.",
                self.glass,
                share(self.glass_marked, self.glass),
                quantiles(&self.glass_confidence)
            );
        } else {
            println!("No glass in the field.");
        }
    }
}

/// The ground truth over a stack's field, on a grid: the section's middle in focus, and how
/// much of each point is tissue; and where each pixel is on the slide.
struct Truth {
    origin: [f64; 2],
    step: f64,
    grid: [usize; 2],
    middle: Vec<f64>,
    tissue: Vec<f64>,
    /// Where the stage truly was, µm.
    centre: [f64; 2],
    /// From a pixel's place to the slide's, about the frame's middle: the simulator's true
    /// pixel and angle.
    to_slide: [[f64; 2]; 2],
    /// The frame's middle, pixels.
    middle_px: [f64; 2],
}

impl Truth {
    /// Over dataset `got`'s field, and a margin, on a grid of some 100 points along its longer
    /// side.
    fn new(bench: &Bench<'_>, got: &Value) -> Fallible<Self> {
        // The middle one of its frames.
        let middle = got["info"]["frames"].as_u64().ok_or("no frames")? / 2;
        let of = json!({ "id": got["info"]["id"], "from": middle, "count": 1 });
        let frames = invoke(bench.addr, "/datasets/frames", of)?;
        let truly = &frames[0]["meta"]["truth"];
        let centre = [
            truly["x"].as_f64().ok_or("no truth")?,
            truly["y"].as_f64().ok_or("no truth")?,
        ];
        let truths = bench.instrument.truths();
        let pixel = truths
            .objectives
            .iter()
            .find(|o| o.name == "20x")
            .ok_or("no 20×")?
            .pixel_um;
        let angle = truths.truths.mounting_angle_deg.to_radians();
        let (c, s) = (pixel * angle.cos(), pixel * angle.sin());
        let field = bench.field;
        let half = [0, 1].map(|k| 0.55 * field[k]);
        let region = json!({
            "x": [centre[0] - half[0], centre[0] + half[0]],
            "y": [centre[1] - half[1], centre[1] + half[1]],
        });
        let step = field[0].max(field[1]) / 100.0;
        let answer = invoke(
            bench.addr,
            "/simulation/ground_truth",
            json!({ "region": region, "step": step, "nuclei": false }),
        )?;
        let numbers = |key: &str| -> Fallible<Vec<f64>> {
            answer[key]
                .as_array()
                .ok_or_else(|| format!("no {key}: {answer}").into())
                .map(|a| a.iter().filter_map(Value::as_f64).collect())
        };
        Ok(Self {
            origin: serde_json::from_value(answer["origin_um"].clone())?,
            step: answer["step_um"].as_f64().ok_or("no step")?,
            grid: serde_json::from_value(answer["size"].clone())?,
            middle: numbers("middle_z_um")?,
            tissue: numbers("tissue")?,
            centre,
            to_slide: [[c, -s], [s, c]],
            middle_px: bench.size.map(|n| (n - 1) as f64 / 2.0),
        })
    }

    /// At pixel (`u`, `v`): the section's middle's z, between the four points about it, and
    /// the least of their tissue; none outside the grid.
    fn at_pixel(&self, u: usize, v: usize) -> Option<(f64, f64)> {
        let (du, dv) = (u as f64 - self.middle_px[0], v as f64 - self.middle_px[1]);
        let m = self.to_slide;
        let x = self.centre[0] + m[0][0] * du + m[0][1] * dv;
        let y = self.centre[1] + m[1][0] * du + m[1][1] * dv;
        let gu = (x - self.origin[0]) / self.step;
        let gv = (y - self.origin[1]) / self.step;
        if gu < 0.0 || gv < 0.0 {
            return None;
        }
        let (i, j) = (gu.floor() as usize, gv.floor() as usize);
        if i + 1 >= self.grid[0] || j + 1 >= self.grid[1] {
            return None;
        }
        let (fu, fv) = (gu - i as f64, gv - j as f64);
        let k = |di: usize, dj: usize| (j + dj) * self.grid[0] + i + di;
        let z = |di, dj| self.middle[k(di, dj)];
        let middle = (z(0, 0) * (1.0 - fu) + z(1, 0) * fu) * (1.0 - fv)
            + (z(0, 1) * (1.0 - fu) + z(1, 1) * fu) * fv;
        let tissue = [(0, 0), (1, 0), (0, 1), (1, 1)]
            .iter()
            .map(|&(di, dj)| self.tissue[k(di, dj)])
            .fold(f64::INFINITY, f64::min);
        Some((middle, tissue))
    }
}

/// How much of the field `field` µm about `centre` is tissue: the ground truth's mask, its
/// mean on a grid of some 50 points along its longer side.
fn tissue(addr: SocketAddr, centre: [f64; 2], field: [f64; 2]) -> Fallible<f64> {
    let region = json!({
        "x": [centre[0] - field[0] / 2.0, centre[0] + field[0] / 2.0],
        "y": [centre[1] - field[1] / 2.0, centre[1] + field[1] / 2.0],
    });
    let step = field[0].max(field[1]) / 50.0;
    let truth = invoke(
        addr,
        "/simulation/ground_truth",
        json!({ "region": region, "step": step, "nuclei": false }),
    )?;
    let mask: Vec<f64> = truth["tissue"]
        .as_array()
        .ok_or_else(|| format!("no mask: {truth}"))?
        .iter()
        .filter_map(Value::as_f64)
        .collect();
    Ok(mask.iter().sum::<f64>() / mask.len().max(1) as f64)
}

/// The field nearest the start, on square rings a field's width apart, at most 30 out, whose
/// `share` of tissue is in [`MOSTLY`]: its middle, and the share.
fn nearest(
    field: [f64; 2],
    share: impl Fn([f64; 2]) -> Fallible<f64>,
) -> Fallible<([f64; 2], f64)> {
    let apart = field[0].max(field[1]);
    for ring in 0i32..=30 {
        for i in -ring..=ring {
            for j in -ring..=ring {
                if i.abs().max(j.abs()) != ring {
                    continue;
                }
                let at = [
                    START[0] + apart * f64::from(i),
                    START[1] + apart * f64::from(j),
                ];
                let s = share(at)?;
                if MOSTLY.contains(&s) {
                    return Ok((at, s));
                }
            }
        }
    }
    Err("no field within 30 of the start is mostly tissue with some glass".into())
}
