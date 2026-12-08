//! Tetera's stitching (P3.02c, P3.02c′, P3.02e): how far apart each pair of neighbouring tiles
//! in a scan truly is, from how their overlaps match; from that, where each tile lies; and the
//! tiles blended into one picture, by the workflow `stitch.mosaic`.
//!
//! A scan takes tiles on a grid, and the stage says where each was taken. It is off by a few
//! µm each time. Where two tiles overlap, they show the same piece of the slide, and matching
//! the two gives the pair's true shift. [`pairs`] finds the neighbours, and [`shift`] measures
//! one pair: by phase correlation (Kuglin and Hines, 1975), to a fraction of a pixel, and how
//! sure that is (Takita et al., 2003). [`solve`] puts the shifts together, to place every tile,
//! and leaves out a wrong one; [`place`] does both.
//!
//! Everything is in pixels, on the mosaic's axes: the caller turns the stage's µm into pixels
//! with the camera's geometry, which also takes out the camera's angle. So two tiles differ
//! only by a shift. [`synthetic`] makes tiles to try it on.
//!
//! [`mosaic`] blends tiles, once placed, into a picture a band at a time. The workflow
//! [`Mosaic`] reads a scan's tiles, places them, and writes the picture as a pyramid, by
//! regions.
//!
//! It is a library that first-party extensions link (P3.09b, ADR-0034): `ext-stitch` is its
//! workflow as an extension, `org.tetera.stitch`, and a workflow that stitches within its own
//! run, as the histo scan does, calls [`Mosaic::run_with`]. Only the public SDK is used (R10).

mod correlate;
mod fft;
pub mod mosaic;
mod solve;
pub mod synthetic;
mod workflow;

pub use solve::{Fate, Placed, Tie, solve};
pub use workflow::{Mosaic, Params, Progress};

use correlate::correlate;

/// Tiles overlapping by less than this many pixels on a side have no shift.
pub const SMALLEST: usize = 16;
/// How many times the second overlap is moved back by the shift found, and correlated again.
const ROUNDS: usize = 2;

/// A grey picture: one number for each pixel, row by row.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    width: usize,
    height: usize,
    values: Vec<f32>,
}

impl Picture {
    /// A `width` × `height` picture of `values`, row by row. An error if it has no pixels, or
    /// `values` doesn't hold one for each.
    pub fn new(width: usize, height: usize, values: Vec<f32>) -> Result<Self, String> {
        if width == 0 || height == 0 {
            return Err(format!("a picture of {width} × {height} has no pixels"));
        }
        if width.checked_mul(height) != Some(values.len()) {
            return Err(format!(
                "a picture of {width} × {height} needs {} values, not {}",
                width.saturating_mul(height),
                values.len()
            ));
        }
        Ok(Self {
            width,
            height,
            values,
        })
    }

    /// How many pixels across.
    pub fn width(&self) -> usize {
        self.width
    }

    /// How many pixels down.
    pub fn height(&self) -> usize {
        self.height
    }

    /// Its values, row by row.
    pub fn values(&self) -> &[f32] {
        &self.values
    }

    /// The value at `x` across and `y` down.
    pub fn at(&self, x: usize, y: usize) -> f32 {
        self.values[y * self.width + x]
    }

    /// The `size` piece of it whose top-left pixel is at `at`. It must lie inside.
    pub(crate) fn cut(&self, at: [usize; 2], size: [usize; 2]) -> Picture {
        let values = (at[1]..at[1] + size[1])
            .flat_map(|y| {
                let row = y * self.width + at[0];
                self.values[row..row + size[0]].iter().copied()
            })
            .collect();
        Picture {
            width: size[0],
            height: size[1],
            values,
        }
    }

    /// It moved by `by`, which may be a fraction of a pixel: the value at `u` becomes the one
    /// at `u + by`, interpolated between the four pixels around it. Past the edges, the edge
    /// pixels are repeated.
    fn moved(&self, by: [f64; 2]) -> Picture {
        // For each place along an axis: the pixel before it, the one after, and how far between.
        let along = |n: usize, by: f64| -> Vec<(usize, usize, f32)> {
            (0..n)
                .map(|k| {
                    let v = (k as f64 + by).clamp(0.0, (n - 1) as f64);
                    let before = v.floor() as usize;
                    (before, (before + 1).min(n - 1), (v - before as f64) as f32)
                })
                .collect()
        };
        let (across, down) = (along(self.width, by[0]), along(self.height, by[1]));
        let values = down
            .iter()
            .flat_map(|&(y0, y1, fy)| {
                across.iter().map(move |&(x0, x1, fx)| {
                    let top = self.at(x0, y0) * (1.0 - fx) + self.at(x1, y0) * fx;
                    let bottom = self.at(x0, y1) * (1.0 - fx) + self.at(x1, y1) * fx;
                    top * (1.0 - fy) + bottom * fy
                })
            })
            .collect();
        Picture {
            width: self.width,
            height: self.height,
            values,
        }
    }

