//! Calibration on the instrument (P1.18c, ADR-0023): the calibration sets, the fitted
//! objective's current one read for the live preview and the datasets; and the
//! `calibration` Thing, the routines as hardware jobs, each making the objective's next
//! version, choosing one, and the steps a wizard follows.

use crate::camera::CameraThing;
use crate::error;
use crate::instrument::Instrument;
use anyhow::Context;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};
use teta_wot::prelude::*;
use tetera_acquire::preview::LiveCalibration;
use tetera_core::{Error, Result};
use tetera_hal::camera::CameraConfig;
use tetera_hal::objective::ObjectiveMount;
use tetera_imaging::FlatField;
use tetera_jobs::{Job, JobKind, JobService};
use tetera_sim::light::CHANNEL;
use tetera_store::calibration::{
    CalibrationSet, Calibrations, CheckerboardPart, Masters, Measurement,
};
use tetera_workflows::calibrate::{
    CalibrationRig, Chart, CheckerboardRequest, ColourRequest, DarkRequest, FlatPlace, FlatRequest,
    PixelSizeRequest, SECOND_PLACE_UM, Second,
};

/// A current set, and the same read for the live preview.
#[derive(Debug, Clone)]
struct Current {
    set: CalibrationSet,
    live: Arc<LiveCalibration>,
}

/// The instrument's calibration: its sets, and each objective's current one, read once.
#[derive(Debug)]
pub struct Calibration {
    sets: Calibrations,
    current: Mutex<BTreeMap<String, Option<Current>>>,
}

impl Calibration {
    /// The sets in the data root `root`, in its `tetera.db`.
    pub fn open(root: &Path) -> Result<Self> {
        Ok(Self {
            sets: Calibrations::open(root, &root.join(crate::server::DATABASE))?,
            current: Mutex::new(BTreeMap::new()),
        })
    }

    /// The sets as the store keeps them, for work that reads a set's version and masters: a
    /// batch's (P1.19a).
    pub fn store(&self) -> &Calibrations {
        &self.sets
    }

    /// Every objective's sets, oldest first.
    pub fn sets(&self) -> Result<Vec<CalibrationSet>> {
        self.sets.sets(None)
    }

    /// `set`'s masters.
    pub fn masters(&self, set: &CalibrationSet) -> Result<Masters> {
        self.sets.masters(set)
    }

    /// `objective`'s current set and its masters, read once and kept until it changes.
    fn read(&self, objective: &str) -> Result<Option<Current>> {
        let mut current = self.current.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(kept) = current.get(objective) {
            return Ok(kept.clone());
        }
        let read = match self.sets.current(objective)? {
            Some(set) => {
                let masters = self.sets.masters(&set)?;
                let live = LiveCalibration {
                    name: format!("{} v{}", set.objective, set.version),
                    darks: masters.darks,
                    flat: masters.flat,
                    colour: set.colour.as_ref().map(|c| (c.white_balance, c.ccm)),
                };
                Some(Current {
                    set,
                    live: Arc::new(live),
                })
            }
            None => None,
        };
        current.insert(objective.to_string(), read.clone());
        Ok(read)
    }

    /// `objective`'s current set, if it has one.
    pub fn current(&self, objective: &str) -> Result<Option<CalibrationSet>> {
        Ok(self.read(objective)?.map(|c| c.set))
    }

    /// `objective`'s current set, read for the live preview: none if it has none, or if it
    /// can't be read, which is logged.
    pub fn live(&self, objective: &str) -> Option<Arc<LiveCalibration>> {
        self.read(objective)
            .inspect_err(|e| tracing::warn!("{objective}'s calibration can't be read: {e}"))
            .ok()
            .flatten()
            .map(|c| c.live)
    }

    /// `objective`'s next version, from `measurement`: current from now.
    pub fn record(&self, objective: &str, measurement: Measurement) -> Result<CalibrationSet> {
        let set = self.sets.record(objective, measurement);
        self.forget(objective);
        set
    }

    /// Chooses `objective`'s current version, or the newest with `None`.
    pub fn choose(&self, objective: &str, version: Option<u32>) -> Result<Option<CalibrationSet>> {
        let set = self.sets.choose(objective, version);
        self.forget(objective);
        set
    }

    fn forget(&self, objective: &str) {
        self.current
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(objective);
    }
}

