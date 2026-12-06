//! Optics and light (P1.12a, ADR-0016): the field the sensor sees. Where each sensor pixel
//! looks on the slide; the section in depth groups, the light through each blurred by its
//! defocus and the objective's diffraction; vignetting; and the illumination, its colour temperature and its
//! unevenness. The result is each pixel's irradiance in red, green and blue.
//!
//! Distances are µm on the slide unless they say pixels.

use crate::he::{HeSample, Stains, transmittance};
use crate::levels::{Levels, heights};
use crate::render::{Depth, LAYER, Region, render};
use crate::tiles::{FINEST, TILE, TileKey};
use rayon::prelude::*;
use tetera_core::{Error, Result};

/// A camera's sensor, as the optics see it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sensor {
    /// Its width, pixels.
    pub width: u32,
    /// Its height, pixels.
    pub height: u32,
    /// Its pixel pitch, µm.
    pub pixel: f64,
}

impl Sensor {
    /// The sensor binned `b` × `b`: a pixel `b` times as wide, `b` times fewer each way, the
    /// same field of view. Its field is still light a 2.4 µm pixel's worth; the sensor's
    /// binning sums the `b`² pixels' charge (`sensor::Exposure::binning`).
    pub fn binned(&self, b: u32) -> Sensor {
        let b = b.max(1);
        Sensor {
            width: self.width / b,
            height: self.height / b,
            pixel: self.pixel * f64::from(b),
        }
    }
}

/// The MIChrome 20's sensor: 5472 × 3648 pixels of 2.4 µm.
pub const MICHROME_20: Sensor = Sensor {
    width: 5472,
    height: 3648,
    pixel: 2.4,
};

/// The objective and the camera's mounting, as they shape the field.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Optics {
    /// The sensor.
    pub sensor: Sensor,
    /// The objective's magnification.
    pub magnification: f64,
    /// Its numerical aperture.
    pub numerical_aperture: f64,
    /// The sensor's rows against the stage's x axis, radians.
    pub mounting_angle: f64,
    /// The light's middle wavelength, µm.
    pub wavelength: f64,
    /// How much darker the field's corners are than its middle, 0 to 1.
    pub vignetting: f32,
}

impl Optics {
    /// The optics of `objective` on the MIChrome 20, mounted at `mounting_angle`.
    pub fn new(magnification: f64, numerical_aperture: f64, mounting_angle: f64) -> Result<Self> {
        if !(magnification.is_finite() && magnification > 0.0)
            || !(numerical_aperture > 0.0 && numerical_aperture < 1.0)
            || !mounting_angle.is_finite()
        {
            return Err(Error::invalid_argument(format!(
                "a magnification of {magnification}, NA {numerical_aperture}, mounted at {mounting_angle} rad"
            )));
        }
        Ok(Self {
            sensor: MICHROME_20,
            magnification,
            numerical_aperture,
            mounting_angle,
            wavelength: 0.55,
            vignetting: 0.15,
        })
    }

    /// A sensor pixel's size on the slide, µm.
    pub fn pixel(&self) -> f64 {
        self.sensor.pixel / self.magnification
    }

    /// The depth of field, µm: the wave term `λ / NA²` and the geometric term
    /// `e / (M · NA)`, e the sensor's pixel.
    pub fn depth_of_field(&self) -> f64 {
        let na = self.numerical_aperture;
        self.wavelength / (na * na) + self.sensor.pixel / (self.magnification * na)
    }

    /// The blur of a point `defocus` µm from focus, as a Gaussian's σ in µm: the Airy disc's,
    /// `0.21 λ / NA`, and the defocus's circle of confusion, of radius
    /// `|defocus| · NA / √(1 − NA²)`, whose σ is half its radius, added in quadrature.
    pub fn blur(&self, defocus: f64) -> f64 {
        let na = self.numerical_aperture;
        let airy = 0.21 * self.wavelength / na;
        let circle = defocus.abs() * na / (1.0 - na * na).sqrt();
        (airy * airy + circle * circle / 4.0).sqrt()
    }

    /// The defocus, µm, at which the blur reaches `sigma` sensor pixels: `blur`'s inverse.
    /// None, for a blur within the Airy disc's own.
    pub fn defocus_for_blur(&self, sigma: f64) -> f64 {
        let na = self.numerical_aperture;
        let airy = 0.21 * self.wavelength / na;
        let s = sigma * self.pixel();
        if s <= airy {
            return 0.0;
        }
        2.0 * (s * s - airy * airy).sqrt() * (1.0 - na * na).sqrt() / na
    }
}

/// Where the sensor looks: its middle on the slide, and its optics.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FieldOfView {
    /// Where its middle looks, µm.
    pub centre: (f64, f64),
    /// The optics.
    pub optics: Optics,
}

impl FieldOfView {
    /// Where the middle of sensor pixel (`col`, `row`) looks, µm.
    pub fn position(&self, col: f64, row: f64) -> (f64, f64) {
        let s = self.optics.sensor;
        let p = self.optics.pixel();
        let u = (col + 0.5 - f64::from(s.width) / 2.0) * p;
        let v = (row + 0.5 - f64::from(s.height) / 2.0) * p;
        let (sin, cos) = self.optics.mounting_angle.sin_cos();
        (
            self.centre.0 + u * cos - v * sin,
            self.centre.1 + u * sin + v * cos,
        )
    }

    /// The smallest box on the slide that holds the whole field, `margin` µm wider each way:
    /// (x0, y0, x1, y1).
    pub fn bounds(&self, margin: f64) -> (f64, f64, f64, f64) {
        let s = self.optics.sensor;
        let (w, h) = (f64::from(s.width), f64::from(s.height));
        let corners = [
            (-0.5, -0.5),
            (w - 0.5, -0.5),
            (-0.5, h - 0.5),
            (w - 0.5, h - 0.5),
        ]
        .map(|(c, r)| self.position(c, r));
        let xs = corners.map(|p| p.0);
        let ys = corners.map(|p| p.1);
        let min = |v: [f64; 4]| v.iter().copied().fold(f64::INFINITY, f64::min);
        let max = |v: [f64; 4]| v.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        (
            min(xs) - margin,
            min(ys) - margin,
            max(xs) + margin,
            max(ys) + margin,
        )
    }
}

