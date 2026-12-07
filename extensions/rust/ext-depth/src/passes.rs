//! The two passes over a stack (P3.06b), on the CPU or the GPU, the same steps a plane at a
//! time: the first measures each plane and keeps each pixel's peak; the depths are found; the
//! second blends the picture all in focus.

use crate::depth::{self, Peaks};
use crate::focus::{luma, sum_modified_laplacian};
use crate::gpu;

/// The passes on the CPU.
pub struct Cpu {
    width: usize,
    spacing: usize,
    radius: usize,
    peaks: Peaks,
    /// The plane before's measure.
    before: Option<Vec<f32>>,
    /// Each pixel's plane, once the depths are found.
    plane: Vec<f32>,
    /// The picture's sums, three a pixel.
    sums: Vec<f32>,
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
            plane: Vec::new(),
            sums: Vec::new(),
        }
    }
}

/// Where the passes run.
pub enum Passes<'g> {
    /// On the CPU.
    Cpu(Box<Cpu>),
    /// On the GPU.
    Gpu(Box<gpu::Engine<'g>>),
}

impl Passes<'_> {
    /// Where they run: `cpu` or `gpu`.
    pub fn device(&self) -> &'static str {
        match self {
            Self::Cpu(_) => "cpu",
            Self::Gpu(_) => "gpu",
        }
    }

    /// Adds the next plane, `rgb` in 8-bit colour: its measure, and each pixel's peak.
    pub fn measure(&mut self, rgb: &[u8]) -> Result<(), String> {
        match self {
            Self::Cpu(c) => {
                let measure = sum_modified_laplacian(&luma(rgb), c.width, c.spacing, c.radius);
                c.peaks.add(&measure, c.before.as_deref());
                c.before = Some(measure);
                Ok(())
            }
            Self::Gpu(g) => g.measure(rgb),
        }
    }

    /// Each pixel's depth along the planes' z, `z`, µm, and its confidence, a depth below
    /// `least` marked; and how many pixels peak at the first or last plane.
    pub fn depths(&mut self, z: &[f64], least: f64) -> Result<(Vec<f32>, Vec<f32>, usize), String> {
        match self {
            Self::Cpu(c) => {
                c.before = None;
                let depths = c.peaks.depths(z, least);
                let at_edge = c.peaks.at_edge();
                c.peaks = Peaks::new(0);
                c.plane = depths.plane;
                c.sums = vec![0.0; 3 * c.plane.len()];
                Ok((depths.depth_um, depths.confidence, at_edge))
            }
            Self::Gpu(g) => g.depths(z, least),
        }
    }

    /// Adds plane `k`, `rgb` in 8-bit colour, into the picture all in focus.
    pub fn blend(&mut self, k: usize, rgb: &[u8]) -> Result<(), String> {
        match self {
            Self::Cpu(c) => {
                depth::blend(&mut c.sums, rgb, k, &c.plane);
                Ok(())
            }
            Self::Gpu(g) => g.blend(k, rgb),
        }
    }

    /// The picture all in focus, in 8-bit colour.
    pub fn picture(&mut self) -> Result<Vec<u8>, String> {
        match self {
            Self::Cpu(c) => Ok(depth::picture(&std::mem::take(&mut c.sums))),
            Self::Gpu(g) => g.picture(),
        }
    }
}
