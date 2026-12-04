//! Saved datasets, read by a workflow (P3.02a, ADR-0029): what each holds, and its frames as
//! they were stored. These calls don't use the microscope, so a workflow needs no permission
//! for them, and a compute run, one with no microscope at all, has them too.
//!
//! - **A dataset is opened once a run,** at its first call, and only once it is finished.
//! - **A frame read is lent** as a frame taken is, numbered among them, and counts towards the
//!   most that are lent at once.

use crate::batch::frame_value;
use crate::instrument::{WorkflowControl, WorkflowResult};
use std::collections::BTreeMap;
use std::time::Instant;
use tetera_core::frame::format::PixelFormat;
use tetera_core::{Error, Result, StagePos};
use tetera_ext::{Answer, ExtensionWorkflow, Instrument, Run};
use tetera_ext_sdk::instrument as calls;
use tetera_ext_sdk::instrument::Request;
use tetera_store::{DatasetReader, MadeArtifact, Store};

/// The datasets that a run has read, each opened once.
#[derive(Debug, Default)]
pub(crate) struct Reads {
    open: BTreeMap<String, DatasetReader>,
}

impl Reads {
    /// Dataset `id`, opened at its first read.
    fn reader(&mut self, store: &Store, id: &str) -> Result<&DatasetReader> {
        if !self.open.contains_key(id) {
            let reader = store.read(id)?;
            self.open.insert(id.to_owned(), reader);
        }
        Ok(&self.open[id])
    }

    /// What dataset `id` holds.
    pub(crate) fn info(&mut self, store: &Store, id: &str) -> Result<calls::DatasetAbout> {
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
            .map(|f| calls::Place {
                position: f.position.map(position),
                time_ms: first.map_or(0.0, |t| (f.exposure_start.0 as f64 - t.0 as f64) / 1e6),
            })
            .collect();
        let size = spec.pixel_size_um;
        Ok(calls::DatasetAbout {
            id: metadata.id.clone(),
            name: spec.name.clone(),
            frames: reader.frames(),
            width: spec.width,
            height: spec.height,
            bayer: bayer.map(|p| format!("{p:?}").to_uppercase()),
            bits,
            pixel_size_um: (size.is_finite() && size > 0.0).then_some(size),
            objective: objective(&spec.instrument),
            each,
        })
    }

    /// Frame `index` of dataset `id`, lent as frame `number`: the answer, with the frame.
    pub(crate) fn frame(
        &mut self,
        store: &Store,
        id: &str,
        index: u64,
        number: u64,
    ) -> Result<Answer> {
        let reader = self.reader(store, id)?;
        let frames = reader.frames();
        if index >= frames {
            return Err(Error::invalid_argument(format!(
                "dataset {id} has {frames} frames: there is no frame {index}"
            )));
        }
        let metadata = reader.metadata();
        let value = frame_value(reader.read(index)?, &metadata.spec)?;
        let place = metadata.frames.get(index as usize);
        let read = calls::Read {
            frame: number,
            position: place.and_then(|f| f.position).map(position),
        };
        Answer::of(&read)?.lending(&value)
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

/// A compute run's instrument: saved datasets alone, and no microscope.
struct Reader<'a> {
    store: &'a Store,
    control: &'a WorkflowControl<'a>,
    reads: Reads,
    /// The frames lent so far.
    lent: u64,
}

impl Instrument for Reader<'_> {
    fn ask(&mut self, request: Request) -> Result<Answer> {
        match request {
            Request::DatasetInfo { dataset } => Answer::of(&self.reads.info(self.store, &dataset)?),
            Request::ReadFrame { dataset, index } => {
                self.lent += 1;
                self.reads.frame(self.store, &dataset, index, self.lent)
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
        let dataset = dataset.ok_or_else(|| {
            Error::invalid_argument(format!(
                "a workflow without the instrument makes no dataset: artifact {:?} must name the one it is kept with",
                made.new.name
            ))
        })?;
        self.store.keep_artifact(&dataset, made, None)?;
        Ok(())
    }
}

/// Runs `workflow`, whose extension doesn't have the `instrument` permission, with `params`, as
/// a compute run: it reads saved datasets, and keeps its artifacts with those it names. It makes
/// no datasets, and never touches the microscope.
pub fn run_compute(
    store: &Store,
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
        store,
        control,
        reads: Reads::default(),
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
