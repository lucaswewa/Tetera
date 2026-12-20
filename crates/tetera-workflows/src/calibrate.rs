//! Calibration's routines on the instrument (P1.18b, ADR-0023): the master dark, the master
//! flat, the pixel's size and the camera's rotation, and white balance and the colour matrix,
//! each finding one part of the calibration model from frames alone. The behaviour spec is in
//! P1.18a's notes.
//!
//! Each takes its frames by snapping, the live stream stopped and, after, started again as it
//! was; and leaves the instrument as it found it, whatever happens: the light, the focus, the
//! stage, the camera.

use crate::autofocus::depth_of_field;
use crate::capture::restore;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tetera_acquire::FrameBus;
use tetera_core::frame::format::Channel;
use tetera_core::{Error, FrameMeta, Result, StagePos, Um};
use tetera_hal::camera::{Camera, CameraConfig, FrameSink};
use tetera_hal::illumination::Illumination;
use tetera_hal::objective::Objective;
use tetera_hal::stage::{Stage, StageReading};
use tetera_imaging::colorimetry::delta_e00_srgb;
use tetera_imaging::correct::{DarkLibrary, FlatField, GAIN_ONE, MasterDark};
use tetera_imaging::fit::{RootPolynomial, apply, ccm, similarity};
use tetera_imaging::grid::{Grid, grid};
use tetera_imaging::register::{Plane, register};
use tetera_imaging::{Mosaic, MosaicLayout};

/// How long a snap may take.
const SNAP: Duration = Duration::from_secs(10);

/// How long a move may take to end.
const MOVE: Duration = Duration::from_secs(10);

/// How long after the stage reports itself still a frame is taken: on a real stage, it rings.
pub const SETTLE: Duration = Duration::from_millis(50);

/// Frames a master averages, when not asked.
pub const FRAMES: u32 = 16;

/// A master flat's focus, depths of field above the sample's, when not asked: dust on the
/// glass blurs away.
pub const DEFOCUS: f64 = 3.0;

/// How far above its camera's black level a dark's frame may be, a share of full scale: a
/// light left on, or a lens not capped, is far more (Q104, P5.04a).
pub const DARK_LIMIT: f64 = 0.01;

/// The flat's brightest colour's mean less its dark, a share of full scale: within it, or the
/// exposure or the light is changed first (P5.04a). The brightest, as a lamp's colours differ:
/// beside the MIChrome 20, green four times red and five times blue.
pub const FLAT_LEVEL: (f64, f64) = (0.4, 0.8);

/// A site this near full scale is saturated, a share of it: the MIChrome 20's 16 bits stop
/// short of their last count (P5.03b′).
pub const SATURATION: f64 = 0.995;

/// The share of a flat's frame's sites that may be saturated.
pub const SATURATED: f64 = 0.001;

/// How far the stage moves the slide for a flat's second place, along x, µm, when it can:
/// dust on the slide moves with it, dust on the optics doesn't (P5.04a).
pub const SECOND_PLACE_UM: f64 = 1_000.0;

/// How much a site's neighbourhood may differ between a flat's two places, a share of its
/// colour's mean, before it is taken for dust that moved with the slide.
pub const MOVED: f64 = 0.03;

/// A site's neighbourhood, for [`MOVED`]: the sites of its own colour this many either side,
/// 5 × 5 of them. The camera's noise averages away over it, a few percent a frame at each
/// site of a dim colour, and dust, many sites across, doesn't (P5.04a).
pub const MOVED_SPAN: usize = 2;

/// The share of the field that may move with the slide: more, and the slide is too dirty to
/// flatten with.
pub const MOVED_MOST: f64 = 0.05;

/// How much a colour's level may differ between a flat's two places, a share: more, and the
/// light changed between them.
pub const LIGHT_CHANGED: f64 = 0.05;

/// The cells a flat's uniformity is judged over, sites each way.
pub const CELL: usize = 32;

/// How far above the median a hot pixel is, in σ, σ the interquartile range over 1.349.
pub const HOT_SIGMA: f64 = 10.0;

/// The least peak, against the next highest, a move's registration is trusted at: an
/// unrelated scene's is about 1.
pub const MIN_RATIO: f64 = 2.0;

/// The side of a patch's square its colour is measured over, µm, when not asked.
pub const MEASURED_UM: f64 = 100.0;

/// How far below a place the pixel's size reaches it from, in x and y, µm: past any backlash a
/// stage like this has.
pub const APPROACH_UM: f64 = 20.0;

/// A checkerboard's diagonals must each stand this many times over the median of their ring
/// of the spectrum, or no grid is seen (P5.04b).
pub const GRID_STRENGTH: f64 = 100.0;

/// The fewest of a diagonal's periods across the green image's shorter side.
pub const GRID_PERIODS: f64 = 8.0;

/// A diagonal's shortest period, the green image's pixels: a fold of its sampling is at 2.
pub const GRID_FINEST: f64 = 4.0;

/// How much the two diagonals' periods may differ, a share: pixels are square.
pub const GRID_SQUARE: f64 = 0.01;

/// How far from 90° apart the two diagonals may be, degrees.
pub const GRID_RIGHT: f64 = 0.5;

/// The least variation a frame's green image must have over its shading, a share of it: an
/// even one, saturated or dark, has nothing to measure.
pub const GRID_EVEN: f64 = 1e-3;

/// What calibration works with.
pub struct CalibrationRig<'a> {
    /// The camera.
    pub camera: &'a dyn Camera,
    /// The stage.
    pub stage: &'a dyn Stage,
    /// The light.
    pub light: &'a dyn Illumination,
    /// The light's channel to turn off for a dark.
    pub channel: &'a str,
    /// The frame bus, to restart the live view into without `live`.
    pub bus: &'a Arc<FrameBus>,
    /// Where the live view's frames go, to restart it after.
    pub live: Option<Arc<dyn FrameSink>>,
    /// The objective fitted.
    pub objective: Option<Objective>,
    /// The sensor's pixel pitch, µm.
    pub sensor_pixel_um: f64,
}

