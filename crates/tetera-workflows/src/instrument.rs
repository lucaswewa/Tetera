//! The instrument an extension's workflow drives (P2.06a′, ADR-0029): each of its calls, over
//! the HAL, the frame bus, the store and the recipes; and the workflow's run.
//!
//! - **The camera** is switched to full resolution at the first frame, and put back as it was
//!   at the end, whatever happens.
//! - **A frame** is the first exposed once the stage has been still for its settle. Its original
//!   is a copy, kept until the workflow frees it, as the camera has few buffers.
//! - **A cancel** is heard in every wait, within 50 ms. It stops the stage.
//! - **A dataset** is written behind the run (`behind`): a frame added is queued, and written
//!   while the stage moves on. One left open at the end is finished with the frames it has.
//! - **A saved dataset** can be read, as a compute run reads one (`reading`).

use crate::autofocus::{AutofocusRequest, FocusRig, autofocus_while, depth_of_field};
use crate::capture::restore;
use crate::focus::SearchOptions;
use crate::reading::{Reads, progress};
use crate::through::Recipes;
use crate::wait;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tetera_acquire::FrameBus;
use tetera_compute::Compute;
use tetera_core::frame::meta::{FrameMeta, LightState};
use tetera_core::{Error, Result, StagePos, Timestamp, Um};
use tetera_ext::{Answer, ExtensionWorkflow, Instrument, Run};
use tetera_ext_sdk::instrument as calls;
use tetera_ext_sdk::instrument::Request;
use tetera_hal::camera::{Camera, CameraCapabilities, CameraConfig, CameraMode, FrameSink};
use tetera_hal::illumination::Illumination;
use tetera_hal::objective::Objective;
use tetera_hal::stage::{Axis, Stage, StageCapabilities, StageReading};
use tetera_imaging::Mosaic;
use tetera_imaging::focus::FocusMeasure;
use tetera_pipeline::{Recipe, Registry, Value};
use tetera_store::calibration::{CalibrationSet, Calibrations};
use tetera_store::{
    ArtifactWriter, DatasetInfo, DatasetSpec, MadeArtifact, Maker, NewArtifact, Samples, Store,
};

mod behind;

use behind::Behind;

/// How long a move may take to end.
const MOVE: Duration = Duration::from_secs(60);

/// How long a frame may take to come, beyond its settle and two exposures.
const FRAME: Duration = Duration::from_secs(10);

/// The settle when a snap says none, ms.
const SETTLE_MS: f64 = 50.0;

/// The longest settle, ms.
const MAX_SETTLE_MS: f64 = 60_000.0;

/// How long after a light is set a frame may start: how old a stage's reading of the time may
/// be, and the light's own rise.
const LIGHT: Duration = Duration::from_millis(100);

/// What a run works with.
pub struct WorkflowRig<'a> {
    /// The camera.
    pub camera: &'a dyn Camera,
    /// The stage.
    pub stage: &'a dyn Stage,
    /// The light.
    pub light: &'a dyn Illumination,
    /// The frame bus the run's frames come from.
    pub bus: &'a Arc<FrameBus>,
    /// Where datasets go.
    pub store: &'a Store,
    /// Where the live view's frames go, to restart it after the run.
    pub live: Option<Arc<dyn FrameSink>>,
    /// The objective fitted.
    pub objective: Option<Objective>,
    /// The sensor's pixel pitch, µm.
    pub sensor_pixel_um: f64,
    /// A sensor pixel at the sample, unbinned, µm, if calibrated: else the pitch over the
    /// objective's magnification.
    pub pixel_size_um: Option<f64>,
    /// The instrument as it is, for a dataset's metadata.
    pub instrument: serde_json::Value,
    /// Finds a recipe by its name.
    pub recipes: &'a dyn Fn(&str) -> Result<Recipe>,
    /// The nodes its recipes use.
    pub registry: &'a Registry,
    /// Where its recipes run.
    pub compute: &'a Compute,
    /// The calibration sets: their masters, and those that saved datasets name.
    pub calibrations: Option<&'a Calibrations>,
    /// The fitted objective's calibration set in use, if it has one.
    pub calibration: Option<&'a CalibrationSet>,
}

