//! Exports (P1.19c): a dataset, or a result, in files other tools read, written without a
//! dependency into its folder's `exports/`:
//!
//! - **OME-TIFF:** every frame or plane a page, RGB interleaved in it, the OME-XML in the
//!   first page's `ImageDescription` ([`ome`]); BigTIFF when the file would pass 4 GB.
//! - **TIFF** and **PNG** of one frame: grey, raw mosaics among them, or RGB, at 8 or 16 bits.
//!
//! A file is written under a name of its own, `.part`, and renamed when it is whole: a cancel
//! or a failure leaves nothing. [`written`] does that for an export written by another, such as
//! the API's deep zoom (P3.03b).

pub mod ome;
pub mod png;
pub mod tiff;

use crate::dataset::{DatasetReader, DatasetSpec};
use crate::index::FileInfo;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::Path;
use tetera_core::{Error, Result};

/// The exports' folder in a dataset's.
pub const EXPORTS: &str = "exports";
/// An export's kind, as the index lists it among the dataset's files.
pub const KIND: &str = "export";

/// What an export writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ExportFormat {
    /// Every frame or plane, as an OME-TIFF.
    OmeTiff,
    /// One frame, as a TIFF.
    Tiff,
    /// One frame, as a PNG.
    Png,
}

impl ExportFormat {
    /// Its file's name: one OME-TIFF a dataset, a TIFF or PNG for each frame.
    pub fn file(self, frame: u64) -> String {
        match self {
            Self::OmeTiff => "image.ome.tif".into(),
            Self::Tiff => format!("frame-{frame:05}.tif"),
            Self::Png => format!("frame-{frame:05}.png"),
        }
    }
}

/// The bytes an OME-TIFF of `spec`'s frames takes, about, its OME-XML `xml` bytes: its
/// samples, and its pages' directories at most.
pub fn ome_tiff_bytes(spec: &DatasetSpec, xml: usize) -> u64 {
    let row = spec.width as usize * spec.channels() * spec.format.bytes_per_sample();
    let (strips, _) = tiff::strips(spec.height, row);
    let plane = row as u64 * u64::from(spec.height);
    16 + xml as u64 + spec.frames * (plane + tiff::page_overhead(u64::from(strips)))
}

/// Writes `reader`'s dataset as `format` into `folder`, `frame` the one a TIFF or PNG takes,
/// 0 when not given; an OME-TIFF takes every one. `step(done, message)` is called before each
/// frame: an error from it stops the export, which leaves nothing. The file, as the dataset's
/// files list it.
pub fn export(
    reader: &DatasetReader,
    folder: &Path,
    format: ExportFormat,
    frame: Option<u64>,
    step: &mut dyn FnMut(f64, &str) -> Result<()>,
) -> Result<FileInfo> {
    let frame = frame.unwrap_or(0);
    if format != ExportFormat::OmeTiff && frame >= reader.frames() {
        return Err(Error::invalid_argument(format!(
            "frame {frame} of a dataset of {}",
            reader.frames()
        )));
    }
    let name = format.file(frame);
    written(folder, &name, &mut |part| {
        write(reader, part, &name, format, frame, step)
    })
}

/// An export named `name` in `folder`, written by `write` to the path it is given, which says
/// its bytes; named `name` once it is whole. An error from `write` leaves nothing. The file, as
/// the dataset's files list it. A name that isn't a plain file's is refused.
pub fn written(
    folder: &Path,
    name: &str,
    write: &mut dyn FnMut(&Path) -> Result<u64>,
) -> Result<FileInfo> {
    let plain = !name.is_empty()
        && !name.starts_with('.')
        && !name.contains(['/', '\\'])
        && !name.ends_with(".part");
    if !plain {
        return Err(Error::invalid_argument(format!(
            "{name:?} isn't an export's name"
        )));
    }
    std::fs::create_dir_all(folder).map_err(|e| io(folder, e))?;
    let path = folder.join(name);
    let part = folder.join(format!("{name}.part"));
    let done = write(&part).and_then(|bytes| {
        std::fs::rename(&part, &path).map_err(|e| io(&path, e))?;
        Ok(bytes)
    });
    match done {
        Ok(bytes) => Ok(FileInfo {
            path: format!("{EXPORTS}/{name}"),
            kind: KIND.into(),
            bytes,
        }),
        Err(e) => {
            let _ = std::fs::remove_file(&part);
            Err(e)
        }
    }
}

fn io(path: &Path, e: std::io::Error) -> Error {
    Error::internal(format!("{}: {e}", path.display()))
}

/// Writes the export to `part`: its bytes.
fn write(
    reader: &DatasetReader,
    part: &Path,
    name: &str,
    format: ExportFormat,
    frame: u64,
    step: &mut dyn FnMut(f64, &str) -> Result<()>,
) -> Result<u64> {
    let metadata = reader.metadata();
    let spec = &metadata.spec;
    let channels = spec.channels() as u16;
    match format {
        ExportFormat::OmeTiff => {
            let uuid = uuid::Uuid::now_v7().to_string();
            let xml = ome::ome_xml(metadata, name, &uuid);
            let big = tiff::needs_bigtiff(ome_tiff_bytes(spec, xml.len()));
            let mut w = tiff::TiffWriter::create(part, big)?;
            let n = reader.frames();
            for t in 0..n {
                step(t as f64 / n as f64, &format!("frame {} of {n}", t + 1))?;
                let samples = reader.read(t)?;
                w.page(&tiff::Page {
                    width: spec.width,
                    height: spec.height,
                    channels,
                    samples: &samples,
                    description: (t == 0).then_some(xml.as_str()),
                    pixel_um: spec.pixel_size_um,
                })?;
            }
            step(1.0, "written")?;
            w.finish()
        }
        ExportFormat::Tiff => {
            step(0.0, &format!("frame {frame}"))?;
            let samples = reader.read(frame)?;
            let mut w = tiff::TiffWriter::create(part, false)?;
            w.page(&tiff::Page {
                width: spec.width,
                height: spec.height,
                channels,
                samples: &samples,
                description: None,
                pixel_um: spec.pixel_size_um,
            })?;
            w.finish()
        }
        ExportFormat::Png => {
            step(0.0, &format!("frame {frame}"))?;
            let samples = reader.read(frame)?;
            let png = png::encode(spec.width, spec.height, channels as u8, &samples)?;
            std::fs::write(part, &png).map_err(|e| io(part, e))?;
            Ok(png.len() as u64)
        }
    }
}

#[cfg(test)]
mod tests;
