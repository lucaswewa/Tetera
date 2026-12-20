//! A checkerboard's grid in a plane (P5.04b): its two diagonals' periods and angles, from the
//! plane's power spectrum.
//!
//! A checkerboard of side *s* is the product of two square waves of period 2*s* along its
//! edges, each with odd harmonics only; the transform of a product is the convolution of the
//! transforms (Bracewell, *The Fourier Transform and Its Applications*, 3rd ed., 2000). So its
//! power lies at (*m*, *n*) / 2*s* for odd *m* and *n*, turned with the board, the strongest the
//! four (±1, ±1) / 2*s*, on its diagonals, at right angles; none along its edges.
//!
//! The plane is levelled first: less the polynomial of degree 4 in *x* and *y* that fits it
//! best, and over it, or over a tenth of the plane's mean where it is less, so the field's
//! shading, the light's and the vignetting's, leaves no peak near the centre. Less its mean
//! and under a Hann window, it is transformed. The strongest bin more than [`GRID_CENTRE`]
//! cycles across the plane's shorter side out from the spectrum's centre, in its half with
//! *v* ≥ 0, is the first diagonal; the strongest at least 45° from it, either way round, the
//! second, as its own harmonics are 26.6° from it and a ninth as strong. Each one's strength
//! is its power over the median of its ring of the spectrum, the bins within [`GRID_RING`] of
//! its radius, the two peaks left out: a grid's peaks stand alone in their ring, where the
//! shading's leakage, and the noise, fill theirs. Each is refined to a fraction of a bin along
//! each axis from its magnitude and its larger neighbour's: a plane wave under a Hann window
//! has the window's own transform along each axis, whose neighbours' ratio α gives the offset
//! δ = (2α − 1) / (α + 1) exactly (Grandke, "Interpolation algorithms for discrete Fourier
//! transforms of weighted signals", *IEEE Trans. Instrum. Meas.* 32, 1983). A parabola through
//! the logarithms was off by a hundredth of a bin, a tenth of a percent of a grid ten bins
//! out.

use crate::deconvolve::Transform;
use crate::fit::solve;
use crate::register::{Plane, hann, windowed};
use tetera_core::{Error, Result};

/// The spectrum's centre left out, cycles across the plane's shorter side: the window's own
/// peak and what is left of the field's shading. A board's third harmonics, (3, 1) and (1, 3)
/// over its fundamentals, are a square lattice too, √5 times further out: with its
/// fundamentals within this, they are within √5 times this, under the 8 periods a grid needs.
pub const GRID_CENTRE: f64 = 3.0;

/// A diagonal's ring of the spectrum, a share of its radius either way: what stands beside a
/// peak at its frequency. A grid's peaks are points in it; the shading's leakage fills it.
pub const GRID_RING: f64 = 0.25;

/// The smallest plane the grid is looked for in, either way.
pub const GRID_SMALLEST: usize = 16;

/// One of a grid's diagonals.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Diagonal {
    /// Its frequency, cycles a pixel, along x and y.
    pub frequency: [f64; 2],
    /// Its period, pixels: one over the frequency's length.
    pub period: f64,
    /// The frequency's direction, degrees, from +x towards +y, within 0 to 180.
    pub angle_deg: f64,
    /// Its power against the median of its ring of the spectrum, from [`GRID_RING`] in to
    /// as far out of its radius, the two diagonals' own bins left out.
    pub strength: f64,
}

/// A checkerboard's two diagonals, the stronger first.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grid {
    /// The two diagonals.
    pub diagonals: [Diagonal; 2],
    /// The plane's variation, levelled: its root mean square over its shading, a share of
    /// it. Near none, the plane is even, saturated or empty, and its spectrum rounding's.
    pub contrast: f64,
}

impl Grid {
    /// The angle between the two diagonals, degrees, within 0 to 90.
    pub fn between_deg(&self) -> f64 {
        let d = (self.diagonals[1].angle_deg - self.diagonals[0].angle_deg).rem_euclid(180.0);
        d.min(180.0 - d)
    }

    /// The board's edges against the plane's rows, degrees, from +x towards +y, within ±45:
    /// the first diagonal's angle less 45°.
    pub fn board_angle_deg(&self) -> f64 {
        let t = (self.diagonals[0].angle_deg - 45.0).rem_euclid(90.0);
        if t > 45.0 { t - 90.0 } else { t }
    }
}

