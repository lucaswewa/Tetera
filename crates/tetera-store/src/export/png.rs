//! PNG (P1.19c), written without a dependency: grey, RGB, or RGB and how opaque each pixel is
//! (P4.08b), 8 or 16 bits a sample, its image data zlib-wrapped deflate in stored blocks,
//! uncompressed. From PNG's specification (ISO/IEC 15948:2004: the chunks, IHDR, filter type 0,
//! the CRC), and zlib's and deflate's (RFC 1950, its header and Adler-32; RFC 1951 §3.2.4,
//! stored blocks).
//!
//! Read (P4.08c) as other programs write it too: its image data inflated through `flate2`,
//! which checks Adler-32; each row's filter undone, None, Sub, Up, Average or Paeth (§9.2 to
//! §9.4); grey, grey and alpha, RGB, or RGB and alpha, 8 or 16 bits; and the pixel's size from
//! `pHYs` when it is in metres (§11.3.5.3). A palette, other depths and interlacing are refused.

use crate::dataset::Samples;
use std::io::Read;
use tetera_core::{Error, Result};

const SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";

/// The CRC-32 of PNG's chunks (ISO 3309; PNG Annex D): the polynomial 0xEDB88320, reflected.
pub(crate) fn crc32(parts: &[&[u8]]) -> u32 {
    let table: Vec<u32> = (0..256u32)
        .map(|n| {
            (0..8).fold(n, |c, _| {
                if c & 1 == 1 {
                    0xEDB8_8320 ^ (c >> 1)
                } else {
                    c >> 1
                }
            })
        })
        .collect();
    let mut c = 0xFFFF_FFFFu32;
    for b in parts.iter().flat_map(|p| p.iter()) {
        c = table[((c ^ u32::from(*b)) & 0xFF) as usize] ^ (c >> 8);
    }
    c ^ 0xFFFF_FFFF
}

/// Adler-32 (RFC 1950 §8.2).
pub(crate) fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for chunk in data.chunks(5_552) {
        for &x in chunk {
            a += u32::from(x);
            b += a;
        }
        a %= 65_521;
        b %= 65_521;
    }
    (b << 16) | a
}

/// A PNG of `samples`, `width` × `height` pixels of `channels`, 1 grey, 3 RGB or 4 RGB and how
/// opaque, row by row, interleaved: 8 bits a sample, or 16, big-endian as PNG has them.
pub fn encode(width: u32, height: u32, channels: u8, samples: &Samples) -> Result<Vec<u8>> {
    let pixels = width as usize * height as usize * usize::from(channels);
    if !matches!(channels, 1 | 3 | 4) || samples.len() != pixels || width == 0 || height == 0 {
        return Err(Error::invalid_argument(format!(
            "a PNG of {width} × {height} × {channels} from {} samples",
            samples.len()
        )));
    }
    let bytes = samples.bytes();
    // Each row, its filter type 0 first.
    let mut raw = Vec::new();
    for y in 0..height as usize {
        raw.push(0);
        let at = y * width as usize * usize::from(channels);
        let n = width as usize * usize::from(channels);
        match samples {
            Samples::U8(v) => raw.extend_from_slice(&v[at..at + n]),
            Samples::U16(v) => v[at..at + n]
                .iter()
                .for_each(|x| raw.extend_from_slice(&x.to_be_bytes())),
        }
    }
    // zlib: its header (deflate, a 32K window, no dictionary, checked), stored blocks of up
    // to 65,535 bytes, the last marked, and Adler-32.
    let mut z = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(65_535).collect();
    for (k, block) in blocks.iter().enumerate() {
        z.push(u8::from(k + 1 == blocks.len()));
        let len = block.len() as u16;
        z.extend_from_slice(&len.to_le_bytes());
        z.extend_from_slice(&(!len).to_le_bytes());
        z.extend_from_slice(block);
    }
    z.extend_from_slice(&adler32(&raw).to_be_bytes());
    let mut header = width.to_be_bytes().to_vec();
    header.extend_from_slice(&height.to_be_bytes());
    let colour = match channels {
        3 => 2,
        4 => 6,
        _ => 0,
    };
    header.extend_from_slice(&[(bytes * 8) as u8, colour, 0, 0, 0]);
    let mut png = SIGNATURE.to_vec();
    for (kind, data) in [
        (b"IHDR", &header[..]),
        (b"IDAT", &z[..]),
        (b"IEND", &[][..]),
    ] {
        png.extend_from_slice(&(data.len() as u32).to_be_bytes());
        png.extend_from_slice(kind);
        png.extend_from_slice(data);
        png.extend_from_slice(&crc32(&[kind, data]).to_be_bytes());
    }
    Ok(png)
}

