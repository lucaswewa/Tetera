//! Phase correlation (Kuglin and Hines, 1975), weighted to find its peak to a fraction of a
//! pixel (Takita et al., 2003).
//!
//! 1. Each picture has its mean taken away, and is faded to zero at its edges by a Hann window
//!    (Harris, 1978). Otherwise the edges themselves would match best at no shift.
//! 2. Both go through the 2D Fourier transform. At each frequency, only the difference in phase
//!    is kept: `F₂ · F₁* / |F₂ · F₁*|`.
//! 3. Each frequency is weighted by a Gaussian, which lowers the high ones. They hold mostly
//!    noise, and would make the peak a single spike.
//! 4. Transformed back, that has one peak, at the shift of the second's content against the
//!    first's. A peak past the middle stands for a negative shift. Thanks to the weights, the
//!    peak is a Gaussian of a known width.
//! 5. The peak is looked for only within the radius along each axis.
//! 6. The middle of the Gaussian through the peak and its two neighbours, along each axis, gives
//!    the fraction of a pixel (Willert and Gharib, 1991).
//! 7. The peak's height, against the sum of the weights, says how much of the two pictures'
//!    detail agrees on the shift: 1 for all of it.

use crate::Picture;
use crate::fft::transform;
use rustfft::num_complex::Complex64;
use std::f64::consts::PI;

/// The width (σ), in pixels, of the peak: the Gaussian the phase is weighted by makes it one.
const PEAK: f64 = 1.5;

/// The shift of `second`'s content against `first`'s, the two the same size, in pixels: if
/// `second` shows at `u` what `first` shows at `u − s`, it is `s`. It is looked for only within
/// `radius` pixels of none: `radius[0]` across, `radius[1]` down. With it, the peak's height:
/// 1 if every frequency agrees on the shift, about 0 if none does (Takita et al., 2003). `None`
/// if the two differ in size, or show no detail at all.
pub(crate) fn correlate(
    first: &Picture,
    second: &Picture,
    radius: [f64; 2],
) -> Option<([f64; 2], f64)> {
    let (w, h) = (first.width(), first.height());
    if (w, h) != (second.width(), second.height()) {
        return None;
    }
    let mut a = windowed(first);
    let mut b = windowed(second);
    transform(&mut a, w, h, false);
    transform(&mut b, w, h, false);
    // Each frequency's difference in phase, alone, weighted by a Gaussian; one with no power
    // stays none.
    let mut whole = 0.0;
    let weight = |k: usize, n: usize| {
        let w = 2.0 * PI * signed(k, n) / n as f64 * PEAK;
        (-w * w / 2.0).exp()
    };
    let across: Vec<f64> = (0..w).map(|k| weight(k, w)).collect();
    for (k, (x, y)) in a.iter_mut().zip(&b).enumerate() {
        let cross = y * x.conj();
        let norm = cross.norm();
        *x = if norm > 0.0 {
            let weight = across[k % w] * weight(k / w, h);
            whole += weight;
            cross / norm * weight
        } else {
            Complex64::default()
        };
    }
    if whole == 0.0 {
        return None;
    }
    transform(&mut a, w, h, true);
    let surface: Vec<f64> = a.iter().map(|c| c.re).collect();
    let at = |x: usize, y: usize| surface[y * w + x];
    let (px, py) = highest(&surface, w, h, radius)?;
    let dx = fraction(at((px + w - 1) % w, py), at(px, py), at((px + 1) % w, py));
    let dy = fraction(at(px, (py + h - 1) % h), at(px, py), at(px, (py + 1) % h));
    let height = at(px, py) * (w * h) as f64 / whole;
    Some(([signed(px, w) + dx, signed(py, h) + dy], height))
}

/// The place of the highest point of `surface`, `width` × `height` row by row, that stands
/// for a shift within `radius` along each axis. Past the middle of an axis, a place stands for
/// a negative shift. `None` if no place is within it.
fn highest(
    surface: &[f64],
    width: usize,
    height: usize,
    radius: [f64; 2],
) -> Option<(usize, usize)> {
    let within = |k: usize, n: usize, radius: f64| signed(k, n).abs() <= radius;
    let mut best: Option<(usize, usize)> = None;
    for y in (0..height).filter(|&y| within(y, height, radius[1])) {
        for x in (0..width).filter(|&x| within(x, width, radius[0])) {
            let here = surface[y * width + x];
            if best.is_none_or(|(bx, by)| here > surface[by * width + bx]) {
                best = Some((x, y));
            }
        }
    }
    best
}

