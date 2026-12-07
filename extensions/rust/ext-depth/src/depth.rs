//! Each pixel's depth from its focus measure along the stack (Nayar and Nakagawa, 1994): the
//! plane where it peaks, refined by the Gaussian through the peak and its neighbours; how far
//! the peak rises above the curve's floor; and the picture blended from each pixel's sharpest
//! planes.
//!
//! The planes come one at a time, so that a stack is never held whole: [`Peaks`] keeps, for
//! each pixel, its peak's plane and measure, the measures either side of it, and the least of
//! its measures.

use rayon::prelude::*;

/// Where the Gaussian through the measures `below`, `peak` and `above`, at three planes a step
/// apart, peaks: in planes from the middle one, within half a plane either way, as the middle
/// is the largest. A measure of 0 is taken as the smallest positive float. Three that don't
/// bend down, such as three equal measures, give 0.
pub fn gaussian_peak(below: f32, peak: f32, above: f32) -> f64 {
    let ln = |f: f32| f64::from(f.max(f32::MIN_POSITIVE)).ln();
    let (l0, l1, l2) = (ln(below), ln(peak), ln(above));
    let curve = l0 - 2.0 * l1 + l2;
    if curve >= 0.0 || !curve.is_finite() {
        return 0.0;
    }
    (0.5 * (l0 - l2) / curve).clamp(-0.5, 0.5)
}

/// What the first pass keeps for each pixel, a plane at a time.
#[derive(Debug, Clone, PartialEq)]
pub struct Peaks {
    /// The planes added so far.
    planes: u32,
    /// Each pixel's peak's plane, from 0.
    best: Vec<u16>,
    /// The measure there.
    top: Vec<f32>,
    /// The measure at the plane before it, and at the one after, if there is one yet.
    below: Vec<f32>,
    above: Vec<f32>,
    /// The least of its measures: its curve's floor.
    floor: Vec<f32>,
}

/// The most planes a stack has: a pixel's peak is kept in 16 bits.
pub const MOST_PLANES: usize = 1_000;

impl Peaks {
    /// For `pixels` pixels, before any plane.
    pub fn new(pixels: usize) -> Self {
        Self {
            planes: 0,
            best: vec![0; pixels],
            top: vec![0.0; pixels],
            below: vec![0.0; pixels],
            above: vec![0.0; pixels],
            floor: vec![0.0; pixels],
        }
    }

    /// The planes added so far.
    pub fn planes(&self) -> u32 {
        self.planes
    }

    /// Adds the next plane's measures, `measure`, given the plane before's, `before`: none
    /// for the first. Of equal peaks, the first is kept.
    pub fn add(&mut self, measure: &[f32], before: Option<&[f32]>) {
        let k = self.planes as u16;
        let before = before.unwrap_or(measure);
        let Self {
            best,
            top,
            below,
            above,
            floor,
            ..
        } = self;
        (best, top, below, above, floor, measure, before)
            .into_par_iter()
            .for_each(|(best, top, below, above, floor, &f, &prev)| {
                *floor = if k == 0 { f } else { floor.min(f) };
                if k == 0 {
                    *top = f;
                } else if f > *top {
                    (*best, *top, *below) = (k, f, prev);
                } else if k == *best + 1 {
                    *above = f;
                }
            });
        self.planes += 1;
    }

    /// How many pixels peak at the first plane or the last: once every plane is added, those
    /// whose focus may lie beyond the stack.
    pub fn at_edge(&self) -> usize {
        let last = self.planes.saturating_sub(1);
        self.best
            .par_iter()
            .filter(|&&b| b == 0 || u32::from(b) == last)
            .count()
    }

    /// Each pixel's depth, given each plane's z, `z`, in µm, from the first plane added, and
    /// the least confidence of a depth that isn't marked.
    pub fn depths(&self, z: &[f64], least: f64) -> Depths {
        let n = self.planes as usize;
        let mut depths = Depths {
            depth_um: vec![f32::NAN; self.best.len()],
            confidence: vec![0.0; self.best.len()],
            plane: vec![0.0; self.best.len()],
        };
        (
            &mut depths.depth_um,
            &mut depths.confidence,
            &mut depths.plane,
            &self.best,
            &self.top,
            &self.below,
            &self.above,
            &self.floor,
        )
            .into_par_iter()
            .for_each(
                |(depth, confidence, plane, &best, &top, &below, &above, &floor)| {
                    let m = usize::from(best);
                    let c = confidence_of(top, floor);
                    *confidence = c as f32;
                    let inside = m > 0 && m + 1 < n;
                    let refined = if inside {
                        gaussian_peak(below, top, above)
                    } else {
                        0.0
                    };
                    if inside && c >= least {
                        let step = if refined > 0.0 {
                            z[m + 1] - z[m]
                        } else {
                            z[m] - z[m - 1]
                        };
                        *depth = (z[m] + refined * step) as f32;
                        *plane = (m as f64 + refined) as f32;
                    } else {
                        *plane = m as f32;
                    }
                },
            );
        depths
    }
}

/// How sure a peak of `top` over a floor of `floor` is: how far it rises above the floor, as a
/// fraction of the peak, `1 − floor / top`; from 0, a flat curve, to 1, a floor of nothing. A
/// curve of 0s has none.
pub fn confidence_of(top: f32, floor: f32) -> f64 {
    if top > 0.0 {
        1.0 - f64::from(floor) / f64::from(top)
    } else {
        0.0
    }
}

/// Each pixel's depth, how sure it is, and where among the planes it is sharpest.
#[derive(Debug, Clone, PartialEq)]
pub struct Depths {
    /// Its depth, µm: NaN where it is marked, its peak unclear or at the stack's edge.
    pub depth_um: Vec<f32>,
    /// How far its peak rises above its curve's floor, the least of its measures, as a
    /// fraction of the peak: from 0 to 1.
    pub confidence: Vec<f32>,
    /// Where it is sharpest, in planes from the first: refined as its depth is, and its peak's
    /// plane where it is marked.
    pub plane: Vec<f32>,
}

impl Depths {
    /// How many pixels are marked.
    pub fn marked(&self) -> usize {
        self.depth_um.iter().filter(|d| d.is_nan()).count()
    }
}

/// Plane `k`'s weight in a pixel sharpest at `plane`, in planes: its nearness, 1 at the plane,
/// falling to 0 a plane away.
pub fn weight(k: usize, plane: f32) -> f32 {
    (1.0 - (k as f32 - plane).abs()).max(0.0)
}

/// Adds plane `k`, `rgb` in 8-bit colour, into the all-in-focus sums, `sums`, three a pixel,
/// each pixel by its weight at `plane`.
pub fn blend(sums: &mut [f32], rgb: &[u8], k: usize, plane: &[f32]) {
    sums.par_chunks_exact_mut(3)
        .zip(rgb.par_chunks_exact(3))
        .zip(plane.par_iter())
        .for_each(|((sum, colour), &p)| {
            let w = weight(k, p);
            if w > 0.0 {
                for (s, &c) in sum.iter_mut().zip(colour) {
                    *s += w * f32::from(c);
                }
            }
        });
}

/// The all-in-focus picture from its sums: 8-bit colour.
pub fn picture(sums: &[f32]) -> Vec<u8> {
    sums.par_iter()
        .map(|&s| s.round().clamp(0.0, 255.0) as u8)
        .collect()
}
