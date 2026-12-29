//! A rolling shutter's frames steadied against a vibration, and straightened (P5.06c; the
//! behaviour, with its literature, in the phase's notes).
//!
//! The microscope vibrates at the mains' frequency, and the camera reads its rows one after
//! another, so each frame's rows are displaced along a sine down the frame, its phase another
//! each frame: the live view shakes. For each axis, frame row `r`'s content is displaced by
//! `d(r) = c + a·sin(2πκr) + b·cos(2πκr)`, `κ` the vibration's cycles a frame row.
//!
//! Each image's bands are registered against a reference by phase correlation (Kuglin and
//! Hines, 1975), and `c`, `a` and `b` fitted to their shifts at `κ` (IEEE Std 1057's sine fit),
//! which the steadier finds by a search and then follows. A band a few rows tall underestimates
//! its shift along y, its window fixed while its content moves: by half at 13 rows, a fifth at
//! 27. So the bands' gain along each axis is measured once a reference is made, against the
//! reference moved half a pixel each way, which bilinear interpolation does exactly, and their
//! shifts divided by it; a band shifted [`AGAIN`] or more along y is registered again against
//! the reference cut its whole pixels over, as the shortfall grows with the shift. A frame's fit
//! leaves out up to [`OUTLIERS`] bands far off the rest, a wrong peak on blank glass.
//!
//! Each row moved back by the fit, the frame matches the reference: *steady*. Each frame's
//! phasor `(a, b)` against the reference is the difference of two of one size, so the frames'
//! phasors lie on a circle about minus the reference's own; once they span enough of it, Kåsa's
//! circle (1976) gives the reference's ripple, and each frame is moved back by its own:
//! *straight* (rolling-shutter rectification, Liang, Chang and Chen, 2008).
//!
//! A frame passes through unchanged, and the reference is made again, when too few bands
//! register (a blank field), when its offset passes [`MOVED`] (the stage or the sample moved),
//! or when the fit leaves more than [`UNLIKE`] (it's unlike the reference). A vibration under
//! [`STILL`] moves nothing, so a still image isn't blurred.

use crate::image::Image;
use crate::register::{Correlator, Spectrum};
use rayon::prelude::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};
use std::f64::consts::TAU;
use std::time::Duration;

/// The most bands down an image.
pub const BANDS: usize = 32;
/// The least bands: fewer, and the image passes through.
pub const LEAST_BANDS: usize = 8;
/// The margin left at each edge, image pixels: content moving in and out of it.
pub const MARGIN: usize = 16;
/// A band's least height, image pixels: shorter, its shifts along y are underestimated by
/// more, and by a share that depends on its texture and the shift (0.3 at 12 rows on one,
/// 0.47 on another), which one gain can't take out.
pub const LEAST_BAND: usize = 24;
/// The least peak ratio for a band's shift to count.
pub const RATIO: f64 = 1.5;
/// The frame's offset against the reference, image pixels, past which it is taken to have
/// moved: the fit's constant, what the sine doesn't explain. Not the bands' mean shift: with
/// few cycles across them, the vibration alone moves that by pixels (P5.06c).
pub const MOVED: f64 = 2.0;
/// The fit's rms residual, image pixels, past which the frame is taken to be unlike the
/// reference. On the camera's frames the bands' shifts scatter 0.1 to 0.25 pixels about it.
pub const UNLIKE: f64 = 1.0;
/// A band shifted this far or further, image pixels, along y, is registered again against the
/// reference cut that many whole pixels over: phase correlation's window takes a thin band's
/// shift along its height short, the more the further it is (P5.06c). Along its width, 30 or
/// more times its height, the window's loss is too little to matter.
pub const AGAIN: f64 = 2.0;
/// The most bands a fit leaves out as far off the rest: a band of blank glass, or of little
/// else, can register to a wrong peak that still stands out (P5.06c).
pub const OUTLIERS: usize = 2;
/// How far off the rest a band is left out: past this, image pixels, from the fit made
/// without it, and past [`OUTLIER_TIMES`] that fit's rms residual.
pub const OUTLIER: f64 = 1.0;
/// See [`OUTLIER`].
pub const OUTLIER_TIMES: f64 = 3.0;
/// A displacement, image pixels, under which nothing is moved.
pub const STILL: f64 = 0.1;
/// Frames whose bands the frequency is found from.
pub const LEARN: usize = 5;
/// The least amplitude, image pixels, of a vibration found or followed: its sine's at the
/// best frequency, rms over the frames and the axes.
pub const FOUND: f64 = 0.25;
/// The least cycles across the bands the search tries: below, a sine is hard to tell from
/// the frame's offset and a skew, a moving stage's under a rolling shutter.
pub const LOWEST: f64 = 0.5;
/// The search's step, cycles across the bands.
pub const STEP: f64 = 0.02;
/// How far either way the frequency is followed, a share of it.
pub const FOLLOW: f64 = 0.02;
/// The frequencies either side of the found one the evidence is kept for, over [`FOLLOW`].
pub const STEPS: i32 = 10;
/// The share of the evidence each frame adds: the frequency is followed over a few hundred
/// frames, as a frame whose phase is near the reference's says little of it.
pub const EVIDENCE: f64 = 1.0 / 200.0;
/// The shift, pixels each way, a reference is moved by to measure its bands' gains.
pub const CALIBRATION: f64 = 0.5;
/// The least and most gain a band may show to count towards its axis's: outside, none.
pub const GAINS: [f64; 2] = [0.25, 1.25];
/// Frames whose phasors the circle is fitted to.
pub const CIRCLE: usize = 30;
/// The least phasors, the reference's own among them, for a circle.
pub const CIRCLE_LEAST: usize = 6;
/// The least angle the phasors span about the circle's centre, radians: a quarter turn.
pub const SPAN: f64 = TAU / 4.0;

