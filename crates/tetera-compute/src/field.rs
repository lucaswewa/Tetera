//! The field's kernels (P1.12a, ADR-0016): `kernels/field.cu`, the GPU twin of `tetera-sim`'s
//! `optics`. A depth group's tiles resampled into the sensor's pixels, blurred and summed with
//! the other groups, then lit.

/// Where the sensor looks: its middle on the slide, its pixel there, its angle and its size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SensorView {
    /// Where its middle looks, µm.
    pub centre: (f64, f64),
    /// A sensor pixel on the slide, µm.
    pub pixel: f64,
    /// Its rows against the stage's x axis, radians.
    pub angle: f64,
    /// Its width, pixels.
    pub width: u32,
    /// Its height, pixels.
    pub height: u32,
    /// The stage's velocity during the frame, µm a second.
    pub velocity: (f64, f64),
    /// Each row's exposure, s.
    pub exposure: f64,
    /// The rolling shutter's line time, s.
    pub line_time: f64,
    /// Samples a pixel averages along its path, 1 or more.
    pub samples: u32,
}

/// Where each sensor pixel's path starts on a grid, in the grid's pixels, as the kernel takes
/// it: pixel (col, row) at `x.0 + col · x.1 + row · x.2` across and the same of `y` down,
/// less half a pixel, as bilinear sampling takes it; and the step between its samples.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridMap {
    /// Across: the first pixel's place, then a column's step and a row's.
    pub x: (f64, f64, f64),
    /// Down.
    pub y: (f64, f64, f64),
    /// From one of a pixel's samples to the next, grid pixels.
    pub step: (f32, f32),
}

impl SensorView {
    /// The map from its pixels to `grid`'s: the view's place and angle, the rolling shutter's
    /// delay from row to row, and the motion during each row's exposure.
    pub fn grid_map(&self, grid: &TileGrid) -> GridMap {
        let inv = 1.0 / grid.pixel;
        let (sin, cos) = self.angle.sin_cos();
        let u0 = (0.5 - f64::from(self.width) / 2.0) * self.pixel;
        let v0 = (0.5 - f64::from(self.height) / 2.0) * self.pixel;
        let per_sample = self.exposure * inv / f64::from(self.samples.max(1));
        GridMap {
            x: (
                (self.centre.0 + u0 * cos - v0 * sin) * inv - grid.first.0 as f64 - 0.5,
                self.pixel * cos * inv,
                (-self.pixel * sin + self.velocity.0 * self.line_time) * inv,
            ),
            y: (
                (self.centre.1 + u0 * sin + v0 * cos) * inv - grid.first.1 as f64 - 0.5,
                self.pixel * sin * inv,
                (self.pixel * cos + self.velocity.1 * self.line_time) * inv,
            ),
            step: (
                (self.velocity.0 * per_sample) as f32,
                (self.velocity.1 * per_sample) as f32,
            ),
        }
    }
}

/// The grid of level pixels a field resamples from, and the tiles that hold it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TileGrid {
    /// The grid's first level pixel, each way.
    pub first: (i64, i64),
    /// How many level pixels, each way.
    pub size: (u32, u32),
    /// A level pixel, µm.
    pub pixel: f64,
    /// The first tile's column and row.
    pub tile: (i32, i32),
    /// How many tiles each way.
    pub tiles: (u32, u32),
}

/// The light as the kernel takes it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FieldLight {
    /// Through bare glass at the middle, photoelectrons a ms.
    pub intensity: f32,
    /// The field's unevenness.
    pub unevenness: f32,
    /// The vignetting.
    pub vignetting: f32,
    /// Red's, green's and blue's weights, by the light's colour temperature.
    pub warmth: [f32; 3],
}

/// The section's surface (P3.05a), as the heights kernel takes it: `tetera-sim`'s `Surface`
/// in µm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceTerms {
    /// Its slope in x and in y, µm a µm.
    pub tilt: (f64, f64),
    /// The point it tilts about, µm.
    pub pivot: (f64, f64),
    /// The bow's height, µm.
    pub bow: f64,
    /// The bow's width, its Gaussian's σ, µm.
    pub bow_width: f64,
    /// The bow's centre, µm.
    pub bow_centre: (f64, f64),
    /// The bow's Gaussian at the pivot, 0 to 1.
    pub at_pivot: f64,
}

/// A level's share of each pixel, as a weighted blur takes it (P3.05a): its height, the
/// levels a µm, and whether it is the lowest or the highest, whose weights are held at 1
/// beyond them.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LevelWeight {
    /// The level's height, µm.
    pub level: f32,
    /// One over the step between levels, µm.
    pub inv_step: f32,
    /// Whether it is the lowest.
    pub lowest: bool,
    /// Whether it is the highest.
    pub highest: bool,
}

