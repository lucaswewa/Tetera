//! The instrument, assembled from configuration: the simulated clock, the stage, the camera,
//! the objective mount and the light, each through its trait (P5.01a), and the sample on the
//! stage, rendered on the GPU when there is one. Each device is virtual unless the
//! configuration names another driver; what only the simulator has, the sample, the targets,
//! the truths and the faults on demand, is there while its device is virtual. The server
//! registers it as a service, and the Things reach it through the server.
//!
//! The Tucsen camera (P5.03c″) is opened as `[camera]` says, by [`Instrument::open`]: through
//! Tucsen's Linux kit, `sdk`'s or the one found, the SDK's own files in a profile folder of
//! Tetera's; or a session recorded on the camera, `session`, played back in its place. Its
//! driver says when it has gone and opens it again once it is back (P5.03c′).

use crate::ground_truth::{GroundTruth, SlideRegion, ground_truth};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use tetera_acquire::FrameBus;
use tetera_core::frame::meta::LightState;
use tetera_core::frame::pool::Allocator;
use tetera_core::{Clock, Error, Result, StagePos, Um};
use tetera_hal::Stage;
use tetera_hal::camera::{Camera, CameraConfig};
use tetera_hal::fake::FakeCamera;
use tetera_hal::illumination::Illumination;
use tetera_hal::illumination::ManualIllumination;
use tetera_hal::objective::{ManualObjectiveMount, ObjectiveCatalogue, ObjectiveMount};
use tetera_sim::camera::{Backend, Scene, VirtualCamera, VirtualCameraConfig};
use tetera_sim::light::{CHANNEL, DEFAULT_KELVIN};
use tetera_sim::noise::Seed;
use tetera_sim::optics::{MICHROME_20, Sensor, blackbody};
use tetera_sim::targets::{
    CHART, CHART_COLUMNS, CHART_ROWS, CHECKERBOARD_DARK, CHECKERBOARD_HALF, CHECKERBOARD_SIDE,
    MICROMETER_HALF, MICROMETER_LINE, MICROMETER_LINE_T, MICROMETER_PITCH, PATCH, PATCH_PITCH,
};
use tetera_sim::{
    FixedPattern, HeSample, Piece, Pieces, Rate, SectionConfig, SensorModel, SimClock, StageErrors,
    Surface, Target, VirtualIllumination, VirtualStage, VirtualStageConfig,
};

/// What the stage's errors are drawn from, beside the camera noise's seed.
const STAGE_SALT: u32 = 0x5747_0001;

/// The camera's mode to begin with, the live view's (D5): binned 2 × 2.
pub const LIVE_MODE: u32 = 1;

/// The objectives Tetera ships, `configs/objectives.toml`, used when no catalogue is named.
pub const SHIPPED_OBJECTIVES: &str = include_str!("../../../configs/objectives.toml");

/// The sample on the stage: H&E from a seed, a section of a thickness, folded or not, its
/// surface, its own or the simulator's, and the pieces it is in, if any.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Sample {
    /// The seed the sample grows from.
    pub seed: u64,
    /// The section's thickness, µm: 3 to 5.
    pub thickness: f32,
    /// Whether the section lies folded in places.
    pub folds: bool,
    /// Its section's surface (P3.05a); the simulator's truths' when not given.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<SurfaceTruth>,
    /// The pieces its section is in (P3.09b″), at most 4: none for a section over the whole
    /// slide.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pieces: Vec<PieceTruth>,
}

impl Default for Sample {
    fn default() -> Self {
        Self {
            seed: 7,
            thickness: 4.0,
            folds: false,
            surface: None,
            pieces: Vec::new(),
        }
    }
}

/// A piece of a section (P3.09b″), as a slide holds a section's pieces apart: an ellipse, its
/// axes along the slide's, its edge roughened by up to 120 µm either way. Its tissue is the
/// sample's, with its glass among it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PieceTruth {
    /// Its middle on the slide, µm.
    pub centre_um: [f64; 2],
    /// Its half-widths along x and y, µm: 200 to 50,000.
    pub radii_um: [f64; 2],
}

impl Sample {
    /// Whether it is one the simulator makes.
    pub fn check(&self) -> Result<()> {
        let surface = self.surface.unwrap_or(SurfaceTruth::FLAT);
        self.he(surface.surface([0.0, 0.0])).map(drop).map_err(|e| {
            Error::invalid_argument(format!("a sample from seed {}: {}", self.seed, e.message()))
        })
    }

    /// Its H&E sample, its section's lower face `surface`.
    fn he(&self, surface: Surface) -> Result<HeSample> {
        let pieces: Vec<Piece> = self
            .pieces
            .iter()
            .map(|p| Piece {
                centre: p.centre_um,
                radii: p.radii_um,
            })
            .collect();
        HeSample::new(
            self.seed,
            SectionConfig {
                thickness: self.thickness,
                folds: self.folds,
                surface,
                pieces: Pieces::new(&pieces)?,
            },
        )
    }
}

/// The section's surface (P3.05a): its lower face tilted about the simulator's start, where
/// it is in focus at `section_z`, and bowed, a Gaussian bump many millimetres wide.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct SurfaceTruth {
    /// Its slope in x and in y, µm a mm: within 20 each way.
    pub tilt_um_per_mm: [f64; 2],
    /// The bow's height, µm, up if more than 0: within 20.
    pub bow_um: f64,
    /// The bow's width, its Gaussian's σ, mm: 1 to 100.
    pub bow_width_mm: f64,
    /// The bow's centre on the slide, µm.
    pub bow_centre_um: [f64; 2],
}

impl Default for SurfaceTruth {
    /// Small (Q70): tilted 0.3 µm a mm in x and 0.2 in y, and bowed up 2 µm over 10 mm,
    /// about the middle of the examples' scans.
    fn default() -> Self {
        Self {
            tilt_um_per_mm: [0.3, 0.2],
            bow_um: 2.0,
            bow_width_mm: 10.0,
            bow_centre_um: [7_000.0, 6_000.0],
        }
    }
}

impl SurfaceTruth {
    /// Flat.
    pub const FLAT: SurfaceTruth = SurfaceTruth {
        tilt_um_per_mm: [0.0, 0.0],
        bow_um: 0.0,
        bow_width_mm: 10.0,
        bow_centre_um: [0.0, 0.0],
    };

    /// The surface, tilted about `pivot`, µm.
    pub fn surface(&self, pivot: [f64; 2]) -> Surface {
        Surface {
            tilt: self.tilt_um_per_mm,
            pivot: (pivot[0], pivot[1]),
            bow: self.bow_um,
            bow_width: self.bow_width_mm,
            bow_centre: (self.bow_centre_um[0], self.bow_centre_um[1]),
        }
    }

    /// Whether the simulator takes it.
    pub fn check(&self) -> Result<()> {
        self.surface([0.0, 0.0]).check()
    }
}

/// The simulator's truths (P1.18a, ADR-0023): the imperfections calibration finds, each to be
/// checked against, `[simulator.truths]`. The defaults are an instrument fresh from assembly.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Truths {
    /// The camera's rotation on its mount, degrees: its rows counterclockwise from the
    /// stage's x axis.
    pub mounting_angle_deg: f64,
    /// Each objective's true magnification over its nominal one, by name; 1 for one not
    /// named.
    pub magnification: BTreeMap<String, f64>,
    /// Each pixel's offset, a Gaussian's σ, electrons.
    pub offset_e: f64,
    /// Each pixel's response, a Gaussian's σ about 1.
    pub response: f64,
    /// The share of pixels that are hot.
    pub hot_fraction: f64,
    /// A hot pixel's dark current, electrons a second, besides the sensor's own.
    pub hot_dark_current: f64,
    /// The sensor's colour crosstalk: red's, green's and blue's rows, the light's red, green
    /// and blue each colour of the mosaic sees.
    pub crosstalk: [[f64; 3]; 3],
    /// The stage's backlash in x and y, µm (P3.02e): an axis stops half of it short, the way
    /// it moved.
    pub stage_backlash_um: f64,
    /// Each of the stage's moves' own error in x and y, a Gaussian's σ, µm (P3.02e).
    pub stage_move_um: f64,
    /// The section's surface (P3.05a), for a sample that hasn't its own.
    pub surface: SurfaceTruth,
}

impl Default for Truths {
    fn default() -> Self {
        Self {
            mounting_angle_deg: 0.6,
            magnification: [
                ("5x", 1.008),
                ("10x", 0.988),
                ("20x", 1.006),
                ("50x", 0.993),
            ]
            .into_iter()
            .map(|(n, m)| (n.to_string(), m))
            .collect(),
            offset_e: 3.0,
            response: 0.01,
            hot_fraction: 2e-4,
            hot_dark_current: 40_000.0,
            crosstalk: [[0.82, 0.15, 0.03], [0.08, 0.84, 0.08], [0.03, 0.17, 0.80]],
            stage_backlash_um: 2.0,
            stage_move_um: 0.2,
            surface: SurfaceTruth::default(),
        }
    }
}

impl Truths {
    /// None: an ideal instrument, as the simulator was before P1.18a.
    pub fn ideal() -> Self {
        Self {
            mounting_angle_deg: 0.0,
            magnification: BTreeMap::new(),
            offset_e: 0.0,
            response: 0.0,
            hot_fraction: 0.0,
            hot_dark_current: 0.0,
            crosstalk: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            stage_backlash_um: 0.0,
            stage_move_um: 0.0,
            surface: SurfaceTruth::FLAT,
        }
    }

    /// Whether the simulator can take them.
    pub fn check(&self) -> Result<()> {
        // A comparison fails for NaN, and these bounds for infinity.
        let fine = self.mounting_angle_deg.abs() <= 45.0
            && self.magnification.values().all(|m| *m > 0.5 && *m < 2.0)
            && [self.offset_e, self.response, self.hot_dark_current]
                .iter()
                .all(|v| v.is_finite() && *v >= 0.0)
            && [self.stage_backlash_um, self.stage_move_um]
                .iter()
                .all(|v| (0.0..1_000.0).contains(v))
            && (0.0..=1.0).contains(&self.hot_fraction)
            && self
                .crosstalk
                .iter()
                .flatten()
                .all(|v| v.is_finite() && *v >= 0.0);
        self.surface.check()?;
        if !fine {
            return Err(Error::invalid_argument(format!(
                "the simulator's truths {self:?}: an angle within 45°, magnifications within a half and twice their own, a fixed pattern of 0 or more, a share of hot pixels from 0 to 1, a crosstalk of 0 or more, and the stage's errors from 0 to 1 mm"
            )));
        }
        Ok(())
    }