/// A step a calibration wizard follows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Step {
    /// The part it measures: `dark`, `flat`, `pixel_size` or `colour`.
    pub part: String,
    /// The action that measures it.
    pub action: String,
    /// What to load and do first.
    pub first: String,
    /// Whether the fitted objective's current set has it.
    pub done: bool,
    /// The flat's: whether its first place is taken, and its second is next, the slide moved
    /// by hand since (P5.04a).
    #[serde(default)]
    pub second_place: bool,
}

/// Where a master flat's frames are taken (P5.04a).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Places {
    /// At two places, the stage moving the slide between them, and back.
    Stage,
    /// At the first place: kept until the second, the slide moved by hand between.
    First,
    /// At the second place, the slide moved since the first: the master made from the two.
    Second,
}

/// A flat's first place, kept for its second (P5.04a).
#[derive(Debug, Clone)]
struct Waiting {
    objective: String,
    place: FlatPlace,
}

/// What a routine's job gives: the version it made, and what the routine found.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Calibrated {
    /// The objective.
    pub objective: String,
    /// The version it made; none for a flat's first place, which makes none (P5.04a).
    pub version: Option<u32>,
    /// What the routine found.
    pub result: serde_json::Value,
}

/// Calibration: each objective's sets, the routines that make them, and the wizard's steps.
#[derive(Thing)]
pub struct CalibrationThing {
    parts: OnceLock<Parts>,
}

/// What calibration works with, found when the Thing starts.
#[derive(Clone)]
struct Parts {
    instrument: Arc<Instrument>,
    jobs: Arc<JobService>,
    camera: Weak<CameraThing>,
    calibration: Arc<Calibration>,
    /// A flat's first place, until its second.
    waiting: Arc<Mutex<Option<Waiting>>>,
}

impl Parts {
    /// The flat's first place kept for `objective`, if it is.
    fn waiting_for(&self, objective: &str) -> bool {
        self.waiting
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .as_ref()
            .is_some_and(|w| w.objective == objective)
    }
}

impl CalibrationThing {
    fn parts(&self) -> Result<Parts, ActionError> {
        self.parts
            .get()
            .cloned()
            .ok_or_else(|| ActionError::handled("calibration hasn't started"))
    }

    fn started(&self) -> Result<&Parts, PropertyError> {
        self.parts
            .get()
            .ok_or_else(|| PropertyError::failed(anyhow::anyhow!("not started")))
    }

    /// `run` as a hardware job named `name`, on the fitted objective, refused at once
    /// without one: its result the measurement it makes the next version of, and what the
    /// routine found.
    fn submit(
        &self,
        name: &str,
        run: impl FnOnce(
            &CalibrationRig<'_>,
            &Parts,
            &str,
            &mut dyn FnMut(f64, &str) -> Result<()>,
        ) -> Result<(Option<Measurement>, serde_json::Value)>
        + Send
        + 'static,
    ) -> Result<Job, ActionError> {
        let parts = self.parts()?;
        let Some(objective) = parts.instrument.objectives.fitted() else {
            return Err(error::action(Error::invalid_argument(format!(
                "calibration's {name} needs an objective fitted"
            ))));
        };
        let jobs = parts.jobs.clone();
        let id = jobs
            .submit(
                JobKind::Hardware,
                &format!("calibration {name}"),
                0,
                move |ctx| {
                    let instrument = &parts.instrument;
                    let rig = CalibrationRig {
                        camera: instrument.camera.as_ref(),
                        stage: instrument.stage.as_ref(),
                        light: instrument.light.as_ref(),
                        channel: CHANNEL,
                        bus: &instrument.bus,
                        live: parts.camera.upgrade().map(|c| c.live_sink()),
                        objective: Some(objective.clone()),
                        sensor_pixel_um: instrument.sensor_pixel_um(),
                    };
                    let (measurement, result) =
                        run(&rig, &parts, &objective.name, &mut |done, message| {
                            ctx.progress(done, message);
                            ctx.check()
                        })?;
                    let version = match measurement {
                        Some(measurement) => {
                            let set = parts.calibration.record(&objective.name, measurement)?;
                            ctx.log(format!("{} version {}", set.objective, set.version));
                            Some(set.version)
                        }
                        None => None,
                    };
                    serde_json::to_value(Calibrated {
                        objective: objective.name.clone(),
                        version,
                        result,
                    })
                    .map_err(|e| Error::internal(format!("calibration's result: {e}")))
                },
            )
            .map_err(error::action)?;
        jobs.get(&id).map_err(error::action)
    }
}

