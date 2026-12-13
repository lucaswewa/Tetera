//! Import: PNG as other programs write it, each filter, compressed, grey to RGB and how opaque,
//! its pixels' size; TIFF in either byte order, Deflate's or not, with the predictor or not,
//! its resolution's units, pages of reduced resolution left out, and what it refuses; JPEG grey
//! or colour; and the store's import: a dataset of a picture's frames, what export writes read
//! back pixel for pixel, and what is refused or stopped leaving nothing.

use super::*;
use crate::Store;
use crate::export::ExportFormat;
use crate::export::png::{self, crc32};
use crate::export::tiff::TiffReader;
use crate::tests::Scratch;
use flate2::Compression;
use flate2::write::ZlibEncoder;
use std::io::Write;
use tetera_core::ErrorKind;
use tetera_core::frame::meta::FrameMeta;

/// `n` samples of 8 bits or 16, rough, so that each filter and the predictor change them.
fn rough(n: usize, wide: bool, seed: u64) -> Samples {
    let v = (0..n as u64).map(|i| (i.wrapping_mul(2_654_435_761) ^ (seed * 40_503)) >> 5);
    if wide {
        Samples::U16(v.map(|x| x as u16).collect())
    } else {
        Samples::U8(v.map(|x| x as u8).collect())
    }
}

fn zlib(data: &[u8], level: u32) -> Vec<u8> {
    let mut z = ZlibEncoder::new(Vec::new(), Compression::new(level));
    z.write_all(data).unwrap();
    z.finish().unwrap()
}

/// Paeth's predictor, as PNG's §9.4 gives it.
fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = i32::from(a) + i32::from(b) - i32::from(c);
    let (pa, pb, pc) = (
        (p - i32::from(a)).abs(),
        (p - i32::from(b)).abs(),
        (p - i32::from(c)).abs(),
    );
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

/// A PNG of `chunks` after its signature, each with its length and CRC.
fn chunked(chunks: &[([u8; 4], Vec<u8>)]) -> Vec<u8> {
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    for (kind, data) in chunks {
        out.extend((data.len() as u32).to_be_bytes());
        out.extend(kind);
        out.extend(data);
        out.extend(crc32(&[kind, data]).to_be_bytes());
    }
    out
}

/// A PNG as another program might write it: row `y` filtered by `filter(y)`, compressed at
/// `level`, `extra` chunks after IHDR, and its data split in two IDATs.
fn png_of(
    width: u32,
    channels: u8,
    samples: &Samples,
    filter: impl Fn(usize) -> u8,
    level: u32,
    extra: &[([u8; 4], Vec<u8>)],
) -> Vec<u8> {
    let (depth, raw): (u8, Vec<u8>) = match samples {
        Samples::U8(v) => (8, v.clone()),
        Samples::U16(v) => (16, v.iter().flat_map(|x| x.to_be_bytes()).collect()),
    };
    let bpp = usize::from(channels) * usize::from(depth / 8);
    let row = width as usize * bpp;
    let height = raw.len() / row;
    let mut filtered = Vec::new();
    for y in 0..height {
        let f = filter(y);
        filtered.push(f);
        let cur = &raw[y * row..(y + 1) * row];
        let prior = (y > 0).then(|| &raw[(y - 1) * row..y * row]);
        for x in 0..row {
            let a = if x >= bpp { cur[x - bpp] } else { 0 };
            let b = prior.map_or(0, |p| p[x]);
            let c = if x >= bpp {
                prior.map_or(0, |p| p[x - bpp])
            } else {
                0
            };
            let predicted = match f {
                1 => a,
                2 => b,
                3 => ((u16::from(a) + u16::from(b)) / 2) as u8,
                4 => paeth(a, b, c),
                _ => 0,
            };
            filtered.push(cur[x].wrapping_sub(predicted));
        }
    }
    let z = zlib(&filtered, level);
    let colour = match channels {
        1 => 0,
        2 => 4,
        3 => 2,
        _ => 6,
    };
    let mut ihdr = width.to_be_bytes().to_vec();
    ihdr.extend((height as u32).to_be_bytes());
    ihdr.extend([depth, colour, 0, 0, 0]);
    let mut chunks = vec![(*b"IHDR", ihdr)];
    chunks.extend(extra.iter().cloned());
    let half = z.len() / 2;
    chunks.push((*b"IDAT", z[..half].to_vec()));
    chunks.push((*b"IDAT", z[half..].to_vec()));
    chunks.push((*b"IEND", Vec::new()));
    chunked(&chunks)
}

/// A `pHYs` chunk of `per` pixels a unit across, one more down, in `unit`: 1, the metre.
fn phys(per: u32, unit: u8) -> ([u8; 4], Vec<u8>) {
    let mut d = per.to_be_bytes().to_vec();
    d.extend((per + 1).to_be_bytes());
    d.push(unit);
    (*b"pHYs", d)
}

const SHORT: u16 = 3;
const LONG: u16 = 4;
const RATIONAL: u16 = 5;

/// How a TIFF is written.
#[derive(Clone, Copy)]
struct Way {
    big_endian: bool,
    compression: u16,
    predictor: u16,
}

