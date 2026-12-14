//! Deep Zoom's levels against a pyramid's (P3.03a, ADR-0032).
//!
//! - **Deep Zoom's levels** run from 0, a single pixel, to the largest, the picture's own size.
//!   Each is the next one halved, rounded up: level `n` of a picture `W` wide is
//!   `⌈W / 2^(top − n)⌉` wide, `top` being `⌈log₂ max(W, H)⌉`.
//! - **A level the pyramid has,** of just that size, is read from it. One written by regions has
//!   all of them down to a tile's size (P3.02d), as the store halves the same way.
//! - **A level it lacks,** those below its coarsest, or between levels that don't halve, is made
//!   from the next larger by averaging, as the store makes its levels.
//! - **Blocks:** a level is read and made a block of 512 pixels at a time, the store's chunk, so
//!   a tile of 256 reads one chunk. A block made is the four of the next larger level that it
//!   halves, each halved; as their sides are even but at the picture's edge, that is the level
//!   halved whole.
//! - **Blocks are kept** in memory, those read and those made ([`Blocks`], P3.03a′): a level
//!   made below the coarsest is made once.

use super::cache::Blocks;
use super::look::Look;
use super::source::Source;
use std::sync::Arc;
use tetera_core::{Error, Result};
use tetera_imaging::Image;
use tetera_store::artifact::kinds::{CHUNK, TILE};
use tetera_store::{Pixels, Region};

/// Deep Zoom's levels of a pyramid, and those it has.
#[derive(Debug, Clone, PartialEq)]
pub struct Levels {
    /// The largest level's width and height.
    size: [u32; 2],
    /// The largest level's number.
    top: u32,
    /// For each of Deep Zoom's levels, from 0: the pyramid's level of its size, if it has one.
    kept: Vec<Option<usize>>,
}

/// Where a tile is: a block, and the tile's place and size in it.
#[derive(Debug, Clone)]
pub struct Cut {
    /// The block.
    pub block: Arc<Region>,
    /// The tile's top left in it.
    pub at: [u32; 2],
    /// The tile's width and height.
    pub size: [u32; 2],
}

impl Levels {
    /// Those of a pyramid whose levels are `levels`, the largest first.
    pub fn new(levels: &[[u32; 2]]) -> Result<Self> {
        let size = *levels
            .first()
            .ok_or_else(|| Error::internal("a pyramid without a level"))?;
        let top = size[0].max(size[1]).next_power_of_two().trailing_zeros();
        let mut found = Self {
            size,
            top,
            kept: vec![None; top as usize + 1],
        };
        for level in 0..=top {
            let at = found.size(level);
            found.kept[level as usize] = levels.iter().position(|l| *l == at);
        }
        Ok(found)
    }

    /// The largest level's number.
    pub fn top(&self) -> u32 {
        self.top
    }

    /// Level `level`'s width and height, pixels.
    pub fn size(&self, level: u32) -> [u32; 2] {
        let k = self.top - level;
        self.size.map(|side| side.div_ceil(1 << k))
    }

    /// Level `level`'s tiles, across and down.
    pub fn tiles(&self, level: u32) -> [u32; 2] {
        self.size(level).map(|side| side.div_ceil(TILE))
    }

    /// Whether tile `[col, row]` of level `level` is one.
    pub fn has(&self, level: u32, [col, row]: [u32; 2]) -> bool {
        level <= self.top && {
            let [across, down] = self.tiles(level);
            col < across && row < down
        }
    }

    /// The pyramid's level that is Deep Zoom's level `level`, if it has it.
    pub fn kept(&self, level: u32) -> Option<usize> {
        self.kept[level as usize]
    }

    /// Block `[bx, by]` of level `level`: its top left, and its width and height.
    fn block_at(&self, level: u32, [bx, by]: [u32; 2]) -> ([u32; 2], [u32; 2]) {
        let [w, h] = self.size(level);
        let at = [bx * CHUNK, by * CHUNK];
        (at, [CHUNK.min(w - at[0]), CHUNK.min(h - at[1])])
    }

    /// Block `[bx, by]` of level `level`: from `blocks` if it is kept there, or read from
    /// `pyramid` or made from the next larger level, and kept. Whether it was kept.
    pub fn block(
        &self,
        pyramid: &dyn Source,
        level: u32,
        block: [u32; 2],
        blocks: &Blocks,
    ) -> Result<(Arc<Region>, bool)> {
        let key = (pyramid.id().to_owned(), level, block);
        if let Some(kept) = blocks.get(&key) {
            return Ok((kept, true));
        }
        let (at, size) = self.block_at(level, block);
        let region = match self.kept(level) {
            Some(kept) => pyramid.read(kept, at, size)?,
            // Below the largest, which the pyramid always has.
            None => {
                let larger = self.size(level + 1);
                let [bx, by] = block;
                let mut made = blank(size, pyramid);
                for [dx, dy] in [[0, 0], [1, 0], [0, 1], [1, 1]] {
                    let half = [2 * bx + dx, 2 * by + dy];
                    if half[0] * CHUNK < larger[0] && half[1] * CHUNK < larger[1] {
                        let (from, _) = self.block(pyramid, level + 1, half, blocks)?;
                        paste(&mut made, &pyramid.halved(&from), [dx * TILE, dy * TILE]);
                    }
                }
                made
            }
        };
        let region = Arc::new(region);
        blocks.put(key, region.clone());
        Ok((region, false))
    }