    fn sensor(&self) -> SensorModel {
        SensorModel {
            fixed: FixedPattern {
                offset: self.offset_e as f32,
                response: self.response as f32,
                hot_fraction: self.hot_fraction as f32,
                hot_dark_current: self.hot_dark_current as f32,
            },
            crosstalk: self.crosstalk.map(|row| row.map(|v| v as f32)),
            ..SensorModel::default()
        }
    }
}

/// An objective as the simulator truly has it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TrueObjective {
    /// Its name in the catalogue.
    pub name: String,
    /// Its nominal magnification.
    pub nominal: f64,
    /// Its true magnification.
    pub magnification: f64,
    /// A sensor pixel at the sample through it, µm, unbinned.
    pub pixel_um: f64,
}

/// A stage micrometer's layout.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct MicrometerLayout {
    /// Its lines, µm apart, along x and along y.
    pub pitch_um: f64,
    /// A line's width, µm.
    pub line_um: f64,
    /// A line's transmittance.
    pub line_transmittance: f64,
    /// The side of the square its grid covers, µm.
    pub side_um: f64,
}

/// The checkerboard's layout (P5.04b).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CheckerboardLayout {
    /// A square's side, µm.
    pub side_um: f64,
    /// Its dark squares' transmittance.
    pub dark_transmittance: f64,
    /// The side of the square it covers, µm.
    pub extent_um: f64,
}

/// The colour chart's layout and values.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ChartLayout {
    /// Its patches across and down.
    pub columns: usize,
    /// Its rows.
    pub rows: usize,
    /// A patch's side, µm.
    pub patch_um: f64,
    /// From one patch's centre to the next's, µm.
    pub pitch_um: f64,
    /// Each patch's transmittance in red, green and blue, linear, row by row from the least
    /// y, each from the least x: its reference values, as linear sRGB.
    pub patches: Vec<[f64; 3]>,
}

/// `v` as the decimal it was written as: 0.9, not the 0.8999999761… a single-precision 0.9 is
/// in double.
fn decimal(v: f32) -> f64 {
    v.to_string().parse().unwrap_or(f64::from(v))
}

/// What the simulator truly does, for calibration to be checked against.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TruthsReport {
    /// The truths as configured.
    pub truths: Truths,
    /// Each objective in the catalogue, at its true magnification.
    pub objectives: Vec<TrueObjective>,
    /// The stage micrometer.
    pub micrometer: MicrometerLayout,
    /// The colour chart.
    pub chart: ChartLayout,
    /// The checkerboard (P5.04b).
    pub checkerboard: CheckerboardLayout,
    /// The point the section's surface tilts about, µm, where its lower face is in focus at
    /// `section_z`: the simulator's start (P3.05a).
    pub pivot_um: [f64; 2],
}

/// A calibration target the simulator puts on the stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum TargetKind {
    /// A stage micrometer: a grid of lines 10 µm apart.
    Micrometer,
    /// The 24-patch colour chart.
    ColourChart,
    /// A checkerboard of 10 µm squares (P5.04b).
    Checkerboard,
}

/// The calibration target on the stage.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct LoadedTarget {
    /// Which.
    pub kind: TargetKind,
    /// Its centre on the slide, µm.
    pub centre: [f64; 2],
}

impl LoadedTarget {
    fn target(&self) -> Target {
        let centre = (self.centre[0], self.centre[1]);
        match self.kind {
            TargetKind::Micrometer => Target::Micrometer { centre },
            TargetKind::ColourChart => Target::ColourChart { centre },
            TargetKind::Checkerboard => Target::Checkerboard { centre },
        }
    }
}

/// The camera's sensor in the simulation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SensorSize {
    /// The whole MIChrome 20 on the GPU, a 912 × 608 sensor on the CPU.
    Auto,
    /// The whole MIChrome 20, 5472 × 3648.
    Full,
    /// 912 × 608, a sixth each way: fast enough on the CPU.
    Small,
    /// 96 × 72, for tests.
    Tiny,
}

impl SensorSize {
    fn sensor(self, gpu: bool) -> Sensor {
        let small = |w, h| Sensor {
            width: w,
            height: h,
            pixel: 2.4,
        };
        match (self, gpu) {
            (Self::Full, _) | (Self::Auto, true) => MICHROME_20,
            (Self::Small, _) | (Self::Auto, false) => small(912, 608),
            (Self::Tiny, _) => small(96, 72),
        }
    }
}

/// How the virtual instrument is made: `configs/tetera.toml`'s `[simulator]` table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SimulatorConfig {
    /// The sample on the stage at the start, if any.
    pub sample: Option<Sample>,
    /// How fast the simulated clock runs: 1 is real time.
    pub clock_rate: f64,
    /// Whether the clock moves only when stepped, as tests step it; `clock_rate` is then
    /// ignored.
    pub stepped: bool,
    /// Whether to render on the GPU when there is one.
    pub gpu: bool,
    /// The camera's sensor.
    pub sensor: SensorSize,
    /// The light at full intensity through bare glass, photoelectrons a ms.
    pub light: f32,
    /// How uneven the light's field is.
    pub unevenness: f32,
    /// The stage's z, µm, at which the section's lower face is in focus.
    pub section_z: f64,
    /// Where the stage starts, µm.
    pub start: [f64; 3],
    /// The GPU's memory the sample's tiles may take, MiB.
    pub vram_mib: u64,
    /// The camera noise's seed.
    pub noise_seed: u64,
    /// The imperfections calibration finds (P1.18a).
    pub truths: Truths,
    /// The microscope's vibration, as the camera sees it (P5.06c): `[simulator.vibration]`;
    /// still when left out.
    pub vibration: Option<VibrationConfig>,
}

/// A vibration of the virtual microscope: `[simulator.vibration]` (P5.06c). The real one, the
/// mains' through the table, is about `[0.6, 0.35]` µm at 50 Hz, lagging a quarter.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct VibrationConfig {
    /// Its amplitude at the sample along the sensor's rows and its columns, µm.
    pub amplitude_um: [f64; 2],
    /// Its frequency, Hz.
    pub frequency_hz: f64,
    /// How far the columns' sine lags the rows', turns.
    pub lag: f64,
}

impl Default for VibrationConfig {
    /// The camera's measured on 2026-12-21: ±0.6 µm along the rows and ±0.35 along the
    /// columns at 50 Hz, a quarter turn apart.
    fn default() -> Self {
        Self {
            amplitude_um: [0.6, 0.35],
            frequency_hz: 50.0,
            lag: 0.25,
        }
    }
}

impl VibrationConfig {
    /// The simulator's vibration.
    pub fn vibration(&self) -> tetera_sim::Vibration {
        tetera_sim::Vibration {
            amplitude_um: self.amplitude_um,
            frequency: self.frequency_hz,
            lag: self.lag,
        }
    }
}

impl Default for SimulatorConfig {
    /// The H&E sample from seed 7, in real time, on the GPU when there is one, the stage over
    /// tissue and in focus.
    fn default() -> Self {
        Self {
            sample: Some(Sample::default()),
            clock_rate: 1.0,
            stepped: false,
            gpu: true,
            sensor: SensorSize::Auto,
            light: 1_000.0,
            unevenness: 0.05,
            section_z: 1_000.0,
            start: [2_000.0, 2_000.0, 1_002.0],
            vram_mib: 3_072,
            noise_seed: 1,
            truths: Truths::default(),
            vibration: None,
        }
    }
}

/// The objectives: `configs/tetera.toml`'s `[objectives]` table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ObjectivesConfig {
    /// The catalogue's file; the shipped catalogue when `None`.
    pub catalogue: Option<PathBuf>,
    /// The objective fitted at the start, by name, if any.
    pub fitted: Option<String>,
}

impl Default for ObjectivesConfig {
    /// The shipped catalogue, 20× fitted.
    fn default() -> Self {
        Self {
            catalogue: None,
            fitted: Some("20x".into()),
        }
    }
}

/// Which camera the instrument has: `[camera]`'s `driver` (P5.01a).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CameraDriver {
    /// The virtual camera, which draws the simulator's sample under the virtual stage.
    #[default]
    Virtual,
    /// `tetera-hal`'s fake camera: a moving test pattern, whatever the stage does. A camera
    /// that isn't the simulator's, for tests and trials.
    Fake,
    /// The Tucsen MIChrome 20, through Tucsen's SDK, `[camera]`'s `sdk`; or a session
    /// recorded on it, `session`, played back (P5.03c″).
    Tucsen,
}

/// Which stage the instrument has: `[stage]`'s `driver` (P5.01a).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum StageDriver {
    /// The virtual stage, which moves as a grblHAL one does.
    #[default]
    Virtual,
}

/// `configs/tetera.toml`'s `[camera]` table: which camera, and for `tucsen`, where it is
/// found.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CameraTable {
    /// Its driver.
    pub driver: CameraDriver,
    /// `tucsen`'s: the folder of Tucsen's Linux kit that holds `libTUCam.so.1`. None, and
    /// `TETERA_TUCSEN_SDK`'s, or the newest kit under `~/sdk/tucam` (P5.03c″).
    pub sdk: Option<PathBuf>,
    /// `tucsen`'s: a session recorded on the camera, played back in its place, for the app
    /// and its tests without the camera (P5.03a). Not with `sdk`.
    pub session: Option<PathBuf>,
}

impl CameraTable {
    /// Refuses `sdk` or `session` beside a driver that isn't `tucsen`, and both at once.
    pub fn check(&self) -> Result<()> {
        if self.driver != CameraDriver::Tucsen {
            for (key, set) in [
                ("sdk", self.sdk.is_some()),
                ("session", self.session.is_some()),
            ] {
                if set {
                    return Err(Error::invalid_argument(format!(
                        "`[camera]`'s `{key}` is the `tucsen` driver's, and the driver is `{}`",
                        name(self.driver)
                    )));
                }
            }
        }
        if self.sdk.is_some() && self.session.is_some() {
            return Err(Error::invalid_argument(
                "`[camera]` names both an `sdk` and a `session`: the camera, or a session played back in its place, not both",
            ));
        }
        Ok(())
    }
}

/// `configs/tetera.toml`'s `[stage]` table: which stage.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StageTable {
    /// Its driver.
    pub driver: StageDriver,
}

/// The instrument's devices, each by its driver: all virtual unless asked otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
pub struct Devices {
    /// The camera's driver.
    pub camera: CameraDriver,
    /// The stage's driver.
    pub stage: StageDriver,
}

impl Devices {
    /// The devices the configuration's `[camera]` and `[stage]` tables name.
    pub fn from_tables(camera: &CameraTable, stage: &StageTable) -> Self {
        Self {
            camera: camera.driver,
            stage: stage.driver,
        }
    }

