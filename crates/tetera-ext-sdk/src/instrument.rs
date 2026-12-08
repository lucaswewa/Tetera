//! The instrument, lent to a workflow for its run (P2.06a, ADR-0029).
//!
//! - **Each call is data:** a [`Request`], and its answer, as JSON. They are the same for a
//!   Rust workflow and a Python one.
//! - **Those that use the microscope need the `instrument` permission.** Refused, the call's
//!   error says why. Reading a saved dataset, saying how far the run has got and freeing a
//!   frame don't (API 1.1): a workflow without the permission runs as a compute job, beside
//!   the microscope's jobs.
//! - **Once the run is cancelled, every call gives [`Stop::Cancelled`].** A workflow passes it
//!   on with `?`, and so ends.
//! - **A frame is the host's memory,** lent until its [`Frame`] drops. At most [`MAX_FRAMES`]
//!   are lent at once: those taken and those read from datasets, together.
//! - **A frame added to a dataset is written behind the run** (P3.04a): [`Instrument::add`]
//!   returns once the host has it, and the frame is written while the stage moves on. A write
//!   that fails is said at the next `add`, or at [`Instrument::finish`].
//!
//! Positions are in µm, and times in ms.

use crate::abi::{Ctx, HostTable, Status, Str, Value};
use crate::{Host, Input, Level};
use serde::de::{DeserializeOwned, IgnoredAny};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The most frames lent to a run at once.
pub const MAX_FRAMES: usize = 8;

/// The longest name a frame added to a dataset may have, in characters (P3.04a).
pub const MAX_NAME: usize = 64;

/// What a workflow asks of the instrument.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "call", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    /// How it is: a [`State`].
    State,
    /// Moves the stage, and waits until it is still: where it is, a [`Position`].
    Move {
        /// Where to.
        to: Position,
    },
    /// Sets a light: the [`Light`] as it is then.
    Light(Light),
    /// Sets the camera: the [`Camera`] as it is then.
    Camera(Camera),
    /// Takes a frame: a [`Snapped`], and the frame.
    Snap(Snap),
    /// Frees a frame.
    Release {
        /// Its number.
        frame: u64,
    },
    /// Focuses, with the stock autofocus, as `options` say (P3.05b): a [`Focused`]. Given as
    /// `{"call": "autofocus"}` alone, it is the stock autofocus as before.
    Autofocus(FocusOptions),
    /// Makes a dataset, for this run to add frames to.
    Dataset(NewDataset),
    /// Adds a frame to it, as the camera took it, with its position: how many it has.
    Add {
        /// The frame's number.
        frame: u64,
        /// Its name in the dataset, such as a place's (P3.04a): up to [`MAX_NAME`]
        /// characters, not blank.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        name: Option<String>,
    },
    /// Finishes it: a [`Made`].
    Finish,
    /// Says how far the run has got.
    Progress {
        /// From 0 to 1.
        done: f64,
        /// What it is doing.
        message: String,
    },
    /// What a saved dataset holds: a [`DatasetAbout`] (API 1.1).
    DatasetInfo {
        /// The dataset's ID.
        dataset: String,
    },
    /// Lends one of a saved dataset's frames, raw, as the camera took it: a [`Read`], and the
    /// frame (API 1.1).
    ReadFrame {
        /// The dataset's ID.
        dataset: String,
        /// The frame's index, from 0.
        index: u64,
        /// A recipe the frame goes through, with the dataset's own calibration (P3.02b).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        recipe: Option<String>,
    },
}

impl Request {
    /// Whether it uses the microscope, and so needs the `instrument` permission.
    pub fn uses_instrument(&self) -> bool {
        !matches!(
            self,
            Self::Progress { .. }
                | Self::Release { .. }
                | Self::DatasetInfo { .. }
                | Self::ReadFrame { .. }
        )
    }
}

/// A position of the stage, µm.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Position {
    /// Its x.
    pub x: f64,
    /// Its y.
    pub y: f64,
    /// Its z.
    pub z: f64,
}