impl CalibrationRig<'_> {
    fn objective(&self, what: &str) -> Result<&Objective> {
        self.objective
            .as_ref()
            .ok_or_else(|| Error::invalid_argument(format!("{what} needs an objective fitted")))
    }

    /// `work` with the live stream stopped, the camera's configuration and stream back as they
    /// were after, whatever happened.
    fn stopped<T>(&self, work: impl FnOnce(&CameraConfig) -> Result<T>) -> Result<T> {
        let before = self.camera.config();
        let streaming = self.camera.is_streaming();
        if streaming {
            self.camera.stop()?;
        }
        let done = work(&before);
        let back = restore(
            self.camera,
            &before,
            streaming,
            self.live.as_ref(),
            self.bus,
        );
        let done = done?;
        back?;
        Ok(done)
    }

    /// The stage at `to`, still, and its report.
    fn go(&self, to: StagePos) -> Result<StageReading> {
        self.stage.move_to(to, None)?;
        self.stage.wait(MOVE)
    }

    /// The stage at `to`, reached from [`APPROACH_UM`] below it in x and y: so that every
    /// place is reached the same way, and the stage's backlash is the same at each (P3.02e).
    fn approach(&self, to: StagePos) -> Result<StageReading> {
        let short = |v: Um| Um(v.um() - APPROACH_UM);
        self.go(StagePos::new(short(to.x), short(to.y), to.z))?;
        self.go(to)
    }

    /// A frame taken a settle after the stage reported itself still: its mosaic and metadata.
    fn settled(&self) -> Result<(Mosaic, FrameMeta)> {
        std::thread::sleep(SETTLE);
        let frame = self.camera.snap(SNAP)?;
        Ok((Mosaic::from_frame(&frame)?, frame.meta().clone()))
    }

    /// A sensor pixel at the sample through the objective, nominally, µm, and a frame's of
    /// `layout`: a binned mode's pixels are larger.
    fn nominal(&self, objective: &Objective, layout: &MosaicLayout) -> (f64, f64) {
        let pixel = self.sensor_pixel_um / objective.magnification;
        let whole = self
            .camera
            .capabilities()
            .modes
            .first()
            .map_or(layout.width, |m| m.width);
        (pixel, pixel * f64::from(whole) / f64::from(layout.width))
    }
}

/// `n` frames' mean, site by site, from `take`, each checked against the first's layout.
fn mean_of(
    n: u32,
    mut take: impl FnMut() -> Result<(Mosaic, FrameMeta)>,
    step: &mut dyn FnMut(u32) -> Result<()>,
) -> Result<(Vec<f64>, MosaicLayout, FrameMeta)> {
    if n == 0 {
        return Err(Error::invalid_argument("a master of no frames"));
    }
    let (first, meta) = take()?;
    let layout = *first.layout();
    let mut sum: Vec<f64> = first.sites().iter().map(|v| f64::from(*v)).collect();
    step(1)?;
    for k in 1..n {
        let (next, _) = take()?;
        if next.layout() != &layout {
            return Err(Error::internal("the camera's frames changed their layout"));
        }
        for (s, v) in sum.iter_mut().zip(next.sites()) {
            *s += f64::from(*v);
        }
        step(k + 1)?;
    }
    for s in &mut sum {
        *s /= f64::from(n);
    }
    Ok((sum, layout, meta))
}

/// Site values rounded and clamped into `layout`'s range, as a mosaic.
fn rounded(values: &[f64], layout: MosaicLayout) -> Result<Mosaic> {
    let max = f64::from(layout.max());
    Mosaic::new(
        layout,
        values
            .iter()
            .map(|v| v.round().clamp(0.0, max) as u16)
            .collect(),
    )
}

/// The `q`th quantile of `values`, by selection.
fn quantile(values: &mut [f64], q: f64) -> f64 {
    let k = ((values.len() - 1) as f64 * q).round() as usize;
    let (_, v, _) = values.select_nth_unstable_by(k, f64::total_cmp);
    *v
}

/// The colour of site (`x`, `y`): 0 red, 1 green, 2 blue.
fn colour_at(layout: &MosaicLayout, x: usize, y: usize) -> usize {
    match layout.pattern.channel_at(x as u32, y as u32) {
        Channel::Red => 0,
        Channel::GreenOnRed | Channel::GreenOnBlue => 1,
        Channel::Blue => 2,
    }
}

/// Each colour's mean over sites `x0..x1` × `y0..y1`.
fn colour_means(
    values: &[f64],
    layout: &MosaicLayout,
    (x0, x1): (usize, usize),
    (y0, y1): (usize, usize),
) -> [f64; 3] {
    let w = layout.width as usize;
    let mut sum = [0.0f64; 3];
    let mut count = [0u32; 3];
    for y in y0..y1 {
        for x in x0..x1 {
            let c = colour_at(layout, x, y);
            sum[c] += values[y * w + x];
            count[c] += 1;
        }
    }
    [0, 1, 2].map(|c| sum[c] / f64::from(count[c].max(1)))
}

/// Each colour's mean over the square `half` sites either side of the middle of `values`,
/// a mosaic of `layout`.
fn central(values: &[f64], layout: &MosaicLayout, half: usize) -> [f64; 3] {
    let (w, h) = (layout.width as usize, layout.height as usize);
    colour_means(
        values,
        layout,
        (w / 2 - half, w / 2 + half),
        (h / 2 - half, h / 2 + half),
    )
}

/// A frame less its dark, site by site, and divided by `flat` if given.
fn corrected(mosaic: &Mosaic, dark: &MasterDark, flat: Option<&FlatField>) -> Result<Vec<f64>> {
    if dark.mosaic.layout() != mosaic.layout() {
        return Err(Error::invalid_argument(
            "the dark's layout isn't the frame's",
        ));
    }
    let gains = match flat {
        Some(f) if f.layout() == mosaic.layout() => Some(f.gains()),
        Some(_) => {
            return Err(Error::invalid_argument(
                "the flat's layout isn't the frame's",
            ));
        }
        None => None,
    };
    Ok(mosaic
        .sites()
        .iter()
        .zip(dark.mosaic.sites())
        .enumerate()
        .map(|(k, (v, d))| {
            let less = f64::from(*v) - f64::from(*d);
            gains.map_or(less, |g| less * f64::from(g[k]) / f64::from(GAIN_ONE))
        })
        .collect())
}

/// What a master dark is asked for.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct DarkRequest {
    /// Frames averaged: 16 when not given.
    pub frames: Option<u32>,
    /// The camera's configurations, a master of each: when not given, the live view's, and
    /// each of the camera's modes' at its deepest bits at the live view's exposure and gain,
    /// the whole sensor first, so that a workflow's frame, binned or not, has its dark
    /// (P3.09a, P5.04a); each once.
    pub configurations: Option<Vec<CameraConfig>>,
}

