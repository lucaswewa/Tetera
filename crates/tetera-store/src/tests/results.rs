//! P1.19a: colour datasets, written and read back interleaved, stored as three planes; and
//! results, beside their source, found by their provenance's key, and deleted with it.

use super::{Scratch, bayer16, frames, read_json, spec};
use crate::dataset::{IMAGE, METADATA, THUMBNAIL_SIZE, thumbnail_rgb};
use crate::store::RESULTS;
use crate::{DatasetSpec, Derivation, Samples, Store};
use serde_json::json;
use tetera_core::frame::meta::FrameMeta;
use tetera_core::{ErrorKind, PixelFormat};

/// `n` RGB frames' samples, interleaved, 64 × 48: each sample a pattern of its place, its
/// channel and the frame.
fn colour(format: PixelFormat, n: u64) -> Vec<Samples> {
    (0..n)
        .map(|t| {
            let value = |i: usize| (i * 13 + (i % 3) * 1_000 + t as usize * 7) % 4_096;
            let count = 64 * 48 * 3;
            match format {
                PixelFormat::Rgb8 => Samples::U8((0..count).map(|i| value(i) as u8).collect()),
                _ => Samples::U16((0..count).map(|i| value(i) as u16).collect()),
            }
        })
        .collect()
}

fn meta(seq: u64) -> FrameMeta {
    FrameMeta {
        seq,
        ..FrameMeta::default()
    }
}

#[test]
fn colour_frames_read_back_interleaved_stored_as_three_planes() {
    let scratch = Scratch::new();
    let store = Store::open(&scratch.0).unwrap();
    store.create_project("p").unwrap();
    for format in [PixelFormat::Rgb8, PixelFormat::Rgb16] {
        let written = colour(format, 2);
        let mut w = store.create_dataset("p", spec(format, 2)).unwrap();
        for (t, s) in written.iter().enumerate() {
            w.append_samples(s.clone(), meta(t as u64)).unwrap();
        }
        let info = w.finish().unwrap();
        let r = store.read(&info.id).unwrap();
        for (t, s) in written.iter().enumerate() {
            assert_eq!(&r.read(t as u64).unwrap(), s, "{format:?}, frame {t}");
        }
        // On disk: t, c, y and x, a chunk a frame, its channels as planes.
        let dir = scratch.0.join(&info.path);
        let array = read_json(&dir.join(IMAGE).join("0").join("zarr.json"));
        assert_eq!(array["shape"], json!([2, 3, 48, 64]), "{format:?}");
        assert_eq!(
            array["chunk_grid"]["configuration"]["chunk_shape"],
            json!([1, 3, 48, 64])
        );
        let store_z =
            std::sync::Arc::new(zarrs::filesystem::FilesystemStore::new(dir.join(IMAGE)).unwrap());
        let a = zarrs::array::Array::open(store_z, "/0").unwrap();
        let first = colour(format, 1).remove(0);
        let green_plane = |s: &Samples| -> Vec<u16> {
            match s {
                Samples::U8(v) => v.iter().skip(1).step_by(3).map(|&x| u16::from(x)).collect(),
                Samples::U16(v) => v.iter().skip(1).step_by(3).copied().collect(),
            }
        };
        let stored: Vec<u16> = if format == PixelFormat::Rgb8 {
            a.retrieve_chunk::<Vec<u8>>(&[0, 0, 0, 0])
                .unwrap()
                .into_iter()
                .map(u16::from)
                .collect()
        } else {
            a.retrieve_chunk::<Vec<u16>>(&[0, 0, 0, 0]).unwrap()
        };
        assert_eq!(
            stored[64 * 48..2 * 64 * 48],
            green_plane(&first)[..],
            "{format:?}"
        );
    }
}

#[test]
fn a_colour_frame_is_appended_from_a_frame_too() {
    let scratch = Scratch::new();
    let store = Store::open(&scratch.0).unwrap();
    store.create_project("p").unwrap();
    let (_pool, frames) = frames(PixelFormat::Rgb16, 1);
    let mut w = store
        .create_dataset("p", spec(PixelFormat::Rgb16, 1))
        .unwrap();
    w.append(&frames[0]).unwrap();
    let info = w.finish().unwrap();
    assert_eq!(
        store.read(&info.id).unwrap().read(0).unwrap(),
        super::expected(&frames[0])
    );
}