/// How the instrument is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct State {
    /// Where the stage is.
    pub position: Position,
    /// The objective fitted.
    pub objective: Option<Objective>,
    /// Its lights.
    pub lights: Vec<Light>,
    /// The camera.
    pub camera: Camera,
    /// A frame's width and height at the sample, µm, binned or not.
    pub field: [f64; 2],
    /// How a frame's pixels lie on the stage (P3.02b): a binned frame's, its pixel larger and
    /// its width and height smaller, when the camera is binned (P3.09a).
    pub geometry: Geometry,
    /// How far the stage goes (P3.04a).
    pub travel: Travel,
    /// The fitted objective's depth of field, µm, as autofocus counts it (P3.05b): none with
    /// no objective fitted.
    #[serde(default)]
    pub depth_of_field_um: Option<f64>,
}

/// How far the stage goes along each axis, its least and its most, µm (P3.04a). A move
/// beyond it is refused.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Travel {
    /// Along x.
    pub x: [f64; 2],
    /// Along y.
    pub y: [f64; 2],
    /// Along z.
    pub z: [f64; 2],
}

impl Travel {
    /// Whether `at` is within it: if not, which coordinate isn't, and the travel.
    pub fn check(&self, at: Position) -> Result<(), String> {
        for (axis, v, [lo, hi]) in [
            ("x", at.x, self.x),
            ("y", at.y, self.y),
            ("z", at.z, self.z),
        ] {
            if !(lo..=hi).contains(&v) {
                return Err(format!(
                    "{axis} {v} µm is beyond the stage's travel, {lo} to {hi} µm"
                ));
            }
        }
        Ok(())
    }
}

/// How a frame's pixels lie on the stage (P3.02b): from the calibration, or else from the
/// objective's nominal magnification, the camera taken as square to the stage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Geometry {
    /// A pixel's size at the sample, µm.
    pub pixel_size_um: f64,
    /// A frame's width, pixels.
    pub width: u32,
    /// A frame's height, pixels.
    pub height: u32,
    /// How far the camera's rows are turned from the stage's x axis, degrees, counterclockwise.
    pub angle_deg: f64,
    /// From a pixel's place to the stage's, row by row: a pixel `dx` columns and `dy` rows from
    /// the frame's middle is `[m[0][0] dx + m[0][1] dy, m[1][0] dx + m[1][1] dy]` µm from where
    /// the stage was. The angle and the pixel size are in it.
    pub camera_to_stage: [[f64; 2]; 2],
    /// The calibration version it comes from: none if it is nominal.
    pub calibration: Option<u32>,
}

/// An objective.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Objective {
    /// Its name.
    pub name: String,
    /// Its magnification.
    pub magnification: f64,
    /// Its numerical aperture.
    pub numerical_aperture: f64,
}

/// A light.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Light {
    /// Its name.
    pub channel: String,
    /// Whether it is on.
    pub on: bool,
    /// How bright, from 0 to 1.
    pub intensity: f64,
    /// Its colour temperature, K, if it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub colour_temperature_k: Option<f64>,
}

/// The camera, as a run's frames are taken. What is left out stays as it is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Camera {
    /// The exposure, ms.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exposure_ms: Option<f64>,
    /// The gain.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gain: Option<f64>,
    /// The binning (P3.09a): the camera's mode whose frame is the whole sensor's divided by
    /// this each way, the same field in fewer, larger pixels. 1, the whole sensor, when not
    /// given; the host leaves it out of its answers when it is 1, as a host before P3.09a does.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub binning: Option<u32>,
}

impl Camera {
    /// The binning, 1 when not given.
    pub fn binning(&self) -> u32 {
        self.binning.unwrap_or(1)
    }
}

/// How a frame is taken.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Snap {
    /// The recipe it goes through: raw when not given. The recipe gives one frame or image,
    /// and may give numbers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recipe: Option<String>,
    /// How long the stage has been still when its exposure starts, ms: 50 when not given.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub settle_ms: Option<f64>,
}

/// A frame, as taken.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Snapped {
    /// Its number.
    pub frame: u64,
    /// Where the stage was.
    pub position: Position,
    /// The numbers its recipe gave.
    #[serde(default)]
    pub numbers: BTreeMap<String, f64>,
}

/// How autofocus searches (P3.05b): each option not given is the stock autofocus's own.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FocusOptions {
    /// The z it searches about, µm: where the stage is, when not given. The stage goes there
    /// first, in x and y where it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub around: Option<f64>,
    /// How far it searches either side, in depths of field: more than 0, and at most
    /// [`MOST_FOCUS_RANGE`]; 8 when not given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<f64>,
    /// Its coarse sweep's step, in depths of field: from [`LEAST_FOCUS_STEP`] to its range; 1
    /// when not given. The fine sweep then goes two steps either side of the coarse peak, by
    /// half steps.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<f64>,
    /// How sharpness is measured: normalised variance when not given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub measure: Option<FocusMeasure>,
}