/// Where an image's rows and columns are in the frame, and when its rows were read.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shown {
    /// The frame row the image's first row shows, at its centre.
    pub first: f64,
    /// Frame rows an image row.
    pub per: f64,
    /// Frame columns an image column.
    pub across: f64,
    /// The time from one frame row to the next, if the camera says: a rolling shutter's.
    pub line_time: Option<Duration>,
}

impl Shown {
    /// An image `width` × `height` of the frame's region `columns` × `rows` from row `top`.
    pub fn of(
        top: u32,
        (columns, rows): (u32, u32),
        (width, height): (u32, u32),
        line_time: Option<Duration>,
    ) -> Self {
        let per = f64::from(rows.max(1)) / f64::from(height.max(1));
        Self {
            first: f64::from(top) + per / 2.0,
            per,
            across: f64::from(columns.max(1)) / f64::from(width.max(1)),
            line_time,
        }
    }

    /// The frame row image row `y` shows.
    pub fn row(&self, y: f64) -> f64 {
        self.first + y * self.per
    }
}

/// What the steadier did with a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum State {
    /// Not asked to.
    #[default]
    Off = 0,
    /// Making its reference, or finding the vibration's frequency: the frame unchanged.
    Learning = 1,
    /// The frame matched to the reference.
    Steady = 2,
    /// The frame's own ripple taken away.
    Straight = 3,
    /// Too few bands, or unlike the reference, or moved: the frame unchanged, the reference
    /// made again.
    Passed = 4,
}

impl State {
    /// The state of its number in a frame's header, if any.
    pub fn from_u8(v: u8) -> Option<Self> {
        [
            Self::Off,
            Self::Learning,
            Self::Steady,
            Self::Straight,
            Self::Passed,
        ]
        .into_iter()
        .find(|s| *s as u8 == v)
    }
}

/// What the steadier measured of a frame.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize, JsonSchema)]
pub struct Measure {
    /// What it did.
    pub state: State,
    /// The vibration's amplitude along x and along y, in the frame's pixels: the frame's own
    /// once straight, else against the reference's.
    pub amplitude: [f64; 2],
    /// Its frequency, Hz; 0 where the frame row's time isn't known, or the frequency isn't
    /// found.
    pub frequency: f64,
}

/// A frame steadied.
#[derive(Debug, Clone, PartialEq)]
pub struct Steadied {
    /// The image, its rows moved back, or as it came.
    pub image: Image<u8>,
    /// Whether its rows were moved.
    pub moved: bool,
    /// What was measured.
    pub measure: Measure,
}

/// A band's shift against the reference.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Band {
    /// Its centre's image row.
    y: f64,
    /// Its rows.
    height: usize,
    shift: [f64; 2],
    pub(crate) counts: bool,
}

/// A frame's bands, and where they were shown.
pub(crate) type Banded = (Vec<Band>, Shown);

/// The reference: its grey, and its bands' gain along x and y.
pub(crate) struct Reference {
    grey: Vec<f32>,
    /// Its bands' spectra, each transformed once; none for a band too small to register.
    spectra: Vec<Option<Spectrum>>,
    gain: [f64; 2],
}

impl Reference {
    /// `grey`'s, `w` × `h`, its bands' gain measured against itself moved by [`CALIBRATION`]:
    /// the median of theirs, one band's own scattered by its texture. `grey` given back if
    /// under a third of its bands register even against itself: a blank field, nothing to
    /// steady against.
    pub(crate) fn new(
        grey: Vec<f32>,
        w: usize,
        h: usize,
        layout: &Layout,
    ) -> Result<Self, Vec<f32>> {
        // Content moved by half a pixel each way: each pixel the mean of its 2 × 2 above and
        // to its left.
        let at = |x: usize, y: usize| grey[y * w + x];
        let mut moved = vec![0.0; w * h];
        moved.par_chunks_mut(w).enumerate().for_each(|(y, row)| {
            let up = y.saturating_sub(1);
            for (x, v) in row.iter_mut().enumerate() {
                let left = x.saturating_sub(1);
                *v = (at(left, up) + at(x, up) + at(left, y) + at(x, y)) / 4.0;
            }
        });
        let spectra = layout.spectra(&grey, w);
        let bands = layout.bands(&spectra, &moved, w);
        if bands.iter().filter(|b| b.counts).count() * 3 < layout.n {
            return Err(grey);
        }
        let gain = |b: &Band, axis: usize| {
            let g = b.shift[axis] / CALIBRATION;
            (b.counts && (GAINS[0]..=GAINS[1]).contains(&g)).then_some(g)
        };
        let gain =
            [0, 1].map(|axis| median(bands.iter().filter_map(|b| gain(b, axis))).unwrap_or(1.0));
        Ok(Self {
            grey,
            spectra,
            gain,
        })
    }

