//! Captured frames straightened (P5.06d; the behaviour, with its literature, in the phase's
//! notes): the ripple a vibration leaves down a rolling shutter's frame told, and each row of
//! the raw mosaic moved back.
//!
//! A frame's ripple can't be told from it alone, so a [`Run`] registers the frames after it
//! against it, by the steadier's bands ([`crate::steady`]). The camera's frames are evenly
//! spaced, so the vibration's phase steps by one `ψ` a frame, and the frame `n` after the first
//! has the phasor `D = s₀·(e^{iψn} − 1)` against it, along each axis, `s₀` the first's own.
//! From six frames or more, `ψ` is searched for and `s₀` solved by least squares: the vibration
//! is *learnt*. A [`Straightener`] keeps it for a minute, as its frequency, its ellipse and its
//! step hold from tile to tile, so the next frame alone needs only its phase, which one or two
//! frames after it tell.
//!
//! [`rows_moved_back`] then takes each row from where the vibration put it, each site from its
//! own colour's by cubic convolution (Keys, 1981), so the pattern is kept.

use crate::image::{Mosaic, MosaicLayout};
use crate::steady::{Band, Banded, FOUND, Fit, Layout, Reference, Shown, frequency};
use rayon::prelude::*;
use std::f64::consts::TAU;
use std::time::Duration;
use tetera_core::frame::meta::{FrameMeta, Ripple, WhyLeft};
use tetera_core::{Error, Result, Timestamp};

/// The most bands down a captured frame's plane: the steadier's 32 tell up to 12.8 cycles in a
/// frame, and the MIChrome 20's mode 0 at 16 bits holds 13.8.
pub const BANDS: usize = 64;
/// The least rows of a plane of half the frame's size: fewer, and it is the frame's own.
pub const HALVED: u32 = 900;
/// The least frames a vibration is learnt from, the first among them.
pub const LEARN: usize = 6;
/// The least the frames' phases span for it to be learnt, turns.
pub const ARC: f64 = 0.3;
/// The most frames taken to tell one's ripple, the first among them.
pub const MOST: usize = 24;
/// The most when a vibration learnt doesn't fit them, to learn it afresh: a tile that can't be
/// told doesn't hold a scan up for as long.
pub const AFRESH: usize = 12;
/// How far a frame's phase must be from the first's to tell the first's, the vibration known:
/// the chord between them, over the amplitude.
pub const CHORD: f64 = 0.7;
/// How far the step may have moved from the one learnt, turns a frame.
pub const REACH: f64 = 0.03;
/// The most a fit of the frames' phasors leaves, rms, over the vibration's amplitude; or
/// [`LEFT`], plane pixels, if that is more.
pub const SHARE: f64 = 0.25;
/// See [`SHARE`].
pub const LEFT: f64 = 0.2;
/// The least noise a frame's phasors are taken to have, over the vibration's amplitude, when
/// judging which steps are likely: a few frames may fit one far better than they deserve.
pub const NOISE: f64 = 0.1;
/// How far the first frame's phasors by one likely step may be from the best's, over their
/// amplitude, for the frames to have told it. Where frames are lost, the next seen is many
/// steps on, and two phases far apart may fit it as well (P5.06d).
pub const AGREE: f64 = 0.15;
/// The most a frame's bands' shifts scatter about its fit, rms, frame pixels, past which it is
/// taken to be unlike the first: the steadier's limit on a preview a quarter of the frame's
/// size. The MIChrome 20's scatter up to 2.3, as its microscope moves at 29.5 Hz too, a sixth
/// as far as at the mains' 50 (P5.06d).
pub const UNLIKE: f64 = 4.0;
/// The offset from the first, frame pixels, past which a frame is taken to have moved: the
/// steadier's, likewise.
pub const MOVED: f64 = 8.0;
/// How long a vibration learnt is used: the mains' frequency drifts, and its amplitude.
pub const KEPT: Duration = Duration::from_secs(60);
/// The most frames after the first that one may be and still tell its ripple: further on, a step
/// a hair off is a turn off (P5.06d).
pub const FURTHEST: u64 = 1_000;
/// The least steps of `ψ` searched, to a whole turn.
const STEPS: i32 = 1_440;
/// The least searched for each frame from the first to the last: that one's phase is then
/// within a hundredth of a turn of a step's. On a slow machine few are seen, far apart, and
/// where no step searched is near enough the true one, a wrong one seems the only one (P5.06d).
const FINE: i32 = 60;