/// How far past the peak, `peak`, the true one lies, a fraction of a pixel, from its
/// neighbours `before` and `after`: the middle of the Gaussian through the three (Willert and
/// Gharib, 1991). 0 if a neighbour isn't above 0.
fn fraction(before: f64, peak: f64, after: f64) -> f64 {
    if before <= 0.0 || after <= 0.0 {
        return 0.0;
    }
    let (before, peak, after) = (before.ln(), peak.ln(), after.ln());
    let bend = before - 2.0 * peak + after;
    if bend >= 0.0 {
        return 0.0;
    }
    (before - after) / (2.0 * bend)
}

/// Place `k` of `n` around a circle, as a shift: past the middle, it is negative.
fn signed(k: usize, n: usize) -> f64 {
    if k > n / 2 {
        k as f64 - n as f64
    } else {
        k as f64
    }
}

/// `picture`, its mean taken away and faded to zero at its edges by a Hann window.
fn windowed(picture: &Picture) -> Vec<Complex64> {
    let (w, h) = (picture.width(), picture.height());
    let values = picture.values();
    let mean = values.iter().map(|v| f64::from(*v)).sum::<f64>() / values.len() as f64;
    let across: Vec<f64> = (0..w).map(|x| hann(x, w)).collect();
    (0..h)
        .flat_map(|y| {
            let down = hann(y, h);
            let across = &across;
            (0..w).map(move |x| {
                let v = (f64::from(values[y * w + x]) - mean) * across[x] * down;
                Complex64::new(v, 0.0)
            })
        })
        .collect()
}

/// The Hann window's weight for pixel `k` of `n` (Harris, 1978): near 0 at the two ends, and
/// near 1 in the middle.
fn hann(k: usize, n: usize) -> f64 {
    0.5 - 0.5 * (2.0 * PI * (k as f64 + 0.5) / n as f64).cos()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fraction_is_the_middle_of_the_gaussian_through_three_points() {
        // A Gaussian of the peak's width, a quarter of a pixel past the peak.
        let gaussian = |x: f64| (-x * x / (2.0 * PEAK * PEAK)).exp();
        let (before, peak, after) = (gaussian(-1.25), gaussian(-0.25), gaussian(0.75));
        assert!((fraction(before, peak, after) - 0.25).abs() < 1e-12);
        assert!((fraction(after, peak, before) + 0.25).abs() < 1e-12);
        // A neighbour not above 0, or three points not bending down: none.
        assert_eq!(fraction(-0.1, 1.0, 0.5), 0.0);
        assert_eq!(fraction(0.5, 1.0, 0.0), 0.0);
        assert_eq!(fraction(0.5, 0.5, 0.5), 0.0);
    }

    #[test]
    fn a_place_past_the_middle_is_a_negative_shift() {
        assert_eq!(
            [signed(0, 8), signed(4, 8), signed(5, 8), signed(7, 8)],
            [0.0, 4.0, -3.0, -1.0]
        );
    }

    #[test]
    fn the_highest_point_is_looked_for_only_within_the_radius() {
        // 8 × 6, highest at 3 pixels left and 2 down, then at none, then at 1 right.
        let (w, h) = (8, 6);
        let mut surface = vec![0.0; w * h];
        surface[2 * w + 5] = 3.0;
        surface[0] = 2.0;
        surface[1] = 1.0;
        assert_eq!(highest(&surface, w, h, [3.0, 2.0]), Some((5, 2)));
        assert_eq!(highest(&surface, w, h, [2.5, 2.0]), Some((0, 0)));
        assert_eq!(highest(&surface, w, h, [3.0, 1.5]), Some((0, 0)));
        surface[0] = 0.0;
        assert_eq!(highest(&surface, w, h, [1.0, 0.0]), Some((1, 0)));
        assert_eq!(highest(&surface, w, h, [-1.0, 0.0]), None);
    }

    #[test]
    fn the_window_fades_evenly_to_its_two_ends() {
        let n = 8;
        let weights: Vec<f64> = (0..n).map(|k| hann(k, n)).collect();
        for k in 0..n {
            assert!(
                (weights[k] - weights[n - 1 - k]).abs() < 1e-12,
                "{weights:?}"
            );
        }
        assert!(weights[0] < 0.05 && weights[3] > 0.95, "{weights:?}");
        assert!(
            (weights.iter().sum::<f64>() - 4.0).abs() < 1e-12,
            "{weights:?}"
        );
    }

    #[test]
    fn pictures_of_two_sizes_have_no_shift() {
        let a = Picture::new(4, 3, (0..12).map(|v| v as f32).collect()).expect("12 values");
        let b = Picture::new(3, 4, (0..12).map(|v| v as f32).collect()).expect("12 values");
        assert_eq!(correlate(&a, &b, [1.0, 1.0]), None);
        assert!(correlate(&a, &a, [1.0, 1.0]).is_some());
    }
}