    /// `grey`'s bands against it, `w` × `h` as it is, their gain taken out, and those shifted
    /// far along y registered again; none when under a third of them count.
    pub(crate) fn bands(
        &self,
        grey: &[f32],
        w: usize,
        h: usize,
        layout: &Layout,
    ) -> Option<Vec<Band>> {
        let mut bands = layout.bands(&self.spectra, grey, w);
        for b in &mut bands {
            b.shift = [b.shift[0] / self.gain[0], b.shift[1] / self.gain[1]];
        }
        layout.again(&self.grey, grey, (w, h), &mut bands, self.gain);
        (bands.iter().filter(|b| b.counts).count() * 3 >= layout.n).then_some(bands)
    }
}

/// One session's steadier: its reference, the vibration's frequency, and the phasors since
/// the reference was made.
#[derive(Default)]
pub struct Steadier {
    /// The reference.
    reference: Option<Reference>,
    /// The image's size and where it was shown, as the reference was made for.
    shown: Option<(u32, u32, u8, [u64; 3])>,
    /// The frequency, cycles a frame row.
    kappa: Option<f64>,
    /// The frame row's time the frequency is for.
    line_time: Option<Duration>,
    /// The frequency found, and each frequency's power near it over the frames since: the
    /// evidence it is followed by.
    evidence: Option<(f64, Vec<f64>)>,
    /// The first frames' bands, the frequency found from them.
    recent: VecDeque<Banded>,
    /// Each axis's phasors against the reference, the newest last.
    phasors: [VecDeque<(f64, f64)>; 2],
    /// The last image's grey, its buffer kept.
    grey: Vec<f32>,
    /// A buffer kept for the next moved image.
    spare: Vec<u8>,
}

impl std::fmt::Debug for Steadier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Steadier")
            .field("kappa", &self.kappa)
            .field("reference", &self.reference.is_some())
            .finish()
    }
}

impl Steadier {
    /// A steadier with nothing learnt.
    pub fn new() -> Self {
        Self::default()
    }

    /// The reference and the phasors forgotten; the frequency kept, as the vibration's.
    pub fn reset(&mut self) {
        if let Some(r) = self.reference.take() {
            self.grey = r.grey;
        }
        self.phasors = Default::default();
        self.recent.clear();
    }

    /// Everything forgotten, the frequency too.
    pub fn forget(&mut self) {
        self.kappa = None;
        self.evidence = None;
        self.reset();
        self.shown = None;
    }

    /// The frequency, cycles a frame row, once found.
    pub fn frequency(&self) -> Option<f64> {
        self.kappa
    }

    /// `image`, shown as `shown` says, steadied against the reference, and straightened once
    /// the reference's own ripple is known.
    pub fn steady(&mut self, image: Image<u8>, shown: Shown) -> Steadied {
        let (w, h) = (image.width() as usize, image.height() as usize);
        let channels = usize::from(image.channels());
        let as_came = |image, state| Steadied {
            image,
            moved: false,
            measure: Measure {
                state,
                ..Measure::default()
            },
        };
        // Another region or size: another reference, the frequency kept (it is a frame
        // row's).
        let key = (
            image.width(),
            image.height(),
            image.channels(),
            [shown.first, shown.per, shown.across].map(f64::to_bits),
        );
        if self.shown != Some(key) {
            self.reset();
            self.shown = Some(key);
        }
        // Another mode, its frame rows read at another rate: the vibration's the same in Hz, so
        // its frequency a frame row is scaled by their times; with either unknown, found again.
        if shown.line_time != self.line_time {
            let scale = match (self.line_time, shown.line_time) {
                (Some(was), Some(now)) if !was.is_zero() && !now.is_zero() => {
                    Some(now.as_secs_f64() / was.as_secs_f64())
                }
                _ => None,
            };
            match scale {
                Some(r) => {
                    self.kappa = self.kappa.map(|k| k * r);
                    if let Some((found, _)) = self.evidence.as_mut() {
                        *found *= r;
                    }
                }
                None => {
                    self.kappa = None;
                    self.evidence = None;
                }
            }
            self.recent.clear();
            self.line_time = shown.line_time;
        }
        let Some(layout) = Layout::of(w, h).filter(|_| shown.per > 0.0 && shown.across > 0.0)
        else {
            self.reset();
            return as_came(image, State::Passed);
        };
        grey(image.data(), w, channels, &mut self.grey);

        let Some(reference) = self.reference.as_ref() else {
            let grey = std::mem::take(&mut self.grey);
            return match Reference::new(grey, w, h, &layout) {
                Ok(reference) => {
                    self.reference = Some(reference);
                    as_came(image, State::Learning)
                }
                // Passed through at once, not learnt from and then passed through by the next
                // frame, the page's reading changing each frame.
                Err(grey) => {
                    self.reset();
                    self.grey = grey;
                    as_came(image, State::Passed)
                }
            };
        };
        let Some(bands) = reference.bands(&self.grey, w, h, &layout) else {
            self.reset();
            return as_came(image, State::Passed);
        };
        // The frequency: found from the first frames, then followed.
        let kappa = match (self.kappa, self.evidence.as_mut()) {
            (Some(_), Some((found, evidence))) => {
                weigh(evidence, &fits(&[(bands.clone(), shown)], around(*found)));
                let k = peak(*found, evidence);
                self.kappa = Some(k);
                k
            }
            _ => {
                self.recent.push_back((bands.clone(), shown));
                while self.recent.len() > LEARN {
                    self.recent.pop_front();
                }
                let span = layout.span() * shown.per;
                if self.recent.len() < LEARN {
                    return as_came(image, State::Learning);
                }
                let frames: Vec<Banded> = self.recent.iter().cloned().collect();
                let Some((k, evidence, refined)) = frequency(&frames, span, layout.n) else {
                    return as_came(image, State::Learning);
                };
                self.evidence = Some((k, evidence));
                self.kappa = Some(refined);
                self.recent.clear();
                refined
            }
        };
        let Some(fit) =
            Fit::of(&bands, &shown, kappa, true).filter(|f| f.offset() <= MOVED && f.rms <= UNLIKE)
        else {
            self.reset();
            return as_came(image, State::Passed);
        };
        // The circle: this frame's phasors and the reference's own (0, 0).
        for (axis, kept) in self.phasors.iter_mut().enumerate() {
            kept.push_back((fit.axes[axis][1], fit.axes[axis][2]));
            while kept.len() > CIRCLE {
                kept.pop_front();
            }
        }
        let own = straightened(&self.phasors);
        // What the frame's rows are moved back by: against the reference, and its ripple too
        // once known.
        let mut moved = fit.axes;
        if let Some(own) = own {
            for (axis, (a, b)) in own.iter().enumerate() {
                moved[axis][1] += a;
                moved[axis][2] += b;
            }
        }
        let measure = Measure {
            state: if own.is_some() {
                State::Straight
            } else {
                State::Steady
            },
            amplitude: [0, 1].map(|axis| {
                let scale = if axis == 0 { shown.across } else { shown.per };
                moved[axis][1].hypot(moved[axis][2]) * scale
            }),
            frequency: shown
                .line_time
                .filter(|t| !t.is_zero())
                .map_or(0.0, |t| kappa / t.as_secs_f64()),
        };
        if moved.iter().all(|[c, a, b]| c.abs() + a.hypot(*b) < STILL) {
            return Steadied {
                image,
                moved: false,
                measure,
            };
        }
        let mut out = std::mem::take(&mut self.spare);
        out.resize(image.data().len(), 0);
        let by = |y: usize| {
            let phase = TAU * kappa * shown.row(y as f64);
            moved.map(|[c, a, b]| c + a * phase.sin() + b * phase.cos())
        };
        warp(image.data(), w, h, channels, by, &mut out);
        let (width, height, depth) = (image.width(), image.height(), image.channels());
        self.spare = image.into_data();
        Steadied {
            image: Image::new(width, height, depth, out).expect("the image's size"),
            moved: true,
            measure,
        }
    }
}