/// How a run is followed, and cancelled.
pub struct WorkflowControl<'a> {
    /// Whether it is cancelled.
    pub cancelled: &'a (dyn Fn() -> bool + Sync),
    /// Told how far it has got, from 0 to 1, and what it is doing.
    pub progress: &'a dyn Fn(f64, &str),
    /// Told each dataset it finishes.
    pub made: &'a dyn Fn(&DatasetInfo),
    /// Told once, if it still runs `grace` after it was cancelled and can't be stopped.
    pub overdue: &'a (dyn Fn() + Sync),
    /// How long it has to stop.
    pub grace: Duration,
}

/// What a run did.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct WorkflowResult {
    /// The workflow's own result.
    pub result: serde_json::Value,
    /// The datasets it made.
    pub datasets: Vec<DatasetInfo>,
    /// How long it took, s.
    pub seconds: f64,
}

/// Runs `workflow` with `params` on `rig`: its result, and the datasets it made. The camera is
/// put back as it was, and a dataset left open is finished, whatever happens.
pub fn run_workflow(
    rig: &WorkflowRig<'_>,
    workflow: &ExtensionWorkflow,
    params: &serde_json::Value,
    control: &WorkflowControl<'_>,
) -> Result<WorkflowResult> {
    let began = Instant::now();
    let about = serde_json::json!({
        "id": workflow.id,
        "extension": workflow.extension(),
        "version": workflow.version(),
        "parameters": params,
    });
    let mut driver = Driver::new(rig, control, about);
    let ran = workflow.run(
        params,
        Run {
            instrument: &mut driver,
            cancelled: control.cancelled,
            overdue: control.overdue,
            grace: control.grace,
        },
    );
    let ended = driver.end();
    let datasets = std::mem::take(&mut driver.made);
    let result = ran?;
    ended?;
    Ok(WorkflowResult {
        result,
        datasets,
        seconds: began.elapsed().as_secs_f64(),
    })
}

/// The instrument, for one run.
struct Driver<'a> {
    rig: &'a WorkflowRig<'a>,
    control: &'a WorkflowControl<'a>,
    /// The workflow and its parameters, for a dataset's metadata.
    about: serde_json::Value,
    /// What the workflow set of the camera.
    asked: calls::Camera,
    /// The camera as it was, and whether it streamed, once it is switched.
    before: Option<(CameraConfig, bool)>,
    /// The camera as the run's frames are taken, while it streams them.
    full: Option<CameraConfig>,
    /// Where the stage was last still, and since when.
    still: Option<(StagePos, Timestamp)>,
    /// From when a frame shows the light as it was last set.
    lit: Option<Timestamp>,
    /// The frames taken.
    taken: u64,
    /// The frames the workflow has, as the camera took them.
    originals: BTreeMap<u64, (Mosaic, FrameMeta)>,
    /// The recipes its frames go through.
    recipes: Recipes<'a>,
    /// The dataset open, written behind the run.
    writer: Option<Behind>,
    /// Those finished.
    made: Vec<DatasetInfo>,
    /// The saved datasets read.
    reads: Reads,
}

/// How long to wait for a frame after a settle, at an exposure.
fn patience(settle: Duration, exposure: Duration) -> Duration {
    FRAME + settle + exposure * 2
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1e3
}

fn position(p: StagePos) -> calls::Position {
    calls::Position {
        x: p.x.um(),
        y: p.y.um(),
        z: p.z.um(),
    }
}

impl<'a> Driver<'a> {
    fn new(
        rig: &'a WorkflowRig<'a>,
        control: &'a WorkflowControl<'a>,
        about: serde_json::Value,
    ) -> Self {
        Self {
            rig,
            control,
            about,
            asked: calls::Camera::default(),
            before: None,
            full: None,
            still: None,
            lit: None,
            taken: 0,
            originals: BTreeMap::new(),
            recipes: Recipes::new(rig.recipes, rig.registry, rig.compute, rig.calibrations),
            writer: None,
            made: Vec::new(),
            reads: Reads::default(),
        }
    }

