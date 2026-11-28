//! Calibration targets (P1.18a, ADR-0023): a stage micrometer and a 24-patch colour chart,
//! flat on the slide, each a transmittance in red, green and blue, blurred by the optics. The
//! blank field is the slide unloaded. This is the CPU's field; the GPU's is `tetera-compute`'s
//! `kernels/target.cu`, the same arithmetic in the same order.

use crate::optics::{Field, FieldOfView, Light, Optics, blackbody, unevenness, vignette};
use rayon::prelude::*;

/// The micrometer's lines, µm apart, along x and along y.
pub const MICROMETER_PITCH: f64 = 10.0;
/// A line's width, µm.
pub const MICROMETER_LINE: f32 = 1.0;
/// A line's transmittance: chrome on glass.
pub const MICROMETER_LINE_T: f32 = 0.05;
/// Half the side of the square its grid covers, µm.
pub const MICROMETER_HALF: f64 = 1_000.0;

/// The chart's patches across.
pub const CHART_COLUMNS: usize = 6;
/// Its patches down.
pub const CHART_ROWS: usize = 4;
/// A patch's side, µm.
pub const PATCH: f32 = 150.0;
/// From one patch's centre to the next's, µm.
pub const PATCH_PITCH: f64 = 180.0;

/// Each patch's transmittance in red, green and blue, linear, row by row from the least y,
/// each row from the least x: strong colours, light ones, the stains', and greys. They are
/// its reference, the simulator's red, green and blue taken as linear sRGB's.
pub const CHART: [[f32; 3]; CHART_COLUMNS * CHART_ROWS] = [
    [0.60, 0.08, 0.06],
    [0.65, 0.55, 0.07],
    [0.08, 0.45, 0.10],
    [0.08, 0.45, 0.55],
    [0.07, 0.10, 0.50],
    [0.55, 0.08, 0.45],
    [0.80, 0.35, 0.30],
    [0.85, 0.78, 0.35],
    [0.35, 0.70, 0.38],
    [0.35, 0.72, 0.78],
    [0.33, 0.38, 0.75],
    [0.78, 0.36, 0.72],
    [0.25, 0.20, 0.45],
    [0.85, 0.45, 0.60],
    [0.35, 0.05, 0.10],
    [0.30, 0.30, 0.08],
    [0.05, 0.25, 0.25],
    [0.25, 0.08, 0.30],
    [0.90, 0.90, 0.90],
    [0.59, 0.59, 0.59],
    [0.36, 0.36, 0.36],
    [0.20, 0.20, 0.20],
    [0.09, 0.09, 0.09],
    [0.03, 0.03, 0.03],
];

/// A calibration target on the slide, centred where it was loaded, µm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Target {
    /// A stage micrometer: chrome lines 10 µm apart along x and y, over 2 × 2 mm.
    Micrometer {
        /// Its centre on the slide, µm.
        centre: (f64, f64),
    },
    /// The 24-patch colour chart.
    ColourChart {
        /// Its centre on the slide, µm.
        centre: (f64, f64),
    },
}

impl Target {
    /// Its centre on the slide, µm.
    pub fn centre(&self) -> (f64, f64) {
        match *self {
            Self::Micrometer { centre } | Self::ColourChart { centre } => centre,
        }
    }

    /// Its kind as the GPU's kernel takes it: 0 the micrometer, 1 the chart.
    pub fn kind(&self) -> i32 {
        match self {
            Self::Micrometer { .. } => 0,
            Self::ColourChart { .. } => 1,
        }
    }

    /// Its transmittance at (`x`, `y`) on the slide, µm, blurred by a Gaussian of `sigma` µm.
    pub fn transmittance(&self, x: f64, y: f64, sigma: f32) -> [f32; 3] {
        let (cx, cy) = self.centre();
        transmittance(self.kind(), (x - cx) as f32, (y - cy) as f32, sigma)
    }

    /// Where patch (`i`, `j`) of a chart centred at `centre` has its centre, µm.
    pub fn patch_centre(centre: (f64, f64), i: usize, j: usize) -> (f64, f64) {
        (
            centre.0 + (i as f64 - 2.5) * PATCH_PITCH,
            centre.1 + (j as f64 - 1.5) * PATCH_PITCH,
        )
    }
}