/// What a master dark found.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DarkReport {
    /// The camera's configuration it was taken at.
    pub config: CameraConfig,
    /// Frames averaged.
    pub frames: u32,
    /// The master's mean level, counts.
    pub mean: f64,
    /// Its sites' spread, counts rms.
    pub spread: f64,
    /// Its sites' median, counts.
    pub median: f64,
    /// σ, its interquartile range over 1.349, counts.
    pub sigma: f64,
    /// The hot pixels it found, 10 σ or more above the median: column and row.
    pub hot: Vec<[u32; 2]>,
    /// The black level its camera says its frames have, counts.
    pub black: f64,
    /// Its median less that: the black level's offset measured, not assumed (P5.04a), counts.
    pub offset: f64,
    /// Its first frame's mean above the black level, a share of full scale: under
    /// [`DARK_LIMIT`], or it was refused.
    pub level: f64,
}

/// The master darks, and what each found.
#[derive(Debug, Clone, PartialEq)]
pub struct DarkResult {
    /// The masters, one a configuration.
    pub darks: Vec<MasterDark>,
    /// What each found.
    pub reports: Vec<DarkReport>,
    /// How long it took, s.
    pub seconds: f64,
}

/// Master darks: each configuration's frames with the light off, averaged. The light is
/// turned back as it was, whatever happens. A light set by hand is only told, so each
/// configuration's first frame is checked against the camera's black level, and refused if it
/// is lit (Q104).
pub fn master_dark(
    rig: &CalibrationRig<'_>,
    request: &DarkRequest,
    step: &mut dyn FnMut(f64, &str) -> Result<()>,
) -> Result<DarkResult> {
    let began = Instant::now();
    let n = request.frames.unwrap_or(FRAMES);
    let light = rig.light.state(rig.channel)?;
    rig.light.set(
        rig.channel,
        tetera_core::frame::meta::LightState { on: false, ..light },
    )?;
    let taken = rig.stopped(|live| {
        let configurations = request.configurations.clone().unwrap_or_else(|| {
            let capabilities = rig.camera.capabilities();
            let each = capabilities.modes.iter().filter_map(|m| {
                Some(CameraConfig {
                    mode: m.id,
                    bit_depth: capabilities.deepest(m.id).ok()?,
                    roi: None,
                    binning: Default::default(),
                    ..live.clone()
                })
            });
            // The live view's may be one of them already: a master of each once.
            std::iter::once(live.clone())
                .chain(each.filter(|c| c != live))
                .collect()
        });
        let total = f64::from(n) * configurations.len() as f64;
        let mut darks = Vec::new();
        let mut reports = Vec::new();
        for (i, config) in configurations.iter().enumerate() {
            rig.camera.configure(config)?;
            let done = i as f64 * f64::from(n);
            let mut level = None;
            let (mean, layout, meta) = mean_of(
                n,
                || {
                    let frame = rig.camera.snap(SNAP)?;
                    let mosaic = Mosaic::from_frame(&frame)?;
                    if level.is_none() {
                        level = Some(dark_check(&mosaic, frame.meta())?);
                    }
                    Ok((mosaic, frame.meta().clone()))
                },
                &mut |k| step((done + f64::from(k)) / total, "a dark frame"),
            )?;
            let mosaic = rounded(&mean, layout)?;
            let mut report = dark_report(config, n, &mosaic);
            report.black = f64::from(meta.black_level);
            report.offset = report.median - report.black;
            report.level = level.unwrap_or_default();
            reports.push(report);
            darks.push(MasterDark {
                exposure: meta.exposure,
                gain: meta.gain,
                mode: meta.mode,
                binning: meta.binning,
                mosaic,
            });
        }
        Ok((darks, reports))
    });
    let back = rig.light.set(rig.channel, light);
    let (darks, reports) = taken?;
    back?;
    Ok(DarkResult {
        darks,
        reports,
        seconds: began.elapsed().as_secs_f64(),
    })
}

/// A dark's frame's mean above the black level `meta` says, a share of full scale; refused
/// over [`DARK_LIMIT`], as the light is on or the lens open.
fn dark_check(mosaic: &Mosaic, meta: &FrameMeta) -> Result<f64> {
    let sites = mosaic.sites();
    let mean = sites.iter().map(|v| f64::from(*v)).sum::<f64>() / sites.len().max(1) as f64;
    let level = (mean - f64::from(meta.black_level)) / f64::from(mosaic.layout().max());
    if level > DARK_LIMIT {
        return Err(Error::invalid_argument(format!(
            "the dark at {:.1} % of full scale above the camera's black level: a dark is under {:.0} %; switch the light off, or cap the lens, and take it again",
            100.0 * level,
            100.0 * DARK_LIMIT
        )));
    }
    Ok(level)
}

/// What a master dark says of itself.
fn dark_report(config: &CameraConfig, frames: u32, mosaic: &Mosaic) -> DarkReport {
    let values: Vec<f64> = mosaic.sites().iter().map(|v| f64::from(*v)).collect();
    let n = values.len() as f64;
    let mean = values.iter().sum::<f64>() / n;
    let spread = (values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n).sqrt();
    let mut sorted = values.clone();
    let median = quantile(&mut sorted, 0.5);
    let sigma = (quantile(&mut sorted, 0.75) - quantile(&mut sorted, 0.25)) / 1.349;
    let w = mosaic.layout().width as usize;
    let hot = values
        .iter()
        .enumerate()
        // A count's rounding has a σ of 1/√12 of a count: an 8-bit master's quartiles can meet.
        .filter(|(_, v)| **v >= median + HOT_SIGMA * sigma.max(1.0 / 12f64.sqrt()))
        .map(|(k, _)| [(k % w) as u32, (k / w) as u32])
        .collect();
    DarkReport {
        config: config.clone(),
        frames,
        mean,
        spread,
        median,
        sigma,
        hot,
        black: 0.0,
        offset: median,
        level: 0.0,
    }
}

/// What a master flat is asked for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct FlatRequest {
    /// Frames averaged: 16 when not given.
    pub frames: Option<u32>,
    /// The focus above the sample's, depths of field: 3 when not given.
    pub defocus: Option<f64>,
}

/// How even a frame of the blank field is: each colour's worst cell, `CELL` sites square,
/// against that colour's mean over the frame, a share.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Uniformity {
    /// Divided by the flat: red's, green's and blue's.
    pub corrected: [f64; 3],
    /// Not.
    pub uncorrected: [f64; 3],
}

/// What a master flat found.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FlatReport {
    /// The camera's configuration it was taken at.
    pub config: CameraConfig,
    /// Frames averaged.
    pub frames: u32,
    /// The frames' mean, a share of full scale.
    pub level: f64,
    /// How far above focus they were taken, µm.
    pub defocus_um: f64,
    /// The stage's z they were taken at, µm.
    pub z_um: f64,
    /// A new frame of the blank field, in focus, with and without it.
    pub uniformity: Uniformity,
    /// Each place's brightest colour's mean less the dark, a share of full scale (P5.04a).
    pub levels: [f64; 2],
    /// The share of the field that moved with the slide between them, left out.
    pub moved: f64,
    /// Whether the person moved the slide, rather than the stage.
    pub by_hand: bool,
}