/// The bands of an image: `n` of `height` rows from `top`, `width` columns from `left`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Layout {
    pub(crate) n: usize,
    top: usize,
    height: usize,
    left: usize,
    width: usize,
}

impl Layout {
    /// An image `w` × `h`'s, if it has room for [`LEAST_BANDS`].
    fn of(w: usize, h: usize) -> Option<Self> {
        Self::up_to(w, h, BANDS)
    }

    /// The same, of `most` bands at most.
    pub(crate) fn up_to(w: usize, h: usize, most: usize) -> Option<Self> {
        let rows = h.checked_sub(2 * MARGIN)?;
        let n = (rows / LEAST_BAND).min(most);
        let width = smooth(w.checked_sub(2 * MARGIN)?);
        (n >= LEAST_BANDS && width >= LEAST_BAND).then(|| Self {
            n,
            top: MARGIN,
            height: rows / n,
            left: (w - width) / 2,
            width,
        })
    }

    /// The image rows the bands span.
    pub(crate) fn span(&self) -> f64 {
        (self.n * self.height) as f64
    }

    /// The band `width` × `height` of `plane`, rows `w` wide, from (`x0`, `y0`).
    fn cut(&self, plane: &[f32], w: usize, x0: usize, y0: usize) -> Vec<f32> {
        (y0..y0 + self.height)
            .flat_map(|y| &plane[y * w + x0..y * w + x0 + self.width])
            .copied()
            .collect()
    }

    /// Each band of `grey`'s spectrum, rows `w` wide, the bands across the cores.
    fn spectra(&self, grey: &[f32], w: usize) -> Vec<Option<Spectrum>> {
        (0..self.n)
            .into_par_iter()
            .map(|i| {
                let band = self.cut(grey, w, self.left, self.top + i * self.height);
                correlating(self.width, self.height, |c| c.spectrum(&band)).ok()
            })
            .collect()
    }

    /// Each band of `grey` registered against the reference's, whose `spectra` they are, rows
    /// `w` wide, the bands across the cores and each on its thread.
    fn bands(&self, spectra: &[Option<Spectrum>], grey: &[f32], w: usize) -> Vec<Band> {
        (0..self.n)
            .into_par_iter()
            .map(|i| {
                let y0 = self.top + i * self.height;
                let band = self.cut(grey, w, self.left, y0);
                let c = match spectra.get(i) {
                    Some(Some(first)) => correlating(self.width, self.height, |c| {
                        c.correlate_spectrum(first, &band)
                    }),
                    _ => Err(tetera_core::Error::invalid_argument("no spectrum")),
                };
                Band {
                    y: y0 as f64 + (self.height as f64 - 1.0) / 2.0,
                    height: self.height,
                    shift: c.as_ref().map_or([0.0; 2], |c| c.shift),
                    counts: c
                        .is_ok_and(|c| c.ratio >= RATIO && c.shift.iter().all(|v| v.is_finite())),
                }
            })
            .collect()
    }