/// The farthest autofocus searches either side, in depths of field.
pub const MOST_FOCUS_RANGE: f64 = 20.0;

/// Autofocus's least step, in depths of field.
pub const LEAST_FOCUS_STEP: f64 = 0.1;

/// How autofocus measures sharpness.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FocusMeasure {
    /// Brenner's gradient.
    Brenner,
    /// The variance of the Laplacian.
    LaplacianVariance,
    /// Normalised variance, the default.
    NormalisedVariance,
    /// Tenengrad, the Sobel gradient's.
    Tenengrad,
}

/// What autofocus found.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Focused {
    /// The focus's z, µm, where the stage is: none if it found none, and the stage is where it
    /// was.
    pub z: Option<f64>,
    /// Why it found none.
    pub why: Option<String>,
    /// How sharp it was (P3.05b): the measure at its sharpest position, as its measure counts,
    /// found or not; none if it measured nothing.
    #[serde(default)]
    pub sharpness: Option<f64>,
}

/// A dataset to make.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewDataset {
    /// The project it goes into.
    pub project: String,
    /// Its name.
    pub name: String,
    /// How many frames it takes, at most.
    pub frames: u64,
    /// The workflow's plan, such as a scan's places, kept in the dataset's metadata as it is
    /// given (P3.04a).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan: Option<serde_json::Value>,
}

impl NewDataset {
    /// Dataset `name` in `project`, of `frames` frames at most, without a plan.
    pub fn new(project: &str, name: &str, frames: u64) -> Self {
        Self {
            project: project.to_owned(),
            name: name.to_owned(),
            frames,
            plan: None,
        }
    }

    /// It with `plan`, kept in its metadata.
    pub fn plan(self, plan: serde_json::Value) -> Self {
        Self {
            plan: Some(plan),
            ..self
        }
    }
}

/// A dataset, finished.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Made {
    /// Its ID.
    pub id: String,
    /// How many frames it has.
    pub frames: u64,
}

/// What a saved dataset holds (API 1.1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DatasetAbout {
    /// Its ID.
    pub id: String,
    /// Its name.
    pub name: String,
    /// How many frames it has.
    pub frames: u64,
    /// A frame's width, pixels.
    pub width: u32,
    /// A frame's height, pixels.
    pub height: u32,
    /// The colour filter's layout, such as `"RGGB"`: none for a grey camera.
    pub bayer: Option<String>,
    /// How many bits of each sample the camera uses.
    pub bits: u8,
    /// A pixel's size at the sample, µm. Every saved dataset has one.
    pub pixel_size_um: f64,
    /// The objective it was taken with, if it is known.
    pub objective: Option<Objective>,
    /// Where and when each frame was taken, in order.
    pub each: Vec<Place>,
    /// How its frames' pixels lie on the stage (P3.02b).
    pub geometry: Geometry,
    /// The plan the workflow that made it kept with it (P3.04a), as it was given, if it kept
    /// one (P3.05b).
    #[serde(default)]
    pub plan: Option<serde_json::Value>,
}

/// Where and when one of a dataset's frames was taken.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Place {
    /// Where the stage was, if the dataset holds it.
    pub position: Option<Position>,
    /// When its exposure started, ms after the first frame's.
    pub time_ms: f64,
    /// Its name, if the workflow that added it gave one (P3.04a).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

/// A frame read from a dataset, as the host answers (API 1.1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Read {
    /// Its number, while it is lent.
    pub frame: u64,
    /// Where the stage was, if the dataset holds it.
    pub position: Option<Position>,
    /// The numbers its recipe gave, if it went through one (P3.02b).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub numbers: BTreeMap<String, f64>,
}

/// Where a frame was taken when the dataset doesn't say: not a number.
const NOWHERE: Position = Position {
    x: f64::NAN,
    y: f64::NAN,
    z: f64::NAN,
};

/// Why a workflow stops before its end.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stop {
    /// The run was cancelled.
    Cancelled,
    /// It failed, and why.
    Failed(String),
}

impl From<Stop> for String {
    fn from(why: Stop) -> Self {
        why.to_string()
    }
}