/// A sine's part and its cosine's, as a complex number: `(a, b)` for `a sin φ + b cos φ`, so
/// that a phase later by `ψ` multiplies it by `e^{iψ}`.
type Phasor = (f64, f64);

fn times(p: Phasor, q: Phasor) -> Phasor {
    (p.0 * q.0 - p.1 * q.1, p.0 * q.1 + p.1 * q.0)
}

/// `p · q̄`.
fn against(p: Phasor, q: Phasor) -> Phasor {
    times(p, (q.0, -q.1))
}

fn square(p: Phasor) -> f64 {
    p.0 * p.0 + p.1 * p.1
}

/// The amplitude of an ellipse, rms over its axes.
fn size(ellipse: &[Phasor; 2]) -> f64 {
    ((square(ellipse[0]) + square(ellipse[1])) / 2.0).sqrt()
}

/// `e^{iψn} − 1`, `turns` being `ψ`'s and `n` how many frames.
fn chord(turns: f64, n: u64) -> Phasor {
    let (sin, cos) = (TAU * (turns * n as f64).fract()).sin_cos();
    (cos - 1.0, sin)
}

/// A vibration learnt, in a mode's rows and frames.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Vibration {
    /// Its frequency, cycles a frame row.
    kappa: f64,
    /// Its phasors along x and y at one moment, plane pixels: its ellipse, whatever its phase.
    ellipse: [Phasor; 2],
    /// Its phase's step a frame, turns, from −½ to ½.
    step: f64,
}

/// A fit of a run's phasors: the first frame's own, the step, and what it leaves, rms.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Solved {
    own: [Phasor; 2],
    step: f64,
    left: f64,
}

/// A run's phasors against its first frame: each how many frames after it, and along x and y.
type Phasors = [(u64, [Phasor; 2])];

/// What `own` and `step` leave of `phasors`, rms.
fn left(phasors: &Phasors, own: &[Phasor; 2], step: f64) -> f64 {
    let sum: f64 = phasors
        .iter()
        .map(|(n, d)| {
            let turned = chord(step, *n);
            (0..2)
                .map(|axis| {
                    let model = times(own[axis], turned);
                    square((d[axis].0 - model.0, d[axis].1 - model.1))
                })
                .sum::<f64>()
        })
        .sum();
    (sum / (2 * phasors.len().max(1)) as f64).sqrt()
}

/// The first frame's phasors by least squares at `step`: none if no frame's phase is far enough
/// from the first's to say.
fn solved(phasors: &Phasors, step: f64) -> Option<Solved> {
    let (mut sum, mut weights) = ([(0.0, 0.0); 2], 0.0);
    for (n, d) in phasors {
        let turned = chord(step, *n);
        weights += square(turned);
        for (s, d) in sum.iter_mut().zip(d) {
            let p = against(*d, turned);
            *s = (s.0 + p.0, s.1 + p.1);
        }
    }
    (weights > 1e-3).then(|| {
        let own = sum.map(|s| (s.0 / weights, s.1 / weights));
        Solved {
            own,
            step,
            left: left(phasors, &own, step),
        }
    })
}

/// `ellipse` turned to the phase that fits `phasors` best at `step`.
fn turned(phasors: &Phasors, ellipse: &[Phasor; 2], step: f64) -> Option<Solved> {
    let mut sum = (0.0, 0.0);
    for (n, d) in phasors {
        let by = chord(step, *n);
        for (d, m) in d.iter().zip(ellipse) {
            let p = against(*d, times(*m, by));
            sum = (sum.0 + p.0, sum.1 + p.1);
        }
    }
    let length = square(sum).sqrt();
    (length > 0.0).then(|| {
        let phase = (sum.0 / length, sum.1 / length);
        let own = ellipse.map(|m| times(m, phase));
        Solved {
            own,
            step,
            left: left(phasors, &own, step),
        }
    })
}

