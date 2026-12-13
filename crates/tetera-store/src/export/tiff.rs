//! TIFF and BigTIFF (P1.19c), written and read without a dependency, as far as exports need:
//! little-endian, uncompressed, 8 or 16 bits a sample, grey or RGB interleaved, in strips of
//! about a mebibyte. From TIFF 6.0 (Adobe, 1992), §2 (the file's structure), §7 and §8 (grey
//! and RGB images, baseline fields), and BigTIFF's specification (AWare Systems, 2008): the
//! same structure, with 8-byte offsets and counts and 20-byte directory entries.
//!
//! A page's samples are written first, then its directory, whose offset is patched into the
//! header or the previous directory: a writer streams one page at a time, holding one in
//! memory.
//!
//! Read (P4.08c) as other programs write it too: either byte order (§2); strips uncompressed
//! or Deflate's, compression 8, or 32946 as older programs number it (Adobe's TIFF Technical
//! Note 2, 2002), each strip a zlib stream inflated through `flate2`; the horizontal predictor
//! undone (§14); the resolution in inches or centimetres (§8, ResolutionUnit); and pages of
//! reduced resolution (NewSubfileType's bit 0) left out. Tiles, planes apart, other
//! compressions, and samples other than unsigned 8 or 16 bits are refused.

use std::fs::File;
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;
use tetera_core::{Error, Result};

use crate::dataset::Samples;

/// A strip's bytes, about: rows are grouped to reach it.
const STRIP_BYTES: usize = 1 << 20;
/// A classic TIFF's offsets are 32 bits: a file beyond them is BigTIFF.
pub const CLASSIC_LIMIT: u64 = u32::MAX as u64;
/// What a page adds besides its samples, at most, bytes: its directory and its values, for
/// a page of `strips` strips.
pub fn page_overhead(strips: u64) -> u64 {
    512 + 16 * strips
}

/// Whether a file of `bytes`, all told, must be BigTIFF: beyond a classic TIFF's 4 GB.
pub fn needs_bigtiff(bytes: u64) -> bool {
    bytes > CLASSIC_LIMIT
}

/// The strips a page of `height` rows of `row_bytes` takes, and the rows in each.
pub fn strips(height: u32, row_bytes: usize) -> (u32, u32) {
    let rows = (STRIP_BYTES / row_bytes.max(1)).clamp(1, height.max(1) as usize) as u32;
    (height.div_ceil(rows), rows)
}

/// A field's value: its type, its count and its bytes, little-endian.
type Field = (u16, u64, Vec<u8>);

// The field types (TIFF 6.0 §2; BigTIFF's LONG8).
const BYTE: u16 = 1;
const ASCII: u16 = 2;
const SHORT: u16 = 3;
const LONG: u16 = 4;
const RATIONAL: u16 = 5;
const UNDEFINED: u16 = 7;
const LONG8: u16 = 16;

/// A page to write: its size, its samples interleaved, and what its fields say.
#[derive(Debug, Clone, Copy)]
pub struct Page<'a> {
    /// Its width, pixels.
    pub width: u32,
    /// Its height.
    pub height: u32,
    /// Its samples a pixel: 1, grey, or 3, RGB.
    pub channels: u16,
    /// Its samples, row by row, interleaved.
    pub samples: &'a Samples,
    /// Its `ImageDescription`, if any: the first page's OME-XML.
    pub description: Option<&'a str>,
    /// The pixel's size at the sample, µm, for its resolution.
    pub pixel_um: f64,
}

/// A TIFF being written, page by page.
pub struct TiffWriter {
    out: BufWriter<File>,
    big: bool,
    /// Where the next byte goes.
    at: u64,
    /// Where the offset of the next directory goes: the header's, or the last directory's.
    link: u64,
    software: String,
}