    /// An error, once the run is cancelled.
    fn check(&self) -> Result<()> {
        if (self.control.cancelled)() {
            return Err(Error::cancelled("the run was cancelled"));
        }
        Ok(())
    }

    /// A sensor pixel at the sample, unbinned, µm.
    fn pixel(&self) -> f64 {
        let rig = self.rig;
        let magnification = rig.objective.as_ref().map_or(1.0, |o| o.magnification);
        rig.pixel_size_um
            .unwrap_or(rig.sensor_pixel_um / magnification)
    }

    /// A pixel at the sample, µm, of a frame `width` pixels wide: larger than the sensor's
    /// own when it is binned, the first mode being the whole sensor.
    fn frame_pixel(&self, width: u32) -> f64 {
        let modes = self.rig.camera.capabilities().modes;
        let whole = modes.first().map_or(width, |m| m.width);
        self.pixel() * f64::from(whole) / f64::from(width.max(1))
    }

    /// The camera as the run's frames are taken: the whole sensor, or binned as `asked`, with
    /// what else was asked.
    fn config(&self, asked: &calls::Camera) -> Result<CameraConfig> {
        let base = match (&self.full, &self.before) {
            (Some(full), _) => full.clone(),
            (None, Some((before, _))) => before.clone(),
            (None, None) => self.rig.camera.config(),
        };
        let exposure = match asked.exposure_ms {
            Some(ms) => Duration::try_from_secs_f64(ms / 1e3)
                .map_err(|e| Error::invalid_argument(format!("an exposure of {ms} ms: {e}")))?,
            None => base.exposure,
        };
        let capabilities = self.rig.camera.capabilities();
        // The whole sensor's mode, or one binned (P3.09a), at its deepest bits (P5.03c″).
        let mode = binned_mode(&capabilities, asked.binning())?;
        let config = CameraConfig {
            mode,
            bit_depth: capabilities.deepest(mode)?,
            roi: None,
            binning: Default::default(),
            exposure,
            gain: asked.gain.unwrap_or(base.gain),
            ..base
        };
        capabilities.check(&config)?;
        Ok(config)
    }

    fn state(&self) -> Result<calls::State> {
        let rig = self.rig;
        let config = self.config(&self.asked)?;
        let layout = rig.camera.capabilities().layout(&config)?;
        let pixel = self.frame_pixel(layout.width);
        let lights = rig.light.capabilities().channels;
        Ok(calls::State {
            position: position(rig.stage.reading()?.position),
            objective: rig.objective.as_ref().map(|o| calls::Objective {
                name: o.name.clone(),
                magnification: o.magnification,
                numerical_aperture: o.numerical_aperture,
            }),
            lights: lights
                .iter()
                .map(|c| self.lamp(&c.name))
                .collect::<Result<_>>()?,
            camera: camera(&config, self.asked.binning()),
            field: [
                f64::from(layout.width) * pixel,
                f64::from(layout.height) * pixel,
            ],
            geometry: crate::geometry::geometry(
                pixel,
                layout.width,
                layout.height,
                crate::geometry::measured(rig.calibration),
            ),
            travel: travel(&rig.stage.capabilities())?,
            depth_of_field_um: rig.objective.as_ref().map(|o| {
                depth_of_field(o.magnification, o.numerical_aperture, rig.sensor_pixel_um)
            }),
        })
    }

    /// The light `channel`, as it is.
    fn lamp(&self, channel: &str) -> Result<calls::Light> {
        let state = self.rig.light.state(channel)?;
        Ok(calls::Light {
            channel: channel.to_owned(),
            on: state.on,
            intensity: state.intensity,
            colour_temperature_k: state.colour_temperature_k,
        })
    }