    /// Whether every device is the simulator's.
    pub fn all_virtual(&self) -> bool {
        self.camera == CameraDriver::Virtual && self.stage == StageDriver::Virtual
    }

    /// The devices that aren't the simulator's, each named with its driver, for what they
    /// rule out.
    fn not_virtual(&self) -> Vec<String> {
        let mut found = Vec::new();
        if self.camera != CameraDriver::Virtual {
            found.push(format!("camera (`{}`)", name(self.camera)));
        }
        found
    }
}

/// The Tucsen camera `table` names, on `clock`: through Tucsen's kit, `sdk`'s or the one found,
/// the SDK's own files in `profile`; or `session` played back.
fn tucsen(
    table: &CameraTable,
    profile: &Path,
    clock: Arc<dyn Clock>,
    pinned: Option<Arc<dyn Allocator>>,
) -> Result<Arc<dyn Camera>> {
    use tetera_tucsen::{driver::Tucsen, kit::Kit, sdk, session::Replay};
    let sdk: Arc<dyn sdk::Sdk> = match &table.session {
        Some(path) => Arc::new(Replay::load(path)?),
        None => {
            let dir = match &table.sdk {
                Some(dir) => {
                    for file in [sdk::LIBRARY, sdk::GRABBER] {
                        if !dir.join(file).is_file() {
                            return Err(Error::not_found(format!(
                                "`[camera]`'s `sdk`, `{}`, has no `{file}`: it names the `sdk` \
                                 folder of Tucsen's Linux kit, which holds `{}` and `{}`",
                                dir.display(),
                                sdk::LIBRARY,
                                sdk::GRABBER
                            )));
                        }
                    }
                    dir.clone()
                }
                None => sdk::locate_from_env()?,
            };
            std::fs::create_dir_all(profile).map_err(|e| {
                Error::invalid_argument(format!(
                    "the camera's profile, `{}`, can't be made: {e}",
                    profile.display()
                ))
            })?;
            Kit::shared(&dir, profile)?
        }
    };
    let camera = Tucsen::open(sdk, 0)?.with_clock(clock);
    Ok(Arc::new(match pinned {
        Some(allocator) => camera.with_allocator(allocator),
        None => camera,
    }))
}

/// A driver's name, as the configuration writes it.
fn name(driver: impl Serialize) -> String {
    serde_json::to_value(driver)
        .ok()
        .and_then(|v| v.as_str().map(String::from))
        .unwrap_or_default()
}

/// Where the camera renders, as `system` reports it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Compute {
    /// `cuda` or `cpu`.
    pub backend: String,
    /// The GPU's name.
    pub device: Option<String>,
    /// The GPU's memory, bytes.
    pub memory: Option<u64>,
    /// Its compute capability, such as `8.6`.
    pub compute_capability: Option<String>,
    /// The newest CUDA its driver runs, such as `13.5`.
    pub driver_cuda: Option<String>,
    /// Why not the GPU, on the CPU.
    pub reason: Option<String>,
    /// The camera's sensor, pixels across and down.
    pub sensor: [u32; 2],
}

/// The simulator's own devices, each there while that device is virtual (P5.01a).
struct Simulated {
    camera: Option<Arc<VirtualCamera>>,
    stage: Option<Arc<VirtualStage>>,
    light: Option<Arc<VirtualIllumination>>,
}

/// The instrument: its devices, virtual or not, and what the server attaches to it.
pub struct Instrument {
    /// The simulated clock everything runs on: at real time when a device isn't virtual.
    pub clock: Arc<SimClock>,
    /// The stage.
    pub stage: Arc<dyn Stage>,
    /// The camera.
    pub camera: Arc<dyn Camera>,
    /// The objective mount.
    pub objectives: Arc<ManualObjectiveMount>,
    /// The light.
    pub light: Arc<dyn Illumination>,
    /// Which driver each device is.
    devices: Devices,
    /// The simulator's own devices, while they are virtual.
    simulated: Simulated,
    /// The frame bus the camera's stream goes into, for the previews and the recorder.
    pub bus: Arc<FrameBus>,
    /// Where previews are made: on the GPU when the camera renders there.
    pub previews: Arc<tetera_compute::Compute>,
    /// Each frame copied to the previews' GPU once, for all the sessions there (P5.06b).
    pub uploads: Arc<tetera_acquire::preview::Uploads>,
    /// The GPU's memory, shared out: the camera's budget, and the compute jobs'. `None` on
    /// the CPU.
    pub budgets: Option<tetera_compute::budget::VramBudgets>,
    sample: Mutex<Option<Sample>>,
    target: Mutex<Option<LoadedTarget>>,
    truths: Truths,
    /// The point the section's surface tilts about: the simulator's start.
    pivot: [f64; 2],
    /// The stage's z, µm, at which the section's lower face is in focus at the pivot.
    section_z: f64,
    /// Its calibration sets, once the server attaches them (P1.18c).
    calibration: std::sync::OnceLock<Arc<crate::calibration::Calibration>>,
    /// The nodes its recipes may name, once the server attaches them: the stock nodes and the
    /// extensions' (P2.03a).
    /// Replaced at each server's start, as an instrument may outlive a server.
    registry: std::sync::RwLock<Option<Arc<tetera_pipeline::Registry>>>,
    /// The saved recipes, once the server attaches them, for the previews' recipes (P2.03a).
    recipes: std::sync::RwLock<Option<Arc<tetera_store::Recipes>>>,
    /// The GPU lent to extensions, its budget reserved at the first server's start and kept:
    /// an instrument may outlive a server, and the last one's nodes may hold it still (P2.03b).
    #[cfg_attr(
        not(feature = "cuda"),
        expect(dead_code, reason = "a build without CUDA lends no GPU")
    )]
    pub(crate) extensions_gpu: Mutex<Option<tetera_ext::HostGpu>>,
    compute: Compute,
    /// Whether the configuration asked for the GPU (P1.20a).
    gpu_wanted: bool,
    /// The sensor's pixel pitch, µm.
    pixel_um: f64,
}

impl std::fmt::Debug for Instrument {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Instrument")
            .field("devices", &self.devices)
            .field("compute", &self.compute)
            .field("sample", &self.sample())
            .finish_non_exhaustive()
    }
}

impl Instrument {
    /// The virtual instrument `simulator` and `objectives` describe, its light on: every
    /// device the simulator's.
    pub fn new(simulator: &SimulatorConfig, objectives: &ObjectivesConfig) -> Result<Self> {
        Self::build(Devices::default(), simulator, objectives)
    }

    /// The instrument of `devices`, as `simulator` and `objectives` describe it, its light on
    /// (P5.01a). With a device that isn't virtual, the clock runs at real time; a camera that
    /// isn't virtual has a light set by hand, and the GPU only for its previews. The Tucsen
    /// camera is opened as its table says, by [`Instrument::open`].
    pub fn build(
        devices: Devices,
        simulator: &SimulatorConfig,
        objectives: &ObjectivesConfig,
    ) -> Result<Self> {
        if devices.camera == CameraDriver::Tucsen {
            return Err(Error::invalid_argument(
                "the camera's driver `tucsen` is opened as `[camera]` says, where its SDK or session is",
            ));
        }
        Self::assemble(devices, simulator, objectives, |clock, _| {
            Ok(Arc::new(FakeCamera::new(clock, FAKE_FPS)))
        })
    }

    /// The instrument of the configuration's `[camera]` and `[stage]` tables, as `simulator`
    /// and `objectives` describe it (P5.03c″). The Tucsen camera is opened through Tucsen's
    /// kit, its SDK's own files in `profile`, made if missing; or its session played back.
    /// Refused before anything opens if the tables or the simulator are wrong.
    pub fn open(
        camera: &CameraTable,
        stage: &StageTable,
        profile: &Path,
        simulator: &SimulatorConfig,
        objectives: &ObjectivesConfig,
    ) -> Result<Self> {
        camera.check()?;
        let devices = Devices::from_tables(camera, stage);
        if devices.camera != CameraDriver::Tucsen {
            return Self::build(devices, simulator, objectives);
        }
        Self::assemble(devices, simulator, objectives, |clock, pinned| {
            tucsen(camera, profile, clock, pinned)
        })
    }