/// The checkerboard's two diagonals in `plane`. Refused for a plane under
/// [`GRID_SMALLEST`] either way, or one with nothing beyond the spectrum's centre.
pub fn grid(plane: &Plane) -> Result<Grid> {
    let (w, h) = (plane.width, plane.height);
    if w < GRID_SMALLEST || h < GRID_SMALLEST {
        return Err(Error::invalid_argument(format!(
            "a grid in a {w} × {h} plane: at least {GRID_SMALLEST} × {GRID_SMALLEST}"
        )));
    }
    let level = levelled(plane)?;
    let contrast = (level
        .values
        .iter()
        .map(|v| f64::from(*v).powi(2))
        .sum::<f64>()
        / level.values.len() as f64)
        .sqrt();
    let mut data = windowed(&level, &hann(w, h));
    Transform::new([w, h, 1]).run(&mut data, false);
    let power: Vec<f64> = data.iter().map(|c| f64::from(c.norm_sqr())).collect();
    // The half with v ≥ 0, and on its axis u > 0: each frequency once.
    let signed = |p: usize, n: usize| -> i64 {
        if p > n / 2 {
            p as i64 - n as i64
        } else {
            p as i64
        }
    };
    // How many cycles across the shorter side a bin is.
    let shorter = w.min(h) as f64;
    let radius = |u: usize, v: usize| {
        let (fx, fy) = (
            signed(u, w) as f64 / w as f64,
            signed(v, h) as f64 / h as f64,
        );
        fx.hypot(fy) * shorter
    };
    let beyond = |u: usize, v: usize| radius(u, v) > GRID_CENTRE;
    let half: Vec<(usize, usize)> = (0..h)
        .flat_map(|v| (0..w).map(move |u| (u, v)))
        .filter(|&(u, v)| {
            let (a, b) = (signed(u, w), signed(v, h));
            (b > 0 || (b == 0 && a > 0)) && beyond(u, v)
        })
        .collect();
    if half.is_empty() {
        return Err(Error::invalid_argument(
            "a grid in a plane with nothing beyond its centre",
        ));
    }
    let direction = |u: usize, v: usize| {
        let (fx, fy) = (
            signed(u, w) as f64 / w as f64,
            signed(v, h) as f64 / h as f64,
        );
        fy.atan2(fx).to_degrees().rem_euclid(180.0)
    };
    let strongest = |keep: &dyn Fn(usize, usize) -> bool| {
        half.iter()
            .copied()
            .filter(|&(u, v)| keep(u, v))
            .max_by(|a, b| power[a.1 * w + a.0].total_cmp(&power[b.1 * w + b.0]))
    };
    let first = strongest(&|_, _| true)
        .ok_or_else(|| Error::invalid_argument("a grid: no peak beyond the centre"))?;
    let away = direction(first.0, first.1);
    let second = strongest(&|u, v| {
        let d = (direction(u, v) - away).rem_euclid(180.0);
        d.min(180.0 - d) >= 45.0
    })
    .ok_or_else(|| Error::invalid_argument("a grid: no second peak at least 45° from the first"))?;
    // The median of a peak's ring, the two peaks' bins left out.
    let ring = |peak: (usize, usize)| {
        let r = radius(peak.0, peak.1);
        let mut around: Vec<f64> = half
            .iter()
            .copied()
            .filter(|&b| {
                (radius(b.0, b.1) / r - 1.0).abs() <= GRID_RING
                    && !near(b, first, w, h)
                    && !near(b, second, w, h)
            })
            .map(|(u, v)| power[v * w + u])
            .collect();
        if around.is_empty() {
            return f64::INFINITY;
        }
        let middle = around.len() / 2;
        *around
            .select_nth_unstable_by(middle, |a, b| a.total_cmp(b))
            .1
    };
    let diagonal = |(u, v): (usize, usize)| {
        let at = |du: i64, dv: i64| {
            let uu = (u as i64 + du).rem_euclid(w as i64) as usize;
            let vv = (v as i64 + dv).rem_euclid(h as i64) as usize;
            power[vv * w + uu].sqrt()
        };
        let centre = at(0, 0);
        let du = offset(at(-1, 0), centre, at(1, 0));
        let dv = offset(at(0, -1), centre, at(0, 1));
        let frequency = [
            (signed(u, w) as f64 + du) / w as f64,
            (signed(v, h) as f64 + dv) / h as f64,
        ];
        let length = frequency[0].hypot(frequency[1]);
        Diagonal {
            frequency,
            period: 1.0 / length,
            angle_deg: frequency[1]
                .atan2(frequency[0])
                .to_degrees()
                .rem_euclid(180.0),
            strength: power[v * w + u] / ring((u, v)).max(f64::MIN_POSITIVE),
        }
    };
    Ok(Grid {
        diagonals: [diagonal(first), diagonal(second)],
        contrast,
    })
}

/// The degree of the polynomial in *x* and *y* a plane is levelled by: a quadric left the
/// light's unevenness times the vignetting, cubic and quartic, standing along an axis.
pub const GRID_LEVEL: usize = 4;

/// The least a plane's levelling divides by, a share of its mean.
pub const GRID_FLOOR: f64 = 0.1;

