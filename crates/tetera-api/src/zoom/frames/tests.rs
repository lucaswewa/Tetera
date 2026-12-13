//! Frames developed and kept (P4.08b): each level read back from its file; within the limit,
//! those used least lately dropped with their files; one developed once for all who ask at
//! once; and one given up before its turn, never. Over HTTP, a frame's description and its
//! tiles against the frame developed by hand, and what isn't there refused.

use super::*;
use crate::tests::Scratch;
use crate::zoom::cache::ZoomLimits;
use crate::zoom::tests::bench_with;
use crate::zoom::{dzi, frame_dzi_path, tile_file};
use serde_json::json;
use std::sync::atomic::AtomicUsize;
use tetera_core::PixelFormat;
use tetera_core::frame::format::BayerPattern;
use tetera_core::frame::meta::FrameMeta;
use tetera_store::{DatasetSpec, Samples, Store};

/// A picture of `size`, its samples told apart by their place, channel and `seed`.
fn picture(size: [u32; 2], channels: u8, seed: u32) -> Region {
    let planes = (0..u32::from(channels)).flat_map(|c| {
        (0..size[0] * size[1]).map(move |i| ((i * 7 + c * 50 + seed * 31) % 251) as u8)
    });
    Region {
        size,
        channels,
        planes: Pixels::U8(planes.collect()),
    }
}