impl TiffWriter {
    /// A TIFF at `path`, BigTIFF if `big`, its header written.
    pub fn create(path: &Path, big: bool) -> Result<Self> {
        let file = File::create(path).map_err(|e| io(path, e))?;
        let mut w = Self {
            out: BufWriter::with_capacity(STRIP_BYTES, file),
            big,
            at: 0,
            link: 0,
            software: tetera_core::name_and_version(),
        };
        if big {
            // "II", 43, the offsets' size 8, a zero, and the first directory's offset.
            w.put(&[b'I', b'I', 43, 0, 8, 0, 0, 0])?;
            w.link = 8;
            w.put(&[0; 8])?;
        } else {
            w.put(&[b'I', b'I', 42, 0])?;
            w.link = 4;
            w.put(&[0; 4])?;
        }
        Ok(w)
    }

    fn put(&mut self, bytes: &[u8]) -> Result<()> {
        self.out
            .write_all(bytes)
            .map_err(|e| Error::internal(format!("a TIFF: {e}")))?;
        self.at += bytes.len() as u64;
        Ok(())
    }

    /// Pads to an even offset: directories and values start on a word boundary.
    fn align(&mut self) -> Result<()> {
        if self.at % 2 == 1 {
            self.put(&[0])?;
        }
        Ok(())
    }

    /// An offset as the file holds it: refused past 4 GB in a classic TIFF.
    fn offset(&self, at: u64) -> Result<Vec<u8>> {
        if self.big {
            Ok(at.to_le_bytes().to_vec())
        } else {
            let at = u32::try_from(at).map_err(|_| {
                Error::invalid_argument("a classic TIFF beyond 4 GB: it must be BigTIFF")
            })?;
            Ok(at.to_le_bytes().to_vec())
        }
    }

