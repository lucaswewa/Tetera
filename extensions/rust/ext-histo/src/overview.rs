//! The overview: each tile's pixels placed by where the stage was, their light averaged into
//! the overview's coarser pixels; the glass's light; each pixel's optical density.
//!
//! Nothing is registered: at 10 µm a pixel, the stage's error of a few µm is under a pixel.

use crate::grid::Rect;

/// The most pixels an overview has: 4 million, some 250 MB as it is made; 20 × 20 mm at 10 µm.
pub const MOST_PIXELS: usize = 4_000_000;

/// The least light let through that is told apart: below it, a density of 3.
pub const LEAST_LIGHT: f64 = 1e-3;

/// The share of the overview's pixels at or below the glass's light, in each channel.
pub const GLASS: f64 = 0.99;

/// An 8-bit sRGB sample made linear, from 0 to 1 (IEC 61966-2-1).
pub fn linear(sample: u8) -> f64 {
    let c = f64::from(sample) / 255.0;
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// Linear light, from 0 to 1, made 8-bit sRGB (IEC 61966-2-1), clamped.
pub fn encoded(light: f64) -> u8 {
    let l = light.clamp(0.0, 1.0);
    let c = if l <= 0.003_130_8 {
        l * 12.92
    } else {
        1.055 * l.powf(1.0 / 2.4) - 0.055
    };
    (c * 255.0).round() as u8
}

/// An overview as it is made: for each of its pixels, the sum of the linear light of the
/// frames' pixels in it, and how many.
#[derive(Debug, Clone)]
pub struct Overview {
    /// Its first pixel's corner, at the rectangle's least x and y, µm.
    pub origin: [f64; 2],
    /// Its pixel's side, µm.
    pub pixel: f64,
    /// Its width and height, pixels.
    pub size: [usize; 2],
    sums: Vec<[f64; 3]>,
    counts: Vec<u32>,
    table: [f64; 256],
}

impl Overview {
    /// The middle of its pixel `i`, row by row, on the stage, µm.
    pub fn middle(&self, i: usize) -> [f64; 2] {
        let w = self.size[0];
        [
            self.origin[0] + ((i % w) as f64 + 0.5) * self.pixel,
            self.origin[1] + ((i / w) as f64 + 0.5) * self.pixel,
        ]
    }

    /// An empty overview of `rect`, of pixels `pixel` µm, as many as cover it: refused if more
    /// than [`MOST_PIXELS`].
    pub fn new(rect: Rect, pixel: f64) -> Result<Self, String> {
        if !(pixel.is_finite() && pixel > 0.0) {
            return Err(format!(
                "an overview's pixel is more than 0 µm, not {pixel}"
            ));
        }
        let [w, h] = rect.size().map(|s| (s / pixel).ceil().max(1.0));
        if w * h > MOST_PIXELS as f64 {
            return Err(format!(
                "an overview of {w} × {h} pixels is more than {MOST_PIXELS}: a larger pixel"
            ));
        }
        let size = [w as usize, h as usize];
        Ok(Self {
            origin: [rect.x[0], rect.y[0]],
            pixel,
            size,
            sums: vec![[0.0; 3]; size[0] * size[1]],
            counts: vec![0; size[0] * size[1]],
            table: std::array::from_fn(|v| linear(v as u8)),
        })
    }

    /// Adds a frame in 8-bit sRGB, `rows` of `width` pixels of 3 channels each, taken with the
    /// stage at `at`: a pixel `dx` columns and `dy` rows from the frame's middle lies at `at`
    /// plus `to_stage` times `(dx, dy)` µm (P3.02b). Pixels beyond the overview are left out.
    pub fn add<'r>(
        &mut self,
        rows: impl IntoIterator<Item = &'r [u8]>,
        [width, height]: [u32; 2],
        at: [f64; 2],
        to_stage: [[f64; 2]; 2],
    ) {
        let [[a, b], [c, d]] = to_stage;
        let [w, h] = self.size;
        let inverse = 1.0 / self.pixel;
        let (half_w, half_h) = (f64::from(width) / 2.0, f64::from(height) / 2.0);
        for (y, row) in rows.into_iter().take(height as usize).enumerate() {
            let dy = y as f64 + 0.5 - half_h;
            for (x, p) in row
                .as_chunks::<3>()
                .0
                .iter()
                .take(width as usize)
                .enumerate()
            {
                let dx = x as f64 + 0.5 - half_w;
                let col = (at[0] + a * dx + b * dy - self.origin[0]) * inverse;
                let line = (at[1] + c * dx + d * dy - self.origin[1]) * inverse;
                if !(col >= 0.0 && line >= 0.0) {
                    continue;
                }
                let (col, line) = (col as usize, line as usize);
                if col >= w || line >= h {
                    continue;
                }
                let i = line * w + col;
                let sum = &mut self.sums[i];
                for k in 0..3 {
                    sum[k] += self.table[usize::from(p[k])];
                }
                self.counts[i] += 1;
            }
        }
    }

    /// Each pixel's mean light, by channel, from 0 to 1: none where no frame reached.
    pub fn light(&self) -> Vec<Option<[f64; 3]>> {
        self.sums
            .iter()
            .zip(&self.counts)
            .map(|(s, &n)| (n > 0).then(|| s.map(|v| v / f64::from(n))))
            .collect()
    }
}

/// The glass's light in each channel: the [`GLASS`] share of the pixels reached are at or below
/// it. Refused if no pixel was reached, or the glass would be dark.
pub fn glass(light: &[Option<[f64; 3]>]) -> Result<[f64; 3], String> {
    let reached: Vec<[f64; 3]> = light.iter().flatten().copied().collect();
    if reached.is_empty() {
        return Err("no frame reached the overview".into());
    }
    let at = ((reached.len() - 1) as f64 * GLASS).round() as usize;
    let mut glass = [0.0; 3];
    for (k, g) in glass.iter_mut().enumerate() {
        let mut channel: Vec<f64> = reached.iter().map(|p| p[k]).collect();
        *g = *channel.select_nth_unstable_by(at, f64::total_cmp).1;
    }
    if glass.iter().any(|&g| g < LEAST_LIGHT) {
        return Err(format!(
            "the overview's brightest is {glass:?}, too dark for glass: a longer exposure"
        ));
    }
    Ok(glass)
}

/// Each pixel's optical density, the mean of its channels' −log₁₀ of their light over the
/// glass's, from 0 to 3: 0 where no frame reached.
pub fn densities(light: &[Option<[f64; 3]>], glass: [f64; 3]) -> Vec<f32> {
    light
        .iter()
        .map(|p| {
            p.map_or(0.0, |p| {
                let sum: f64 = (0..3)
                    .map(|k| -(p[k] / glass[k]).clamp(LEAST_LIGHT, 1.0).log10())
                    .sum();
                // Adding 0 makes the glass's −0 a 0.
                (sum / 3.0 + 0.0) as f32
            })
        })
        .collect()
}

/// The overview as an 8-bit sRGB picture, its glass white: white where no frame reached.
pub fn picture(light: &[Option<[f64; 3]>], glass: [f64; 3]) -> Vec<u8> {
    light
        .iter()
        .flat_map(|p| {
            p.map_or([255; 3], |p| {
                std::array::from_fn(|k| encoded(p[k] / glass[k]))
            })
        })
        .collect()
}
