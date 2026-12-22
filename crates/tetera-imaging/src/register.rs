//! Registration by phase correlation (P1.18b; Kuglin and Hines, 1975): the shift between two
//! images of the same scene, to a fraction of a pixel.
//!
//! Each image has its mean taken away and is weighted by a Hann window, so its edges don't
//! correlate; the shift of the second against the first is the peak of the inverse transform
//! of `F₂ · F₁* / |F₂ · F₁*|`, a peak past the middle wrapping to a negative shift, refined
//! by a parabola through the peak and its two neighbours along each axis. The cross-power
//! spectrum is weighted by a raised cosine falling to 0 at a quarter of a cycle a pixel:
//! beyond, its phases are mostly noise's, and the smoother peak suits the parabola.
//!
//! [`register`] makes it two passes, the second over the planes' overlap at the whole pixels
//! the first found: content one plane shows and the other doesn't would pull the fraction.
//! On a textured scene with 1 % noise it finds the shift within 0.03 pixels, against 0.4
//! from one pass without the weighting. Calibration registers mosaics by their green image,
//! each 2 × 2 tile's mean of its two greens.

use crate::deconvolve::Transform;
use crate::image::Mosaic;
use rayon::prelude::*;
use rustfft::num_complex::Complex32;
use rustfft::{Fft, FftPlanner};
use std::sync::Arc;
use tetera_core::frame::format::Channel;
use tetera_core::{Error, Result};

/// A grey image of `f32`s, row by row.
#[derive(Debug, Clone, PartialEq)]
pub struct Plane {
    /// Its width.
    pub width: usize,
    /// Its height.
    pub height: usize,
    /// Its values.
    pub values: Vec<f32>,
}

impl Plane {
    /// A plane of `values`, which must number `width × height`.
    pub fn new(width: usize, height: usize, values: Vec<f32>) -> Result<Self> {
        if values.len() != width * height || width == 0 || height == 0 {
            return Err(Error::invalid_argument(format!(
                "a {width} × {height} plane of {} values",
                values.len()
            )));
        }
        Ok(Self {
            width,
            height,
            values,
        })
    }

    /// A mosaic's green image: each whole 2 × 2 tile's mean of its two greens.
    pub fn green(mosaic: &Mosaic) -> Result<Self> {
        let layout = mosaic.layout();
        let (w, h) = ((layout.width / 2) as usize, (layout.height / 2) as usize);
        let sites = mosaic.sites();
        let stride = layout.width as usize;
        let greens: Vec<(usize, usize)> = [(0, 0), (1, 0), (0, 1), (1, 1)]
            .into_iter()
            .filter(|&(x, y)| {
                matches!(
                    layout.pattern.channel_at(x, y),
                    Channel::GreenOnRed | Channel::GreenOnBlue
                )
            })
            .map(|(x, y)| (x as usize, y as usize))
            .collect();
        let values = (0..w * h)
            .into_par_iter()
            .map(|k| {
                let (i, j) = (k % w, k / w);
                let sum: f32 = greens
                    .iter()
                    .map(|&(x, y)| f32::from(sites[(2 * j + y) * stride + 2 * i + x]))
                    .sum();
                sum / 2.0
            })
            .collect();
        Self::new(w, h, values)
    }

    /// Its central region, the largest whole multiples of `multiple` each way.
    pub fn central(&self, multiple: usize) -> Result<Self> {
        let (w, h) = (
            self.width / multiple * multiple,
            self.height / multiple * multiple,
        );
        if w == 0 || h == 0 {
            return Err(Error::invalid_argument(format!(
                "a {} × {} plane has no central region of multiples of {multiple}",
                self.width, self.height
            )));
        }
        let (x0, y0) = ((self.width - w) / 2, (self.height - h) / 2);
        let values = (0..h)
            .flat_map(|j| {
                let start = (y0 + j) * self.width + x0;
                self.values[start..start + w].iter().copied()
            })
            .collect();
        Self::new(w, h, values)
    }
}

/// What phase correlation found.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Correlation {
    /// The second image's content against the first's, pixels: where it has moved to, along
    /// x and along y.
    pub shift: [f64; 2],
    /// The correlation's peak.
    pub peak: f64,
    /// The peak's height against the next highest, away from it: how sure the shift is.
    pub ratio: f64,
}

/// How far from the peak, pixels each way, the next highest is looked for beyond.
const PEAK_REACH: usize = 3;

