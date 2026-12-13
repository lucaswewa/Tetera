//! Exports: TIFF and BigTIFF written and read back, grey and RGB at 8 and 16 bits, in strips;
//! the switch to BigTIFF; PNG and its checksums; an OME-TIFF of a dataset, its OME-XML against
//! the dataset's metadata; a frame as TIFF and PNG; a stopped export leaving nothing; one
//! written by another, named once whole; and the store's files, exports among them.

use super::png::{adler32, crc32, decode, encode};
use super::tiff::{CLASSIC_LIMIT, Page, TiffReader, TiffWriter, needs_bigtiff};
use super::*;
use crate::tests::Scratch;
use crate::{Derivation, Samples, Store};
use serde_json::json;
use std::time::Duration;
use tetera_core::frame::format::BayerPattern;
use tetera_core::frame::meta::FrameMeta;
use tetera_core::{ErrorKind, PixelFormat, StagePos, Timestamp, Um};

fn pattern(n: usize, bytes: usize, seed: usize) -> Samples {
    let v = (0..n).map(move |i| (i * 7 + seed * 13 + (i / 97) * 3) % 4_096);
    if bytes == 1 {
        Samples::U8(v.map(|x| x as u8).collect())
    } else {
        Samples::U16(v.map(|x| x as u16).collect())
    }
}

fn quiet() -> impl FnMut(f64, &str) -> tetera_core::Result<()> {
    |_, _| Ok(())
}

#[test]
fn a_tiff_reads_back_grey_and_rgb_at_8_and_16_bits_classic_or_big() {
    let scratch = Scratch::new();
    for big in [false, true] {
        let path = scratch.0.join(format!("pages-{big}.tif"));
        let mut w = TiffWriter::create(&path, big).unwrap();
        // A grey page, an RGB one, and a tall RGB one of many strips.
        let pages = [
            (
                64u32,
                48u32,
                1u16,
                pattern(64 * 48, 2, 1),
                Some("the first"),
            ),
            (64, 48, 3, pattern(64 * 48 * 3, 1, 2), None),
            (300, 2_000, 3, pattern(300 * 2_000 * 3, 2, 3), None),
            (5, 3, 1, pattern(15, 1, 6), None),
        ];
        for (width, height, channels, samples, description) in &pages {
            w.page(&Page {
                width: *width,
                height: *height,
                channels: *channels,
                samples,
                description: *description,
                pixel_um: 0.25,
            })
            .unwrap();
        }
        let size = w.finish().unwrap();
        assert_eq!(size, std::fs::metadata(&path).unwrap().len());
        let head = std::fs::read(&path).unwrap();
        assert_eq!(&head[..4], if big { b"II+\0" } else { b"II*\0" });
        let mut r = TiffReader::open(&path).unwrap();
        assert_eq!(r.big, big);
        assert_eq!(r.pages.len(), 4);
        for (i, (width, height, channels, samples, description)) in pages.iter().enumerate() {
            let p = r.pages[i].clone();
            assert_eq!(
                (p.width, p.height, p.channels),
                (*width, *height, *channels),
                "page {i}"
            );
            assert_eq!(p.bits, if samples.bytes() == 1 { 8 } else { 16 });
            assert_eq!(p.photometric, if *channels == 3 { 2 } else { 1 });
            assert_eq!(p.description.as_deref(), *description);
            assert_eq!(
                p.software.as_deref(),
                Some(tetera_core::name_and_version().as_str())
            );
            // 0.25 µm a pixel: 40,000 a centimetre.
            assert_eq!(p.per_cm, Some(40_000.0));
            assert_eq!(&r.read(i).unwrap(), samples, "page {i}, big {big}");
        }
    }
}