    /// Writes `page`: its strips, then its directory.
    pub fn page(&mut self, page: &Page<'_>) -> Result<()> {
        let bytes_per_sample = page.samples.bytes();
        let row = page.width as usize * usize::from(page.channels) * bytes_per_sample;
        if page.samples.len() * bytes_per_sample != row * page.height as usize
            || !matches!(page.channels, 1 | 3)
        {
            return Err(Error::invalid_argument(format!(
                "a page of {} × {} × {} holds {} samples",
                page.width,
                page.height,
                page.channels,
                page.samples.len()
            )));
        }
        // The strips, each its rows' samples in little-endian order.
        let (count, rows) = strips(page.height, row);
        let mut offsets = Vec::with_capacity(count as usize);
        let mut sizes = Vec::with_capacity(count as usize);
        let per_strip = row * rows as usize / bytes_per_sample;
        let mut bytes = Vec::with_capacity(row * rows as usize);
        for s in 0..count as usize {
            let from = s * per_strip;
            let to = (from + per_strip).min(page.samples.len());
            bytes.clear();
            match page.samples {
                Samples::U8(v) => bytes.extend_from_slice(&v[from..to]),
                Samples::U16(v) => v[from..to]
                    .iter()
                    .for_each(|x| bytes.extend_from_slice(&x.to_le_bytes())),
            }
            offsets.push(self.at);
            sizes.push(bytes.len() as u64);
            let strip = std::mem::take(&mut bytes);
            self.put(&strip)?;
            bytes = strip;
        }
        // Its fields, by tag.
        let shorts = |v: &[u16]| {
            (
                SHORT,
                v.len() as u64,
                v.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<u8>>(),
            )
        };
        let long = |v: u32| (LONG, 1, v.to_le_bytes().to_vec());
        let offsets_field = |v: &[u64]| -> Result<Field> {
            let mut b = Vec::new();
            for &x in v {
                b.extend(self.offset(x)?);
            }
            Ok((if self.big { LONG8 } else { LONG }, v.len() as u64, b))
        };
        let ascii = |s: &str| {
            let mut b = s.as_bytes().to_vec();
            b.push(0);
            (ASCII, b.len() as u64, b)
        };
        // Pixels a centimetre, as a rational of thousandths.
        let per_cm = (1e7 / page.pixel_um.max(1e-6))
            .round()
            .min(f64::from(u32::MAX)) as u32;
        let resolution = {
            let mut b = per_cm.to_le_bytes().to_vec();
            b.extend(1_000u32.to_le_bytes());
            (RATIONAL, 1, b)
        };
        let bits = if bytes_per_sample == 1 { 8 } else { 16 };
        let channels = usize::from(page.channels);
        let mut fields: Vec<(u16, Field)> = vec![
            (254, long(0)),
            (256, long(page.width)),
            (257, long(page.height)),
            (258, shorts(&vec![bits; channels])),
            (259, shorts(&[1])),
            (262, shorts(&[if channels == 3 { 2 } else { 1 }])),
            (273, offsets_field(&offsets)?),
            (277, shorts(&[page.channels])),
            (278, long(rows)),
            (279, offsets_field(&sizes)?),
            (282, resolution.clone()),
            (283, resolution),
            (284, shorts(&[1])),
            (296, shorts(&[3])),
            (305, ascii(&self.software)),
            (339, shorts(&vec![1; channels])),
        ];
        if let Some(d) = page.description {
            fields.push((270, ascii(d)));
        }
        fields.sort_by_key(|(tag, _)| *tag);
        // The directory, its values that don't fit an entry after it.
        self.align()?;
        let here = self.at;
        let (count_size, entry_size, inline) = if self.big { (8, 20, 8) } else { (2, 12, 4) };
        let mut later = here + count_size + entry_size * fields.len() as u64 + inline;
        let mut directory = Vec::new();
        let mut values = Vec::new();
        if self.big {
            directory.extend((fields.len() as u64).to_le_bytes());
        } else {
            directory.extend((fields.len() as u16).to_le_bytes());
        }
        for (tag, (kind, count, bytes)) in &fields {
            directory.extend(tag.to_le_bytes());
            directory.extend(kind.to_le_bytes());
            if self.big {
                directory.extend(count.to_le_bytes());
            } else {
                directory.extend((*count as u32).to_le_bytes());
            }
            if bytes.len() <= inline as usize {
                let mut v = bytes.clone();
                v.resize(inline as usize, 0);
                directory.extend(v);
            } else {
                directory.extend(self.offset(later)?);
                values.extend(bytes);
                later += bytes.len() as u64;
                if later % 2 == 1 {
                    values.push(0);
                    later += 1;
                }
            }
        }
        // No next directory yet: the next page patches it.
        let next = here + directory.len() as u64;
        directory.extend(vec![0; inline as usize]);
        self.put(&directory)?;
        self.put(&values)?;
        // The link to it, in the header or the last directory.
        let link = self.offset(here)?;
        self.patch(self.link, &link)?;
        self.link = next;
        Ok(())
    }

    /// Writes `bytes` at `at`, back where the file was written.
    fn patch(&mut self, at: u64, bytes: &[u8]) -> Result<()> {
        let fail = |e: std::io::Error| Error::internal(format!("a TIFF: {e}"));
        self.out.flush().map_err(fail)?;
        let file = self.out.get_mut();
        file.seek(SeekFrom::Start(at)).map_err(fail)?;
        file.write_all(bytes).map_err(fail)?;
        file.seek(SeekFrom::Start(self.at)).map_err(fail)?;
        Ok(())
    }

    /// Finishes it: everything on disk.
    pub fn finish(mut self) -> Result<u64> {
        self.out
            .flush()
            .map_err(|e| Error::internal(format!("a TIFF: {e}")))?;
        self.out
            .get_ref()
            .sync_all()
            .map_err(|e| Error::internal(format!("a TIFF: {e}")))?;
        Ok(self.at)
    }
}

fn io(path: &Path, e: std::io::Error) -> Error {
    Error::internal(format!("{}: {e}", path.display()))
}