const PLAIN: Way = Way {
    big_endian: false,
    compression: 1,
    predictor: 1,
};

/// A TIFF page: its width, its samples a pixel, its photometric interpretation, its samples,
/// and fields besides, which replace those of their tags.
struct Sheet<'a> {
    width: u32,
    channels: u16,
    photometric: u16,
    samples: &'a Samples,
    fields: Vec<(u16, u16, Vec<u64>)>,
}

impl<'a> Sheet<'a> {
    fn grey(width: u32, samples: &'a Samples) -> Self {
        Self {
            width,
            channels: 1,
            photometric: 1,
            samples,
            fields: Vec::new(),
        }
    }

    fn rgb(width: u32, samples: &'a Samples) -> Self {
        Self {
            width,
            channels: 3,
            photometric: 2,
            samples,
            fields: Vec::new(),
        }
    }

    fn with(mut self, tag: u16, kind: u16, values: &[u64]) -> Self {
        self.fields.push((tag, kind, values.to_vec()));
        self
    }
}

/// A classic TIFF of `sheets` as another program might write it, `way`: strips of two rows,
/// each page's strips, then its values, then its directory.
fn tiff_of(sheets: &[Sheet], way: Way) -> Vec<u8> {
    let be = way.big_endian;
    let b16 = |x: u16| if be { x.to_be_bytes() } else { x.to_le_bytes() };
    let b32 = |x: u32| if be { x.to_be_bytes() } else { x.to_le_bytes() };
    let mut out = if be {
        b"MM\0*".to_vec()
    } else {
        b"II*\0".to_vec()
    };
    out.extend([0; 4]);
    let mut link = 4;
    for sheet in sheets {
        let channels = usize::from(sheet.channels);
        let row = sheet.width as usize * channels;
        let (bits, mask, mut v): (u16, u16, Vec<u16>) = match sheet.samples {
            Samples::U8(v) => (8, 0xFF, v.iter().map(|&x| u16::from(x)).collect()),
            Samples::U16(v) => (16, 0xFFFF, v.clone()),
        };
        let height = (v.len() / row) as u32;
        if way.predictor == 2 {
            for line in v.chunks_mut(row) {
                for x in (channels..row).rev() {
                    line[x] = line[x].wrapping_sub(line[x - channels]) & mask;
                }
            }
        }
        let bytes: Vec<u8> = if bits == 8 {
            v.iter().map(|&x| x as u8).collect()
        } else {
            v.iter().flat_map(|&x| b16(x)).collect()
        };
        let (mut offsets, mut sizes) = (Vec::new(), Vec::new());
        for strip in bytes.chunks(row * usize::from(bits / 8) * 2) {
            let data = if way.compression == 1 {
                strip.to_vec()
            } else {
                zlib(strip, 6)
            };
            if out.len() % 2 == 1 {
                out.push(0);
            }
            offsets.push(out.len() as u64);
            sizes.push(data.len() as u64);
            out.extend(data);
        }
        let mut fields: Vec<(u16, u16, Vec<u64>)> = vec![
            (256, LONG, vec![u64::from(sheet.width)]),
            (257, LONG, vec![u64::from(height)]),
            (258, SHORT, vec![u64::from(bits); channels]),
            (259, SHORT, vec![u64::from(way.compression)]),
            (262, SHORT, vec![u64::from(sheet.photometric)]),
            (273, LONG, offsets),
            (277, SHORT, vec![channels as u64]),
            (278, LONG, vec![2]),
            (279, LONG, sizes),
            (284, SHORT, vec![1]),
            (317, SHORT, vec![u64::from(way.predictor)]),
        ];
        for (tag, kind, values) in &sheet.fields {
            fields.retain(|f| f.0 != *tag);
            fields.push((*tag, *kind, values.clone()));
        }
        fields.sort_by_key(|f| f.0);
        // Each value: its count, and its bytes, out of line past 4.
        let mut entries = Vec::new();
        for (tag, kind, values) in &fields {
            let data: Vec<u8> = match *kind {
                SHORT => values.iter().flat_map(|&x| b16(x as u16)).collect(),
                _ => values.iter().flat_map(|&x| b32(x as u32)).collect(),
            };
            let count = if *kind == RATIONAL {
                values.len() / 2
            } else {
                values.len()
            };
            let value = if data.len() <= 4 {
                let mut inline = data.clone();
                inline.resize(4, 0);
                inline
            } else {
                if out.len() % 2 == 1 {
                    out.push(0);
                }
                let at = out.len() as u32;
                out.extend(&data);
                b32(at).to_vec()
            };
            entries.push((*tag, *kind, count as u32, value));
        }
        if out.len() % 2 == 1 {
            out.push(0);
        }
        let at = out.len() as u32;
        out[link..link + 4].copy_from_slice(&b32(at));
        out.extend(b16(entries.len() as u16));
        for (tag, kind, count, value) in entries {
            out.extend(b16(tag));
            out.extend(b16(kind));
            out.extend(b32(count));
            out.extend(value);
        }
        link = out.len();
        out.extend([0; 4]);
    }
    out
}