/// Where a flat calibration target is, and how the sensor looks at it, as the kernel takes it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TargetView {
    /// Its kind: 0 the micrometer, 1 the colour chart, 2 the checkerboard.
    pub kind: i32,
    /// Where the sensor's middle looks, µm.
    pub centre: (f64, f64),
    /// A sensor pixel at the sample, µm.
    pub pixel: f64,
    /// The cosine and sine of the sensor's rows' angle to the stage's x axis.
    pub rotation: (f64, f64),
    /// The target's centre on the slide, µm.
    pub target: (f64, f64),
    /// The blur, a Gaussian's σ, µm.
    pub sigma: f32,
    /// The chart's patches, red, green and blue, 24 of them.
    pub chart: [[f32; 3]; 24],
}

#[cfg(feature = "cuda")]
pub use device::FieldPlanes;

#[cfg(feature = "cuda")]
mod device {
    use super::{FieldLight, LevelWeight, SensorView, SurfaceTerms, TargetView, TileGrid};
    use crate::kernels::{FIELD, TARGET};
    use crate::{CudaBackend, DeviceBuffer};
    use cudarc::driver::{DevicePtr, LaunchConfig, PushKernelArg};
    use tetera_core::{Error, Result};

    fn launch_failed(what: &str, e: cudarc::driver::DriverError) -> Error {
        Error::hardware(format!("the {what} kernel wouldn't launch: {e:?}"))
    }

    /// The most shared memory a blur's block takes before it reads global memory instead: 48
    /// KiB, the most a block may have without asking for more.
    const SHARED_LIMIT: u32 = 49_152;

    fn per_pixel(width: u32, height: u32) -> LaunchConfig {
        LaunchConfig {
            grid_dim: (width.div_ceil(16), height.div_ceil(16), 1),
            block_dim: (16, 16, 1),
            shared_mem_bytes: 0,
        }
    }

    /// The planes a field is made in, each the sensor's size, kept from frame to frame so no
    /// frame allocates: in red, green and blue, the share of the light a group lets through,
    /// its blur along rows, and the groups' optical density summed; each pixel's height on the
    /// section's surface; and the light, three to a pixel.
    #[derive(Debug)]
    pub struct FieldPlanes {
        /// The sensor's width, pixels.
        pub width: u32,
        /// Its height.
        pub height: u32,
        pub(crate) light: [DeviceBuffer<f32>; 3],
        pub(crate) rows: [DeviceBuffer<f32>; 3],
        /// The groups' optical density in red, green and blue, summed.
        pub sum: [DeviceBuffer<f32>; 3],
        /// Each pixel's height on the section's surface, µm, for a weighted blur (P3.05a).
        pub(crate) heights: DeviceBuffer<f32>,
        /// The field: irradiance in red, green and blue, three to a pixel.
        pub rgb: DeviceBuffer<f32>,
    }

    impl FieldPlanes {
        /// Whether each plane is the sensor's size, as the kernels take it.
        fn check(&self) -> Result<()> {
            let n = self.width as usize * self.height as usize;
            let planes = self
                .light
                .iter()
                .chain(&self.rows)
                .chain(&self.sum)
                .chain([&self.heights]);
            if planes.into_iter().any(|p| p.len() != n) || self.rgb.len() != 3 * n {
                return Err(Error::internal(format!(
                    "field planes not {} × {}",
                    self.width, self.height
                )));
            }
            Ok(())
        }
    }

    impl CudaBackend {
        /// Planes for a `width` × `height` sensor.
        pub fn field_planes(&self, width: u32, height: u32) -> Result<FieldPlanes> {
            let n = width as usize * height as usize;
            Ok(FieldPlanes {
                width,
                height,
                light: [self.zeros(n)?, self.zeros(n)?, self.zeros(n)?],
                rows: [self.zeros(n)?, self.zeros(n)?, self.zeros(n)?],
                sum: [self.zeros(n)?, self.zeros(n)?, self.zeros(n)?],
                heights: self.zeros(n)?,
                rgb: self.zeros(3 * n)?,
            })
        }

