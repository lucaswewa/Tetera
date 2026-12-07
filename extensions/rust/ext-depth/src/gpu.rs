//! `depth.map` on the GPU (P3.06b): `kernels/depth.cu`, built into the library by `build.rs`
//! when `nvcc` is there, loaded through the host's table, and launched a plane at a time.
//!
//! The kernels are the CPU's code's twins, step for step. The GPU holds the run's buffers,
//! 45 bytes a pixel, asked for before the first frame is read, so that a stack that won't fit
//! is known at once; a plane's are freed before the maps are made, which take less.

use tetera_ext_sdk::{Arg, DeviceBuffer, Gpu, Kernel, Launch};

use crate::focus::BAND;

mod built {
    include!(concat!(env!("OUT_DIR"), "/kernels.rs"));
}

/// Whether the library was built with its kernels.
pub fn built() -> bool {
    built::DEPTH.is_some()
}

/// The bytes a pixel a run holds on the GPU: its colour and the plane before's, 3 each; its
/// measure, the window's sum across and the plane before's measure, 4 each; and what
/// [`crate::depth::Peaks`] keeps, 27.
pub const BYTES_A_PIXEL: usize = 6 + 12 + crate::depth::BYTES_A_PIXEL;

/// A block's threads.
const BLOCK: u32 = 256;

/// A block's threads, one a band of a column, for the window's sums.
const BANDS: u32 = 64;

/// The side of the transpose's tiles: `TILE` in `kernels/depth.cu`.
const TILE: u32 = 32;

/// The kernels.
#[derive(Debug, Clone, Copy)]
struct Kernels {
    modified_laplacian: Kernel,
    transpose: Kernel,
    window_down: Kernel,
    add_plane: Kernel,
    depths: Kernel,
}

impl Kernels {
    /// Loaded through `gpu`, from the library's fat binary.
    fn load(gpu: &Gpu<'_>) -> Result<Self, String> {
        let image = built::DEPTH.ok_or("it was built without its kernels: `nvcc` wasn't there")?;
        let module = gpu.module(image)?;
        let kernel = |name: &str| gpu.kernel(module, name);
        Ok(Self {
            modified_laplacian: kernel("modified_laplacian")?,
            transpose: kernel("transpose")?,
            window_down: kernel("window_down")?,
            add_plane: kernel("add_plane")?,
            depths: kernel("depths")?,
        })
    }
}

/// A plane's buffers: its colour and the plane before's, its measure, the measure turned and
/// the window's sum across, and the plane before's measure.
struct Plane<'g> {
    rgb: DeviceBuffer<'g>,
    rgb_before: DeviceBuffer<'g>,
    measure: DeviceBuffer<'g>,
    across: DeviceBuffer<'g>,
    before: DeviceBuffer<'g>,
}

/// Each pixel's peak, as [`crate::depth::Peaks`] keeps it: its plane, the measure there,
/// either side of it, and the least; and its colours there and either side.
struct Peaks<'g> {
    best: DeviceBuffer<'g>,
    top: DeviceBuffer<'g>,
    below: DeviceBuffer<'g>,
    above: DeviceBuffer<'g>,
    floor: DeviceBuffer<'g>,
    colours: DeviceBuffer<'g>,
}

/// What a pass makes, on the GPU or the CPU.
pub struct Maps {
    /// Each pixel's depth, µm, NaN where marked.
    pub depth_um: Vec<f32>,
    /// Its confidence, from 0 to 1.
    pub confidence: Vec<f32>,
    /// The picture all in focus, 8-bit colour.
    pub picture: Vec<u8>,
    /// How many pixels peak at the first or last plane.
    pub at_edge: usize,
}

/// The pass on the GPU, for frames of one size.
pub struct Engine<'g> {
    gpu: Gpu<'g>,
    kernels: Kernels,
    width: u32,
    height: u32,
    spacing: u32,
    radius: u32,
    /// The planes measured so far.
    planes: u32,
    /// Freed once the planes are measured.
    plane: Option<Plane<'g>>,
    peaks: Peaks<'g>,
}

impl<'g> Engine<'g> {
    /// On `gpu`, for frames of `width` × `height`, the measure's second differences `spacing`
    /// apart, over a window of `radius` pixels either side: its kernels loaded and its buffers
    /// granted, or why not.
    pub fn new(
        gpu: Gpu<'g>,
        [width, height]: [u32; 2],
        spacing: u32,
        radius: u32,
    ) -> Result<Self, String> {
        let kernels = Kernels::load(&gpu).map_err(|why| {
            format!("its kernels weren't loaded on a GPU the server lends: {why}")
        })?;
        let n = width as usize * height as usize;
        let granted = || -> Result<(Plane<'g>, Peaks<'g>), String> {
            let floats = |count: usize| gpu.alloc(4 * count);
            Ok((
                Plane {
                    rgb: gpu.alloc(3 * n)?,
                    rgb_before: gpu.alloc(3 * n)?,
                    measure: floats(n)?,
                    across: floats(n)?,
                    before: floats(n)?,
                },
                Peaks {
                    best: gpu.alloc(2 * n)?,
                    top: floats(n)?,
                    below: floats(n)?,
                    above: floats(n)?,
                    floor: floats(n)?,
                    colours: gpu.alloc(9 * n)?,
                },
            ))
        };
        let (plane, peaks) = granted().map_err(|why| {
            let mib = (BYTES_A_PIXEL * n) as f64 / f64::from(1 << 20);
            format!(
                "its buffers, {mib:.1} MiB for {width} × {height} pixels, weren't granted: {why}"
            )
        })?;
        Ok(Self {
            gpu,
            kernels,
            width,
            height,
            spacing,
            radius,
            planes: 0,
            plane: Some(plane),
            peaks,
        })
    }