/// The most bytes a picture read holds, unpacked: 1 GiB, ten times a full frame of the MIChrome
/// 20 at 16 bits, so that a file can't ask for more memory than a frame's (P4.08c).
pub const MOST_BYTES: usize = 1 << 30;

/// A PNG read back: its size, its channels and its samples.
#[derive(Debug, Clone, PartialEq)]
pub struct Decoded {
    /// Its width.
    pub width: u32,
    /// Its height.
    pub height: u32,
    /// Its channels: 1 grey, 2 grey and how opaque, 3 RGB, 4 RGB and how opaque.
    pub channels: u8,
    /// Its samples, row by row, interleaved.
    pub samples: Samples,
    /// Its pixels a metre, from `pHYs` in metres, across; none when it says no unit, or has
    /// none.
    pub per_m: Option<f64>,
}

/// `png` read back: see [`read`].
pub fn decode(png: &[u8]) -> Result<Decoded> {
    read(png)
}

/// A PNG read from `r`, chunk by chunk: each chunk's CRC checked; IHDR first, and the image
/// data no larger than its rows could compress to, so that it holds no more in memory than
/// the picture and its data; the data inflated, its Adler-32 checked, and each row's filter
/// undone.
pub fn read(mut r: impl Read) -> Result<Decoded> {
    let bad = |what: &str| Error::invalid_argument(format!("a PNG: {what}"));
    let mut signature = [0u8; 8];
    r.read_exact(&mut signature)
        .map_err(|_| bad("no signature"))?;
    if &signature != SIGNATURE {
        return Err(bad("no signature"));
    }
    let (mut header, mut z, mut per_m) = (None::<Header>, Vec::new(), None);
    loop {
        let mut head = [0u8; 8];
        r.read_exact(&mut head).map_err(|_| bad("cut short"))?;
        let len = u32::from_be_bytes(head[..4].try_into().expect("4 bytes")) as usize;
        let kind: [u8; 4] = head[4..].try_into().expect("4 bytes");
        // The image data, all its chunks together, no more than its rows could compress to;
        // another chunk, a profile or a text, a mebibyte, and not kept.
        let most = match (&kind, &header) {
            (b"IDAT", Some(h)) => h.most_z.saturating_sub(z.len()),
            _ => 1 << 20,
        };
        if len > most {
            return Err(bad(&format!(
                "chunk {} of {len} bytes, more than its picture takes",
                String::from_utf8_lossy(&kind)
            )));
        }
        let mut data = vec![0; len + 4];
        r.read_exact(&mut data).map_err(|_| bad("cut short"))?;
        let crc = data.split_off(len);
        if crc32(&[&kind, &data]).to_be_bytes()[..] != crc[..] {
            return Err(bad(&format!(
                "chunk {} fails its CRC",
                String::from_utf8_lossy(&kind)
            )));
        }
        match (&kind, &header) {
            (b"IHDR", None) => header = Some(Header::read(&data)?),
            (_, None) => return Err(bad("no IHDR first")),
            (b"IDAT", Some(_)) => z.extend_from_slice(&data),
            (b"pHYs", Some(_)) if data.len() == 9 && data[8] == 1 => {
                let x = u32::from_be_bytes(data[..4].try_into().expect("4 bytes"));
                per_m = (x > 0).then_some(f64::from(x));
            }
            (b"IEND", Some(_)) => break,
            _ => {}
        }
    }
    let h = header.expect("read first");
    // zlib's header: deflate, and its check (RFC 1950 §2.2).
    match z.get(..2) {
        Some(&[cmf, flg]) if cmf & 0x0F == 8 && u16::from_be_bytes([cmf, flg]) % 31 == 0 => {}
        _ => return Err(bad("not zlib")),
    }
    let row = h.row_bytes();
    let wanted = (row + 1) * h.height as usize;
    let mut raw = Vec::with_capacity(wanted);
    flate2::read::ZlibDecoder::new(&z[..])
        .take(wanted as u64 + 1)
        .read_to_end(&mut raw)
        .map_err(|e| bad(&format!("its data won't inflate: {e}")))?;
    if raw.len() != wanted {
        return Err(bad("its rows' bytes don't make its size"));
    }
    let out = unfilter(&raw, row, h.pixel_bytes()).map_err(|e| bad(&e))?;
    let samples = if h.depth == 8 {
        Samples::U8(out)
    } else {
        Samples::U16(
            out.as_chunks::<2>()
                .0
                .iter()
                .map(|b| u16::from_be_bytes(*b))
                .collect(),
        )
    };
    Ok(Decoded {
        width: h.width,
        height: h.height,
        channels: h.channels,
        samples,
        per_m,
    })
}