/// The best of `fits`: the one that leaves the least.
fn least(fits: impl Iterator<Item = Option<Solved>>) -> Option<Solved> {
    fits.flatten().min_by(|a, b| a.left.total_cmp(&b.left))
}

/// The best of `fits` to `frames` frames, one for each step that may be; and whether every other
/// that is likely has the first frame's phasors where it has ([`AGREE`]). A step is likely if
/// its fit is within three standard deviations of the best, as the noise's likelihood has it:
/// the squares it leaves, summed, no more than nine times one term's noise above the best's.
fn agreed(fits: &[Option<Solved>], frames: usize) -> Option<(Solved, bool)> {
    let best = least(fits.iter().copied())?;
    let whole = size(&best.own);
    // Two axes' two terms a frame, `left` being two terms' rms.
    let noise = best.left.max(NOISE * whole);
    let likely = (best.left.powi(2) + 9.0 * noise.powi(2) / (4 * frames.max(1)) as f64).sqrt();
    let agree = fits.iter().flatten().filter(|f| f.left <= likely).all(|f| {
        let apart = [0, 1].map(|axis| {
            let (a, b) = (f.own[axis], best.own[axis]);
            (a.0 - b.0, a.1 - b.1)
        });
        size(&apart) <= AGREE * whole
    });
    Some((best, agree))
}

/// How many steps to a whole turn tell the phases of `phasors` apart; none if their last is too
/// far from the first.
fn steps(phasors: &Phasors) -> Option<i32> {
    let (last, _) = phasors.last()?;
    (*last <= FURTHEST).then(|| STEPS.max(FINE * *last as i32))
}

/// The step and the first frame's phasors that fit `phasors` best, the step searched over a
/// turn, then finely; and whether the likely steps agree.
fn learnt(phasors: &Phasors) -> Option<(Solved, bool)> {
    let steps = steps(phasors)?;
    let turns = |i: i32| f64::from(i) / f64::from(steps);
    let every: Vec<_> = (-steps / 2..steps / 2)
        .map(|i| solved(phasors, turns(i)))
        .collect();
    let (coarse, agree) = agreed(&every, phasors.len())?;
    let fine = least((-10..=10).map(|i| solved(phasors, coarse.step + turns(i) / 10.0)))?;
    Some((fine, agree))
}

/// Whether the phases of `phasors`, `step` a frame, span [`ARC`].
fn spans(phasors: &Phasors, step: f64) -> bool {
    phasors
        .last()
        .is_some_and(|(n, _)| step.abs() * *n as f64 >= ARC)
}

/// The step and the first frame's phasors that fit `phasors` best, `vibration` known, and
/// whether the likely steps agree: none until a frame's phase is far enough from the first's.
fn known(phasors: &Phasors, vibration: &Vibration) -> Option<(Solved, bool)> {
    let most = (REACH * f64::from(steps(phasors)?)).ceil().max(60.0) as i32;
    let every: Vec<_> = (-most..=most)
        .map(|i| vibration.step + REACH * f64::from(i) / f64::from(most))
        .map(|step| turned(phasors, &vibration.ellipse, step))
        .collect();
    let (best, agree) = agreed(&every, phasors.len())?;
    let far = phasors
        .iter()
        .map(|(n, _)| square(chord(best.step, *n)).sqrt())
        .fold(0.0, f64::max);
    (far >= CHORD).then_some((best, agree))
}

/// Whether a fit that leaves `left` of an ellipse's phasors is good.
fn good(left: f64, ellipse: &[Phasor; 2]) -> bool {
    left <= (SHARE * size(ellipse)).max(LEFT)
}