#[test]
fn a_file_past_4_gb_is_bigtiff() {
    // Broken on purpose: a switch that never took BigTIFF failed this.
    assert!(!needs_bigtiff(CLASSIC_LIMIT));
    assert!(needs_bigtiff(CLASSIC_LIMIT + 1));
    let spec = |format, frames| crate::DatasetSpec {
        name: "a scan".into(),
        kind: "result".into(),
        format,
        width: 5_472,
        height: 3_648,
        frames,
        pixel_size_um: 0.24,
        interval_s: 0.0,
        z_step_um: None,
        instrument: json!({}),
    };
    // A 5 × 5 scan's result: 25 frames of 16-bit RGB, 3 GB; 8-bit, 1.5 GB; 36 of 16-bit, 4.3.
    let bytes = |format, frames| ome_tiff_bytes(&spec(format, frames), 4_000);
    assert!(!needs_bigtiff(bytes(PixelFormat::Rgb16, 25)));
    assert!(!needs_bigtiff(bytes(PixelFormat::Rgb8, 25)));
    assert!(needs_bigtiff(bytes(PixelFormat::Rgb16, 36)));
}

#[test]
fn a_page_that_doesnt_fit_and_a_tiff_this_reader_doesnt_read_are_refused() {
    let scratch = Scratch::new();
    let path = scratch.0.join("bad.tif");
    let mut w = TiffWriter::create(&path, false).unwrap();
    for (channels, n) in [(3, 64 * 48), (2, 64 * 48 * 2)] {
        let e = w
            .page(&Page {
                width: 64,
                height: 48,
                channels,
                samples: &pattern(n, 1, 0),
                description: None,
                pixel_um: 1.0,
            })
            .unwrap_err();
        assert_eq!(e.kind(), ErrorKind::InvalidArgument, "{channels}");
    }
    w.page(&Page {
        width: 8,
        height: 4,
        channels: 1,
        samples: &pattern(32, 1, 0),
        description: None,
        pixel_um: 1.0,
    })
    .unwrap();
    w.finish().unwrap();
    // Compressed: its Compression field, SHORT 1, made 5, LZW.
    let mut bytes = std::fs::read(&path).unwrap();
    let field = [0x03, 0x01, 0x03, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x00];
    let at = bytes.windows(10).position(|w| w == field).unwrap();
    bytes[at + 8] = 5;
    std::fs::write(&path, &bytes).unwrap();
    let e = TiffReader::open(&path).err().unwrap();
    assert!(e.to_string().contains("compression 5"), "{e}");
    // Big-endian, and not a TIFF.
    for head in [&b"MM\0*\0\0\0\x08"[..], b"II\x2a\x01\0\0\0\0", b"GIF89a.."] {
        std::fs::write(&path, head).unwrap();
        assert_eq!(
            TiffReader::open(&path).err().unwrap().kind(),
            ErrorKind::InvalidArgument
        );
    }
}

#[test]
fn png_reads_back_grey_rgb_and_how_opaque_at_8_and_16_bits() {
    // Known answers: every PNG's IEND CRC, and Wikipedia's Adler-32 of its name.
    assert_eq!(crc32(&[b"IEND"]), 0xAE42_6082);
    assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
    // A wide RGB row passes a stored block's 65,535 bytes.
    for (width, height, channels, bytes) in [
        (64, 48, 1, 1),
        (64, 48, 3, 2),
        (30_000, 2, 3, 1),
        (5, 3, 1, 2),
        (7, 5, 4, 1),
        (3, 2, 4, 2),
    ] {
        let samples = pattern((width * height * channels) as usize, bytes, 4);
        let png = encode(width, height, channels as u8, &samples).unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let back = decode(&png).unwrap();
        assert_eq!(
            (back.width, back.height, back.channels),
            (width, height, channels as u8)
        );
        assert_eq!(
            back.samples, samples,
            "{width} × {height} × {channels} at {bytes}"
        );
    }
    assert!(encode(64, 48, 2, &pattern(64 * 48 * 2, 1, 0)).is_err());
    assert!(encode(64, 48, 3, &pattern(10, 1, 0)).is_err());
}

#[test]
fn a_damaged_png_is_refused() {
    let png = encode(16, 8, 3, &pattern(16 * 8 * 3, 1, 5)).unwrap();
    let idat = png.windows(4).position(|w| w == b"IDAT").unwrap();
    let mut damaged = png.clone();
    damaged[idat + 20] ^= 0xFF;
    assert!(decode(&damaged).unwrap_err().to_string().contains("CRC"));
    // A compressed block, its CRC made good: refused as such.
    let mut compressed = png.clone();
    compressed[idat + 6] = 0b011;
    let len = u32::from_be_bytes(png[idat - 4..idat].try_into().unwrap()) as usize;
    let crc = crc32(&[
        &compressed[idat..idat + 4],
        &compressed[idat + 4..idat + 4 + len],
    ]);
    compressed[idat + 4 + len..idat + 8 + len].copy_from_slice(&crc.to_be_bytes());
    assert!(
        decode(&compressed)
            .unwrap_err()
            .to_string()
            .contains("compressed")
    );
    assert!(decode(&png[..30]).is_err());
}

