//! A fixture for compute workflows' tests (P3.02a): one workflow, `fixture.reads`, that reads
//! saved datasets as its parameters say. Its extension doesn't ask for the instrument, so the
//! server runs it as a compute job, beside the microscope's jobs. Given the instrument, it can
//! also snap a frame, and say how even it is (P3.02b).

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Duration;
use tetera_ext_sdk::artifact::{Column, Contents, NewArtifact};
use tetera_ext_sdk::instrument::{Frame, Position, Snap};
use tetera_ext_sdk::{Input, Instrument, Stop, Workflow, WorkflowDescriptor};

/// What to do.
#[derive(Deserialize, JsonSchema)]
#[serde(tag = "does", rename_all = "snake_case", deny_unknown_fields)]
enum Params {
    /// Reads every frame of `dataset`, one at a time: where each was taken, and its samples
    /// added up. With `table`, keeps a table of the positions with the dataset.
    Reads {
        /// The dataset's ID.
        dataset: String,
        /// Whether to keep a table of the positions.
        #[serde(default)]
        table: bool,
        /// Whether the table leaves out the dataset it is kept with.
        #[serde(default)]
        unnamed: bool,
    },
    /// Holds `count` frames of `dataset` at once, frame 0 each time.
    Holds {
        /// The dataset's ID.
        dataset: String,
        /// How many.
        count: usize,
    },
    /// Reads frame `index` of `dataset`, raw or through `recipe`: its samples added up, the
    /// smallest and the largest, how even it is, and its recipe's numbers.
    Frame {
        /// The dataset's ID.
        dataset: String,
        /// The frame's index, from 0.
        index: u64,
        /// The recipe it goes through, if any.
        #[serde(default)]
        recipe: Option<String>,
    },
    /// Snaps a frame, raw or through `recipe`, and says how even it is, with the geometry. It
    /// needs the instrument.
    Snaps {
        /// The recipe it goes through, if any.
        #[serde(default)]
        recipe: Option<String>,
    },
    /// Tries to move the stage, which it may not.
    Moves,
    /// Says how far it has got, over and over, until it is cancelled.
    Waits,
}

/// The workflow.
struct Reads;

impl Workflow for Reads {
    type Params = Params;

    fn descriptor(&self) -> WorkflowDescriptor {
        WorkflowDescriptor::new("fixture.reads", "Reads saved datasets.")
    }

    fn run(&self, instrument: &Instrument<'_>, params: Params) -> Result<Value, Stop> {
        match params {
            Params::Reads {
                dataset,
                table,
                unnamed,
            } => reads(instrument, &dataset, table, unnamed),
            Params::Holds { dataset, count } => {
                let mut held = Vec::new();
                for _ in 0..count {
                    held.push(instrument.read_frame(&dataset, 0)?);
                }
                Ok(json!({ "held": held.len() }))
            }
            Params::Frame {
                dataset,
                index,
                recipe,
            } => {
                let frame = match &recipe {
                    Some(r) => instrument.read_frame_through(&dataset, index, r)?,
                    None => instrument.read_frame(&dataset, index)?,
                };
                let samples = samples(&frame)?;
                Ok(json!({
                    "sum": samples.sum, "least": samples.least, "most": samples.most,
                    "channels": samples.channels, "evenness": samples.evenness,
                    "at": frame.position(), "numbers": frame.numbers(),
                }))
            }
            Params::Snaps { recipe } => {
                let geometry = instrument.state()?.geometry;
                let frame = instrument.snap(&Snap {
                    recipe,
                    settle_ms: None,
                })?;
                let samples = samples(&frame)?;
                Ok(json!({
                    "evenness": samples.evenness, "channels": samples.channels,
                    "geometry": geometry,
                }))
            }
            Params::Moves => {
                instrument.move_to(Position::default())?;
                Ok(json!("moved"))
            }
            Params::Waits => loop {
                instrument.progress(0.5, "waiting")?;
                std::thread::sleep(Duration::from_millis(5));
            },
        }
    }
}

/// A frame's samples, added up.
fn sum(frame: &Frame<'_>) -> Result<u64, Stop> {
    Ok(samples(frame)?.sum)
}