/// A TIFF's pages read back.
fn pages_of(scratch: &Scratch, bytes: &[u8]) -> tetera_core::Result<(TiffReader, Vec<Samples>)> {
    let path = scratch.0.join("read.tif");
    std::fs::write(&path, bytes).unwrap();
    let mut r = TiffReader::open(&path)?;
    let pages = (0..r.pages.len())
        .map(|i| r.read(i))
        .collect::<tetera_core::Result<_>>()?;
    Ok((r, pages))
}

#[test]
fn a_png_reads_back_through_each_filter_grey_to_rgb_and_how_opaque_at_8_and_16_bits() {
    // 13 wide, so that a pixel's bytes don't divide a row's evenly; 7 high, so that each row's
    // filter has one above it.
    let (width, height) = (13u32, 7usize);
    // Each row's filter the same, then each row's another.
    let filters: [&dyn Fn(usize) -> u8; 6] =
        [&|_| 0, &|_| 1, &|_| 2, &|_| 3, &|_| 4, &|y| (y % 5) as u8];
    for channels in 1..=4u8 {
        for wide in [false, true] {
            let samples = rough(width as usize * height * usize::from(channels), wide, 3);
            for (k, filter) in filters.iter().enumerate() {
                for level in [0, 6, 9] {
                    let bytes = png_of(width, channels, &samples, filter, level, &[]);
                    let p = png::decode(&bytes).unwrap();
                    let what =
                        format!("{channels} channels, wide {wide}, filters {k}, level {level}");
                    assert_eq!((p.width, p.height as usize), (width, height), "{what}");
                    assert_eq!(p.channels, channels, "{what}");
                    assert_eq!(p.samples, samples, "{what}");
                    assert_eq!(p.per_m, None, "{what}");
                }
            }
        }
    }
    // Taller than its rows are wide.
    let tall = rough(2 * 9, false, 4);
    let p = png::decode(&png_of(2, 1, &tall, |y| (y % 5) as u8, 6, &[])).unwrap();
    assert_eq!((p.width, p.height, p.samples), (2, 9, tall));
}

#[test]
fn a_pngs_pixels_size_is_from_phys_in_metres_and_none_without_a_unit() {
    let samples = rough(4 * 3, false, 1);
    let read = |extra: &[([u8; 4], Vec<u8>)]| {
        png::decode(&png_of(4, 1, &samples, |_| 0, 6, extra))
            .unwrap()
            .per_m
    };
    // 2,000,000 pixels a metre across: half a micrometre each.
    assert_eq!(read(&[phys(2_000_000, 1)]), Some(2_000_000.0));
    assert_eq!(read(&[phys(2_000_000, 0)]), None);
    assert_eq!(read(&[phys(0, 1)]), None);
    // A profile of more than its picture's bytes, and a text, read past.
    let profile = (*b"iCCP", vec![7; 3_000]);
    let text = (*b"tEXt", b"Software\0another program".to_vec());
    assert_eq!(read(&[profile, text, phys(4_000, 1)]), Some(4_000.0));
}