    /// It made smaller by `by` along each axis: each block of `by[0]` × `by[1]` pixels becomes
    /// its mean. Pixels left over at the right and the bottom are dropped.
    fn binned(&self, by: [usize; 2]) -> Picture {
        if by == [1, 1] {
            return self.clone();
        }
        let (width, height) = (self.width / by[0], self.height / by[1]);
        let n = (by[0] * by[1]) as f32;
        let values = (0..height)
            .flat_map(|y| {
                (0..width).map(move |x| {
                    let block = (0..by[1]).flat_map(|j| {
                        (0..by[0]).map(move |i| self.at(x * by[0] + i, y * by[1] + j))
                    });
                    block.sum::<f32>() / n
                })
            })
            .collect();
        Picture {
            width,
            height,
            values,
        }
    }
}

/// A tile of a scan: its picture, and where the stage says its top-left pixel lies, in pixels
/// on the mosaic's axes.
#[derive(Debug, Clone, PartialEq)]
pub struct Tile {
    /// What the camera took.
    pub picture: Picture,
    /// Where the stage says its top-left pixel lies: x across, y down.
    pub expected: [f64; 2],
}

impl Tile {
    /// Where the stage says it lies, and its size.
    pub fn frame(&self) -> Frame {
        Frame {
            expected: self.expected,
            size: [self.picture.width(), self.picture.height()],
        }
    }
}

/// Where the stage says a tile lies, and its size, in pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    /// Where the stage says its top-left pixel lies: x across, y down.
    pub expected: [f64; 2],
    /// Its width and height.
    pub size: [usize; 2],
}

/// How each pair's shift is found.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Options {
    /// How far off the stage can be, in pixels, along each axis: the shift is looked for only
    /// this far from the stage's.
    pub radius: f64,
    /// The least confidence a shift is kept with, from 0 to 1.
    pub confidence: f64,
    /// The longest side, in pixels, an overlap is first searched at; a longer one is binned.
    pub longest: usize,
    /// In the solve, a pair that misses by more than this many pixels has its weight cut, by
    /// this over its miss (Huber, 1964).
    pub huber: f64,
    /// How many times the solve cuts the weights and solves again.
    pub huber_rounds: usize,
    /// While a pair misses by more than this many pixels, the one that misses most is dropped
    /// and the solve starts again.
    pub drop_over: f64,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            radius: 64.0,
            confidence: 0.25,
            longest: 1024,
            huber: 0.5,
            huber_rounds: 5,
            drop_over: 1.5,
        }
    }
}

/// Two neighbouring tiles, by their places in the scan's list: `first` before `second`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Pair {
    /// The first tile's place.
    pub first: usize,
    /// The second tile's place.
    pub second: usize,
}

/// A pair's shift, as measured.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shift {
    /// Where the second tile lies from the first, in pixels: its position minus the first's.
    pub shift: [f64; 2],
    /// How sure the shift is, from 0 to 1: how much of the two overlaps' detail agrees on
    /// it. It is the height of phase correlation's peak, where 1 is all of it, and glass gives
    /// about 0 (Takita et al., 2003).
    pub confidence: f64,
    /// Whether the confidence is enough to trust the shift.
    pub kept: bool,
}

/// The pairs of tiles in `frames` that are neighbours: their frames overlap, and along one
/// axis by at least half of the smaller tile. So tiles that touch only at a corner aren't.
pub fn pairs(frames: &[Frame]) -> Vec<Pair> {
    let mut pairs = Vec::new();
    for (first, a) in frames.iter().enumerate() {
        for (second, b) in frames.iter().enumerate().skip(first + 1) {
            let along = |k: usize| {
                let (from, to) = (a.expected[k], a.expected[k] + a.size[k] as f64);
                let (bfrom, bto) = (b.expected[k], b.expected[k] + b.size[k] as f64);
                let overlap = to.min(bto) - from.max(bfrom);
                let side = a.size[k].min(b.size[k]) as f64;
                (overlap > 0.0, overlap >= side / 2.0)
            };
            let ((x, x_side), (y, y_side)) = (along(0), along(1));
            if x && y && (x_side || y_side) {
                pairs.push(Pair { first, second });
            }
        }
    }
    pairs
}

