//! The sensor (P1.12b, ADR-0016): the field's light turned into a raw frame. Each pixel sees
//! its colour of an RGGB mosaic through its quantum efficiency; photoelectrons and dark
//! current arrive as Poisson counts, read noise adds a Gaussian; the well fills, the gain
//! and the black level map electrons to counts, 12 significant bits in 16-bit words, or 8.
//!
//! The noise comes from integer hashes of the seed, the pixel and the frame's number, so a
//! frame repeats exactly from its seed on the same backend.
//!
//! **Its fixed pattern and crosstalk** (P1.18a, ADR-0023), for calibration to find: each
//! pixel's offset and response, hot pixels, from the seed and the same in every frame; and
//! each colour of the mosaic seeing a row of a matrix of the light's red, green and blue. The
//! defaults are ideal: none, and the identity.

use crate::noise::{Seed, hash, unit};
use rayon::prelude::*;
use std::time::Duration;
use tetera_core::{Error, Result};

/// The sensor's physics, per pixel of 2.4 µm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SensorModel {
    /// Quantum efficiency in red, green and blue.
    pub quantum_efficiency: [f32; 3],
    /// The full well, electrons.
    pub full_well: f32,
    /// Read noise, electrons rms.
    pub read_noise: f32,
    /// Dark current, electrons a second.
    pub dark_current: f32,
    /// The black level, in 12-bit counts.
    pub black_level: u16,
    /// Electrons a count at a gain of 1, in 12 bits.
    pub electrons_per_count: f32,
    /// What differs from pixel to pixel, the same in every frame.
    pub fixed: FixedPattern,
    /// Each colour of the mosaic's row, red, green and blue: the light's red, green and blue
    /// it sees.
    pub crosstalk: [[f32; 3]; 3],
}

/// No crosstalk: each colour sees its own light.
pub const IDENTITY: [[f32; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// A sensor's fixed pattern: what differs from pixel to pixel, the same in every frame.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FixedPattern {
    /// Each pixel's offset, a Gaussian's σ, electrons.
    pub offset: f32,
    /// Each pixel's response, a Gaussian's σ about 1.
    pub response: f32,
    /// The share of its pixels that are hot.
    pub hot_fraction: f32,
    /// A hot pixel's dark current, electrons a second, besides the sensor's own.
    pub hot_dark_current: f32,
}

impl FixedPattern {
    /// None: every pixel alike.
    pub const NONE: FixedPattern = FixedPattern {
        offset: 0.0,
        response: 0.0,
        hot_fraction: 0.0,
        hot_dark_current: 0.0,
    };

    fn is_none(&self) -> bool {
        self.offset == 0.0 && self.response == 0.0 && self.hot_fraction == 0.0
    }
}

impl Default for SensorModel {
    /// A 20 MP back-illuminated sensor of 2.4 µm pixels, as the MIChrome 20's is.
    fn default() -> Self {
        Self {
            quantum_efficiency: [0.45, 0.62, 0.42],
            full_well: 15_000.0,
            read_noise: 2.2,
            dark_current: 0.5,
            black_level: 100,
            electrons_per_count: 3.76,
            fixed: FixedPattern::NONE,
            crosstalk: IDENTITY,
        }
    }
}

/// How a frame is exposed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Exposure {
    /// How long.
    pub time: Duration,
    /// The gain, 1 or more.
    pub gain: f32,
    /// Significant bits: 12, in 16-bit words, or 8.
    pub bits: u8,
    /// Pixels binned each way: their light and charge summed.
    pub binning: u32,
}

impl Exposure {
    /// Whether it is one the sensor takes.
    pub fn check(&self) -> Result<()> {
        if !(self.gain.is_finite() && self.gain >= 1.0)
            || !matches!(self.bits, 8 | 12)
            || self.binning == 0
        {
            return Err(Error::invalid_argument(format!(
                "a gain of {}, {} bits, binned {}: a gain of 1 or more, 8 or 12 bits, binned 1 or more",
                self.gain, self.bits, self.binning
            )));
        }
        Ok(())
    }
}