/// A dataset of three frames in project `p`, as a 10× scan has them: its id.
fn dataset(store: &Store, format: PixelFormat, z: Option<f64>) -> String {
    let _ = store.create_project("p");
    let spec = crate::DatasetSpec {
        name: "a scan <of 3> & more".into(),
        kind: "scan".into(),
        format,
        width: 64,
        height: 48,
        frames: 3,
        pixel_size_um: 0.24,
        interval_s: 0.5,
        z_step_um: z,
        instrument: json!({ "instrument": { "objective": {
            "name": "10x", "model": "Plan 10", "magnification": 10.0, "numerical_aperture": 0.25,
            "working_distance_mm": 10.0
        } } }),
    };
    let mut w = store.create_dataset("p", spec).unwrap();
    for t in 0..3u64 {
        let n = 64 * 48 * format.samples_per_pixel();
        let meta = FrameMeta {
            seq: t,
            exposure_start: Timestamp(1_000_000_000 + t * 500_000_000),
            exposure: Duration::from_millis(5),
            position: Some(StagePos::new(
                Um(1_000.0 + t as f64 * 14.0),
                Um(2_000.0),
                Um(1_002.5),
            )),
            ..FrameMeta::default()
        };
        w.append_samples(pattern(n, format.bytes_per_sample(), t as usize), meta)
            .unwrap();
    }
    w.finish().unwrap().id
}

/// Whether `xml` is well formed as far as its elements go: each opened is closed, in order.
fn balanced(xml: &str) -> bool {
    let mut open: Vec<String> = Vec::new();
    for tag in xml.split('<').skip(1) {
        let tag = tag.split('>').next().unwrap_or_default();
        if tag.starts_with('?') || tag.ends_with('/') {
            continue;
        }
        if let Some(name) = tag.strip_prefix('/') {
            if open.pop().as_deref() != Some(name) {
                return false;
            }
        } else {
            open.push(
                tag.split_whitespace()
                    .next()
                    .unwrap_or_default()
                    .to_string(),
            );
        }
    }
    open.is_empty()
}