#[test]
fn a_colour_z_stack_reads_back_plane_by_plane() {
    let scratch = Scratch::new();
    let store = Store::open(&scratch.0).unwrap();
    store.create_project("p").unwrap();
    let written = colour(PixelFormat::Rgb8, 3);
    let mut w = store
        .create_dataset(
            "p",
            DatasetSpec {
                z_step_um: Some(0.5),
                ..spec(PixelFormat::Rgb8, 3)
            },
        )
        .unwrap();
    for (z, s) in written.iter().enumerate() {
        w.append_samples(s.clone(), meta(z as u64)).unwrap();
    }
    let info = w.finish().unwrap();
    let array = read_json(
        &scratch
            .0
            .join(&info.path)
            .join(IMAGE)
            .join("0")
            .join("zarr.json"),
    );
    assert_eq!(array["shape"], json!([3, 3, 48, 64]), "c, z, y and x");
    let r = store.read(&info.id).unwrap();
    for (z, s) in written.iter().enumerate() {
        assert_eq!(&r.read(z as u64).unwrap(), s, "plane {z}");
    }
    let e = r.read_stack().unwrap_err();
    assert_eq!(e.kind(), ErrorKind::InvalidArgument);
    assert!(e.to_string().contains("one by one"), "{e}");
}

#[test]
fn a_colour_thumbnail_takes_every_steps_pixel() {
    // 8-bit colour as it is; 16-bit scaled to its brightest, through a gamma of 2.2.
    let wide = DatasetSpec {
        width: 600,
        height: 300,
        ..spec(PixelFormat::Rgb8, 1)
    };
    let n = 600 * 300 * 3;
    let rgb8 = Samples::U8((0..n).map(|i| (i % 251) as u8).collect());
    let (w, h, px) = thumbnail_rgb(&rgb8, &wide).unwrap();
    assert_eq!(
        (w, h),
        (200, 100),
        "every third pixel, {THUMBNAIL_SIZE} at most"
    );
    let Samples::U8(s) = &rgb8 else {
        unreachable!()
    };
    for (ty, tx) in [(0, 0), (7, 5), (99, 199)] {
        let at = ((ty * 3) * 600 + tx * 3) * 3;
        let got = &px[(ty * 200 + tx) * 3..(ty * 200 + tx) * 3 + 3];
        assert_eq!(got, &s[at..at + 3], "pixel ({tx}, {ty})");
    }
    let spec16 = DatasetSpec {
        format: PixelFormat::Rgb16,
        ..wide
    };
    let mut v: Vec<u16> = vec![1_000; n];
    v[0] = 4_000;
    let (_, _, px) = thumbnail_rgb(&Samples::U16(v), &spec16).unwrap();
    assert_eq!(px[0], 255, "the brightest, white");
    let quarter = ((0.25f32).powf(1.0 / 2.2) * 255.0).round() as u8;
    assert_eq!(px[1], quarter, "a quarter of it, through the gamma");
}

fn derivation(source: &str, key: &str, output: &str) -> Derivation {
    Derivation {
        source: source.into(),
        key: key.into(),
        output: output.into(),
        provenance: json!({ "recipe": { "name": "denoise" }, "key": key }),
    }
}

/// A finished Bayer dataset of two frames in project `p`: its id.
pub(super) fn source(store: &Store) -> String {
    let (_pool, frames) = frames(bayer16(), 2);
    let mut w = store.create_dataset("p", spec(bayer16(), 2)).unwrap();
    for f in &frames {
        w.append(f).unwrap();
    }
    w.finish().unwrap().id
}

