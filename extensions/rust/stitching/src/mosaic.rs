//! The mosaic (P3.02e): tiles, once placed, blended into one picture a band of rows at a time,
//! each band from only the tiles over it.
//!
//! Each tile is resampled to its place, between its four nearest pixels, and each mosaic pixel
//! is the mean of the tiles over it, each weighted by its distance to its own edge: so a tile
//! fades out toward its edges, and seams don't show (feathering; Szeliski, 2006).

use crate::{Picture, Window};
use rayon::prelude::*;
use std::ops::Range;

/// A tile's colour: 8-bit red, green and blue, interleaved, row by row.
#[derive(Debug, Clone, PartialEq)]
pub struct Colour {
    width: usize,
    height: usize,
    samples: Vec<u8>,
}

impl Colour {
    /// A `width` × `height` picture of `samples`. An error if it has no pixels, or `samples`
    /// doesn't hold three for each.
    pub fn new(width: usize, height: usize, samples: Vec<u8>) -> Result<Self, String> {
        let pixels = width.checked_mul(height).filter(|n| *n > 0);
        if pixels.and_then(|n| n.checked_mul(3)) != Some(samples.len()) {
            return Err(format!(
                "a colour picture of {width} × {height} needs 3 samples a pixel, not {} in all",
                samples.len()
            ));
        }
        Ok(Self {
            width,
            height,
            samples,
        })
    }

    /// Its width and height.
    pub fn size(&self) -> [usize; 2] {
        [self.width, self.height]
    }

    /// How much memory it takes, in bytes.
    pub fn bytes(&self) -> usize {
        self.samples.len()
    }

    /// The grey of `window`, for matching: green twice, red and blue once, over four.
    pub fn grey(&self, window: Window) -> Picture {
        let ([x, y], [w, h]) = (window.at, window.size);
        let values = (y..y + h)
            .flat_map(|row| {
                let start = (row * self.width + x) * 3;
                self.samples[start..start + w * 3]
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|p| (f32::from(p[0]) + 2.0 * f32::from(p[1]) + f32::from(p[2])) / 4.0)
            })
            .collect();
        Picture {
            width: w,
            height: h,
            values,
        }
    }

    /// Its colour at (`x`, `y`): sample `c` of the pixel.
    fn at(&self, x: usize, y: usize, c: usize) -> f32 {
        f32::from(self.samples[(y * self.width + x) * 3 + c])
    }
}

/// The mosaic's pixels along an axis that a tile `n` pixels long, its first at `at`, covers
/// whole, before `end`: from its first whole pixel to its last. Both from `at`'s floor, as
/// [`Band::add`] reads the tile, since `at` a hair under a whole pixel plus `n − 1` may round
/// up to the next, one pixel past the tile (P3.09b′).
fn reach(at: f64, n: usize, end: u32) -> Range<u32> {
    let whole = at.floor();
    let first = whole + if at > whole { 1.0 } else { 0.0 };
    let from = first.max(0.0) as u32;
    let to = (whole + n as f64).clamp(0.0, f64::from(end)) as u32;
    from..to.max(from)
}

/// Where each tile lies in the mosaic.
#[derive(Debug, Clone, PartialEq)]
pub struct Layout {
    /// The mosaic's width and height.
    pub size: [u32; 2],
    /// Each tile's top-left pixel, in the mosaic: none to the left of 0 or above it.
    pub places: Vec<[f64; 2]>,
    /// A tile's width and height.
    pub tile: [usize; 2],
}

impl Layout {
    /// Tiles of `tile` pixels, their top-left pixels at `places`, as the solve found them:
    /// moved by whole pixels so that the mosaic starts at (0, 0), and as large as it must be to
    /// hold every pixel of every tile. An error without tiles, or if one is nowhere.
    pub fn new(places: &[[f64; 2]], tile: [usize; 2]) -> Result<Self, String> {
        if places.is_empty() || tile.contains(&0) {
            return Err(format!("{} tiles of {tile:?}: no mosaic", places.len()));
        }
        if places.iter().flatten().any(|v| !v.is_finite()) {
            return Err("a tile placed nowhere".into());
        }
        let least = [0, 1].map(|k| {
            places
                .iter()
                .map(|p| p[k])
                .fold(f64::INFINITY, f64::min)
                .floor()
        });
        let places: Vec<[f64; 2]> = places
            .iter()
            .map(|p| [p[0] - least[0], p[1] - least[1]])
            .collect();
        // A tile's last pixel is `tile − 1` past its first whole one: from the place's floor, as
        // a place a hair under a whole pixel plus `tile − 1` may round up to the next.
        let size = [0, 1].map(|k| {
            let last = places
                .iter()
                .map(|p| p[k].floor() + (tile[k] - 1) as f64)
                .fold(0.0, f64::max);
            last as u32 + 1
        });
        Ok(Self { size, places, tile })
    }

