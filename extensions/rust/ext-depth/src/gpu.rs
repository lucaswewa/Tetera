//! `depth.map` on the GPU (P3.06b): `kernels/depth.cu`, built into the library by `build.rs`
//! when `nvcc` is there, loaded through the host's table, and launched a plane at a time.
//!
//! The kernels are the CPU's code's twins, step for step. The GPU holds the run's buffers:
//! the first pass's, 33 bytes a pixel, are asked for before the first frame is read, so that a
//! stack that won't fit is known at once; each pass's are freed as it ends.

use tetera_ext_sdk::{Arg, DeviceBuffer, Gpu, Kernel, Launch};

mod built {
    include!(concat!(env!("OUT_DIR"), "/kernels.rs"));
}

/// Whether the library was built with its kernels.
pub fn built() -> bool {
    built::DEPTH.is_some()
}

/// The bytes a pixel the first pass holds on the GPU: its colour, 3; its measure, the window's
/// sum across and the plane before's measure, 4 each; and its peak, 18.
pub const BYTES_A_PIXEL: usize = 33;

/// A block's threads.
const BLOCK: u32 = 256;

/// A block's threads, one a row, for the sum across.
const ROWS: u32 = 64;

/// The kernels.
#[derive(Debug, Clone, Copy)]
struct Kernels {
    modified_laplacian: Kernel,
    window_across: Kernel,
    window_down: Kernel,
    add_plane: Kernel,
    depths: Kernel,
    blend: Kernel,
    picture: Kernel,
}

impl Kernels {
    /// Loaded through `gpu`, from the library's fat binary.
    fn load(gpu: &Gpu<'_>) -> Result<Self, String> {
        let image = built::DEPTH.ok_or("it was built without its kernels: `nvcc` wasn't there")?;
        let module = gpu.module(image)?;
        let kernel = |name: &str| gpu.kernel(module, name);
        Ok(Self {
            modified_laplacian: kernel("modified_laplacian")?,
            window_across: kernel("window_across")?,
            window_down: kernel("window_down")?,
            add_plane: kernel("add_plane")?,
            depths: kernel("depths")?,
            blend: kernel("blend")?,
            picture: kernel("picture")?,
        })
    }
}

/// The first pass's buffers: a plane's colour, its measure, the window's sum across, the
/// plane before's measure, and each pixel's peak, as [`crate::depth::Peaks`] keeps it.
struct Finding<'g> {
    rgb: DeviceBuffer<'g>,
    measure: DeviceBuffer<'g>,
    across: DeviceBuffer<'g>,
    before: DeviceBuffer<'g>,
    peaks: Peaks<'g>,
}

/// Each pixel's peak: its plane, the measure there, either side of it, and the least.
struct Peaks<'g> {
    best: DeviceBuffer<'g>,
    top: DeviceBuffer<'g>,
    below: DeviceBuffer<'g>,
    above: DeviceBuffer<'g>,
    floor: DeviceBuffer<'g>,
}

/// The second pass's: a plane's colour, each pixel's plane, and the picture's sums.
struct Blending<'g> {
    rgb: DeviceBuffer<'g>,
    plane: DeviceBuffer<'g>,
    sums: DeviceBuffer<'g>,
}

/// Where a run is.
enum Pass<'g> {
    Finding(Finding<'g>),
    Blending(Blending<'g>),
    Done,
}

/// The two passes on the GPU, for frames of one size.
pub struct Engine<'g> {
    gpu: Gpu<'g>,
    kernels: Kernels,
    width: u32,
    height: u32,
    spacing: u32,
    radius: u32,
    /// The planes measured so far.
    planes: u32,
    pass: Pass<'g>,
}