#[test]
fn an_ome_tiff_holds_every_frame_and_its_ome_xml_says_the_dataset() {
    let scratch = Scratch::new();
    let store = Store::open(&scratch.0).unwrap();
    let id = dataset(&store, PixelFormat::Rgb16, None);
    let e = store
        .export(&id, ExportFormat::Png, Some(3), &mut quiet())
        .unwrap_err();
    assert!(e.to_string().contains("frame 3 of a dataset of 3"), "{e}");
    let folder = scratch
        .0
        .join(store.dataset(&id).unwrap().path)
        .join(EXPORTS);
    assert!(!folder.exists(), "refused before anything is made");
    let mut done = Vec::new();
    let file = store
        .export(&id, ExportFormat::OmeTiff, None, &mut |d, m| {
            done.push((d, m.to_string()));
            Ok(())
        })
        .unwrap();
    assert_eq!(
        (file.path.as_str(), file.kind.as_str()),
        ("exports/image.ome.tif", KIND)
    );
    let fractions: Vec<f64> = done.iter().map(|d| d.0).collect();
    assert_eq!(fractions, [0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0]);
    assert_eq!(done[2].1, "frame 3 of 3");
    // Listed with the dataset's files, its bytes counted.
    let info = store.dataset(&id).unwrap();
    let path = scratch.0.join(&info.path).join(&file.path);
    assert_eq!(file.bytes, std::fs::metadata(&path).unwrap().len());
    assert!(store.files(&id).unwrap().contains(&file));
    let total: u64 = store.files(&id).unwrap().iter().map(|f| f.bytes).sum();
    assert_eq!(info.bytes, total);

    // Each frame a page, the OME-XML on the first.
    let mut r = TiffReader::open(&path).unwrap();
    assert!(!r.big, "a small file stays classic");
    assert_eq!(r.pages.len(), 3);
    let reader = store.read(&id).unwrap();
    for t in 0..3 {
        assert_eq!(
            r.read(t).unwrap(),
            reader.read(t as u64).unwrap(),
            "frame {t}"
        );
        assert_eq!(r.pages[t].description.is_some(), t == 0);
    }
    let xml = r.pages[0].description.clone().unwrap();
    assert!(balanced(&xml), "{xml}");
    // The estimate the switch to BigTIFF takes bounds the file, within its pages' slack.
    let estimate = ome_tiff_bytes(&store.read(&id).unwrap().metadata().spec, xml.len());
    assert!(estimate >= file.bytes, "{estimate} for {}", file.bytes);
    assert!(
        estimate - file.bytes <= 3 * tiff::page_overhead(1),
        "{estimate} for {}",
        file.bytes
    );
    // An OME-TIFF takes every frame, whatever frame is asked for.
    let again = store
        .export(&id, ExportFormat::OmeTiff, Some(7), &mut quiet())
        .unwrap();
    assert_eq!(again.path, file.path);
    for said in [
        r#"<OME xmlns="http://www.openmicroscopy.org/Schemas/OME/2016-06""#,
        r#"<Image ID="Image:0" Name="a scan &lt;of 3&gt; &amp; more">"#,
        r#"DimensionOrder="XYCZT" Type="uint16" SizeX="64" SizeY="48" SizeC="3" SizeZ="1" SizeT="3""#,
        r#"PhysicalSizeX="0.24" PhysicalSizeXUnit="µm" PhysicalSizeY="0.24""#,
        r#"TimeIncrement="0.5" TimeIncrementUnit="s""#,
        r#"Interleaved="true""#,
        r#"<Channel ID="Channel:0:0" Name="RGB" SamplesPerPixel="3"/>"#,
        r#"<TiffData IFD="0" PlaneCount="3">"#,
        r#"<UUID FileName="image.ome.tif">urn:uuid:"#,
        r#"<Objective ID="Objective:0:0" Model="Plan 10" NominalMagnification="10" LensNA="0.25"/>"#,
        r#"<ObjectiveSettings ID="Objective:0:0"/>"#,
        r#"<Plane TheC="0" TheZ="0" TheT="2" DeltaT="1" DeltaTUnit="s" ExposureTime="0.005""#,
        r#"PositionX="1028" PositionXUnit="µm" PositionY="2000" PositionYUnit="µm" PositionZ="1002.5""#,
        &format!("Tetera dataset {id}, a scan"),
    ] {
        assert!(xml.contains(said), "{said}\nnot in\n{xml}");
    }
}