fn json(value: &impl Serialize) -> Result<serde_json::Value> {
    serde_json::to_value(value).map_err(|e| Error::internal(format!("a routine's result: {e}")))
}

/// `objective`'s current set's masters: refused without its darks, which the flat and the
/// colour need.
fn darks_of(parts: &Parts, objective: &str) -> Result<Masters> {
    let set = parts.calibration.current(objective)?.ok_or_else(|| {
        Error::invalid_argument(format!("{objective} has no calibration: take a dark first"))
    })?;
    let masters = parts.calibration.masters(&set)?;
    if masters.darks.darks().is_empty() {
        return Err(Error::invalid_argument(format!(
            "{objective}'s calibration has no dark: take one first"
        )));
    }
    Ok(masters)
}

#[thing_impl]
impl CalibrationThing {
    /// Finds the instrument, the job service, the camera and the calibration sets.
    #[on_start]
    async fn start(&self, ctx: ThingCtx) -> anyhow::Result<()> {
        let server = ctx.server();
        let camera = server
            .thing_ref::<CameraThing>(crate::server::CAMERA)
            .context("the camera Thing isn't on the server")?;
        let parts = Parts {
            instrument: server
                .service::<Instrument>()
                .context("the server has no instrument")?,
            jobs: server
                .service::<JobService>()
                .context("the server has no job service")?,
            camera: Arc::downgrade(ThingRef::thing(&camera)),
            calibration: server
                .service::<Calibration>()
                .context("the server has no calibration sets")?,
            waiting: Arc::default(),
        };
        let _ = self.parts.set(parts);
        Ok(())
    }

    /// Every objective's calibration versions, oldest first.
    #[property]
    async fn sets(&self) -> Result<Vec<CalibrationSet>, PropertyError> {
        self.started()?
            .calibration
            .sets()
            .map_err(PropertyError::failed)
    }

    /// The fitted objective's current set: `null` without an objective, or before its first.
    #[property]
    async fn current(&self) -> Result<Option<CalibrationSet>, PropertyError> {
        let parts = self.started()?;
        match parts.instrument.objectives.fitted() {
            Some(o) => parts
                .calibration
                .current(&o.name)
                .map_err(PropertyError::failed),
            None => Ok(None),
        }
    }

    /// The steps a calibration wizard follows, in order (for M4): each with what to load and
    /// do first, the action it runs, and whether the fitted objective's current set has its
    /// part.
    #[property]
    async fn steps(&self) -> Result<Vec<Step>, PropertyError> {
        let parts = self.started()?;
        let fitted = parts.instrument.objectives.fitted();
        let current = match &fitted {
            Some(o) => parts
                .calibration
                .current(&o.name)
                .map_err(PropertyError::failed)?,
            None => None,
        };
        let has = |f: fn(&CalibrationSet) -> bool| current.as_ref().is_some_and(f);
        let step = |part: &str, first: &str, done: bool| Step {
            part: part.into(),
            action: format!("calibration/{part}"),
            first: first.into(),
            done,
            second_place: false,
        };
        let by_hand = parts.instrument.virtual_camera().is_none();
        let second = fitted.is_some_and(|o| parts.waiting_for(&o.name));
        Ok(vec![
            step(
                "dark",
                if by_hand {
                    "Switch the light off, or cap the lens: the light is set by hand, and a dark that isn't dark is refused. Set the live view's exposure first: a dark is for one exposure."
                } else {
                    "Nothing to load: the light is turned off and back. Set the live view's exposure first: a dark is for one exposure."
                },
                has(|s| !s.darks.is_empty()),
            ),
            Step {
                second_place: second,
                ..step(
                    "flat",
                    if second {
                        "Move the slide a few millimetres, the field still blank, and take the flat's second place."
                    } else if parts.instrument.stage_moves_the_slide() {
                        "The blank field: no slide, or clear glass, its brightest colour at 40 to 80 % of full scale. The dark first, at this exposure."
                    } else {
                        "A clean blank slide, the light on, its brightest colour at 40 to 80 % of full scale; then moved by hand for a second place. The dark first, at this exposure."
                    },
                    has(|s| s.flat.is_some()),
                )
            },
            step(
                "pixel_size",
                if parts.instrument.stage_moves_the_slide() {
                    "A sample with texture, in focus: the section loaded, and autofocus run. Or a checkerboard filling the field, in focus, with the side of one of its squares from its label."
                } else {
                    "A checkerboard filling the field, in focus, and the side of one of its squares from its label: the stage doesn't move the slide the camera sees."
                },
                has(|s| s.geometry.is_some()),
            ),
            step(
                "colour",
                "The colour chart, centred under the objective. The dark and the flat first.",
                has(|s| s.colour.is_some()),
            ),
        ])
    }

