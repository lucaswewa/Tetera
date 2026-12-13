//! PNG (P1.19c), written and read without a dependency: grey, RGB, or RGB and how opaque each
//! pixel is (P4.08b), 8 or 16 bits a sample, its image data zlib-wrapped deflate in stored
//! blocks, uncompressed. From PNG's specification (ISO/IEC 15948:2004: the chunks, IHDR, filter
//! type 0, the CRC), and zlib's and deflate's (RFC 1950, its header and Adler-32; RFC 1951
//! §3.2.4, stored blocks). The reader reads what the writer writes: stored blocks, and rows
//! unfiltered.

use crate::dataset::Samples;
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

/// A PNG read back: its size, its channels and its samples.
#[derive(Debug, Clone, PartialEq)]
pub struct Decoded {
    /// Its width.
    pub width: u32,
    /// Its height.
    pub height: u32,
    /// Its channels: 1 grey, 3 RGB, 4 RGB and how opaque.
    pub channels: u8,
    /// Its samples, row by row, interleaved.
    pub samples: Samples,
}

/// `png` read back, as [`encode`] writes it: each chunk's CRC checked, the image data's
/// stored blocks and Adler-32 too.
pub fn decode(png: &[u8]) -> Result<Decoded> {
    let bad = |what: &str| Error::invalid_argument(format!("a PNG: {what}"));
    let rest = png
        .strip_prefix(SIGNATURE)
        .ok_or_else(|| bad("no signature"))?;
    let mut at = 0;
    let (mut header, mut z) = (None, Vec::new());
    loop {
        let len = rest.get(at..at + 4).ok_or_else(|| bad("cut short"))?;
        let len = u32::from_be_bytes(len.try_into().expect("4 bytes")) as usize;
        let kind = rest.get(at + 4..at + 8).ok_or_else(|| bad("cut short"))?;
        let data = rest
            .get(at + 8..at + 8 + len)
            .ok_or_else(|| bad("cut short"))?;
        let crc = rest
            .get(at + 8 + len..at + 12 + len)
            .ok_or_else(|| bad("cut short"))?;
        if crc32(&[kind, data]).to_be_bytes() != crc {
            return Err(bad(&format!(
                "chunk {} fails its CRC",
                String::from_utf8_lossy(kind)
            )));
        }
        match kind {
            b"IHDR" => header = Some(data.to_vec()),
            b"IDAT" => z.extend_from_slice(data),
            b"IEND" => break,
            _ => {}
        }
        at += 12 + len;
    }
    let h = header.ok_or_else(|| bad("no IHDR"))?;
    let width = u32::from_be_bytes(h[0..4].try_into().expect("4 bytes"));
    let height = u32::from_be_bytes(h[4..8].try_into().expect("4 bytes"));
    let (depth, colour) = (h[8], h[9]);
    let channels = match colour {
        0 => 1,
        2 => 3,
        6 => 4,
        _ => return Err(bad("neither grey nor RGB")),
    };
    if !matches!(depth, 8 | 16) || h[10..13] != [0, 0, 0] {
        return Err(bad("not 8 or 16 bits, or interlaced"));
    }
    // zlib's header: deflate, and its check (RFC 1950 §2.2); then its stored blocks.
    let Some(&[cmf, flg]) = z.get(..2) else {
        return Err(bad("not zlib"));
    };
    if cmf & 0x0F != 8 || u16::from_be_bytes([cmf, flg]) % 31 != 0 {
        return Err(bad("not zlib"));
    }
    let mut raw = Vec::new();
    let mut p = 2;
    loop {
        let Some(&[head, l0, l1, n0, n1]) = z.get(p..p + 5) else {
            return Err(bad("its data cut short"));
        };
        if head & 0b110 != 0 {
            return Err(bad("compressed blocks, which this reader doesn't read"));
        }
        let len = u16::from_le_bytes([l0, l1]);
        let nlen = u16::from_le_bytes([n0, n1]);
        if len != !nlen {
            return Err(bad("a stored block's length fails its check"));
        }
        let block = z
            .get(p + 5..p + 5 + usize::from(len))
            .ok_or_else(|| bad("its data cut short"))?;
        raw.extend_from_slice(block);
        p += 5 + usize::from(len);
        if head & 1 == 1 {
            break;
        }
    }
    let adler = z.get(p..p + 4).ok_or_else(|| bad("no Adler-32"))?;
    if adler32(&raw).to_be_bytes() != adler {
        return Err(bad("its data fails Adler-32"));
    }
    let bytes = usize::from(depth / 8);
    let row = width as usize * channels * bytes;
    if raw.len() != (row + 1) * height as usize {
        return Err(bad("its rows' bytes don't make its size"));
    }
    let mut out = Vec::with_capacity(row * height as usize);
    for r in raw.chunks(row + 1) {
        if r[0] != 0 {
            return Err(bad("a filtered row, which this reader doesn't read"));
        }
        out.extend_from_slice(&r[1..]);
    }
    let samples = if bytes == 1 {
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
        width,
        height,
        channels: channels as u8,
        samples,
    })
}
