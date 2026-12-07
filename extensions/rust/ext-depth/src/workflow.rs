//! The workflow `depth.map` (P3.06a): a z-stack's depth at each pixel, how sure that is, and
//! the stack's picture all in focus, kept with its dataset.
//!
//! The stack is read twice, a plane at a time: once to find each pixel's peak, and once to
//! blend the picture from each pixel's sharpest planes. Both passes run on the GPU when it can,
//! and else on the CPU (P3.06b), with the same results.

use crate::depth::MOST_PLANES;
use crate::gpu;
use crate::passes::{Cpu, Passes};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use std::cell::Cell;
use std::time::{Duration, Instant};
use tetera_ext_sdk::artifact::{Contents, NewArtifact, Pixels, SampleType};
use tetera_ext_sdk::instrument::DatasetAbout;
use tetera_ext_sdk::{Input, Instrument, Stop, Workflow, WorkflowDescriptor};

/// The window's radius, when not given, in spacings: two.
pub const RADIUS: u32 = 2;

/// The largest window's radius, pixels.
pub const MOST_RADIUS: u32 = 100;

/// The largest spacing, pixels.
pub const MOST_SPACING: u32 = 50;

/// The light's wavelength the spacing is worked out at, µm: as autofocus's depth of field.
pub const WAVELENGTH_UM: f64 = 0.55;

/// The least confidence of a depth that isn't marked, when not given: chosen on the
/// simulator's tissue and glass (P3.06a's notes).
pub const LEAST: f64 = 0.2;

/// How far apart a stack's frames may be across, µm.
pub const ACROSS_UM: f64 = 1.0;

/// Why `auto` runs on the CPU in a library built without its kernels.
pub const NOT_BUILT: &str = "it was built without its kernels: `nvcc` wasn't there";

/// The share of the progress that finding the peaks takes; blending takes the rest.
const PEAKS: f64 = 0.5;

/// Which stack, and how.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Params {
    /// The z-stack's dataset ID.
    pub dataset: String,
    /// The tile, by name, such as `r1c2`, if the dataset is a tiled z-stack: its frames are
    /// those named for it.
    #[serde(default)]
    pub tile: Option<String>,
    /// The pixels between those each second difference takes, from 1 to 50: when not given,
    /// `λ / NA` at the sample, with λ 0.55 µm and NA the objective's, in pixels, rounded; or
    /// 1 if the dataset doesn't say its objective.
    #[serde(default)]
    pub spacing: Option<u32>,
    /// The focus measure's window: this many pixels either side of each pixel, from 1 to 100;
    /// twice the spacing when not given.
    #[serde(default)]
    pub window_radius: Option<u32>,
    /// The least confidence of a depth, from 0 to 1: a pixel whose peak rises above its
    /// curve's floor by less than this fraction of the peak is marked. 0.2 when not given.
    #[serde(default = "least")]
    pub min_confidence: f64,
    /// The recipe each plane is read through: one that gives 8-bit colour.
    #[serde(default = "raw_to_colour")]
    pub recipe: String,
    /// Where it runs: `auto`, the GPU when it can, else the CPU; `cpu`; or `gpu`, else it
    /// fails. `auto` when not given.
    #[serde(default)]
    pub device: Device,
}

/// Where `depth.map` runs (P3.06b).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Device {
    /// The GPU, if the library was built with its kernels and the server lends one with room
    /// for the stack's buffers; else the CPU, the result saying why.
    #[default]
    Auto,
    /// The CPU.
    Cpu,
    /// The GPU; else the run fails, saying why.
    Gpu,
}

fn least() -> f64 {
    LEAST
}

fn raw_to_colour() -> String {
    "raw-to-colour".into()
}

/// The workflow.
pub struct DepthMap;

impl Workflow for DepthMap {
    type Params = Params;

    fn descriptor(&self) -> WorkflowDescriptor {
        WorkflowDescriptor::new(
            "depth.map",
            "A z-stack's depth at each pixel, from where it is sharpest, how sure that is, and its picture all in focus.",
        )
    }