/// A mosaic's grey plane: each value the mean of a 2 × 2 block of its sites, a red, two greens
/// and a blue, a block every `step` sites along each axis.
struct Plane {
    values: Vec<f32>,
    w: usize,
    h: usize,
    step: usize,
}

impl Plane {
    fn of(mosaic: &Mosaic) -> Self {
        let layout = mosaic.layout();
        let (across, down) = (layout.width as usize, layout.height as usize);
        let step = if layout.height / 2 >= HALVED { 2 } else { 1 };
        let blocks = |n: usize| n.saturating_sub(2) / step + usize::from(n >= 2);
        let (w, h) = (blocks(across), blocks(down));
        let sites = mosaic.sites();
        let mut values = vec![0.0; w * h];
        if w > 0 {
            values.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
                let upper = &sites[y * step * across..][..across];
                let lower = &sites[(y * step + 1) * across..][..across];
                for (x, v) in row.iter_mut().enumerate() {
                    let x = x * step;
                    let sum = u32::from(upper[x])
                        + u32::from(upper[x + 1])
                        + u32::from(lower[x])
                        + u32::from(lower[x + 1]);
                    *v = sum as f32 / 4.0;
                }
            });
        }
        Self { values, w, h, step }
    }

    /// Where its rows are in the frame: each block's middle a row below its first site's top.
    fn shown(&self) -> Shown {
        Shown {
            first: 1.0,
            per: self.step as f64,
            across: self.step as f64,
            line_time: None,
        }
    }
}

/// A frame, and those after it of the same field registered against it.
pub struct Run {
    shape: MosaicLayout,
    size: (usize, usize),
    shown: Shown,
    layout: Layout,
    reference: Reference,
    line_time: Duration,
    /// The first frame's place in the camera's stream.
    seq: u64,
    /// Each frame after it: how many frames after, and its bands.
    frames: Vec<(u64, Banded)>,
}

/// What keeps a run from telling its first frame's ripple.
enum Learning {
    /// A frame of it isn't like the first.
    Unlike,
    /// Its frames so far don't tell it: why, if no more come.
    NotYet(WhyLeft),
}

/// A frame's own phasors, plane pixels, and the frequency they are at: what a run's first
/// frame's ripple is told as, and each later frame's found from.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Own {
    kappa: f64,
    phasors: [Phasor; 2],
}

impl Run {
    /// A run from `mosaic`, the camera's frame `seq`, its rows read `line_time` apart.
    fn new(mosaic: &Mosaic, seq: u64, line_time: Duration) -> std::result::Result<Self, WhyLeft> {
        let plane = Plane::of(mosaic);
        let shown = plane.shown();
        let size = (plane.w, plane.h);
        let layout = Layout::up_to(plane.w, plane.h, BANDS).ok_or(WhyLeft::Small)?;
        let reference =
            Reference::new(plane.values, plane.w, plane.h, &layout).map_err(|_| WhyLeft::Blank)?;
        Ok(Self {
            shape: *mosaic.layout(),
            size,
            shown,
            layout,
            reference,
            line_time,
            seq,
            frames: Vec::new(),
        })
    }

    /// `mosaic`'s bands against the first's: none if too few register.
    fn bands(&self, mosaic: &Mosaic) -> Option<Vec<Band>> {
        if *mosaic.layout() != self.shape {
            return None;
        }
        let plane = Plane::of(mosaic);
        self.reference
            .bands(&plane.values, self.size.0, self.size.1, &self.layout)
    }

    /// `bands` fitted at `kappa`: none if they are unlike the first's, or lie too far from them.
    fn fit(&self, bands: &[Band], kappa: f64) -> Option<Fit> {
        let per = self.shown.per;
        Fit::of(bands, &self.shown, kappa, true)
            .filter(|fit| fit.offset() * per <= MOVED && fit.rms * per <= UNLIKE)
    }

    /// Each frame's phasors against the first's at `kappa`: none if one is unlike it.
    fn phasors(&self, kappa: f64) -> Option<Vec<(u64, [Phasor; 2])>> {
        self.frames
            .iter()
            .map(|(n, (bands, _))| {
                let fit = self.fit(bands, kappa)?;
                Some((*n, fit.axes.map(|[_, a, b]| (a, b))))
            })
            .collect()
    }