/// The shift of `second`'s content against `first`'s, the two the same size, by phase
/// correlation.
pub fn phase_correlate(first: &Plane, second: &Plane) -> Result<Correlation> {
    if (first.width, first.height) != (second.width, second.height) {
        return Err(Error::invalid_argument(format!(
            "planes of {} × {} and {} × {}: the same size to register",
            first.width, first.height, second.width, second.height
        )));
    }
    let (w, h) = (first.width, first.height);
    if !registrable(w, h) {
        return Err(Error::invalid_argument(format!(
            "a {w} × {h} plane: too small to register, {} each way at the least",
            2 * PEAK_REACH + 2
        )));
    }
    let mut transform = Transform::new([w, h, 1]);
    let window = hann(w, h);
    let mut a = windowed(first, &window);
    let mut b = windowed(second, &window);
    transform.run(&mut a, false);
    transform.run(&mut b, false);
    // The cross-power spectrum, each frequency's phase alone; one with no power stays none.
    a.par_iter_mut().zip(&b).for_each(|(x, y)| {
        let cross = y * x.conj();
        let norm = cross.norm();
        *x = if norm > 0.0 {
            cross / norm
        } else {
            Complex32::default()
        };
    });
    // Weighted towards the low frequencies: beyond, the phases are mostly noise's, and the
    // peak they leave is smooth enough for a parabola.
    let (wx, wy) = (spectral(w), spectral(h));
    a.par_iter_mut()
        .enumerate()
        .for_each(|(k, v)| *v *= wx[k % w] * wy[k / w]);
    transform.run(&mut a, true);
    let surface: Vec<f32> = a.iter().map(|c| c.re).collect();
    located(&surface, w, h)
}

/// The correlation surface's peak, `w` × `h`, as a shift to a fraction of a pixel.
fn located(surface: &[f32], w: usize, h: usize) -> Result<Correlation> {
    // The first of equal peaks: a flat field's are all 0, and its shift none.
    let (k, &peak) = surface
        .iter()
        .enumerate()
        .reduce(|best, next| if next.1 > best.1 { next } else { best })
        .ok_or_else(|| Error::internal("an empty correlation"))?;
    let (px, py) = (k % w, k / w);
    let at = |x: usize, y: usize| f64::from(surface[y * w + x]);
    let next = next_highest(surface, w, px, py);
    let fraction = |before: f64, middle: f64, after: f64| {
        let curve = before - 2.0 * middle + after;
        if curve < 0.0 {
            0.5 * (before - after) / curve
        } else {
            0.0
        }
    };
    let dx = fraction(at((px + w - 1) % w, py), at(px, py), at((px + 1) % w, py));
    let dy = fraction(at(px, (py + h - 1) % h), at(px, py), at(px, (py + 1) % h));
    Ok(Correlation {
        shift: [wrapped(px, w) + dx, wrapped(py, h) + dy],
        peak: f64::from(peak),
        ratio: f64::from(peak) / f64::from(next.max(f32::MIN_POSITIVE)),
    })
}

/// Phase correlation of planes of one size, as [`phase_correlate`] does it, its transforms
/// planned once and run on the calling thread (P5.06c). For many small planes at once, each on
/// a thread of its own: `phase_correlate` plans its transforms on every call and spreads them
/// across the cores, which for a band of 1,336 × 27 took 10 ms on 24 threads against 1 ms on
/// one.
pub struct Correlator {
    width: usize,
    height: usize,
    /// Along x, forward and back.
    rows: [Arc<dyn Fft<f32>>; 2],
    /// Along y, forward and back.
    columns: [Arc<dyn Fft<f32>>; 2],
    window: Vec<f32>,
    /// Each frequency's weight, in the transform's order.
    weights: Vec<f32>,
    first: Vec<Complex32>,
    second: Vec<Complex32>,
    column: Vec<Complex32>,
    scratch: Vec<Complex32>,
}

impl std::fmt::Debug for Correlator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Correlator({} × {})", self.width, self.height)
    }
}

impl Correlator {
    /// A correlator of planes `width` × `height`.
    pub fn new(width: usize, height: usize) -> Result<Self> {
        if !registrable(width, height) {
            return Err(Error::invalid_argument(format!(
                "a {width} × {height} plane: too small to register, {} each way at the least",
                2 * PEAK_REACH + 2
            )));
        }
        let mut planner = FftPlanner::new();
        let rows = [
            planner.plan_fft_forward(width),
            planner.plan_fft_inverse(width),
        ];
        let columns = [
            planner.plan_fft_forward(height),
            planner.plan_fft_inverse(height),
        ];
        let scratch = rows
            .iter()
            .chain(&columns)
            .map(|f| f.get_inplace_scratch_len())
            .max()
            .unwrap_or(0);
        let (wx, wy) = (spectral(width), spectral(height));
        let n = width * height;
        Ok(Self {
            width,
            height,
            rows,
            columns,
            window: hann(width, height),
            weights: (0..n).map(|k| wx[k % width] * wy[k / width]).collect(),
            first: vec![Complex32::default(); n],
            second: vec![Complex32::default(); n],
            column: vec![Complex32::default(); height],
            scratch: vec![Complex32::default(); scratch],
        })
    }