        /// Each sensor pixel's share of the light for one depth group in red, green and blue,
        /// by Beer–Lambert from its stains, bilinear from `tiles`, the grid's tiles row by row,
        /// each 256 × 256 pixels of two halves, into `planes`.
        pub fn field_resample(
            &self,
            tiles: &[&DeviceBuffer<u16>],
            grid: &TileGrid,
            view: &SensorView,
            planes: &mut FieldPlanes,
        ) -> Result<()> {
            planes.check()?;
            let expected = grid.tiles.0 as usize * grid.tiles.1 as usize;
            if tiles.len() != expected
                || view.samples == 0
                || !(0..256).contains(&(grid.first.0 - i64::from(grid.tile.0) * 256))
                || !(0..256).contains(&(grid.first.1 - i64::from(grid.tile.1) * 256))
                || tiles.iter().any(|t| t.len() != 256 * 256 * 2)
                || (view.width, view.height) != (planes.width, planes.height)
            {
                return Err(Error::invalid_argument(format!(
                    "{} tiles for a grid of {expected}, each 256 × 256 pairs, for a {} × {} view on {} × {} planes",
                    tiles.len(),
                    view.width,
                    view.height,
                    planes.width,
                    planes.height
                )));
            }
            let stream = self.stream();
            let pointers: Vec<_> = tiles.iter().map(|t| t.slice().device_ptr(stream)).collect();
            let table = self.upload(&pointers.iter().map(|(p, _)| *p).collect::<Vec<u64>>())?;
            let function = self.module(&FIELD)?.function("field_resample")?;
            let (columns, gw, gh) = (grid.tiles.0 as i32, grid.size.0 as i32, grid.size.1 as i32);
            let (width, height) = (view.width as i32, view.height as i32);
            let samples = view.samples as i32;
            // The grid's first pixel within its first tile.
            let off_x = (grid.first.0 - i64::from(grid.tile.0) * 256) as i32;
            let off_y = (grid.first.1 - i64::from(grid.tile.1) * 256) as i32;
            let map = view.grid_map(grid);
            let mut launch = stream.launch_builder(&function);
            let [r, g, b] = &mut planes.light;
            launch
                .arg(r.slice_mut())
                .arg(g.slice_mut())
                .arg(b.slice_mut())
                .arg(table.slice())
                .arg(&columns)
                .arg(&off_x)
                .arg(&off_y)
                .arg(&gw)
                .arg(&gh)
                .arg(&map.x.0)
                .arg(&map.x.1)
                .arg(&map.x.2)
                .arg(&map.y.0)
                .arg(&map.y.1)
                .arg(&map.y.2)
                .arg(&map.step.0)
                .arg(&map.step.1)
                .arg(&width)
                .arg(&height)
                .arg(&samples);
            // SAFETY: `field_resample` takes (float* out_r, float* out_g, float* out_b, const
            // unsigned long long* tiles, int columns, int off_x, int off_y, int gw, int gh,
            // double ax, double bx, double cx, double ay, double by, double cy, float step_x,
            // float step_y, int width, int height, int samples), matched here in order and
            // type. `texel` clamps each level pixel into the grid's gw × gh; off_x and off_y
            // are within 0..256, as the grid's first tile holds its first pixel.
            // Thread (col, row) < (width, height) writes out_r, out_g and out_b at
            // row · width + col, inside the planes, which are width · height (checked above). It reads level
            // pixels held within the grid's gw × gh, which the grid's tiles cover (checked
            // above: one 256 × 256 tile of pairs for each of its columns × rows), through
            // `table`, whose pointers are live: `tiles` borrows each buffer, and its guard in
            // `pointers` lives past the launch.
            unsafe { launch.launch(per_pixel(view.width, view.height)) }
                .map_err(|e| launch_failed("field_resample", e))?;
            drop(pointers);
            Ok(())
        }

        /// Each pixel's height in `planes` on `surface`, where it looks at the middle of its
        /// row's exposure as `view` says: for a weighted blur (P3.05a).
        pub fn field_heights(
            &self,
            planes: &mut FieldPlanes,
            view: &SensorView,
            surface: &SurfaceTerms,
        ) -> Result<()> {
            planes.check()?;
            if (view.width, view.height) != (planes.width, planes.height) {
                return Err(Error::invalid_argument(format!(
                    "a {} × {} view on {} × {} planes",
                    view.width, view.height, planes.width, planes.height
                )));
            }
            let function = self.module(&FIELD)?.function("field_heights")?;
            let (w, h) = (planes.width as i32, planes.height as i32);
            let (sin, cos) = view.angle.sin_cos();
            // The frame's centre from the pivot and from the bow's centre, in double; every
            // term then in float, as the kernel takes them.
            let terms = [
                view.pixel,
                sin,
                cos,
                view.velocity.0,
                view.velocity.1,
                view.line_time,
                view.exposure,
                view.centre.0 - surface.pivot.0,
                view.centre.1 - surface.pivot.1,
                view.centre.0 - surface.bow_centre.0,
                view.centre.1 - surface.bow_centre.1,
                surface.tilt.0,
                surface.tilt.1,
                surface.bow,
                surface.bow_width,
                surface.at_pivot,
            ]
            .map(|v| v as f32);
            let mut launch = self.stream().launch_builder(&function);
            launch.arg(planes.heights.slice_mut()).arg(&w).arg(&h);
            for term in &terms {
                launch.arg(term);
            }
            // SAFETY: `field_heights` takes (float* out, int width, int height, then 16
            // floats: the pixel, the angle's sine and cosine, the velocity's x and y, the line
            // time, the exposure, the frame's centre from the pivot in x and y and from the
            // bow's centre in x and y, the tilt's x and y, the bow, its width, and its share
            // at the pivot), matched here in order and type. Thread (col, row) < (width,
            // height) writes its own value at row · width + col, inside the height plane of
            // width · height, as `field_planes` made it (checked above).
            unsafe { launch.launch(per_pixel(planes.width, planes.height)) }
                .map_err(|e| launch_failed("field_heights", e))?;
            Ok(())
        }