#[test]
fn a_z_stack_raw_or_a_result_says_so_in_its_ome_xml() {
    let scratch = Scratch::new();
    let store = Store::open(&scratch.0).unwrap();
    let xml = |id: &str| {
        let file = store
            .export(id, ExportFormat::OmeTiff, None, &mut quiet())
            .unwrap();
        let path = scratch
            .0
            .join(store.dataset(id).unwrap().path)
            .join(file.path);
        TiffReader::open(&path).unwrap().pages[0]
            .description
            .clone()
            .unwrap()
    };
    let stack = xml(&dataset(&store, PixelFormat::Mono8, Some(0.75)));
    for said in [
        r#"Type="uint8" SizeX="64" SizeY="48" SizeC="1" SizeZ="3" SizeT="1""#,
        r#"PhysicalSizeZ="0.75" PhysicalSizeZUnit="µm""#,
        r#"Interleaved="false""#,
        r#"TheC="0" TheZ="2" TheT="0""#,
        r#"<Channel ID="Channel:0:0" Name="grey" SamplesPerPixel="1"/>"#,
    ] {
        assert!(stack.contains(said), "{said}\nnot in\n{stack}");
    }
    assert!(!stack.contains("TimeIncrement"));
    let raw_id = dataset(
        &store,
        PixelFormat::bayer16(BayerPattern::Grbg, 12).unwrap(),
        None,
    );
    let raw = xml(&raw_id);
    assert!(
        raw.contains(r#"Name="raw Bayer Grbg" SamplesPerPixel="1""#),
        "{raw}"
    );
    // A result says what it came from.
    let mut w = store
        .create_result(
            &raw_id,
            crate::DatasetSpec {
                kind: "result".into(),
                interval_s: 0.0,
                ..store.read(&raw_id).unwrap().metadata().spec.clone()
            },
            Derivation {
                source: raw_id.clone(),
                key: "abc123".into(),
                output: "even".into(),
                provenance: json!({}),
            },
        )
        .unwrap();
    for t in 0..3 {
        w.append_samples(pattern(64 * 48, 2, t), FrameMeta::default())
            .unwrap();
    }
    let result = w.finish().unwrap().id;
    let said = xml(&result);
    assert!(
        !said.contains("TimeIncrement"),
        "no step at an interval of 0"
    );
    assert!(
        said.contains(&format!(
            "output `even` of a recipe run on dataset {raw_id}, its provenance&apos;s key abc123"
        )),
        "{said}"
    );
}

#[test]
fn a_frame_exports_as_tiff_and_png_and_again_replaces_it() {
    let scratch = Scratch::new();
    let store = Store::open(&scratch.0).unwrap();
    let id = dataset(&store, PixelFormat::Rgb8, None);
    let dir = scratch.0.join(store.dataset(&id).unwrap().path);
    let frame = store.read(&id).unwrap().read(1).unwrap();
    let tif = store
        .export(&id, ExportFormat::Tiff, Some(1), &mut quiet())
        .unwrap();
    assert_eq!(tif.path, "exports/frame-00001.tif");
    let mut r = TiffReader::open(&dir.join(&tif.path)).unwrap();
    assert_eq!(r.pages.len(), 1);
    assert_eq!(r.read(0).unwrap(), frame);
    let png = store
        .export(&id, ExportFormat::Png, Some(1), &mut quiet())
        .unwrap();
    assert_eq!(png.path, "exports/frame-00001.png");
    let back = decode(&std::fs::read(dir.join(&png.path)).unwrap()).unwrap();
    assert_eq!((back.width, back.height, back.channels), (64, 48, 3));
    assert_eq!(back.samples, frame);
    // Frame 0 when none is said; again, the same file, listed once.
    let first = store
        .export(&id, ExportFormat::Png, None, &mut quiet())
        .unwrap();
    assert_eq!(first.path, "exports/frame-00000.png");
    store
        .export(&id, ExportFormat::Png, Some(1), &mut quiet())
        .unwrap();
    let exports: Vec<String> = store
        .files(&id)
        .unwrap()
        .into_iter()
        .filter(|f| f.kind == KIND)
        .map(|f| f.path)
        .collect();
    assert_eq!(
        exports,
        [
            "exports/frame-00000.png",
            "exports/frame-00001.png",
            "exports/frame-00001.tif"
        ]
    );
    // A frame it hasn't: refused, nothing left.
    let e = store
        .export(&id, ExportFormat::Tiff, Some(3), &mut quiet())
        .unwrap_err();
    assert!(e.to_string().contains("frame 3 of a dataset of 3"), "{e}");
    assert!(!dir.join("exports/frame-00003.tif").exists());
}

#[test]
fn a_stopped_export_leaves_nothing() {
    let scratch = Scratch::new();
    let store = Store::open(&scratch.0).unwrap();
    let id = dataset(&store, PixelFormat::Rgb16, None);
    let before = store.files(&id).unwrap();
    for at in [0.5, 1.0] {
        let e = store
            .export(&id, ExportFormat::OmeTiff, None, &mut |d, _| {
                if d >= at {
                    Err(tetera_core::Error::cancelled("stopped"))
                } else {
                    Ok(())
                }
            })
            .unwrap_err();
        assert_eq!(e.kind(), ErrorKind::Cancelled);
        let exports = scratch
            .0
            .join(store.dataset(&id).unwrap().path)
            .join(EXPORTS);
        let left: Vec<_> = std::fs::read_dir(&exports).unwrap().collect();
        assert!(left.is_empty(), "at {at}: {left:?}");
        assert_eq!(store.files(&id).unwrap(), before);
    }
}

#[test]
fn an_export_written_by_another_is_named_once_whole_and_listed() {
    let scratch = Scratch::new();
    let store = Store::open(&scratch.0).unwrap();
    let id = dataset(&store, PixelFormat::Mono8, None);
    let exports = scratch
        .0
        .join(store.dataset(&id).unwrap().path)
        .join(EXPORTS);
    let before = store.files(&id).unwrap();
    // Written to its part, which is named when it is whole.
    let file = store
        .export_as(&id, "a.dzi.zip", &mut |part| {
            assert_eq!(part, exports.join("a.dzi.zip.part"));
            std::fs::write(part, b"zip").unwrap();
            Ok(3)
        })
        .unwrap();
    assert_eq!(
        file,
        FileInfo {
            path: "exports/a.dzi.zip".into(),
            kind: KIND.into(),
            bytes: 3,
        }
    );
    assert_eq!(std::fs::read(exports.join("a.dzi.zip")).unwrap(), b"zip");
    // Again: the same file, replaced, listed once.
    store
        .export_as(&id, "a.dzi.zip", &mut |part| {
            std::fs::write(part, b"again").unwrap();
            Ok(5)
        })
        .unwrap();
    let listed: Vec<FileInfo> = store
        .files(&id)
        .unwrap()
        .into_iter()
        .filter(|f| !before.contains(f))
        .collect();
    assert_eq!(listed.len(), 1);
    assert_eq!(
        (listed[0].bytes, listed[0].path.as_str()),
        (5, "exports/a.dzi.zip")
    );
    // One that fails half-way leaves nothing, and lists nothing.
    let e = store
        .export_as(&id, "b.dzi.zip", &mut |part| {
            std::fs::write(part, b"half").unwrap();
            Err(tetera_core::Error::cancelled("stopped"))
        })
        .unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Cancelled);
    assert!(!exports.join("b.dzi.zip.part").exists());
    assert!(!exports.join("b.dzi.zip").exists());
    assert_eq!(store.files(&id).unwrap().len(), before.len() + 1);
    // A name that isn't a plain file's is refused, before anything is written.
    for name in ["", ".hidden", "../a.zip", "a/b.zip", "a\\b.zip", "a.part"] {
        let e = store
            .export_as(&id, name, &mut |_| panic!("{name:?} written"))
            .unwrap_err();
        assert_eq!(e.kind(), ErrorKind::InvalidArgument, "{name:?}");
    }
    // A dataset that isn't there.
    let e = store
        .export_as("01938a1e-0000-7000-8000-000000000000", "a.zip", &mut |_| {
            Ok(0)
        })
        .unwrap_err();
    assert_eq!(e.kind(), ErrorKind::NotFound);
}