/// What IHDR says, checked.
struct Header {
    width: u32,
    height: u32,
    depth: u8,
    channels: u8,
    /// The most image data its rows could compress to: at worst 9 bits a byte, a fixed Huffman
    /// code's longest literal (RFC 1951 §3.2.6), and 5 bytes a block of 65,535, a stored
    /// block's header; and zlib's 6.
    most_z: usize,
}

impl Header {
    fn read(h: &[u8]) -> Result<Self> {
        let bad = |what: String| Error::invalid_argument(format!("a PNG: {what}"));
        if h.len() != 13 {
            return Err(bad(format!("an IHDR of {} bytes", h.len())));
        }
        let width = u32::from_be_bytes(h[0..4].try_into().expect("4 bytes"));
        let height = u32::from_be_bytes(h[4..8].try_into().expect("4 bytes"));
        let (depth, colour) = (h[8], h[9]);
        let channels = match colour {
            0 => 1,
            4 => 2,
            2 => 3,
            6 => 4,
            3 => return Err(bad("a palette's, which isn't read".into())),
            _ => return Err(bad(format!("colour type {colour}"))),
        };
        if !matches!(depth, 8 | 16) {
            return Err(bad(format!(
                "{depth} bits a sample, where 8 or 16 bits are read"
            )));
        }
        if h[10] != 0 || h[11] != 0 {
            return Err(bad("compression or filtering of another method".into()));
        }
        if h[12] != 0 {
            return Err(bad("interlaced, which isn't read".into()));
        }
        let bytes = (width as usize)
            .checked_mul(height as usize)
            .and_then(|n| n.checked_mul(usize::from(channels) * usize::from(depth / 8)));
        if width == 0 || height == 0 || bytes.is_none_or(|b| b > MOST_BYTES) {
            return Err(bad(format!(
                "{width} × {height} × {channels} samples of {depth} bits, beyond {MOST_BYTES} bytes"
            )));
        }
        let raw = bytes.expect("checked") + height as usize;
        Ok(Self {
            width,
            height,
            depth,
            channels,
            most_z: raw + raw.div_ceil(8) + raw.div_ceil(65_535) * 5 + 6,
        })
    }

    /// A pixel's bytes, at least one (§9.2's `bpp`).
    fn pixel_bytes(&self) -> usize {
        usize::from(self.channels) * usize::from(self.depth / 8)
    }

    /// A row's bytes, without its filter's.
    fn row_bytes(&self) -> usize {
        self.width as usize * self.pixel_bytes()
    }
}

/// `raw`'s rows, each of `row` bytes after its filter's type, unfiltered (§9.2): each byte
/// less its predictor from the pixel `bpp` bytes before, the row above, or both.
fn unfilter(raw: &[u8], row: usize, bpp: usize) -> std::result::Result<Vec<u8>, String> {
    let rows = raw.len() / (row + 1);
    let mut out = vec![0u8; row * rows];
    for (y, line) in raw.chunks(row + 1).enumerate() {
        let (done, rest) = out.split_at_mut(y * row);
        let prior: &[u8] = if y == 0 { &[] } else { &done[(y - 1) * row..] };
        let cur = &mut rest[..row];
        cur.copy_from_slice(&line[1..]);
        let up = |x: usize| prior.get(x).copied().unwrap_or(0);
        match line[0] {
            0 => {}
            1 => (bpp..row).for_each(|x| cur[x] = cur[x].wrapping_add(cur[x - bpp])),
            2 => (0..row).for_each(|x| cur[x] = cur[x].wrapping_add(up(x))),
            3 => {
                for x in 0..row {
                    let left = if x >= bpp { cur[x - bpp] } else { 0 };
                    let mean = ((u16::from(left) + u16::from(up(x))) / 2) as u8;
                    cur[x] = cur[x].wrapping_add(mean);
                }
            }
            4 => {
                for x in 0..row {
                    let (a, c) = if x >= bpp {
                        (cur[x - bpp], up(x - bpp))
                    } else {
                        (0, 0)
                    };
                    cur[x] = cur[x].wrapping_add(paeth(a, up(x), c));
                }
            }
            other => return Err(format!("row {y}'s filter, type {other}")),
        }
    }
    Ok(out)
}

/// Paeth's predictor (§9.4): of the pixel left, above, and above left, the one nearest to
/// left plus above less above left, in that order when they tie.
fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = i16::from(a) + i16::from(b) - i16::from(c);
    let (pa, pb, pc) = (
        (p - i16::from(a)).abs(),
        (p - i16::from(b)).abs(),
        (p - i16::from(c)).abs(),
    );
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}