    /// The vibration, and the first frame's phasors, learnt from the run's frames alone; or
    /// what keeps them from telling it so far.
    fn learn(&self) -> std::result::Result<(Vibration, Own), Learning> {
        use Learning::NotYet;
        let frames: Vec<Banded> = self.frames.iter().map(|(_, b)| b.clone()).collect();
        let span = self.layout.span() * self.shown.per;
        let (_, _, kappa) =
            frequency(&frames, span, self.layout.n).ok_or(NotYet(WhyLeft::Still))?;
        let phasors = self.phasors(kappa).ok_or(Learning::Unlike)?;
        let (solved, agree) = learnt(&phasors).ok_or(NotYet(WhyLeft::InStep))?;
        if !spans(&phasors, solved.step) {
            return Err(NotYet(WhyLeft::InStep));
        }
        if size(&solved.own) < FOUND {
            return Err(NotYet(WhyLeft::Still));
        }
        if !good(solved.left, &solved.own) {
            return Err(NotYet(WhyLeft::Unlike));
        }
        if !agree {
            return Err(NotYet(WhyLeft::InStep));
        }
        let vibration = Vibration {
            kappa,
            ellipse: solved.own,
            step: solved.step,
        };
        let own = Own {
            kappa,
            phasors: solved.own,
        };
        Ok((vibration, own))
    }

    /// The first frame's phasors, `vibration` known: none until the frames tell them; an error
    /// if the run's frames don't fit it.
    fn knowing(
        &self,
        vibration: &Vibration,
    ) -> std::result::Result<Option<(Vibration, Own)>, WhyLeft> {
        let phasors = self.phasors(vibration.kappa).ok_or(WhyLeft::Unlike)?;
        let Some((solved, agree)) = known(&phasors, vibration) else {
            return Ok(None);
        };
        if !good(solved.left, &vibration.ellipse) {
            return Err(WhyLeft::Unlike);
        }
        if !agree {
            return Ok(None);
        }
        let vibration = Vibration {
            step: solved.step,
            ..*vibration
        };
        let own = Own {
            kappa: vibration.kappa,
            phasors: solved.own,
        };
        Ok(Some((vibration, own)))
    }

    /// `phasors` at `kappa`, and an offset, plane pixels, as a frame's ripple.
    fn ripple(&self, kappa: f64, phasors: [Phasor; 2], offset: [f64; 2]) -> Ripple {
        let per = self.shown.per;
        Ripple {
            frequency: kappa / self.line_time.as_secs_f64(),
            sine: phasors.map(|p| p.0 * per),
            cosine: phasors.map(|p| p.1 * per),
            offset: offset.map(|c| c * per),
        }
    }

    /// The ripple of `mosaic`, a later frame of the run's field, the first's phasors being
    /// `own`: an error if it is unlike the first, or has moved from it.
    pub fn ripple_of(&self, mosaic: &Mosaic, own: &Own) -> std::result::Result<Ripple, WhyLeft> {
        let bands = self.bands(mosaic).ok_or(WhyLeft::Unlike)?;
        let fit = self.fit(&bands, own.kappa).ok_or(WhyLeft::Unlike)?;
        let phasors = [0, 1].map(|axis| {
            let [_, a, b] = fit.axes[axis];
            (own.phasors[axis].0 + a, own.phasors[axis].1 + b)
        });
        Ok(self.ripple(own.kappa, phasors, fit.axes.map(|[c, _, _]| c)))
    }

    /// How many frames it holds, the first among them.
    pub fn frames(&self) -> usize {
        self.frames.len() + 1
    }
}

/// A frame told: its ripple, and its run, to tell those after it by.
pub struct Told {
    /// The frame's ripple.
    pub ripple: Ripple,
    /// The run it is the first of.
    pub run: Run,
    /// Its own phasors, for [`Run::ripple_of`].
    pub own: Own,
}