#[test]
fn a_file_is_served_only_as_the_dataset_lists_it() {
    let scratch = Scratch::new();
    let store = Store::open(&scratch.0).unwrap();
    let id = dataset(&store, PixelFormat::Rgb8, None);
    let png = store
        .export(&id, ExportFormat::Png, None, &mut quiet())
        .unwrap();
    let path = store.file_path(&id, &png.path).unwrap();
    assert_eq!(std::fs::metadata(&path).unwrap().len(), png.bytes);
    assert!(store.file_path(&id, "metadata.json").unwrap().is_file());
    // And what is in a folder of OME-Zarr that it lists (P2.07a).
    for inside in ["image.ome.zarr/zarr.json", "image.ome.zarr/0/zarr.json"] {
        assert!(store.file_path(&id, inside).unwrap().is_file(), "{inside}");
    }
    // Files that are there, and that it doesn't list.
    let folder = scratch.0.join(store.dataset(&id).unwrap().path);
    std::fs::write(folder.join("private.txt"), "private").unwrap();
    std::fs::create_dir(folder.join("image.ome.zarr-other")).unwrap();
    std::fs::write(folder.join("image.ome.zarr-other/zarr.json"), "{}").unwrap();
    std::fs::create_dir_all(folder.join("exports/more")).unwrap();
    std::fs::write(folder.join("exports/more/private.txt"), "private").unwrap();
    for (asked, kind) in [
        ("private.txt", ErrorKind::NotFound),
        ("exports/more/private.txt", ErrorKind::NotFound),
        ("image.ome.zarr/../private.txt", ErrorKind::NotFound),
        ("image.ome.zarr", ErrorKind::NotFound),
        ("image.ome.zarr/0", ErrorKind::NotFound),
        ("image.ome.zarr/nothing", ErrorKind::NotFound),
        ("image.ome.zarr/../metadata.json", ErrorKind::NotFound),
        ("image.ome.zarr/../../../../tetera.db", ErrorKind::NotFound),
        ("image.ome.zarr-other/zarr.json", ErrorKind::NotFound),
        ("/etc/hostname", ErrorKind::NotFound),
        ("exports/nothing.png", ErrorKind::NotFound),
        ("../../tetera.db", ErrorKind::NotFound),
    ] {
        assert_eq!(
            store.file_path(&id, asked).unwrap_err().kind(),
            kind,
            "{asked}"
        );
    }
    for (asked, why) in [
        ("image.ome.zarr/0", "is a folder, not a file"),
        ("image.ome.zarr/nothing", "has no file"),
    ] {
        let said = store.file_path(&id, asked).unwrap_err();
        assert!(said.message().contains(why), "{said}");
    }
    assert_eq!(
        store
            .file_path("nothing", "metadata.json")
            .unwrap_err()
            .kind(),
        ErrorKind::NotFound
    );
}