impl<'g> Engine<'g> {
    /// On `gpu`, for frames of `width` × `height`, the measure's second differences `spacing`
    /// apart, over a window of `radius` pixels either side: its kernels loaded and the first
    /// pass's buffers granted, or why not.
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
        let granted = || -> Result<Finding<'g>, String> {
            let floats = |count: usize| gpu.alloc(4 * count);
            Ok(Finding {
                rgb: gpu.alloc(3 * n)?,
                measure: floats(n)?,
                across: floats(n)?,
                before: floats(n)?,
                peaks: Peaks {
                    best: gpu.alloc(2 * n)?,
                    top: floats(n)?,
                    below: floats(n)?,
                    above: floats(n)?,
                    floor: floats(n)?,
                },
            })
        };
        let finding = granted().map_err(|why| {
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
            pass: Pass::Finding(finding),
        })
    }

    /// The pixels in a frame.
    fn pixels(&self) -> u32 {
        self.width * self.height
    }

    /// Launches `kernel` with one thread a pixel.
    fn each_pixel(&self, kernel: Kernel, args: &[Arg<'_>]) -> Result<(), String> {
        self.gpu
            .launch(kernel, Launch::linear(self.pixels(), BLOCK), args)
    }

    /// Adds the next plane, `rgb` in 8-bit colour: its measure, and each pixel's peak.
    pub fn measure(&mut self, rgb: &[u8]) -> Result<(), String> {
        let Pass::Finding(f) = &mut self.pass else {
            return Err("a plane measured after the peaks were found".into());
        };
        f.rgb.upload(0, rgb)?;
        let (w, h, k, n) = (
            self.width,
            self.height,
            self.planes,
            self.width * self.height,
        );
        let (s, r) = (self.spacing, self.radius);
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
        let rows = [
            Arg::buffer(&f.measure),
            Arg::buffer(&f.across),
            size[0],
            size[1],
            Arg::value(&r),
        ];
        gpu.launch(k_.window_across, Launch::linear(h, ROWS), &rows)?;
        let columns = [
            Arg::buffer(&f.across),
            Arg::buffer(&f.measure),
            size[0],
            size[1],
            Arg::value(&r),
        ];
        gpu.launch(k_.window_down, launch, &columns)?;
        let before = if k == 0 { &f.measure } else { &f.before };
        let p = &f.peaks;
        gpu.launch(
            k_.add_plane,
            launch,
            &[
                Arg::buffer(&f.measure),
                Arg::buffer(before),
                Arg::buffer(&p.best),
                Arg::buffer(&p.top),
                Arg::buffer(&p.below),
                Arg::buffer(&p.above),
                Arg::buffer(&p.floor),
                Arg::value(&n),
                Arg::value(&k),
            ],
        )?;
        // This plane's measure is the next's plane before.
        std::mem::swap(&mut f.measure, &mut f.before);
        self.planes += 1;
        Ok(())
    }

    /// Each pixel's depth along the planes' z, `z`, µm, and its confidence, a depth below
    /// `least` marked; and how many peak at the first or last plane. The first pass's buffers
    /// are freed, and the second's granted.
    pub fn depths(&mut self, z: &[f64], least: f64) -> Result<(Vec<f32>, Vec<f32>, usize), String> {
        let Pass::Finding(Finding { peaks: p, .. }) = std::mem::replace(&mut self.pass, Pass::Done)
        else {
            return Err("the depths found twice".into());
        };
        let (n, planes) = (self.pixels(), self.planes);
        let gpu = &self.gpu;
        let z = gpu.upload(z)?;
        let floats = || gpu.alloc(4 * n as usize);
        let (depth, confidence, plane) = (floats()?, floats()?, floats()?);
        let edge = gpu.alloc(4)?;
        self.each_pixel(
            self.kernels.depths,
            &[
                Arg::buffer(&p.best),
                Arg::buffer(&p.top),
                Arg::buffer(&p.below),
                Arg::buffer(&p.above),
                Arg::buffer(&p.floor),
                Arg::buffer(&z),
                Arg::value(&planes),
                Arg::value(&least),
                Arg::buffer(&depth),
                Arg::buffer(&confidence),
                Arg::buffer(&plane),
                Arg::buffer(&edge),
                Arg::value(&n),
            ],
        )?;
        let mut depth_um = vec![0.0f32; n as usize];
        depth.download(0, &mut depth_um)?;
        let mut sure = vec![0.0f32; n as usize];
        confidence.download(0, &mut sure)?;
        let mut at_edge = [0u32];
        edge.download(0, &mut at_edge)?;
        drop((p, depth, confidence));
        self.pass = Pass::Blending(Blending {
            rgb: gpu.alloc(3 * n as usize)?,
            plane,
            sums: gpu.alloc(12 * n as usize)?,
        });
        Ok((depth_um, sure, at_edge[0] as usize))
    }

    /// Adds plane `k`, `rgb` in 8-bit colour, into the picture all in focus.
    pub fn blend(&mut self, k: usize, rgb: &[u8]) -> Result<(), String> {
        let Pass::Blending(b) = &mut self.pass else {
            return Err("a plane blended before the depths were found".into());
        };
        b.rgb.upload(0, rgb)?;
        let (n, k) = (self.width * self.height, k as u32);
        self.gpu.launch(
            self.kernels.blend,
            Launch::linear(n, BLOCK),
            &[
                Arg::buffer(&b.rgb),
                Arg::buffer(&b.plane),
                Arg::buffer(&b.sums),
                Arg::value(&n),
                Arg::value(&k),
            ],
        )
    }

    /// The picture all in focus, in 8-bit colour; the GPU's buffers freed.
    pub fn picture(&mut self) -> Result<Vec<u8>, String> {
        let Pass::Blending(Blending { sums, .. }) = std::mem::replace(&mut self.pass, Pass::Done)
        else {
            return Err("the picture made before its planes were blended".into());
        };
        let samples = 3 * self.pixels();
        let out = self.gpu.alloc(samples as usize)?;
        self.gpu.launch(
            self.kernels.picture,
            Launch::linear(samples, BLOCK),
            &[Arg::buffer(&sums), Arg::buffer(&out), Arg::value(&samples)],
        )?;
        let mut picture = vec![0u8; samples as usize];
        out.download(0, &mut picture)?;
        Ok(picture)
    }
}