    /// Master darks, as a hardware job: `frames` frames with the light off, 16 when not
    /// given, in each of `configurations`, or in the live view's configuration and in each
    /// of the camera's modes at its deepest bits, so that a workflow's frame, binned or not,
    /// has its dark (P3.09a, P5.04a). A light set by hand is only told: each configuration's
    /// first frame is refused if it is lit (Q104). Its result, the next version and what the
    /// dark found. Refused at once without an objective fitted.
    #[action(global_lock = false)]
    async fn dark(
        &self,
        #[param(default)] frames: Option<u32>,
        #[param(default)] configurations: Option<Vec<CameraConfig>>,
    ) -> Result<Job, ActionError> {
        if frames == Some(0) {
            return Err(error::action(Error::invalid_argument(
                "a dark of no frames",
            )));
        }
        if configurations.as_ref().is_some_and(Vec::is_empty) {
            return Err(error::action(Error::invalid_argument(
                "a dark in no configuration",
            )));
        }
        self.submit("dark", move |rig, _, _, step| {
            let request = DarkRequest {
                frames,
                configurations,
            };
            let result = tetera_workflows::calibrate::master_dark(rig, &request, step)?;
            let reports = json(&result.reports)?;
            let darks = result
                .darks
                .into_iter()
                .zip(&result.reports)
                .map(|(d, r)| Ok((d, json(r)?)))
                .collect::<Result<Vec<_>>>()?;
            Ok((Some(Measurement::Darks(darks)), reports))
        })
    }

    /// A master flat on the blank field, as a hardware job: `frames` frames, 16 when not
    /// given, `defocus` depths of field above focus, 3 when not given, less the current
    /// set's dark, at two places, dust that moved with the slide left out (P5.04a). `places`:
    /// the stage moving the slide between them, where it does; otherwise the first place,
    /// kept, and then, the slide moved by hand, the second, which makes the master. Refused at
    /// once without an objective fitted, and for a second place without a first; the job
    /// fails without a dark for the live view.
    #[action(global_lock = false)]
    async fn flat(
        &self,
        #[param(default)] frames: Option<u32>,
        #[param(default)] defocus: Option<f64>,
        #[param(default)] places: Option<Places>,
    ) -> Result<Job, ActionError> {
        let parts = self.parts()?;
        let fitted = parts.instrument.objectives.fitted().map(|o| o.name);
        let waiting = fitted.as_ref().is_some_and(|o| parts.waiting_for(o));
        let places = places.unwrap_or(if parts.instrument.stage_moves_the_slide() {
            Places::Stage
        } else if waiting {
            Places::Second
        } else {
            Places::First
        });
        if places == Places::Second && fitted.is_some() && !waiting {
            return Err(error::action(Error::invalid_argument(
                "the flat's second place needs its first: take that first",
            )));
        }
        self.submit("flat", move |rig, parts, objective, step| {
            let masters = darks_of(parts, objective)?;
            let request = FlatRequest { frames, defocus };
            let darks = &masters.darks;
            let second = match places {
                Places::Stage => Second::Stage([SECOND_PLACE_UM, 0.0]),
                Places::First => {
                    let place =
                        tetera_workflows::calibrate::flat_place(rig, &request, darks, step)?;
                    let said = serde_json::json!({
                        "place": "first",
                        "level": place.level,
                        "frames": place.frames,
                    });
                    *parts.waiting.lock().unwrap_or_else(PoisonError::into_inner) = Some(Waiting {
                        objective: objective.to_string(),
                        place,
                    });
                    return Ok((None, said));
                }
                Places::Second => {
                    let first = parts
                        .waiting
                        .lock()
                        .unwrap_or_else(PoisonError::into_inner)
                        .take()
                        .filter(|w| w.objective == objective)
                        .ok_or_else(|| {
                            Error::invalid_argument(
                                "the flat's second place needs its first: take that first",
                            )
                        })?;
                    Second::Moved(Box::new(first.place))
                }
            };
            let result =
                tetera_workflows::calibrate::master_flat(rig, &request, darks, second, step)?;
            let report = json(&result.report)?;
            Ok((
                Some(Measurement::Flat(result.master, report.clone())),
                report,
            ))
        })
    }