    fn light(&mut self, set: calls::Light) -> Result<calls::Light> {
        self.rig.light.set(
            &set.channel,
            LightState {
                on: set.on,
                intensity: set.intensity,
                colour_temperature_k: set.colour_temperature_k,
            },
        )?;
        self.lit = Some(self.rig.stage.reading()?.at.saturating_add(LIGHT));
        self.lamp(&set.channel)
    }

    fn set_camera(&mut self, set: calls::Camera) -> Result<calls::Camera> {
        let asked = calls::Camera {
            exposure_ms: set.exposure_ms.or(self.asked.exposure_ms),
            gain: set.gain.or(self.asked.gain),
            binning: set.binning.or(self.asked.binning),
        };
        let config = self.config(&asked)?;
        if let Some(open) = &self.writer
            && asked.binning() != self.asked.binning()
        {
            return Err(Error::busy(format!(
                "dataset {} is open, its frames all one size: finish it before binning {} × {}",
                open.id(),
                asked.binning(),
                asked.binning()
            )));
        }
        self.asked = asked;
        if self.full.take().is_some() {
            self.stream(config.clone())?;
        }
        Ok(camera(&config, self.asked.binning()))
    }

    /// The camera streaming into the bus as `config` says.
    fn stream(&mut self, config: CameraConfig) -> Result<()> {
        let camera = self.rig.camera;
        if camera.is_streaming() {
            camera.stop()?;
        }
        camera.configure(&config)?;
        camera.start(self.rig.bus.clone())?;
        self.full = Some(config);
        Ok(())
    }

    /// Waits until the stage is still. A cancel, or a move that takes too long, stops it.
    fn wait(&mut self) -> Result<StageReading> {
        let reading = wait::still(self.rig.stage, MOVE, &|| self.check())?;
        self.still = Some((reading.position, reading.at));
        Ok(reading)
    }

    fn move_to(&mut self, to: calls::Position) -> Result<calls::Position> {
        self.still = None;
        let to = StagePos::new(Um(to.x), Um(to.y), Um(to.z));
        self.rig.stage.move_to(to, None)?;
        Ok(position(self.wait()?.position))
    }

    fn snap(&mut self, how: calls::Snap) -> Result<Answer> {
        let settle_ms = how.settle_ms.unwrap_or(SETTLE_MS);
        if !(0.0..=MAX_SETTLE_MS).contains(&settle_ms) {
            return Err(Error::invalid_argument(format!(
                "a settle of {settle_ms} ms: it is from 0 to {MAX_SETTLE_MS}"
            )));
        }
        // Before the camera is touched: a recipe that can't be used is refused.
        let set = self.rig.calibration;
        let recipe = match &how.recipe {
            Some(name) => Some(self.recipes.plan(name, set, "the calibration in use")?),
            None => None,
        };
        if self.full.is_none() {
            let config = self.config(&self.asked)?;
            let camera = self.rig.camera;
            if self.before.is_none() {
                self.before = Some((camera.config(), camera.is_streaming()));
            }
            self.stream(config)?;
        }
        let exposure = self.full.as_ref().map_or(Duration::ZERO, |c| c.exposure);
        let here = self.wait_if_moving()?;
        let since = match self.still {
            Some((at, since)) if at == here.position => since,
            _ => here.at,
        };
        let settle = Duration::from_secs_f64(settle_ms / 1e3);
        let from = since.saturating_add(settle);
        let from = self.lit.map_or(from, |lit| from.max(lit));
        let most = patience(settle, exposure);
        let frame = wait::frame(self.rig.bus, from, most, &|| self.check())?;
        let after = self.rig.stage.reading()?.position;
        if after != here.position {
            return Err(Error::hardware(format!(
                "the stage moved from {:?} to {after:?} while a frame was taken",
                here.position
            )));
        }
        let mut meta = frame.meta().clone();
        meta.position = Some(here.position);
        let mosaic = Mosaic::from_frame(&frame)?;
        drop(frame);
        let mut snapped = calls::Snapped {
            frame: self.taken + 1,
            position: position(here.position),
            numbers: BTreeMap::new(),
        };
        let value = Value::Raw(mosaic);
        let answer = match &recipe {
            None => Answer::of(&snapped)?.lending(&value)?,
            Some(key) => {
                let (image, numbers) = self.recipes.run(key, value.clone(), &meta, set)?;
                snapped.numbers = numbers;
                Answer::of(&snapped)?.lending(&image)?
            }
        };
        self.taken = snapped.frame;
        if let Value::Raw(mosaic) = value {
            self.originals.insert(self.taken, (mosaic, meta));
        }
        Ok(answer)
    }

