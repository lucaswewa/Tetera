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

/// The flat's frames' mean, a share of full scale: within it, or the exposure is changed first.
pub const FLAT_LEVEL: (f64, f64) = (0.1, 0.9);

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
    /// each of the camera's modes' at 12 bits at the live view's exposure and gain, the whole
    /// sensor first, so that a workflow's frame, binned or not, has its dark (P3.09a); each
    /// once.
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
/// turned back as it was, whatever happens.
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
            let modes = rig.camera.capabilities().modes;
            let deep = modes.iter().filter(|m| m.bit_depths.contains(&12));
            let each = deep.map(|m| CameraConfig {
                mode: m.id,
                bit_depth: 12,
                roi: None,
                binning: Default::default(),
                ..live.clone()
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
            let (mean, layout, meta) = mean_of(
                n,
                || {
                    let frame = rig.camera.snap(SNAP)?;
                    Ok((Mosaic::from_frame(&frame)?, frame.meta().clone()))
                },
                &mut |k| step((done + f64::from(k)) / total, "a dark frame"),
            )?;
            let mosaic = rounded(&mean, layout)?;
            reports.push(dark_report(config, n, &mosaic));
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

/// A master flat on the blank field, the user's to load: the focus moved up, frames averaged
/// less their master dark from `darks`, and the focus back; then a new frame in focus judged
/// with it and without.
pub fn master_flat(
    rig: &CalibrationRig<'_>,
    request: &FlatRequest,
    darks: &DarkLibrary,
    step: &mut dyn FnMut(f64, &str) -> Result<()>,
) -> Result<FlatResult> {
    let began = Instant::now();
    let objective = rig.objective("a master flat")?;
    let n = request.frames.unwrap_or(FRAMES);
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
    rig.stopped(|config| {
        let focus = rig.stage.reading()?.position;
        let above = StagePos::new(focus.x, focus.y, Um(focus.z.um() + defocus_um));
        let taken = rig.go(above).and_then(|_| {
            let mut checked = false;
            mean_of(
                n,
                || {
                    let (mosaic, meta) = rig.settled()?;
                    if !checked {
                        level_check(&mosaic)?;
                        checked = true;
                    }
                    Ok((mosaic, meta))
                },
                &mut |k| step(0.9 * f64::from(k) / f64::from(n), "a flat frame"),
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
        let master = rounded(&less, layout)?;
        let flat = FlatField::new(&master)?;
        step(0.95, "the flat judged")?;
        let (fresh, _) = rig.settled()?;
        let uniformity = Uniformity {
            corrected: unevenness(&corrected(&fresh, dark, Some(&flat))?, &layout),
            uncorrected: unevenness(&corrected(&fresh, dark, None)?, &layout),
        };
        let level = mean.iter().sum::<f64>() / mean.len() as f64 / f64::from(layout.max());
        Ok(FlatResult {
            flat,
            master,
            report: FlatReport {
                config: config.clone(),
                frames: n,
                level,
                defocus_um,
                z_um: above.z.um(),
                uniformity,
            },
            seconds: began.elapsed().as_secs_f64(),
        })
    })
}

/// Refused unless a flat's frame is lit within `FLAT_LEVEL` of full scale.
fn level_check(mosaic: &Mosaic) -> Result<()> {
    let sites = mosaic.sites();
    let level = sites.iter().map(|v| f64::from(*v)).sum::<f64>()
        / sites.len() as f64
        / f64::from(mosaic.layout().max());
    if level < FLAT_LEVEL.0 || level > FLAT_LEVEL.1 {
        return Err(Error::invalid_argument(format!(
            "the blank field at {:.1} % of full scale: a flat needs {:.0} to {:.0} %; change the exposure first",
            100.0 * level,
            100.0 * FLAT_LEVEL.0,
            100.0 * FLAT_LEVEL.1
        )));
    }
    Ok(())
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