#[test]
fn strips_hold_about_a_mebibyte_and_a_pages_overhead_bounds_its_directory() {
    assert_eq!(tiff::strips(2_000, 1_800), (4, 582));
    assert_eq!(tiff::strips(48, 384), (1, 48));
    assert_eq!(tiff::strips(5, 1 << 21), (5, 1));
    // A BigTIFF page of 40 strips, each a row of 600,000 bytes: its directory, its values and
    // its strips' offsets and sizes, 8 bytes each, within the overhead the estimate allows.
    let scratch = Scratch::new();
    let path = scratch.0.join("wide.tif");
    let (width, height) = (600_000u32, 40u32);
    assert_eq!(tiff::strips(height, width as usize), (40, 1));
    let mut w = TiffWriter::create(&path, true).unwrap();
    let samples = pattern((width * height) as usize, 1, 7);
    w.page(&Page {
        width,
        height,
        channels: 1,
        samples: &samples,
        description: None,
        pixel_um: 1.0,
    })
    .unwrap();
    let size = w.finish().unwrap();
    let overhead = size - 16 - u64::from(width * height);
    let allowed = tiff::page_overhead(40);
    assert!(overhead <= allowed, "{overhead} of {allowed}");
    assert!(allowed - overhead < 512, "{overhead} of {allowed}");
    assert_eq!(TiffReader::open(&path).unwrap().read(0).unwrap(), samples);
}

#[test]
fn a_tiff_with_odd_offsets_a_loop_or_signed_samples_is_refused() {
    let scratch = Scratch::new();
    let path = scratch.0.join("small.tif");
    let mut w = TiffWriter::create(&path, false).unwrap();
    w.page(&Page {
        width: 5,
        height: 3,
        channels: 1,
        samples: &pattern(15, 1, 8),
        description: None,
        pixel_um: 1.0,
    })
    .unwrap();
    w.finish().unwrap();
    let good = std::fs::read(&path).unwrap();
    let first = u32::from_le_bytes(good[4..8].try_into().unwrap()) as usize;
    assert_eq!(first % 2, 0, "aligned");
    let refused = |bytes: &[u8], says: &str| {
        std::fs::write(&path, bytes).unwrap();
        let e = TiffReader::open(&path).err().unwrap();
        assert!(e.to_string().contains(says), "{e}\nnot: {says}");
    };
    // The first directory at an odd offset.
    let mut odd = good.clone();
    odd[4..8].copy_from_slice(&(first as u32 + 1).to_le_bytes());
    refused(&odd, "odd offset");
    // Its next directory itself.
    let n = u16::from_le_bytes([good[first], good[first + 1]]) as usize;
    let next = first + 2 + 12 * n;
    let mut looped = good.clone();
    looped[next..next + 4].copy_from_slice(&(first as u32).to_le_bytes());
    refused(&looped, "loop");
    // Its samples signed: SampleFormat 2.
    let field = [0x53, 0x01, 0x03, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x00];
    let at = good.windows(10).position(|w| w == field).unwrap();
    let mut signed = good.clone();
    signed[at + 8] = 2;
    refused(&signed, "sample format 2");
}