/// A page as a TIFF's directory has it.
#[derive(Debug, Clone, PartialEq)]
pub struct PageInfo {
    /// Its width.
    pub width: u32,
    /// Its height.
    pub height: u32,
    /// Its samples a pixel, extra ones such as alpha among them.
    pub channels: u16,
    /// Its bits a sample.
    pub bits: u16,
    /// Its photometric interpretation: 0 grey, white at 0; 1 grey; 2 RGB.
    pub photometric: u16,
    /// Its `ImageDescription`, if any.
    pub description: Option<String>,
    /// Its `Software`, if any.
    pub software: Option<String>,
    /// Its resolution across, pixels a centimetre, from centimetres or inches; none when it
    /// says no unit, or has none.
    pub per_cm: Option<f64>,
    offsets: Vec<u64>,
    sizes: Vec<u64>,
    /// 1, none; 8 or 32946, Deflate.
    compression: u64,
    /// 1, none; 2, horizontal differences.
    predictor: u64,
}

impl PageInfo {
    /// Its bytes, its samples unpacked.
    fn bytes(&self) -> u64 {
        u64::from(self.width)
            * u64::from(self.height)
            * u64::from(self.channels)
            * u64::from(self.bits / 8)
    }
}

/// The most bytes a page read holds, unpacked: as many as a PNG's (P4.08c).
pub const MOST_BYTES: u64 = super::png::MOST_BYTES as u64;

/// A TIFF read back: what this module writes, and what other programs write within what the
/// module's description says; refused otherwise.
pub struct TiffReader {
    file: File,
    /// Its length, bytes: nothing is read past it.
    len: u64,
    /// Whether it is BigTIFF.
    pub big: bool,
    /// Whether its bytes are in Motorola's order, the most significant first, `MM`; else
    /// Intel's, `II` (P4.08c).
    pub big_endian: bool,
    /// Its pages: each image of full resolution in its directories' chain.
    pub pages: Vec<PageInfo>,
}

impl TiffReader {
    /// The TIFF at `path`, its directories read.
    pub fn open(path: &Path) -> Result<Self> {
        let mut file = File::open(path).map_err(|e| io(path, e))?;
        let len = file.metadata().map_err(|e| io(path, e))?.len();
        let bad = |what: &str| Error::invalid_argument(format!("{}: {what}", path.display()));
        let mut head = [0u8; 16];
        file.read_exact(&mut head[..8])
            .map_err(|_| bad("not a TIFF"))?;
        let big_endian = match &head[..2] {
            b"II" => false,
            b"MM" => true,
            _ => return Err(bad("not a TIFF")),
        };
        let word = |b: &[u8]| number(b, big_endian);
        let big = match word(&head[2..4]) {
            42 => false,
            43 => true,
            _ => return Err(bad("not a TIFF")),
        };
        let mut next = if big {
            file.read_exact(&mut head[8..16])
                .map_err(|_| bad("not a TIFF"))?;
            if word(&head[4..6]) != 8 {
                return Err(bad("a BigTIFF whose offsets aren't 8 bytes"));
            }
            word(&head[8..16])
        } else {
            word(&head[4..8])
        };
        let mut r = Self {
            file,
            len,
            big,
            big_endian,
            pages: Vec::new(),
        };
        let mut seen = std::collections::HashSet::new();
        while next != 0 {
            if !seen.insert(next) {
                return Err(bad("directories that loop"));
            }
            if next % 2 == 1 {
                return Err(bad("a directory at an odd offset"));
            }
            let (page, after) = r
                .directory(next)
                .map_err(|e| e.context(path.display().to_string()))?;
            if let Some(page) = page {
                r.pages.push(page);
            }
            next = after;
        }
        Ok(r)
    }

    fn read_at(&mut self, at: u64, n: u64) -> Result<Vec<u8>> {
        let short = || Error::invalid_argument("a TIFF cut short");
        if at.checked_add(n).is_none_or(|end| end > self.len) {
            return Err(short());
        }
        self.file.seek(SeekFrom::Start(at)).map_err(|_| short())?;
        let mut b = vec![0; n as usize];
        self.file.read_exact(&mut b).map_err(|_| short())?;
        Ok(b)
    }