    /// The mosaic's rows tile `i` reaches: from the first its pixels cover whole to the last.
    pub fn rows(&self, i: usize) -> Range<u32> {
        reach(self.places[i][1], self.tile[1], u32::MAX)
    }

    /// The tiles over `rows` of the mosaic: those that reach any of them, in order.
    pub fn over(&self, rows: &Range<u32>) -> Vec<usize> {
        (0..self.places.len())
            .filter(|&i| {
                let reaches = self.rows(i);
                reaches.start < rows.end && rows.start < reaches.end
            })
            .collect()
    }
}

/// How much a tile's pixel counts in a blend, at `u` across and `v` down in a tile of `size`:
/// its distance to the tile's nearest edge, from 0.5 at an edge pixel to half the shorter side
/// in the middle.
pub fn weight(u: f64, v: f64, size: [usize; 2]) -> f32 {
    let [w, h] = size.map(|n| n as f64);
    (u + 0.5)
        .min(w - 0.5 - u)
        .min(v + 0.5)
        .min(h - 0.5 - v)
        .max(0.0) as f32
}

/// A band of the mosaic, being blended: for each pixel, the weighted sums of its red, green
/// and blue, and of the weights.
#[derive(Debug, Clone)]
pub struct Band {
    rows: Range<u32>,
    width: u32,
    sums: Vec<[f32; 4]>,
}

impl Band {
    /// Rows `rows` of a mosaic `width` wide, nothing added.
    pub fn new(rows: Range<u32>, width: u32) -> Self {
        let pixels = rows.len() * width as usize;
        Self {
            rows,
            width,
            sums: vec![[0.0; 4]; pixels],
        }
    }

    /// Its rows.
    pub fn rows(&self) -> Range<u32> {
        self.rows.clone()
    }

    /// Adds `tile`, its top-left pixel at `at`: each of the band's pixels it reaches gets the
    /// tile's colour there, between its four nearest pixels, weighted by [`weight`].
    pub fn add(&mut self, tile: &Colour, at: [f64; 2]) {
        let [w, h] = tile.size();
        // Mosaic pixel x is the tile's x − at: between its pixels x − ix − 1 and x − ix.
        let (ix, iy) = (at[0].floor(), at[1].floor());
        let (fx, fy) = ((at[0] - ix) as f32, (at[1] - iy) as f32);
        let columns = reach(at[0], w, self.width);
        let rows = reach(at[1], h, u32::MAX);
        let top = self.rows.start;
        let width = self.width as usize;
        self.sums
            .par_chunks_mut(width)
            .enumerate()
            .for_each(|(r, sums)| {
                let y = top + r as u32;
                if !rows.contains(&y) {
                    return;
                }
                // The two rows around it, and how much each counts.
                let below = (f64::from(y) - iy) as usize;
                let ((y0, a0), (y1, a1)) = if fy > 0.0 {
                    ((below - 1, fy), (below, 1.0 - fy))
                } else {
                    ((below, 1.0), (below, 0.0))
                };
                let v = f64::from(y) - at[1];
                for x in columns.clone() {
                    let right = (f64::from(x) - ix) as usize;
                    let ((x0, b0), (x1, b1)) = if fx > 0.0 {
                        ((right - 1, fx), (right, 1.0 - fx))
                    } else {
                        ((right, 1.0), (right, 0.0))
                    };
                    let weight = weight(f64::from(x) - at[0], v, [w, h]);
                    let sum = &mut sums[x as usize];
                    for (c, s) in sum.iter_mut().take(3).enumerate() {
                        let top = tile.at(x0, y0, c) * b0 + tile.at(x1, y0, c) * b1;
                        let bottom = tile.at(x0, y1, c) * b0 + tile.at(x1, y1, c) * b1;
                        *s += weight * (top * a0 + bottom * a1);
                    }
                    sum[3] += weight;
                }
            });
    }

    /// Its pixels, 8-bit red, green and blue, row by row, from column `columns.start` to the
    /// last before `columns.end`: each the weighted mean of the tiles over it; black where
    /// there are none.
    pub fn pixels(&self, columns: Range<u32>) -> Vec<u8> {
        let width = self.width as usize;
        let (from, to) = (columns.start as usize, columns.end as usize);
        self.sums
            .chunks_exact(width)
            .flat_map(|row| &row[from..to])
            .flat_map(|[r, g, b, w]| {
                [r, g, b].map(|c| {
                    if *w > 0.0 {
                        (c / w).round().clamp(0.0, 255.0) as u8
                    } else {
                        0
                    }
                })
            })
            .collect()
    }
}
