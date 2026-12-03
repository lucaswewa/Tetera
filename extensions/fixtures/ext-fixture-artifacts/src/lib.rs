//! A fixture for the artifacts' tests (P2.07a′): a node and a workflow that make the artifacts
//! their parameters say, well or badly.
//!
//! Sample `i` of part `n` is `7 i + n`, as its type holds it.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use tetera_ext_sdk::artifact::{Artifacts, Contents, NewArtifact, Pixels, SampleType};
use tetera_ext_sdk::instrument::{NewDataset, Snap};
use tetera_ext_sdk::{
    Host, ImageMut, Input, Instrument, Node, NodeDescriptor, Outputs, Port, PortType, Step, Stop,
    Workflow, WorkflowDescriptor,
};

/// An artifact to make.
#[derive(Clone, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Make {
    /// What it is, as the SDK's type says. A report's `"#0"` shows the first one finished.
    artifact: Value,
    /// The parts to give: each its number, its samples' type and how many there are.
    #[serde(default)]
    parts: Vec<(u32, String, usize)>,
    /// Leaves it open until the run ends, and never finishes it.
    #[serde(default)]
    leave: bool,
}

/// Makes `make`, showing those `finished`: its id, or none for one that is left.
fn made(
    artifacts: Artifacts<'_>,
    make: &Make,
    finished: &[String],
) -> Result<Option<String>, Stop> {
    let mut new: NewArtifact =
        serde_json::from_value(make.artifact.clone()).map_err(|e| e.to_string())?;
    if let Contents::Report { shows, .. } = &mut new.contents {
        for id in shows {
            let place = id.strip_prefix('#').and_then(|n| n.parse::<usize>().ok());
            if let Some(there) = place.and_then(|n| finished.get(n)) {
                id.clone_from(there);
            }
        }
    }
    let mut artifact = artifacts.begin(&new)?;
    for (part, sample, count) in &make.parts {
        let samples = || (0..*count).map(|i| i * 7 + *part as usize);
        let sample: SampleType =
            serde_json::from_value(json!(sample)).map_err(|e| e.to_string())?;
        artifact = match sample {
            SampleType::U8 => {
                let samples: Vec<u8> = samples().map(|v| v as u8).collect();
                artifact.part(*part, Pixels::U8(&samples))?
            }
            SampleType::U16 => {
                let samples: Vec<u16> = samples().map(|v| v as u16).collect();
                artifact.part(*part, Pixels::U16(&samples))?
            }
            SampleType::F32 => {
                let samples: Vec<f32> = samples().map(|v| v as f32).collect();
                artifact.part(*part, Pixels::F32(&samples))?
            }
        };
    }
    if make.leave {
        // It isn't dropped either: the host clears what is left.
        std::mem::forget(artifact);
        return Ok(None);
    }
    artifact.finish().map(Some)
}

/// What the node does.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct NodeParams {
    /// What each run makes.
    make: Vec<Make>,
    /// The run that fails, having made them: the first is 0.
    #[serde(default)]
    fails_at: Option<u64>,
}

/// The node: its image as it is, and the artifacts made.
struct Makes;

impl Node for Makes {
    type Params = NodeParams;

    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor::new("fixture.makes", "Makes the artifacts its parameters say.")
            .input(Port::new("image", PortType::ANY_IMAGE, "An image."))
            .output(Port::new("image", PortType::ANY_IMAGE, "The image.").follows("image"))
            .stateful()
    }

    fn prepare(&self, params: NodeParams) -> Result<Box<dyn Step>, String> {
        Ok(Box::new(Making { params, runs: 0 }))
    }
}

struct Making {
    params: NodeParams,
    runs: u64,
}

impl Step for Making {
    fn run(
        &mut self,
        host: &Host<'_>,
        inputs: &[Input<'_>],
        outputs: &mut Outputs<'_>,
    ) -> Result<(), String> {
        let mut finished = Vec::new();
        for make in &self.params.make {
            finished.extend(made(host.artifacts(), make, &finished)?);
        }
        let run = self.runs;
        self.runs += 1;
        if self.params.fails_at == Some(run) {
            return Err("it is meant to fail".into());
        }
        match &inputs[0] {
            Input::U8(image) => copy(
                image.rows(),
                outputs.u8(0, image.width(), image.height(), image.channels())?,
            ),
            Input::U16(image) => copy(
                image.rows(),
                outputs.u16(0, image.width(), image.height(), image.channels())?,
            ),
            _ => return Err("another kind of image".into()),
        }
        Ok(())
    }
}

/// Copies `rows` into `out`.
fn copy<'a, T: Copy + 'a>(rows: impl Iterator<Item = &'a [T]>, mut out: ImageMut<'_, T>) {
    for (y, row) in (0..).zip(rows) {
        out.row_mut(y).copy_from_slice(row);
    }
}

/// One thing the workflow does.
#[derive(Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum Act {
    /// Starts dataset `name`, of one frame.
    Dataset(String),
    /// Adds a frame to it.
    Frame,
    /// Finishes it.
    Finish,
    /// Makes an artifact.
    Make(Make),
    /// Fails.
    Fail,
}

/// What the workflow does, in turn.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Acts {
    acts: Vec<Act>,
}

/// The workflow: the ids of the artifacts it finished.
struct Does;

impl Workflow for Does {
    type Params = Acts;

    fn descriptor(&self) -> WorkflowDescriptor {
        WorkflowDescriptor::new("fixture.keeps", "Makes the artifacts its parameters say.")
    }

    fn run(&self, instrument: &Instrument<'_>, params: Acts) -> Result<Value, Stop> {
        let mut finished = Vec::new();
        for act in params.acts {
            match act {
                Act::Dataset(name) => instrument.dataset(NewDataset {
                    project: "p".into(),
                    name,
                    frames: 1,
                })?,
                Act::Frame => {
                    instrument.add(&instrument.snap(&Snap::default())?)?;
                }
                Act::Finish => {
                    instrument.finish()?;
                }
                Act::Make(make) => {
                    finished.extend(made(instrument.artifacts(), &make, &finished)?);
                }
                Act::Fail => return Err("it is meant to fail".into()),
            }
        }
        Ok(json!(finished))
    }
}

tetera_ext_sdk::export!(nodes: [Makes], workflows: [Does]);
