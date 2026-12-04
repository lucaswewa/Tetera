//! A fixture for compute workflows' tests (P3.02a): one workflow, `fixture.reads`, that reads
//! saved datasets as its parameters say. Its extension doesn't ask for the instrument, so the
//! server runs it as a compute job, beside the microscope's jobs.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::Duration;
use tetera_ext_sdk::artifact::{Column, Contents, NewArtifact};
use tetera_ext_sdk::instrument::{Frame, Position};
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
    /// Reads frame `index` of `dataset`.
    Frame {
        /// The dataset's ID.
        dataset: String,
        /// The frame's index, from 0.
        index: u64,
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
            Params::Frame { dataset, index } => {
                let frame = instrument.read_frame(&dataset, index)?;
                Ok(json!({ "sum": sum(&frame)?, "at": frame.position() }))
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
    let add = |row: &[u16]| row.iter().map(|s| u64::from(*s)).sum::<u64>();
    match frame.image()? {
        Input::Raw(raw) => Ok(raw.sites.rows().map(add).sum()),
        Input::U16(image) => Ok(image.rows().map(add).sum()),
        _ => Err("another kind of frame".into()),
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