    /// Its planes' width and height.
    pub fn size(&self) -> (usize, usize) {
        (self.width, self.height)
    }

    /// The shift of `second`'s content against `first`'s, each `width × height` values row by
    /// row, as [`phase_correlate`] finds it.
    pub fn correlate(&mut self, first: &[f32], second: &[f32]) -> Result<Correlation> {
        self.check(first)?;
        self.check(second)?;
        filled(&mut self.first, first, &self.window);
        transformed(
            &mut self.first,
            self.width,
            [&self.rows[0], &self.columns[0]],
            &mut self.column,
            &mut self.scratch,
        );
        self.against(second)
    }

    /// `plane`'s spectrum, `width × height` values row by row, for it to be registered against
    /// many by [`Correlator::correlate_spectrum`] and transformed once (P5.06c).
    pub fn spectrum(&mut self, plane: &[f32]) -> Result<Spectrum> {
        self.check(plane)?;
        let mut values = vec![Complex32::default(); plane.len()];
        filled(&mut values, plane, &self.window);
        transformed(
            &mut values,
            self.width,
            [&self.rows[0], &self.columns[0]],
            &mut self.column,
            &mut self.scratch,
        );
        Ok(Spectrum {
            width: self.width,
            height: self.height,
            values,
        })
    }

    /// The shift of `second`'s content against that of the plane `first` is the spectrum of,
    /// as [`Correlator::correlate`] finds it.
    pub fn correlate_spectrum(&mut self, first: &Spectrum, second: &[f32]) -> Result<Correlation> {
        if (first.width, first.height) != (self.width, self.height) {
            return Err(Error::invalid_argument(format!(
                "a spectrum of {} × {} to a {} × {} correlator",
                first.width, first.height, self.width, self.height
            )));
        }
        self.check(second)?;
        self.first.copy_from_slice(&first.values);
        self.against(second)
    }

    /// Whether `plane` is this correlator's size.
    fn check(&self, plane: &[f32]) -> Result<()> {
        if plane.len() != self.width * self.height {
            return Err(Error::invalid_argument(format!(
                "a plane of {} values to a {} × {} correlator",
                plane.len(),
                self.width,
                self.height
            )));
        }
        Ok(())
    }

    /// `second`'s shift against the plane whose spectrum is in `self.first`.
    fn against(&mut self, second: &[f32]) -> Result<Correlation> {
        filled(&mut self.second, second, &self.window);
        transformed(
            &mut self.second,
            self.width,
            [&self.rows[0], &self.columns[0]],
            &mut self.column,
            &mut self.scratch,
        );
        // The cross-power spectrum, each frequency's phase alone, weighted as
        // `phase_correlate`'s.
        for ((x, y), w) in self.first.iter_mut().zip(&self.second).zip(&self.weights) {
            let cross = y * x.conj();
            let norm = cross.norm();
            *x = if norm > 0.0 {
                cross / norm * *w
            } else {
                Complex32::default()
            };
        }
        transformed(
            &mut self.first,
            self.width,
            [&self.rows[1], &self.columns[1]],
            &mut self.column,
            &mut self.scratch,
        );
        let surface: Vec<f32> = self.first.iter().map(|c| c.re).collect();
        located(&surface, self.width, self.height)
    }
}

/// A plane's spectrum as a [`Correlator`] of its size makes it: its mean taken out, windowed
/// and transformed (P5.06c).
#[derive(Clone)]
pub struct Spectrum {
    width: usize,
    height: usize,
    values: Vec<Complex32>,
}

impl std::fmt::Debug for Spectrum {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Spectrum({} × {})", self.width, self.height)
    }
}

/// `values`' mean taken out and windowed by `window`, into `out`.
fn filled(out: &mut [Complex32], values: &[f32], window: &[f32]) {
    let mean = values.iter().map(|v| f64::from(*v)).sum::<f64>() / values.len().max(1) as f64;
    for ((o, v), w) in out.iter_mut().zip(values).zip(window) {
        *o = Complex32::new((f64::from(*v) - mean) as f32 * w, 0.0);
    }
}

/// `data`, rows `w` wide, transformed along x then along y by `plans`, on this thread.
fn transformed(
    data: &mut [Complex32],
    w: usize,
    plans: [&Arc<dyn Fft<f32>>; 2],
    column: &mut [Complex32],
    scratch: &mut [Complex32],
) {
    let h = data.len() / w;
    if w > 1 {
        for row in data.chunks_exact_mut(w) {
            plans[0].process_with_scratch(row, scratch);
        }
    }
    if h > 1 {
        for x in 0..w {
            for (y, c) in column.iter_mut().enumerate() {
                *c = data[y * w + x];
            }
            plans[1].process_with_scratch(column, scratch);
            for (y, c) in column.iter().enumerate() {
                data[y * w + x] = *c;
            }
        }
    }
}