    /// Each counted band of `bands`, its shift [`AGAIN`] or more along y, registered
    /// again against the reference cut its shift's whole pixels over, `h` rows tall, the
    /// remainder divided by `gain`; one the second registration doesn't count keeps its first.
    fn again(
        &self,
        reference: &[f32],
        grey: &[f32],
        (w, h): (usize, usize),
        bands: &mut [Band],
        gain: [f64; 2],
    ) {
        bands.par_iter_mut().enumerate().for_each(|(i, b)| {
            if !b.counts || b.shift[1].abs() < AGAIN {
                return;
            }
            let reach = MARGIN as f64;
            let whole = b.shift.map(|s| s.round().clamp(-reach, reach));
            let y0 = self.top + i * self.height;
            // The reference's band where the frame's content came from.
            let (Some(x), Some(y)) = (
                self.left.checked_add_signed(-(whole[0] as isize)),
                y0.checked_add_signed(-(whole[1] as isize)),
            ) else {
                return;
            };
            if x + self.width > w || y + self.height > h {
                return;
            }
            let (first, second) = (
                self.cut(reference, w, x, y),
                self.cut(grey, w, self.left, y0),
            );
            let c = correlating(self.width, self.height, |c| c.correlate(&first, &second));
            if let Some(c) = c
                .ok()
                .filter(|c| c.ratio >= RATIO && c.shift.iter().all(|v| v.is_finite()))
            {
                b.shift = [0, 1].map(|axis| whole[axis] + c.shift[axis] / gain[axis]);
            }
        });
    }
}

thread_local! {
    /// Each thread's correlators, by size: their plans made once.
    static CORRELATORS: RefCell<HashMap<(usize, usize), Correlator>> =
        RefCell::new(HashMap::new());
}

/// `then` with this thread's correlator of planes `w` × `h`.
fn correlating<T>(
    w: usize,
    h: usize,
    then: impl FnOnce(&mut Correlator) -> tetera_core::Result<T>,
) -> tetera_core::Result<T> {
    CORRELATORS.with(|cell| {
        let mut map = cell.borrow_mut();
        if map.len() >= 4 && !map.contains_key(&(w, h)) {
            map.clear();
        }
        if let std::collections::hash_map::Entry::Vacant(e) = map.entry((w, h)) {
            e.insert(Correlator::new(w, h)?);
        }
        then(map.get_mut(&(w, h)).expect("inserted above"))
    })
}

/// The widest of `2ⁱ3ʲ` no wider than `n`: its transforms quick.
fn smooth(n: usize) -> usize {
    let mut best = 1;
    let mut p2 = 1;
    while p2 <= n {
        let mut p = p2;
        while p <= n {
            best = best.max(p);
            p *= 3;
        }
        p2 *= 2;
    }
    best
}

/// A frame's fit: along x and y, `[c, a, b]`, image pixels; over the bands it kept, the rms
/// left and their shifts' spread about their mean, both axes together, and that mean.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Fit {
    pub(crate) axes: [[f64; 3]; 2],
    pub(crate) rms: f64,
    spread: f64,
    mean: [f64; 2],
}

impl Fit {
    /// The bands' fit at `kappa`, if they determine one. A band's shift is its rows' shifts
    /// averaged, so a sine's along them is less than at its centre: by [`averaged`]. When
    /// `sifted`, the band furthest off the fit made without it is left out while it is past
    /// [`OUTLIER`] and [`OUTLIER_TIMES`] that fit's rms, up to [`OUTLIERS`] of them, so long as
    /// six are kept. Not in the frequency's search: a wrong frequency would leave out the bands
    /// it fits worst.
    pub(crate) fn of(bands: &[Band], shown: &Shown, kappa: f64, sifted: bool) -> Option<Self> {
        let mut attenuation = (0, 1.0);
        let rows: Vec<[f64; 3]> = bands
            .iter()
            .map(|b| {
                if attenuation.0 != b.height {
                    attenuation = (b.height, averaged(b.height, kappa * shown.per));
                }
                let phase = TAU * kappa * shown.row(b.y);
                let a = attenuation.1;
                [1.0, a * phase.sin(), a * phase.cos()]
            })
            .collect();
        let mut kept: Vec<bool> = bands.iter().map(|b| b.counts).collect();
        let mut axes = fitted(bands, &rows, &kept)?;
        for _ in 0..if sifted { OUTLIERS } else { 0 } {
            if kept.iter().filter(|k| **k).count() <= 6 {
                break;
            }
            // Each kept band against the fit without it: the one furthest off, and that fit.
            let counted: Vec<usize> = (0..bands.len()).filter(|i| kept[*i]).collect();
            let Some((worst, far, without)) = counted
                .into_iter()
                .filter_map(|i| {
                    kept[i] = false;
                    let without = fitted(bands, &rows, &kept);
                    kept[i] = true;
                    let without = without?;
                    Some((i, off(&bands[i], &rows[i], &without).sqrt(), without))
                })
                .max_by(|a, b| a.1.total_cmp(&b.1))
            else {
                break;
            };
            kept[worst] = false;
            let rest = left(bands, &rows, &kept, &without).0;
            if far > OUTLIER && far > OUTLIER_TIMES * rest {
                axes = without;
            } else {
                kept[worst] = true;
                break;
            }
        }
        let (rms, n) = left(bands, &rows, &kept, &axes);
        let shifts = || {
            bands
                .iter()
                .zip(&kept)
                .filter(|(_, k)| **k)
                .map(|(b, _)| b.shift)
        };
        let mean = [0, 1].map(|axis| shifts().map(|s| s[axis]).sum::<f64>() / n);
        let spread = shifts()
            .map(|s| (s[0] - mean[0]).powi(2) + (s[1] - mean[1]).powi(2))
            .sum::<f64>();
        Some(Self {
            axes,
            rms,
            spread: (spread / n).sqrt(),
            mean,
        })
    }