/// A finished RGB result of `source`.
pub(super) fn result(store: &Store, source: &str, key: &str, output: &str) -> String {
    let mut w = store
        .create_result(
            source,
            DatasetSpec {
                kind: "result".into(),
                ..spec(PixelFormat::Rgb8, 2)
            },
            derivation(source, key, output),
        )
        .unwrap();
    for (t, s) in colour(PixelFormat::Rgb8, 2).into_iter().enumerate() {
        w.append_samples(s, meta(t as u64)).unwrap();
    }
    w.set_values(vec![
        json!({ "stats": { "mean": 1.0 } }),
        json!({ "stats": { "mean": 2.0 } }),
    ]);
    w.finish().unwrap().id
}

#[test]
fn a_result_is_beside_its_source_listed_with_it_and_found_by_its_key() {
    let scratch = Scratch::new();
    let store = Store::open(&scratch.0).unwrap();
    store.create_project("p").unwrap();
    let src = source(&store);
    let shown = result(&store, &src, "k1", "show");
    let smooth = result(&store, &src, "k1", "smooth");
    let other = result(&store, &src, "k2", "show");
    // In the source's folder, not listed in its project.
    let info = store.dataset(&shown).unwrap();
    assert_eq!(info.source.as_deref(), Some(src.as_str()));
    assert_eq!(info.project, "p");
    let src_info = store.dataset(&src).unwrap();
    assert_eq!(src_info.source, None);
    assert_eq!(info.path, src_info.path.join(RESULTS).join(&shown));
    let listed: Vec<String> = store
        .datasets("p")
        .unwrap()
        .into_iter()
        .map(|d| d.id)
        .collect();
    assert_eq!(listed, std::slice::from_ref(&src));
    // Listed with it, the newest first, and found by key, by output.
    let results: Vec<String> = store
        .results(&src)
        .unwrap()
        .into_iter()
        .map(|d| d.id)
        .collect();
    assert_eq!(results, [other.clone(), smooth.clone(), shown.clone()]);
    let found: Vec<(String, String)> = store
        .find_results(&src, "k1")
        .unwrap()
        .into_iter()
        .map(|(o, d)| (o, d.id))
        .collect();
    assert_eq!(
        found,
        [
            ("show".to_string(), shown.clone()),
            ("smooth".into(), smooth.clone())
        ]
    );
    assert!(store.find_results(&src, "k3").unwrap().is_empty());
    // Its metadata says what it was derived from, and its values.
    let r = store.read(&shown).unwrap();
    let m = r.metadata();
    assert_eq!(m.derived, Some(derivation(&src, "k1", "show")));
    assert_eq!(m.values.len(), 2);
    assert_eq!(m.values[1]["stats"]["mean"], 2.0);
    let on_disk = read_json(&scratch.0.join(&info.path).join(METADATA));
    assert_eq!(on_disk["derived"]["key"], "k1");
    assert_eq!(r.read(1).unwrap(), colour(PixelFormat::Rgb8, 2).remove(1));
    // A dataset of the instrument's has neither.
    let plain = read_json(&scratch.0.join(&src_info.path).join(METADATA));
    assert!(plain.get("derived").is_none() && plain.get("values").is_none());
    // And after a restart, the same.
    drop(store);
    let store = Store::open(&scratch.0).unwrap();
    assert_eq!(store.find_results(&src, "k1").unwrap().len(), 2);
    assert_eq!(store.results(&src).unwrap().len(), 3);
}

#[test]
fn deleting_a_source_deletes_its_results_and_a_result_goes_alone() {
    let scratch = Scratch::new();
    let store = Store::open(&scratch.0).unwrap();
    store.create_project("p").unwrap();
    let src = source(&store);
    let a = result(&store, &src, "k1", "show");
    let b = result(&store, &src, "k2", "show");
    let a_dir = scratch.0.join(store.dataset(&a).unwrap().path);
    store.delete(&a).unwrap();
    assert!(!a_dir.exists());
    assert_eq!(store.dataset(&a).unwrap_err().kind(), ErrorKind::NotFound);
    assert_eq!(store.results(&src).unwrap().len(), 1);
    assert!(store.dataset(&src).is_ok(), "its source stays");
    let src_dir = scratch.0.join(store.dataset(&src).unwrap().path);
    store.delete(&src).unwrap();
    assert!(!src_dir.exists());
    for id in [&src, &b] {
        assert_eq!(
            store.dataset(id).unwrap_err().kind(),
            ErrorKind::NotFound,
            "{id}"
        );
    }
    assert!(store.datasets("p").unwrap().is_empty());
}