/// The shift of `second` from `first`, and how sure it is. `None` if they overlap by less
/// than [`SMALLEST`] pixels on a side, or show nothing at all.
///
/// 1. The overlap the stage expects is correlated, binned to at most `options.longest` pixels
///    a side, and searched within the radius.
/// 2. The overlap is cut again where that says, and correlated at full size, searched within
///    the first search's pixel.
/// 3. The second overlap is moved back by the shift found, and correlated again, for what is
///    left. Twice. The last peak's height is the confidence.
pub fn shift(first: &Tile, second: &Tile, options: &Options) -> Option<Shift> {
    let longest = options.longest.max(SMALLEST);
    let stage = [0, 1].map(|k| second.expected[k] - first.expected[k]);
    // 1. Where the stage expects, binned.
    let by = stage.map(|s| s.round() as i64);
    let (a, b) = overlaps(first, second, by)?;
    let bin = [a.width(), a.height()].map(|n| n.div_ceil(longest));
    let radius = bin.map(|f| options.radius / f as f64);
    let (found, _) = correlate(&a.binned(bin), &b.binned(bin), radius)?;
    // 2. Where that says, at full size.
    let by = [0, 1].map(|k| (by[k] as f64 - found[k] * bin[k] as f64).round() as i64);
    let (a, b) = overlaps(first, second, by)?;
    let (mut found, mut confidence) = correlate(&a, &b, bin.map(|f| f as f64))?;
    // 3. What is left.
    for _ in 0..ROUNDS {
        let (left, height) = correlate(&a, &b.moved(found), [1.0, 1.0])?;
        found = [0, 1].map(|k| found[k] + left[k]);
        confidence = height;
    }
    Some(Shift {
        shift: [0, 1].map(|k| by[k] as f64 - found[k]),
        confidence,
        kept: confidence >= options.confidence,
    })
}

/// Where each of `tiles` lies: each pair's shift, then the solve.
pub fn place(tiles: &[Tile], options: &Options) -> Placed {
    let frames: Vec<Frame> = tiles.iter().map(Tile::frame).collect();
    solve(&frames, &shifts(tiles, options), options)
}

/// Each pair of `tiles`' neighbours, and its shift: `None` where none could be measured.
pub fn shifts(tiles: &[Tile], options: &Options) -> Vec<(Pair, Option<Shift>)> {
    let frames: Vec<Frame> = tiles.iter().map(Tile::frame).collect();
    pairs(&frames)
        .into_iter()
        .map(|pair| {
            (
                pair,
                shift(&tiles[pair.first], &tiles[pair.second], options),
            )
        })
        .collect()
}

/// A piece of a tile: its top-left pixel, and its size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Window {
    /// Its top-left pixel: x across, y down.
    pub at: [usize; 2],
    /// Its width and height.
    pub size: [usize; 2],
}

/// The pieces of a pair's two tiles that [`shift`] looks at, each in its own tile: the overlap
/// the stage expects, and around it as far as the search can reach. Each tile cut to its
/// window, its expected place moved by the window's corner, gives the same shift, less the
/// difference of the corners. So a workflow needn't hold whole tiles.
pub fn windows(first: &Frame, second: &Frame, options: &Options) -> [Window; 2] {
    let by = [0, 1].map(|k| (second.expected[k] - first.expected[k]).round() as i64);
    let longest = options.longest.max(SMALLEST);
    let mut windows = [Window {
        at: [0; 2],
        size: [0; 2],
    }; 2];
    for (k, by) in by.into_iter().enumerate() {
        let (a, b) = (first.size[k] as i64, second.size[k] as i64);
        // The first search's bins reach a bin past the radius; the next, a bin either way;
        // the last rounds, a pixel each.
        let bin = first.size[k].max(second.size[k]).div_ceil(longest) as i64;
        let reach = options.radius.ceil() as i64 + 2 * bin + ROUNDS as i64 + 1;
        // The first's pixel v is the second's v − by.
        for (w, size, from, to) in [
            (0, a, by - reach, by + b + reach),
            (1, b, -by - reach, a - by + reach),
        ] {
            let from = from.clamp(0, size);
            windows[w].at[k] = from as usize;
            windows[w].size[k] = (to.clamp(from, size) - from) as usize;
        }
    }
    windows
}

/// The pieces of `first` and `second` that show the same part of the slide, if `second` lies
/// `by` whole pixels from `first`: `first`'s pixel `v` is `second`'s `v − by`. `None` if they
/// overlap by less than [`SMALLEST`] pixels on a side.
fn overlaps(first: &Tile, second: &Tile, by: [i64; 2]) -> Option<(Picture, Picture)> {
    let (a, b) = (&first.picture, &second.picture);
    let along = |first: usize, second: usize, by: i64| {
        let from = by.max(0);
        let to = (first as i64).min(by.saturating_add(second as i64));
        (to - from >= SMALLEST as i64).then_some((from as usize, (to - from) as usize))
    };
    let (x, width) = along(a.width(), b.width(), by[0])?;
    let (y, height) = along(a.height(), b.height(), by[1])?;
    let size = [width, height];
    let theirs = [(x as i64 - by[0]) as usize, (y as i64 - by[1]) as usize];
    Some((a.cut([x, y], size), b.cut(theirs, size)))
}

#[cfg(test)]
mod tests;