    /// Where the stage is, once it is still.
    fn wait_if_moving(&mut self) -> Result<StageReading> {
        let reading = self.rig.stage.reading()?;
        if reading.state.is_still() {
            return Ok(reading);
        }
        self.wait()
    }

    fn autofocus(&mut self, options: calls::FocusOptions) -> Result<calls::Focused> {
        let request = focus_request(options)?;
        if let Some(z) = options.around {
            let here = self.rig.stage.reading()?.position;
            let (x, y) = (here.x.um(), here.y.um());
            self.move_to(calls::Position { x, y, z })?;
        }
        let rig = self.rig;
        self.still = None;
        let focusing = FocusRig {
            camera: rig.camera,
            stage: rig.stage,
            bus: rig.bus,
            live: rig.live.clone(),
            objective: rig.objective.clone(),
            sensor_pixel_um: rig.sensor_pixel_um,
        };
        let step = &mut |_: f64, _: &str| self.check();
        let check = &|| self.check();
        let found = autofocus_while(&focusing, &request, step, check)?.focus;
        self.wait()?;
        let sharpness = found.curve.iter().map(|p| p.value).reduce(f64::max);
        Ok(calls::Focused {
            z: found.z,
            why: found.why_not,
            sharpness,
        })
    }

    fn dataset(&mut self, new: calls::NewDataset) -> Result<()> {
        if let Some(open) = &self.writer {
            return Err(Error::busy(format!(
                "dataset {} is open: finish it before making another",
                open.id()
            )));
        }
        let rig = self.rig;
        let config = self.config(&self.asked)?;
        let layout = rig.camera.capabilities().layout(&config)?;
        let spec = DatasetSpec {
            name: new.name,
            kind: "workflow".into(),
            format: layout.format,
            width: layout.width,
            height: layout.height,
            frames: new.frames,
            pixel_size_um: self.frame_pixel(layout.width),
            interval_s: 0.0,
            z_step_um: None,
            instrument: serde_json::json!({
                "instrument": rig.instrument,
                "camera": config,
                "workflow": self.about,
            }),
        };
        let mut spec = spec;
        if let Some(plan) = new.plan {
            spec.instrument["plan"] = plan;
        }
        let writer = rig.store.create_dataset(&new.project, spec)?;
        let id = writer.id().to_owned();
        self.writer = Some(Behind::start(&id, new.frames, writer)?);
        Ok(())
    }

    /// Queues frame `frame` for the dataset, named `name`: how many it has. A write that failed
    /// is said, and the dataset, cleared, is no longer open.
    fn add(&mut self, frame: u64, name: Option<String>) -> Result<u64> {
        if let Some(name) = &name {
            check_name(name)?;
        }
        let (mosaic, meta) = self
            .originals
            .get(&frame)
            .ok_or_else(|| Error::not_found(format!("there is no frame {frame}")))?;
        let writer = self.writer.as_mut().ok_or_else(no_dataset)?;
        let samples = Samples::U16(mosaic.sites().to_vec());
        let added = writer.add((samples, meta.clone(), name));
        if writer.ended() {
            self.writer = None;
        }
        added
    }

    fn finish(&mut self) -> Result<calls::Made> {
        let writer = self.writer.take().ok_or_else(no_dataset)?;
        let info = writer.written()?.finish()?;
        (self.control.made)(&info);
        let made = calls::Made {
            id: info.id.clone(),
            frames: info.frames,
        };
        self.made.push(info);
        Ok(made)
    }