    /// The pixels in a frame.
    fn pixels(&self) -> u32 {
        self.width * self.height
    }

    /// Adds the next plane, `rgb` in 8-bit colour: its measure, and each pixel's peak.
    pub fn measure(&mut self, rgb: &[u8]) -> Result<(), String> {
        let (w, h, k, n) = (self.width, self.height, self.planes, self.pixels());
        let Some(f) = &mut self.plane else {
            return Err("a plane measured after the maps were made".into());
        };
        f.rgb.upload(0, rgb)?;
        let (s, r, band) = (self.spacing, self.radius, BAND as u32);
        let k_ = &self.kernels;
        let launch = Launch::linear(n, BLOCK);
        let gpu = &self.gpu;
        let size = [Arg::value(&w), Arg::value(&h)];
        gpu.launch(
            k_.modified_laplacian,
            launch,
            &[
                Arg::buffer(&f.rgb),
                Arg::buffer(&f.measure),
                size[0],
                size[1],
                Arg::value(&s),
            ],
        )?;
        // The window's sum: across the rows as down the columns of the measure transposed,
        // turned back, then down the columns.
        let turn = |from: &DeviceBuffer<'_>, to: &DeviceBuffer<'_>, [w, h]: [u32; 2]| {
            let tiles = Launch::new([w.div_ceil(TILE), h.div_ceil(TILE), 1], [TILE, 8, 1]);
            let args = [
                Arg::buffer(from),
                Arg::buffer(to),
                Arg::value(&w),
                Arg::value(&h),
            ];
            gpu.launch(k_.transpose, tiles, &args)
        };
        let down = |from: &DeviceBuffer<'_>, to: &DeviceBuffer<'_>, [w, h]: [u32; 2]| {
            let bands = Launch::linear(w * h.div_ceil(band), BANDS);
            let args = [
                Arg::buffer(from),
                Arg::buffer(to),
                Arg::value(&w),
                Arg::value(&h),
                Arg::value(&r),
                Arg::value(&band),
            ];
            gpu.launch(k_.window_down, bands, &args)
        };
        turn(&f.measure, &f.across, [w, h])?;
        down(&f.across, &f.measure, [h, w])?;
        turn(&f.measure, &f.across, [h, w])?;
        down(&f.across, &f.measure, [w, h])?;
        let (before, rgb_before) = if k == 0 {
            (&f.measure, &f.rgb)
        } else {
            (&f.before, &f.rgb_before)
        };
        let p = &self.peaks;
        gpu.launch(
            k_.add_plane,
            launch,
            &[
                Arg::buffer(&f.measure),
                Arg::buffer(before),
                Arg::buffer(&f.rgb),
                Arg::buffer(rgb_before),
                Arg::buffer(&p.best),
                Arg::buffer(&p.top),
                Arg::buffer(&p.below),
                Arg::buffer(&p.above),
                Arg::buffer(&p.floor),
                Arg::buffer(&p.colours),
                Arg::value(&n),
                Arg::value(&k),
            ],
        )?;
        // Waits for the plane's kernels, by reading a sample back: the host's recipe shares
        // their stream, so that the next frame's read would wait for them instead, and their
        // time would be counted as reading's.
        f.measure.download(0, &mut [0.0f32])?;
        // This plane is the next's plane before.
        std::mem::swap(&mut f.measure, &mut f.before);
        std::mem::swap(&mut f.rgb, &mut f.rgb_before);
        self.planes += 1;
        Ok(())
    }

    /// The maps along the planes' z, `z`, µm, a depth below `least` marked. A plane's buffers
    /// are freed before the maps' are asked for.
    pub fn finish(&mut self, z: &[f64], least: f64) -> Result<Maps, String> {
        if self.plane.take().is_none() {
            return Err("the maps made twice".into());
        }
        let (n, planes) = (self.pixels(), self.planes);
        let gpu = &self.gpu;
        let z = gpu.upload(z)?;
        let floats = || gpu.alloc(4 * n as usize);
        let (depth, confidence) = (floats()?, floats()?);
        let (picture, edge) = (gpu.alloc(3 * n as usize)?, gpu.alloc(4)?);
        let p = &self.peaks;
        gpu.launch(
            self.kernels.depths,
            Launch::linear(n, BLOCK),
            &[
                Arg::buffer(&p.best),
                Arg::buffer(&p.top),
                Arg::buffer(&p.below),
                Arg::buffer(&p.above),
                Arg::buffer(&p.floor),
                Arg::buffer(&p.colours),
                Arg::buffer(&z),
                Arg::value(&planes),
                Arg::value(&least),
                Arg::buffer(&depth),
                Arg::buffer(&confidence),
                Arg::buffer(&picture),
                Arg::buffer(&edge),
                Arg::value(&n),
            ],
        )?;
        let mut maps = Maps {
            depth_um: vec![0.0; n as usize],
            confidence: vec![0.0; n as usize],
            picture: vec![0; 3 * n as usize],
            at_edge: 0,
        };
        depth.download(0, &mut maps.depth_um)?;
        confidence.download(0, &mut maps.confidence)?;
        picture.download(0, &mut maps.picture)?;
        let mut at_edge = [0u32];
        edge.download(0, &mut at_edge)?;
        maps.at_edge = at_edge[0] as usize;
        Ok(maps)
    }
}