    /// The frame's offset's size: the fit's constant's.
    pub(crate) fn offset(&self) -> f64 {
        self.axes[0][0].hypot(self.axes[1][0])
    }
}

/// A sine's along a band `height` rows tall, `cycles` a row, as its shift averages it, against
/// its value at the band's centre: the band's window's square weighting its rows, as phase
/// correlation's cross-power is of two windowed bands.
fn averaged(height: usize, cycles: f64) -> f64 {
    let centre = (height as f64 - 1.0) / 2.0;
    let (mut sum, mut weights) = (0.0, 0.0);
    for r in 0..height {
        let t = (r as f64 + 0.5) / height as f64;
        let w = (0.5 - 0.5 * (TAU * t).cos()).powi(2);
        sum += w * (TAU * cycles * (r as f64 - centre)).cos();
        weights += w;
    }
    sum / weights
}

/// Along x and y, `[c, a, b]` by least squares over the bands `kept`.
fn fitted(bands: &[Band], rows: &[[f64; 3]], kept: &[bool]) -> Option<[[f64; 3]; 2]> {
    let [Some(x), Some(y)] = [0, 1].map(|axis| solve(bands, rows, kept, axis)) else {
        return None;
    };
    Some([x, y])
}

/// A band's residual's square against `axes`, both axes together.
fn off(band: &Band, row: &[f64; 3], axes: &[[f64; 3]; 2]) -> f64 {
    (0..2)
        .map(|axis| {
            let model: f64 = row.iter().zip(&axes[axis]).map(|(r, p)| r * p).sum();
            (band.shift[axis] - model).powi(2)
        })
        .sum()
}

/// The rms residual of the bands `kept` against `axes`, both axes together, and how many.
fn left(bands: &[Band], rows: &[[f64; 3]], kept: &[bool], axes: &[[f64; 3]; 2]) -> (f64, f64) {
    let (sum, n) = bands
        .iter()
        .zip(rows)
        .zip(kept)
        .filter(|(_, k)| **k)
        .fold((0.0, 0.0), |(sum, n), ((b, r), _)| {
            (sum + off(b, r, axes), n + 1.0)
        });
    ((sum / f64::max(n, 1.0)).sqrt(), f64::max(n, 1.0))
}

/// `[c, a, b]` by least squares over the bands `kept`, along `axis`.
fn solve(bands: &[Band], rows: &[[f64; 3]], kept: &[bool], axis: usize) -> Option<[f64; 3]> {
    let mut ata = [[0.0; 3]; 3];
    let mut atb = [0.0; 3];
    for ((b, r), _) in bands.iter().zip(rows).zip(kept).filter(|(_, k)| **k) {
        for i in 0..3 {
            atb[i] += r[i] * b.shift[axis];
            for j in 0..3 {
                ata[i][j] += r[i] * r[j];
            }
        }
    }
    solve3(ata, atb)
}

/// `a·x = b` by Gauss–Jordan with partial pivoting; none if singular.
fn solve3(mut a: [[f64; 3]; 3], mut b: [f64; 3]) -> Option<[f64; 3]> {
    let scale = a.iter().flatten().fold(0.0f64, |m, v| m.max(v.abs()));
    if !(scale.is_finite() && scale > 0.0) {
        return None;
    }
    for c in 0..3 {
        let p = (c..3).max_by(|&i, &j| a[i][c].abs().total_cmp(&a[j][c].abs()))?;
        a.swap(c, p);
        b.swap(c, p);
        let d = a[c][c];
        if d.abs() <= 1e-9 * scale {
            return None;
        }
        let pivot = a[c];
        for r in (0..3).filter(|r| *r != c) {
            let f = a[r][c] / d;
            for (v, p) in a[r].iter_mut().zip(pivot) {
                *v -= f * p;
            }
            b[r] -= f * b[c];
        }
    }
    Some([b[0] / a[0][0], b[1] / a[1][1], b[2] / a[2][2]])
}

/// The frequencies the search tries, cycles a frame row, for bands spanning `span` frame rows
/// in `n` bands: from [`LOWEST`] cycles across them to one each 2.5 bands, by [`STEP`].
fn candidates(span: f64, n: usize) -> impl Iterator<Item = f64> {
    let top = n as f64 / 2.5;
    (0..)
        .map(|i| LOWEST + STEP * f64::from(i))
        .take_while(move |cycles| *cycles <= top)
        .map(move |cycles| cycles / span)
}

/// How well a frequency fits frames: its sine's amplitude, rms over the frames and the axes;
/// what the fits leave, and the shifts' spread about their means, each rms over the frames and
/// the bands kept, both axes together; image pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Fitted {
    kappa: f64,
    amplitude: f64,
    residual: f64,
    spread: f64,
}

/// Each of `candidates`, cycles a frame row, as it fits `frames`. The least residual marks the
/// frequency, not the greatest amplitude: with few cycles across the bands, the sine and the
/// offset are nearly alike, and a frequency too low fits them with a sine far larger than the
/// vibration's (P5.06c).
fn fits(frames: &[Banded], candidates: impl Iterator<Item = f64>) -> Vec<Fitted> {
    candidates
        .filter_map(|kappa| {
            let (mut power, mut left, mut spread, mut n) = (0.0, 0.0, 0.0, 0usize);
            for (bands, shown) in frames {
                let fit = Fit::of(bands, shown, kappa, false)?;
                power += fit.axes.iter().map(|[_, a, b]| a * a + b * b).sum::<f64>();
                left += fit.rms * fit.rms;
                spread += fit.spread * fit.spread;
                n += 1;
            }
            (n > 0).then(|| Fitted {
                kappa,
                amplitude: (power / (2 * n) as f64).sqrt(),
                residual: (left / n as f64).sqrt(),
                spread: (spread / n as f64).sqrt(),
            })
        })
        .collect()
}

