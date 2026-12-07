//! A pyramid written by regions (P3.02d): what has been written of its largest level, and its
//! smaller levels made from it when it is finished.
//!
//! Neither holds the picture. What was written is kept track of a chunk at a time: a chunk is
//! either wholly written, or the rectangles written of it are kept until it is. The levels are
//! made a chunk at a time, each from the four chunks it halves.

use super::kinds::{CHUNK, SampleType};
use crate::dataset::zarr;
use std::collections::HashMap;
use tetera_core::Result;
use zarrs::array::{Array, ArraySubset, FromArrayBytes, IntoArrayBytes};
use zarrs::filesystem::FilesystemStore;

/// What has been written of a picture.
#[derive(Debug)]
pub(super) struct Written {
    size: [u32; 2],
    /// Chunks across.
    across: usize,
    /// Each chunk, row by row: whether it is wholly written.
    whole: Vec<bool>,
    /// Of each chunk written in part: the rectangles written, left, top, right and bottom, in its
    /// own pixels.
    parts: HashMap<usize, Vec<[u32; 4]>>,
}

impl Written {
    /// Of a picture of `size` pixels, none written.
    pub(super) fn new(size: [u32; 2]) -> Self {
        let [across, down] = size.map(|side| side.div_ceil(CHUNK) as usize);
        Self {
            size,
            across,
            whole: vec![false; across * down],
            parts: HashMap::new(),
        }
    }

    /// Chunk `[cx, cy]`'s top left, and its width and height.
    fn chunk(&self, cx: u32, cy: u32) -> ([u32; 2], [u32; 2]) {
        let [left, top] = [cx * CHUNK, cy * CHUNK];
        let [w, h] = self.size;
        ([left, top], [CHUNK.min(w - left), CHUNK.min(h - top)])
    }

    /// Notes that `size` pixels at `at` were written, inside the picture.
    pub(super) fn add(&mut self, at: [u32; 2], size: [u32; 2]) {
        let [x0, y0] = at;
        let [x1, y1] = [x0 + size[0], y0 + size[1]];
        for cy in y0 / CHUNK..=(y1 - 1) / CHUNK {
            for cx in x0 / CHUNK..=(x1 - 1) / CHUNK {
                let k = cy as usize * self.across + cx as usize;
                if self.whole[k] {
                    continue;
                }
                let ([left, top], [w, h]) = self.chunk(cx, cy);
                let rect = [
                    x0.max(left) - left,
                    y0.max(top) - top,
                    x1.min(left + w) - left,
                    y1.min(top + h) - top,
                ];
                if rect == [0, 0, w, h] {
                    self.whole[k] = true;
                    self.parts.remove(&k);
                } else {
                    self.parts.entry(k).or_default().push(rect);
                }
            }
        }
    }

    /// The first pixel never written, chunk by chunk, if there is one.
    pub(super) fn missing(&self) -> Option<[u32; 2]> {
        let gaps = self.whole.iter().enumerate().filter(|(_, whole)| !**whole);
        for (k, _) in gaps {
            let (cx, cy) = ((k % self.across) as u32, (k / self.across) as u32);
            let ([left, top], [w, h]) = self.chunk(cx, cy);
            let at = |x: u32, y: u32| (y * w + x) as usize;
            let mut seen = vec![false; at(0, h)];
            for &[a, b, c, d] in self.parts.get(&k).into_iter().flatten() {
                for y in b..d {
                    seen[at(a, y)..at(c, y)].fill(true);
                }
            }
            if let Some(i) = seen.iter().position(|seen| !seen) {
                let i = i as u32;
                return Some([left + i % w, top + i / w]);
            }
        }
        None
    }
}

/// A sample that can be averaged.
pub(super) trait Mean: Copy {
    fn value(self) -> f64;
    /// The mean of `n` samples that add up to `sum`, rounded to the nearest for a whole number.
    fn of(sum: f64, n: u32) -> Self;
}

impl Mean for u8 {
    fn value(self) -> f64 {
        f64::from(self)
    }
    fn of(sum: f64, n: u32) -> Self {
        (sum / f64::from(n)).round() as Self
    }
}