/// Tells frames' ripples, each from those that follow it, keeping what it has learnt of the
/// vibration for [`KEPT`]: one for each capture, burst or scan, as its mode's.
#[derive(Debug, Clone, Default)]
pub struct Straightener {
    /// The vibration, or that there is none to be told; and when, by its frame's clock.
    known: Option<(Timestamp, std::result::Result<Vibration, WhyLeft>)>,
}

impl Straightener {
    /// One that knows nothing yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// `meta`'s rows' time: an error if its shutter doesn't roll, as no row is then read before
    /// another.
    pub fn line_time(meta: &FrameMeta) -> Result<Duration> {
        meta.line_time.filter(|t| !t.is_zero()).ok_or_else(|| {
            Error::invalid_argument(
                "a frame is straightened by its rows' times, and this camera gives none",
            )
        })
    }

    /// The ripple of `mosaic`, whose metadata is `meta`, told by the frames `next` gives: those
    /// after it in the camera's stream, each with its place there, `None` when there are no
    /// more. No more are asked for than are needed. The inner error says why it can't be told;
    /// the outer is `next`'s, or a camera's whose shutter doesn't roll.
    pub fn tell(
        &mut self,
        mosaic: &Mosaic,
        meta: &FrameMeta,
        mut next: impl FnMut() -> Result<Option<(u64, Mosaic)>>,
    ) -> Result<std::result::Result<Told, WhyLeft>> {
        let line_time = Self::line_time(meta)?;
        let now = meta.exposure_start;
        let mut run = match Run::new(mosaic, meta.seq, line_time) {
            Ok(run) => run,
            Err(why) => return Ok(Err(why)),
        };
        let mut known = match self.known {
            Some((when, known)) if now.saturating_since(when) < KEPT => Some(known),
            _ => None,
        };
        // Told a moment ago that there is nothing to tell: not asked again so soon, as it took
        // all the frames it may.
        if let Some(Err(why)) = known {
            return Ok(Err(why));
        }
        let knew = known.is_some();
        let most = if knew { AFRESH } else { MOST };
        let mut why = WhyLeft::Short;
        while run.frames() < most {
            let Some((seq, frame)) = next()? else {
                return Ok(Err(WhyLeft::Short));
            };
            let Some(after) = seq.checked_sub(run.seq).filter(|n| *n > 0) else {
                continue;
            };
            let Some(bands) = run.bands(&frame) else {
                return Ok(Err(WhyLeft::Unlike));
            };
            run.frames.push((after, (bands, run.shown)));
            let mut told = None;
            if let Some(Ok(vibration)) = &known {
                match run.knowing(vibration) {
                    Ok(found) => told = found,
                    // Not the vibration learnt: this run's own, from here on.
                    Err(_) => known = None,
                }
            }
            // Nor is it waited for longer than its own would take.
            if told.is_none() && run.frames() >= LEARN {
                match run.learn() {
                    Ok(found) => {
                        self.known = Some((now, Ok(found.0)));
                        told = Some(found);
                    }
                    // One of its frames isn't of its field: no more of them can mend that.
                    Err(Learning::Unlike) => return Ok(Err(WhyLeft::Unlike)),
                    Err(Learning::NotYet(e)) => why = e,
                }
            }
            if let Some((vibration, own)) = told {
                if let Some((_, Ok(kept))) = &mut self.known {
                    kept.step = vibration.step;
                }
                return Ok(Ok(Told {
                    ripple: run.ripple(own.kappa, own.phasors, [0.0; 2]),
                    run,
                    own,
                }));
            }
        }
        // One frame that can't be told says nothing against a vibration others were told by.
        if !knew && matches!(why, WhyLeft::Still | WhyLeft::InStep) {
            self.known = Some((now, Err(why)));
        }
        Ok(Err(why))
    }
}