/// A master flat, and what it found.
#[derive(Debug, Clone, PartialEq)]
pub struct FlatResult {
    /// The flat.
    pub flat: FlatField,
    /// The frames' mean less its dark, the flat's master, for a calibration set to keep.
    pub master: Mosaic,
    /// What it found.
    pub report: FlatReport,
    /// How long it took, s.
    pub seconds: f64,
}

/// A flat's frames at one place, less their dark (P5.04a): its master when combined with
/// another place's.
#[derive(Debug, Clone, PartialEq)]
pub struct FlatPlace {
    /// The frames' mean less the dark, site by site.
    pub less: Vec<f64>,
    /// Their layout.
    pub layout: MosaicLayout,
    /// The camera's configuration they were taken at.
    pub config: CameraConfig,
    /// The frames averaged.
    pub frames: u32,
    /// Their brightest colour's mean less the dark, a share of full scale.
    pub level: f64,
    /// How far above focus they were taken, µm.
    pub defocus_um: f64,
    /// The stage's z they were taken at, µm.
    pub z_um: f64,
}

/// Where a flat's second place comes from (P5.04a).
#[derive(Debug, Clone, PartialEq)]
pub enum Second {
    /// The stage moves the slide by `[dx, dy]` µm, and back: the simulator's camera's, or a
    /// stage that carries the slide.
    Stage([f64; 2]),
    /// The person moved the slide since this, its first place, was taken.
    Moved(Box<FlatPlace>),
}

/// A flat's frames at the place the slide is now: the focus moved up `request`'s depths of
/// field, its frames averaged, the first checked for its level and saturation, less their
/// master dark from `darks`, and the focus back.
pub fn flat_place(
    rig: &CalibrationRig<'_>,
    request: &FlatRequest,
    darks: &DarkLibrary,
    step: &mut dyn FnMut(f64, &str) -> Result<()>,
) -> Result<FlatPlace> {
    let (n, defocus_um) = flat_asked(rig, request)?;
    rig.stopped(|config| at_place(rig, config, n, defocus_um, darks, step))
}

/// The frames a flat averages, and how far above focus, µm: refused without an objective or
/// for a defocus below 0.
fn flat_asked(rig: &CalibrationRig<'_>, request: &FlatRequest) -> Result<(u32, f64)> {
    let objective = rig.objective("a master flat")?;
    let depths = request.defocus.unwrap_or(DEFOCUS);
    if !(depths.is_finite() && depths >= 0.0) {
        return Err(Error::invalid_argument(format!(
            "a flat {depths} depths of field above focus: 0 or more"
        )));
    }
    let defocus_um = depths
        * depth_of_field(
            objective.magnification,
            objective.numerical_aperture,
            rig.sensor_pixel_um,
        );
    Ok((request.frames.unwrap_or(FRAMES), defocus_um))
}

/// [`flat_place`]'s work, the live view stopped, the camera at `config`.
fn at_place(
    rig: &CalibrationRig<'_>,
    config: &CameraConfig,
    n: u32,
    defocus_um: f64,
    darks: &DarkLibrary,
    step: &mut dyn FnMut(f64, &str) -> Result<()>,
) -> Result<FlatPlace> {
    let focus = rig.stage.reading()?.position;
    let above = StagePos::new(focus.x, focus.y, Um(focus.z.um() + defocus_um));
    let taken = rig.go(above).and_then(|_| {
        let mut checked = false;
        mean_of(
            n,
            || {
                let (mosaic, meta) = rig.settled()?;
                if !checked {
                    level_check(&mosaic, darks.select(&meta, mosaic.layout())?)?;
                    checked = true;
                }
                Ok((mosaic, meta))
            },
            &mut |k| step(f64::from(k) / f64::from(n), "a flat frame"),
        )
    });
    let back = rig.go(focus);
    let (mean, layout, meta) = taken?;
    back?;
    let dark = darks.select(&meta, &layout)?;
    let less: Vec<f64> = mean
        .iter()
        .zip(dark.mosaic.sites())
        .map(|(v, d)| v - f64::from(*d))
        .collect();
    let (w, h) = (layout.width as usize, layout.height as usize);
    let level =
        brightest(&colour_means(&less, &layout, (0, w), (0, h))).1 / f64::from(layout.max());
    Ok(FlatPlace {
        less,
        layout,
        config: config.clone(),
        frames: n,
        level,
        defocus_um,
        z_um: above.z.um(),
    })
}

/// A master flat on the blank field, the user's to load, from two places (P5.04a): the
/// second's frames taken where the stage moves the slide, and back, or where the person moved
/// it since `second`'s first; the two combined, dust that moved with the slide left out; then
/// a new frame in focus judged with it and without.
pub fn master_flat(
    rig: &CalibrationRig<'_>,
    request: &FlatRequest,
    darks: &DarkLibrary,
    second: Second,
    step: &mut dyn FnMut(f64, &str) -> Result<()>,
) -> Result<FlatResult> {
    let began = Instant::now();
    let (n, defocus_um) = flat_asked(rig, request)?;
    let (first, second, by_hand, flat, master, uniformity, less) = rig.stopped(|config| {
        let mut place = |share: (f64, f64)| {
            at_place(rig, config, n, defocus_um, darks, &mut |d, m| {
                step(share.0 + share.1 * d, m)
            })
        };
        let (first, second, by_hand) = match &second {
            Second::Moved(first) => (first.as_ref().clone(), place((0.0, 0.9))?, true),
            Second::Stage([dx, dy]) => {
                let first = place((0.0, 0.45))?;
                let here = rig.stage.reading()?.position;
                let there = StagePos::new(Um(here.x.um() + dx), Um(here.y.um() + dy), here.z);
                let taken = rig.go(there).and_then(|_| place((0.45, 0.45)));
                let back = rig.go(here);
                let second = taken?;
                back?;
                (first, second, false)
            }
        };
        let (less, moved) = combine(&first, &second)?;
        let layout = first.layout;
        let master = rounded(&less, layout)?;
        let flat = FlatField::new(&master)?;
        step(0.95, "the flat judged")?;
        let (fresh, meta) = rig.settled()?;
        let dark = darks.select(&meta, &layout)?;
        let uniformity = Uniformity {
            corrected: unevenness(&corrected(&fresh, dark, Some(&flat))?, &layout),
            uncorrected: unevenness(&corrected(&fresh, dark, None)?, &layout),
        };
        Ok((
            first,
            second,
            by_hand,
            flat,
            master,
            uniformity,
            (less, moved),
        ))
    })?;
    let (less, moved) = less;
    let layout = first.layout;
    let level = less.iter().sum::<f64>() / less.len() as f64 / f64::from(layout.max());
    Ok(FlatResult {
        flat,
        master,
        report: FlatReport {
            config: first.config.clone(),
            frames: first.frames,
            level,
            defocus_um: first.defocus_um,
            z_um: first.z_um,
            uniformity,
            levels: [first.level, second.level],
            moved,
            by_hand,
        },
        seconds: began.elapsed().as_secs_f64(),
    })
}

