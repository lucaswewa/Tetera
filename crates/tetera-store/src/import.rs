//! Import (P4.08c, ADR-0043): a picture another program wrote, made a dataset of kind
//! [`KIND`], a frame a page. PNG, TIFF and JPEG are told apart by their first bytes, and read
//! by [`export::png`](crate::export::png), [`export::tiff`](crate::export::tiff) and
//! libjpeg-turbo: grey or RGB, 8 or 16 bits, how opaque each pixel is left out. A TIFF's pages
//! are frames, alike in size and samples; a picture's pixel size is its file's, from PNG's
//! `pHYs` or TIFF's resolution, or [`UNKNOWN_PIXEL_UM`] when it gives none, which the dataset
//! says.

use crate::dataset::{DatasetSpec, Samples};
use crate::export::{png, tiff};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::io::Read;
use std::path::Path;
use tetera_core::{Error, PixelFormat, Result};

/// An imported dataset's kind.
pub const KIND: &str = "import";

/// The pixel size a picture whose file gives none is said to have, µm: a dataset's pixels have
/// a size, and its `instrument` says this one isn't known.
pub const UNKNOWN_PIXEL_UM: f64 = 1.0;

/// What import reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    /// PNG.
    Png,
    /// TIFF or BigTIFF, either byte order.
    Tiff,
    /// JPEG.
    Jpeg,
}

impl Format {
    /// The format of a file that begins with `head`, its first 8 bytes: PNG's signature,
    /// TIFF's byte order and 42, or BigTIFF's 43, or JPEG's start of image and a marker.
    pub fn of(head: &[u8]) -> Option<Self> {
        let tiff: [&[u8]; 4] = [b"II*\0", b"MM\0*", b"II+\0", b"MM\0+"];
        if head.starts_with(b"\x89PNG\r\n\x1a\n") {
            Some(Self::Png)
        } else if tiff.iter().any(|t| head.starts_with(t)) {
            Some(Self::Tiff)
        } else if head.starts_with(&[0xFF, 0xD8, 0xFF]) {
            Some(Self::Jpeg)
        } else {
            None
        }
    }

    /// The format of the file at `path`, from its first bytes; refused when it is none of
    /// these.
    pub fn of_file(path: &Path) -> Result<Self> {
        let mut head = Vec::with_capacity(8);
        std::fs::File::open(path)
            .and_then(|f| f.take(8).read_to_end(&mut head))
            .map_err(|e| Error::internal(format!("{}: {e}", path.display())))?;
        Self::of(&head).ok_or_else(|| Error::invalid_argument("not a PNG, a TIFF or a JPEG"))
    }

    /// Its name, as people see it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Png => "PNG",
            Self::Tiff => "TIFF",
            Self::Jpeg => "JPEG",
        }
    }
}

/// A picture opened: what its frames are, and where they come from.
pub(crate) struct Picture {
    format: Format,
    /// Its frames' format: grey or RGB, 8 or 16 bits.
    pixels: PixelFormat,
    width: u32,
    height: u32,
    /// Its samples a pixel in the file, of which the first of each pixel are kept.
    stored: usize,
    /// Its pixels' size, µm, if its file says.
    pixel_um: Option<f64>,
    source: Source,
}

enum Source {
    /// A picture of one frame, read whole.
    One(Option<Samples>),
    /// A TIFF's pages, read one at a time.
    Pages(Box<tiff::TiffReader>),
}

impl Picture {
    /// The picture at `path`.
    pub(crate) fn open(path: &Path) -> Result<Self> {
        Self::open_within(path, png::MOST_BYTES)
    }