/// The colour of pixel (`col`, `row`) of an RGGB mosaic: 0 red, 1 green, 2 blue.
pub fn bayer(col: u32, row: u32) -> usize {
    match (row % 2, col % 2) {
        (0, 0) => 0,
        (1, 1) => 2,
        _ => 1,
    }
}

const SHOT: u32 = 40;
const READ: u32 = 41;
const OFFSET: u32 = 50;
const RESPONSE: u32 = 51;
const HOT: u32 = 52;

/// A uniform draw in (0, 1] for pixel (`col`, `row`) of frame `frame`, the `k`th for `salt`.
fn draw(seed: Seed, salt: u32, col: u32, row: u32, frame: u64, k: u32) -> f32 {
    let h = hash(
        seed,
        salt.wrapping_add(k << 8) ^ (frame >> 32) as u32,
        col as i32,
        row as i32,
        frame as u32 as i32,
    );
    1.0 - unit(h)
}

/// A standard normal draw, by Box–Muller.
fn normal(seed: Seed, salt: u32, col: u32, row: u32, frame: u64) -> f32 {
    let (u1, u2) = (
        draw(seed, salt, col, row, frame, 0),
        draw(seed, salt, col, row, frame, 1),
    );
    (-2.0 * u1.ln()).sqrt() * (std::f32::consts::TAU * u2).cos()
}

/// The largest mean drawn by inversion; above it, a Gaussian of the same mean and variance.
pub const POISSON_EXACT: f32 = 16.0;

/// A Poisson draw of mean `mean`: by inversion for a small mean, by a Gaussian above.
fn poisson(seed: Seed, col: u32, row: u32, frame: u64, mean: f32) -> f32 {
    if mean <= 0.0 {
        return 0.0;
    }
    if mean > POISSON_EXACT {
        return (mean + mean.sqrt() * normal(seed, SHOT, col, row, frame))
            .round()
            .max(0.0);
    }
    let u = draw(seed, SHOT + 1, col, row, frame, 0);
    let mut p = (-mean).exp();
    let mut cumulative = p;
    let mut k = 0.0;
    while u > cumulative && k < 64.0 {
        k += 1.0;
        p *= mean / k;
        cumulative += p;
    }
    k
}

/// Pixel (`col`, `row`)'s fixed pattern, binned `binning` × `binning`: its pixels' offsets
/// summed, electrons; their responses' mean; and their hot pixels' dark current summed,
/// electrons a second.
pub fn fixed_at(
    pattern: &FixedPattern,
    seed: Seed,
    col: u32,
    row: u32,
    binning: u32,
) -> (f32, f32, f32) {
    if pattern.is_none() {
        return (0.0, 1.0, 0.0);
    }
    let (mut offset, mut response, mut hot) = (0.0f32, 0.0f32, 0.0f32);
    for j in 0..binning {
        for i in 0..binning {
            let (c, r) = (col * binning + i, row * binning + j);
            offset += pattern.offset * normal(seed, OFFSET, c, r, 0);
            response += 1.0 + pattern.response * normal(seed, RESPONSE, c, r, 0);
            if unit(hash(seed, HOT, c as i32, r as i32, 0)) < pattern.hot_fraction {
                hot += pattern.hot_dark_current;
            }
        }
    }
    (offset, response / (binning * binning) as f32, hot)
}

/// The light pixel (`col`, `row`) of the mosaic sees of `rgb`, through its colour's row of
/// `crosstalk`.
pub fn seen(crosstalk: &[[f32; 3]; 3], rgb: [f32; 3], col: u32, row: u32) -> f32 {
    let m = crosstalk[bayer(col, row)];
    m[0] * rgb[0] + m[1] * rgb[1] + m[2] * rgb[2]
}