/// Keys' cubic convolution's weights (1981), `a = −½`, of the four sites about a place `t` of
/// the way from the second to the third.
fn cubic(t: f64) -> [f32; 4] {
    let (t2, t3) = (t * t, t * t * t);
    [
        (-t3 + 2.0 * t2 - t) / 2.0,
        (3.0 * t3 - 5.0 * t2 + 2.0) / 2.0,
        (-3.0 * t3 + 4.0 * t2 + t) / 2.0,
        (t3 - t2) / 2.0,
    ]
    .map(|w| w as f32)
}

/// Site `i` held within `n` of its own colour: the first or the last of its parity, past them.
fn held(i: i64, n: usize) -> usize {
    let n = n as i64;
    let i = if i < 0 { i.rem_euclid(2) } else { i };
    let i = if i >= n {
        n - 1 - (n - 1 - i).rem_euclid(2)
    } else {
        i
    };
    // Only of a frame one site across is there none of its parity.
    i.max(0) as usize
}

/// Where the frame holds the straightened row `y`: the row `r` the vibration showed it at,
/// `r − d_y(r) = y`, and how far along it was moved.
fn whence(ripple: &Ripple, line_time: Duration, y: f64) -> (f64, f64) {
    let mut r = y;
    // Each step leaves a tenth or so of the last's error: `d_y` changes little a row.
    for _ in 0..12 {
        r = y + ripple.at(line_time, r)[1];
    }
    (r, ripple.at(line_time, r)[0])
}

/// `mosaic` with each row moved back from where `ripple` put it, its rows read `line_time`
/// apart: each site from its own colour's, by cubic convolution, the edges held.
pub fn rows_moved_back(mosaic: &Mosaic, ripple: &Ripple, line_time: Duration) -> Result<Mosaic> {
    let layout = *mosaic.layout();
    let (w, h) = (layout.width as usize, layout.height as usize);
    let sites = mosaic.sites();
    let most = f32::from(layout.max());
    let mut out = vec![0u16; sites.len()];
    out.par_chunks_mut(w.max(1)).enumerate().for_each_init(
        || vec![0.0f32; w],
        |mixed, (y, row)| {
            let (r, dx) = whence(ripple, line_time, y as f64);
            // In steps of the colour's lattice, two sites each: the whole ones, and the rest.
            let (sy, sx) = ((r - y as f64) / 2.0, dx / 2.0);
            let (ky, kx) = (sy.floor(), sx.floor());
            let (down, along) = (cubic(sy - ky), cubic(sx - kx));
            let (ky, kx) = (ky as i64, kx as i64);
            let rows = [-1, 0, 1, 2].map(|j| {
                let from = held(y as i64 + 2 * (ky + j), h);
                &sites[from * w..][..w]
            });
            for (x, m) in mixed.iter_mut().enumerate() {
                *m = f32::from(rows[0][x]) * down[0]
                    + f32::from(rows[1][x]) * down[1]
                    + f32::from(rows[2][x]) * down[2]
                    + f32::from(rows[3][x]) * down[3];
            }
            let level = |v: f32| v.round().clamp(0.0, most) as u16;
            // The columns whose four sites are all inside, their first `first` sites from them.
            let first = 2 * (kx - 1);
            let lo = (-first).clamp(0, w as i64) as usize;
            let hi = (w as i64 - 6 - first).clamp(lo as i64, w as i64) as usize;
            for x in (0..lo).chain(hi..w) {
                let sum: f32 = (0..4)
                    .map(|j| mixed[held(x as i64 + first + 2 * j, w)] * along[j as usize])
                    .sum();
                row[x] = level(sum);
            }
            if hi > lo {
                let from = (lo as i64 + first) as usize;
                let n = hi - lo;
                let [a, b, c, d] = [0, 2, 4, 6].map(|k| &mixed[from + k..][..n]);
                for (i, o) in row[lo..hi].iter_mut().enumerate() {
                    *o = level(
                        a[i] * along[0] + b[i] * along[1] + c[i] * along[2] + d[i] * along[3],
                    );
                }
            }
        },
    );
    Mosaic::new(layout, out)
}

#[cfg(test)]
mod tests;