    /// The directory at `at`: its page, or none for one of reduced resolution; and the next
    /// one's offset.
    fn directory(&mut self, at: u64) -> Result<(Option<PageInfo>, u64)> {
        let (count_size, entry_size, inline) = if self.big { (8, 20, 8) } else { (2, 12, 4) };
        let big_endian = self.big_endian;
        let word = |b: &[u8]| number(b, big_endian);
        let n = word(&self.read_at(at, count_size)?);
        let table = self.read_at(
            at + count_size,
            n.saturating_mul(entry_size).saturating_add(inline),
        )?;
        let mut page = PageInfo {
            width: 0,
            height: 0,
            channels: 1,
            bits: 0,
            photometric: 1,
            description: None,
            software: None,
            per_cm: None,
            offsets: Vec::new(),
            sizes: Vec::new(),
            compression: 1,
            predictor: 1,
        };
        let (mut sample_format, mut planar, mut tiled, mut reduced) = (1, 1, false, false);
        let (mut resolution, mut unit) = (None, 2);
        let mut bits = Vec::new();
        let entries = n as usize * entry_size as usize;
        for e in table[..entries].chunks(entry_size as usize) {
            let tag = word(&e[0..2]);
            let kind = word(&e[2..4]) as u16;
            let (count, value) = if self.big {
                (word(&e[4..12]), &e[12..20])
            } else {
                (word(&e[4..8]), &e[8..12])
            };
            let size = match kind {
                BYTE | ASCII | UNDEFINED => 1,
                SHORT => 2,
                LONG => 4,
                RATIONAL | LONG8 => 8,
                _ => continue,
            };
            let total = count.saturating_mul(size);
            let bytes = if total <= inline {
                value[..total as usize].to_vec()
            } else {
                // A value's offset is even (TIFF 6.0 §2).
                if word(value) % 2 == 1 {
                    return Err(Error::invalid_argument(format!(
                        "field {tag}'s value at an odd offset"
                    )));
                }
                self.read_at(word(value), total)?
            };
            let numbers: Vec<u64> = bytes.chunks(size as usize).map(word).collect();
            let first = numbers.first().copied().unwrap_or(0);
            let text =
                || String::from_utf8_lossy(bytes.strip_suffix(&[0]).unwrap_or(&bytes)).into_owned();
            match tag {
                254 => reduced = first & 1 == 1,
                256 => page.width = first as u32,
                257 => page.height = first as u32,
                258 => bits = numbers,
                259 => page.compression = first,
                262 => page.photometric = first as u16,
                270 => page.description = Some(text()),
                273 => page.offsets = numbers,
                277 => page.channels = first as u16,
                279 => page.sizes = numbers,
                282 if kind == RATIONAL => {
                    let (num, den) = (word(&bytes[..4]), word(&bytes[4..8]));
                    resolution = (num > 0 && den > 0).then(|| num as f64 / den as f64);
                }
                284 => planar = first,
                296 => unit = first,
                305 => page.software = Some(text()),
                317 => page.predictor = first,
                322..=325 => tiled = true,
                339 => {
                    sample_format = numbers.iter().copied().find(|&f| f != 1).unwrap_or(1);
                }
                _ => {}
            }
        }
        let next = word(&table[entries..]);
        if reduced {
            return Ok((None, next));
        }
        page.bits = bits.first().copied().unwrap_or(1) as u16;
        page.per_cm = match unit {
            2 => resolution.map(|r| r / 2.54),
            3 => resolution,
            _ => None,
        };
        let refused = |why: String| {
            Err(Error::invalid_argument(format!(
                "a TIFF page this reader doesn't read: {why}"
            )))
        };
        if tiled {
            return refused("in tiles".into());
        }
        if planar != 1 && page.channels > 1 {
            return refused("its samples in planes apart".into());
        }
        if !matches!(page.compression, 1 | 8 | 32_946) || !matches!(page.predictor, 1 | 2) {
            return refused(format!(
                "compression {}, predictor {}",
                page.compression, page.predictor
            ));
        }
        let mixed = bits.iter().any(|&b| b != u64::from(page.bits));
        if sample_format != 1
            || !matches!(page.bits, 8 | 16)
            || mixed
            || page.offsets.len() != page.sizes.len()
        {
            return refused(format!(
                "sample format {sample_format}, {} bits{}, {} strips and {} sizes",
                page.bits,
                if mixed { " and others" } else { "" },
                page.offsets.len(),
                page.sizes.len()
            ));
        }
        if page.width == 0 || page.height == 0 || page.channels == 0 {
            return refused(format!(
                "{} × {} × {}",
                page.width, page.height, page.channels
            ));
        }
        Ok((Some(page), next))
    }