    fn check(&self, params: &Params) -> Result<(), String> {
        if let Some(r) = params
            .window_radius
            .filter(|r| !(1..=MOST_RADIUS).contains(r))
        {
            return Err(format!(
                "a window's radius of {r} pixels: from 1 to {MOST_RADIUS}"
            ));
        }
        if !(0.0..=1.0).contains(&params.min_confidence) {
            return Err(format!(
                "a least confidence of {}: from 0 to 1",
                params.min_confidence
            ));
        }
        if params
            .spacing
            .is_some_and(|s| !(1..=MOST_SPACING).contains(&s))
        {
            return Err(format!(
                "a spacing of {} pixels: from 1 to {MOST_SPACING}",
                params.spacing.unwrap_or_default()
            ));
        }
        if params.tile.as_deref().is_some_and(|t| t.trim().is_empty()) {
            return Err("a blank tile".into());
        }
        Ok(())
    }

    fn run(&self, instrument: &Instrument<'_>, params: Params) -> Result<Value, Stop> {
        let began = Instant::now();
        let about = instrument.dataset_info(&params.dataset)?;
        let stack = stack(&about, params.tile.as_deref())?;
        let reader = Reader {
            instrument,
            about: &about,
            recipe: &params.recipe,
            took: Cell::default(),
        };
        let n = stack.frames.len();
        let spacing = params.spacing.unwrap_or_else(|| spacing(&about));
        let window = params.window_radius.unwrap_or(RADIUS * spacing);
        let size = [about.width, about.height];
        let on_gpu = || gpu::Engine::new(instrument.gpu(), size, spacing, window);
        let on_cpu = || Passes::Cpu(Box::new(Cpu::new(size, spacing, window)));
        let (mut passes, cpu_because) = match params.device {
            Device::Cpu => (on_cpu(), None),
            Device::Gpu => (
                Passes::Gpu(Box::new(
                    on_gpu().map_err(|why| format!("on the GPU: {why}"))?,
                )),
                None,
            ),
            Device::Auto if !gpu::built() => (on_cpu(), Some(NOT_BUILT.to_owned())),
            Device::Auto => match on_gpu() {
                Ok(engine) => (Passes::Gpu(Box::new(engine)), None),
                Err(why) => (on_cpu(), Some(why)),
            },
        };
        for (k, &frame) in stack.frames.iter().enumerate() {
            passes.measure(&reader.colour(frame)?)?;
            let message = format!("measuring: plane {} of {n}", k + 1);
            instrument.progress(PEAKS * (k + 1) as f64 / n as f64, &message)?;
        }
        let (depth_um, confidence, at_edge) = passes.depths(&stack.z, params.min_confidence)?;
        for (k, &frame) in stack.frames.iter().enumerate() {
            passes.blend(k, &reader.colour(frame)?)?;
            let message = format!("blending: plane {} of {n}", k + 1);
            let done = PEAKS + (1.0 - PEAKS) * (k + 1) as f64 / n as f64;
            instrument.progress(done, &message)?;
        }
        let picture = passes.picture()?;
        let device = passes.device();
        drop(passes);
        let keeping = Instant::now();
        let ids = keep(
            instrument,
            &about,
            &stack,
            [&depth_um, &confidence],
            &picture,
        )?;
        let (all, kept) = (began.elapsed(), keeping.elapsed());
        let reading = reader.took.get();
        let marked = depth_um.iter().filter(|d| d.is_nan()).count();
        let (lowest, median, highest) = spread(&depth_um);
        Ok(json!({
            "depth": ids[0],
            "confidence": ids[1],
            "all_in_focus": ids[2],
            "tile": stack.tile,
            "frames": stack.frames,
            "planes": n,
            "z_um": stack.z,
            "size": [about.width, about.height],
            "pixel_size_um": about.pixel_size_um,
            "spacing": spacing,
            "window_radius": window,
            "min_confidence": params.min_confidence,
            "pixels": depth_um.len(),
            "marked": marked,
            "at_edge": at_edge,
            "unsure": marked - at_edge,
            "depth_um": { "lowest": lowest, "median": median, "highest": highest },
            "device": device,
            "cpu_because": cpu_because,
            "seconds": {
                "all": all.as_secs_f64(),
                "reading": reading.as_secs_f64(),
                "computing": all.saturating_sub(reading + kept).as_secs_f64(),
                "keeping": kept.as_secs_f64(),
            },
        }))
    }
}

