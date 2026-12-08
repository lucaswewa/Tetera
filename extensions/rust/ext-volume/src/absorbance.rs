//! Absorbance (P3.07b): how much light a pixel's sample takes away, as its optical density,
//! −log₁₀ of the light let through (the Beer–Lambert law), so that stain is bright and glass
//! dark.
//!
//! A plane through `raw-to-colour` is in 8-bit sRGB, its glass white once the flat is applied.
//! Each sample is made linear first (IEC 61966-2-1), as density is of light, not of the
//! encoding; the light let through is that linear value, the glass's being 1. A pixel's
//! density is the mean of its red's, green's and blue's.

/// The least light let through that is told apart: below it, as dark as this, a density of 3.
pub const LEAST_LIGHT: f64 = 1e-3;

/// An 8-bit sRGB sample made linear, from 0 to 1 (IEC 61966-2-1).
pub fn linear(sample: u8) -> f64 {
    let c = f64::from(sample) / 255.0;
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// The optical density of an 8-bit sRGB sample: −log₁₀ of its light, from 0 for white to 3.
pub fn density(sample: u8) -> f64 {
    // Adding 0 makes white's −0 a 0.
    -linear(sample).max(LEAST_LIGHT).log10() + 0.0
}

/// Each 8-bit sample's density, worked out once.
#[derive(Debug, Clone)]
pub struct Densities([f32; 256]);

impl Default for Densities {
    fn default() -> Self {
        Self(std::array::from_fn(|v| density(v as u8) as f32))
    }
}

impl Densities {
    /// The densities of a plane in 8-bit colour, `rgb`, a pixel's channels together: each the
    /// mean of its three.
    pub fn of(&self, rgb: &[u8]) -> Vec<f32> {
        let pixels = rgb.as_chunks::<3>().0;
        pixels
            .iter()
            .map(|p| p.iter().map(|&s| self.0[usize::from(s)]).sum::<f32>() / 3.0)
            .collect()
    }
}