/// Legendre's polynomials to [`GRID_LEVEL`] at `t`, within −1 to 1: a fit's terms that are
/// near orthogonal over a plane, so its normal equations are well conditioned.
fn legendre(t: f64) -> [f64; GRID_LEVEL + 1] {
    let mut p = [0.0; GRID_LEVEL + 1];
    p[0] = 1.0;
    p[1] = t;
    for n in 1..GRID_LEVEL {
        let n_ = n as f64;
        p[n + 1] = ((2.0 * n_ + 1.0) * t * p[n] - n_ * p[n - 1]) / (n_ + 1.0);
    }
    p
}

/// `plane` over the polynomial of degree [`GRID_LEVEL`] in *x* and *y* that fits it best by
/// least squares, less 1: its shading taken away. Where the polynomial falls under
/// [`GRID_FLOOR`] of the plane's mean, as it may following a board of few squares, the plane
/// less it over that; a plane of no light, none. The terms are products of Legendre
/// polynomials along each axis, whose sums over the plane are each axis's sums multiplied, so
/// the normal equations take a pass over it.
fn levelled(plane: &Plane) -> Result<Plane> {
    let (w, h) = (plane.width, plane.height);
    let along = |n: usize| -> Vec<[f64; GRID_LEVEL + 1]> {
        (0..n)
            .map(|i| legendre((i as f64 + 0.5) / n as f64 * 2.0 - 1.0))
            .collect()
    };
    let (xs, ys) = (along(w), along(h));
    let terms: Vec<(usize, usize)> = (0..=GRID_LEVEL)
        .flat_map(|i| (0..=GRID_LEVEL - i).map(move |j| (i, j)))
        .collect();
    let gram = |ps: &[[f64; GRID_LEVEL + 1]], a: usize, b: usize| -> f64 {
        ps.iter().map(|p| p[a] * p[b]).sum()
    };
    let normal: Vec<Vec<f64>> = terms
        .iter()
        .map(|&(i, j)| {
            terms
                .iter()
                .map(|&(k, l)| gram(&xs, i, k) * gram(&ys, j, l))
                .collect()
        })
        .collect();
    // Each row's values against each x term, then against each y term.
    let mut right = vec![0.0; terms.len()];
    for (row, y) in plane.values.chunks(w).zip(&ys) {
        let mut by_x = [0.0; GRID_LEVEL + 1];
        for (v, x) in row.iter().zip(&xs) {
            for (sum, p) in by_x.iter_mut().zip(x) {
                *sum += f64::from(*v) * p;
            }
        }
        for (r, &(i, j)) in right.iter_mut().zip(&terms) {
            *r += by_x[i] * y[j];
        }
    }
    let c = solve(normal, right)?;
    let mean = plane.values.iter().map(|v| f64::from(*v)).sum::<f64>() / (w * h) as f64;
    let floor = GRID_FLOOR * mean.abs();
    let mut values = Vec::with_capacity(w * h);
    for (row, y) in plane.values.chunks(w).zip(&ys) {
        let mut by_x = [0.0; GRID_LEVEL + 1];
        for (&(i, j), c) in terms.iter().zip(&c) {
            by_x[i] += c * y[j];
        }
        for (v, x) in row.iter().zip(&xs) {
            let fit: f64 = by_x.iter().zip(x).map(|(a, b)| a * b).sum();
            let v = f64::from(*v);
            let level = fit.max(floor);
            values.push(if level > 0.0 {
                ((v - fit) / level) as f32
            } else {
                0.0
            });
        }
    }
    Plane::new(w, h, values)
}

/// Whether bin `(u, v)` is within 2 of bin `(pu, pv)` along each axis of a `w` × `h` spectrum,
/// either way round it.
fn near((u, v): (usize, usize), (pu, pv): (usize, usize), w: usize, h: usize) -> bool {
    let du = (u as i64 - pu as i64).rem_euclid(w as i64);
    let dv = (v as i64 - pv as i64).rem_euclid(h as i64);
    du.min(w as i64 - du) <= 2 && dv.min(h as i64 - dv) <= 2
}

/// A peak's offset from its bin, a fraction of a bin, from the magnitudes before it, at it and
/// after it under a Hann window (Grandke, 1983): toward the larger neighbour, by its ratio to
/// the peak α, (2α − 1) / (α + 1), within half a bin.
fn offset(before: f64, at: f64, after: f64) -> f64 {
    if at <= 0.0 {
        return 0.0;
    }
    let (side, toward) = if after >= before {
        (after, 1.0)
    } else {
        (before, -1.0)
    };
    let alpha = side / at;
    toward * ((2.0 * alpha - 1.0) / (alpha + 1.0)).clamp(-0.5, 0.5)
}

#[cfg(test)]
mod tests;