/// A stack's planes: which of the dataset's frames, from the lowest, and the z each was taken
/// at, µm.
#[derive(Debug, Clone, PartialEq)]
pub struct Stack {
    /// The tile, if the stack is one tile's.
    pub tile: Option<String>,
    /// The frames, from the lowest.
    pub frames: Vec<u64>,
    /// Each one's z, µm: rising.
    pub z: Vec<f64>,
}

/// The stack in the dataset `about`: tile `tile`'s frames, those named for it, if it names
/// one; or else every frame, unless the dataset is a tiled z-stack, which needs a tile.
/// Its frames must share their x and y, to within [`ACROSS_UM`], and no two their z; there
/// must be from 3 to [`MOST_PLANES`] of them.
pub fn stack(about: &DatasetAbout, tile: Option<&str>) -> Result<Stack, String> {
    let id = &about.id;
    let tiled = about
        .plan
        .as_ref()
        .and_then(|p| p.get("kind"))
        .and_then(Value::as_str)
        == Some("tiled_stack");
    let picked: Vec<u64> = match tile {
        Some(tile) => {
            let prefix = format!("{tile} z");
            let picked: Vec<u64> = (0..about.frames)
                .filter(|&i| {
                    let name = about.each.get(i as usize).and_then(|p| p.name.as_deref());
                    name.is_some_and(|n| n.strip_prefix(&prefix).is_some_and(is_number))
                })
                .collect();
            if picked.is_empty() {
                return Err(format!(
                    "dataset {id} has no frames of a tile named {tile:?}"
                ));
            }
            picked
        }
        None if tiled => {
            let first = about.each.first().and_then(|p| p.name.as_deref());
            let example = first.and_then(|n| n.split(' ').next()).unwrap_or("r1c1");
            return Err(format!(
                "dataset {id} is a tiled z-stack: name one of its tiles, such as {example:?}"
            ));
        }
        None => (0..about.frames).collect(),
    };
    let mut planes = Vec::with_capacity(picked.len());
    for &i in &picked {
        let p = about.each.get(i as usize).and_then(|p| p.position);
        let p = p
            .filter(|p| p.x.is_finite() && p.y.is_finite() && p.z.is_finite())
            .ok_or_else(|| format!("frame {i} of dataset {id} has no stage position"))?;
        planes.push((i, p));
    }
    if planes.len() < 3 || planes.len() > MOST_PLANES {
        return Err(format!(
            "a stack of {} planes: from 3 to {MOST_PLANES}",
            planes.len()
        ));
    }
    let (_, first) = planes[0];
    if let Some((i, p)) = planes
        .iter()
        .find(|(_, p)| (p.x - first.x).hypot(p.y - first.y) > ACROSS_UM)
    {
        return Err(format!(
            "frame {i} is at ({:.1}, {:.1}) µm, and frame {} at ({:.1}, {:.1}): a stack's planes are at one place",
            p.x, p.y, planes[0].0, first.x, first.y
        ));
    }
    planes.sort_by(|a, b| a.1.z.total_cmp(&b.1.z));
    if let Some(w) = planes.windows(2).find(|w| w[1].1.z - w[0].1.z < 1e-6) {
        return Err(format!(
            "frames {} and {} are both at z {} µm: a stack's planes are at different heights",
            w[0].0, w[1].0, w[0].1.z
        ));
    }
    Ok(Stack {
        tile: tile.map(str::to_owned),
        frames: planes.iter().map(|(i, _)| *i).collect(),
        z: planes.iter().map(|(_, p)| p.z).collect(),
    })
}

/// The spacing for dataset `about`, when not asked: `λ / NA` at the sample, in its pixels,
/// rounded, from 1 to [`MOST_SPACING`]; or 1 if it doesn't say its objective. A depth of field
/// from focus, the blur's radius is about the depth of field times NA, `λ / NA²` times NA: the
/// detail that size is what defocus changes most over a step of the stack.
pub fn spacing(about: &DatasetAbout) -> u32 {
    let Some(objective) = &about.objective else {
        return 1;
    };
    let pixels = WAVELENGTH_UM / (objective.numerical_aperture * about.pixel_size_um);
    if pixels.is_finite() {
        pixels.round().clamp(1.0, f64::from(MOST_SPACING)) as u32
    } else {
        1
    }
}