/// A group of the section's depths that the field takes together, and its blur.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DepthGroup {
    /// Its first layer, from the section's lower face: layers are 0.5 µm.
    pub first: u8,
    /// How many layers.
    pub count: u8,
    /// Its blur, a Gaussian's σ in sensor pixels.
    pub sigma: f32,
}

impl DepthGroup {
    /// Its depths, µm above the section's lower face.
    pub fn range(&self) -> (f32, f32) {
        (
            f32::from(self.first) * LAYER,
            f32::from(self.first + self.count) * LAYER,
        )
    }
}

/// The section's depth, `thickness` µm, in groups as thick as `optics`' depth of field, to
/// whole layers, each blurred for its middle's distance from `focus` µm above the section's
/// lower face.
pub fn depth_groups(optics: &Optics, focus: f64, thickness: f32) -> Vec<DepthGroup> {
    let layers = (thickness / LAYER).ceil() as u8;
    let per = ((optics.depth_of_field() / f64::from(LAYER)).floor() as u8).clamp(1, layers.max(1));
    let mut groups = Vec::new();
    let mut first = 0;
    while first < layers {
        let count = per.min(layers - first);
        let middle = (f64::from(first) + f64::from(count) / 2.0) * f64::from(LAYER);
        groups.push(DepthGroup {
            first,
            count,
            sigma: (optics.blur(middle - focus) / optics.pixel()) as f32,
        });
        first += count;
    }
    groups
}

/// A Gaussian's weights for σ `sigma` pixels, over ±⌈3σ⌉, summing to 1; one weight of 1 for no
/// blur.
pub fn gaussian(sigma: f32) -> Vec<f32> {
    if sigma.is_nan() || sigma < 1e-3 {
        return vec![1.0];
    }
    let radius = (3.0 * sigma).ceil().max(0.0) as i32;
    let raw: Vec<f32> = (-radius..=radius)
        .map(|k| (-((k * k) as f32) / (2.0 * sigma * sigma)).exp())
        .collect();
    let sum: f32 = raw.iter().sum();
    raw.into_iter().map(|w| w / sum).collect()
}

/// The light: how bright, how warm, how even.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Light {
    /// The irradiance through bare glass at the field's middle, in photoelectrons a ms on a
    /// green pixel of quantum efficiency 1.
    pub intensity: f32,
    /// Its colour temperature, K.
    pub colour_temperature: f32,
    /// How uneven the field is: the largest difference from even, as a fraction.
    pub unevenness: f32,
}

impl Default for Light {
    fn default() -> Self {
        Self {
            intensity: 1_000.0,
            colour_temperature: 3_200.0,
            unevenness: 0.05,
        }
    }
}

/// Red's, green's and blue's middle wavelengths, µm.
const WAVELENGTHS: [f64; 3] = [0.610, 0.540, 0.465];

/// A blackbody's radiance at `kelvin` in red, green and blue, by Planck's law at each
/// channel's middle wavelength, relative to green.
pub fn blackbody(kelvin: f32) -> [f32; 3] {
    // The second radiation constant, hc / k, µm·K.
    const C2: f64 = 14_387.77;
    let planck = |lambda: f64| lambda.powi(-5) / ((C2 / (lambda * f64::from(kelvin))).exp() - 1.0);
    let green = planck(WAVELENGTHS[1]);
    WAVELENGTHS.map(|l| (planck(l) / green) as f32)
}

/// How bright the light is at (`u`, `v`), the field's place from −1 to 1 each way, relative to
/// its middle: a gentle slope and twist, `unevenness` at most.
pub fn unevenness(u: f32, v: f32, unevenness: f32) -> f32 {
    1.0 + unevenness * (0.6 * u - 0.3 * v + 0.1 * u * v)
}

/// The vignetting at (`u`, `v`): `vignetting` darker in the corners, falling as the radius
/// squared.
pub fn vignette(u: f32, v: f32, vignetting: f32) -> f32 {
    1.0 - vignetting * (u * u + v * v) / 2.0
}

/// The stage's motion during a frame: its velocity, how long each row exposes, and the
/// rolling shutter's line time, row r starting r line times after row 0. The field's centre
/// is where the stage was as row 0 began.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Motion {
    /// µm a second, each way.
    pub velocity: (f64, f64),
    /// Each row's exposure, s.
    pub exposure: f64,
    /// From one row's start to the next's, s.
    pub line_time: f64,
}

impl Motion {
    /// Still.
    pub const STILL: Motion = Motion {
        velocity: (0.0, 0.0),
        exposure: 0.0,
        line_time: 0.0,
    };

    /// How far row `row`'s `k`th of `n` samples has moved, µm: at its share of the row's
    /// exposure.
    pub fn offset(&self, row: f64, k: u32, n: u32) -> (f64, f64) {
        let t = row * self.line_time + (f64::from(k) + 0.5) / f64::from(n) * self.exposure;
        (self.velocity.0 * t, self.velocity.1 * t)
    }

    /// How many samples a pixel averages along its path: one for each `pixel` µm the stage
    /// moves during an exposure, from 1 to 16.
    pub fn samples(&self, pixel: f64) -> u32 {
        let travel = self.velocity.0.hypot(self.velocity.1) * self.exposure / pixel;
        (travel.ceil() as u32).clamp(1, 16)
    }

    /// How far the field moves over a frame of `rows`, µm, each way: from the first row's
    /// start to the last row's end.
    pub fn travel(&self, rows: u32) -> (f64, f64) {
        let t = f64::from(rows) * self.line_time + self.exposure;
        (self.velocity.0 * t, self.velocity.1 * t)
    }
}

/// The field: each sensor pixel's irradiance in red, green and blue, photoelectrons a ms at
/// quantum efficiency 1, row by row.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    /// Its width, pixels.
    pub width: u32,
    /// Its height, pixels.
    pub height: u32,
    /// Each pixel's irradiance.
    pub rgb: Vec<[f32; 3]>,
}

impl Field {
    /// As 8-bit sRGB, `white` photoelectrons a ms the brightest.
    pub fn srgb8(&self, white: f32) -> Vec<u8> {
        self.rgb
            .iter()
            .flat_map(|p| crate::he::srgb8(p.map(|v| v / white)))
            .collect()
    }
}

/// The rendering grid a field takes its stains from: the level just finer than its pixel,
/// and the box of level pixels that covers it with room for its blur and resampling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grid {
    /// The level of detail.
    pub level: u8,
    /// Its first level pixel, each way.
    pub first: (i64, i64),
    /// How many level pixels, each way.
    pub size: (u32, u32),
}

