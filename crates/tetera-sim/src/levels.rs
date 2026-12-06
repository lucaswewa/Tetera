//! A frame's levels (P3.05a, ADR-0015): the heights of the section's lower face its field is
//! drawn at, so that each pixel's blur comes from its own distance to focus.
//!
//! The blur that varies across a frame is drawn as a blend of blurs that don't, after Nagy
//! and O'Leary (1998): the field is drawn as if the section were flat at each of a few
//! heights, a quarter of the depth of field apart, that cover the surface under the frame;
//! each pixel takes the two levels either side of its own height, weighted linearly. The
//! weights are hat functions on the levels, which sum to one at every height between the
//! first and the last. A flat section is one level, unweighted.

use crate::optics::{FieldOfView, Motion};
use crate::surface::Surface;

/// The levels apart, as a share of the depth of field.
pub const STEP: f64 = 0.25;

/// The heights a frame is drawn at: `count` of them, `step` µm apart from `first`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Levels {
    /// The lowest, µm above the slide's plane at the surface's pivot.
    pub first: f64,
    /// From one to the next, µm.
    pub step: f64,
    /// How many: 1 for a flat section.
    pub count: u32,
}

impl Levels {
    /// One level, at 0: a flat section's.
    pub fn flat(step: f64) -> Self {
        Self {
            first: 0.0,
            step,
            count: 1,
        }
    }

    /// The levels that cover `surface` under the field `fov` sees, the stage moving as
    /// `motion` says over a frame of its sensor's rows: from the surface's least height there
    /// to its greatest, a quarter of the depth of field apart.
    pub fn for_frame(surface: &Surface, fov: &FieldOfView, motion: &Motion) -> Self {
        let step = STEP * fov.optics.depth_of_field();
        if surface.is_flat() {
            return Self::flat(step);
        }
        let (x0, y0, x1, y1) = footprint(fov, motion);
        let (low, high) = surface.range(x0, y0, x1, y1);
        Self {
            first: low,
            step,
            count: 1 + ((high - low) / step).ceil() as u32,
        }
    }

    /// Level `k`'s height, µm.
    pub fn height(&self, k: u32) -> f64 {
        self.first + f64::from(k) * self.step
    }

    /// Level `k`'s weight at a pixel `height` µm high: its hat, 1 at the level and 0 a step
    /// away; the lowest level's held at 1 below it, and the highest's above it.
    pub fn weight(&self, k: u32, height: f32) -> f32 {
        let level = self.height(k) as f32;
        weight(
            height,
            level,
            (1.0 / self.step) as f32,
            k == 0,
            k + 1 == self.count,
        )
    }
}

/// A level's weight at a pixel `height` µm high, the level at `level`, `inv_step` the levels
/// per µm: as the GPU's blur weighs it.
pub fn weight(height: f32, level: f32, inv_step: f32, lowest: bool, highest: bool) -> f32 {
    let mut t = (height - level) * inv_step;
    if (t < 0.0 && lowest) || (t > 0.0 && highest) {
        t = 0.0;
    }
    (1.0 - t.abs()).max(0.0)
}

/// The box on the slide the field sees over a frame, the stage moving: (x0, y0, x1, y1), µm.
pub fn footprint(fov: &FieldOfView, motion: &Motion) -> (f64, f64, f64, f64) {
    let (x0, y0, x1, y1) = fov.bounds(0.0);
    let travel = motion.travel(fov.optics.sensor.height);
    (
        x0 + travel.0.min(0.0),
        y0 + travel.1.min(0.0),
        x1 + travel.0.max(0.0),
        y1 + travel.1.max(0.0),
    )
}

/// Each sensor pixel's height on `surface`, row by row, µm: where its middle looks at the
/// middle of its row's exposure.
pub fn heights(surface: &Surface, fov: &FieldOfView, motion: &Motion) -> Vec<f32> {
    use rayon::prelude::*;
    let s = fov.optics.sensor;
    let w = s.width as usize;
    (0..w * s.height as usize)
        .into_par_iter()
        .map(|k| {
            let (col, row) = ((k % w) as f64, (k / w) as f64);
            let (x, y) = fov.position(col, row);
            let (dx, dy) = motion.offset(row, 0, 1);
            surface.height(x + dx, y + dy) as f32
        })
        .collect()
}

#[cfg(test)]
pub(crate) mod tests;