    /// Page `i`'s samples, row by row, interleaved: its strips read, inflated if they are
    /// Deflate's, and its predictor undone.
    pub fn read(&mut self, i: usize) -> Result<Samples> {
        let page =
            self.pages.get(i).cloned().ok_or_else(|| {
                Error::invalid_argument(format!("page {i} of {}", self.pages.len()))
            })?;
        let expected = page.bytes();
        let packed = page.sizes.iter().fold(0u64, |a, &s| a.saturating_add(s));
        // Its strips no more than its samples could compress to: at worst 9 bits a byte, a
        // fixed Huffman code's longest literal (RFC 1951 §3.2.6), and 64 bytes a strip for
        // zlib's 6 and its blocks' headers.
        if expected > MOST_BYTES || packed > expected + expected / 8 + 64 * page.sizes.len() as u64
        {
            return Err(Error::invalid_argument(format!(
                "page {i} of {expected} bytes from {packed}: more than {MOST_BYTES} bytes, or its strips more than it takes"
            )));
        }
        let mut bytes = Vec::with_capacity(expected as usize);
        for (&at, &size) in page.offsets.iter().zip(&page.sizes) {
            let strip = self.read_at(at, size)?;
            if page.compression == 1 {
                bytes.extend(strip);
            } else {
                let room = (expected as usize).saturating_sub(bytes.len()) as u64 + 1;
                flate2::read::ZlibDecoder::new(&strip[..])
                    .take(room)
                    .read_to_end(&mut bytes)
                    .map_err(|e| {
                        Error::invalid_argument(format!("page {i}'s strip won't inflate: {e}"))
                    })?;
            }
            if bytes.len() as u64 > expected {
                break;
            }
        }
        if bytes.len() as u64 != expected {
            return Err(Error::invalid_argument(format!(
                "page {i}'s strips hold {} bytes, not {expected}",
                bytes.len()
            )));
        }
        let row = page.width as usize * usize::from(page.channels);
        let step = usize::from(page.channels);
        let differences = page.predictor == 2;
        Ok(if page.bits == 8 {
            if differences {
                for line in bytes.chunks_mut(row) {
                    (step..row).for_each(|x| line[x] = line[x].wrapping_add(line[x - step]));
                }
            }
            Samples::U8(bytes)
        } else {
            let mut words: Vec<u16> = bytes
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| {
                    if self.big_endian {
                        u16::from_be_bytes(*b)
                    } else {
                        u16::from_le_bytes(*b)
                    }
                })
                .collect();
            if differences {
                for line in words.chunks_mut(row) {
                    (step..row).for_each(|x| line[x] = line[x].wrapping_add(line[x - step]));
                }
            }
            Samples::U16(words)
        })
    }
}

/// The number in `b`, up to 8 bytes, in the file's byte order.
fn number(b: &[u8], big_endian: bool) -> u64 {
    let fold = |v: u64, x: &u8| (v << 8) | u64::from(*x);
    if big_endian {
        b.iter().fold(0, fold)
    } else {
        b.iter().rev().fold(0, fold)
    }
}