impl Grid {
    /// The grid for `fov`, its widest blur `sigma` sensor pixels, the field moving `travel`
    /// µm over a frame: wider only on the side it moves to.
    pub fn new(fov: &FieldOfView, sigma: f32, travel: (f64, f64)) -> Self {
        let level = TileKey::level_for(fov.optics.pixel());
        let p = FINEST * f64::from(1u32 << level);
        let margin = (f64::from(sigma) * 3.0 + 2.0) * fov.optics.pixel() + 2.0 * p;
        let (x0, y0, x1, y1) = fov.bounds(margin);
        let (x0, x1) = (x0 + travel.0.min(0.0), x1 + travel.0.max(0.0));
        let (y0, y1) = (y0 + travel.1.min(0.0), y1 + travel.1.max(0.0));
        let first = ((x0 / p).floor() as i64, (y0 / p).floor() as i64);
        let last = ((x1 / p).ceil() as i64, (y1 / p).ceil() as i64);
        Self {
            level,
            first,
            size: ((last.0 - first.0) as u32, (last.1 - first.1) as u32),
        }
    }

    /// Its level's pixel, µm.
    pub fn pixel(&self) -> f64 {
        FINEST * f64::from(1u32 << self.level)
    }

    /// The tiles it touches: their first column and row, and how many each way.
    pub fn tiles(&self) -> ((i32, i32), u32, u32) {
        let t = i64::from(TILE);
        let c0 = self.first.0.div_euclid(t);
        let r0 = self.first.1.div_euclid(t);
        let c1 = (self.first.0 + i64::from(self.size.0) - 1).div_euclid(t);
        let r1 = (self.first.1 + i64::from(self.size.1) - 1).div_euclid(t);
        (
            (c0 as i32, r0 as i32),
            (c1 - c0 + 1) as u32,
            (r1 - r0 + 1) as u32,
        )
    }
}

/// Bilinear: `plane` (`w` × `h`) at (`x`, `y`) in its pixels, its pixels' middles at whole
/// numbers plus a half, held at its edges.
fn bilinear(plane: &[Stains], w: u32, h: u32, x: f64, y: f64) -> Stains {
    let (fx, fy) = (x - 0.5, y - 0.5);
    let (ix, iy) = (fx.floor(), fy.floor());
    let (tx, ty) = ((fx - ix) as f32, (fy - iy) as f32);
    let at = |i: f64, j: f64| {
        let c = (i as i64).clamp(0, i64::from(w) - 1) as usize;
        let r = (j as i64).clamp(0, i64::from(h) - 1) as usize;
        plane[r * w as usize + c]
    };
    let mix = |a: Stains, b: Stains, t: f32| Stains {
        haematoxylin: a.haematoxylin + t * (b.haematoxylin - a.haematoxylin),
        eosin: a.eosin + t * (b.eosin - a.eosin),
    };
    mix(
        mix(at(ix, iy), at(ix + 1.0, iy), tx),
        mix(at(ix, iy + 1.0), at(ix + 1.0, iy + 1.0), tx),
        ty,
    )
}

/// `plane` (`w` × `h`), a share of the light in red, green and blue at each pixel, blurred by
/// `weights` along its rows, then its columns, held at its edges.
pub fn blur(plane: &[[f32; 3]], w: u32, h: u32, weights: &[f32]) -> Vec<[f32; 3]> {
    let r = (weights.len() / 2) as i64;
    let (w, h) = (i64::from(w), i64::from(h));
    let pass = |src: &[[f32; 3]], along_rows: bool| -> Vec<[f32; 3]> {
        (0..h * w)
            .into_par_iter()
            .map(|k| {
                let (row, col) = (k / w, k % w);
                let mut s = [0f32; 3];
                for (i, weight) in weights.iter().enumerate() {
                    let d = i as i64 - r;
                    let (c, rr) = if along_rows {
                        ((col + d).clamp(0, w - 1), row)
                    } else {
                        (col, (row + d).clamp(0, h - 1))
                    };
                    let p = src[(rr * w + c) as usize];
                    for (s, p) in s.iter_mut().zip(p) {
                        *s += weight * p;
                    }
                }
                s
            })
            .collect()
    };
    pass(&pass(plane, true), false)
}

/// The optical density of `light`, a share of the light that is blurred: held above 0 for the
/// logarithm, as the GPU holds it.
fn density(light: f32) -> f32 {
    -light.max(f32::MIN_POSITIVE).log10()
}

/// The light at sensor pixel `at` of a sensor `size` through the section's optical density
/// `od` in red, green and blue: irradiance in red, green and blue.
fn lit(
    light: &Light,
    warmth: [f32; 3],
    vignetting: f32,
    od: [f32; 3],
    at: (u32, u32),
    size: (u32, u32),
) -> [f32; 3] {
    let ((col, row), (w, h)) = (at, size);
    let u = (col as f32 + 0.5) / w as f32 * 2.0 - 1.0;
    let v = (row as f32 + 0.5) / h as f32 * 2.0 - 1.0;
    let k = light.intensity * unevenness(u, v, light.unevenness) * vignette(u, v, vignetting);
    std::array::from_fn(|c| k * warmth[c] * 10f32.powf(-od[c]))
}

/// The field with no slide on the stage: the light alone, as bare glass gives it, with its
/// unevenness and the vignetting.
pub fn bare_field(fov: &FieldOfView, light: &Light) -> Field {
    let s = fov.optics.sensor;
    let warmth = blackbody(light.colour_temperature);
    let rgb = (0..s.width as usize * s.height as usize)
        .into_par_iter()
        .map(|k| {
            let at = ((k % s.width as usize) as u32, (k / s.width as usize) as u32);
            lit(
                light,
                warmth,
                fov.optics.vignetting,
                [0.0; 3],
                at,
                (s.width, s.height),
            )
        })
        .collect();
    Field {
        width: s.width,
        height: s.height,
        rgb,
    }
}

/// The field on the CPU, still: `sample` seen by `fov`, focused `focus` µm above the
/// section's lower face, under `light`.
pub fn field(sample: &HeSample, fov: &FieldOfView, light: &Light, focus: f64) -> Result<Field> {
    field_moving(sample, fov, &Motion::STILL, light, focus)
}