    /// Refused unless tile `[col, row]` of level `level` is one.
    pub fn check(&self, level: u32, tile: [u32; 2]) -> Result<()> {
        if level > self.top {
            return Err(Error::not_found(format!(
                "no level {level}: they go up to {}",
                self.top
            )));
        }
        if !self.has(level, tile) {
            let [across, down] = self.tiles(level);
            return Err(Error::not_found(format!(
                "no tile {}_{} at level {level}, of {across} × {down} tiles",
                tile[0], tile[1]
            )));
        }
        Ok(())
    }

    /// Tile `[col, row]` of level `level`, through `look`, its block from `blocks` if it is kept
    /// there: refused unless it is one. Whether its block was kept.
    pub fn tile(
        &self,
        pyramid: &dyn Source,
        level: u32,
        tile: [u32; 2],
        look: &Look,
        blocks: &Blocks,
    ) -> Result<(Image<u8>, bool)> {
        let (Cut { block, at, size }, kept) = self.part(pyramid, level, tile, blocks)?;
        Ok((cut(&block, at, size, look)?, kept))
    }

    /// Where tile `[col, row]` of level `level` is, its block from `blocks` if it is kept
    /// there: refused unless it is one. Whether the block was kept.
    pub fn part(
        &self,
        pyramid: &dyn Source,
        level: u32,
        tile: [u32; 2],
        blocks: &Blocks,
    ) -> Result<(Cut, bool)> {
        self.check(level, tile)?;
        let per = CHUNK / TILE;
        let (block, kept) = self.block(pyramid, level, tile.map(|t| t / per), blocks)?;
        let at = tile.map(|t| (t % per) * TILE);
        let size = [0, 1].map(|k| TILE.min(block.size[k] - at[k]));
        Ok((Cut { block, at, size }, kept))
    }
}

/// A region of `size` of `pyramid`'s channels and samples, all 0.
fn blank(size: [u32; 2], pyramid: &dyn Source) -> Region {
    let n = size[0] as usize * size[1] as usize * usize::from(pyramid.channels());
    let planes = match pyramid.sample() {
        tetera_store::artifact::kinds::SampleType::U8 => Pixels::U8(vec![0; n]),
        tetera_store::artifact::kinds::SampleType::U16 => Pixels::U16(vec![0; n]),
        tetera_store::artifact::kinds::SampleType::F32 => Pixels::F32(vec![0.0; n]),
    };
    Region {
        size,
        channels: pyramid.channels(),
        planes,
    }
}

/// `part` put into `into` at `at`, plane by plane: it lies within.
fn paste(into: &mut Region, part: &Region, at: [u32; 2]) {
    fn each<T: Copy>(
        into: &mut [T],
        [w, h]: [usize; 2],
        part: &[T],
        [pw, ph]: [usize; 2],
        [x, y]: [usize; 2],
    ) {
        for (to, from) in into.chunks_exact_mut(w * h).zip(part.chunks_exact(pw * ph)) {
            for row in 0..ph {
                let start = (y + row) * w + x;
                to[start..start + pw].copy_from_slice(&from[row * pw..(row + 1) * pw]);
            }
        }
    }
    let size = into.size.map(|s| s as usize);
    let (part_size, at) = (part.size.map(|s| s as usize), at.map(|a| a as usize));
    match (&mut into.planes, &part.planes) {
        (Pixels::U8(i), Pixels::U8(p)) => each(i, size, p, part_size, at),
        (Pixels::U16(i), Pixels::U16(p)) => each(i, size, p, part_size, at),
        (Pixels::F32(i), Pixels::F32(p)) => each(i, size, p, part_size, at),
        _ => unreachable!("a pyramid's blocks are all of its samples' type"),
    }
}

/// `size` pixels of `block` at `at`, through `look`: 8 bits, their channels interleaved.
pub(crate) fn cut(block: &Region, at: [u32; 2], size: [u32; 2], look: &Look) -> Result<Image<u8>> {
    fn each<T: Copy>(
        planes: &[T],
        block: [usize; 2],
        [x0, y0]: [usize; 2],
        [w, h]: [usize; 2],
        channels: usize,
        show: impl Fn(T) -> u8,
    ) -> Vec<u8> {
        let mut out = vec![0; w * h * channels];
        for (c, plane) in planes.chunks_exact(block[0] * block[1]).enumerate() {
            for y in 0..h {
                let row = &plane[(y0 + y) * block[0] + x0..][..w];
                for (x, v) in row.iter().enumerate() {
                    out[(y * w + x) * channels + c] = show(*v);
                }
            }
        }
        out
    }
    let (b, a, s) = (
        block.size.map(|v| v as usize),
        at.map(|v| v as usize),
        size.map(|v| v as usize),
    );
    let channels = usize::from(block.channels);
    let samples = match &block.planes {
        Pixels::U8(p) => {
            let table = look.table_u8();
            each(p, b, a, s, channels, |v| table[usize::from(v)])
        }
        Pixels::U16(p) => {
            let table = look.table_u16();
            each(p, b, a, s, channels, |v| table[usize::from(v)])
        }
        Pixels::F32(p) => each(p, b, a, s, channels, |v| look.show(f64::from(v))),
    };
    Image::new(size[0], size[1], block.channels, samples)
}