    /// The instrument of `devices`, a camera that isn't virtual made by `made` on the
    /// instrument's clock, its frames' pools from the previews' GPU's pinned memory where
    /// there is one (P5.06b).
    fn assemble(
        devices: Devices,
        simulator: &SimulatorConfig,
        objectives: &ObjectivesConfig,
        made: impl FnOnce(Arc<dyn Clock>, Option<Arc<dyn Allocator>>) -> Result<Arc<dyn Camera>>,
    ) -> Result<Self> {
        simulator.truths.check()?;
        let real = devices.not_virtual();
        if !real.is_empty() && (simulator.stepped || simulator.clock_rate != 1.0) {
            return Err(Error::invalid_argument(format!(
                "the {} isn't the simulator's, so the clock runs at real time: the simulator's `clock_rate` 1, and not `stepped`",
                real.join(" and ")
            )));
        }
        let rate = if simulator.stepped {
            Rate::Stepped
        } else if simulator.clock_rate == 1.0 {
            Rate::RealTime
        } else {
            Rate::Faster(simulator.clock_rate)
        };
        let clock = Arc::new(SimClock::new(rate)?);
        let [x, y, z] = simulator.start;
        let stage = Arc::new(VirtualStage::new(
            clock.clone(),
            VirtualStageConfig {
                start: StagePos::new(Um(x), Um(y), Um(z)),
                errors: StageErrors {
                    backlash_um: simulator.truths.stage_backlash_um,
                    move_um: simulator.truths.stage_move_um,
                    seed: Seed::new(simulator.noise_seed).0 ^ STAGE_SALT,
                },
                ..VirtualStageConfig::default()
            },
        )?);
        let catalogue = match &objectives.catalogue {
            Some(path) => ObjectiveCatalogue::load(path)?,
            None => ObjectiveCatalogue::from_toml(SHIPPED_OBJECTIVES)?,
        };
        let mount = Arc::new(ManualObjectiveMount::new(catalogue));
        mount.fit(objectives.fitted.as_deref())?;
        let on = LightState {
            on: true,
            intensity: 1.0,
            colour_temperature_k: Some(tetera_sim::light::DEFAULT_KELVIN),
        };
        let virtual_light = Arc::new(VirtualIllumination::new(
            simulator.light,
            simulator.unevenness,
        ));
        virtual_light.set(CHANNEL, on)?;
        let parts = match devices.camera {
            CameraDriver::Virtual => {
                virtual_camera(simulator, &stage, &mount, &virtual_light, [x, y])?
            }
            CameraDriver::Fake | CameraDriver::Tucsen => {
                // A light set by hand, as the instrument's is: taken to be on until the user
                // says otherwise.
                let mut capabilities = virtual_light.capabilities();
                capabilities.model = "A light set by hand".into();
                let light = Arc::new(ManualIllumination::new(capabilities));
                light.set(CHANNEL, on)?;
                let (compute, budgets) = previews_gpu(simulator)?;
                let previews = previews_of(&compute)?;
                let camera = made(clock.clone(), pinned(&previews))?;
                let pixel_um = camera
                    .capabilities()
                    .modes
                    .first()
                    .and_then(|m| m.pixel_um)
                    .unwrap_or(MICHROME_20.pixel);
                let sensor = camera
                    .capabilities()
                    .modes
                    .iter()
                    .map(|m| [m.width, m.height])
                    .max_by_key(|[w, h]| u64::from(*w) * u64::from(*h))
                    .unwrap_or([0, 0]);
                Parts {
                    camera,
                    sensor,
                    light,
                    simulated_camera: None,
                    simulated_light: None,
                    compute,
                    budgets,
                    pixel_um,
                    previews: Some(previews),
                }
            }
        };
        let previews = Arc::new(match parts.previews {
            Some(previews) => previews,
            None => previews_of(&parts.compute)?,
        });
        let simulated_camera = parts.simulated_camera.is_some();
        Ok(Self {
            clock,
            stage: stage.clone(),
            camera: parts.camera,
            objectives: mount,
            light: parts.light,
            devices,
            simulated: Simulated {
                camera: parts.simulated_camera,
                stage: Some(stage),
                light: parts.simulated_light,
            },
            bus: FrameBus::new(),
            previews,
            uploads: Arc::default(),
            budgets: parts.budgets,
            sample: Mutex::new(simulator.sample.clone().filter(|_| simulated_camera)),
            target: Mutex::new(None),
            truths: simulator.truths.clone(),
            pivot: [x, y],
            section_z: simulator.section_z,
            calibration: std::sync::OnceLock::new(),
            registry: std::sync::RwLock::new(None),
            recipes: std::sync::RwLock::new(None),
            extensions_gpu: Mutex::new(None),
            pixel_um: parts.pixel_um,
            gpu_wanted: simulator.gpu,
            compute: Compute {
                sensor: parts.sensor,
                ..parts.compute
            },
        })
    }

    /// Which driver each device is.
    pub fn devices(&self) -> Devices {
        self.devices
    }

    /// The virtual camera, while the camera is the simulator's.
    pub fn virtual_camera(&self) -> Option<&Arc<VirtualCamera>> {
        self.simulated.camera.as_ref()
    }

    /// Whether moving the stage moves the slide under the camera (P5.04a): the simulator's
    /// camera draws the slide where the virtual stage puts it, and a real stage carries the
    /// real slide; beside a real camera, the virtual stage moves nothing the camera sees.
    pub fn stage_moves_the_slide(&self) -> bool {
        self.virtual_camera().is_some() || self.devices.stage != StageDriver::Virtual
    }

    /// The virtual stage, while the stage is the simulator's.
    pub fn virtual_stage(&self) -> Option<&Arc<VirtualStage>> {
        self.simulated.stage.as_ref()
    }

    /// The virtual light, while the camera is the simulator's: it lights what that camera
    /// draws.
    pub fn virtual_light(&self) -> Option<&Arc<VirtualIllumination>> {
        self.simulated.light.as_ref()
    }

    /// The virtual camera, for `what`; refused, saying why, when the camera isn't the
    /// simulator's.
    fn simulated_camera(&self, what: &str) -> Result<&Arc<VirtualCamera>> {
        self.virtual_camera().ok_or_else(|| {
            Error::invalid_argument(format!(
                "{what} needs the simulator's camera, and this camera is `{}`",
                name(self.devices.camera)
            ))
        })
    }

    /// The white balance for the light as it is now: red's, green's and blue's gains that make
    /// white glass white under its colour temperature, through the sensor's crosstalk and
    /// quantum efficiency. Those are the simulator's: a camera that isn't its is unbalanced,
    /// 1, 1, 1, until a person balances it (P5.03c″).
    pub fn white_balance(&self) -> [f64; 3] {
        if self.virtual_camera().is_none() {
            return [1.0; 3];
        }
        let kelvin = self
            .light
            .state(CHANNEL)
            .ok()
            .and_then(|s| s.colour_temperature_k)
            .unwrap_or(DEFAULT_KELVIN);
        let warmth = blackbody(kelvin as f32);
        let qe = SensorModel::default().quantum_efficiency;
        let m = self.truths.crosstalk;
        let seen = |c: usize| {
            let light: f64 = (0..3).map(|k| m[c][k] * f64::from(warmth[k])).sum();
            light * f64::from(qe[c])
        };
        std::array::from_fn(|c| seen(1) / seen(c))
    }

    /// What the simulator truly does (P1.18a): its truths, each objective at its true
    /// magnification, and the targets' layouts and values.
    pub fn truths(&self) -> TruthsReport {
        let objectives = self
            .objectives
            .catalogue()
            .objectives
            .iter()
            .map(|o| {
                let magnification = o.magnification
                    * self
                        .truths
                        .magnification
                        .get(&o.name)
                        .copied()
                        .unwrap_or(1.0);
                TrueObjective {
                    name: o.name.clone(),
                    nominal: o.magnification,
                    magnification,
                    pixel_um: self.pixel_um / magnification,
                }
            })
            .collect();
        TruthsReport {
            truths: self.truths.clone(),
            objectives,
            micrometer: MicrometerLayout {
                pitch_um: MICROMETER_PITCH,
                line_um: decimal(MICROMETER_LINE),
                line_transmittance: decimal(MICROMETER_LINE_T),
                side_um: 2.0 * MICROMETER_HALF,
            },
            chart: ChartLayout {
                columns: CHART_COLUMNS,
                rows: CHART_ROWS,
                patch_um: decimal(PATCH),
                pitch_um: PATCH_PITCH,
                patches: CHART.iter().map(|p| p.map(decimal)).collect(),
            },
            checkerboard: CheckerboardLayout {
                side_um: decimal(CHECKERBOARD_SIDE),
                dark_transmittance: decimal(CHECKERBOARD_DARK),
                extent_um: 2.0 * decimal(CHECKERBOARD_HALF),
            },
            pivot_um: self.pivot,
        }
    }

    /// The surface of the section on the stage as the camera sees it, if a sample is there
    /// (P3.05a): its own, or the truths'.
    pub fn surface(&self) -> Option<Surface> {
        self.sample().map(|s| self.surface_of(&s))
    }

    /// The ground truth of the sample on the stage (P3.05a′): on a grid `step` µm apart
    /// over `region`, where its section is in focus and where its tissue is; and its nuclei
    /// in the region, if `nuclei`. From the sample the camera sees; refused with no sample on
    /// the stage, or a grid or a region too large.
    pub fn ground_truth(
        &self,
        region: SlideRegion,
        step: f64,
        nuclei: bool,
    ) -> Result<GroundTruth> {
        let camera = self.simulated_camera("a ground truth")?;
        let sample = self
            .sample()
            .and(camera.sample())
            .ok_or_else(|| Error::not_found("no sample on the stage, so no ground truth"))?;
        ground_truth(&sample, self.section_z, region, step, nuclei)
    }

    fn surface_of(&self, sample: &Sample) -> Surface {
        sample
            .surface
            .unwrap_or(self.truths.surface)
            .surface(self.pivot)
    }

    /// Whether the configuration asked for the GPU: on the CPU without being asked, it is
    /// worse than it should be.
    pub fn gpu_wanted(&self) -> bool {
        self.gpu_wanted
    }

    /// Where the camera renders.
    pub fn compute(&self) -> &Compute {
        &self.compute
    }

    /// The sensor's pixel pitch, µm.
    pub fn sensor_pixel_um(&self) -> f64 {
        self.pixel_um
    }

    /// A sensor pixel's size at the sample, µm, unbinned, through the objective fitted: its
    /// current calibration's, if that has the geometry (P1.18c), else the nominal one; the
    /// pitch itself with none fitted.
    pub fn pixel_size_um(&self) -> f64 {
        let Some(objective) = self.objectives.fitted() else {
            return self.pixel_um;
        };
        self.calibrated_pixel_um()
            .unwrap_or(self.pixel_um / objective.magnification)
    }

    /// A sensor pixel's size at the sample, µm, unbinned, as the fitted objective's current
    /// calibration has it, if it has the geometry.
    pub fn calibrated_pixel_um(&self) -> Option<f64> {
        self.calibrated()?.geometry.map(|g| g.pixel_um)
    }

    /// Attaches its calibration sets: the server's, once (P1.18c).
    pub fn attach_calibration(&self, calibration: Arc<crate::calibration::Calibration>) {
        let _ = self.calibration.set(calibration);
    }

    /// Its calibration sets, once the server has attached them.
    pub fn calibration(&self) -> Option<&Arc<crate::calibration::Calibration>> {
        self.calibration.get()
    }

    /// Attaches the registry its recipes are planned against: the server's, the stock nodes and
    /// the extensions', in place of the last server's (P2.03a).
    pub fn attach_registry(&self, registry: Arc<tetera_pipeline::Registry>) {
        *self
            .registry
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(registry);
    }

    /// Attaches the saved recipes, the server's, in place of the last's, for the previews'
    /// recipes (P2.03a).
    pub fn attach_recipes(&self, recipes: Arc<tetera_store::Recipes>) {
        *self
            .recipes
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(recipes);
    }

    /// Where a preview finds the recipe its parameters name: a stock recipe, or one saved
    /// (P2.03a).
    pub fn recipe_source(self: &Arc<Self>) -> tetera_acquire::preview::RecipeSource {
        let me = Arc::downgrade(self);
        Arc::new(move |name: &str| {
            if let Some(stock) = tetera_pipeline::recipe::stock()
                .into_iter()
                .find(|r| r.name == name)
            {
                return Ok(stock);
            }
            let instrument = me
                .upgrade()
                .ok_or_else(|| tetera_core::Error::busy("the instrument is gone"))?;
            let recipes = instrument
                .recipes
                .read()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clone()
                .ok_or_else(|| {
                    tetera_core::Error::not_found(format!(
                        "no recipe `{name}`: none are saved here"
                    ))
                })?;
            tetera_pipeline::Recipe::from_json(&recipes.get(name)?.json)
        })
    }