    /// Keeps `made` with `named` if it names a dataset, else with the dataset that is open, or
    /// with the last one finished.
    fn keep_artifact(&self, made: MadeArtifact, named: Option<String>) -> Result<()> {
        let dataset = self.kept_with(&made.new.name, named)?;
        self.rig.store.keep_artifact(&dataset, made, None)?;
        Ok(())
    }

    /// The dataset that artifact `name` is kept with: `named`, if it names one, else the one
    /// that is open, or the last one finished.
    fn kept_with(&self, name: &str, named: Option<String>) -> Result<String> {
        let open = self.writer.as_ref().map(Behind::id);
        let last = || self.made.last().map(|info| info.id.as_str());
        let dataset = named.as_deref().or(open).or_else(last).ok_or_else(|| {
            Error::invalid_argument(format!(
                "the run has made no dataset to keep artifact {name:?} with"
            ))
        })?;
        Ok(dataset.to_owned())
    }

    /// The run's end: the dataset left open finished, the stage still, the camera as it was.
    /// Each is done, whatever becomes of the others; the first that fails is the error.
    fn end(&mut self) -> Result<()> {
        let left = match &self.writer {
            Some(writer) if writer.added() > 0 => self.finish().map(drop),
            _ => Ok(()),
        };
        let stage = self.rig.stage;
        let still = stage.reading().and_then(|r| match r.state.is_still() {
            true => Ok(()),
            false => stage.stop(),
        });
        let back = match self.before.take() {
            Some((before, streaming)) => {
                let rig = self.rig;
                restore(rig.camera, &before, streaming, rig.live.as_ref(), rig.bus)
            }
            None => Ok(()),
        };
        left.and(still).and(back)
    }
}

fn no_dataset() -> Error {
    Error::invalid_argument("no dataset is open")
}

/// Whether `name` can name a frame in a dataset: not blank, and not too long.
fn check_name(name: &str) -> Result<()> {
    let most = calls::MAX_NAME;
    if name.trim().is_empty() || name.chars().count() > most {
        return Err(Error::invalid_argument(format!(
            "a frame named {name:?}: a name is up to {most} characters, not blank"
        )));
    }
    Ok(())
}

/// How far a stage of `capabilities` goes.
fn travel(capabilities: &StageCapabilities) -> Result<calls::Travel> {
    let span = |axis| -> Result<[f64; 2]> {
        let travel = capabilities.axis(axis)?.travel;
        Ok([travel.min, travel.max])
    };
    Ok(calls::Travel {
        x: span(Axis::X)?,
        y: span(Axis::Y)?,
        z: span(Axis::Z)?,
    })
}

/// The stock autofocus's request as a workflow's `options` change it (P3.05b), or why they
/// can't be used. The fine sweep goes two of the coarse sweep's steps either side of its peak,
/// within its range, by half steps: the stock's own, with the stock's step.
fn focus_request(options: calls::FocusOptions) -> Result<AutofocusRequest> {
    let stock = SearchOptions::default();
    let range = options.range.unwrap_or(stock.range);
    let step = options.step.unwrap_or(stock.coarse_step);
    // A comparison fails for NaN, and these bounds for infinity.
    let fine = range > 0.0
        && range <= calls::MOST_FOCUS_RANGE
        && step >= calls::LEAST_FOCUS_STEP
        && step <= range
        && options.around.is_none_or(f64::is_finite);
    if !fine {
        return Err(Error::invalid_argument(format!(
            "an autofocus of {options:?}: a range of more than 0 and at most {} depths of field, a step from {} to the range, about a z that is a number",
            calls::MOST_FOCUS_RANGE,
            calls::LEAST_FOCUS_STEP
        )));
    }
    let measure = match options.measure {
        None | Some(calls::FocusMeasure::NormalisedVariance) => FocusMeasure::NormalisedVariance,
        Some(calls::FocusMeasure::Brenner) => FocusMeasure::Brenner,
        Some(calls::FocusMeasure::LaplacianVariance) => FocusMeasure::LaplacianVariance,
        Some(calls::FocusMeasure::Tenengrad) => FocusMeasure::Tenengrad,
    };
    Ok(AutofocusRequest {
        measure,
        options: SearchOptions {
            range,
            coarse_step: step,
            fine_range: (2.0 * step).min(range),
            fine_step: step / 2.0,
            ..stock
        },
    })
}