impl From<String> for Stop {
    fn from(why: String) -> Self {
        Self::Failed(why)
    }
}

impl From<&str> for Stop {
    fn from(why: &str) -> Self {
        Self::Failed(why.to_owned())
    }
}

impl std::fmt::Display for Stop {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Cancelled => f.write_str("the run was cancelled"),
            Self::Failed(why) => f.write_str(why),
        }
    }
}

impl std::error::Error for Stop {}

/// The instrument, during a workflow's run.
pub struct Instrument<'a> {
    table: &'a HostTable,
    ctx: Ctx,
}

impl<'a> Instrument<'a> {
    /// The instrument that `table` and `ctx` reach.
    ///
    /// # Safety
    ///
    /// They must be the host's, for `'a`, and used from this thread alone.
    pub unsafe fn new(table: &'a HostTable, ctx: Ctx) -> Self {
        Self { table, ctx }
    }

    /// Asks for `request`: its answer, and the frame lent with it.
    fn ask<T: DeserializeOwned>(&self, request: &Request) -> Result<(T, Value), Stop> {
        let json = serde_json::to_string(request).map_err(|e| e.to_string())?;
        let (mut reply, mut frame) = (Value::NONE.text, Value::NONE);
        // SAFETY: the table and its context are the host's for this call (`new`); the request
        // and both places outlive it.
        let status = unsafe {
            (self.table.instrument)(self.ctx, Str::of(&json), &raw mut reply, &raw mut frame)
        };
        // SAFETY: the host lends the reply until the next call, and it isn't kept.
        let reply = unsafe { reply.as_str() }.ok_or("the instrument's answer isn't UTF-8")?;
        match status {
            Status::OK => serde_json::from_str(reply)
                .map(|answer| (answer, frame))
                .map_err(|e| format!("the instrument's answer can't be read: {e}").into()),
            Status::CANCELLED => Err(Stop::Cancelled),
            _ => Err(Stop::Failed(reply.to_owned())),
        }
    }

    fn answer<T: DeserializeOwned>(&self, request: &Request) -> Result<T, Stop> {
        self.ask(request).map(|(answer, _)| answer)
    }

    /// How it is.
    pub fn state(&self) -> Result<State, Stop> {
        self.answer(&Request::State)
    }

    /// Moves the stage, and waits until it is still: where it is.
    pub fn move_to(&self, to: Position) -> Result<Position, Stop> {
        self.answer(&Request::Move { to })
    }

    /// Sets a light: as it is then.
    pub fn light(&self, light: Light) -> Result<Light, Stop> {
        self.answer(&Request::Light(light))
    }

    /// Sets the camera: as it is then.
    pub fn camera(&self, camera: Camera) -> Result<Camera, Stop> {
        self.answer(&Request::Camera(camera))
    }