/// The best fit of `fits`, the one that leaves the least, and where it is among them.
fn best(fits: &[Fitted]) -> Option<(usize, Fitted)> {
    fits.iter()
        .copied()
        .enumerate()
        .min_by(|a, b| a.1.residual.total_cmp(&b.1.residual))
}

/// The frequency of the search's clear best fit: not at the search's lowest, as a vibration
/// slower still, or a skew, would fit best there; its sine at least [`FOUND`]; and explaining
/// half the shifts' variance about their means or more.
fn found(fits: &[Fitted]) -> Option<f64> {
    let (i, fit) = best(fits)?;
    (i > 0 && fit.amplitude >= FOUND && fit.residual <= fit.spread * 0.5f64.sqrt())
        .then_some(fit.kappa)
}

/// The vibration's frequency in `frames`, their `n` bands spanning `span` frame rows, if it is
/// found: as searched, the evidence about it, each frequency's residual's square, less, to
/// follow it by within [`FOLLOW`], and refined at once to the evidence's peak.
pub(crate) fn frequency(frames: &[Banded], span: f64, n: usize) -> Option<(f64, Vec<f64>, f64)> {
    let k = found(&fits(frames, candidates(span, n)))?;
    let evidence: Vec<f64> = fits(frames, around(k))
        .into_iter()
        .map(|fit| -fit.residual * fit.residual)
        .collect();
    let refined = peak(k, &evidence);
    Some((k, evidence, refined))
}

/// The frequencies the evidence is kept for about `found`: [`STEPS`] either side, to
/// [`FOLLOW`] of it.
fn around(found: f64) -> impl Iterator<Item = f64> {
    (-STEPS..=STEPS).map(move |i| found * (1.0 + FOLLOW * f64::from(i) / f64::from(STEPS)))
}

/// Each frequency's evidence moved [`EVIDENCE`] of the way to what a frame's fit at it leaves,
/// squared and less; none if the frame's fits are fewer, some refused.
fn weigh(evidence: &mut [f64], near: &[Fitted]) {
    if near.len() == evidence.len() {
        for (e, fit) in evidence.iter_mut().zip(near) {
            *e += (-fit.residual * fit.residual - *e) * EVIDENCE;
        }
    }
}

/// The frequency of the evidence's peak about `found`, to a fraction of its step by a parabola
/// through the best and its neighbours.
fn peak(found: f64, evidence: &[f64]) -> f64 {
    let step = found * FOLLOW / f64::from(STEPS);
    let Some((i, &m)) = evidence
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(b.1))
    else {
        return found;
    };
    let at = found + step * (i as f64 - f64::from(STEPS));
    if i == 0 || i + 1 == evidence.len() {
        return at;
    }
    let (l, r) = (evidence[i - 1], evidence[i + 1]);
    let bend = l - 2.0 * m + r;
    if bend < 0.0 {
        at + step * (0.5 * (l - r) / bend).clamp(-0.5, 0.5)
    } else {
        at
    }
}

/// The median of `values`, if any.
fn median(values: impl Iterator<Item = f64>) -> Option<f64> {
    let mut v: Vec<f64> = values.collect();
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied()
}

/// What an axis's phasors against the reference say of its own.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Own {
    /// Not yet known.
    Unknown,
    /// None along it: the frames' phasors all within [`STILL`] of the reference's.
    Flat,
    /// The reference's phasor: minus the circle's centre.
    Circle(f64, f64),
}

/// The reference's own phasor along each axis, once one axis's circle is clear and the other's
/// is clear or flat. Both flat is no vibration, or one locked to the frame rate, whose phase
/// never moves: neither can be straightened.
fn straightened(phasors: &[VecDeque<(f64, f64)>; 2]) -> Option<[(f64, f64); 2]> {
    let own = [own(&phasors[0]), own(&phasors[1])];
    let circles = own.iter().filter(|o| matches!(o, Own::Circle(..))).count();
    let flat = own.iter().filter(|o| matches!(o, Own::Flat)).count();
    (circles >= 1 && circles + flat == 2).then(|| {
        own.map(|o| match o {
            Own::Circle(a, b) => (a, b),
            _ => (0.0, 0.0),
        })
    })
}

/// The reference's own phasor along an axis, from the frames' phasors against it: minus the
/// centre of the circle through them and `(0, 0)`, once they are enough, lie near it, and span
/// [`SPAN`] about it.
fn own(phasors: &VecDeque<(f64, f64)>) -> Own {
    if phasors.len() + 1 < CIRCLE_LEAST {
        return Own::Unknown;
    }
    if phasors.iter().all(|(a, b)| a.hypot(*b) < STILL) {
        return Own::Flat;
    }
    let points: Vec<(f64, f64)> = phasors.iter().copied().chain([(0.0, 0.0)]).collect();
    let Some(((cx, cy), radius)) = circle(&points) else {
        return Own::Unknown;
    };
    let off = (points
        .iter()
        .map(|(x, y)| ((x - cx).hypot(y - cy) - radius).powi(2))
        .sum::<f64>()
        / points.len() as f64)
        .sqrt();
    if radius < STILL || off > 0.25 * radius + STILL {
        return Own::Unknown;
    }
    let mut angles: Vec<f64> = points.iter().map(|(x, y)| (y - cy).atan2(x - cx)).collect();
    angles.sort_by(f64::total_cmp);
    let gap = angles
        .windows(2)
        .map(|w| w[1] - w[0])
        .chain([angles[0] + TAU - angles[angles.len() - 1]])
        .fold(0.0, f64::max);
    if TAU - gap >= SPAN {
        Own::Circle(-cx, -cy)
    } else {
        Own::Unknown
    }
}