impl Mean for u16 {
    fn value(self) -> f64 {
        f64::from(self)
    }
    fn of(sum: f64, n: u32) -> Self {
        (sum / f64::from(n)).round() as Self
    }
}

impl Mean for f32 {
    fn value(self) -> f64 {
        f64::from(self)
    }
    fn of(sum: f64, n: u32) -> Self {
        (sum / f64::from(n)) as Self
    }
}

/// Makes each level of `arrays` after the first from the one before, the levels' sizes
/// `levels`: each pixel the mean of the two by two that it halves, or of fewer at an odd edge.
pub(super) fn halve(
    arrays: &[Array<FilesystemStore>],
    levels: &[[u32; 2]],
    channels: u8,
    sample: SampleType,
) -> Result<()> {
    match sample {
        SampleType::U8 => halve_as::<u8>(arrays, levels, channels),
        SampleType::U16 => halve_as::<u16>(arrays, levels, channels),
        SampleType::F32 => halve_as::<f32>(arrays, levels, channels),
    }
}

fn halve_as<T: Mean>(
    arrays: &[Array<FilesystemStore>],
    levels: &[[u32; 2]],
    channels: u8,
) -> Result<()>
where
    Vec<T>: FromArrayBytes + IntoArrayBytes<'static>,
{
    let c = u64::from(channels);
    for (k, pair) in levels.windows(2).enumerate() {
        let ([from_w, from_h], [w, h]) = (pair[0], pair[1]);
        for y0 in (0..h).step_by(CHUNK as usize) {
            for x0 in (0..w).step_by(CHUNK as usize) {
                let [x1, y1] = [(x0 + CHUNK).min(w), (y0 + CHUNK).min(h)];
                let [fx0, fy0, fx1, fy1] =
                    [2 * x0, 2 * y0, (2 * x1).min(from_w), (2 * y1).min(from_h)];
                let ranges = |[a, b, c0, d]: [u32; 4]| {
                    let (a, b, c0, d) = (u64::from(a), u64::from(b), u64::from(c0), u64::from(d));
                    ArraySubset::new_with_ranges(&[0..c, b..d, a..c0])
                };
                let from: Vec<T> = arrays[k]
                    .retrieve_array_subset(&ranges([fx0, fy0, fx1, fy1]))
                    .map_err(zarr)?;
                let [fw, fh] = [(fx1 - fx0) as usize, (fy1 - fy0) as usize];
                // Each chunk's source is twice its size, but at the level's odd edge: so its
                // own size is its source's, halved and rounded up.
                let to: Vec<T> = from
                    .chunks_exact(fw * fh)
                    .flat_map(|plane| halve_plane(plane, fw, fh))
                    .collect();
                arrays[k + 1]
                    .store_array_subset(&ranges([x0, y0, x1, y1]), to)
                    .map_err(zarr)?;
            }
        }
    }
    Ok(())
}

/// A plane `width` by `height`, halved: each pixel the mean of the two by two that it halves, or
/// of fewer at an odd edge. Its sides are halved, rounded up.
pub(super) fn halve_plane<T: Mean>(plane: &[T], width: usize, height: usize) -> Vec<T> {
    halve_planes(&[plane], width, height)
}

/// Planes `width` by `height`, one above the other, halved into one (P3.07a): each pixel the mean
/// of the two by two that it halves in each plane, or of fewer at an odd edge. Its sides are
/// halved, rounded up.
pub(super) fn halve_planes<T: Mean>(planes: &[&[T]], width: usize, height: usize) -> Vec<T> {
    let [w, h] = [width.div_ceil(2), height.div_ceil(2)];
    let mut to = Vec::with_capacity(w * h);
    for y in 0..h {
        let rows = if 2 * y + 1 < height { 2 } else { 1 };
        for x in 0..w {
            let columns = if 2 * x + 1 < width { 2 } else { 1 };
            let mut sum = 0.0;
            for plane in planes {
                for dy in 0..rows {
                    let row = &plane[(2 * y + dy) * width..];
                    for dx in 0..columns {
                        sum += row[2 * x + dx].value();
                    }
                }
            }
            to.push(T::of(sum, (rows * columns * planes.len()) as u32));
        }
    }
    to
}
