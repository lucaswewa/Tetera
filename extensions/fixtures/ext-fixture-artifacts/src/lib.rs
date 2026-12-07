//! A fixture for the artifacts' tests (P2.07a′): a node and a workflow that make the artifacts
//! their parameters say, well or badly. The workflow also writes pyramids by regions (P3.02d),
//! and volumes plane by plane (P3.07a).
//!
//! Sample `i` of part `n`, or of region `n`, is `7 i + n`, as its type holds it. A pyramid
//! written in tiles has sample `c` at (x, y) `x + 2 y + 85 c`, modulo 256; a volume written by
//! planes, at (x, y, z), `x + 2 y + 3 z + 85 c`, modulo 256.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use tetera_ext_sdk::artifact::{Artifacts, Contents, NewArtifact, NewPyramid, Pixels, SampleType};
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

/// A pyramid to write by regions.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ByRegions {
    /// Its name.
    name: String,
    /// Its largest level's width and height.
    size: [u32; 2],
    /// Its channels.
    channels: u8,
    /// Its samples' type.
    sample: String,
    /// The dataset it names, if it names one.
    #[serde(default)]
    dataset: Option<String>,
    /// The regions to give, in turn: each its top left, and its width and height.
    #[serde(default)]
    regions: Vec<([u32; 2], [u32; 2])>,
    /// Or tiles of this side over the whole picture, row by row, as the progress says.
    #[serde(default)]
    tiles: Option<u32>,
    /// Leaves it open until the run ends, and never finishes it.
    #[serde(default)]
    leave: bool,
}

/// A volume to write plane by plane.
#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ByPlanes {
    /// Its name.
    name: String,
    /// Its width, height and planes.
    size: [u32; 3],
    /// Its channels.
    channels: u8,
    /// Its samples' type.
    sample: String,
    /// A pixel's side, µm, if it is known.
    #[serde(default)]
    pixel_size_um: Option<f64>,
    /// From one plane to the next, µm, if it is known.
    #[serde(default)]
    z_step_um: Option<f64>,
    /// The dataset it names, if it names one.
    #[serde(default)]
    dataset: Option<String>,
    /// Leaves it open until the run ends, and never finishes it.
    #[serde(default)]
    leave: bool,
}

/// `samples` as `sample` says, lent for a call.
fn lent<T>(
    sample: SampleType,
    samples: impl Iterator<Item = usize>,
    then: impl FnOnce(Pixels<'_>) -> T,
) -> T {
    match sample {
        SampleType::U8 => then(Pixels::U8(&samples.map(|v| v as u8).collect::<Vec<_>>())),
        SampleType::U16 => then(Pixels::U16(&samples.map(|v| v as u16).collect::<Vec<_>>())),
        SampleType::F32 => then(Pixels::F32(&samples.map(|v| v as f32).collect::<Vec<_>>())),
    }
}

/// Writes `pyramid`: its id, or none for one that is left.
fn by_regions(instrument: &Instrument<'_>, pyramid: &ByRegions) -> Result<Option<String>, Stop> {
    let sample: SampleType =
        serde_json::from_value(json!(pyramid.sample)).map_err(|e| e.to_string())?;
    let mut new = NewPyramid::new(&pyramid.name, pyramid.size, pyramid.channels, sample);
    if let Some(dataset) = &pyramid.dataset {
        new = new.dataset(dataset);
    }
    let artifact = instrument.artifacts().begin_by_regions(&new)?;
    for (n, (at, size)) in pyramid.regions.iter().enumerate() {
        let count = size[0] as usize * size[1] as usize * usize::from(pyramid.channels);
        let samples = (0..count).map(|i| i * 7 + n);
        lent(sample, samples, |pixels| {
            artifact.region(*at, *size, pixels)
        })?;
    }
    if let Some(side) = pyramid.tiles {
        let ([w, h], c) = (pyramid.size, u32::from(pyramid.channels));
        let (across, down) = (w.div_ceil(side), h.div_ceil(side));
        for (n, (tx, ty)) in (0..down)
            .flat_map(|ty| (0..across).map(move |tx| (tx, ty)))
            .enumerate()
        {
            let at = [tx * side, ty * side];
            let size = [side.min(w - at[0]), side.min(h - at[1])];
            let pixel = (0..size[1]).flat_map(|y| (0..size[0]).map(move |x| (x, y)));
            let samples = pixel.flat_map(|(x, y)| {
                (0..c).map(move |c| ((at[0] + x + 2 * (at[1] + y) + 85 * c) % 256) as usize)
            });
            lent(sample, samples, |pixels| artifact.region(at, size, pixels))?;
            let message = format!("tile {} of {}", n + 1, across * down);
            instrument.progress((n + 1) as f64 / f64::from(across * down), &message)?;
        }
    }
    if pyramid.leave {
        std::mem::forget(artifact);
        return Ok(None);
    }
    artifact.finish().map(Some)
}

/// Writes `volume`, a plane at a time, as the progress says: its id, or none for one that is left.
fn by_planes(instrument: &Instrument<'_>, volume: &ByPlanes) -> Result<Option<String>, Stop> {
    let sample: SampleType =
        serde_json::from_value(json!(volume.sample)).map_err(|e| e.to_string())?;
    let ([w, h, d], c) = (volume.size, u32::from(volume.channels));
    let contents = Contents::Volume {
        width: w,
        height: h,
        planes: d,
        channels: volume.channels,
        sample,
        pixel_size_um: volume.pixel_size_um,
        z_step_um: volume.z_step_um,
    };
    let mut new = NewArtifact::new(&volume.name, contents);
    if let Some(dataset) = &volume.dataset {
        new = new.dataset(dataset);
    }
    let mut artifact = instrument.artifacts().begin(&new)?;
    for z in 0..d {
        let pixel = (0..h).flat_map(|y| (0..w).map(move |x| (x, y)));
        let samples = pixel
            .flat_map(|(x, y)| (0..c).map(move |c| ((x + 2 * y + 3 * z + 85 * c) % 256) as usize));
        artifact = lent(sample, samples, |pixels| artifact.part(z, pixels))?;
        instrument.progress(
            f64::from(z + 1) / f64::from(d),
            &format!("plane {} of {d}", z + 1),
        )?;
    }
    if volume.leave {
        std::mem::forget(artifact);
        return Ok(None);
    }
    artifact.finish().map(Some)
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
    /// Writes a pyramid by regions.
    Regions(ByRegions),
    /// Writes a volume plane by plane.
    Planes(ByPlanes),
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
                Act::Dataset(name) => instrument.dataset(NewDataset::new("p", &name, 1))?,
                Act::Frame => {
                    instrument.add(&instrument.snap(&Snap::default())?)?;
                }
                Act::Finish => {
                    instrument.finish()?;
                }
                Act::Make(make) => {
                    finished.extend(made(instrument.artifacts(), &make, &finished)?);
                }
                Act::Regions(pyramid) => finished.extend(by_regions(instrument, &pyramid)?),
                Act::Planes(volume) => finished.extend(by_planes(instrument, &volume)?),
                Act::Fail => return Err("it is meant to fail".into()),
            }
        }
        Ok(json!(finished))
    }
}

tetera_ext_sdk::export!(nodes: [Makes], workflows: [Does]);