/// One pixel's count: `irradiance` in its colour, photoelectrons a ms at quantum efficiency 1,
/// from `model`, exposed as `exposure`.
pub fn pixel(
    model: &SensorModel,
    exposure: &Exposure,
    seed: Seed,
    frame: u64,
    col: u32,
    row: u32,
    irradiance: f32,
) -> u16 {
    let b = exposure.binning as f32;
    let area = b * b;
    let ms = exposure.time.as_secs_f32() * 1e3;
    let colour = bayer(col, row);
    let (offset, response, hot) = fixed_at(&model.fixed, seed, col, row, exposure.binning);
    let mean = irradiance * model.quantum_efficiency[colour] * response * ms
        + (model.dark_current * area + hot) * ms * 1e-3;
    let electrons = poisson(seed, col, row, frame, mean)
        + offset
        + model.read_noise * b * normal(seed, READ, col, row, frame);
    // Read noise may take a dark pixel below its black level; only the well has a limit.
    let well = electrons.min(model.full_well * area);
    let counts = (f32::from(model.black_level) + well * exposure.gain / model.electrons_per_count)
        .round()
        .clamp(0.0, 4_095.0);
    if exposure.bits == 8 {
        (counts as u16) >> 4
    } else {
        counts as u16
    }
}

/// A raw frame, row by row, from a field of `width` × `height` pixels' irradiance in red,
/// green and blue: each pixel its colour of the mosaic, through `model`.
pub fn expose(
    rgb: &[[f32; 3]],
    width: u32,
    height: u32,
    model: &SensorModel,
    exposure: &Exposure,
    seed: u64,
    frame: u64,
) -> Result<Vec<u16>> {
    exposure.check()?;
    if rgb.len() != width as usize * height as usize {
        return Err(Error::invalid_argument(format!(
            "a field of {} pixels for a {width} × {height} frame",
            rgb.len()
        )));
    }
    let seed = Seed::new(seed);
    Ok((0..rgb.len())
        .into_par_iter()
        .map(|k| {
            let (col, row) = ((k % width as usize) as u32, (k / width as usize) as u32);
            let area = (exposure.binning * exposure.binning) as f32;
            pixel(
                model,
                exposure,
                seed,
                frame,
                col,
                row,
                seen(&model.crosstalk, rgb[k], col, row) * area,
            )
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exposure(ms: u64, gain: f32, bits: u8) -> Exposure {
        Exposure {
            time: Duration::from_millis(ms),
            gain,
            bits,
            binning: 1,
        }
    }

    #[test]
    fn the_mosaic_is_rggb() {
        assert_eq!(
            [
                bayer(0, 0),
                bayer(1, 0),
                bayer(0, 1),
                bayer(1, 1),
                bayer(2, 2),
                bayer(3, 5)
            ],
            [0, 1, 1, 2, 0, 2]
        );
    }

    #[test]
    fn an_exposure_is_checked() {
        for bad in [
            exposure(1, 0.5, 12),
            exposure(1, f32::NAN, 12),
            exposure(1, 1.0, 10),
            Exposure {
                binning: 0,
                ..exposure(1, 1.0, 12)
            },
        ] {
            assert!(bad.check().is_err(), "{bad:?}");
        }
        exposure(1, 1.0, 8).check().unwrap();
        assert!(
            expose(
                &[[0.0; 3]; 3],
                2,
                2,
                &SensorModel::default(),
                &exposure(1, 1.0, 12),
                1,
                0
            )
            .is_err()
        );
    }

    /// The mean and variance of `n` × `n` pixels of one colour, lit evenly.
    fn statistics(model: &SensorModel, e: &Exposure, irradiance: f32, colour: usize) -> (f64, f64) {
        let n = 256u32;
        let field = vec![[irradiance; 3]; (n * n) as usize];
        let raw = expose(&field, n, n, model, e, 7, 3).unwrap();
        let values: Vec<f64> = (0..n * n)
            .filter(|k| bayer(k % n, k / n) == colour)
            .map(|k| f64::from(raw[k as usize]))
            .collect();
        let mean = values.iter().sum::<f64>() / values.len() as f64;
        let var =
            values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (values.len() - 1) as f64;
        (mean, var)
    }

    #[test]
    fn noise_matches_the_model_in_mean_and_variance() {
        let m = SensorModel::default();
        for (irradiance, ms, gain, colour) in [
            (100.0f32, 10u64, 1.0f32, 1usize),
            (100.0, 10, 4.0, 0),
            (1.0, 2, 1.0, 2),
            (0.0, 50, 2.0, 1),
            (500.0, 20, 1.0, 1),
        ] {
            let e = exposure(ms, gain, 12);
            let t = ms as f64;
            let electrons = f64::from(irradiance) * f64::from(m.quantum_efficiency[colour]) * t
                + f64::from(m.dark_current) * t * 1e-3;
            let k = f64::from(gain / m.electrons_per_count);
            // Poisson's variance is its mean; read noise adds its square; counts round.
            let mean = f64::from(m.black_level) + electrons * k;
            let var = (electrons + f64::from(m.read_noise).powi(2)) * k * k + 1.0 / 12.0;
            let (got_mean, got_var) = statistics(&m, &e, irradiance, colour);
            assert!(
                (got_mean - mean).abs() < 0.02 * mean.max(1.0) + 0.1,
                "{irradiance} {ms} ms ×{gain}: mean {got_mean} against {mean}"
            );
            assert!(
                (got_var - var).abs() < 0.08 * var + 0.1,
                "{irradiance} {ms} ms ×{gain}: variance {got_var} against {var}"
            );
        }
    }

    #[test]
    fn small_counts_are_poisson_and_large_ones_gaussian() {
        let s = Seed::new(5);
        for mean in [0.5f32, 3.0, 12.0, POISSON_EXACT + 0.5, 400.0] {
            let draws: Vec<f64> = (0..40_000)
                .map(|k| f64::from(poisson(s, k % 200, k / 200, 9, mean)))
                .collect();
            let m = draws.iter().sum::<f64>() / draws.len() as f64;
            let v = draws.iter().map(|d| (d - m).powi(2)).sum::<f64>() / (draws.len() - 1) as f64;
            let mean = f64::from(mean);
            assert!(
                (m - mean).abs() < 0.03 * mean + 0.02 && (v - mean).abs() < 0.06 * mean + 0.05,
                "{mean}: {m}, {v}"
            );
            assert!(
                draws.iter().all(|d| *d >= 0.0 && d.fract() == 0.0),
                "whole counts"
            );
        }
        assert_eq!(poisson(s, 0, 0, 0, 0.0), 0.0);
        assert_eq!(poisson(s, 0, 0, 0, -1.0), 0.0);
    }

    #[test]
    fn the_well_fills_and_the_counts_end_at_their_bits() {
        let m = SensorModel::default();
        let bright = vec![[1e9f32; 3]; 4];
        let raw = expose(&bright, 2, 2, &m, &exposure(10, 1.0, 12), 1, 0).unwrap();
        let full = (f32::from(m.black_level) + m.full_well / m.electrons_per_count).round() as u16;
        assert_eq!(raw, vec![full; 4], "a full well");
        let gained = expose(&bright, 2, 2, &m, &exposure(10, 16.0, 12), 1, 0).unwrap();
        assert_eq!(gained, vec![4_095; 4], "12 bits at most");
        let eight = expose(&bright, 2, 2, &m, &exposure(10, 16.0, 8), 1, 0).unwrap();
        assert_eq!(eight, vec![255; 4], "8 bits");
        let dark = expose(
            &[[0.0; 3]; 4],
            2,
            2,
            &SensorModel {
                read_noise: 0.0,
                dark_current: 0.0,
                ..m
            },
            &exposure(10, 1.0, 12),
            1,
            0,
        )
        .unwrap();
        assert_eq!(dark, vec![m.black_level; 4], "the black level in the dark");
    }

    #[test]
    fn binning_sums_its_pixels_light_and_charge() {
        let m = SensorModel {
            read_noise: 0.0,
            dark_current: 0.0,
            ..SensorModel::default()
        };
        let one = Exposure {
            binning: 1,
            ..exposure(10, 1.0, 12)
        };
        let two = Exposure { binning: 2, ..one };
        let (a, _) = statistics(&m, &one, 20.0, 1);
        let (b, _) = statistics(&m, &two, 20.0, 1);
        let black = f64::from(m.black_level);
        assert!(
            ((b - black) / (a - black) - 4.0).abs() < 0.05,
            "four pixels' light: {a} then {b}"
        );
    }

    #[test]
    fn dark_current_grows_with_the_exposure_and_the_binning() {
        let m = SensorModel {
            read_noise: 0.0,
            dark_current: 50.0,
            ..SensorModel::default()
        };
        let black = f64::from(m.black_level);
        let k = f64::from(m.electrons_per_count);
        for (secs, binning, electrons) in [(1u64, 1u32, 50.0), (4, 1, 200.0), (2, 2, 400.0)] {
            let e = Exposure {
                time: Duration::from_secs(secs),
                binning,
                ..exposure(0, 1.0, 12)
            };
            let (mean, _) = statistics(&m, &e, 0.0, 1);
            assert!(
                ((mean - black) * k - electrons).abs() < 0.03 * electrons,
                "{secs} s binned {binning}: {mean} counts, {electrons} e⁻ expected"
            );
        }
    }

    #[test]
    fn a_frame_repeats_from_its_seed_and_differs_by_its_number() {
        let m = SensorModel::default();
        let field = vec![[200.0f32, 300.0, 150.0]; 64];
        let e = exposure(5, 2.0, 12);
        let a = expose(&field, 8, 8, &m, &e, 11, 4).unwrap();
        assert_eq!(a, expose(&field, 8, 8, &m, &e, 11, 4).unwrap());
        assert_ne!(
            a,
            expose(&field, 8, 8, &m, &e, 11, 5).unwrap(),
            "the next frame's noise"
        );
        assert_ne!(
            a,
            expose(&field, 8, 8, &m, &e, 12, 4).unwrap(),
            "another seed"
        );
        // Each of the high bits: 8 << 32 is one the salts' own bits share.
        for high in [1u64 << 40, 8 << 32] {
            assert_ne!(
                a,
                expose(&field, 8, 8, &m, &e, 11, 4 + high).unwrap(),
                "a frame number's high bits, {high:#x}"
            );
        }
    }

    /// The fixed pattern a fresh instrument has (P1.18a): σ 3 electrons of offset, 1 % of
    /// response, and hot pixels, here 1 in 200 so a small frame has some.
    fn fresh() -> FixedPattern {
        FixedPattern {
            offset: 3.0,
            response: 0.01,
            hot_fraction: 0.005,
            hot_dark_current: 40_000.0,
        }
    }

    #[test]
    fn the_fixed_pattern_is_the_seeds_and_the_same_in_every_frame() {
        let seed = Seed::new(11);
        assert_eq!(
            fixed_at(&FixedPattern::NONE, seed, 3, 4, 1),
            (0.0, 1.0, 0.0)
        );
        let a = fixed_at(&fresh(), seed, 3, 4, 1);
        assert_eq!(a, fixed_at(&fresh(), seed, 3, 4, 1));
        assert_ne!(
            a,
            fixed_at(&fresh(), Seed::new(12), 3, 4, 1),
            "another seed"
        );
        assert_ne!(a, fixed_at(&fresh(), seed, 4, 4, 1), "another pixel");
        // Each pixel's response about 1, σ 1 %; its offset about 0, σ 3 electrons.
        let n = 128u32;
        let all: Vec<(f32, f32, f32)> = (0..n * n)
            .map(|k| fixed_at(&fresh(), seed, k % n, k / n, 1))
            .collect();
        let spread = |f: &dyn Fn(&(f32, f32, f32)) -> f32| {
            let m = all.iter().map(|x| f64::from(f(x))).sum::<f64>() / all.len() as f64;
            let v = all
                .iter()
                .map(|x| (f64::from(f(x)) - m).powi(2))
                .sum::<f64>()
                / all.len() as f64;
            (m, v.sqrt())
        };
        let (m, s) = spread(&|x| x.1);
        assert!(
            (m - 1.0).abs() < 1e-3 && (s - 0.01).abs() < 1e-3,
            "{m}, {s}"
        );
        let (m, s) = spread(&|x| x.0);
        assert!(m.abs() < 0.1 && (s - 3.0).abs() < 0.1, "{m}, {s}");
        let hot = all.iter().filter(|x| x.2 > 0.0).count() as f64 / all.len() as f64;
        assert!((hot - 0.005).abs() < 0.0015, "{hot}");
        // Binned 2 × 2: its four pixels' offsets and hot pixels summed, their responses' mean.
        let quad: Vec<_> = [(6, 8), (7, 8), (6, 9), (7, 9)]
            .iter()
            .map(|&(c, r)| fixed_at(&fresh(), seed, c, r, 1))
            .collect();
        let (o, r, h) = fixed_at(&fresh(), seed, 3, 4, 2);
        assert!((o - quad.iter().map(|q| q.0).sum::<f32>()).abs() < 1e-4);
        assert!((r - quad.iter().map(|q| q.1).sum::<f32>() / 4.0).abs() < 1e-6);
        assert_eq!(h, quad.iter().map(|q| q.2).sum::<f32>());
    }

    #[test]
    fn a_pixels_fixed_pattern_is_its_own_draws_of_the_seed() {
        // Each part from its own salt, at frame 0: what the GPU's twin draws too.
        let seed = Seed::new(17);
        let p = fresh();
        for (c, r) in [(0u32, 0u32), (5, 9), (31, 2), (100, 77)] {
            let (offset, response, hot) = fixed_at(&p, seed, c, r, 1);
            assert_eq!(offset, p.offset * normal(seed, OFFSET, c, r, 0));
            assert_eq!(response, 1.0 + p.response * normal(seed, RESPONSE, c, r, 0));
            let is_hot = unit(hash(seed, HOT, c as i32, r as i32, 0)) < p.hot_fraction;
            assert_eq!(hot, if is_hot { p.hot_dark_current } else { 0.0 });
        }
    }

    #[test]
    fn each_part_of_the_fixed_pattern_shows_on_its_own() {
        let seed = Seed::new(13);
        let parts = [
            FixedPattern {
                offset: 3.0,
                ..FixedPattern::NONE
            },
            FixedPattern {
                response: 0.1,
                ..FixedPattern::NONE
            },
            FixedPattern {
                hot_fraction: 0.05,
                hot_dark_current: 40_000.0,
                ..FixedPattern::NONE
            },
        ];
        for part in parts {
            let differ = (0..32 * 32u32)
                .filter(|k| fixed_at(&part, seed, k % 32, k / 32, 1) != (0.0, 1.0, 0.0))
                .count();
            assert!(differ > 20, "{part:?}: {differ} pixels differ");
        }
        // A pixel's response scales its light: its green pixels brighter where it is higher.
        let model = SensorModel {
            read_noise: 0.0,
            dark_current: 0.0,
            fixed: parts[1],
            ..SensorModel::default()
        };
        let field = vec![[400.0f32; 3]; 64 * 64];
        let raw = expose(&field, 64, 64, &model, &exposure(10, 1.0, 12), 13, 0).unwrap();
        let (x, y): (Vec<f64>, Vec<f64>) = (0..64 * 64u32)
            .filter(|k| bayer(k % 64, k / 64) == 1)
            .map(|k| {
                let response = fixed_at(&model.fixed, seed, k % 64, k / 64, 1).1;
                (f64::from(response), f64::from(raw[k as usize]))
            })
            .unzip();
        let n = x.len() as f64;
        let (mx, my) = (x.iter().sum::<f64>() / n, y.iter().sum::<f64>() / n);
        let cov: f64 = x.iter().zip(&y).map(|(a, b)| (a - mx) * (b - my)).sum();
        let vx: f64 = x.iter().map(|a| (a - mx).powi(2)).sum();
        let vy: f64 = y.iter().map(|b| (b - my).powi(2)).sum();
        let r = cov / (vx * vy).sqrt();
        assert!(r > 0.9, "the counts' correlation with the response: {r}");
    }

    #[test]
    fn dark_frames_show_the_fixed_pattern() {
        let m = SensorModel {
            fixed: fresh(),
            ..SensorModel::default()
        };
        let (w, h) = (64u32, 48u32);
        let e = exposure(10, 1.0, 12);
        let dark = vec![[0.0f32; 3]; (w * h) as usize];
        let frames: Vec<Vec<u16>> = (0..64)
            .map(|f| expose(&dark, w, h, &m, &e, 5, f).unwrap())
            .collect();
        let seed = Seed::new(5);
        let mut means = Vec::new();
        for k in 0..(w * h) as usize {
            let (col, row) = (k as u32 % w, k as u32 / w);
            let values: Vec<f64> = frames.iter().map(|f| f64::from(f[k])).collect();
            let mean = values.iter().sum::<f64>() / 64.0;
            let sd = (values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / 63.0).sqrt();
            let (offset, _, hot) = fixed_at(&m.fixed, seed, col, row, 1);
            let electrons = f64::from(offset) + f64::from(m.dark_current + hot) * 10e-3;
            let want = f64::from(m.black_level) + electrons / f64::from(m.electrons_per_count);
            // Four standard errors, and a little for the rounding of a quiet pixel.
            assert!(
                (mean - want).abs() <= 4.0 * sd / 8.0 + 0.05,
                "({col}, {row}): {mean} against {want}, σ {sd}"
            );
            means.push((mean, hot > 0.0));
        }
        // The hot pixels are the brightest.
        let hot = means.iter().filter(|(_, h)| *h).count();
        assert!(hot > 0);
        means.sort_by(|a, b| b.0.total_cmp(&a.0));
        assert!(means[..hot].iter().all(|(_, h)| *h), "the hot ones first");
    }

    #[test]
    fn each_colour_sees_its_row_of_the_crosstalk() {
        let m = [[0.82, 0.15, 0.03], [0.08, 0.84, 0.08], [0.03, 0.17, 0.80]];
        let red = [100.0f32, 0.0, 0.0];
        assert!((seen(&m, red, 0, 0) - 82.0).abs() < 1e-4, "a red pixel");
        assert!((seen(&m, red, 1, 0) - 8.0).abs() < 1e-4, "a green pixel");
        assert!((seen(&m, red, 1, 1) - 3.0).abs() < 1e-4, "a blue pixel");
        let white = [50.0f32; 3];
        for (c, r) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            assert!(
                (seen(&m, white, c, r) - 50.0).abs() < 1e-4,
                "white stays white"
            );
        }
        // The identity changes nothing, to the bit.
        let rgb = [123.456f32, 7.89, 0.001];
        for (c, r) in [(0, 0), (1, 0), (1, 1)] {
            assert_eq!(seen(&IDENTITY, rgb, c, r), rgb[bayer(c, r)]);
        }
        // Through a frame: a red field's green pixels see 8 % of it, its red ones 82 %.
        let model = SensorModel {
            read_noise: 0.0,
            dark_current: 0.0,
            crosstalk: m,
            ..SensorModel::default()
        };
        let e = exposure(10, 1.0, 12);
        let black = f64::from(model.black_level);
        let field = vec![[100.0f32, 0.0, 0.0]; 64 * 64];
        let raw = expose(&field, 64, 64, &model, &e, 7, 3).unwrap();
        let mean = |colour: usize| {
            let v: Vec<f64> = (0..64 * 64u32)
                .filter(|k| bayer(k % 64, k / 64) == colour)
                .map(|k| f64::from(raw[k as usize]) - black)
                .collect();
            v.iter().sum::<f64>() / v.len() as f64
        };
        let qe = model.quantum_efficiency;
        let (r, g) = (mean(0) / f64::from(qe[0]), mean(1) / f64::from(qe[1]));
        assert!((g / r - 0.08 / 0.82).abs() < 0.005, "{r} {g}");
    }
}