        /// The group's light in `planes` blurred by `weights` along rows, then columns, in each
        /// colour, and its optical density put into the groups' sum: the `first` group's
        /// replaces it, each later one adds.
        pub fn field_blur(
            &self,
            planes: &mut FieldPlanes,
            weights: &[f32],
            first: bool,
        ) -> Result<()> {
            self.blur(planes, weights, first, None)
        }

        /// The same, each pixel's density weighed first by `level`'s share at its height, from
        /// the heights `field_heights` put in `planes` (P3.05a).
        pub fn field_blur_weighted(
            &self,
            planes: &mut FieldPlanes,
            weights: &[f32],
            first: bool,
            level: &LevelWeight,
        ) -> Result<()> {
            self.blur(planes, weights, first, Some(level))
        }

        fn blur(
            &self,
            planes: &mut FieldPlanes,
            weights: &[f32],
            first: bool,
            level: Option<&LevelWeight>,
        ) -> Result<()> {
            if weights.len() % 2 != 1 {
                return Err(Error::invalid_argument(format!(
                    "{} weights; a blur takes an odd number",
                    weights.len()
                )));
            }
            planes.check()?;
            let table = self.upload(weights)?;
            let radius = (weights.len() / 2) as i32;
            let (w, h) = (planes.width as i32, planes.height as i32);
            let module = self.module(&FIELD)?;
            // Shared memory for a halo that fits; the global kernels for one that doesn't.
            let row_bytes = 3 * (256 + 2 * radius as u32) * 4;
            let col_bytes = 3 * 32 * (8 + 2 * radius as u32) * 4;
            let (rows_name, rows_config) = if row_bytes <= SHARED_LIMIT {
                (
                    "field_blur_rows_shared",
                    LaunchConfig {
                        grid_dim: (planes.width.div_ceil(256), planes.height, 1),
                        block_dim: (256, 1, 1),
                        shared_mem_bytes: row_bytes,
                    },
                )
            } else {
                ("field_blur_rows", per_pixel(planes.width, planes.height))
            };
            let (cols_name, cols_config) = if col_bytes <= SHARED_LIMIT {
                (
                    "field_blur_cols_shared",
                    LaunchConfig {
                        grid_dim: (planes.width.div_ceil(32), planes.height.div_ceil(8), 1),
                        block_dim: (32, 8, 1),
                        shared_mem_bytes: col_bytes,
                    },
                )
            } else {
                ("field_blur_cols", per_pixel(planes.width, planes.height))
            };
            let rows = module.function(rows_name)?;
            let [out_r, out_g, out_b] = &mut planes.rows;
            let [in_r, in_g, in_b] = &planes.light;
            let mut launch = self.stream().launch_builder(&rows);
            launch
                .arg(out_r.slice_mut())
                .arg(out_g.slice_mut())
                .arg(out_b.slice_mut())
                .arg(in_r.slice())
                .arg(in_g.slice())
                .arg(in_b.slice())
                .arg(&w)
                .arg(&h)
                .arg(table.slice())
                .arg(&radius);
            // SAFETY: both row kernels take (float* out_r, float* out_g, float* out_b, const
            // float* in_r, const float* in_g, const float* in_b, int width, int height, const
            // float* weights, int radius), matched here in order and type. Every plane is
            // width · height, made so by `field_planes`; a thread reads its row at columns held
            // within 0..width and writes its own value, for col < width and row < height;
            // `weights` holds 2 · radius + 1. The shared kernel's block of 256 reads
            // 3 · (256 + 2 · radius) floats into the shared memory it is given, `row_bytes`.
            unsafe { launch.launch(rows_config) }.map_err(|e| launch_failed(rows_name, e))?;
            let cols = module.function(cols_name)?;
            let add = i32::from(!first);
            let weighted = i32::from(level.is_some());
            let at = level.copied().unwrap_or(LevelWeight {
                level: 0.0,
                inv_step: 0.0,
                lowest: true,
                highest: true,
            });
            let (lowest, highest) = (i32::from(at.lowest), i32::from(at.highest));
            let [sum_r, sum_g, sum_b] = &mut planes.sum;
            let [rows_r, rows_g, rows_b] = &planes.rows;
            let mut launch = self.stream().launch_builder(&cols);
            launch
                .arg(sum_r.slice_mut())
                .arg(sum_g.slice_mut())
                .arg(sum_b.slice_mut())
                .arg(rows_r.slice())
                .arg(rows_g.slice())
                .arg(rows_b.slice())
                .arg(&w)
                .arg(&h)
                .arg(table.slice())
                .arg(&radius)
                .arg(&add)
                .arg(planes.heights.slice())
                .arg(&weighted)
                .arg(&at.level)
                .arg(&at.inv_step)
                .arg(&lowest)
                .arg(&highest);
            // SAFETY: both column kernels take the same arguments, the sums in place of the
            // rows' outputs, then int accumulate, writing or adding into the sums, then (const
            // float* heights, int weighted, float level, float inv_step, int lowest, int
            // highest); the same bounds hold, along columns, and a thread reads its own pixel's
            // height, inside the height plane of width · height, as `field_planes` made it. The
            // shared kernel's block of 32 × 8 reads 3 · 32 · (8 + 2 · radius) floats,
            // `col_bytes`.
            unsafe { launch.launch(cols_config) }.map_err(|e| launch_failed(cols_name, e))?;
            Ok(())
        }

