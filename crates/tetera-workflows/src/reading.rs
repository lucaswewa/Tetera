//! Saved datasets, read by a workflow (P3.02a, ADR-0029): what each holds, and its frames as
//! they were stored. These calls don't use the microscope, so a workflow needs no permission
//! for them, and a compute run, one with no microscope at all, has them too.
//!
//! - **A dataset is opened once a run,** at its first call, and only once it is finished.
//! - **A frame read is lent** as a frame taken is, numbered among them, and counts towards the
//!   most that are lent at once.
//! - **A frame read may go through a recipe** (P3.02b), which takes the dataset's own
//!   calibration: its masters and its colour.
//! - **Its geometry** is the one it recorded, or else its calibration's, or else nominal.

use crate::batch::frame_value;
use crate::instrument::{WorkflowControl, WorkflowResult};
use crate::through::Recipes;
use crate::{geometry, masters};
use std::collections::BTreeMap;
use std::time::Instant;
use tetera_compute::Compute;
use tetera_core::frame::format::PixelFormat;
use tetera_core::{Error, Result, StagePos};
use tetera_ext::{Answer, ExtensionWorkflow, Instrument, Run};
use tetera_ext_sdk::instrument as calls;
use tetera_ext_sdk::instrument::Request;
use tetera_pipeline::{Recipe, Registry};
use tetera_store::calibration::{CalibrationSet, Calibrations};
use tetera_store::{ArtifactWriter, DatasetReader, MadeArtifact, Maker, NewArtifact, Store};

/// The datasets that a run has read, each opened once, with the calibration set it names.
#[derive(Debug, Default)]
pub(crate) struct Reads {
    open: BTreeMap<String, DatasetReader>,
    sets: BTreeMap<String, Option<CalibrationSet>>,
}

/// A frame to read: the dataset's ID, the frame's index, and the recipe it goes through.
pub(crate) type ToRead<'r> = (&'r str, u64, Option<&'r str>);

impl Reads {
    /// Dataset `id`, opened at its first read.
    fn reader(&mut self, store: &Store, id: &str) -> Result<&DatasetReader> {
        if !self.open.contains_key(id) {
            let reader = store.read(id)?;
            self.open.insert(id.to_owned(), reader);
        }
        Ok(&self.open[id])
    }

    /// The calibration set that dataset `id` names, read once.
    fn set(
        &mut self,
        store: &Store,
        calibrations: Option<&Calibrations>,
        id: &str,
    ) -> Result<Option<CalibrationSet>> {
        if !self.sets.contains_key(id) {
            let spec = self.reader(store, id)?.metadata().spec.clone();
            let set = masters::named(calibrations, &spec)?;
            self.sets.insert(id.to_owned(), set);
        }
        Ok(self.sets[id].clone())
    }

    /// What dataset `id` holds.
    pub(crate) fn info(
        &mut self,
        store: &Store,
        calibrations: Option<&Calibrations>,
        id: &str,
    ) -> Result<calls::DatasetAbout> {
        let set = self.set(store, calibrations, id)?;
        let reader = self.reader(store, id)?;
        let metadata = reader.metadata();
        let spec = &metadata.spec;
        let (bayer, bits) = match spec.format {
            PixelFormat::Bayer8 { pattern } => (Some(pattern), 8),
            PixelFormat::Bayer16 {
                pattern,
                significant_bits,
            } => (Some(pattern), significant_bits),
            other => (None, 8 * other.bytes_per_sample() as u8),
        };
        let first = metadata.frames.first().map(|f| f.exposure_start);
        let each = metadata
            .frames
            .iter()
            .enumerate()
            .map(|(i, f)| calls::Place {
                position: f.position.map(position),
                time_ms: first.map_or(0.0, |t| (f.exposure_start.0 as f64 - t.0 as f64) / 1e6),
                name: metadata.name(i).map(str::to_owned),
            })
            .collect();
        Ok(calls::DatasetAbout {
            id: metadata.id.clone(),
            name: spec.name.clone(),
            frames: reader.frames(),
            width: spec.width,
            height: spec.height,
            bayer: bayer.map(|p| format!("{p:?}").to_uppercase()),
            bits,
            pixel_size_um: spec.pixel_size_um,
            objective: objective(&spec.instrument),
            each,
            geometry: geometry::of_dataset(spec, set.as_ref()),
            plan: spec.instrument.get("plan").cloned(),
        })
    }

    /// Frame `index` of dataset `id`, through `recipe` if one is named, lent as frame
    /// `number`: the answer, with the frame.
    pub(crate) fn frame(
        &mut self,
        recipes: &mut Recipes<'_>,
        store: &Store,
        calibrations: Option<&Calibrations>,
        (id, index, recipe): ToRead<'_>,
        number: u64,
    ) -> Result<Answer> {
        let frames = self.reader(store, id)?.frames();
        if index >= frames {
            return Err(Error::invalid_argument(format!(
                "dataset {id} has {frames} frames: there is no frame {index}"
            )));
        }
        let (set, recipe) = match recipe {
            Some(name) => {
                let set = self.set(store, calibrations, id)?;
                let whose = format!("dataset {id}'s calibration");
                let key = recipes.plan(name, set.as_ref(), &whose)?;
                (set, Some(key))
            }
            None => (None, None),
        };
        let reader = &self.open[id];
        let metadata = reader.metadata();
        let value = frame_value(reader.read(index)?, &metadata.spec)?;
        let meta = metadata
            .frames
            .get(index as usize)
            .cloned()
            .unwrap_or_default();
        let mut read = calls::Read {
            frame: number,
            position: meta.position.map(position),
            numbers: BTreeMap::new(),
        };
        match recipe {
            None => Answer::of(&read)?.lending(&value),
            Some(key) => {
                let (image, numbers) = recipes.run(&key, value, &meta, set.as_ref())?;
                read.numbers = numbers;
                Answer::of(&read)?.lending(&image)
            }
        }
    }
}