/// Refused unless a flat's first frame, less its master dark `dark`, has its brightest colour
/// lit within `FLAT_LEVEL` of full scale, and few enough of its sites saturated; each refusal
/// says what to change (P5.04a).
fn level_check(mosaic: &Mosaic, dark: &MasterDark) -> Result<()> {
    let sites = mosaic.sites();
    let layout = mosaic.layout();
    let max = f64::from(layout.max());
    let less: Vec<f64> = sites
        .iter()
        .zip(dark.mosaic.sites())
        .map(|(v, d)| f64::from(*v) - f64::from(*d))
        .collect();
    let (w, h) = (layout.width as usize, layout.height as usize);
    let (colour, mean) = brightest(&colour_means(&less, layout, (0, w), (0, h)));
    let level = mean / max;
    let said = format!(
        "the blank field's brightest colour, {}, at {:.1} % of full scale, less its dark: a flat needs {:.0} to {:.0} %",
        COLOURS[colour],
        100.0 * level,
        100.0 * FLAT_LEVEL.0,
        100.0 * FLAT_LEVEL.1
    );
    if level < FLAT_LEVEL.0 {
        return Err(Error::invalid_argument(format!(
            "{said}; raise the exposure, or the light, first"
        )));
    }
    if level > FLAT_LEVEL.1 {
        return Err(Error::invalid_argument(format!(
            "{said}; lower the exposure, or the light, first"
        )));
    }
    let saturated = sites
        .iter()
        .filter(|v| f64::from(**v) >= SATURATION * max)
        .count() as f64
        / sites.len() as f64;
    if saturated > SATURATED {
        return Err(Error::invalid_argument(format!(
            "{:.2} % of the blank field's sites saturated, a flat allows {:.1} %: lower the exposure, or the light, first",
            100.0 * saturated,
            100.0 * SATURATED
        )));
    }
    Ok(())
}

/// The colours' names, red's, green's and blue's.
const COLOURS: [&str; 3] = ["red", "green", "blue"];

/// The brightest of the colours' `means`: which, and its mean.
fn brightest(means: &[f64; 3]) -> (usize, f64) {
    (0..3).fold((0, means[0]), |(c, m), k| {
        if means[k] > m { (k, means[k]) } else { (c, m) }
    })
}

/// The two places' frames as one (P5.04a): each colour's sites over its mean at each place;
/// where a site's neighbourhood, [`MOVED_SPAN`] of its colour's sites either side, agrees
/// within [`MOVED`] of it between them, their mean, and where not, the site at the place whose
/// neighbourhood is the brighter, as dust on the slide darkens only where it is; in the first
/// place's counts. With the share of the sites that moved; refused if the camera was set
/// otherwise, if the light changed between them, or if more than [`MOVED_MOST`] of the field
/// moved.
pub fn combine(first: &FlatPlace, second: &FlatPlace) -> Result<(Vec<f64>, f64)> {
    let layout = first.layout;
    if second.layout != layout || second.config != first.config {
        return Err(Error::invalid_argument(
            "the camera was set otherwise at the flat's second place: take the flat again",
        ));
    }
    let (w, h) = (layout.width as usize, layout.height as usize);
    let ones = colour_means(&first.less, &layout, (0, w), (0, h));
    let twos = colour_means(&second.less, &layout, (0, w), (0, h));
    for (c, name) in COLOURS.iter().enumerate() {
        if !(ones[c] > 0.0 && twos[c] > 0.0) {
            return Err(Error::invalid_argument(format!(
                "the blank field has no {name} above its dark: a flat needs light in every colour"
            )));
        }
        if (twos[c] - ones[c]).abs() > LIGHT_CHANGED * ones[c] {
            return Err(Error::invalid_argument(format!(
                "the light changed by {:+.1} % in {name} between the flat's two places, {:.0} % allowed: keep it as it is, and take the flat again",
                100.0 * (twos[c] / ones[c] - 1.0),
                100.0 * LIGHT_CHANGED
            )));
        }
    }
    let over = |place: &FlatPlace, means: &[f64; 3]| -> Vec<f64> {
        (0..w * h)
            .map(|k| place.less[k] / means[colour_at(&layout, k % w, k / w)])
            .collect()
    };
    let (a, b) = (over(first, &ones), over(second, &twos));
    let (near_a, near_b) = (neighbourhoods(&a, w, h), neighbourhoods(&b, w, h));
    let mut moved = 0usize;
    let mut out = Vec::with_capacity(a.len());
    for k in 0..a.len() {
        let one = if (near_a[k] - near_b[k]).abs() > MOVED {
            moved += 1;
            if near_a[k] > near_b[k] { a[k] } else { b[k] }
        } else {
            (a[k] + b[k]) / 2.0
        };
        out.push(one * ones[colour_at(&layout, k % w, k / w)]);
    }
    let share = moved as f64 / out.len().max(1) as f64;
    if share > MOVED_MOST {
        return Err(Error::invalid_argument(format!(
            "{:.1} % of the field moved with the slide, {:.0} % allowed: clean the slide, or take another, and take the flat again",
            100.0 * share,
            100.0 * MOVED_MOST
        )));
    }
    Ok((out, share))
}