#[test]
fn a_png_of_a_palette_a_filter_unknown_too_much_data_or_ihdr_late_is_refused() {
    let samples = rough(6 * 4, false, 2);
    let good = png_of(6, 1, &samples, |_| 1, 6, &[]);
    assert!(png::decode(&good).is_ok());
    let refused = |bytes: &[u8], says: &str| {
        let e = png::decode(bytes).unwrap_err();
        assert_eq!(e.kind(), ErrorKind::InvalidArgument);
        assert!(e.to_string().contains(says), "{e}\nnot: {says}");
    };
    let ihdr = |width: u32, height: u32, depth: u8, colour: u8| {
        let mut d = width.to_be_bytes().to_vec();
        d.extend(height.to_be_bytes());
        d.extend([depth, colour, 0, 0, 0]);
        (*b"IHDR", d)
    };
    let end = (*b"IEND", Vec::new());
    // A palette's.
    refused(&chunked(&[ihdr(6, 4, 8, 3), end.clone()]), "palette");
    // A row whose filter is of type 5.
    let mut rows = Vec::new();
    for y in 0..4 {
        rows.push(if y == 2 { 5 } else { 0 });
        rows.extend([0u8; 6]);
    }
    let idat = |raw: &[u8]| (*b"IDAT", zlib(raw, 6));
    refused(
        &chunked(&[ihdr(6, 4, 8, 0), idat(&rows), end.clone()]),
        "row 2's filter, type 5",
    );
    // A row more than its height.
    let mut more = rows.clone();
    more[14] = 0;
    more.extend([0u8; 7]);
    refused(
        &chunked(&[ihdr(6, 4, 8, 0), idat(&more), end.clone()]),
        "rows' bytes",
    );
    // Data before IHDR.
    refused(
        &chunked(&[idat(&rows), ihdr(6, 4, 8, 0), end.clone()]),
        "no IHDR first",
    );
    // A picture beyond a gibibyte, and an image's data beyond what it could take.
    refused(
        &chunked(&[ihdr(40_000, 40_000, 8, 0), end.clone()]),
        "beyond",
    );
    let flood = (*b"IDAT", vec![0; 2 << 20]);
    refused(
        &chunked(&[ihdr(6, 4, 8, 0), flood, end.clone()]),
        "more than its picture takes",
    );
    // Its image data together: 4 rows of 7 bytes could compress to 28 + 4 + 5 + 6 bytes.
    let data = |sizes: &[usize]| {
        let mut chunks = vec![ihdr(6, 4, 8, 0)];
        chunks.extend(sizes.iter().map(|&n| (*b"IDAT", vec![0; n])));
        chunks.push(end.clone());
        chunked(&chunks)
    };
    let past = |bytes: &[u8]| {
        png::decode(bytes)
            .unwrap_err()
            .to_string()
            .contains("more than its picture takes")
    };
    assert!(!past(&data(&[43])), "at the bound");
    assert!(past(&data(&[44])), "past it");
    assert!(!past(&data(&[20, 23])), "at the bound, in two");
    assert!(past(&data(&[20, 24])), "past it, in two");
    assert!(past(&data(&[40, 40, 40])), "chunks each under the bound");
    // The header's bounds: a gibibyte of samples, and no side of nothing.
    let beyond = |bytes: &[u8]| {
        png::decode(bytes)
            .unwrap_err()
            .to_string()
            .contains("beyond")
    };
    assert!(!beyond(&chunked(&[
        ihdr(16_384, 32_768, 16, 0),
        end.clone()
    ])));
    assert!(beyond(&chunked(&[
        ihdr(16_384, 32_769, 16, 0),
        end.clone()
    ])));
    refused(
        &chunked(&[ihdr(0, 4, 8, 0), end.clone()]),
        "0 × 4 × 1 samples",
    );
    refused(
        &chunked(&[ihdr(6, 0, 8, 0), end.clone()]),
        "6 × 0 × 1 samples",
    );
    for at in [10, 11] {
        let (kind, mut d) = ihdr(6, 4, 8, 0);
        d[at] = 1;
        refused(&chunked(&[(kind, d), end.clone()]), "of another method");
    }
    // Another chunk, a text, up to a mebibyte where the picture takes less.
    let text = |n: usize| (*b"tEXt", vec![b'x'; n]);
    assert!(png::decode(&png_of(6, 1, &samples, |_| 1, 6, &[text(1 << 20)])).is_ok());
    refused(
        &png_of(6, 1, &samples, |_| 1, 6, &[text((1 << 20) + 1)]),
        "chunk tEXt of 1048577 bytes, more than its picture takes",
    );
    // Cut short.
    refused(&good[..good.len() - 6], "cut short");
}

#[test]
fn a_pixels_size_keeps_nine_significant_figures_however_large() {
    assert_eq!(significant(0.120_000_000_048), 0.12);
    assert_eq!(significant(123.456_789_012_3), 123.456_789);
    assert_eq!(significant(0.000_123_456_789_012), 0.000_123_456_789);
    assert_eq!(significant(6.5), 6.5);
}