/// Whether `text` is a plane's number: digits only.
fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// What reads the stack's planes, and how long it has taken.
struct Reader<'a> {
    instrument: &'a Instrument<'a>,
    about: &'a DatasetAbout,
    recipe: &'a str,
    took: Cell<Duration>,
}

impl Reader<'_> {
    /// Frame `i`, through the recipe, in 8-bit colour, row by row.
    fn colour(&self, i: u64) -> Result<Vec<u8>, Stop> {
        let began = Instant::now();
        let read = self.read(i);
        self.took.set(self.took.get() + began.elapsed());
        read
    }

    fn read(&self, i: u64) -> Result<Vec<u8>, Stop> {
        let (dataset, recipe) = (&self.about.id, self.recipe);
        let frame = self.instrument.read_frame_through(dataset, i, recipe)?;
        let Input::U8(image) = frame.image()? else {
            return Err(format!("frame {i} through {recipe:?} isn't 8-bit").into());
        };
        let size = [image.width(), image.height()];
        if image.channels() != 3 || size != [self.about.width, self.about.height] {
            return Err(format!(
                "frame {i} through {recipe:?} is {} × {} in {} channels: {} × {} in colour was expected",
                size[0],
                size[1],
                image.channels(),
                self.about.width,
                self.about.height
            )
            .into());
        }
        let mut samples = Vec::with_capacity(size[0] as usize * size[1] as usize * 3);
        for row in image.rows() {
            samples.extend_from_slice(row);
        }
        Ok(samples)
    }
}

/// The depth map, the confidence and the picture all in focus, kept with the dataset: their
/// IDs.
fn keep(
    instrument: &Instrument<'_>,
    about: &DatasetAbout,
    stack: &Stack,
    [depth_um, sure]: [&[f32]; 2],
    picture: &[u8],
) -> Result<[String; 3], Stop> {
    let (width, height) = (about.width, about.height);
    let of = |what: &str| match &stack.tile {
        Some(tile) => format!("{tile}, {what}"),
        None => what.to_owned(),
    };
    let planes = stack.frames.len();
    let made = |name: &str, channels: u8, sample: SampleType, summary: &str| {
        let contents = Contents::Image {
            width,
            height,
            channels,
            sample,
            pixel_size_um: Some(about.pixel_size_um),
        };
        NewArtifact::new(&of(name), contents)
            .summary(summary)
            .dataset(&about.id)
    };
    let depth = made(
        "depth",
        1,
        SampleType::F32,
        &format!(
            "Each pixel's depth, µm, from where it is sharpest in {planes} planes: not a number where that is unclear."
        ),
    );
    let confidence = made(
        "confidence",
        1,
        SampleType::F32,
        "How far each pixel's sharpness peaks above its least along the stack, as a fraction of the peak: from 0 to 1.",
    );
    let focused = made(
        "all in focus",
        3,
        SampleType::U8,
        &format!(
            "The stack's {planes} planes in one picture, each pixel from where it is sharpest, in 8-bit sRGB."
        ),
    );
    let artifacts = instrument.artifacts();
    Ok([
        artifacts
            .begin(&depth)?
            .part(0, Pixels::F32(depth_um))?
            .finish()?,
        artifacts
            .begin(&confidence)?
            .part(0, Pixels::F32(sure))?
            .finish()?,
        artifacts
            .begin(&focused)?
            .part(0, Pixels::U8(picture))?
            .finish()?,
    ])
}

/// The depths' lowest, median and highest, leaving out those marked: none if all are.
pub fn spread(depths: &[f32]) -> (Option<f64>, Option<f64>, Option<f64>) {
    let mut kept: Vec<f32> = depths.iter().copied().filter(|d| !d.is_nan()).collect();
    let n = kept.len();
    if n == 0 {
        return (None, None, None);
    }
    let (low, &mut mid, _) = kept.select_nth_unstable_by(n / 2, f32::total_cmp);
    let median = if n.is_multiple_of(2) {
        let below = low.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        f64::midpoint(f64::from(below), f64::from(mid))
    } else {
        f64::from(mid)
    };
    let lowest = kept.iter().copied().fold(f32::INFINITY, f32::min);
    let highest = kept.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    (
        Some(f64::from(lowest)),
        Some(median),
        Some(f64::from(highest)),
    )
}