fn files(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[tokio::test(flavor = "multi_thread")]
async fn a_frames_levels_read_back_from_its_file_in_parts() {
    let scratch = Scratch::new();
    let frames = Arc::new(Frames::open(&scratch.0.join("f"), 10 << 20).unwrap());
    let first = picture([601, 300], 3, 0);
    let sixteen = Region {
        size: [300, 5],
        channels: 1,
        planes: Pixels::U16((0..1_500).map(|i| i * 43).collect()),
    };
    for (n, image) in [first, sixteen].into_iter().enumerate() {
        let given = image.clone();
        let (kept, was) = frames
            .get(("a".into(), n as u64), || Ok(given))
            .await
            .unwrap();
        assert!(!was);
        assert_eq!(kept.id(), format!("a, frame {n}"));
        assert_eq!(kept.levels(), halving(image.size));
        assert_eq!(
            (kept.channels(), kept.sample()),
            (image.channels, image.planes.sample())
        );
        let mut level = image;
        for (k, size) in halving(level.size).into_iter().enumerate() {
            if k > 0 {
                level = level.halved();
            }
            assert_eq!(kept.read(k, [0, 0], size).unwrap(), level, "level {k}");
            // A part that touches no edge but the last row's.
            let (at, part) = ([size[0] / 3, size[1] - 2], [size[0] / 4, 2]);
            let got = kept.read(k, at, part).unwrap();
            assert_eq!(got.planes, cut(&level, at, part), "level {k}, a part");
        }
        assert_eq!(kept.bytes(), std::fs::metadata(&kept.path).unwrap().len());
    }
    assert_eq!(
        frames.used(),
        files(&scratch.0.join("f"))
            .iter()
            .map(|f| {
                std::fs::metadata(scratch.0.join("f").join(f))
                    .unwrap()
                    .len()
            })
            .sum::<u64>()
    );
}

/// `size` of `whole`'s pixels at `at`, its planes one after another.
fn cut(whole: &Region, at: [u32; 2], size: [u32; 2]) -> Pixels {
    let [w, h] = whole.size;
    let places: Vec<usize> = (0..u32::from(whole.channels))
        .flat_map(|c| (at[1]..at[1] + size[1]).map(move |y| (c * h + y) * w))
        .flat_map(|row| (at[0]..at[0] + size[0]).map(move |x| (row + x) as usize))
        .collect();
    match &whole.planes {
        Pixels::U8(s) => Pixels::U8(places.iter().map(|i| s[*i]).collect()),
        Pixels::U16(s) => Pixels::U16(places.iter().map(|i| s[*i]).collect()),
        Pixels::F32(s) => Pixels::F32(places.iter().map(|i| s[*i]).collect()),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_frames_used_least_lately_go_first_and_their_files_once_they_are_let_go() {
    let scratch = Scratch::new();
    let dir = scratch.0.join("f");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("0.planes"), b"an earlier server's").unwrap();
    // Each takes 100 × 10 bytes; three fit.
    let frames = Arc::new(Frames::open(&dir, 3_500).unwrap());
    assert_eq!(files(&dir), Vec::<String>::new());
    let get = |n: u64| {
        let frames = frames.clone();
        async move {
            let image = picture([100, 10], 1, n as u32);
            frames.get(("a".into(), n), || Ok(image)).await.unwrap()
        }
    };
    for n in 0..3 {
        assert!(!get(n).await.1, "frame {n} wasn't kept");
    }
    assert!(get(0).await.1, "frame 0 is kept, and now used last");
    let (reading, _) = get(1).await;
    get(0).await;
    get(2).await;
    // One more: frame 1 goes, whose file stays while it is read.
    assert!(!get(3).await.1);
    assert_eq!(frames.used(), 3_000);
    assert_eq!(files(&dir).len(), 4);
    let image = picture([100, 10], 1, 1);
    assert_eq!(reading.read(0, [0, 0], [100, 10]).unwrap(), image);
    drop(reading);
    assert_eq!(files(&dir).len(), 3);
    for (n, kept) in [(0, true), (2, true), (3, true), (1, false)] {
        assert_eq!(get(n).await.1, kept, "frame {n}");
    }
    // One too large to keep is given, and goes.
    let large = picture([200, 20], 1, 9);
    let image = large.clone();
    let (given, _) = frames.get(("b".into(), 0), || Ok(image)).await.unwrap();
    assert_eq!(given.read(0, [0, 0], [200, 20]).unwrap(), large);
    drop(given);
    assert_eq!((files(&dir).len(), frames.used()), (3, 3_000));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_frame_is_developed_once_for_all_who_ask_and_not_for_one_who_gave_up() {
    let scratch = Scratch::new();
    let frames = Arc::new(Frames::open(&scratch.0.join("f"), 1 << 20).unwrap());
    let developed = Arc::new(AtomicUsize::new(0));
    let (go, wait) = std::sync::mpsc::channel::<()>();
    let (began, begins) = tokio::sync::oneshot::channel::<()>();
    let first = {
        let (frames, developed) = (frames.clone(), developed.clone());
        tokio::spawn(async move {
            let develop = move || {
                developed.fetch_add(1, Ordering::SeqCst);
                began.send(()).unwrap();
                wait.recv().unwrap();
                Ok(picture([8, 8], 1, 0))
            };
            frames.get(("a".into(), 0), develop).await.unwrap().1
        })
    };
    begins.await.unwrap();
    let ask = |n: u64| {
        let (frames, developed) = (frames.clone(), developed.clone());
        Box::pin(async move {
            let develop = move || {
                developed.fetch_add(1, Ordering::SeqCst);
                Ok(picture([8, 8], 1, n as u32))
            };
            frames.get(("a".into(), n), develop).await.unwrap().1
        })
    };
    // Others for the same frame, and one for another that is given up as it waits.
    let mut same = [ask(0), ask(0)];
    let mut other = ask(1);
    for waits in same.iter_mut().chain([&mut other]) {
        assert!(futures_poll(waits).await.is_none(), "it waits its turn");
    }
    drop(other);
    go.send(()).unwrap();
    assert!(!first.await.unwrap());
    for one in same {
        assert!(one.await, "kept by then");
    }
    assert_eq!(developed.load(Ordering::SeqCst), 1);
    // A frame that can't be developed leaves the turn to the next, and nothing kept.
    let why = frames
        .get(("a".into(), 2), || Err(Error::internal("no disk")))
        .await
        .unwrap_err();
    assert_eq!(why.message(), "no disk");
    assert!(!ask(2).await);
}

/// What `future` gives if it is ready at once.
async fn futures_poll<F: Future + Unpin>(future: &mut F) -> Option<F::Output> {
    std::future::poll_fn(|cx| {
        std::task::Poll::Ready(match std::pin::Pin::new(&mut *future).poll(cx) {
            std::task::Poll::Ready(out) => Some(out),
            std::task::Poll::Pending => None,
        })
    })
    .await
}

/// A dataset of two raw frames of 400 × 300, with no calibration: smooth, so that JPEG keeps
/// them closely, the second darker.
fn raw(store: &Store) -> String {
    let spec = DatasetSpec {
        name: "a stack".into(),
        kind: "stack".into(),
        format: PixelFormat::bayer16(BayerPattern::Rggb, 12).unwrap(),
        width: 400,
        height: 300,
        frames: 2,
        pixel_size_um: 0.5,
        interval_s: 0.0,
        z_step_um: Some(1.0),
        instrument: json!({}),
    };
    let mut writer = store.create_dataset("p", spec).unwrap();
    for k in 1..=2 {
        let at = |i: u32| (500 + 8 * (i % 400) / k) as u16;
        let samples = Samples::U16((0..400 * 300).map(at).collect());
        writer
            .append_samples(samples, FrameMeta::default())
            .unwrap();
    }
    writer.finish().unwrap().id
}

#[tokio::test(flavor = "multi_thread")]
async fn a_frame_is_served_as_deep_zoom_developed_once_and_not_after_its_dataset_goes() {
    let scratch = Scratch::new();
    let (client, store, _) = bench_with(&scratch, ZoomLimits::default()).await;
    let id = raw(&store);
    let path = |n: u64, rest: &str| format!("/api/v1/datasets/{id}/frames/{n}/{rest}");
    let answer = client.get(&frame_dzi_path(&id, 1)).await;
    assert_eq!(answer.status, 200, "{}", answer.text());
    assert_eq!(answer.body.to_vec(), dzi([400, 300]).into_bytes());
    let from = |timing: Option<&str>| timing.unwrap().split(';').next().unwrap().to_owned();
    assert_eq!(from(answer.header("server-timing")), "developed");

    // Its tiles against the recipe's own work, one edge tile and one of a level halved.
    let registry = tetera_pipeline::Registry::stock();
    let compute = tetera_compute::Compute::cpu_only().unwrap();
    let rig = tetera_workflows::develop::Darkroom {
        store: &store,
        calibrations: None,
        registry: &registry,
        compute: &compute,
    };
    for (n, level, tile) in [
        (1, 9, [1, 1]),
        (0, 9, [0, 0]),
        (1, 8, [0, 0]),
        (1, 7, [0, 0]),
    ] {
        let mut whole = tetera_workflows::develop::develop(rig, &id, n).unwrap();
        for _ in level..9 {
            whole = whole.halved();
        }
        let at = tile.map(|t| t * 256);
        let size = [0, 1].map(|k| 256.min(whole.size[k] - at[k]));
        let Pixels::U8(planes) = cut(&whole, at, size) else {
            panic!("8 bits");
        };
        let answer = client.get(&path(n, &tile_file(level, tile))).await;
        assert_eq!(answer.status, 200, "{}", answer.text());
        assert_eq!(answer.header("content-type"), Some("image/jpeg"));
        let got = tetera_imaging::jpeg::decode_rgb(&answer.body).unwrap();
        assert_eq!([got.width(), got.height()], size);
        let pixels = planes.len() / 3;
        let off: u64 = (0..pixels * 3)
            .map(|i| u64::from(got.data()[i].abs_diff(planes[(i % 3) * pixels + i / 3])))
            .sum();
        let mean = off as f64 / (pixels * 3) as f64;
        assert!(mean < 2.0, "frame {n}, level {level}: off by {mean}");
    }
    // Frame 1 was kept for its tiles, and its tile is now too.
    let again = client.get(&path(1, &tile_file(9, [1, 1]))).await;
    assert_eq!(from(again.header("server-timing")), "kept");
    let other = client.get(&path(1, &tile_file(9, [0, 1]))).await;
    assert_ne!(from(other.header("server-timing")), "developed");
    // The look is the tiles', and a bad one is said.
    let dark = client
        .get(&path(1, "image_files/0/0_0.jpg?black=254"))
        .await;
    let shown = tetera_imaging::jpeg::decode_rgb(&dark.body).unwrap();
    assert!(shown.data().iter().all(|v| *v < 10), "{:?}", shown.data());
    assert_eq!(client.get(&path(1, "image.dzi?black=x")).await.status, 400);

    for (rest, why) in [
        (
            path(2, "image.dzi"),
            format!("dataset {id} has 2 frames, from 0: there is no frame 2"),
        ),
        (
            path(1, "image_files/9/2_0.jpg"),
            format!("dataset {id}'s frame 1: no tile 2_0 at level 9, of 2 × 2 tiles"),
        ),
        (path(1, "labels.dzi"), "a frame has no labels".to_owned()),
        (
            format!("/api/v1/datasets/{id}/frames/01/image.dzi"),
            "\"01\" isn't a frame's number, from 0".to_owned(),
        ),
    ] {
        let answer = client.get(&rest).await;
        assert_eq!(
            (answer.status.as_u16(), answer.text()),
            (404, why),
            "{rest}"
        );
    }
    // Deleted, it isn't served though it is kept.
    store.delete(&id).unwrap();
    assert_eq!(client.get(&frame_dzi_path(&id, 1)).await.status, 404);
    client.stop().await;
}