/// The error function, by Abramowitz and Stegun's 7.1.26: within 1.5 × 10⁻⁷.
pub fn erf(x: f32) -> f32 {
    let a = x.abs();
    let t = 1.0 / (1.0 + 0.327_591_1 * a);
    let poly = ((((1.061_405_4 * t - 1.453_152) * t + 1.421_413_8) * t - 0.284_496_74) * t
        + 0.254_829_6)
        * t;
    let y = 1.0 - poly * (-a * a).exp();
    if x < 0.0 { -y } else { y }
}

/// The normal distribution's cumulative at `z`.
pub fn phi(z: f32) -> f32 {
    0.5 * (1.0 + erf(z * std::f32::consts::FRAC_1_SQRT_2))
}

/// How much of a band `half` µm either side of its middle a pixel `d` µm from that middle
/// sees, blurred by `sigma`.
fn band(d: f32, half: f32, sigma: f32) -> f32 {
    phi((d + half) / sigma) - phi((d - half) / sigma)
}

/// A target's transmittance at (`rx`, `ry`), µm from its centre, blurred by `sigma`: `kind` 0
/// the micrometer, 1 the chart.
pub fn transmittance(kind: i32, rx: f32, ry: f32, sigma: f32) -> [f32; 3] {
    if kind == 0 {
        let reach = (MICROMETER_HALF + 0.5) as f32;
        if rx.abs() > reach || ry.abs() > reach {
            return [1.0; 3];
        }
        let pitch = MICROMETER_PITCH as f32;
        let dx = rx - pitch * (rx / pitch).round();
        let dy = ry - pitch * (ry / pitch).round();
        let half = MICROMETER_LINE / 2.0;
        let tx = 1.0 - (1.0 - MICROMETER_LINE_T) * band(dx, half, sigma);
        let ty = 1.0 - (1.0 - MICROMETER_LINE_T) * band(dy, half, sigma);
        [tx * ty; 3]
    } else {
        let pitch = PATCH_PITCH as f32;
        let i = (rx / pitch + 2.5)
            .round()
            .clamp(0.0, (CHART_COLUMNS - 1) as f32);
        let j = (ry / pitch + 1.5)
            .round()
            .clamp(0.0, (CHART_ROWS - 1) as f32);
        let dx = rx - (i - 2.5) * pitch;
        let dy = ry - (j - 1.5) * pitch;
        let b = band(dx, PATCH / 2.0, sigma) * band(dy, PATCH / 2.0, sigma);
        let patch = CHART[j as usize * CHART_COLUMNS + i as usize];
        patch.map(|t| 1.0 + (t - 1.0) * b)
    }
}

/// The blur a flat target `defocus` µm from focus is drawn with, µm: the optics' for a point,
/// and a pixel's own width, `p / √12`, added in quadrature.
pub fn sigma(optics: &Optics, defocus: f64) -> f32 {
    let point = optics.blur(defocus);
    let pixel = optics.pixel();
    (point * point + pixel * pixel / 12.0).sqrt() as f32
}

/// The field the sensor sees of `target`, lit by `light`, blurred by `sigma` µm: each pixel's
/// irradiance in red, green and blue, as `optics::field` gives the sample's.
pub fn target_field(target: &Target, fov: &FieldOfView, light: &Light, sigma: f32) -> Field {
    let s = fov.optics.sensor;
    let warmth = blackbody(light.colour_temperature);
    let rgb = (0..s.width as usize * s.height as usize)
        .into_par_iter()
        .map(|k| {
            let (col, row) = ((k % s.width as usize) as u32, (k / s.width as usize) as u32);
            let (x, y) = fov.position(f64::from(col), f64::from(row));
            let t = target.transmittance(x, y, sigma);
            let u = (col as f32 + 0.5) / s.width as f32 * 2.0 - 1.0;
            let v = (row as f32 + 0.5) / s.height as f32 * 2.0 - 1.0;
            let lit = light.intensity
                * unevenness(u, v, light.unevenness)
                * vignette(u, v, fov.optics.vignetting);
            std::array::from_fn(|c| lit * warmth[c] * t[c])
        })
        .collect();
    Field {
        width: s.width,
        height: s.height,
        rgb,
    }
}

#[cfg(test)]
mod tests;