        /// The groups' sums in `planes` cleared: no optical density, as with no slide on the
        /// stage.
        pub fn field_clear(&self, planes: &mut FieldPlanes) -> Result<()> {
            planes.check()?;
            let stream = self.stream();
            for plane in &mut planes.sum {
                stream
                    .memset_zeros(plane.slice_mut())
                    .map_err(|e| Error::hardware(format!("a field's sums won't clear: {e:?}")))?;
            }
            Ok(())
        }

        /// The groups' summed optical density in `planes` lit, into its `rgb`.
        pub fn field_light(&self, planes: &mut FieldPlanes, light: &FieldLight) -> Result<()> {
            planes.check()?;
            let function = self.module(&FIELD)?.function("field_light")?;
            let (w, h) = (planes.width as i32, planes.height as i32);
            let mut launch = self.stream().launch_builder(&function);
            launch
                .arg(planes.rgb.slice_mut())
                .arg(planes.sum[0].slice())
                .arg(planes.sum[1].slice())
                .arg(planes.sum[2].slice())
                .arg(&w)
                .arg(&h)
                .arg(&light.intensity)
                .arg(&light.unevenness)
                .arg(&light.vignetting)
                .arg(&light.warmth[0])
                .arg(&light.warmth[1])
                .arg(&light.warmth[2]);
            // SAFETY: `field_light` takes (float* rgb, const float* sum_r, const float* sum_g,
            // const float* sum_b, int width, int height, float intensity, float unevenness,
            // float vignetting, float wr, float wg, float wb), matched here in order and type.
            // Thread (col, row) reads its value of the sums, width · height, and writes three at
            // 3 · (row · width + col), inside `rgb` of 3 · width · height, as `field_planes`
            // made them.
            unsafe { launch.launch(per_pixel(planes.width, planes.height)) }
                .map_err(|e| launch_failed("field_light", e))?;
            Ok(())
        }

        /// A flat calibration target, `view` says which and where, lit into `planes`' `rgb`:
        /// the twin of `tetera-sim`'s `target_field`.
        pub fn field_target(
            &self,
            planes: &mut FieldPlanes,
            view: &TargetView,
            light: &FieldLight,
        ) -> Result<()> {
            planes.check()?;
            if !(view.sigma.is_finite() && view.sigma > 0.0) {
                return Err(Error::invalid_argument(format!(
                    "a target blurred by {} µm: a blur above 0",
                    view.sigma
                )));
            }
            let chart: Vec<f32> = view.chart.iter().flatten().copied().collect();
            let chart = self.upload(&chart)?;
            let function = self.module(&TARGET)?.function("target_light")?;
            let (w, h) = (planes.width as i32, planes.height as i32);
            let mut launch = self.stream().launch_builder(&function);
            launch
                .arg(planes.rgb.slice_mut())
                .arg(&w)
                .arg(&h)
                .arg(&view.centre.0)
                .arg(&view.centre.1)
                .arg(&view.pixel)
                .arg(&view.rotation.0)
                .arg(&view.rotation.1)
                .arg(&view.kind)
                .arg(&view.target.0)
                .arg(&view.target.1)
                .arg(&view.sigma)
                .arg(chart.slice())
                .arg(&light.intensity)
                .arg(&light.unevenness)
                .arg(&light.vignetting)
                .arg(&light.warmth[0])
                .arg(&light.warmth[1])
                .arg(&light.warmth[2]);
            // SAFETY: `target_light` takes (float* rgb, int width, int height, double cx,
            // double cy, double pixel, double cosa, double sina, int kind, double tx, double ty,
            // float sigma, const float* chart, float intensity, float unevenness,
            // float vignetting, float wr, float wg, float wb), matched here in order and type.
            // Thread (col, row) writes three values at 3 · (row · width + col), inside `rgb` of
            // 3 · width · height as `field_planes` made it, and reads at most 3 · 23 + 2 of
            // `chart`, 72 values.
            unsafe { launch.launch(per_pixel(planes.width, planes.height)) }
                .map_err(|e| launch_failed("target_light", e))?;
            Ok(())
        }
    }
}