#[test]
fn an_unfinished_result_leaves_nothing_and_a_crashs_is_cleared() {
    let scratch = Scratch::new();
    let store = Store::open(&scratch.0).unwrap();
    store.create_project("p").unwrap();
    let src = source(&store);
    let new = |store: &Store| {
        store
            .create_result(
                &src,
                spec(PixelFormat::Rgb8, 2),
                derivation(&src, "k", "show"),
            )
            .unwrap()
    };
    let mut w = new(&store);
    w.append_samples(colour(PixelFormat::Rgb8, 1).remove(0), meta(0))
        .unwrap();
    let dir = scratch
        .0
        .join(store.dataset(&src).unwrap().path)
        .join(RESULTS)
        .join(w.id());
    assert!(dir.exists());
    assert!(
        store.find_results(&src, "k").unwrap().is_empty(),
        "not while it is written"
    );
    assert!(store.results(&src).unwrap().is_empty());
    drop(w);
    assert!(!dir.exists());
    // A crash: never dropped; cleared when the store next opens, the source kept.
    let mut w = new(&store);
    w.append_samples(colour(PixelFormat::Rgb8, 1).remove(0), meta(0))
        .unwrap();
    let crashed = w.id().to_string();
    std::mem::forget(w);
    drop(store);
    let store = Store::open(&scratch.0).unwrap();
    assert_eq!(
        store.dataset(&crashed).unwrap_err().kind(),
        ErrorKind::NotFound
    );
    assert!(store.dataset(&src).is_ok());
    // Deleting a source with a result being written takes that too.
    let w = new(&store);
    let writing = w.id().to_string();
    std::mem::forget(w);
    store.delete(&src).unwrap();
    assert_eq!(
        store.dataset(&writing).unwrap_err().kind(),
        ErrorKind::NotFound
    );
}

#[test]
fn bad_results_and_samples_are_refused() {
    let scratch = Scratch::new();
    let store = Store::open(&scratch.0).unwrap();
    store.create_project("p").unwrap();
    let src = source(&store);
    let res = result(&store, &src, "k", "show");
    let rgb = || spec(PixelFormat::Rgb8, 1);
    // Of no dataset; of a result; derived, it says, from another.
    let e = store
        .create_result("nothing", rgb(), derivation("nothing", "k", "o"))
        .unwrap_err();
    assert_eq!(e.kind(), ErrorKind::NotFound);
    let e = store
        .create_result(&res, rgb(), derivation(&res, "k", "o"))
        .unwrap_err();
    assert!(e.to_string().contains("is a result"), "{e}");
    let e = store
        .create_result(&src, rgb(), derivation(&res, "k", "o"))
        .unwrap_err();
    assert!(e.to_string().contains("derived from"), "{e}");
    assert_eq!(store.results(&src).unwrap().len(), 1);
    // Samples of the wrong count or width.
    let mut w = store
        .create_result(&src, rgb(), derivation(&src, "k2", "o"))
        .unwrap();
    let e = w
        .append_samples(Samples::U8(vec![0; 64 * 48]), meta(0))
        .unwrap_err();
    assert!(e.to_string().contains("3072 1-byte samples"), "{e}");
    assert!(e.to_string().contains("takes 9216 1-byte samples"), "{e}");
    let e = w
        .append_samples(Samples::U16(vec![0; 64 * 48 * 3]), meta(0))
        .unwrap_err();
    assert_eq!(e.kind(), ErrorKind::InvalidArgument);
    w.append_samples(colour(PixelFormat::Rgb8, 1).remove(0), meta(0))
        .unwrap();
    let e = w
        .append_samples(colour(PixelFormat::Rgb8, 1).remove(0), meta(1))
        .unwrap_err();
    assert!(e.to_string().contains("holds 1 frames"), "{e}");
}