    /// The picture at `path`, a JPEG's file and its pixels at most `most` bytes each.
    fn open_within(path: &Path, most: usize) -> Result<Self> {
        let format = Format::of_file(path)?;
        let io = |e: std::io::Error| Error::internal(format!("{}: {e}", path.display()));
        match format {
            Format::Png => {
                let file = std::fs::File::open(path).map_err(io)?;
                let p = png::read(std::io::BufReader::new(file))?;
                let wide = matches!(p.samples, Samples::U16(_));
                Ok(Self {
                    format,
                    pixels: pixels(usize::from(p.channels) >= 3, wide),
                    width: p.width,
                    height: p.height,
                    stored: usize::from(p.channels),
                    pixel_um: p.per_m.map(|m| significant(1e6 / m)),
                    source: Source::One(Some(p.samples)),
                })
            }
            Format::Tiff => {
                let r = tiff::TiffReader::open(path)?;
                let first = r
                    .pages
                    .first()
                    .cloned()
                    .ok_or_else(|| Error::invalid_argument("a TIFF of no pages"))?;
                let colour = match (first.photometric, first.channels) {
                    (1, _) => false,
                    (2, 3..) => true,
                    (p, c) => {
                        return Err(Error::invalid_argument(format!(
                            "a TIFF of {c} samples a pixel, its photometric interpretation {p}: grey, black at 0, or RGB is read"
                        )));
                    }
                };
                let alike = |p: &tiff::PageInfo| {
                    (p.width, p.height, p.channels, p.bits, p.photometric)
                        == (
                            first.width,
                            first.height,
                            first.channels,
                            first.bits,
                            first.photometric,
                        )
                };
                if let Some(k) = r.pages.iter().position(|p| !alike(p)) {
                    let p = &r.pages[k];
                    return Err(Error::invalid_argument(format!(
                        "a TIFF whose page {} is {} × {} × {} of {} bits, not {} × {} × {} of {} as its first",
                        k + 1,
                        p.width,
                        p.height,
                        p.channels,
                        p.bits,
                        first.width,
                        first.height,
                        first.channels,
                        first.bits
                    )));
                }
                Ok(Self {
                    format,
                    pixels: pixels(colour, first.bits == 16),
                    width: first.width,
                    height: first.height,
                    stored: usize::from(first.channels),
                    pixel_um: first.per_cm.map(|c| significant(1e4 / c)),
                    source: Source::Pages(Box::new(r)),
                })
            }
            Format::Jpeg => {
                let len = std::fs::metadata(path).map_err(io)?.len();
                if len > most as u64 {
                    return Err(Error::invalid_argument(format!(
                        "a JPEG of {len} bytes, beyond {most}"
                    )));
                }
                let image = tetera_imaging::jpeg::decode(&std::fs::read(path).map_err(io)?, most)?;
                Ok(Self {
                    format,
                    pixels: pixels(image.channels() == 3, false),
                    width: image.width(),
                    height: image.height(),
                    stored: usize::from(image.channels()),
                    pixel_um: None,
                    source: Source::One(Some(Samples::U8(image.into_data()))),
                })
            }
        }
    }

    /// Its frames.
    pub(crate) fn frames(&self) -> u64 {
        match &self.source {
            Source::One(_) => 1,
            Source::Pages(r) => r.pages.len() as u64,
        }
    }

    /// The dataset it makes, named `name`, from the file named `file`.
    pub(crate) fn spec(&self, name: &str, file: &str) -> DatasetSpec {
        DatasetSpec {
            name: name.to_owned(),
            kind: KIND.into(),
            format: self.pixels,
            width: self.width,
            height: self.height,
            frames: self.frames(),
            pixel_size_um: self.pixel_um.unwrap_or(UNKNOWN_PIXEL_UM),
            interval_s: 0.0,
            z_step_um: None,
            instrument: serde_json::json!({
                "import": {
                    "file": file,
                    "format": self.format.name(),
                    "pixel_size_known": self.pixel_um.is_some(),
                }
            }),
        }
    }

    /// Frame `i`'s samples, those kept of each pixel.
    pub(crate) fn frame(&mut self, i: u64) -> Result<Samples> {
        let samples = match &mut self.source {
            Source::One(one) => one
                .take()
                .ok_or_else(|| Error::invalid_argument(format!("frame {i} of a picture of one")))?,
            Source::Pages(r) => r.read(i as usize)?,
        };
        Ok(keep(samples, self.stored, self.pixels.samples_per_pixel()))
    }
}

/// `x` to nine significant figures: a size read from a file's rational, or a whole number of
/// pixels a metre, is no truer than that, and 0.12 µm written as 83,333.333 pixels a centimetre
/// comes back 0.12.
fn significant(x: f64) -> f64 {
    let scale = 10f64.powi(8 - x.log10().floor() as i32);
    (x * scale).round() / scale
}

/// `e`, from reading the picture at `path`, said of `name`: the name its user knows it by,
/// where the path is the server's own.
pub(crate) fn named(e: Error, path: &Path, name: &str) -> Error {
    let said = e.to_string().replace(&path.display().to_string(), name);
    let said = if said.starts_with(name) {
        said
    } else {
        format!("{name}: {said}")
    };
    Error::new(e.kind(), said)
}

/// Grey or RGB, 8 or 16 bits.
fn pixels(colour: bool, wide: bool) -> PixelFormat {
    match (colour, wide) {
        (false, false) => PixelFormat::Mono8,
        (false, true) => PixelFormat::Mono16,
        (true, false) => PixelFormat::Rgb8,
        (true, true) => PixelFormat::Rgb16,
    }
}

/// The first `kept` of each pixel's `stored` samples.
fn keep(samples: Samples, stored: usize, kept: usize) -> Samples {
    fn first<T: Copy>(v: Vec<T>, stored: usize, kept: usize) -> Vec<T> {
        if stored == kept {
            return v;
        }
        v.chunks_exact(stored)
            .flat_map(|p| p[..kept].iter().copied())
            .collect()
    }
    match samples {
        Samples::U8(v) => Samples::U8(first(v, stored, kept)),
        Samples::U16(v) => Samples::U16(first(v, stored, kept)),
    }
}

#[cfg(test)]
mod tests;