#[cfg(test)]
#[cfg(feature = "cuda")]
mod tests {
    use super::*;
    use crate::half;

    /// A tile whose haematoxylin is its column / 256 and eosin its row / 256.
    fn ramp(gpu: &crate::CudaBackend) -> crate::DeviceBuffer<u16> {
        let mut host = Vec::with_capacity(256 * 256 * 2);
        for row in 0..256 {
            for col in 0..256 {
                host.push(half::from_f32(col as f32 / 256.0));
                host.push(half::from_f32(row as f32 / 256.0));
            }
        }
        gpu.upload(&host).unwrap()
    }

    /// The share of the light in red, green and blue through `h` and `e`, by Beer–Lambert.
    fn light_of(h: f32, e: f32) -> [f32; 3] {
        let (hv, ev) = ([0.650f32, 0.704, 0.286], [0.072f32, 0.990, 0.105]);
        std::array::from_fn(|c| 10f32.powf(-(h * hv[c] + e * ev[c])))
    }

    /// The light `planes` holds at pixel `k`, in red, green and blue.
    fn light_at(gpu: &crate::CudaBackend, planes: &FieldPlanes, k: usize) -> [f32; 3] {
        std::array::from_fn(|c| gpu.download(&planes.light[c]).unwrap()[k])
    }

