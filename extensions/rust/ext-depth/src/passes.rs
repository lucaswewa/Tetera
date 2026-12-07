//! The pass over a stack (P3.06b), on the CPU or the GPU, the same steps a plane at a time:
//! each plane is measured, each pixel's peak and its colours either side kept; then the maps
//! are made from them.

use crate::depth::Peaks;
use crate::focus::{luma, sum_modified_laplacian};
use crate::gpu::{self, Maps};

/// The pass on the CPU.
pub struct Cpu {
    width: usize,
    spacing: usize,
    radius: usize,
    peaks: Peaks,
    /// The plane before's measure and colour.
    before: Option<(Vec<f32>, Vec<u8>)>,
}

impl Cpu {
    /// For frames of `width` × `height`, the measure's second differences `spacing` apart,
    /// over a window of `radius` pixels either side.
    pub fn new([width, height]: [u32; 2], spacing: u32, radius: u32) -> Self {
        let pixels = width as usize * height as usize;
        Self {
            width: width as usize,
            spacing: spacing as usize,
            radius: radius as usize,
            peaks: Peaks::new(pixels),
            before: None,
        }
    }
}

/// Where the pass runs.
pub enum Passes<'g> {
    /// On the CPU.
    Cpu(Box<Cpu>),
    /// On the GPU.
    Gpu(Box<gpu::Engine<'g>>),
}

impl Passes<'_> {
    /// Where it runs: `cpu` or `gpu`.
    pub fn device(&self) -> &'static str {
        match self {
            Self::Cpu(_) => "cpu",
            Self::Gpu(_) => "gpu",
        }
    }

    /// Adds the next plane, `rgb` in 8-bit colour: its measure, and each pixel's peak.
    pub fn measure(&mut self, rgb: Vec<u8>) -> Result<(), String> {
        match self {
            Self::Cpu(c) => {
                let measure = sum_modified_laplacian(&luma(&rgb), c.width, c.spacing, c.radius);
                let before = c
                    .before
                    .as_ref()
                    .map(|(m, rgb)| (m.as_slice(), rgb.as_slice()));
                c.peaks.add(&measure, &rgb, before);
                c.before = Some((measure, rgb));
                Ok(())
            }
            Self::Gpu(g) => g.measure(&rgb),
        }
    }

    /// The maps along the planes' z, `z`, µm, a depth below `least` marked.
    pub fn finish(&mut self, z: &[f64], least: f64) -> Result<Maps, String> {
        match self {
            Self::Cpu(c) => {
                c.before = None;
                let depths = c.peaks.depths(z, least);
                let maps = Maps {
                    picture: c.peaks.picture(&depths.plane),
                    at_edge: c.peaks.at_edge(),
                    depth_um: depths.depth_um,
                    confidence: depths.confidence,
                };
                c.peaks = Peaks::new(0);
                Ok(maps)
            }
            Self::Gpu(g) => g.finish(z, least),
        }
    }
}