    /// The registry its recipes are planned against: the server's, or the stock nodes' alone
    /// before a server attaches one.
    pub fn registry(&self) -> Arc<tetera_pipeline::Registry> {
        self.registry
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
            .unwrap_or_else(|| Arc::new(tetera_pipeline::Registry::stock()))
    }

    /// The fitted objective's current calibration set, if it has one.
    pub fn calibrated(&self) -> Option<tetera_store::calibration::CalibrationSet> {
        let objective = self.objectives.fitted()?;
        self.calibration
            .get()?
            .current(&objective.name)
            .inspect_err(|e| tracing::warn!("{}'s calibration: {e}", objective.name))
            .ok()
            .flatten()
    }

    /// Where a preview finds its calibration: the fitted objective's current set, asked each
    /// frame, so a new objective, version or choice takes from the next one.
    pub fn calibration_source(self: &Arc<Self>) -> tetera_acquire::preview::CalibrationSource {
        let me = Arc::downgrade(self);
        Arc::new(move || {
            let instrument = me.upgrade()?;
            let objective = instrument.objectives.fitted()?;
            instrument.calibration.get()?.live(&objective.name)
        })
    }

    /// The instrument as it is, for a dataset's metadata: the objective fitted, the stage's
    /// reading, the light, the sample, where the camera renders, and the calibration in use,
    /// with how the camera lies on the stage if it measured it (P3.02b).
    pub fn describe(&self) -> serde_json::Value {
        let calibrated = self.calibrated();
        serde_json::json!({
            "simulated": self.devices.all_virtual(),
            "devices": self.devices,
            "objective": self.objectives.fitted(),
            "stage": self.stage.reading().ok(),
            "light": self.light.state(CHANNEL).ok(),
            "sample": self.sample(),
            "target": self.target(),
            "calibration": calibrated.as_ref().map(|s| serde_json::json!({
                "objective": s.objective,
                "version": s.version,
            })),
            "geometry": calibrated.and_then(|s| s.geometry),
            "compute": self.compute,
        })
    }

    /// The sample on the stage, if any.
    pub fn sample(&self) -> Option<Sample> {
        self.sample
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Puts `sample` on the stage in place of what was there.
    pub fn load(&self, sample: Sample) -> Result<()> {
        self.simulated_camera("a sample")?
            .set_sample(Some(sample.he(self.surface_of(&sample))?))?;
        *self.target.lock().unwrap_or_else(PoisonError::into_inner) = None;
        *self.sample.lock().unwrap_or_else(PoisonError::into_inner) = Some(sample);
        Ok(())
    }

    /// Takes the slide off the stage: the camera sees the light alone.
    pub fn unload(&self) -> Result<()> {
        let camera = self.simulated_camera("taking the simulated slide away")?;
        camera.set_target(None)?;
        camera.set_sample(None)?;
        *self.target.lock().unwrap_or_else(PoisonError::into_inner) = None;
        *self.sample.lock().unwrap_or_else(PoisonError::into_inner) = None;
        Ok(())
    }

    /// The calibration target on the stage, if any.
    pub fn target(&self) -> Option<LoadedTarget> {
        *self.target.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Puts a calibration target of `kind` on the stage in place of what was there, centred
    /// at `centre` on the slide, µm, or under the objective (P1.18a).
    pub fn load_target(&self, kind: TargetKind, centre: Option<[f64; 2]>) -> Result<LoadedTarget> {
        let camera = self.simulated_camera("a calibration target")?;
        let centre = match centre {
            Some(c) if c.iter().all(|v| v.is_finite()) => c,
            Some(c) => {
                return Err(Error::invalid_argument(format!(
                    "a target centred at {c:?}: a place on the slide"
                )));
            }
            None => {
                let here = self.stage.reading()?.position;
                [here.x.um(), here.y.um()]
            }
        };
        let loaded = LoadedTarget { kind, centre };
        camera.set_target(Some(loaded.target()))?;
        *self.sample.lock().unwrap_or_else(PoisonError::into_inner) = None;
        *self.target.lock().unwrap_or_else(PoisonError::into_inner) = Some(loaded);
        Ok(loaded)
    }
}

/// The GPU's memory kept out of every budget, for the driver and the desktop.
pub const KEEP_FREE: f64 = 0.25;

/// How fast the fake camera streams, at most, frames a second: about the live view's.
const FAKE_FPS: f64 = 30.0;

/// The camera's part of the instrument, and what it brings: its light, the GPU it renders
/// or previews on, and its sensor's pitch.
struct Parts {
    camera: Arc<dyn Camera>,
    /// The sensor's whole size, pixels.
    sensor: [u32; 2],
    light: Arc<dyn Illumination>,
    simulated_camera: Option<Arc<VirtualCamera>>,
    simulated_light: Option<Arc<VirtualIllumination>>,
    compute: Compute,
    budgets: Option<tetera_compute::budget::VramBudgets>,
    pixel_um: f64,
    /// Where previews are made, when made before the camera, to give it their pinned memory.
    previews: Option<tetera_compute::Compute>,
}

/// The virtual camera, drawing the simulator's sample under `stage`, through `mount`, by
/// `light`; in the live view's mode.
fn virtual_camera(
    simulator: &SimulatorConfig,
    stage: &Arc<VirtualStage>,
    mount: &Arc<ManualObjectiveMount>,
    light: &Arc<VirtualIllumination>,
    pivot: [f64; 2],
) -> Result<Parts> {
    let first = simulator.sample.clone().unwrap_or_default();
    let (backend, compute, budgets) = backend(simulator)?;
    let sensor = simulator.sensor.sensor(compute.backend == "cuda");
    let scene = Scene {
        stage: stage.clone(),
        objectives: mount.clone(),
        light: light.clone(),
        sample: first.he(first
            .surface
            .unwrap_or(simulator.truths.surface)
            .surface(pivot))?,
    };
    let camera = Arc::new(VirtualCamera::new(
        scene,
        VirtualCameraConfig {
            sensor,
            model: simulator.truths.sensor(),
            mounting_angle: simulator.truths.mounting_angle_deg.to_radians(),
            true_magnification: simulator
                .truths
                .magnification
                .iter()
                .map(|(n, m)| (n.clone(), *m))
                .collect(),
            seed: simulator.noise_seed,
            section_z: simulator.section_z,
            vibration: simulator.vibration.map(|v| v.vibration()),
            ..VirtualCameraConfig::default()
        },
        backend,
    )?);
    if simulator.sample.is_none() {
        camera.set_sample(None)?;
    }
    // The live view's mode (D5): binned 2 × 2, in 8 bits, at 53 frames a second.
    camera.configure(&CameraConfig {
        mode: LIVE_MODE,
        bit_depth: 8,
        ..camera.config()
    })?;
    Ok(Parts {
        camera: camera.clone(),
        sensor: [sensor.width, sensor.height],
        light: light.clone(),
        simulated_camera: Some(camera),
        simulated_light: Some(light.clone()),
        compute,
        budgets,
        pixel_um: sensor.pixel,
        previews: None,
    })
}

/// The GPU the configuration and this computer give: what `system` says of it, and its memory
/// shared out; or, on the CPU, why. The device, too, for the virtual camera to render on.
fn gpu(simulator: &SimulatorConfig) -> Result<Found> {
    let cpu = |reason: String| Compute {
        backend: "cpu".into(),
        device: None,
        memory: None,
        compute_capability: None,
        driver_cuda: None,
        reason: Some(reason),
        sensor: [0, 0],
    };
    if !simulator.gpu {
        return Ok(Found::Cpu(cpu("the configuration asks for the CPU".into())));
    }
    #[cfg(feature = "cuda")]
    {
        use tetera_compute::select::{Selection, SystemProbe, select};
        match select(&SystemProbe) {
            Selection::Cuda(device) => {
                let budgets =
                    tetera_compute::budget::VramBudgets::from_free(device.total_memory, KEEP_FREE);
                let compute = Compute {
                    backend: "cuda".into(),
                    device: Some(device.name.clone()),
                    memory: Some(device.total_memory),
                    compute_capability: Some(format!(
                        "{}.{}",
                        device.compute_capability.0, device.compute_capability.1
                    )),
                    driver_cuda: Some(format!("{}.{}", device.driver_cuda.0, device.driver_cuda.1)),
                    reason: None,
                    sensor: [0, 0],
                };
                Ok(Found::Gpu {
                    ordinal: device.ordinal,
                    compute,
                    budgets,
                })
            }
            Selection::Cpu { reason } => Ok(Found::Cpu(cpu(reason))),
        }
    }
    #[cfg(not(feature = "cuda"))]
    Ok(Found::Cpu(cpu("this build has no `cuda` feature".into())))
}

/// What [`gpu`] found.
enum Found {
    /// A GPU: its number, what `system` says of it, and its memory shared out.
    #[cfg_attr(
        not(feature = "cuda"),
        expect(dead_code, reason = "a build without CUDA finds no GPU")
    )]
    Gpu {
        ordinal: usize,
        compute: Compute,
        budgets: tetera_compute::budget::VramBudgets,
    },
    /// The CPU, and why, as `system` says it.
    Cpu(Compute),
}

/// The virtual camera's backend, what `system` says of it, and the GPU's budgets, the
/// camera's share reserved.
fn backend(
    simulator: &SimulatorConfig,
) -> Result<(
    Backend,
    Compute,
    Option<tetera_compute::budget::VramBudgets>,
)> {
    match gpu(simulator)? {
        Found::Cpu(compute) => Ok((Backend::Cpu, compute, None)),
        #[cfg(feature = "cuda")]
        Found::Gpu {
            ordinal,
            compute,
            budgets,
        } => {
            let gpu = Arc::new(tetera_compute::CudaBackend::new(ordinal)?);
            let budget = budgets.reserve("camera", simulator.vram_mib << 20)?;
            Ok((Backend::Gpu { gpu, budget }, compute, Some(budgets)))
        }
        #[cfg(not(feature = "cuda"))]
        Found::Gpu { .. } => unreachable!("a build without CUDA finds no GPU"),
    }
}

/// For a camera that isn't virtual: the GPU for its previews, what `system` says of it, and
/// its memory shared out, no camera's share reserved.
/// Where previews are made, as `compute` says the camera renders.
fn previews_of(compute: &Compute) -> Result<tetera_compute::Compute> {
    if compute.backend == "cuda" {
        tetera_compute::Compute::detect()
    } else {
        tetera_compute::Compute::cpu_only()
    }
}

/// `compute`'s pinned memory, for a camera's frame pools: none on the CPU.
fn pinned(compute: &tetera_compute::Compute) -> Option<Arc<dyn Allocator>> {
    #[cfg(feature = "cuda")]
    if let Some(gpu) = compute.cuda() {
        return Some(Arc::new(gpu.pinned_allocator()));
    }
    let _ = compute;
    None
}