fn position(p: StagePos) -> calls::Position {
    calls::Position {
        x: p.x.um(),
        y: p.y.um(),
        z: p.z.um(),
    }
}

/// The objective that a dataset's `instrument` says was fitted, if it says: captures, scans
/// and workflows keep it in the same place.
fn objective(instrument: &serde_json::Value) -> Option<calls::Objective> {
    let fitted = &instrument["instrument"]["objective"];
    Some(calls::Objective {
        name: fitted["name"].as_str()?.to_owned(),
        magnification: fitted["magnification"].as_f64()?,
        numerical_aperture: fitted["numerical_aperture"].as_f64()?,
    })
}

/// Says how far a run has got, as its workflow asked.
pub(crate) fn progress(control: &WorkflowControl<'_>, done: f64, message: &str) -> Result<Answer> {
    if !done.is_finite() {
        return Err(Error::invalid_argument(format!("a progress of {done}")));
    }
    (control.progress)(done.clamp(0.0, 1.0), message);
    Answer::of(&())
}

/// What a compute run works with: saved datasets, and what their frames go through. It has no
/// microscope.
pub struct ComputeRig<'a> {
    /// The saved datasets, and where artifacts are kept.
    pub store: &'a Store,
    /// The calibration sets that datasets name.
    pub calibrations: Option<&'a Calibrations>,
    /// Finds a recipe by its name.
    pub recipes: &'a dyn Fn(&str) -> Result<Recipe>,
    /// The nodes its recipes use.
    pub registry: &'a Registry,
    /// Where its recipes run.
    pub compute: &'a Compute,
}

/// A compute run's instrument: saved datasets alone, and no microscope.
struct Reader<'a> {
    rig: &'a ComputeRig<'a>,
    control: &'a WorkflowControl<'a>,
    reads: Reads,
    recipes: Recipes<'a>,
    /// The frames lent so far.
    lent: u64,
}

impl Instrument for Reader<'_> {
    fn ask(&mut self, request: Request) -> Result<Answer> {
        match request {
            Request::DatasetInfo { dataset } => {
                let calibrations = self.rig.calibrations;
                Answer::of(&self.reads.info(self.rig.store, calibrations, &dataset)?)
            }
            Request::ReadFrame {
                dataset,
                index,
                recipe,
            } => {
                self.lent += 1;
                let read = (dataset.as_str(), index, recipe.as_deref());
                let (store, calibrations) = (self.rig.store, self.rig.calibrations);
                self.reads
                    .frame(&mut self.recipes, store, calibrations, read, self.lent)
            }
            Request::Release { .. } => Answer::of(&()),
            Request::Progress { done, message } => progress(self.control, done, &message),
            // The host refuses these first: a workflow that may use them isn't run here.
            _ => Err(Error::invalid_argument(
                "a compute run has no microscope to use",
            )),
        }
    }

    fn keep(&mut self, made: MadeArtifact, dataset: Option<String>) -> Result<()> {
        let dataset = named(&made.new.name, dataset)?;
        self.rig.store.keep_artifact(&dataset, made, None)?;
        Ok(())
    }

    fn begin(
        &mut self,
        new: NewArtifact,
        maker: Maker,
        dataset: Option<String>,
    ) -> Result<ArtifactWriter> {
        let dataset = named(&new.name, dataset)?;
        self.rig.store.create_artifact(&dataset, new, maker, None)
    }
}

/// The dataset that artifact `name` names: a compute run makes none to keep it with.
fn named(name: &str, dataset: Option<String>) -> Result<String> {
    dataset.ok_or_else(|| {
        Error::invalid_argument(format!(
            "a workflow without the instrument makes no dataset: artifact {name:?} must name the one it is kept with"
        ))
    })
}

/// Runs `workflow`, whose extension doesn't have the `instrument` permission, with `params`, as
/// a compute run: it reads saved datasets, and keeps its artifacts with those it names. It makes
/// no datasets, and never touches the microscope.
pub fn run_compute(
    rig: &ComputeRig<'_>,
    workflow: &ExtensionWorkflow,
    params: &serde_json::Value,
    control: &WorkflowControl<'_>,
) -> Result<WorkflowResult> {
    if workflow.uses_instrument() {
        return Err(Error::internal(format!(
            "`{}` may use the microscope: it runs as a hardware job",
            workflow.id
        )));
    }
    let began = Instant::now();
    let mut reader = Reader {
        rig,
        control,
        reads: Reads::default(),
        recipes: Recipes::new(rig.recipes, rig.registry, rig.compute, rig.calibrations),
        lent: 0,
    };
    let result = workflow.run(
        params,
        Run {
            instrument: &mut reader,
            cancelled: control.cancelled,
            overdue: control.overdue,
            grace: control.grace,
        },
    )?;
    Ok(WorkflowResult {
        result,
        datasets: Vec::new(),
        seconds: began.elapsed().as_secs_f64(),
    })
}

#[cfg(test)]
mod tests;
