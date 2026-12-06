//! A pyramid exported as Deep Zoom's files (P3.03b, ADR-0032): a zip of its DZI file,
//! `image.dzi`, and every tile, `image_files/{level}/{col}_{row}.jpg`, each the same bytes as
//! the route serves. Unzipped, any viewer that reads Deep Zoom opens them without the server.
//!
//! - **The tiles are made as the route makes them,** through the same look and the same
//!   encoder ([`super::encoded`]): each level from the largest down to a pixel, and in each a
//!   block's tiles one after another, so that each block is read, or made, once.
//! - **The zip stores them as they are:** JPEG doesn't compress again. Each file is dated
//!   1980-01-01, so that the same pyramid makes the same zip.

use super::cache::Blocks;
use super::levels::Levels;
use super::look::Look;
use super::{DZI, dzi, encoded, tile_file};
use std::io::{BufWriter, Write};
use std::path::Path;
use tetera_core::{Error, Result};
use tetera_store::PyramidReader;
use tetera_store::artifact::kinds::{CHUNK, TILE};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipWriter};

/// The memory the blocks being cut may take, bytes.
const MEMORY: u64 = 64 << 20;

/// The export's file name, for pyramid `artifact`.
pub fn file(artifact: &str) -> String {
    format!("{artifact}.dzi.zip")
}

/// Every tile of a pyramid of `levels`, in the order the export writes them: each level from
/// the largest, and in it each block's tiles, the blocks row by row.
pub fn order(levels: &Levels) -> Vec<(u32, [u32; 2])> {
    let per = CHUNK / TILE;
    let mut all = Vec::new();
    for level in (0..=levels.top()).rev() {
        let [across, down] = levels.tiles(level);
        for by in 0..down.div_ceil(per) {
            for bx in 0..across.div_ceil(per) {
                for row in by * per..((by + 1) * per).min(down) {
                    for col in bx * per..((bx + 1) * per).min(across) {
                        all.push((level, [col, row]));
                    }
                }
            }
        }
    }
    all
}

/// Whether tile `i` of `n` is the first of a hundredth of them: the export is told of those
/// alone, a hundred times at most.
pub fn hundredth(i: usize, n: usize) -> bool {
    i == 0 || i * 100 / n != (i - 1) * 100 / n
}

/// Writes `pyramid`'s DZI file and every tile, through `look`, as a zip to `path`: its bytes.
/// `step(done, message)` is called as it goes, a hundred times at most: an error from it stops
/// the export.
pub fn write(
    pyramid: &PyramidReader,
    look: &Look,
    path: &Path,
    step: &mut dyn FnMut(f64, &str) -> Result<()>,
) -> Result<u64> {
    let failed = |e: &dyn std::fmt::Display| Error::internal(format!("{}: {e}", path.display()));
    let levels = Levels::new(pyramid.levels())?;
    let all = order(&levels);
    let file = std::fs::File::create(path).map_err(|e| failed(&e))?;
    let mut zip = ZipWriter::new(BufWriter::new(file));
    let stored = SimpleFileOptions::default()
        .compression_method(CompressionMethod::Stored)
        .last_modified_time(DateTime::default())
        .unix_permissions(0o644);
    zip.start_file(DZI, stored).map_err(|e| failed(&e))?;
    zip.write_all(dzi(levels.size(levels.top())).as_bytes())
        .map_err(|e| failed(&e))?;
    let blocks = Blocks::new(MEMORY);
    let n = all.len();
    for (i, &(level, tile)) in all.iter().enumerate() {
        if hundredth(i, n) {
            step(i as f64 / n as f64, &format!("{i} of {n} tiles"))?;
        }
        let (jpeg, _) = encoded(&levels, pyramid, level, tile, look, &blocks)?;
        zip.start_file(tile_file(level, tile), stored)
            .map_err(|e| failed(&e))?;
        zip.write_all(&jpeg).map_err(|e| failed(&e))?;
    }
    step(1.0, &format!("{n} tiles"))?;
    let buffered = zip.finish().map_err(|e| failed(&e))?;
    let file = buffered.into_inner().map_err(|e| failed(&e.into_error()))?;
    file.sync_all().map_err(|e| failed(&e))?;
    Ok(file.metadata().map_err(|e| failed(&e))?.len())
}