/// Each site's neighbourhood's mean in `values`, `w` × `h` sites of a 2 × 2 mosaic: the sites
/// of its own place in the mosaic, [`MOVED_SPAN`] of them either side, fewer at the edges.
fn neighbourhoods(values: &[f64], w: usize, h: usize) -> Vec<f64> {
    let mut out = vec![0.0; w * h];
    for (oy, ox) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
        // This place's sites as their own plane, `pw` × `ph`, summed from its top left.
        let (pw, ph) = ((w + 1 - ox) / 2, (h + 1 - oy) / 2);
        let mut sums = vec![0.0; (pw + 1) * (ph + 1)];
        for y in 0..ph {
            let mut row = 0.0;
            for x in 0..pw {
                row += values[(2 * y + oy) * w + 2 * x + ox];
                sums[(y + 1) * (pw + 1) + x + 1] = sums[y * (pw + 1) + x + 1] + row;
            }
        }
        for y in 0..ph {
            let (y0, y1) = (y.saturating_sub(MOVED_SPAN), (y + MOVED_SPAN + 1).min(ph));
            for x in 0..pw {
                let (x0, x1) = (x.saturating_sub(MOVED_SPAN), (x + MOVED_SPAN + 1).min(pw));
                let sum =
                    sums[y1 * (pw + 1) + x1] - sums[y0 * (pw + 1) + x1] - sums[y1 * (pw + 1) + x0]
                        + sums[y0 * (pw + 1) + x0];
                out[(2 * y + oy) * w + 2 * x + ox] = sum / ((y1 - y0) * (x1 - x0)) as f64;
            }
        }
    }
    out
}

/// Each colour's worst `CELL`-site cell against its mean over the frame, a share.
fn unevenness(values: &[f64], layout: &MosaicLayout) -> [f64; 3] {
    let (w, h) = (layout.width as usize, layout.height as usize);
    let whole = colour_means(values, layout, (0, w), (0, h));
    let mut worst = [0.0f64; 3];
    for cy in 0..h / CELL {
        for cx in 0..w / CELL {
            let cell = colour_means(
                values,
                layout,
                (cx * CELL, (cx + 1) * CELL),
                (cy * CELL, (cy + 1) * CELL),
            );
            for c in 0..3 {
                worst[c] = worst[c].max((cell[c] / whole[c] - 1.0).abs());
            }
        }
    }
    worst
}

/// What the pixel's size is asked for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct PixelSizeRequest {
    /// How far the stage moves each way, µm: a quarter of the field's shorter side, at the
    /// nominal pixel, when not given.
    pub distance_um: Option<f64>,
}

/// One move and the shift it made.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Move {
    /// The stage's move, by its reports, µm, along x and y.
    pub stage_um: [f64; 2],
    /// The image's shift, the frame's pixels.
    pub shift_px: [f64; 2],
    /// Phase correlation's peak against the next highest.
    pub ratio: f64,
}

/// The pixel's size and the camera's rotation, as found.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct PixelSizeResult {
    /// The objective.
    pub objective: String,
    /// A sensor pixel at the sample, nominally, µm, unbinned.
    pub nominal_pixel_um: f64,
    /// As found.
    pub pixel_um: f64,
    /// The sensor's rows against the stage's x axis, degrees, counterclockwise in the stage's
    /// coordinates.
    pub angle_deg: f64,
    /// The camera-to-stage affine, row by row: a sensor pixel's offset from the sensor's
    /// middle, unbinned, to the stage's, µm, `p · R(θ)`.
    pub camera_to_stage: [[f64; 2]; 2],
    /// What isn't a similarity: the fit's residual, the frame's pixels rms.
    pub residual_px: f64,
    /// And the difference in scale between the stage's axes, a share of their mean.
    pub anisotropy: f64,
    /// How far the stage moved each way, µm.
    pub distance_um: f64,
    /// Each move and its shift.
    pub moves: Vec<Move>,
    /// How long it took, s.
    pub seconds: f64,
}

/// The pixel's size and the camera's rotation, on a sample with texture, in focus: the stage
/// moved by `d` along +x, −x, +y and −y, back between, each place reached from below, each
/// pair of frames registered by phase correlation, and the similarity fitted. The stage ends
/// where it began.
pub fn pixel_size(
    rig: &CalibrationRig<'_>,
    request: &PixelSizeRequest,
    step: &mut dyn FnMut(f64, &str) -> Result<()>,
) -> Result<PixelSizeResult> {
    let began = Instant::now();
    let objective = rig.objective("the pixel's size")?.clone();
    rig.stopped(|_| {
        let start = rig.stage.reading()?.position;
        let mut moves = Vec::new();
        let mut scale = None;
        let walked = (|| -> Result<()> {
            let directions = [[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]];
            for (k, dir) in directions.iter().enumerate() {
                step(k as f64 / 4.0, "a move")?;
                let from = rig.approach(start)?.position;
                let (a, _) = rig.settled()?;
                let (pixel, frame_pixel) = rig.nominal(&objective, a.layout());
                let (w, h) = (a.layout().width, a.layout().height);
                let d = request
                    .distance_um
                    .unwrap_or(f64::from(w.min(h)) * frame_pixel / 4.0);
                if !(d.is_finite() && d > 0.0) {
                    return Err(Error::invalid_argument(format!(
                        "moves of {d} µm: more than 0"
                    )));
                }
                scale = Some((pixel, frame_pixel, d));
                let to = StagePos::new(
                    Um(start.x.um() + d * dir[0]),
                    Um(start.y.um() + d * dir[1]),
                    start.z,
                );
                let reached = rig.approach(to)?.position;
                let (b, _) = rig.settled()?;
                let c = register(&Plane::green(&a)?.central(64)?, &Plane::green(&b)?.central(64)?)?;
                if c.ratio < MIN_RATIO {
                    return Err(Error::invalid_argument(format!(
                        "a move of {d:.1} µm registered at a peak {:.1} times the next: the pixel's size needs a sample with texture, in focus",
                        c.ratio
                    )));
                }
                moves.push(Move {
                    stage_um: [reached.x.um() - from.x.um(), reached.y.um() - from.y.um()],
                    shift_px: [2.0 * c.shift[0], 2.0 * c.shift[1]],
                    ratio: c.ratio,
                });
            }
            Ok(())
        })();
        let back = rig.go(start);
        walked?;
        back?;
        let (pixel, frame_pixel, d) = scale.ok_or_else(|| Error::internal("no moves"))?;
        let pairs: Vec<([f64; 2], [f64; 2])> =
            moves.iter().map(|m| (m.stage_um, m.shift_px)).collect();
        let fit = similarity(&pairs)?;
        // The fit's pixel is the frame's: a binned mode's covers more of the sample.
        let found = fit.pixel * pixel / frame_pixel;
        let (cos, sin) = (fit.angle.cos(), fit.angle.sin());
        step(1.0, "fitted")?;
        Ok(PixelSizeResult {
            objective: objective.name.clone(),
            nominal_pixel_um: pixel,
            pixel_um: found,
            angle_deg: fit.angle.to_degrees(),
            camera_to_stage: [[found * cos, -found * sin], [found * sin, found * cos]],
            residual_px: fit.residual,
            anisotropy: fit.anisotropy,
            distance_um: d,
            moves,
            seconds: began.elapsed().as_secs_f64(),
        })
    })
}