    fn near(a: [f32; 3], b: [f32; 3]) -> bool {
        a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6)
    }

    fn one_tile() -> TileGrid {
        TileGrid {
            first: (0, 0),
            size: (256, 256),
            pixel: 1.0,
            tile: (0, 0),
            tiles: (1, 1),
        }
    }

    fn view(centre: (f64, f64), angle: f64) -> SensorView {
        SensorView {
            centre,
            pixel: 1.0,
            angle,
            width: 8,
            height: 4,
            velocity: (0.0, 0.0),
            exposure: 0.0,
            line_time: 0.0,
            samples: 1,
        }
    }

    #[test]
    fn a_grid_may_start_anywhere_in_its_first_tile() {
        let gpu = crate::cuda_or_skip!();
        let (tile, zeros) = (ramp(&gpu), gpu.zeros::<u16>(256 * 256 * 2).unwrap());
        let mut planes = gpu.field_planes(8, 4).unwrap();
        // Four tiles from (-1, -1), the ramp the last, at (0, 0); the grid from (-56, -30).
        let grid = TileGrid {
            first: (-56, -30),
            size: (200, 200),
            pixel: 1.0,
            tile: (-1, -1),
            tiles: (2, 2),
        };
        gpu.field_resample(
            &[&zeros, &zeros, &zeros, &tile],
            &grid,
            &view((128.0, 128.0), 0.0),
            &mut planes,
        )
        .unwrap();
        for k in 0..32 {
            let (col, row) = ((k % 8) as f32, (k / 8) as f32);
            let expected = light_of((124.0 + col) / 256.0, (126.0 + row) / 256.0);
            assert!(near(light_at(&gpu, &planes, k), expected), "{k}");
        }
    }

    #[test]
    fn a_field_resamples_its_tiles_bilinearly_held_at_their_edge() {
        let gpu = crate::cuda_or_skip!();
        let tile = ramp(&gpu);
        let mut planes = gpu.field_planes(8, 4).unwrap();
        // The view's pixels fall on the tile's pixels' middles: column 124 + col, row 126 + row.
        gpu.field_resample(
            &[&tile],
            &one_tile(),
            &view((128.0, 128.0), 0.0),
            &mut planes,
        )
        .unwrap();
        for k in 0..32 {
            let (col, row) = ((k % 8) as f32, (k / 8) as f32);
            let expected = light_of((124.0 + col) / 256.0, (126.0 + row) / 256.0);
            assert!(near(light_at(&gpu, &planes, k), expected), "{k}");
        }
        // A quarter pixel along: a quarter of the way to the next.
        gpu.field_resample(
            &[&tile],
            &one_tile(),
            &view((128.25, 128.0), 0.0),
            &mut planes,
        )
        .unwrap();
        assert!(near(
            light_at(&gpu, &planes, 0),
            light_of(124.25 / 256.0, 126.0 / 256.0)
        ));
        // Turned a quarter: the sensor's rows run along the tile's columns.
        gpu.field_resample(
            &[&tile],
            &one_tile(),
            &view((128.0, 128.0), std::f64::consts::FRAC_PI_2),
            &mut planes,
        )
        .unwrap();
        // The same haematoxylin, and an eosin 1 / 256 more: each colour dimmed by its share.
        let (first, second) = (light_at(&gpu, &planes, 0), light_at(&gpu, &planes, 1));
        let eosin = [0.072f32, 0.990, 0.105];
        for c in 0..3 {
            let dimmed = 10f32.powf(-eosin[c] / 256.0);
            assert!(
                (second[c] / first[c] - dimmed).abs() < 1e-5,
                "{c}: {first:?} {second:?}"
            );
        }
        // Beyond the grid, held at its edge.
        gpu.field_resample(
            &[&tile],
            &one_tile(),
            &view((-50.0, 400.0), 0.0),
            &mut planes,
        )
        .unwrap();
        assert!(near(
            light_at(&gpu, &planes, 0),
            light_of(0.0, 255.0 / 256.0)
        ));
    }

    #[test]
    fn a_field_refuses_tiles_and_planes_that_dont_fit() {
        let gpu = crate::cuda_or_skip!();
        let tile = ramp(&gpu);
        let short = gpu.zeros::<u16>(256).unwrap();
        let mut planes = gpu.field_planes(8, 4).unwrap();
        let two = TileGrid {
            tiles: (2, 1),
            ..one_tile()
        };
        for (tiles, grid, v) in [
            (vec![&tile], two, view((128.0, 128.0), 0.0)),
            (vec![&short], one_tile(), view((128.0, 128.0), 0.0)),
            (
                vec![&tile],
                one_tile(),
                SensorView {
                    width: 9,
                    ..view((128.0, 128.0), 0.0)
                },
            ),
            (
                vec![&tile],
                one_tile(),
                SensorView {
                    height: 3,
                    ..view((128.0, 128.0), 0.0)
                },
            ),
            (
                vec![&tile],
                one_tile(),
                SensorView {
                    samples: 0,
                    ..view((128.0, 128.0), 0.0)
                },
            ),
            // A grid whose first pixel isn't in its first tile, either way.
            (
                vec![&tile],
                TileGrid {
                    first: (one_tile().first.0 + 256, one_tile().first.1),
                    ..one_tile()
                },
                view((128.0, 128.0), 0.0),
            ),
            (
                vec![&tile],
                TileGrid {
                    first: (one_tile().first.0, one_tile().first.1 - 1),
                    ..one_tile()
                },
                view((128.0, 128.0), 0.0),
            ),
        ] {
            assert!(
                gpu.field_resample(&tiles, &grid, &v, &mut planes).is_err(),
                "{grid:?} {v:?}"
            );
        }
        assert!(
            gpu.field_blur(&mut planes, &[0.5, 0.5], true).is_err(),
            "an even blur"
        );
        assert!(gpu.field_blur(&mut planes, &[], true).is_err());
        // Planes of the wrong size are refused before any kernel runs.
        for broken in 0..3 {
            let mut planes = gpu.field_planes(8, 4).unwrap();
            match broken {
                0 => planes.light[0] = gpu.zeros(31).unwrap(),
                1 => planes.sum[1] = gpu.zeros(33).unwrap(),
                _ => planes.rgb = gpu.zeros(95).unwrap(),
            }
            assert!(
                gpu.field_resample(
                    &[&tile],
                    &one_tile(),
                    &view((128.0, 128.0), 0.0),
                    &mut planes
                )
                .is_err()
            );
            assert!(gpu.field_blur(&mut planes, &[1.0], true).is_err());
            let light = FieldLight {
                intensity: 1.0,
                unevenness: 0.0,
                vignetting: 0.0,
                warmth: [1.0; 3],
            };
            assert!(gpu.field_light(&mut planes, &light).is_err(), "{broken}");
        }
    }

    /// `plane` (`w` × `h`) blurred by `weights` along rows then columns, held at its edges.
    fn host_blur(plane: &[f32], w: usize, h: usize, weights: &[f32]) -> Vec<f32> {
        let r = (weights.len() / 2) as i64;
        let pass = |src: &[f32], rows: bool| -> Vec<f32> {
            (0..w * h)
                .map(|k| {
                    let (row, col) = ((k / w) as i64, (k % w) as i64);
                    let mut s = 0.0f32;
                    for (i, weight) in weights.iter().enumerate() {
                        let d = i as i64 - r;
                        let (c, rr) = if rows {
                            ((col + d).clamp(0, w as i64 - 1), row)
                        } else {
                            (col, (row + d).clamp(0, h as i64 - 1))
                        };
                        s += weight * src[(rr * w as i64 + c) as usize];
                    }
                    s
                })
                .collect()
        };
        pass(&pass(plane, true), false)
    }

    #[test]
    fn a_blur_in_shared_memory_or_not_is_the_same_and_adds_up() {
        let gpu = crate::cuda_or_skip!();
        let (w, h) = (300usize, 40usize);
        // Each colour its own light, from 0.05 to 1: the density of its blur goes into the sum.
        let inputs: [Vec<f32>; 3] = std::array::from_fn(|c| {
            (0..w * h)
                .map(|k| 0.05 + 0.95 * ((k * (37 + 4 * c)) % 101) as f32 / 101.0)
                .collect()
        });
        for radius in [1usize, 60, 61, 2_000] {
            // Rows and columns in shared memory, rows only, then neither: the three colours' row
            // of 256 and its halo fit to a radius of 1,920, their 32 × 8 to 60.
            let weights: Vec<f32> = (0..=2 * radius)
                .map(|i| 1.0 / (1.0 + (i as f32 - radius as f32).abs()))
                .collect();
            let total: f32 = weights.iter().sum();
            let weights: Vec<f32> = weights.iter().map(|x| x / total).collect();
            let mut planes = gpu.field_planes(w as u32, h as u32).unwrap();
            for (plane, input) in planes.light.iter_mut().zip(&inputs) {
                *plane = gpu.upload(input).unwrap();
            }
            gpu.field_blur(&mut planes, &weights, true).unwrap();
            for (c, (sum, input)) in planes.sum.iter().zip(&inputs).enumerate() {
                let once = gpu.download(sum).unwrap();
                let expected: Vec<f32> = host_blur(input, w, h, &weights)
                    .iter()
                    .map(|v| -v.log10())
                    .collect();
                assert_eq!((once.len(), expected.len()), (w * h, w * h));
                let worst = once
                    .iter()
                    .zip(&expected)
                    .map(|(a, b)| (a - b).abs())
                    .fold(0.0, f32::max);
                assert!(worst < 1e-5, "radius {radius}, colour {c}: {worst}");
            }
            let once: Vec<Vec<f32>> = planes
                .sum
                .iter()
                .map(|p| gpu.download(p).unwrap())
                .collect();
            gpu.field_blur(&mut planes, &weights, false).unwrap();
            for (c, (sum, once)) in planes.sum.iter().zip(&once).enumerate() {
                let twice = gpu.download(sum).unwrap();
                assert!(
                    twice
                        .iter()
                        .zip(once)
                        .all(|(a, b)| (a - 2.0 * b).abs() < 1e-5),
                    "added, radius {radius}, colour {c}"
                );
            }
        }
    }

    #[test]
    fn a_field_is_lit_through_its_optical_density_and_its_light() {
        let gpu = crate::cuda_or_skip!();
        let (w, h) = (4u32, 2u32);
        let mut planes = gpu.field_planes(w, h).unwrap();
        let stains: Vec<f32> = (0..8).map(|k| k as f32 * 0.1).collect();
        let (hv, ev) = ([0.650f32, 0.704, 0.286], [0.072f32, 0.990, 0.105]);
        let od = |k: usize, c: usize| stains[k] * hv[c] + 0.5 * stains[k] * ev[c];
        for (c, plane) in planes.sum.iter_mut().enumerate() {
            *plane = gpu
                .upload(&(0..8).map(|k| od(k, c)).collect::<Vec<_>>())
                .unwrap();
        }
        let light = FieldLight {
            intensity: 1_000.0,
            unevenness: 0.1,
            vignetting: 0.2,
            warmth: [1.4, 1.0, 0.6],
        };
        gpu.field_light(&mut planes, &light).unwrap();
        let rgb = gpu.download(&planes.rgb).unwrap();
        for k in 0..8 {
            let (col, row) = ((k % 4) as f32, (k / 4) as f32);
            let u = (col + 0.5) / 4.0 * 2.0 - 1.0;
            let v = (row + 0.5) / 2.0 * 2.0 - 1.0;
            let lit = 1_000.0
                * (1.0 + 0.1 * (0.6 * u - 0.3 * v + 0.1 * u * v))
                * (1.0 - 0.2 * (u * u + v * v) / 2.0);
            for c in 0..3 {
                let expected = lit * light.warmth[c] * 10f32.powf(-od(k, c));
                assert!(
                    (rgb[3 * k + c] - expected).abs() < 1e-3 * expected,
                    "{k} {c}: {} against {expected}",
                    rgb[3 * k + c]
                );
            }
        }
    }

    #[test]
    fn a_target_beyond_the_field_leaves_its_light_and_its_blur_is_checked() {
        let gpu = crate::cuda_or_skip!();
        let mut planes = gpu.field_planes(4, 2).unwrap();
        let light = FieldLight {
            intensity: 1_000.0,
            unevenness: 0.0,
            vignetting: 0.0,
            warmth: [1.0; 3],
        };
        let view = |sigma: f32| TargetView {
            kind: 0,
            centre: (0.0, 0.0),
            pixel: 1.0,
            rotation: (1.0, 0.0),
            target: (5_000.0, 5_000.0),
            sigma,
            chart: [[0.5; 3]; 24],
        };
        gpu.field_target(&mut planes, &view(0.5), &light).unwrap();
        let rgb = gpu.download(&planes.rgb).unwrap();
        assert!(rgb.iter().all(|v| (v - 1_000.0).abs() < 1e-3), "{rgb:?}");
        for sigma in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            assert!(
                gpu.field_target(&mut planes, &view(sigma), &light).is_err(),
                "{sigma}"
            );
        }
    }
}