    /// The pixel's size, as a hardware job. Given `pitch_um`, the side of one of a
    /// checkerboard's squares, on that checkerboard, in focus and filling the field, from one
    /// frame, without moves (P5.04b): the camera's rotation against the stage is then not
    /// measured, its angle 0 and its affine the pixel's. Otherwise with the camera's rotation,
    /// on a sample with texture, in focus, by moves of `distance_um`, a quarter of the field
    /// when not given. Refused at once without an objective fitted, and without `pitch_um`
    /// where the stage doesn't move the slide the camera sees.
    #[action(global_lock = false)]
    async fn pixel_size(
        &self,
        #[param(default)] distance_um: Option<f64>,
        #[param(default)] pitch_um: Option<f64>,
    ) -> Result<Job, ActionError> {
        if let Some(pitch_um) = pitch_um {
            return self.submit("pixel_size", move |rig, _, _, step| {
                let result = tetera_workflows::calibrate::checkerboard(
                    rig,
                    &CheckerboardRequest { pitch_um },
                    step,
                )?;
                let report = json(&result)?;
                let pixel_um = result.pixel_um;
                Ok((
                    Some(Measurement::Geometry {
                        pixel_um,
                        angle_deg: 0.0,
                        camera_to_stage: [[pixel_um, 0.0], [0.0, pixel_um]],
                        checkerboard: Some(CheckerboardPart {
                            pitch_um,
                            periods_px: result.periods_px,
                            board_angle_deg: result.board_angle_deg,
                        }),
                        report: report.clone(),
                    }),
                    report,
                ))
            });
        }
        if !self.parts()?.instrument.stage_moves_the_slide() {
            return Err(error::action(Error::invalid_argument(
                "the pixel's size by the stage's moves needs a stage that moves the slide: a checkerboard instead, with the side of one of its squares",
            )));
        }
        self.submit("pixel_size", move |rig, _, _, step| {
            let result = tetera_workflows::calibrate::pixel_size(
                rig,
                &PixelSizeRequest { distance_um },
                step,
            )?;
            let report = json(&result)?;
            Ok((
                Some(Measurement::Geometry {
                    pixel_um: result.pixel_um,
                    angle_deg: result.angle_deg,
                    camera_to_stage: result.camera_to_stage,
                    checkerboard: None,
                    report: report.clone(),
                }),
                report,
            ))
        })
    }

    /// White balance and the colour matrix on the colour chart, centred under the
    /// objective, as a hardware job: each patch's middle `measured_um` µm, 100 when not
    /// given, less the current set's dark and divided by its flat. The chart is the
    /// simulator's. Refused at once without an objective fitted; the job fails without a
    /// dark.
    #[action(global_lock = false)]
    async fn colour(&self, #[param(default)] measured_um: Option<f64>) -> Result<Job, ActionError> {
        self.submit("colour", move |rig, parts, objective, step| {
            let masters = darks_of(parts, objective)?;
            let flat = masters.flat.as_ref().map(FlatField::new).transpose()?;
            let layout = parts.instrument.truths().chart;
            let request = ColourRequest {
                chart: Chart {
                    columns: layout.columns,
                    rows: layout.rows,
                    pitch_um: layout.pitch_um,
                    references: layout.patches,
                },
                measured_um,
            };
            let result = tetera_workflows::calibrate::colour(
                rig,
                &request,
                &masters.darks,
                flat.as_ref(),
                step,
            )?;
            let report = json(&result)?;
            Ok((
                Some(Measurement::Colour {
                    white_balance: result.white_balance,
                    ccm: result.ccm,
                    error: result.ccm_error.mean,
                    report: report.clone(),
                }),
                report,
            ))
        })
    }

    /// Chooses `objective`'s current version, `version`, or its newest again when not
    /// given: the set the preview and datasets take from their next frame.
    #[action(global_lock = false)]
    async fn choose(
        &self,
        objective: String,
        #[param(default)] version: Option<u32>,
    ) -> Result<Option<CalibrationSet>, ActionError> {
        self.parts()?
            .calibration
            .choose(&objective, version)
            .map_err(error::action)
    }
}

#[cfg(test)]
mod tests;