/// What a frame's samples are.
struct Samples {
    /// Added up.
    sum: u64,
    /// The smallest, and the largest.
    least: u64,
    most: u64,
    /// How many to a pixel.
    channels: u32,
    /// How far the brightest or the darkest of a 4 × 4 grid of patches is from the whole
    /// frame's mean, as a fraction of it: 0 is perfectly even. Each patch's width and height
    /// are even, so a raw frame's patches each hold as many of each colour.
    evenness: f64,
}

/// What `frame`'s samples are.
fn samples(frame: &Frame<'_>) -> Result<Samples, Stop> {
    match frame.image()? {
        Input::Raw(raw) => Ok(measure(raw.sites.width(), 1, raw.sites.rows())),
        Input::U16(image) => Ok(measure(image.width(), image.channels(), image.rows())),
        Input::U8(image) => Ok(measure(image.width(), image.channels(), image.rows())),
        _ => Err("another kind of frame".into()),
    }
}

/// What the samples of `rows`, each `width` pixels of `channels` samples, are.
fn measure<'r, T: Copy + Into<u64> + 'r>(
    width: u32,
    channels: u32,
    rows: impl Iterator<Item = &'r [T]>,
) -> Samples {
    let rows: Vec<&[T]> = rows.collect();
    let (width, height) = (width as usize, rows.len());
    let channels = channels as usize;
    // Patches of an even size, the grid at the frame's middle.
    let (pw, ph) = ((width / 4) & !1, (height / 4) & !1);
    let (x0, y0) = ((width - 4 * pw) / 2, (height - 4 * ph) / 2);
    let mut patches = [[0u64; 4]; 4];
    let (mut sum, mut least, mut most) = (0u64, u64::MAX, 0u64);
    for (y, row) in rows.iter().enumerate() {
        for (x, pixel) in row[..width * channels].chunks(channels).enumerate() {
            let value: u64 = pixel.iter().map(|s| (*s).into()).sum();
            sum += value;
            for s in pixel {
                least = least.min((*s).into());
                most = most.max((*s).into());
            }
            let (px, py) = (
                x.wrapping_sub(x0) / pw.max(1),
                y.wrapping_sub(y0) / ph.max(1),
            );
            if px < 4 && py < 4 && pw > 0 && ph > 0 {
                patches[py][px] += value;
            }
        }
    }
    let mean = |total: u64, pixels: usize| total as f64 / pixels as f64;
    let whole = mean(sum, width * height);
    let evenness = patches
        .iter()
        .flatten()
        .map(|p| (mean(*p, pw * ph) - whole).abs() / whole)
        .fold(0.0, f64::max);
    Samples {
        sum,
        least,
        most,
        channels: channels as u32,
        evenness,
    }
}

fn reads(
    instrument: &Instrument<'_>,
    dataset: &str,
    table: bool,
    unnamed: bool,
) -> Result<Value, Stop> {
    let about = instrument.dataset_info(dataset)?;
    let mut positions = Vec::new();
    let mut sums = Vec::new();
    for index in 0..about.frames {
        let frame = instrument.read_frame(dataset, index)?;
        let at = frame.position();
        positions.push([at.x, at.y, at.z]);
        sums.push(sum(&frame)?);
        instrument.progress((index + 1) as f64 / about.frames as f64, "reading")?;
    }
    if table {
        let columns = ["x", "y", "z"].map(|c| Column::number(c, "µm")).to_vec();
        let rows = positions
            .iter()
            .map(|p| p.iter().map(|v| (*v).into()).collect())
            .collect();
        let mut positions = NewArtifact::new("positions", Contents::Table { columns, rows })
            .summary("Where each frame was taken.");
        if !unnamed {
            positions = positions.dataset(dataset);
        }
        instrument.artifacts().begin(&positions)?.finish()?;
    }
    Ok(json!({
        "about": {
            "frames": about.frames, "width": about.width, "height": about.height,
            "bayer": about.bayer, "bits": about.bits, "pixel_size_um": about.pixel_size_um,
            "objective": about.objective.map(|o| o.name),
        },
        "each": about.each.iter().map(|p| json!({ "at": p.position, "ms": p.time_ms })).collect::<Vec<_>>(),
        "positions": positions,
        "sums": sums,
    }))
}

tetera_ext_sdk::export!(workflows: [Reads]);