/// The camera as `config` takes frames, binned `binning` times each way: the binning left out
/// when it is 1, so that an extension from before P3.09a reads the answer.
fn camera(config: &CameraConfig, binning: u32) -> calls::Camera {
    calls::Camera {
        exposure_ms: Some(ms(config.exposure)),
        gain: Some(config.gain),
        binning: (binning != 1).then_some(binning),
    }
}

/// The camera's mode binned `factor` times each way: its frame the first mode's, the whole
/// sensor's, divided by `factor` each way, rounded down. A factor it has no mode for is
/// refused, naming those it has.
fn binned_mode(capabilities: &CameraCapabilities, factor: u32) -> Result<u32> {
    let Some(whole) = capabilities.modes.first() else {
        return Err(Error::hardware("the camera has no modes"));
    };
    let factor_of = |mode: &CameraMode| {
        let f = (f64::from(whole.width) / f64::from(mode.width.max(1))).round() as u32;
        (f >= 1 && whole.width / f == mode.width && whole.height / f == mode.height).then_some(f)
    };
    if let Some(mode) = capabilities
        .modes
        .iter()
        .find(|m| factor_of(m) == Some(factor))
    {
        return Ok(mode.id);
    }
    let mut factors: Vec<u32> = capabilities.modes.iter().filter_map(factor_of).collect();
    factors.sort_unstable();
    factors.dedup();
    let has: Vec<String> = factors.iter().map(u32::to_string).collect();
    Err(Error::invalid_argument(format!(
        "the camera has no mode binned {factor} × {factor}: its binnings are {}",
        has.join(", ")
    )))
}

impl Instrument for Driver<'_> {
    fn keep(&mut self, made: MadeArtifact, dataset: Option<String>) -> Result<()> {
        self.keep_artifact(made, dataset)
    }

    fn begin(
        &mut self,
        new: NewArtifact,
        maker: Maker,
        dataset: Option<String>,
    ) -> Result<ArtifactWriter> {
        let dataset = self.kept_with(&new.name, dataset)?;
        self.rig.store.create_artifact(&dataset, new, maker, None)
    }

    fn ask(&mut self, request: Request) -> Result<Answer> {
        match request {
            Request::Release { frame } => {
                self.originals.remove(&frame);
                return Answer::of(&());
            }
            _ => self.check()?,
        }
        match request {
            Request::State => Answer::of(&self.state()?),
            Request::Move { to } => Answer::of(&self.move_to(to)?),
            Request::Light(light) => Answer::of(&self.light(light)?),
            Request::Camera(set) => Answer::of(&self.set_camera(set)?),
            Request::Snap(how) => self.snap(how),
            Request::Autofocus(options) => Answer::of(&self.autofocus(options)?),
            Request::Dataset(new) => Answer::of(&self.dataset(new)?),
            Request::Add { frame, name } => Answer::of(&self.add(frame, name)?),
            Request::Finish => Answer::of(&self.finish()?),
            Request::Progress { done, message } => progress(self.control, done, &message),
            Request::DatasetInfo { dataset } => {
                let calibrations = self.rig.calibrations;
                Answer::of(&self.reads.info(self.rig.store, calibrations, &dataset)?)
            }
            Request::ReadFrame {
                dataset,
                index,
                recipe,
            } => {
                self.taken += 1;
                let read = (dataset.as_str(), index, recipe.as_deref());
                let (store, calibrations) = (self.rig.store, self.rig.calibrations);
                self.reads
                    .frame(&mut self.recipes, store, calibrations, read, self.taken)
            }
            Request::Release { .. } => unreachable!("answered above"),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