/// What the pixel's size on a checkerboard is asked for (P5.04b).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CheckerboardRequest {
    /// The side of one of its squares, µm, from the slide's label.
    pub pitch_um: f64,
}

/// The pixel's size, as a checkerboard gave it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct CheckerboardResult {
    /// The objective.
    pub objective: String,
    /// The side of one of the board's squares, µm.
    pub pitch_um: f64,
    /// A sensor pixel at the sample, nominally, µm, unbinned: the sensor's over the
    /// magnification.
    pub nominal_pixel_um: f64,
    /// As found.
    pub pixel_um: f64,
    /// As found, over the nominal.
    pub ratio: f64,
    /// The board's two diagonals' periods, the frame's pixels.
    pub periods_px: [f64; 2],
    /// The angle between them, degrees.
    pub between_deg: f64,
    /// The board's edges against the sensor's rows, degrees, from +x towards +y.
    pub board_angle_deg: f64,
    /// The weaker diagonal's power over the spectrum's median.
    pub strength: f64,
    /// How long it took, s.
    pub seconds: f64,
}

/// The pixel's size on a checkerboard of side `request.pitch_um`, in focus and filling the
/// field, from one frame, without moves (P5.04b): its two diagonals in the green image's power
/// spectrum, each √2 sides apart, the frame's pixel the side's √2 over their periods, averaged.
/// Refused where no grid stands out, for too few squares or squares too small for the pixel,
/// and where the diagonals aren't of one period or at right angles; each refusal says what
/// to change.
pub fn checkerboard(
    rig: &CalibrationRig<'_>,
    request: &CheckerboardRequest,
    step: &mut dyn FnMut(f64, &str) -> Result<()>,
) -> Result<CheckerboardResult> {
    let began = Instant::now();
    let objective = rig.objective("the pixel's size")?.clone();
    let side = request.pitch_um;
    if !(side.is_finite() && side > 0.0) {
        return Err(Error::invalid_argument(format!(
            "a checkerboard's squares of {side} µm: more than 0"
        )));
    }
    rig.stopped(|_| {
        step(0.0, "a frame")?;
        let (mosaic, _) = rig.settled()?;
        let (pixel, frame_pixel) = rig.nominal(&objective, mosaic.layout());
        let plane = Plane::green(&mosaic)?;
        let found = grid(&plane)?;
        judge(&found, plane.width.min(plane.height) as f64)?;
        let [a, b] = found.diagonals;
        let strength = a.strength.min(b.strength);
        let between = found.between_deg();
        // The green image's pixel spans two of the frame's.
        let periods_px = [2.0 * a.period, 2.0 * b.period];
        let frame =
            std::f64::consts::SQRT_2 * side * (1.0 / periods_px[0] + 1.0 / periods_px[1]) / 2.0;
        // A binned mode's frame pixel covers more of the sensor.
        let pixel_um = frame * pixel / frame_pixel;
        step(1.0, "found")?;
        Ok(CheckerboardResult {
            objective: objective.name.clone(),
            pitch_um: side,
            nominal_pixel_um: pixel,
            pixel_um,
            ratio: pixel_um / pixel,
            periods_px,
            between_deg: between,
            board_angle_deg: found.board_angle_deg(),
            strength,
            seconds: began.elapsed().as_secs_f64(),
        })
    })
}

/// Whether `found`, in a green image whose shorter side is `shorter` pixels, is a
/// checkerboard's grid fit to give the pixel: not even, each diagonal standing out in its ring, of a
/// period of [`GRID_FINEST`] pixels at the least and [`GRID_PERIODS`] across the field at the
/// most, the two within [`GRID_SQUARE`] of one period and [`GRID_RIGHT`] of right angles.
/// Refused otherwise, saying what to change.
fn judge(found: &Grid, shorter: f64) -> Result<()> {
    if found.contrast < GRID_EVEN {
        return Err(Error::invalid_argument(format!(
            "the field is even, {:.3} % over its shading, {:.1} % at the least: the light on, the frame not saturated, the checkerboard under the objective",
            100.0 * found.contrast,
            100.0 * GRID_EVEN
        )));
    }
    let [a, b] = found.diagonals;
    let strength = a.strength.min(b.strength);
    if strength < GRID_STRENGTH {
        return Err(Error::invalid_argument(format!(
            "no grid stands out: a diagonal {strength:.0} times the spectrum around it, {GRID_STRENGTH:.0} needed; the checkerboard in focus, filling the field, at least {GRID_PERIODS:.0} of its squares' diagonals across it"
        )));
    }
    for d in [a, b] {
        if d.period < GRID_FINEST {
            return Err(Error::invalid_argument(format!(
                "the squares too small for the pixel: a diagonal every {:.1} pixels of the green image, {GRID_FINEST:.0} at the least; a larger square, or a higher magnification",
                d.period
            )));
        }
        if shorter / d.period < GRID_PERIODS {
            return Err(Error::invalid_argument(format!(
                "too few squares: {:.1} of a diagonal's periods across the field, {GRID_PERIODS:.0} needed; a smaller square, or a lower magnification",
                shorter / d.period
            )));
        }
    }
    // Compared as a product, so a limit's edge is exact.
    let (long, short) = (a.period.max(b.period), a.period.min(b.period));
    if long > short * (1.0 + GRID_SQUARE) {
        return Err(Error::invalid_argument(format!(
            "the grid's diagonals {:.2} % apart in period, {:.0} % allowed: a checkerboard, flat and square to the objective",
            100.0 * (long / short - 1.0),
            100.0 * GRID_SQUARE
        )));
    }
    let between = found.between_deg();
    if (between - 90.0).abs() > GRID_RIGHT {
        return Err(Error::invalid_argument(format!(
            "the grid's diagonals {between:.2}° apart, 90 ± {GRID_RIGHT} needed: a checkerboard, flat and square to the objective"
        )));
    }
    Ok(())
}

/// A colour chart's layout and its patches' reference colours.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Chart {
    /// Its patches along x.
    pub columns: usize,
    /// Along y.
    pub rows: usize,
    /// Their centres apart, µm.
    pub pitch_um: f64,
    /// Each patch's reference, linear sRGB, row by row from the least y, each from the least x.
    pub references: Vec<[f64; 3]>,
}

