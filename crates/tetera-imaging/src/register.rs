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
    // The first of equal peaks: a flat field's are all 0, and its shift none.
    let (k, &peak) = surface
        .iter()
        .enumerate()
        .reduce(|best, next| if next.1 > best.1 { next } else { best })
        .ok_or_else(|| Error::internal("an empty correlation"))?;
    let (px, py) = (k % w, k / w);
    let at = |x: usize, y: usize| f64::from(surface[y * w + x]);
    let next = next_highest(&surface, w, px, py);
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