fn previews_gpu(
    simulator: &SimulatorConfig,
) -> Result<(Compute, Option<tetera_compute::budget::VramBudgets>)> {
    Ok(match gpu(simulator)? {
        Found::Cpu(compute) => (compute, None),
        Found::Gpu {
            compute, budgets, ..
        } => (compute, Some(budgets)),
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// An instrument for tests: on the CPU, a tiny sensor, ten times as fast as real time.
    pub(crate) fn instrument() -> Instrument {
        Instrument::new(
            &SimulatorConfig {
                gpu: false,
                sensor: SensorSize::Tiny,
                clock_rate: 10.0,
                ..SimulatorConfig::default()
            },
            &ObjectivesConfig::default(),
        )
        .unwrap()
    }

    /// An instrument whose camera isn't the simulator's (P5.01a): the fake camera beside the
    /// virtual stage, on the CPU, at real time.
    pub(crate) fn fake() -> Instrument {
        Instrument::build(
            Devices {
                camera: CameraDriver::Fake,
                ..Devices::default()
            },
            &SimulatorConfig {
                gpu: false,
                ..SimulatorConfig::default()
            },
            &ObjectivesConfig::default(),
        )
        .unwrap()
    }

    #[test]
    fn a_camera_that_isnt_the_simulators_sits_beside_the_virtual_stage() {
        let i = Instrument::build(
            Devices {
                camera: CameraDriver::Fake,
                ..Devices::default()
            },
            &SimulatorConfig {
                gpu: false,
                sample: Some(Sample::default()),
                ..SimulatorConfig::default()
            },
            &ObjectivesConfig::default(),
        )
        .unwrap();
        assert_eq!(i.camera.capabilities().model, "Tetera fake camera");
        assert_eq!(i.devices().camera, CameraDriver::Fake);
        assert_eq!(
            i.previews.kind(),
            tetera_compute::BackendKind::Cpu,
            "as asked"
        );
        assert!(i.virtual_camera().is_none() && i.virtual_light().is_none());
        let stage = i.virtual_stage().expect("the virtual stage");
        assert!(Arc::ptr_eq(stage.clock(), &i.clock), "one clock");
        assert_eq!(i.clock.rate(), Rate::RealTime);
        assert_eq!(
            i.sample(),
            None,
            "no sample for a camera that can't see one"
        );
        assert_eq!(
            i.compute().sensor,
            [640, 480],
            "the fake camera's whole sensor"
        );
        assert_eq!(i.pixel_um, 2.4);
        let light = i.light.capabilities();
        assert_eq!(light.model, "A light set by hand");
        assert!(i.light.state(CHANNEL).unwrap().on, "taken to be on");
        let described = i.describe();
        assert_eq!(described["simulated"], false);
        assert_eq!(
            described["devices"],
            serde_json::json!({"camera": "fake", "stage": "virtual"})
        );
        let all = instrument();
        assert_eq!(all.devices(), Devices::default());
        assert_eq!(
            all.previews.kind(),
            tetera_compute::BackendKind::Cpu,
            "the previews where the camera renders"
        );
        assert!(all.virtual_camera().is_some() && all.virtual_light().is_some());
        assert_eq!(all.describe()["simulated"], true);
    }

    #[test]
    fn the_simulators_parts_are_refused_on_a_camera_that_isnt_its_saying_why() {
        let i = fake();
        let says = |e: Error, what: &str| {
            assert_eq!(e.kind(), tetera_core::ErrorKind::InvalidArgument, "{e}");
            assert_eq!(
                e.to_string(),
                format!("{what} needs the simulator's camera, and this camera is `fake`")
            );
        };
        says(i.load(Sample::default()).unwrap_err(), "a sample");
        says(
            i.load_target(TargetKind::Micrometer, None).unwrap_err(),
            "a calibration target",
        );
        says(i.unload().unwrap_err(), "taking the simulated slide away");
        let region = SlideRegion {
            x: [0.0, 10.0],
            y: [0.0, 10.0],
        };
        says(
            i.ground_truth(region, 5.0, false).unwrap_err(),
            "a ground truth",
        );
        assert_eq!((i.sample(), i.target()), (None, None));
    }

    #[test]
    fn the_devices_are_the_drivers_their_tables_name() {
        let named = Devices::from_tables(
            &CameraTable {
                driver: CameraDriver::Fake,
                ..CameraTable::default()
            },
            &StageTable::default(),
        );
        assert_eq!(
            (named.camera, named.stage),
            (CameraDriver::Fake, StageDriver::Virtual)
        );
        assert!(!named.all_virtual());
        let none = Devices::from_tables(&CameraTable::default(), &StageTable::default());
        assert!(none.all_virtual());
        assert_eq!(name(CameraDriver::Tucsen), "tucsen");
    }

    /// The session `tetera-tucsen` recorded of the camera opened, and closed.
    fn opened_session() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../tetera-tucsen/tests/sessions/opened.jsonl")
    }

    /// The instrument of `camera`'s table, beside the virtual stage, on the CPU, its profile
    /// in `profile`.
    fn opened(
        camera: &CameraTable,
        profile: &Path,
        simulator: SimulatorConfig,
    ) -> Result<Instrument> {
        Instrument::open(
            camera,
            &StageTable::default(),
            profile,
            &SimulatorConfig {
                gpu: false,
                ..simulator
            },
            &ObjectivesConfig::default(),
        )
    }

    #[test]
    fn the_tucsen_camera_is_opened_from_a_session_beside_the_virtual_stage() {
        let scratch = crate::tests::Scratch::new();
        let profile = scratch.0.join("profile");
        let table = CameraTable {
            driver: CameraDriver::Tucsen,
            session: Some(opened_session()),
            ..CameraTable::default()
        };
        let i = opened(&table, &profile, SimulatorConfig::default()).unwrap();
        let capabilities = i.camera.capabilities();
        assert_eq!(capabilities.model, "Tucsen MIChrome 20");
        assert_eq!(
            capabilities
                .modes
                .iter()
                .map(|m| (m.width, m.height))
                .collect::<Vec<_>>(),
            [(5472, 3648), (2736, 1824), (1824, 1216)]
        );
        assert_eq!(i.compute().sensor, [5472, 3648], "its whole sensor");
        assert_eq!(i.pixel_um, 2.4, "its sites'");
        assert_eq!(i.clock.rate(), Rate::RealTime);
        assert!(i.virtual_camera().is_none() && i.virtual_light().is_none());
        assert_eq!(i.light.capabilities().model, "A light set by hand");
        assert_eq!(
            i.describe()["devices"],
            serde_json::json!({"camera": "tucsen", "stage": "virtual"})
        );
        assert!(!profile.exists(), "a session played back writes no profile");
        // The fake and the virtual camera, by the same door.
        let fake = CameraTable {
            driver: CameraDriver::Fake,
            ..CameraTable::default()
        };
        let i = opened(&fake, &profile, SimulatorConfig::default()).unwrap();
        assert_eq!(i.camera.capabilities().model, "Tetera fake camera");
        let all = opened(
            &CameraTable::default(),
            &profile,
            SimulatorConfig {
                sensor: SensorSize::Tiny,
                ..SimulatorConfig::default()
            },
        )
        .unwrap();
        assert!(all.virtual_camera().is_some());
    }

    #[test]
    fn the_camera_table_is_checked_before_anything_opens() {
        let scratch = crate::tests::Scratch::new();
        let profile = scratch.0.join("profile");
        let refused = |table: CameraTable, simulator: SimulatorConfig| {
            let e = opened(&table, &profile, simulator).map(|_| ()).unwrap_err();
            (e.kind(), e.to_string())
        };
        let invalid = tetera_core::ErrorKind::InvalidArgument;
        let tucsen = |sdk: Option<PathBuf>, session: Option<PathBuf>| CameraTable {
            driver: CameraDriver::Tucsen,
            sdk,
            session,
        };
        assert_eq!(
            refused(
                CameraTable {
                    driver: CameraDriver::Fake,
                    sdk: Some("kit".into()),
                    ..CameraTable::default()
                },
                SimulatorConfig::default()
            ),
            (
                invalid,
                "`[camera]`'s `sdk` is the `tucsen` driver's, and the driver is `fake`".into()
            )
        );
        assert_eq!(
            refused(
                CameraTable {
                    session: Some(opened_session()),
                    ..CameraTable::default()
                },
                SimulatorConfig::default()
            ),
            (
                invalid,
                "`[camera]`'s `session` is the `tucsen` driver's, and the driver is `virtual`"
                    .into()
            )
        );
        let (kind, both) = refused(
            tucsen(Some("kit".into()), Some(opened_session())),
            SimulatorConfig::default(),
        );
        assert_eq!(kind, invalid);
        assert!(both.contains("both an `sdk` and a `session`"), "{both}");
        // The clock's rule first: nothing is opened, or the missing session would be said.
        let missing = scratch.0.join("missing.jsonl");
        let (kind, fast) = refused(
            tucsen(None, Some(missing.clone())),
            SimulatorConfig {
                clock_rate: 10.0,
                ..SimulatorConfig::default()
            },
        );
        assert_eq!(kind, invalid);
        assert!(
            fast.starts_with("the camera (`tucsen`) isn't the simulator's"),
            "{fast}"
        );
        let (kind, gone) = refused(
            tucsen(None, Some(missing.clone())),
            SimulatorConfig::default(),
        );
        assert_eq!(kind, tetera_core::ErrorKind::NotFound);
        assert!(gone.contains(&missing.display().to_string()), "{gone}");
        let empty = scratch.0.join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        let (kind, no_kit) = refused(
            tucsen(Some(empty.clone()), None),
            SimulatorConfig::default(),
        );
        assert_eq!(kind, tetera_core::ErrorKind::NotFound);
        assert_eq!(
            no_kit,
            format!(
                "`[camera]`'s `sdk`, `{}`, has no `libTUCam.so.1`: it names the `sdk` folder of \
                 Tucsen's Linux kit, which holds `libTUCam.so.1` and `libphxapi-x86_64.so`",
                empty.display()
            )
        );
        assert!(!profile.exists(), "nothing opened");
        // `build` leaves the Tucsen camera to `open`, which knows where it is.
        let e = Instrument::build(
            Devices {
                camera: CameraDriver::Tucsen,
                ..Devices::default()
            },
            &SimulatorConfig {
                gpu: false,
                ..SimulatorConfig::default()
            },
            &ObjectivesConfig::default(),
        )
        .unwrap_err();
        assert_eq!(e.kind(), invalid);
        assert_eq!(
            e.to_string(),
            "the camera's driver `tucsen` is opened as `[camera]` says, where its SDK or session is"
        );
    }

    #[test]
    fn with_a_device_that_isnt_virtual_the_clock_runs_at_real_time() {
        let with = |camera, simulator: SimulatorConfig| {
            Instrument::build(
                Devices {
                    camera,
                    ..Devices::default()
                },
                &SimulatorConfig {
                    gpu: false,
                    sensor: SensorSize::Tiny,
                    ..simulator
                },
                &ObjectivesConfig::default(),
            )
        };
        let rule = "the camera (`fake`) isn't the simulator's, so the clock runs at real time: \
                    the simulator's `clock_rate` 1, and not `stepped`";
        for simulator in [
            SimulatorConfig {
                clock_rate: 10.0,
                ..SimulatorConfig::default()
            },
            SimulatorConfig {
                clock_rate: 1.5,
                ..SimulatorConfig::default()
            },
            SimulatorConfig {
                stepped: true,
                ..SimulatorConfig::default()
            },
        ] {
            let e = with(CameraDriver::Fake, simulator.clone()).unwrap_err();
            assert_eq!(e.kind(), tetera_core::ErrorKind::InvalidArgument);
            assert_eq!(e.to_string(), rule);
            let all = with(CameraDriver::Virtual, simulator).unwrap();
            assert_ne!(
                all.clock.rate(),
                Rate::RealTime,
                "all virtual: as configured"
            );
        }
        let real = with(CameraDriver::Fake, SimulatorConfig::default()).unwrap();
        assert_eq!(real.clock.rate(), Rate::RealTime);
    }

    /// The same, on a clock that moves only when the test steps it.
    pub(crate) fn stepped() -> Instrument {
        Instrument::new(
            &SimulatorConfig {
                gpu: false,
                sensor: SensorSize::Tiny,
                stepped: true,
                ..SimulatorConfig::default()
            },
            &ObjectivesConfig::default(),
        )
        .unwrap()
    }

    #[test]
    fn the_instrument_is_made_as_its_configuration_says() {
        let i = instrument();
        assert_eq!(i.compute().backend, "cpu");
        assert_eq!(i.compute().sensor, [96, 72]);
        assert_eq!(i.sample(), Some(Sample::default()));
        let live = i.camera.config();
        assert_eq!(
            (live.mode, live.bit_depth),
            (LIVE_MODE, 8),
            "the binned live mode (D5)"
        );
        assert_eq!(
            i.objectives.fitted().map(|o| o.name).as_deref(),
            Some("20x")
        );
        assert!(
            i.virtual_light().unwrap().light().intensity > 0.0,
            "the light on"
        );
        let p = i.virtual_stage().unwrap().position();
        assert_eq!((p.x.um(), p.y.um(), p.z.um()), (2_000.0, 2_000.0, 1_002.0));
        assert!(format!("{i:?}").contains("cpu"));
    }

    #[test]
    fn a_sample_is_loaded_and_unloaded() {
        let i = instrument();
        // The first sample's surface is the truths', tilted about the start.
        let truths = SurfaceTruth::default();
        assert_eq!(i.surface(), Some(truths.surface([2_000.0, 2_000.0])));
        assert_eq!(i.truths().pivot_um, [2_000.0, 2_000.0]);
        assert_eq!(
            i.virtual_camera()
                .unwrap()
                .sample()
                .unwrap()
                .section()
                .surface,
            i.surface().unwrap()
        );
        let other = Sample {
            seed: 9,
            thickness: 3.5,
            folds: true,
            surface: None,
            pieces: Vec::new(),
        };
        i.load(other.clone()).unwrap();
        assert_eq!(i.sample(), Some(other.clone()));
        assert!(i.virtual_camera().unwrap().sample().is_some());
        i.unload().unwrap();
        assert_eq!(i.sample(), None);
        assert_eq!(i.virtual_camera().unwrap().sample(), None);
        assert_eq!(i.surface(), None);
        let thick = Sample {
            thickness: 9.0,
            ..other.clone()
        };
        assert!(thick.check().is_err());
        assert!(i.load(thick).is_err(), "a section 9 µm thick");
        assert_eq!(i.sample(), None, "nothing changed");
        // A sample of its own surface, and one too steep.
        let own = SurfaceTruth {
            tilt_um_per_mm: [-4.0, 1.5],
            ..SurfaceTruth::FLAT
        };
        let tilted = Sample {
            surface: Some(own),
            ..other.clone()
        };
        i.load(tilted.clone()).unwrap();
        assert_eq!(i.surface(), Some(own.surface([2_000.0, 2_000.0])));
        assert_eq!(
            i.virtual_camera()
                .unwrap()
                .sample()
                .unwrap()
                .section()
                .surface,
            i.surface().unwrap()
        );
        let steep = Sample {
            surface: Some(SurfaceTruth {
                tilt_um_per_mm: [0.0, 25.0],
                ..own
            }),
            ..other.clone()
        };
        assert!(steep.check().is_err());
        assert!(i.load(steep).is_err(), "too steep");
        assert_eq!(i.sample(), Some(tilted.clone()), "nothing changed");
        // A section in pieces (P3.09b″): the camera's sample is in them; too many, refused.
        let piece = |x: f64| PieceTruth {
            centre_um: [x, 2_000.0],
            radii_um: [600.0, 400.0],
        };
        let cut = Sample {
            pieces: vec![piece(1_000.0), piece(3_000.0)],
            ..other.clone()
        };
        i.load(cut.clone()).unwrap();
        assert_eq!(i.sample(), Some(cut));
        let seen = i.virtual_camera().unwrap().sample().unwrap();
        let centres: Vec<[f64; 2]> = seen
            .section()
            .pieces
            .as_slice()
            .iter()
            .map(|p| p.centre)
            .collect();
        assert_eq!(centres, [[1_000.0, 2_000.0], [3_000.0, 2_000.0]]);
        assert_eq!(seen.tissue(2_000.0, 2_000.0), 0.0, "glass between them");
        assert_eq!(seen.tissue(2_000.0, 5_000.0), 0.0, "glass beyond them");
        let many = Sample {
            pieces: vec![piece(0.0); 5],
            ..other
        };
        let why = many.check().unwrap_err();
        assert!(
            why.message().contains("a section in 5 pieces: at most 4"),
            "{why}"
        );
        assert!(i.load(many).is_err());
        let too_small = Sample {
            pieces: vec![PieceTruth {
                centre_um: [0.0, 0.0],
                radii_um: [100.0, 400.0],
            }],
            ..Sample::default()
        };
        assert!(too_small.check().is_err());
    }

    #[test]
    fn the_ground_truth_is_the_sample_the_camera_sees() {
        use crate::ground_truth::{SlideRegion, ground_truth};
        let i = Instrument::new(
            &SimulatorConfig {
                gpu: false,
                sensor: SensorSize::Tiny,
                clock_rate: 10.0,
                section_z: 990.0,
                ..SimulatorConfig::default()
            },
            &ObjectivesConfig::default(),
        )
        .unwrap();
        let region = SlideRegion {
            x: [1_500.0, 2_500.0],
            y: [1_800.0, 2_200.0],
        };
        let truth = |i: &Instrument| i.ground_truth(region, 100.0, true);
        // Its own surface, steep, so a truth from another surface is seen to be wrong.
        let own = SurfaceTruth {
            tilt_um_per_mm: [-4.0, 1.5],
            ..SurfaceTruth::default()
        };
        i.load(Sample {
            surface: Some(own),
            ..Sample::default()
        })
        .unwrap();
        let seen = i.virtual_camera().unwrap().sample().unwrap();
        assert_eq!(seen.section().surface, own.surface([2_000.0, 2_000.0]));
        let found = truth(&i).unwrap();
        assert_eq!(
            found,
            ground_truth(&seen, 990.0, region, 100.0, true).unwrap()
        );
        assert_eq!(found.size, [11, 5]);
        assert!(!found.nuclei.is_empty());
        let corner = found.lower_face_z_um[0];
        let expected = 990.0 + own.surface([2_000.0, 2_000.0]).height(1_500.0, 1_800.0);
        assert_eq!(corner, expected);
        assert!(
            corner > 991.0,
            "4 µm a mm down along x, from 500 µm before the pivot"
        );
        // None with a target on the stage, or nothing.
        i.load_target(TargetKind::Micrometer, Some([0.0, 0.0]))
            .unwrap();
        assert_eq!(
            truth(&i).unwrap_err().kind(),
            tetera_core::ErrorKind::NotFound
        );
        i.unload().unwrap();
        assert_eq!(
            truth(&i).unwrap_err().kind(),
            tetera_core::ErrorKind::NotFound
        );
    }

    #[test]
    #[cfg(feature = "cuda")]
    fn on_the_gpu_the_camera_takes_the_whole_sensor_within_its_budget() {
        if !tetera_compute::select::cuda_tests_enabled() {
            eprintln!("skipped: set TETERA_CUDA=1 to run CUDA tests");
            return;
        }
        let i = Instrument::new(
            &SimulatorConfig {
                clock_rate: 10.0,
                vram_mib: 512,
                ..SimulatorConfig::default()
            },
            &ObjectivesConfig::default(),
        )
        .unwrap();
        let c = i.compute();
        assert_eq!(c.backend, "cuda");
        let budgets = i.budgets.as_ref().expect("the GPU's budgets");
        assert_eq!(budgets.reserved(), 512 << 20, "the camera's 512 MiB");
        assert!(
            budgets.capacity() > budgets.reserved(),
            "room for compute jobs"
        );
        assert_eq!(c.sensor, [5_472, 3_648]);
        assert!(
            c.device.is_some() && c.memory.is_some() && c.reason.is_none(),
            "{c:?}"
        );
        // A frame on the GPU, its tiles taken from the budget: the whole sensor, binned 2 × 2
        // for the live view (D5).
        let frame = i.camera.snap(std::time::Duration::from_secs(10)).unwrap();
        assert_eq!(
            (frame.layout().width, frame.layout().height),
            (2_736, 1_824)
        );
    }

    #[test]
    fn a_real_cameras_pools_are_pinned_where_the_previews_are_on_the_gpu() {
        let cpu = Compute {
            backend: "cpu".into(),
            device: None,
            memory: None,
            compute_capability: None,
            driver_cuda: None,
            reason: Some("asked for".into()),
            sensor: [0, 0],
        };
        let previews = previews_of(&cpu).unwrap();
        assert!(pinned(&previews).is_none(), "on the CPU, the host's memory");
        #[cfg(feature = "cuda")]
        {
            assert!(previews.cuda().is_none());
            if !tetera_compute::select::cuda_tests_enabled() {
                eprintln!("skipped: set TETERA_CUDA=1 to run CUDA tests");
                return;
            }
            let gpu = Compute {
                backend: "cuda".into(),
                ..cpu
            };
            let previews = previews_of(&gpu).unwrap();
            assert!(previews.cuda().is_some(), "the previews on the GPU");
            let allocator = pinned(&previews).expect("the GPU's pinned memory");
            let buffer = allocator.allocate(8_192).unwrap();
            assert_eq!(buffer.bytes().len(), 8_192);
            assert!(buffer.bytes().iter().all(|&b| b == 0), "zeroed");
        }
    }

    #[test]
    fn the_white_balance_follows_the_lights_colour_temperature() {
        let i = instrument();
        let warm = i.white_balance();
        assert_eq!(warm[1], 1.0, "green is the reference");
        assert!(warm[2] > 1.5, "a warm light: {warm:?}");
        // White glass comes out white: each colour's light, through its row of the crosstalk
        // and its quantum efficiency, times its gain, the same.
        let light = blackbody(DEFAULT_KELVIN as f32);
        let m = i.truths().truths.crosstalk;
        let qe = SensorModel::default().quantum_efficiency;
        let seen: Vec<f64> = (0..3)
            .map(|c| {
                let l: f64 = (0..3).map(|k| m[c][k] * f64::from(light[k])).sum();
                l * f64::from(qe[c]) * warm[c]
            })
            .collect();
        assert!(
            seen.iter().all(|v| (v / seen[1] - 1.0).abs() < 1e-9),
            "{seen:?}"
        );
        // Through an ideal sensor, red needs less than green under a warm light: the
        // crosstalk lends red some of green's.
        let ideal = Instrument::new(
            &SimulatorConfig {
                gpu: false,
                sensor: SensorSize::Tiny,
                truths: Truths::ideal(),
                ..SimulatorConfig::default()
            },
            &ObjectivesConfig::default(),
        )
        .unwrap()
        .white_balance();
        assert!(ideal[0] < 1.0 && ideal[0] < warm[0], "{ideal:?} {warm:?}");
        i.light
            .set(
                CHANNEL,
                LightState {
                    on: true,
                    intensity: 1.0,
                    colour_temperature_k: Some(6_500.0),
                },
            )
            .unwrap();
        let cool = i.white_balance();
        assert!(cool[0] > warm[0] && cool[2] < warm[2], "{cool:?}");
        // A camera that isn't the simulator's: none of its model, unbalanced (P5.03c″).
        assert_eq!(fake().white_balance(), [1.0; 3]);
    }

    #[test]
    fn a_configuration_it_cannot_make_is_refused() {
        let none_fitted = Instrument::new(
            &SimulatorConfig {
                gpu: false,
                sensor: SensorSize::Tiny,
                sample: None,
                ..SimulatorConfig::default()
            },
            &ObjectivesConfig {
                fitted: None,
                ..ObjectivesConfig::default()
            },
        )
        .unwrap();
        assert_eq!(none_fitted.sample(), None);
        assert_eq!(none_fitted.virtual_camera().unwrap().sample(), None);
        assert!(none_fitted.objectives.fitted().is_none());
        for (simulator, objectives) in [
            (
                SimulatorConfig {
                    clock_rate: 0.0,
                    ..SimulatorConfig::default()
                },
                ObjectivesConfig::default(),
            ),
            (
                SimulatorConfig::default(),
                ObjectivesConfig {
                    fitted: Some("7x".into()),
                    ..ObjectivesConfig::default()
                },
            ),
            (
                SimulatorConfig::default(),
                ObjectivesConfig {
                    catalogue: Some("/nowhere/objectives.toml".into()),
                    ..ObjectivesConfig::default()
                },
            ),
        ] {
            let simulator = SimulatorConfig {
                gpu: false,
                sensor: SensorSize::Tiny,
                ..simulator
            };
            assert!(
                Instrument::new(&simulator, &objectives).is_err(),
                "{simulator:?} {objectives:?}"
            );
        }
        for (size, gpu, expected) in [
            (SensorSize::Auto, true, (5_472, 3_648)),
            (SensorSize::Auto, false, (912, 608)),
            (SensorSize::Full, false, (5_472, 3_648)),
            (SensorSize::Small, true, (912, 608)),
            (SensorSize::Tiny, true, (96, 72)),
        ] {
            let s = size.sensor(gpu);
            assert_eq!((s.width, s.height), expected, "{size:?} {gpu}");
        }
    }

    #[test]
    fn truths_the_simulator_cannot_take_are_refused() {
        assert!(Truths::default().check().is_ok() && Truths::ideal().check().is_ok());
        assert_eq!(Truths::ideal().surface, SurfaceTruth::FLAT, "ideal is flat");
        assert_ne!(
            Truths::default().surface,
            SurfaceTruth::FLAT,
            "on by default"
        );
        let edge = Truths {
            mounting_angle_deg: -45.0,
            magnification: [("5x".to_string(), 0.51), ("10x".to_string(), 1.99)]
                .into_iter()
                .collect(),
            hot_fraction: 1.0,
            ..Truths::ideal()
        };
        assert!(edge.check().is_ok(), "at their limits");
        let with = |change: &dyn Fn(&mut Truths)| {
            let mut t = Truths::default();
            change(&mut t);
            t
        };
        let magnified = |m: f64| {
            with(&move |t: &mut Truths| {
                t.magnification.insert("10x".into(), m);
            })
        };
        for (what, truths) in [
            ("an angle past 45°", with(&|t| t.mounting_angle_deg = 46.0)),
            (
                "an angle of no number",
                with(&|t| t.mounting_angle_deg = f64::NAN),
            ),
            ("twice the magnification", magnified(2.0)),
            ("half of it", magnified(0.5)),
            ("a magnification of no number", magnified(f64::NAN)),
            ("a negative offset", with(&|t| t.offset_e = -1.0)),
            (
                "an infinite response",
                with(&|t| t.response = f64::INFINITY),
            ),
            (
                "a negative hot dark current",
                with(&|t| t.hot_dark_current = -1.0),
            ),
            ("more than every pixel hot", with(&|t| t.hot_fraction = 1.1)),
            ("fewer than none hot", with(&|t| t.hot_fraction = -0.1)),
            ("a negative crosstalk", with(&|t| t.crosstalk[0][1] = -0.01)),
            (
                "an infinite crosstalk",
                with(&|t| t.crosstalk[2][2] = f64::INFINITY),
            ),
            ("a negative backlash", with(&|t| t.stage_backlash_um = -0.1)),
            (
                "a backlash of 1 mm",
                with(&|t| t.stage_backlash_um = 1_000.0),
            ),
            (
                "a move's error of no number",
                with(&|t| t.stage_move_um = f64::NAN),
            ),
            (
                "a surface too steep",
                with(&|t| t.surface.tilt_um_per_mm = [-20.5, 0.0]),
            ),
            ("a surface too bowed", with(&|t| t.surface.bow_um = 25.0)),
            ("a bow too narrow", with(&|t| t.surface.bow_width_mm = 0.5)),
            (
                "a bow's centre of no number",
                with(&|t| t.surface.bow_centre_um = [f64::NAN, 0.0]),
            ),
        ] {
            assert!(truths.check().is_err(), "{what}");
        }
        // The instrument refuses them too.
        assert!(
            Instrument::new(
                &SimulatorConfig {
                    gpu: false,
                    sensor: SensorSize::Tiny,
                    truths: with(&|t| t.offset_e = -1.0),
                    ..SimulatorConfig::default()
                },
                &ObjectivesConfig::default(),
            )
            .is_err()
        );
    }

    #[test]
    fn the_stage_errs_by_the_truths_and_not_under_ideal() {
        let stage = |truths: Truths| {
            let i = Instrument::new(
                &SimulatorConfig {
                    gpu: false,
                    sensor: SensorSize::Tiny,
                    stepped: true,
                    truths,
                    ..SimulatorConfig::default()
                },
                &ObjectivesConfig::default(),
            )
            .unwrap();
            let start = i.virtual_stage().unwrap().position();
            let to = StagePos::new(Um(start.x.um() + 50.0), start.y, start.z);
            i.stage.move_to(to, None).unwrap();
            let later = tetera_core::Clock::now(i.virtual_stage().unwrap().clock().as_ref())
                .saturating_add(std::time::Duration::from_secs(60));
            (
                i.virtual_stage().unwrap().config().errors,
                to,
                i.virtual_stage().unwrap().truth_at(later),
            )
        };
        let (errors, to, truth) = stage(Truths::default());
        assert_eq!(
            (errors.backlash_um, errors.move_um),
            (2.0, 0.2),
            "on by default, small"
        );
        assert_ne!(truth, to);
        assert!((truth.x.um() - to.x.um() + 1.0).abs() < 1.0, "{truth:?}");
        // The same seed, the same error.
        assert_eq!(stage(Truths::default()).2, truth);
        let (errors, to, truth) = stage(Truths::ideal());
        assert_eq!((errors.backlash_um, errors.move_um), (0.0, 0.0));
        assert_eq!(truth, to);
    }

    #[test]
    fn the_truths_make_the_sensors_fixed_pattern_and_crosstalk() {
        let s = Truths::default().sensor();
        assert_eq!(
            s.fixed,
            FixedPattern {
                offset: 3.0,
                response: 0.01,
                hot_fraction: 2e-4,
                hot_dark_current: 40_000.0,
            }
        );
        assert_eq!(s.crosstalk[0], [0.82, 0.15, 0.03]);
        assert_eq!(s.crosstalk[2], [0.03, 0.17, 0.80]);
        assert_eq!(
            s.quantum_efficiency,
            SensorModel::default().quantum_efficiency
        );
        assert_eq!(
            Truths::ideal().sensor(),
            SensorModel::default(),
            "an ideal one, as before P1.18a"
        );
    }

    #[test]
    fn a_target_goes_where_it_is_asked_and_nowhere_else() {
        let i = instrument();
        assert_eq!(i.target(), None);
        let at = i
            .load_target(TargetKind::ColourChart, Some([1_500.0, 2_500.0]))
            .unwrap();
        assert_eq!(at.centre, [1_500.0, 2_500.0]);
        assert_eq!(i.target(), Some(at));
        for c in [[f64::NAN, 0.0], [0.0, f64::INFINITY]] {
            assert!(
                i.load_target(TargetKind::Micrometer, Some(c)).is_err(),
                "{c:?}"
            );
        }
        assert_eq!(i.target(), Some(at), "the chart still there");
        assert_eq!(i.virtual_camera().unwrap().target(), Some(at.target()));
    }
}