/// The circle through `points` by Kåsa's least squares, `x² + y² + Dx + Ey + F = 0`: its
/// centre and radius.
fn circle(points: &[(f64, f64)]) -> Option<((f64, f64), f64)> {
    let mut ata = [[0.0; 3]; 3];
    let mut atb = [0.0; 3];
    for &(x, y) in points {
        let r = [x, y, 1.0];
        let z = -(x * x + y * y);
        for i in 0..3 {
            atb[i] += r[i] * z;
            for j in 0..3 {
                ata[i][j] += r[i] * r[j];
            }
        }
    }
    let [d, e, f] = solve3(ata, atb)?;
    let (cx, cy) = (-d / 2.0, -e / 2.0);
    let r2 = cx * cx + cy * cy - f;
    (r2 > 0.0).then(|| ((cx, cy), r2.sqrt()))
}

/// An image's grey into `out`: `(R + 2G + B) / 4` of three channels or more, else its first;
/// rows `w` wide.
fn grey(data: &[u8], w: usize, channels: usize, out: &mut Vec<f32>) {
    // Blocks of rows: a row's work is too little to hand a thread.
    const ROWS: usize = 32;
    out.resize(data.len() / channels, 0.0);
    out.par_chunks_mut(w.max(1) * ROWS)
        .zip(data.par_chunks(w.max(1) * channels * ROWS))
        .for_each(|(out, rows)| match channels {
            3.. => {
                for (o, p) in out.iter_mut().zip(rows.chunks_exact(channels)) {
                    let sum = u16::from(p[0]) + 2 * u16::from(p[1]) + u16::from(p[2]);
                    *o = f32::from(sum) * 0.25;
                }
            }
            _ => {
                for (o, p) in out.iter_mut().zip(rows.chunks_exact(channels.max(1))) {
                    *o = f32::from(p[0]);
                }
            }
        });
}

/// `data`, `w` × `h` of `channels`, each row `y` moved back by `by(y)`, `[dₓ, d_y]`:
/// `in(x + dₓ, y + d_y)` bilinearly, the edges clamped, into `out`. A row's shift is the same
/// along it, so its weights are too: in 256ths, a sixth of a percent of a pixel at most from
/// the shift's own, so the sums are whole numbers.
fn warp(
    data: &[u8],
    w: usize,
    h: usize,
    channels: usize,
    by: impl Fn(usize) -> [f64; 2] + Sync,
    out: &mut [u8],
) {
    let row_len = w * channels;
    out.par_chunks_mut(row_len)
        .enumerate()
        .for_each(|(y, row)| {
            let [dx, dy] = by(y);
            let sy = (y as f64 + dy).clamp(0.0, (h - 1) as f64);
            let y0 = sy.floor() as usize;
            let y1 = (y0 + 1).min(h - 1);
            let wy = ((sy - y0 as f64) * 256.0).round() as u32;
            let (r0, r1) = (
                &data[y0 * row_len..][..row_len],
                &data[y1 * row_len..][..row_len],
            );
            let ix = dx.floor();
            let wx = ((dx - ix) * 256.0).round() as u32;
            let ix = ix as i64;
            let mix = |a0: u8, a1: u8, b0: u8, b1: u8| {
                let top = u32::from(a0) * (256 - wx) + u32::from(a1) * wx;
                let bottom = u32::from(b0) * (256 - wx) + u32::from(b1) * wx;
                ((top * (256 - wy) + bottom * wy + (1 << 15)) >> 16) as u8
            };
            // The columns whose neighbours are both inside, unclamped: `lo..hi`.
            let lo = (-ix).clamp(0, w as i64) as usize;
            let hi = (w as i64 - 1 - ix).clamp(lo as i64, w as i64) as usize;
            let column = |x: i64| x.clamp(0, w as i64 - 1) as usize;
            for x in (0..lo).chain(hi..w) {
                let (x0, x1) = (column(x as i64 + ix), column(x as i64 + ix + 1));
                for c in 0..channels {
                    row[x * channels + c] = mix(
                        r0[x0 * channels + c],
                        r0[x1 * channels + c],
                        r1[x0 * channels + c],
                        r1[x1 * channels + c],
                    );
                }
            }
            if hi > lo {
                let from = (lo as i64 + ix) as usize * channels;
                let n = (hi - lo) * channels;
                let (a0, a1) = (&r0[from..][..n], &r0[from + channels..][..n]);
                let (b0, b1) = (&r1[from..][..n], &r1[from + channels..][..n]);
                let outs = &mut row[lo * channels..hi * channels];
                for (k, o) in outs.iter_mut().enumerate() {
                    *o = mix(a0[k], a1[k], b0[k], b1[k]);
                }
            }
        });
}

#[cfg(test)]
mod tests;