#[test]
fn a_png_of_no_pixels_interlaced_or_not_zlib_is_refused() {
    assert!(encode(0, 5, 1, &Samples::U8(Vec::new())).is_err());
    assert!(encode(5, 0, 1, &Samples::U8(Vec::new())).is_err());
    let png = encode(4, 4, 1, &pattern(16, 1, 9)).unwrap();
    // A chunk's data changed, its CRC made good again.
    let with = |kind: &[u8; 4], change: &dyn Fn(&mut Vec<u8>)| -> Vec<u8> {
        let at = png.windows(4).position(|w| w == kind).unwrap();
        let len = u32::from_be_bytes(png[at - 4..at].try_into().unwrap()) as usize;
        let mut data = png[at + 4..at + 4 + len].to_vec();
        change(&mut data);
        let mut out = png[..at - 4].to_vec();
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(&data);
        out.extend_from_slice(&crc32(&[kind, &data]).to_be_bytes());
        out.extend_from_slice(&png[at + 8 + len..]);
        out
    };
    let refused = |bytes: Vec<u8>, says: &str| {
        let e = decode(&bytes).unwrap_err();
        assert!(e.to_string().contains(says), "{e}\nnot: {says}");
    };
    refused(with(b"IHDR", &|d| d[12] = 1), "interlaced");
    refused(with(b"IHDR", &|d| d[8] = 4), "8 or 16 bits");
    // Not deflate, its check good; deflate, its check bad; and a single byte.
    refused(with(b"IDAT", &|d| (d[0], d[1]) = (0x79, 0x18)), "not zlib");
    refused(with(b"IDAT", &|d| d[1] = 0x02), "not zlib");
    refused(with(b"IDAT", &|d| d.truncate(1)), "not zlib");
    refused(with(b"IDAT", &|d| d.truncate(4)), "cut short");
}

#[test]
fn a_tiff_of_odd_values_other_bits_or_strips_without_sizes_is_refused() {
    let scratch = Scratch::new();
    let path = scratch.0.join("rgb.tif");
    let mut w = TiffWriter::create(&path, false).unwrap();
    w.page(&Page {
        width: 4,
        height: 2,
        channels: 3,
        samples: &pattern(24, 1, 10),
        description: None,
        pixel_um: 1.0,
    })
    .unwrap();
    w.finish().unwrap();
    let good = std::fs::read(&path).unwrap();
    assert!(TiffReader::open(&path).is_ok());
    let refused = |bytes: &[u8], says: &str| {
        std::fs::write(&path, bytes).unwrap();
        let e = TiffReader::open(&path).err().unwrap();
        assert!(e.to_string().contains(says), "{e}\nnot: {says}");
    };
    // An entry by its tag and type: where it is in the directory.
    let entry = |tag: u16, kind: u16| {
        let mut head = tag.to_le_bytes().to_vec();
        head.extend(kind.to_le_bytes());
        good.windows(4).position(|w| w == head).unwrap()
    };
    // Software's string at an odd offset.
    let at = entry(305, 2) + 8;
    let mut odd = good.clone();
    let offset = u32::from_le_bytes(good[at..at + 4].try_into().unwrap());
    odd[at..at + 4].copy_from_slice(&(offset + 1).to_le_bytes());
    refused(&odd, "field 305's value at an odd offset");
    // One of three samples' formats signed, RGB's out of line.
    let formats = u32::from_le_bytes(
        good[entry(339, 3) + 8..entry(339, 3) + 12]
            .try_into()
            .unwrap(),
    ) as usize;
    let mut signed = good.clone();
    signed[formats + 4] = 2;
    refused(&signed, "sample format 2");
    // Twelve bits a sample.
    let bits = u32::from_le_bytes(
        good[entry(258, 3) + 8..entry(258, 3) + 12]
            .try_into()
            .unwrap(),
    ) as usize;
    let mut twelve = good.clone();
    twelve[bits] = 12;
    refused(&twelve, "12 bits");
    // A strip without its size: StripByteCounts' count 0.
    let mut sizeless = good.clone();
    let at = entry(279, 4) + 4;
    sizeless[at..at + 4].copy_from_slice(&0u32.to_le_bytes());
    refused(&sizeless, "1 strips and 0 sizes");
}