/// The shift of `second`'s content against `first`'s, in two passes: phase correlation of
/// the whole planes, then of their overlap at the whole pixels the first found, so content
/// only one of them shows doesn't pull the fraction. Its peak and ratio are the first's.
pub fn register(first: &Plane, second: &Plane) -> Result<Correlation> {
    let whole = phase_correlate(first, second)?;
    let [sx, sy] = whole.shift.map(|v| v.round() as i64);
    let w = first.width as i64;
    let Some([(x0, x1), (y0, y1)]) = overlap(first.width, first.height, [sx, sy]) else {
        return Ok(whole);
    };
    let crop = |p: &Plane, dx: i64, dy: i64| {
        let values = (y0..y1)
            .flat_map(|y| (x0..x1).map(move |x| ((y + dy) * w + x + dx) as usize))
            .map(|k| p.values[k])
            .collect();
        Plane::new((x1 - x0) as usize, (y1 - y0) as usize, values)
    };
    let fine = phase_correlate(&crop(first, 0, 0)?, &crop(second, sx, sy)?)?;
    Ok(Correlation {
        shift: [sx as f64 + fine.shift[0], sy as f64 + fine.shift[1]],
        ..whole
    })
}

/// Whether a plane of `w` × `h` can be registered: wider and taller than the peak's reach
/// either side of it, with room for the next highest beyond.
fn registrable(w: usize, h: usize) -> bool {
    let least = 2 * PEAK_REACH + 2;
    w >= least && h >= least
}

/// The overlap of two planes of `w` × `h`, the second's content moved `shift` whole pixels:
/// the first's columns and rows the second shows too, if it can be registered.
fn overlap(w: usize, h: usize, [sx, sy]: [i64; 2]) -> Option<[(i64, i64); 2]> {
    let (w, h) = (w as i64, h as i64);
    let (x0, x1) = ((-sx).max(0), (w - sx).min(w));
    let (y0, y1) = ((-sy).max(0), (h - sy).min(h));
    registrable((x1 - x0).max(0) as usize, (y1 - y0).max(0) as usize)
        .then_some([(x0, x1), (y0, y1)])
}

/// The highest of `surface`, a plane of rows `w` wide, more than `PEAK_REACH` pixels from
/// (`px`, `py`) along x or along y, the plane wrapping round each way.
fn next_highest(surface: &[f32], w: usize, px: usize, py: usize) -> f32 {
    let h = surface.len() / w;
    // Within reach of the peak along an axis of `n`, the short way round.
    let near = |a: usize, b: usize, n: usize| {
        let d = a.abs_diff(b);
        d.min(n - d) <= PEAK_REACH
    };
    surface
        .iter()
        .enumerate()
        .filter(|(i, _)| !(near(i % w, px, w) && near(i / w, py, h)))
        .map(|(_, v)| *v)
        .fold(f32::MIN, f32::max)
}

/// A peak at `p` of `n` as a shift: past the middle, the other way.
fn wrapped(p: usize, n: usize) -> f64 {
    if p > n / 2 {
        p as f64 - n as f64
    } else {
        p as f64
    }
}

/// How far the spectrum's weight reaches, cycles a pixel: a raised cosine from 1 at none to
/// 0 here.
pub const SPECTRAL_REACH: f64 = 0.25;

/// Each frequency's weight along an axis of `n`, in the transform's order.
fn spectral(n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| {
            let f = i.min(n - i) as f64 / n as f64;
            if f.abs() >= SPECTRAL_REACH {
                0.0
            } else {
                (std::f64::consts::PI * f / (2.0 * SPECTRAL_REACH))
                    .cos()
                    .powi(2) as f32
            }
        })
        .collect()
}

/// A Hann window over `w` × `h`: each pixel's weight, its column's times its row's.
pub(crate) fn hann(w: usize, h: usize) -> Vec<f32> {
    let along = |n: usize| -> Vec<f32> {
        (0..n)
            .map(|i| {
                let t = (i as f64 + 0.5) / n as f64;
                (0.5 - 0.5 * (std::f64::consts::TAU * t).cos()) as f32
            })
            .collect()
    };
    let (x, y) = (along(w), along(h));
    (0..w * h).map(|k| x[k % w] * y[k / w]).collect()
}

/// `plane` less its mean, under `window`, as complex values.
pub(crate) fn windowed(plane: &Plane, window: &[f32]) -> Vec<Complex32> {
    let mean = plane.values.iter().map(|v| f64::from(*v)).sum::<f64>() / plane.values.len() as f64;
    plane
        .values
        .par_iter()
        .zip(window)
        .map(|(v, w)| Complex32::new((f64::from(*v) - mean) as f32 * w, 0.0))
        .collect()
}

#[cfg(test)]
mod tests;