impl Chart {
    /// The brightest grey's patch: the one whose reference is the same in all three, and
    /// largest.
    fn white(&self) -> Result<usize> {
        if self.columns * self.rows != self.references.len()
            || self.references.is_empty()
            || !(self.pitch_um.is_finite() && self.pitch_um > 0.0)
        {
            return Err(Error::invalid_argument(format!(
                "a chart of {} × {} patches {} µm apart with {} references: one a patch, apart by more than 0",
                self.columns,
                self.rows,
                self.pitch_um,
                self.references.len()
            )));
        }
        self.references
            .iter()
            .enumerate()
            .filter(|(_, t)| t[0] == t[1] && t[1] == t[2] && t[0] > 0.0)
            .max_by(|a, b| a.1[0].total_cmp(&b.1[0]))
            .map(|(k, _)| k)
            .ok_or_else(|| Error::invalid_argument("a chart with no grey to white-balance on"))
    }
}

/// What white balance and the colour matrix are asked for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ColourRequest {
    /// The chart, centred under the objective.
    pub chart: Chart,
    /// The side of a patch's central square its colour is measured over, µm: 100 when not
    /// given.
    #[serde(default)]
    pub measured_um: Option<f64>,
}

/// A patch as measured.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Patch {
    /// Its column.
    pub column: usize,
    /// Its row.
    pub row: usize,
    /// Its colour: each colour of the mosaic's mean, less the dark, divided by the flat.
    pub colour: [f64; 3],
    /// White-balanced and scaled, the brightest grey's green its reference.
    pub normalised: [f64; 3],
    /// Its reference.
    pub reference: [f64; 3],
}

/// The colour error over the chart, ΔE00.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ColourError {
    /// The mean over the patches.
    pub mean: f64,
    /// The largest.
    pub max: f64,
}

impl ColourError {
    fn of(errors: &[f64]) -> Self {
        Self {
            mean: errors.iter().sum::<f64>() / errors.len() as f64,
            max: errors.iter().copied().fold(0.0, f64::max),
        }
    }
}

/// White balance and the colour matrix, as found.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ColourResult {
    /// The objective.
    pub objective: String,
    /// White balance's gains, red, green and blue, from the brightest grey.
    pub white_balance: [f64; 3],
    /// The CCM, row by row, from the white-balanced colours to linear sRGB.
    pub ccm: [[f64; 3]; 3],
    /// The root-polynomial fit's 3 × 6 matrix, for comparison: the ISP takes a 3 × 3 one.
    pub root_polynomial: [[f64; 6]; 3],
    /// The error with white balance alone.
    pub white_balance_error: ColourError,
    /// With the CCM.
    pub ccm_error: ColourError,
    /// With the root-polynomial fit.
    pub root_polynomial_error: ColourError,
    /// Each patch.
    pub patches: Vec<Patch>,
    /// How long it took, s.
    pub seconds: f64,
}

/// White balance and the colour matrix on the chart, centred under the objective: the stage
/// at each patch's centre in turn, its colour less `darks`' master and divided by `flat`;
/// white balance from the brightest grey, the CCM and the root-polynomial fit by least
/// squares, and ΔE00 for each. The stage ends where it began.
pub fn colour(
    rig: &CalibrationRig<'_>,
    request: &ColourRequest,
    darks: &DarkLibrary,
    flat: Option<&FlatField>,
    step: &mut dyn FnMut(f64, &str) -> Result<()>,
) -> Result<ColourResult> {
    let began = Instant::now();
    let objective = rig.objective("the colour matrix")?.clone();
    let chart = &request.chart;
    let white = chart.white()?;
    let measured = request.measured_um.unwrap_or(MEASURED_UM);
    if !(measured.is_finite() && measured > 0.0) {
        return Err(Error::invalid_argument(format!(
            "a patch measured over {measured} µm: more than 0"
        )));
    }
    rig.stopped(|_| {
        let centre = rig.stage.reading()?.position;
        let mut colours = Vec::new();
        let walked = (|| -> Result<()> {
            let n = chart.references.len();
            for k in 0..n {
                step(k as f64 / n as f64, "a patch")?;
                let (i, j) = (k % chart.columns, k / chart.columns);
                let at = |index: usize, count: usize| {
                    (index as f64 - (count as f64 - 1.0) / 2.0) * chart.pitch_um
                };
                rig.go(StagePos::new(
                    Um(centre.x.um() + at(i, chart.columns)),
                    Um(centre.y.um() + at(j, chart.rows)),
                    centre.z,
                ))?;
                let (mosaic, meta) = rig.settled()?;
                let layout = *mosaic.layout();
                let dark = darks.select(&meta, &layout)?;
                let values = corrected(&mosaic, dark, flat)?;
                let (_, frame_pixel) = rig.nominal(&objective, &layout);
                let half = (measured / 2.0 / frame_pixel).round() as usize;
                let (w, h) = (layout.width as usize, layout.height as usize);
                if half == 0 || w.min(h) < 2 * half {
                    return Err(Error::invalid_argument(format!(
                        "a patch measured over {measured} µm: within the field, {:.0} µm across",
                        f64::from(layout.width.min(layout.height)) * frame_pixel
                    )));
                }
                colours.push(central(&values, &layout, half));
            }
            Ok(())
        })();
        let back = rig.go(centre);
        walked?;
        back?;
        let c = colours[white];
        let gains = [c[1] / c[0], 1.0, c[1] / c[2]];
        let scale = chart.references[white][1] / c[1];
        let normalised: Vec<[f64; 3]> = colours
            .iter()
            .map(|c| [0, 1, 2].map(|k| c[k] * gains[k] * scale))
            .collect();
        let matrix = ccm(&normalised, &chart.references)?;
        let root = RootPolynomial::fit(&normalised, &chart.references)?;
        let error = |f: &dyn Fn([f64; 3]) -> [f64; 3]| {
            let each: Vec<f64> = normalised
                .iter()
                .zip(&chart.references)
                .map(|(n, t)| delta_e00_srgb(f(*n), *t))
                .collect();
            ColourError::of(&each)
        };
        step(1.0, "fitted")?;
        Ok(ColourResult {
            objective: objective.name.clone(),
            white_balance: gains,
            ccm: matrix,
            root_polynomial: root.matrix,
            white_balance_error: error(&|n| n),
            ccm_error: error(&|n| apply(&matrix, n)),
            root_polynomial_error: error(&|n| root.apply(n)),
            patches: colours
                .iter()
                .zip(&normalised)
                .zip(&chart.references)
                .enumerate()
                .map(|(k, ((colour, normalised), reference))| Patch {
                    column: k % chart.columns,
                    row: k / chart.columns,
                    colour: *colour,
                    normalised: *normalised,
                    reference: *reference,
                })
                .collect(),
            seconds: began.elapsed().as_secs_f64(),
        })
    })
}

#[cfg(test)]
mod tests;