/// The field on the CPU, the reference for the GPU's, the stage moving as `motion` says,
/// focused `focus` µm above the slide's plane at the section's pivot. Each depth group is
/// rendered on the grid at its level of detail and resampled into the sensor's pixels, as
/// the share of the light it lets through, each pixel averaging its row's path during its
/// exposure. That light is blurred, once for each of the frame's levels (P3.05a), for its
/// distance from focus with the section's lower face at that level, and each pixel takes its
/// share of each blur's optical density. The groups' densities are summed, and lit. A flat
/// section is one level, and each group's density is summed unweighted. Blurring the light,
/// not the stains, keeps the light a frame lets through as it focuses, as a lens does.
pub fn field_moving(
    sample: &HeSample,
    fov: &FieldOfView,
    motion: &Motion,
    light: &Light,
    focus: f64,
) -> Result<Field> {
    let s = fov.optics.sensor;
    let section = sample.section();
    let levels = Levels::for_frame(&section.surface, fov, motion);
    let each: Vec<Vec<DepthGroup>> = (0..levels.count)
        .map(|k| depth_groups(&fov.optics, focus - levels.height(k), section.thickness))
        .collect();
    let groups = &each[0];
    let widest = each.iter().flatten().map(|g| g.sigma).fold(0.0, f32::max);
    let heights = (levels.count > 1).then(|| heights(&section.surface, fov, motion));
    let grid = Grid::new(fov, widest, motion.travel(s.height));
    let samples = motion.samples(fov.optics.pixel());
    let p = grid.pixel();
    let n = s.width as usize * s.height as usize;
    let mut total = vec![[0f32; 3]; n];
    for (i, group) in groups.iter().enumerate() {
        let (from, to) = group.range();
        let rendered = render(
            sample,
            &Region {
                origin: (grid.first.0 as f64 * p, grid.first.1 as f64 * p),
                width: grid.size.0,
                height: grid.size.1,
                pixel: p,
                depth: Depth::Range(from, to),
            },
        )?;
        let resampled: Vec<[f32; 3]> = (0..n)
            .into_par_iter()
            .map(|k| {
                let (col, row) = ((k % s.width as usize) as f64, (k / s.width as usize) as f64);
                let (x, y) = fov.position(col, row);
                let mut sum = [0f32; 3];
                for j in 0..samples {
                    let (dx, dy) = motion.offset(row, j, samples);
                    let at = bilinear(
                        &rendered.stains,
                        grid.size.0,
                        grid.size.1,
                        (x + dx) / p - grid.first.0 as f64,
                        (y + dy) / p - grid.first.1 as f64,
                    );
                    for (s, t) in sum.iter_mut().zip(transmittance(at)) {
                        *s += t;
                    }
                }
                sum.map(|s| s / samples as f32)
            })
            .collect();
        for (k, at_level) in each.iter().enumerate() {
            let blurred = blur(&resampled, s.width, s.height, &gaussian(at_level[i].sigma));
            match &heights {
                None => {
                    for (t, b) in total.iter_mut().zip(&blurred) {
                        for (t, b) in t.iter_mut().zip(b) {
                            *t += density(*b);
                        }
                    }
                }
                Some(heights) => {
                    total
                        .par_iter_mut()
                        .zip(blurred.par_iter().zip(heights.par_iter()))
                        .for_each(|(t, (b, h))| {
                            let w = levels.weight(k as u32, *h);
                            for (t, b) in t.iter_mut().zip(b) {
                                *t += w * density(*b);
                            }
                        });
                }
            }
        }
    }
    let warmth = blackbody(light.colour_temperature);
    let rgb = total
        .par_iter()
        .enumerate()
        .map(|(k, st)| {
            let at = ((k % s.width as usize) as u32, (k / s.width as usize) as u32);
            lit(
                light,
                warmth,
                fov.optics.vignetting,
                *st,
                at,
                (s.width, s.height),
            )
        })
        .collect();
    Ok(Field {
        width: s.width,
        height: s.height,
        rgb,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::he::{EOSIN, HAEMATOXYLIN, SectionConfig};

    /// A scaled-down sensor for tests: 192 × 128 pixels of 2.4 µm.
    fn small(magnification: f64, na: f64, angle: f64) -> Optics {
        Optics {
            sensor: Sensor {
                width: 192,
                height: 128,
                pixel: 2.4,
            },
            ..Optics::new(magnification, na, angle).unwrap()
        }
    }

    fn near(a: f64, b: f64, tolerance: f64) -> bool {
        (a - b).abs() <= tolerance
    }

    #[test]
    fn optics_are_a_magnification_an_na_and_an_angle() {
        for (m, na, angle) in [
            (0.0, 0.5, 0.0),
            (10.0, 1.0, 0.0),
            (10.0, 0.0, 0.0),
            (10.0, 0.5, f64::NAN),
            (f64::INFINITY, 0.5, 0.0),
        ] {
            assert!(Optics::new(m, na, angle).is_err(), "{m} {na} {angle}");
        }
        let o = Optics::new(20.0, 0.42, 0.01).unwrap();
        assert_eq!(
            (o.sensor, o.wavelength, o.vignetting),
            (MICHROME_20, 0.55, 0.15)
        );
        assert!(near(o.pixel(), 0.12, 1e-12));
    }

    #[test]
    fn the_field_of_view_follows_the_magnification_and_the_angle() {
        let fov = FieldOfView {
            centre: (1_000.0, 2_000.0),
            optics: small(20.0, 0.42, 0.0),
        };
        // The middle of the sensor looks at the centre; its width is 192 pixels of 0.12 µm.
        let (x, y) = fov.position(95.5, 63.5);
        assert!(near(x, 1_000.0, 1e-9) && near(y, 2_000.0, 1e-9));
        let (x0, y0) = fov.position(0.0, 0.0);
        let (x1, _) = fov.position(191.0, 0.0);
        assert!(
            near(x1 - x0, 191.0 * 0.12, 1e-9)
                && near(x0, 1_000.0 - 95.5 * 0.12, 1e-9)
                && near(y0, 2_000.0 - 63.5 * 0.12, 1e-9)
        );
        assert_eq!(
            fov.bounds(1.0),
            (
                1_000.0 - 11.52 - 1.0,
                2_000.0 - 7.68 - 1.0,
                1_000.0 + 11.52 + 1.0,
                2_000.0 + 7.68 + 1.0
            )
        );
        // At 10×, twice as wide.
        let ten = FieldOfView {
            optics: small(10.0, 0.28, 0.0),
            ..fov
        };
        assert!(near(
            ten.position(191.0, 0.0).0 - ten.position(0.0, 0.0).0,
            2.0 * 191.0 * 0.12,
            1e-9
        ));
        // Mounted a quarter turn round, the sensor's rows run along the stage's y.
        let turned = FieldOfView {
            optics: small(20.0, 0.42, std::f64::consts::FRAC_PI_2),
            ..fov
        };
        let (a, b) = (turned.position(0.0, 0.0), turned.position(10.0, 0.0));
        assert!(near(b.0, a.0, 1e-9) && near(b.1 - a.1, 1.2, 1e-9));
        // At any angle, the box of its four corners.
        let tilted = FieldOfView {
            optics: small(20.0, 0.42, 0.3),
            ..fov
        };
        let corners = [(-0.5, -0.5), (191.5, -0.5), (-0.5, 127.5), (191.5, 127.5)]
            .map(|(c, r)| tilted.position(c, r));
        let (tx0, ty0, tx1, ty1) = tilted.bounds(0.0);
        assert!(near(
            tx0,
            corners.iter().map(|p| p.0).fold(f64::INFINITY, f64::min),
            1e-9
        ));
        assert!(near(
            ty0,
            corners.iter().map(|p| p.1).fold(f64::INFINITY, f64::min),
            1e-9
        ));
        assert!(near(
            tx1,
            corners
                .iter()
                .map(|p| p.0)
                .fold(f64::NEG_INFINITY, f64::max),
            1e-9
        ));
        assert!(near(
            ty1,
            corners
                .iter()
                .map(|p| p.1)
                .fold(f64::NEG_INFINITY, f64::max),
            1e-9
        ));
        let (bx0, by0, bx1, by1) = turned.bounds(0.0);
        assert!(
            near(bx1 - bx0, 128.0 * 0.12, 1e-9) && near(by1 - by0, 192.0 * 0.12, 1e-9),
            "its box turns with it"
        );
    }

    #[test]
    fn the_depth_of_field_groups_the_section() {
        let groups = |m: f64, na: f64, focus: f64| depth_groups(&small(m, na, 0.0), focus, 4.0);
        let counts = |g: &[DepthGroup]| g.iter().map(|d| d.count).collect::<Vec<_>>();
        assert_eq!(counts(&groups(5.0, 0.14, 2.0)), [8], "5×: all in focus");
        assert_eq!(counts(&groups(10.0, 0.28, 2.0)), [8], "10×");
        assert_eq!(counts(&groups(20.0, 0.42, 2.0)), [6, 2], "20×");
        assert_eq!(counts(&groups(50.0, 0.55, 2.0)), [3, 3, 2], "50×");
        let fifty = groups(50.0, 0.55, 0.75);
        assert_eq!(fifty[1].range(), (1.5, 3.0));
        assert!(
            fifty[0].sigma < fifty[1].sigma && fifty[1].sigma < fifty[2].sigma,
            "blurrier away from focus: {fifty:?}"
        );
        assert!(near(
            depth_groups(&small(5.0, 0.14, 0.0), 2.0, 4.0)[0].sigma as f64,
            small(5.0, 0.14, 0.0).blur(0.0) / 0.48,
            1e-6
        ));
        let o = small(50.0, 0.55, 0.0);
        assert!(near(o.depth_of_field(), 0.55 / 0.3025 + 2.4 / 27.5, 1e-12));
    }

    #[test]
    fn the_blur_grows_with_the_distance_from_focus() {
        let o = small(50.0, 0.55, 0.0);
        assert!(
            near(o.blur(0.0), 0.21 * 0.55 / 0.55, 1e-12),
            "the Airy disc's"
        );
        let mut last = o.blur(0.0);
        for k in 1..20 {
            let b = o.blur(f64::from(k) * 0.25);
            assert!(b > last, "{k}");
            assert_eq!(b, o.blur(-f64::from(k) * 0.25), "the same above and below");
            last = b;
        }
        let circle = 2.0 * 0.55 / (1.0f64 - 0.3025).sqrt();
        assert!(near(
            o.blur(2.0),
            (0.21f64.powi(2) + circle * circle / 4.0).sqrt(),
            1e-12
        ));
        assert!(
            small(10.0, 0.28, 0.0).blur(2.0) < o.blur(2.0),
            "a smaller NA, less defocus"
        );
    }

    #[test]
    fn a_gaussian_sums_to_one_about_its_middle() {
        assert_eq!(gaussian(0.0), [1.0]);
        assert_eq!(gaussian(f32::NAN), [1.0]);
        let w = gaussian(2.0);
        assert_eq!(w.len(), 13);
        assert!((w.iter().sum::<f32>() - 1.0).abs() < 1e-6);
        assert!((0..6).all(|k| w[k] == w[12 - k] && w[k] < w[k + 1]));
        assert!(
            (w[6] / w[8] - 0.5f32.exp()).abs() < 1e-4,
            "e^(k² / 2σ²), k = 2"
        );
    }

    #[test]
    fn the_lights_colour_temperature_and_its_field() {
        let warm = blackbody(3_200.0);
        let cool = blackbody(6_500.0);
        assert_eq!((warm[1], cool[1]), (1.0, 1.0), "relative to green");
        assert!(warm[0] > 1.3 && warm[2] < 0.6, "warm: {warm:?}");
        assert!(cool[2] > 1.0 && cool[0] < 0.95, "cool: {cool:?}");
        // Hot enough that Planck's −1 matters: worked out on its own.
        let hot = blackbody(20_000.0);
        assert!(
            (hot[0] - 0.673323).abs() < 1e-5 && (hot[2] - 1.59323).abs() < 1e-5,
            "{hot:?}"
        );
        assert_eq!(unevenness(0.0, 0.0, 0.1), 1.0);
        assert!(near(f64::from(unevenness(1.0, 0.0, 0.1)), 1.06, 1e-6));
        assert!(near(f64::from(unevenness(1.0, -1.0, 0.1)), 1.08, 1e-6));
        assert_eq!(vignette(0.0, 0.0, 0.15), 1.0);
        assert!(
            near(f64::from(vignette(1.0, 1.0, 0.15)), 0.85, 1e-6),
            "darker by its vignetting in the corners"
        );
    }

    #[test]
    fn a_grid_counts_its_tiles_exactly_and_bilinear_holds_at_its_edges() {
        let grid = |first, size| Grid {
            level: 0,
            first,
            size,
        };
        assert_eq!(grid((0, 0), (256, 256)).tiles(), ((0, 0), 1, 1));
        assert_eq!(grid((0, 0), (257, 512)).tiles(), ((0, 0), 2, 2));
        assert_eq!(grid((-1, 255), (2, 2)).tiles(), ((-1, 0), 2, 2));
        let plane: Vec<Stains> = (0..4)
            .map(|k| Stains {
                haematoxylin: k as f32,
                eosin: 10.0 * k as f32,
            })
            .collect();
        assert_eq!(bilinear(&plane, 2, 2, 0.5, 0.5).haematoxylin, 0.0);
        assert_eq!(bilinear(&plane, 2, 2, 1.0, 0.5).haematoxylin, 0.5);
        assert_eq!(
            bilinear(&plane, 2, 2, 9.0, 9.0),
            plane[3],
            "held at the far edge"
        );
        assert_eq!(
            bilinear(&plane, 2, 2, -9.0, -9.0),
            plane[0],
            "and the near one"
        );
        assert_eq!(bilinear(&plane, 2, 2, 1.5, 9.0).haematoxylin, 3.0);
    }

    #[test]
    fn a_pixel_is_lit_by_its_place_and_its_optical_density() {
        let light = Light {
            intensity: 1_000.0,
            colour_temperature: 3_200.0,
            unevenness: 0.1,
        };
        let warmth = [1.4, 1.0, 0.6];
        // A 2 × 2 sensor: pixel (0, 1) sits at u = −½, v = ½.
        let od = |c: usize| 0.3 * HAEMATOXYLIN[c] + 0.1 * EOSIN[c];
        let p = lit(&light, warmth, 0.2, std::array::from_fn(od), (0, 1), (2, 2));
        let k = 1_000.0 * (1.0 + 0.1 * (-0.3 - 0.15 - 0.025)) * (1.0 - 0.2 * 0.25);
        for c in 0..3 {
            assert!(
                (p[c] - k * warmth[c] * 10f32.powf(-od(c))).abs() < 1e-3,
                "{c}: {p:?}"
            );
        }
    }

    #[test]
    fn its_grid_covers_the_field_and_its_tiles_the_grid() {
        let fov = FieldOfView {
            centre: (-300.0, 4_000.0),
            optics: small(20.0, 0.42, 0.2),
        };
        let grid = Grid::new(&fov, 4.0, (0.0, 0.0));
        // Moving: wider on the side it moves to, and only there.
        let moving = Grid::new(&fov, 4.0, (30.0, -20.0));
        let p = grid.pixel();
        assert_eq!(moving.first.0, grid.first.0);
        assert!(((grid.first.1 - moving.first.1) as f64 * p - 20.0).abs() <= p);
        assert!(((moving.size.0 - grid.size.0) as f64 * p - 30.0).abs() <= p);
        assert!(((moving.size.1 - grid.size.1) as f64 * p - 20.0).abs() <= 2.0 * p);
        assert_eq!(grid.level, 1);
        let p = grid.pixel();
        let (x0, y0, x1, y1) = fov.bounds(0.0);
        assert!(grid.first.0 as f64 * p <= x0 && grid.first.1 as f64 * p <= y0);
        assert!((grid.first.0 + i64::from(grid.size.0)) as f64 * p >= x1);
        assert!((grid.first.1 + i64::from(grid.size.1)) as f64 * p >= y1);
        let ((c0, r0), columns, rows) = grid.tiles();
        let t = i64::from(TILE);
        assert!(i64::from(c0) * t <= grid.first.0 && i64::from(r0) * t <= grid.first.1);
        assert!(i64::from(c0 + columns as i32) * t >= grid.first.0 + i64::from(grid.size.0));
        assert!(i64::from(r0 + rows as i32) * t >= grid.first.1 + i64::from(grid.size.1));
        assert!(c0 < 0, "the box crosses x = 0: {c0}");
    }

    fn sharpness(f: &Field) -> f64 {
        let w = f.width as usize;
        (0..f.rgb.len() - 1)
            .filter(|k| (k + 1) % w != 0)
            .map(|k| f64::from(f.rgb[k + 1][1] - f.rgb[k][1]).powi(2))
            .sum()
    }

    #[test]
    fn the_field_is_sharpest_in_focus_and_bare_glass_is_the_light() {
        let sample = HeSample::new(7, SectionConfig::default()).unwrap();
        let light = Light {
            unevenness: 0.0,
            ..Light::default()
        };
        let fov = FieldOfView {
            centre: (1_000.0, 1_000.0),
            optics: small(50.0, 0.55, 0.3),
        };
        let focused = field(&sample, &fov, &light, 2.0).unwrap();
        assert_eq!(
            (focused.width, focused.height, focused.rgb.len()),
            (192, 128, 192 * 128)
        );
        let blurred = field(&sample, &fov, &light, 12.0).unwrap();
        assert!(
            sharpness(&focused) > 2.0 * sharpness(&blurred),
            "{} against {}",
            sharpness(&focused),
            sharpness(&blurred)
        );
        assert_eq!(
            field(&sample, &fov, &light, 2.0).unwrap(),
            focused,
            "the same twice"
        );
        // Somewhere bare: the light itself, dimmed only by the vignetting.
        let glass = (0..200)
            .map(|i| (f64::from(i) * 37.0, 3_000.0))
            .find(|&(x, y)| {
                (0..9).all(|k| {
                    sample.column(
                        x + f64::from(k % 3) * 15.0 - 15.0,
                        y + f64::from(k / 3) * 15.0 - 15.0,
                    ) == crate::he::Column::default()
                })
            })
            .expect("bare glass");
        let bare = field(
            &sample,
            &FieldOfView {
                centre: glass,
                optics: small(20.0, 0.42, 0.0),
            },
            &light,
            2.0,
        )
        .unwrap();
        let middle = bare.rgb[64 * 192 + 96];
        let warmth = blackbody(3_200.0);
        for c in 0..3 {
            assert!(
                near(
                    f64::from(middle[c]),
                    f64::from(1_000.0 * warmth[c] * vignette(1.0 / 192.0, 1.0 / 128.0, 0.15)),
                    1e-2
                ),
                "{middle:?}"
            );
        }
        let corner = bare.rgb[0][1];
        assert!(corner < middle[1] * 0.9, "the corners darker");
        let shown = bare.srgb8(1_000.0 * warmth[0]);
        assert_eq!(shown.len(), 192 * 128 * 3);
        let at = (64 * 192 + 96) * 3;
        assert_eq!(
            &shown[at..at + 3],
            &crate::he::srgb8(middle.map(|v| v / (1_000.0 * warmth[0])))
        );
    }

    #[test]
    fn defocus_keeps_the_light_and_the_contrast_is_highest_in_focus() {
        // A lens spreads the light a section lets through, and neither makes nor takes any: a
        // frame's mean light is the same at any focus, and its contrast falls away from
        // focus, at any scale. So the normalised variance of its green, binned as autofocus
        // bins it, is highest in focus. Blurring the stains instead, a frame was brighter in
        // focus, and the measure dipped there.
        let sample = HeSample::new(7, SectionConfig::default()).unwrap();
        let light = Light {
            unevenness: 0.0,
            ..Light::default()
        };
        let optics = Optics {
            sensor: Sensor {
                width: 480,
                height: 320,
                pixel: 2.4,
            },
            ..Optics::new(10.0, 0.25, 0.0).unwrap()
        };
        // A field that is all tissue.
        let centre = (0..400)
            .map(|i| {
                (
                    1_000.0 + f64::from(i % 20) * 150.0,
                    1_000.0 + f64::from(i / 20) * 150.0,
                )
            })
            .find(|&(x, y)| {
                (0..35).all(|k| {
                    sample.column(
                        x + f64::from(k % 7) * 20.0 - 60.0,
                        y + f64::from(k / 7) * 20.0 - 40.0,
                    ) != crate::he::Column::default()
                })
            })
            .expect("tissue");
        let fov = FieldOfView { centre, optics };
        let middle = f64::from(SectionConfig::default().thickness) / 2.0;
        let at = |defocus: f64| {
            let f = field(&sample, &fov, &light, middle + defocus).unwrap();
            let green: Vec<f64> = f.rgb.iter().map(|p| f64::from(p[1])).collect();
            let mean = green.iter().sum::<f64>() / green.len() as f64;
            // Binned 8 × 8, as autofocus bins a whole frame to 512 across.
            let (bw, bh) = (480 / 8, 320 / 8);
            let binned: Vec<f64> = (0..bw * bh)
                .map(|k| {
                    let (bx, by) = (k % bw, k / bw);
                    (0..64)
                        .map(|j| green[(8 * by + j / 8) * 480 + 8 * bx + j % 8])
                        .sum::<f64>()
                        / 64.0
                })
                .collect();
            let m = binned.iter().sum::<f64>() / binned.len() as f64;
            let variance =
                binned.iter().map(|v| (v - m).powi(2)).sum::<f64>() / binned.len() as f64;
            (mean, variance / m)
        };
        let (light_in_focus, in_focus) = at(0.0);
        for defocus in [-12.0, -8.0, -4.0, -2.0, 2.0, 4.0, 8.0, 12.0] {
            let (mean, measure) = at(defocus);
            assert!(
                ((mean - light_in_focus) / light_in_focus).abs() < 2e-4,
                "{defocus} µm out: {mean} against {light_in_focus} in focus"
            );
            assert!(
                measure < in_focus,
                "{defocus} µm out: {measure} against {in_focus} in focus"
            );
        }
    }

    #[test]
    fn a_binned_sensor_sees_the_same_field_in_bigger_pixels() {
        let two = MICHROME_20.binned(2);
        assert_eq!((two.width, two.height, two.pixel), (2_736, 1_824, 4.8));
        let three = MICHROME_20.binned(3);
        assert_eq!((three.width, three.height), (1_824, 1_216));
        assert!(near(three.pixel, 7.2, 1e-12));
        assert_eq!(MICHROME_20.binned(0), MICHROME_20);
        let sample = HeSample::new(7, SectionConfig::default()).unwrap();
        let light = Light::default();
        let fine = small(20.0, 0.42, 0.0);
        let coarse = Optics {
            sensor: fine.sensor.binned(2),
            ..fine
        };
        assert!(near(coarse.pixel(), 2.0 * fine.pixel(), 1e-12));
        let at = |optics| FieldOfView {
            centre: (1_000.0, 1_000.0),
            optics,
        };
        let a = field(&sample, &at(fine), &light, 2.0).unwrap();
        let b = field(&sample, &at(coarse), &light, 2.0).unwrap();
        assert_eq!((b.width, b.height), (96, 64));
        // A binned pixel's light is its four pixels' mean, as each is a 2.4 µm pixel's worth.
        let mean =
            |f: &Field| f.rgb.iter().map(|p| f64::from(p[1])).sum::<f64>() / f.rgb.len() as f64;
        assert!(
            near(mean(&a), mean(&b), 0.01 * mean(&a)),
            "{} against {}",
            mean(&a),
            mean(&b)
        );
        let quad = |c: u32, r: u32| {
            (0..4)
                .map(|k| f64::from(a.rgb[((2 * r + k / 2) * 192 + 2 * c + k % 2) as usize][1]))
                .sum::<f64>()
                / 4.0
        };
        // Point-sampled at the binned pixel's middle, against its four pixels' mean: close on
        // average, apart only at sharp edges.
        let diffs: Vec<f64> = (0..64 * 96)
            .map(|k| (quad(k % 96, k / 96) - f64::from(b.rgb[k as usize][1])).abs())
            .collect();
        let average = diffs.iter().sum::<f64>() / diffs.len() as f64;
        let worst = diffs.iter().copied().fold(0.0, f64::max);
        eprintln!(
            "binned: {average:.2} apart on average, {worst:.1} at most, of {:.0}",
            mean(&a)
        );
        assert!(
            average < 0.01 * mean(&a) && worst < 0.1 * mean(&a),
            "{average}, {worst}"
        );
    }

    #[test]
    fn motion_is_sampled_along_each_rows_exposure() {
        let m = Motion {
            velocity: (300.0, -400.0),
            exposure: 0.01,
            line_time: 1e-5,
        };
        // Row 0's four samples at the middles of their quarters of 10 ms; row 100 a ms later.
        let (x, y) = m.offset(0.0, 0, 4);
        assert!(near(x, 300.0 * 0.00125, 1e-12) && near(y, -400.0 * 0.00125, 1e-12));
        let (x, _) = m.offset(100.0, 3, 4);
        assert!(near(x, 300.0 * (0.001 + 0.00875), 1e-12), "{x}");
        // 5 µm over the exposure: one sample a pixel, at most 16.
        assert_eq!(m.samples(1.0), 5);
        assert_eq!(m.samples(1.25), 4);
        assert_eq!(m.samples(0.1), 16);
        assert_eq!(Motion::STILL.samples(0.1), 1);
        let (x, y) = m.travel(100);
        assert!(near(x, 300.0 * 0.011, 1e-9) && near(y, -400.0 * 0.011, 1e-9));
        assert_eq!(Motion::STILL.travel(3_648), (0.0, 0.0));
    }

    #[test]
    fn motion_averages_the_light_along_its_path() {
        let sample = HeSample::new(7, SectionConfig::default()).unwrap();
        let light = Light::default();
        // At 10× the section is one depth group, whose light the path averages.
        let optics = small(10.0, 0.25, 0.3);
        assert_eq!(depth_groups(&optics, 2.0, 4.0).len(), 1);
        let fov = FieldOfView {
            centre: (1_000.0, 1_000.0),
            optics,
        };
        let pixel = optics.pixel();
        // 11.5 pixels over 10 ms, aslant: twelve samples.
        let speed = 11.5 * pixel / 0.01;
        let motion = Motion {
            velocity: (0.6 * speed, 0.8 * speed),
            exposure: 0.01,
            line_time: 0.0,
        };
        assert_eq!(motion.samples(pixel), 12);
        let moving = field_moving(&sample, &fov, &motion, &light, 2.0).unwrap();
        let still: Vec<Field> = (0..12)
            .map(|k| {
                let (dx, dy) = motion.offset(0.0, k, 12);
                let at = FieldOfView {
                    centre: (1_000.0 + dx, 1_000.0 + dy),
                    optics,
                };
                field(&sample, &at, &light, 2.0).unwrap()
            })
            .collect();
        // The sensor adds up the light, so a moving frame is the still ones' mean, as the blur
        // is linear in the light.
        let mut worst = 0.0f32;
        for (k, m) in moving.rgb.iter().enumerate() {
            for (c, v) in m.iter().enumerate() {
                let mean = still.iter().map(|f| f.rgb[k][c]).sum::<f32>() / 12.0;
                worst = worst.max((v / mean).ln().abs());
            }
        }
        assert!(worst < 1e-4, "the path's average, within {worst}");
        assert!(
            sharpness(&moving) < 0.8 * sharpness(&still[0]),
            "smeared: {} against {}",
            sharpness(&moving),
            sharpness(&still[0])
        );
        assert_eq!(
            field_moving(&sample, &fov, &Motion::STILL, &light, 2.0).unwrap(),
            field(&sample, &fov, &light, 2.0).unwrap(),
            "still is still"
        );
    }

    /// The whole-pixel shift that best lays row `row` of `a` over `b`'s: a's pixel c shows
    /// what b's c + shift does.
    fn shift(a: &Field, b: &Field, row: u32) -> i32 {
        let w = a.width as usize;
        let at = |f: &Field, c: usize| f.rgb[row as usize * w + c][1];
        (-4..=8)
            .map(|s: i32| {
                let d: f32 = (12..w - 12)
                    .map(|c| (at(a, c) - at(b, (c as i32 + s) as usize)).abs())
                    .sum();
                (s, d)
            })
            .min_by(|x, y| x.1.total_cmp(&y.1))
            .expect("shifts")
            .0
    }

    #[test]
    fn a_rolling_shutter_skews_the_field() {
        let sample = HeSample::new(7, SectionConfig::default()).unwrap();
        let light = Light::default();
        let optics = small(20.0, 0.42, 0.0);
        let fov = FieldOfView {
            centre: (1_000.0, 1_000.0),
            optics,
        };
        // Each row 10 µs after the one above, at no exposure, the stage moving along x: a
        // pixel every 40 rows.
        let motion = Motion {
            velocity: (optics.pixel() / (40.0 * 1e-5), 0.0),
            exposure: 0.0,
            line_time: 1e-5,
        };
        assert_eq!(motion.samples(optics.pixel()), 1);
        let skewed = field_moving(&sample, &fov, &motion, &light, 2.0).unwrap();
        let still = field(&sample, &fov, &light, 2.0).unwrap();
        for (row, expected) in [(0, 0), (40, 1), (80, 2), (120, 3)] {
            assert_eq!(shift(&skewed, &still, row), expected, "row {row}");
            assert_eq!(shift(&still, &still, row), 0);
        }
    }

    #[test]
    fn with_no_slide_the_field_is_the_light() {
        let light = Light::default();
        let fov = FieldOfView {
            centre: (1_000.0, 1_000.0),
            optics: small(20.0, 0.42, 0.0),
        };
        let bare = bare_field(&fov, &light);
        assert_eq!((bare.width, bare.height), (192, 128));
        let warmth = blackbody(light.colour_temperature);
        let (u, v) = (1.0 / 192.0, 1.0 / 128.0);
        let middle = bare.rgb[64 * 192 + 96];
        for c in 0..3 {
            let expected = light.intensity
                * warmth[c]
                * unevenness(u, v, light.unevenness)
                * vignette(u, v, fov.optics.vignetting);
            assert!(
                near(f64::from(middle[c]), f64::from(expected), 1e-3),
                "{middle:?}"
            );
        }
        assert!(bare.rgb[0][1] < middle[1], "the corners darker");
    }

    #[test]
    fn changing_the_objective_changes_the_field_and_its_blur() {
        let sample = HeSample::new(7, SectionConfig::default()).unwrap();
        let light = Light::default();
        let at = |m: f64, na: f64| {
            field(
                &sample,
                &FieldOfView {
                    centre: (1_000.0, 1_000.0),
                    optics: small(m, na, 0.0),
                },
                &light,
                2.0,
            )
            .unwrap()
        };
        let (ten, twenty) = (at(10.0, 0.28), at(20.0, 0.42));
        assert_ne!(ten, twenty);
        let mean =
            |f: &Field| f.rgb.iter().map(|p| f64::from(p[1])).sum::<f64>() / f.rgb.len() as f64;
        assert!(mean(&ten) > 0.0 && mean(&twenty) > 0.0);
    }
}