    /// Takes a frame.
    pub fn snap(&self, how: &Snap) -> Result<Frame<'_>, Stop> {
        let (snapped, value) = self.ask::<Snapped>(&Request::Snap(how.clone()))?;
        Ok(Frame {
            instrument: self,
            value,
            snapped,
        })
    }

    /// Focuses, with the stock autofocus.
    pub fn autofocus(&self) -> Result<Focused, Stop> {
        self.autofocus_with(FocusOptions::default())
    }

    /// Focuses, with the stock autofocus as `options` say (P3.05b): about a z, over a range,
    /// by a step, with a measure.
    pub fn autofocus_with(&self, options: FocusOptions) -> Result<Focused, Stop> {
        self.answer(&Request::Autofocus(options))
    }

    /// Makes a dataset, for this run to add frames to. There is one at a time.
    pub fn dataset(&self, new: NewDataset) -> Result<(), Stop> {
        self.answer(&Request::Dataset(new))
    }

    /// Adds `frame` to the dataset, as the camera took it, with its position: how many it has.
    /// It is written behind the run: a write that fails is said at the next `add`, or at
    /// [`finish`](Self::finish). The frame may be dropped as soon as this returns.
    pub fn add(&self, frame: &Frame<'_>) -> Result<u64, Stop> {
        let frame = frame.snapped.frame;
        self.answer(&Request::Add { frame, name: None })
    }

    /// Adds `frame` as [`add`](Self::add) does, named `name` in the dataset, such as a place's
    /// (P3.04a): up to [`MAX_NAME`] characters, not blank.
    pub fn add_named(&self, frame: &Frame<'_>, name: &str) -> Result<u64, Stop> {
        let frame = frame.snapped.frame;
        let name = Some(name.to_owned());
        self.answer(&Request::Add { frame, name })
    }

    /// Finishes the dataset, once its frames are written. One left open is finished when the
    /// run ends, if it has frames.
    pub fn finish(&self) -> Result<Made, Stop> {
        self.answer(&Request::Finish)
    }

    /// Says how far the run has got: `done` from 0 to 1, and what it is doing.
    pub fn progress(&self, done: f64, message: &str) -> Result<(), Stop> {
        let message = message.to_owned();
        self.answer(&Request::Progress { done, message })
    }

    /// What saved dataset `dataset` holds: its frames' size and format, the objective, and
    /// where and when each frame was taken (API 1.1).
    pub fn dataset_info(&self, dataset: &str) -> Result<DatasetAbout, Stop> {
        let dataset = dataset.to_owned();
        self.answer(&Request::DatasetInfo { dataset })
    }

    /// Frame `index` of saved dataset `dataset`, from 0, raw, as the camera took it (API 1.1).
    /// It is lent as a frame taken is, and counts towards [`MAX_FRAMES`]. Its position is
    /// not a number if the dataset doesn't hold one.
    pub fn read_frame(&self, dataset: &str, index: u64) -> Result<Frame<'_>, Stop> {
        self.read(dataset, index, None)
    }

    /// Frame `index` of saved dataset `dataset`, through `recipe` (P3.02b), as `read_frame`
    /// reads it. The recipe takes the raw frame, and may take its `dark` and `flat`, which the
    /// dataset's own calibration gives.
    pub fn read_frame_through(
        &self,
        dataset: &str,
        index: u64,
        recipe: &str,
    ) -> Result<Frame<'_>, Stop> {
        self.read(dataset, index, Some(recipe.to_owned()))
    }

    fn read(&self, dataset: &str, index: u64, recipe: Option<String>) -> Result<Frame<'_>, Stop> {
        let dataset = dataset.to_owned();
        let asked = Request::ReadFrame {
            dataset,
            index,
            recipe,
        };
        let (read, value) = self.ask::<Read>(&asked)?;
        Ok(Frame {
            instrument: self,
            value,
            snapped: Snapped {
                frame: read.frame,
                position: read.position.unwrap_or(NOWHERE),
                numbers: read.numbers,
            },
        })
    }

    /// The artifacts that this run makes, kept with its datasets (P2.07a′).
    pub fn artifacts(&self) -> crate::artifact::Artifacts<'_> {
        crate::artifact::Artifacts::new(self.table, self.ctx)
    }

    /// The host's GPU, for this run (P3.06b), as a node's [`Host::gpu`]: each of its functions
    /// needs the `gpu` permission, and a server with a GPU, or is refused with why. Its
    /// buffers are the run's, freed when it ends, and its modules and kernels the extension's.
    pub fn gpu(&self) -> crate::gpu::Gpu<'_> {
        crate::gpu::Gpu::new(self.table, self.ctx)
    }

    /// Writes `message` into the server's log.
    pub fn log(&self, level: Level, message: &str) {
        let (table, ctx) = (self.table, self.ctx);
        Host { table, ctx }.log(level, message);
    }
}

/// A frame the instrument took, or one read from a dataset, lent until this drops.
pub struct Frame<'a> {
    instrument: &'a Instrument<'a>,
    value: Value,
    snapped: Snapped,
}

impl Frame<'_> {
    /// Its samples: raw, or as its recipe made them.
    pub fn image(&self) -> Result<Input<'_>, Stop> {
        // SAFETY: the host lends the frame until it is released, which is when this drops.
        Ok(unsafe { Input::read(&self.value) }?)
    }

    /// Where the stage was: not a number for a frame read from a dataset that doesn't say.
    pub fn position(&self) -> Position {
        self.snapped.position
    }

    /// The numbers its recipe gave.
    pub fn numbers(&self) -> &BTreeMap<String, f64> {
        &self.snapped.numbers
    }
}

impl Drop for Frame<'_> {
    fn drop(&mut self) {
        let frame = self.snapped.frame;
        // The host frees what is left at the run's end.
        let _ = self
            .instrument
            .answer::<IgnoredAny>(&Request::Release { frame });
    }
}