#[test]
fn a_tiff_reads_back_in_either_order_compressed_or_not_with_the_predictor_or_not() {
    let scratch = Scratch::new();
    let (width, height) = (11u32, 5usize);
    for big_endian in [false, true] {
        for compression in [1u16, 8, 32_946] {
            for predictor in [1u16, 2] {
                let way = Way {
                    big_endian,
                    compression,
                    predictor,
                };
                for wide in [false, true] {
                    let grey = rough(width as usize * height, wide, 4);
                    let rgb = rough(width as usize * height * 3, wide, 5);
                    let again = rough(width as usize * height, wide, 6);
                    let bytes = tiff_of(
                        &[
                            Sheet::grey(width, &grey),
                            Sheet::rgb(width, &rgb),
                            Sheet::grey(width, &again),
                        ],
                        way,
                    );
                    let what = format!(
                        "big-endian {big_endian}, compression {compression}, predictor {predictor}, wide {wide}"
                    );
                    let (r, pages) = pages_of(&scratch, &bytes).expect(&what);
                    assert_eq!(r.big_endian, big_endian, "{what}");
                    assert_eq!(pages, [grey.clone(), rgb, again], "{what}");
                    assert_eq!(
                        (r.pages[1].width, r.pages[1].height, r.pages[1].channels),
                        (width, height as u32, 3),
                        "{what}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_tiffs_resolution_is_read_in_inches_or_centimetres_and_none_without_a_unit() {
    let scratch = Scratch::new();
    let samples = rough(4 * 2, false, 7);
    let per_cm = |fields: &[(u16, u16, &[u64])]| {
        let mut sheet = Sheet::grey(4, &samples);
        for (tag, kind, values) in fields {
            sheet = sheet.with(*tag, *kind, values);
        }
        let (r, _) = pages_of(&scratch, &tiff_of(&[sheet], PLAIN)).unwrap();
        r.pages[0].per_cm
    };
    // 25,400 pixels an inch, a micrometre each, in inches said, and in inches as the default.
    let inch: &[u64] = &[50_800, 2];
    assert_eq!(
        per_cm(&[(282, RATIONAL, inch), (296, SHORT, &[2])]),
        Some(10_000.0)
    );
    assert_eq!(per_cm(&[(282, RATIONAL, inch)]), Some(10_000.0));
    assert_eq!(
        per_cm(&[(282, RATIONAL, &[20_000, 1]), (296, SHORT, &[3])]),
        Some(20_000.0)
    );
    assert_eq!(per_cm(&[(282, RATIONAL, inch), (296, SHORT, &[1])]), None);
    assert_eq!(
        per_cm(&[(282, RATIONAL, &[0, 1]), (296, SHORT, &[3])]),
        None
    );
    assert_eq!(
        per_cm(&[(282, RATIONAL, &[5, 0]), (296, SHORT, &[3])]),
        None
    );
    assert_eq!(per_cm(&[(296, SHORT, &[3])]), None);
    // A resolution that isn't a rational: not read.
    assert_eq!(per_cm(&[(282, LONG, &[300]), (296, SHORT, &[2])]), None);
}

#[test]
fn a_tiffs_pages_of_reduced_resolution_are_left_out_and_tiles_planes_or_lzw_refused() {
    let scratch = Scratch::new();
    let (a, b, small) = (
        rough(8 * 4, false, 8),
        rough(8 * 4, false, 9),
        rough(4 * 2, false, 10),
    );
    let bytes = tiff_of(
        &[
            Sheet::grey(8, &a),
            Sheet::grey(4, &small).with(254, LONG, &[1]),
            Sheet::grey(8, &b),
        ],
        PLAIN,
    );
    let (r, pages) = pages_of(&scratch, &bytes).unwrap();
    assert_eq!(r.pages.len(), 2);
    assert_eq!(pages, [a.clone(), b]);
    // A page of another kind, a mask, kept.
    let mask = tiff_of(&[Sheet::grey(8, &a).with(254, LONG, &[4])], PLAIN);
    assert_eq!(pages_of(&scratch, &mask).unwrap().0.pages.len(), 1);
    let refused = |sheet: Sheet, way: Way, says: &str| {
        let e = pages_of(&scratch, &tiff_of(&[sheet], way)).err().unwrap();
        assert_eq!(e.kind(), ErrorKind::InvalidArgument);
        assert!(e.to_string().contains(says), "{e}\nnot: {says}");
    };
    refused(
        Sheet::grey(8, &a).with(322, SHORT, &[16]),
        PLAIN,
        "in tiles",
    );
    refused(Sheet::grey(8, &a).with(325, LONG, &[16]), PLAIN, "in tiles");
    let rgb = rough(8 * 4 * 3, false, 11);
    refused(
        Sheet::rgb(8, &rgb).with(284, SHORT, &[2]),
        PLAIN,
        "planes apart",
    );
    // A grey page's planes are one.
    let grey = tiff_of(&[Sheet::grey(8, &a).with(284, SHORT, &[2])], PLAIN);
    assert_eq!(
        pages_of(&scratch, &grey).unwrap().1,
        std::slice::from_ref(&a)
    );
    let lzw = Way {
        compression: 5,
        ..PLAIN
    };
    refused(Sheet::grey(8, &a), lzw, "compression 5");
    let floating = Way {
        predictor: 3,
        ..PLAIN
    };
    refused(Sheet::grey(8, &a), floating, "predictor 3");
    refused(Sheet::grey(8, &a).with(256, LONG, &[0]), PLAIN, "0 × 4 × 1");
    refused(Sheet::grey(8, &a).with(257, LONG, &[0]), PLAIN, "8 × 0 × 1");
    refused(
        Sheet::grey(8, &a).with(339, SHORT, &[2]),
        PLAIN,
        "sample format 2, 8 bits",
    );
    // Bits of another size alike, or of 8 among others.
    refused(
        Sheet::grey(8, &a).with(258, SHORT, &[12]),
        PLAIN,
        "sample format 1, 12 bits, 2 strips",
    );
    refused(
        Sheet::rgb(8, &rgb).with(258, SHORT, &[8, 16, 8]),
        PLAIN,
        "8 bits and others",
    );
    // A strip whose data won't inflate, and strips larger than their page could take.
    let deflate = Way {
        compression: 8,
        ..PLAIN
    };
    let mut broken = tiff_of(&[Sheet::grey(8, &a)], deflate);
    broken[9] ^= 0xFF;
    let e = pages_of(&scratch, &broken).err().unwrap();
    assert!(e.to_string().contains("won't inflate"), "{e}");
    let bloated = Sheet::grey(8, &a).with(279, LONG, &[16, 16_000]);
    refused(bloated, PLAIN, "more than it takes");
    // Its strips together up to 32 bytes, an eighth more, and 64 a strip: 164.
    let sized = |sizes: &[u64]| {
        let sheet = Sheet::grey(8, &a).with(279, LONG, sizes);
        let e = pages_of(&scratch, &tiff_of(&[sheet], PLAIN)).err().unwrap();
        e.to_string().contains("more than it takes")
    };
    assert!(!sized(&[16, 148]), "at the bound");
    assert!(sized(&[16, 149]), "past it");
    // Its samples up to a gibibyte, a page of 16,384 × 32,768 at 16 bits.
    let wide = rough(8 * 4, true, 12);
    let big = |height: u64| {
        let sheet = Sheet::grey(8, &wide)
            .with(256, LONG, &[16_384])
            .with(257, LONG, &[height]);
        let e = pages_of(&scratch, &tiff_of(&[sheet], PLAIN)).err().unwrap();
        e.to_string().contains("more than 1073741824 bytes")
    };
    assert!(!big(32_768), "at the bound");
    assert!(big(32_769), "past it");
    // Strips holding more than the page: three rows of eight, from four, inflated or not; and
    // a strip besides those that make the page.
    // Inflated, one byte past the page is enough to tell.
    for (way, holds) in [(PLAIN, 32), (deflate, 25)] {
        let sheet = Sheet::grey(8, &a).with(257, LONG, &[3]);
        refused(
            sheet,
            way,
            &format!("page 0's strips hold {holds} bytes, not 24"),
        );
    }
    let besides = Sheet::grey(8, &a)
        .with(273, LONG, &[8, 24, 8])
        .with(279, LONG, &[16, 16, 1]);
    refused(besides, PLAIN, "page 0's strips hold 33 bytes, not 32");
    // A strip past the file's end.
    let past = Sheet::grey(8, &a).with(273, LONG, &[8, 100_000]);
    refused(past, PLAIN, "cut short");
}

#[test]
fn a_formats_first_bytes_name_it() {
    assert_eq!(Format::of(b"\x89PNG\r\n\x1a\n"), Some(Format::Png));
    for tiff in [
        &b"II*\0\x08\0\0\0"[..],
        b"MM\0*\0\0\0\x08",
        b"II+\0",
        b"MM\0+",
    ] {
        assert_eq!(Format::of(tiff), Some(Format::Tiff));
    }
    assert_eq!(Format::of(&[0xFF, 0xD8, 0xFF, 0xE0]), Some(Format::Jpeg));
    for not in [
        &b"GIF89a"[..],
        b"\x89PNG",
        b"II*",
        b"MM\0",
        b"",
        b"BM",
        b"II\0*",
    ] {
        assert_eq!(Format::of(not), None, "{not:?}");
    }
    let names: Vec<_> = [Format::Png, Format::Tiff, Format::Jpeg]
        .iter()
        .map(|f| f.name())
        .collect();
    assert_eq!(names, ["PNG", "TIFF", "JPEG"]);
}

/// A store in `scratch`, with project `p`.
fn store(scratch: &Scratch) -> Store {
    let store = Store::open(&scratch.0.join("data")).unwrap();
    store.create_project("p").unwrap();
    store
}

fn quiet() -> impl FnMut(f64, &str) -> tetera_core::Result<()> {
    |_, _| Ok(())
}

/// `bytes` imported into project `p` as `name`: the dataset's id, or why not.
fn import(
    store: &Store,
    scratch: &Scratch,
    bytes: &[u8],
    name: &str,
) -> tetera_core::Result<String> {
    let path = scratch.0.join("upload");
    std::fs::write(&path, bytes).unwrap();
    store
        .import("p", &path, name, "cells.file", &mut quiet())
        .map(|info| info.id)
}

/// Dataset `id`'s frames.
fn frames(store: &Store, id: &str) -> Vec<Samples> {
    let r = store.read(id).unwrap();
    (0..r.frames()).map(|t| r.read(t).unwrap()).collect()
}

#[test]
fn a_png_tiff_or_jpeg_imports_as_a_dataset_of_its_frames_without_how_opaque() {
    let scratch = Scratch::new();
    let store = store(&scratch);
    // Grey and how opaque, 16 bits, half a micrometre a pixel: grey, the opacity left out.
    let (w, h) = (9usize, 6usize);
    let ga = rough(w * h * 2, true, 12);
    let png = png_of(
        w as u32,
        2,
        &ga,
        |y| (y % 5) as u8,
        6,
        &[phys(2_000_000, 1)],
    );
    let id = import(&store, &scratch, &png, "grey").unwrap();
    let info = store.dataset(&id).unwrap();
    assert_eq!(
        (info.kind.as_str(), info.name.as_str(), info.frames),
        ("import", "grey", 1)
    );
    let r = store.read(&id).unwrap();
    let spec = &r.metadata().spec;
    assert_eq!(spec.format, PixelFormat::Mono16);
    assert_eq!((spec.width, spec.height), (w as u32, h as u32));
    assert!(
        (spec.pixel_size_um - 0.5).abs() < 1e-12,
        "{}",
        spec.pixel_size_um
    );
    assert_eq!(
        spec.instrument["import"],
        serde_json::json!({"file": "cells.file", "format": "PNG", "pixel_size_known": true})
    );
    let Samples::U16(ga) = ga else { unreachable!() };
    let grey: Vec<u16> = ga.chunks(2).map(|p| p[0]).collect();
    assert_eq!(frames(&store, &id), [Samples::U16(grey)]);
    // RGB and how opaque, 8 bits: RGB.
    let rgba = rough(w * h * 4, false, 13);
    let png = png_of(w as u32, 4, &rgba, |_| 4, 9, &[]);
    let id = import(&store, &scratch, &png, "rgba").unwrap();
    assert_eq!(
        store.read(&id).unwrap().metadata().spec.format,
        PixelFormat::Rgb8
    );
    let Samples::U8(rgba) = rgba else {
        unreachable!()
    };
    let rgb: Vec<u8> = rgba.chunks(4).flat_map(|p| p[..3].to_vec()).collect();
    assert_eq!(frames(&store, &id), [Samples::U8(rgb)]);
    // A TIFF of three RGB pages, big-endian, compressed, in centimetres: three frames.
    let pages: Vec<Samples> = (0..3).map(|k| rough(w * h * 3, true, 20 + k)).collect();
    let sheets: Vec<Sheet> = pages
        .iter()
        .map(|p| {
            Sheet::rgb(w as u32, p)
                .with(282, RATIONAL, &[40_000, 1])
                .with(296, SHORT, &[3])
        })
        .collect();
    let way = Way {
        big_endian: true,
        compression: 8,
        predictor: 2,
    };
    let id = import(&store, &scratch, &tiff_of(&sheets, way), "stack").unwrap();
    let r = store.read(&id).unwrap();
    assert_eq!(r.metadata().spec.format, PixelFormat::Rgb16);
    assert!((r.metadata().spec.pixel_size_um - 0.25).abs() < 1e-12);
    let seqs: Vec<u64> = r.metadata().frames.iter().map(|f| f.seq).collect();
    assert_eq!(seqs, [0, 1, 2]);
    assert_eq!(frames(&store, &id), pages);
    // JPEG, grey and colour, of no size said: a micrometre, and said not known.
    for channels in [1u8, 3] {
        let Samples::U8(pixels) = rough(32 * 16 * usize::from(channels), false, 30) else {
            unreachable!()
        };
        let image = tetera_imaging::Image::new(32, 16, channels, pixels).unwrap();
        let jpeg = tetera_imaging::jpeg::encode(&image, 90).unwrap();
        let id = import(&store, &scratch, &jpeg, "jpeg").unwrap();
        let r = store.read(&id).unwrap();
        let spec = &r.metadata().spec;
        let format = if channels == 1 {
            PixelFormat::Mono8
        } else {
            PixelFormat::Rgb8
        };
        assert_eq!((spec.format, spec.width, spec.height), (format, 32, 16));
        assert_eq!(spec.pixel_size_um, UNKNOWN_PIXEL_UM);
        assert_eq!(spec.instrument["import"]["pixel_size_known"], false);
        assert_eq!(spec.instrument["import"]["format"], "JPEG");
        let decoded = tetera_imaging::jpeg::decode(&jpeg, 1 << 20).unwrap();
        assert_eq!(decoded.channels(), channels);
        assert_eq!(frames(&store, &id), [Samples::U8(decoded.into_data())]);
    }
}

#[test]
fn a_jpeg_past_its_bound_is_refused_before_it_is_read() {
    let scratch = Scratch::new();
    let Samples::U8(pixels) = rough(64 * 48 * 3, false, 31) else {
        unreachable!()
    };
    let image = tetera_imaging::Image::new(64, 48, 3, pixels).unwrap();
    let jpeg = tetera_imaging::jpeg::encode(&image, 90).unwrap();
    let path = scratch.0.join("bound.jpg");
    std::fs::write(&path, &jpeg).unwrap();
    let len = jpeg.len();
    assert!(len < 64 * 48 * 3, "a JPEG is smaller than its pixels");
    let refused = |most: usize| match Picture::open_within(&path, most) {
        Ok(_) => String::new(),
        Err(e) => e.to_string(),
    };
    // A byte under the file: refused by its length, unread.
    let e = refused(len - 1);
    assert!(e.contains(&format!("a JPEG of {len} bytes, beyond")), "{e}");
    // The file's own length: read, and refused by its pixels.
    let e = refused(len);
    assert!(e.contains("a JPEG of 64 × 48 × 3, beyond"), "{e}");
    // Its pixels' bytes: read whole.
    assert_eq!(refused(64 * 48 * 3), "");
}

#[test]
fn what_export_writes_import_reads_back_pixel_for_pixel() {
    let scratch = Scratch::new();
    let store = store(&scratch);
    for format in [
        PixelFormat::Mono8,
        PixelFormat::Mono16,
        PixelFormat::Rgb8,
        PixelFormat::Rgb16,
    ] {
        let spec = crate::DatasetSpec {
            name: "a capture".into(),
            kind: "capture".into(),
            format,
            width: 24,
            height: 10,
            frames: 3,
            pixel_size_um: 0.12,
            interval_s: 0.0,
            z_step_um: None,
            instrument: serde_json::json!({}),
        };
        let mut w = store.create_dataset("p", spec).unwrap();
        let n = 24 * 10 * format.samples_per_pixel();
        let wide = format.bytes_per_sample() == 2;
        let made: Vec<Samples> = (0..3).map(|t| rough(n, wide, 40 + t)).collect();
        for samples in &made {
            w.append_samples(samples.clone(), FrameMeta::default())
                .unwrap();
        }
        let source = w.finish().unwrap().id;
        let folder = scratch
            .0
            .join("data")
            .join(store.dataset(&source).unwrap().path);
        for (export, frame, expected) in [
            (ExportFormat::OmeTiff, None, made.clone()),
            (ExportFormat::Tiff, Some(1), vec![made[1].clone()]),
            (ExportFormat::Png, Some(2), vec![made[2].clone()]),
        ] {
            let file = store.export(&source, export, frame, &mut quiet()).unwrap();
            let id = store
                .import(
                    "p",
                    &folder.join(&file.path),
                    "back",
                    &file.path,
                    &mut quiet(),
                )
                .unwrap()
                .id;
            let what = format!("{format:?} through {export:?}");
            assert_eq!(frames(&store, &id), expected, "{what}");
            let back = store.read(&id).unwrap();
            let spec = &back.metadata().spec;
            assert_eq!(spec.format, format, "{what}");
            // TIFF keeps the pixels' size, in centimetres, to its rational's figures; PNG, as
            // export writes it, doesn't.
            let size = if export == ExportFormat::Png {
                UNKNOWN_PIXEL_UM
            } else {
                0.12
            };
            assert_eq!(spec.pixel_size_um, size, "{what}");
        }
    }
}

#[test]
fn a_file_unread_pages_unlike_a_frame_that_breaks_or_a_stop_leaves_nothing() {
    let scratch = Scratch::new();
    let store = store(&scratch);
    let nothing = |what: &str| {
        assert!(store.datasets("p").unwrap().is_empty(), "{what}");
        let folder = scratch.0.join("data/projects/p");
        let left = std::fs::read_dir(&folder).map_or(0, |d| d.count());
        assert_eq!(left, 0, "{what}: {folder:?}");
    };
    // Each said of the file's own name, never of its path on the server.
    let path = scratch.0.display().to_string();
    let refused = |bytes: &[u8], says: &str| {
        let e = import(&store, &scratch, bytes, "x").unwrap_err();
        assert_eq!(e.kind(), ErrorKind::InvalidArgument, "{e}");
        assert!(e.to_string().contains(says), "{e}\nnot: {says}");
        assert!(e.to_string().starts_with("cells.file: "), "{e}");
        assert!(!e.to_string().contains(&path), "{e}");
        nothing(says);
    };
    refused(b"a text, not a picture", "not a PNG, a TIFF or a JPEG");
    let (a, small) = (rough(8 * 4, false, 50), rough(6 * 4, false, 51));
    refused(
        &tiff_of(&[Sheet::grey(8, &a), Sheet::grey(6, &small)], PLAIN),
        "page 2 is 6 × 4 × 1 of 8 bits, not 8 × 4 × 1 of 8",
    );
    let white = Sheet {
        photometric: 0,
        ..Sheet::grey(8, &a)
    };
    refused(&tiff_of(&[white], PLAIN), "photometric interpretation 0");
    let two = Sheet {
        channels: 2,
        photometric: 2,
        ..Sheet::grey(4, &a)
    };
    refused(&tiff_of(&[two], PLAIN), "2 samples a pixel");
    let lzw = Way {
        compression: 5,
        ..PLAIN
    };
    refused(&tiff_of(&[Sheet::grey(8, &a)], lzw), "compression 5");
    refused(&[0xFF, 0xD8, 0xFF, 0xE0, 0, 0], "a JPEG");
    // A picture a pixel wide: a dataset's are 2 at least.
    let narrow = png_of(1, 1, &rough(4, false, 52), |_| 0, 6, &[]);
    assert!(import(&store, &scratch, &narrow, "x").is_err());
    nothing("narrow");
    // Page 2's strip damaged: page 1 written, then nothing left.
    let deflate = Way {
        compression: 8,
        ..PLAIN
    };
    let b = rough(8 * 4, false, 53);
    let mut broken = tiff_of(&[Sheet::grey(8, &a), Sheet::grey(8, &b)], deflate);
    // Page 2's strips come after page 1's directory and its next offset: damage the first.
    let first = u32::from_le_bytes(broken[4..8].try_into().unwrap()) as usize;
    let n = u16::from_le_bytes([broken[first], broken[first + 1]]) as usize;
    let after = first + 2 + 12 * n + 4;
    broken[after + 4] ^= 0xFF;
    let e = import(&store, &scratch, &broken, "x").unwrap_err();
    assert!(
        e.to_string()
            .starts_with("cells.file: page 1's strip won't inflate"),
        "{e}"
    );
    nothing("a frame that breaks");
    // Stopped before its second frame.
    let path = scratch.0.join("two.tif");
    std::fs::write(
        &path,
        tiff_of(&[Sheet::grey(8, &a), Sheet::grey(8, &b)], PLAIN),
    )
    .unwrap();
    let mut told = Vec::new();
    let e = store
        .import("p", &path, "x", "two.tif", &mut |done, message| {
            told.push((done, message.to_owned()));
            if done > 0.0 {
                Err(tetera_core::Error::cancelled("stopped"))
            } else {
                Ok(())
            }
        })
        .unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Cancelled);
    assert_eq!(
        told,
        [(0.0, "frame 1 of 2".into()), (0.5, "frame 2 of 2".into())]
    );
    nothing("stopped");
}
