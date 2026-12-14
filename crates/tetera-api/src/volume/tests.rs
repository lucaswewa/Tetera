//! P3.07a′: volumes over HTTP. The header's bytes; a box cut at the edge, and the level that
//! holds it; and over HTTP, `meta`, slices along each axis and bricks against the voxels kept,
//! through the look or as they are, and what isn't in the volume refused. P4.10c: bricks made a
//! few at a time, the rest waiting their turn, and one given up while it waits never made.

use super::*;
use crate::instrument::tests::instrument;
use crate::server::{Options, Roots, build_from};
use crate::tests::Scratch;
use serde_json::{Value, json};
use teta_wot::testing::TestClient;
use tetera_core::PixelFormat;
use tetera_core::frame::meta::FrameMeta;
use tetera_store::artifact::kinds::volume_levels;
use tetera_store::{DatasetSpec, Maker, NewArtifact, Samples};

/// A server, its store, and a dataset to keep artifacts with.
async fn bench(scratch: &Scratch) -> (TestClient, Arc<Store>, String) {
    let roots = Roots::make(scratch.0.join("data"), scratch.0.join("scratch")).unwrap();
    let service = build_from(Arc::new(instrument()), roots, Options::default()).unwrap();
    let store = service.store().clone();
    store.create_project("p").unwrap();
    let spec = DatasetSpec {
        name: "a stack".into(),
        kind: "stack".into(),
        format: PixelFormat::Rgb8,
        width: 4,
        height: 4,
        frames: 1,
        pixel_size_um: 0.5,
        interval_s: 0.0,
        z_step_um: None,
        instrument: json!({}),
    };
    let mut w = store.create_dataset("p", spec).unwrap();
    w.append_samples(Samples::U8(vec![0; 48]), FrameMeta::default())
        .unwrap();
    let dataset = w.finish().unwrap().id;
    let client = TestClient::start(service.into_inner()).await.unwrap();
    (client, store, dataset)
}

/// Keeps `contents` with `dataset`, a part a plane: its id.
fn keep(store: &Store, dataset: &str, contents: Value, planes: Vec<Pixels>) -> String {
    let new: NewArtifact =
        serde_json::from_value(json!({ "name": "a", "contents": contents })).unwrap();
    let maker = Maker {
        extension: None,
        version: "1".into(),
        id: "test".into(),
        parameters: Value::Null,
    };
    let mut w = store.create_artifact(dataset, new, maker, None).unwrap();
    for (k, plane) in (0..).zip(planes) {
        w.pixels(k, plane).unwrap();
    }
    w.finish().unwrap().id
}

/// Sample `c` of voxel (x, y, z) of the colour volume the tests keep.
fn sample(x: u32, y: u32, z: u32, c: u32) -> u8 {
    ((x + 2 * y + 3 * z + 85 * c) % 256) as u8
}

/// The colour volume's planes, of `size`, each pixel's channels together, as an extension gives
/// them.
fn planes([w, h, d]: [u32; 3]) -> Vec<Pixels> {
    (0..d)
        .map(|z| {
            let samples = (0..h)
                .flat_map(|y| (0..w).flat_map(move |x| (0..3).map(move |c| sample(x, y, z, c))))
                .collect();
            Pixels::U8(samples)
        })
        .collect()
}

/// `GET path`: its status and body.
async fn fetch(client: &TestClient, path: &str) -> (u16, Vec<u8>) {
    let answer = client.get(path).await;
    (answer.status.as_u16(), answer.body.to_vec())
}

#[test]
fn the_header_is_64_bytes_each_field_in_its_place() {
    let header = Header {
        sample: SampleType::U16,
        channels: 3,
        level: 2,
        size: [10, 20, 30],
        at: [1, 2, 3],
        scale: [4, 4, 2],
        voxel_um: [0.5, 0.5, 2.0],
    };
    let bytes = header.to_bytes();
    assert_eq!(&bytes[..4], b"TVOL");
    assert_eq!(bytes[4..6], [1, 0]);
    assert_eq!((bytes[6], bytes[7]), (1, 3));
    let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    assert_eq!(word(8), 2);
    assert_eq!([word(12), word(16), word(20)], [10, 20, 30]);
    assert_eq!([word(24), word(28), word(32)], [1, 2, 3]);
    assert_eq!([word(36), word(40), word(44)], [4, 4, 2]);
    assert_eq!(
        [word(48), word(52), word(56)].map(f32::from_bits),
        [0.5, 0.5, 2.0]
    );
    assert_eq!(word(60), 0);
    assert_eq!(Header::from_bytes(&bytes).unwrap(), header);
    for (sample, code) in [(SampleType::U8, 0), (SampleType::F32, 2)] {
        let bytes = Header { sample, ..header }.to_bytes();
        assert_eq!(bytes[6], code);
        assert_eq!(Header::from_bytes(&bytes).unwrap().sample, sample);
    }
    // What isn't one is refused.
    let changed = |at: usize, to: u8| {
        let mut b = bytes;
        b[at] = to;
        Header::from_bytes(&b).unwrap_err().to_string()
    };
    assert!(changed(0, b'X').contains("doesn't begin with TVOL"));
    assert!(changed(4, 2).contains("version 2, not 1"));
    assert!(changed(6, 3).contains("samples of code 3"));
    let short = Header::from_bytes(&bytes[..63]).unwrap_err();
    assert!(short.to_string().contains("fewer than 64 bytes"));
}

#[test]
fn a_box_is_cut_at_the_edge_and_served_at_the_finest_level_that_holds_it() {
    let whole = [600, 40, 9];
    assert_eq!(cut([0; 3], [None; 3], whole), Some(([0; 3], whole)));
    assert_eq!(
        cut([590, 30, 8], [Some(50), Some(5), Some(4)], whole),
        Some(([590, 30, 8], [10, 5, 1]))
    );
    assert_eq!(
        cut([599, 0, 0], [None, Some(1), None], whole),
        Some(([599, 0, 0], [1, 1, 9]))
    );
    // Nothing of it in the volume.
    assert_eq!(cut([600, 0, 0], [None; 3], whole), None);
    assert_eq!(cut([0, 0, 9], [None; 3], whole), None);
    assert_eq!(cut([0; 3], [Some(0), None, None], whole), None);

    // Cubes: 600 × 40 × 9, then 300 × 20 × 5, then 150 × 10 × 3.
    let levels = volume_levels(whole, None, None);
    assert_eq!(levels.len(), 3);
    let all = 600 * 40 * 9;
    assert_eq!(
        level_for(&levels, [0; 3], whole, all),
        Some((0, [0; 3], whole))
    );
    assert_eq!(
        level_for(&levels, [0; 3], whole, all - 1),
        Some((1, [0; 3], [300, 20, 5]))
    );
    assert_eq!(
        level_for(&levels, [0; 3], whole, 300 * 20 * 5 - 1),
        Some((2, [0; 3], [150, 10, 3]))
    );
    assert_eq!(level_for(&levels, [0; 3], whole, 150 * 10 * 3 - 1), None);
    // Each end rounded out: 3 to 5 is 1 to 3 at half, 3 to 6 is 0 to 2 at a quarter.
    assert_eq!(
        level_for(&levels, [3, 3, 3], [2, 3, 3], 2 * 3 * 3 - 1),
        Some((1, [1, 1, 1], [2, 2, 2]))
    );
    // A box across coarser voxels' edges may need as many of them: 8 at a quarter too.
    assert_eq!(
        level_for(&levels, [3, 3, 3], [2, 3, 3], 8),
        Some((1, [1, 1, 1], [2, 2, 2]))
    );
    assert_eq!(level_for(&levels, [3, 3, 3], [2, 3, 3], 7), None);
    assert_eq!(
        level_for(&levels, [4, 4, 0], [4, 4, 4], 1),
        Some((2, [1, 1, 0], [1, 1, 1]))
    );
}

#[tokio::test]
async fn slices_and_bricks_are_the_voxels_kept() {
    let scratch = Scratch::new();
    let (client, store, dataset) = bench(&scratch).await;
    let size = [600, 40, 9];
    let contents = json!({
        "kind": "volume", "width": 600, "height": 40, "planes": 9, "channels": 3,
        "sample": "u8", "pixel_size_um": 0.5, "z_step_um": 0.5,
    });
    let id = keep(&store, &dataset, contents, planes(size));

    let (status, body) = fetch(&client, &volume_path(&id, "meta")).await;
    assert_eq!(status, 200);
    let meta: Meta = serde_json::from_slice(&body).unwrap();
    assert_eq!(
        meta,
        Meta {
            id: id.clone(),
            channels: 3,
            sample: SampleType::U8,
            pixel_size_um: Some(0.5),
            z_step_um: Some(0.5),
            levels: volume_levels(size, Some(0.5), Some(0.5)),
        }
    );

    // Slices along each axis, against the voxels written.
    let reference = |at: [u32; 3], n: [u32; 3]| -> Vec<u8> {
        let mut v = Vec::new();
        for z in at[2]..at[2] + n[2] {
            for y in at[1]..at[1] + n[1] {
                for x in at[0]..at[0] + n[0] {
                    v.extend((0..3).map(|c| sample(x, y, z, c)));
                }
            }
        }
        v
    };
    for (axis, at, boxed, n) in [
        ("x", 7, [7, 0, 0], [1, 40, 9]),
        ("y", 39, [0, 39, 0], [600, 1, 9]),
        ("z", 4, [0, 0, 4], [600, 40, 1]),
    ] {
        let (status, body) = fetch(
            &client,
            &format!("{}?axis={axis}&at={at}", volume_path(&id, "slice")),
        )
        .await;
        assert_eq!(status, 200, "{axis}");
        let header = Header::from_bytes(&body).unwrap();
        assert_eq!(
            (header.level, header.at, header.size),
            (0, boxed, n),
            "{axis}"
        );
        assert_eq!(body[HEADER..], reference(boxed, n), "{axis}");
    }

    // A slice of a coarser level, as the store reads it; its voxel twice the size.
    let volume = store.volume(&id).unwrap();
    let path = format!("{}?axis=z&at=2&level=1", volume_path(&id, "slice"));
    let (_, body) = fetch(&client, &path).await;
    let header = Header::from_bytes(&body).unwrap();
    assert_eq!(
        (header.level, header.scale, header.voxel_um),
        (1, [2, 2, 2], [1.0, 1.0, 1.0])
    );
    let Pixels::U8(kept) = volume.read(1, [0, 0, 2], [300, 20, 1]).unwrap().voxels else {
        panic!("not 8 bits")
    };
    assert_eq!(body[HEADER..], kept);

    // A brick of the whole, within its budget at the finest; and past it, at the next.
    let (_, body) = fetch(&client, &volume_path(&id, "brick")).await;
    let header = Header::from_bytes(&body).unwrap();
    assert_eq!((header.level, header.size), (0, size));
    assert_eq!(body[HEADER..], reference([0; 3], size));
    // Each answer says how long it took on the server, in ms: some, and no longer than its round
    // trip.
    for (route, from) in [("meta", "meta"), ("brick", "read")] {
        let began = std::time::Instant::now();
        let answer = client.get(&volume_path(&id, route)).await;
        let trip = began.elapsed().as_secs_f64() * 1e3;
        let timing = answer.header("server-timing").unwrap();
        let (named, took) = timing.split_once(";dur=").unwrap();
        assert_eq!(named, from);
        let took: f64 = took.parse().unwrap();
        // Above 0: each reads the index, which takes more than the µs its three decimals show.
        assert!(took > 0.0 && took <= trip, "{timing} in a {trip} ms trip");
    }
    // The most a brick may ask for, 512³, is allowed.
    let path = format!("{}?voxels={MOST_VOXELS}", volume_path(&id, "brick"));
    assert_eq!(fetch(&client, &path).await.0, 200);
    let path = format!("{}?voxels={}", volume_path(&id, "brick"), 600 * 40 * 9 - 1);
    let (_, body) = fetch(&client, &path).await;
    let header = Header::from_bytes(&body).unwrap();
    assert_eq!(
        (header.level, header.at, header.size),
        (1, [0; 3], [300, 20, 5])
    );
    let Pixels::U8(kept) = volume.read(1, [0; 3], [300, 20, 5]).unwrap().voxels else {
        panic!("not 8 bits")
    };
    assert_eq!(body[HEADER..], kept);

    // A box past the edge, cut.
    let path = format!("{}?x=590&y=38&z=7&w=50&h=50", volume_path(&id, "brick"));
    let (_, body) = fetch(&client, &path).await;
    let header = Header::from_bytes(&body).unwrap();
    assert_eq!((header.at, header.size), ([590, 38, 7], [10, 2, 2]));
    assert_eq!(body[HEADER..], reference([590, 38, 7], [10, 2, 2]));
    client.stop().await;
}

#[tokio::test]
async fn deeper_samples_are_shown_through_the_look_or_given_as_they_are() {
    let scratch = Scratch::new();
    let (client, store, dataset) = bench(&scratch).await;
    let value = |x: u32, y: u32, z: u32| (x * 1000 + y * 100 + z * 7) as u16;
    let deep: Vec<Pixels> = (0..3)
        .map(|z| {
            Pixels::U16(
                (0..5)
                    .flat_map(|y| (0..60).map(move |x| value(x, y, z)))
                    .collect(),
            )
        })
        .collect();
    let contents = json!({
        "kind": "volume", "width": 60, "height": 5, "planes": 3, "sample": "u16",
    });
    let id = keep(&store, &dataset, contents, deep);
    let all =
        || (0..3).flat_map(|z| (0..5).flat_map(move |y| (0..60).map(move |x| value(x, y, z))));

    // Through the look, the default 0 to 65,535, and one given.
    let brick = volume_path(&id, "brick");
    for (query, look) in [
        ("", LookQuery::default()),
        (
            "?black=1000&white=40000&gamma=2.2",
            LookQuery {
                black: Some(1000.0),
                white: Some(40000.0),
                gamma: Some(2.2),
            },
        ),
    ] {
        let (status, body) = fetch(&client, &format!("{brick}{query}")).await;
        assert_eq!(status, 200, "{query}");
        let header = Header::from_bytes(&body).unwrap();
        assert_eq!((header.sample, header.channels), (SampleType::U8, 1));
        // A voxel of unknown size is 0.
        assert_eq!(header.voxel_um, [0.0; 3]);
        let look = Look::new(look, SampleType::U16).unwrap();
        let shown: Vec<u8> = all().map(|v| look.show(f64::from(v))).collect();
        assert_eq!(body[HEADER..], shown, "{query}");
    }
    // As they are: 16-bit, little-endian.
    let (_, body) = fetch(&client, &format!("{brick}?raw=true")).await;
    assert_eq!(Header::from_bytes(&body).unwrap().sample, SampleType::U16);
    let raw: Vec<u8> = all().flat_map(u16::to_le_bytes).collect();
    assert_eq!(body[HEADER..], raw);

    // Floats, as they are and through the look, 0 to 1 by default.
    let floats: Vec<f32> = (0..8).map(|k| k as f32 / 4.0 - 0.5).collect();
    let contents = json!({
        "kind": "volume", "width": 4, "height": 2, "planes": 1, "sample": "f32",
    });
    let id = keep(
        &store,
        &dataset,
        contents,
        vec![Pixels::F32(floats.clone())],
    );
    let (_, body) = fetch(
        &client,
        &format!("{}?axis=z&at=0&raw=true", volume_path(&id, "slice")),
    )
    .await;
    assert_eq!(Header::from_bytes(&body).unwrap().sample, SampleType::F32);
    let raw: Vec<u8> = floats.iter().flat_map(|f| f.to_le_bytes()).collect();
    assert_eq!(body[HEADER..], raw);
    let (_, body) = fetch(
        &client,
        &format!("{}?axis=z&at=0", volume_path(&id, "slice")),
    )
    .await;
    assert_eq!(body[HEADER..], [0, 0, 0, 64, 128, 191, 255, 255]);
    client.stop().await;
}

#[tokio::test]
async fn a_depth_map_is_read_as_a_volume_of_one_plane_its_heights_as_they_are() {
    let scratch = Scratch::new();
    let (client, store, dataset) = bench(&scratch).await;
    // Heights in µm, a gap where it was unclear.
    let (w, h) = (6_u32, 4_u32);
    let heights: Vec<f32> = (0..w * h)
        .map(|i| match i {
            9 => f32::NAN,
            _ => 1000.0 + i as f32 * 0.25,
        })
        .collect();
    let contents = json!({
        "kind": "image", "width": w, "height": h, "channels": 1, "sample": "f32",
        "pixel_size_um": 0.5,
    });
    let id = keep(
        &store,
        &dataset,
        contents,
        vec![Pixels::F32(heights.clone())],
    );

    let (status, body) = fetch(&client, &volume_path(&id, "meta")).await;
    assert_eq!(status, 200);
    let meta: Meta = serde_json::from_slice(&body).unwrap();
    let one = VolumeLevel {
        size: [w, h, 1],
        scale: [1, 1, 1],
    };
    assert_eq!(
        meta,
        Meta {
            id: id.clone(),
            channels: 1,
            sample: SampleType::F32,
            pixel_size_um: Some(0.5),
            z_step_um: None,
            levels: vec![one],
        }
    );

    let floats = |body: &[u8]| -> Vec<u32> {
        body[HEADER..]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| u32::from_le_bytes(*b))
            .collect()
    };
    let bits = |v: &[f32]| v.iter().map(|x| x.to_bits()).collect::<Vec<_>>();
    // The whole of it as a brick, as the page reads it; and its one slice along z.
    for path in [
        format!("{}?raw=true&voxels={}", volume_path(&id, "brick"), w * h),
        format!("{}?axis=z&at=0&raw=true", volume_path(&id, "slice")),
    ] {
        let (status, body) = fetch(&client, &path).await;
        assert_eq!(status, 200, "{path}");
        let header = Header::from_bytes(&body).unwrap();
        assert_eq!(
            (header.sample, header.channels, header.size, header.at),
            (SampleType::F32, 1, [w, h, 1], [0, 0, 0]),
            "{path}"
        );
        // Its plane's depth isn't known: it has one.
        assert_eq!(header.voxel_um, [0.5, 0.5, 0.0], "{path}");
        assert_eq!(floats(&body), bits(&heights), "{path}");
    }
    // A column of it, along x: its pixels down the column.
    let path = format!("{}?axis=x&at=3&raw=true", volume_path(&id, "slice"));
    let (status, body) = fetch(&client, &path).await;
    assert_eq!(status, 200);
    let column: Vec<f32> = (0..h).map(|y| heights[(y * w + 3) as usize]).collect();
    assert_eq!(floats(&body), bits(&column));
    // A second plane isn't there.
    let path = format!("{}?axis=z&at=1", volume_path(&id, "slice"));
    let (status, body) = fetch(&client, &path).await;
    assert_eq!(
        (status, String::from_utf8_lossy(&body).into_owned()),
        (400, "a slice at 1 along z of level 0's 1".to_owned())
    );
}

#[tokio::test]
async fn what_isnt_a_finished_volume_or_isnt_in_it_is_refused() {
    let scratch = Scratch::new();
    let (client, store, dataset) = bench(&scratch).await;
    let id = keep(
        &store,
        &dataset,
        json!({ "kind": "volume", "width": 600, "height": 40, "planes": 9, "channels": 3, "sample": "u8" }),
        planes([600, 40, 9]),
    );
    let image = keep(
        &store,
        &dataset,
        json!({ "kind": "image", "width": 2, "height": 2, "channels": 3, "sample": "u8" }),
        vec![Pixels::U8(vec![0; 12])],
    );
    // One still being written isn't found.
    let new: NewArtifact = serde_json::from_value(json!({ "name": "open", "contents": {
        "kind": "volume", "width": 4, "height": 4, "planes": 2, "sample": "u8",
    }}))
    .unwrap();
    let maker = Maker {
        extension: None,
        version: "1".into(),
        id: "test".into(),
        parameters: Value::Null,
    };
    let mut open = store.create_artifact(&dataset, new, maker, None).unwrap();
    open.pixels(0, Pixels::U8(vec![0; 16])).unwrap();
    let writing = open.id().to_owned();
    let slice = volume_path(&id, "slice");
    let brick = volume_path(&id, "brick");
    for (path, status, says) in [
        (volume_path(&writing, "meta"), 404, "no artifact"),
        (volume_path("nothing", "meta"), 404, "no artifact nothing"),
        (
            volume_path(&image, "brick"),
            404,
            "is an image of 3 channels: only one of one is read as a volume",
        ),
        (
            format!("{slice}?axis=z&at=9"),
            400,
            "a slice at 9 along z of level 0's 9",
        ),
        (
            format!("{slice}?axis=x&at=300&level=1"),
            400,
            "a slice at 300 along x of level 1's 300",
        ),
        (
            format!("{slice}?axis=x&at=0&level=3"),
            400,
            "level 3 of a volume of 3",
        ),
        (format!("{slice}?axis=w&at=0"), 400, "a slice takes axis"),
        (format!("{slice}?at=0"), 400, "a slice takes axis"),
        (
            format!("{slice}?axis=x&at=0&colour=1"),
            400,
            "a slice takes axis",
        ),
        (
            format!("{brick}?x=600"),
            400,
            "a box at (600, 0, 0) holds no voxels of a volume of 600 × 40 × 9",
        ),
        (format!("{brick}?d=0"), 400, "holds no voxels"),
        (
            format!("{brick}?voxels={}", MOST_VOXELS + 1),
            400,
            "a brick of at most 134217728 voxels",
        ),
        (
            format!("{brick}?voxels=100"),
            400,
            "no level holds the box in 100 voxels: the coarsest needs 4500",
        ),
        (
            format!("{brick}?black=9&white=9"),
            400,
            "must be above its black",
        ),
        (format!("{brick}?w=-1"), 400, "a brick takes x, y, z"),
    ] {
        let answer = client.get(&path).await;
        assert_eq!(answer.status.as_u16(), status, "{path}");
        let text = String::from_utf8_lossy(&answer.body);
        assert!(text.contains(says), "{path}: {text}");
    }
    drop(open);
    client.stop().await;
}

/// A brick of the whole of volume `id`, as its route's handler answers it, with `turns`.
fn whole(
    store: &Arc<Store>,
    turns: &Arc<Turns>,
    id: &str,
) -> impl Future<Output = Response> + use<> {
    let volumes = Volumes {
        store: store.clone(),
        turns: turns.clone(),
    };
    let query: BrickQuery = serde_json::from_value(json!({})).unwrap();
    brick(State(volumes), Path(id.to_owned()), Ok(Query(query)))
}

/// What `f` gives, polled once: none while it waits.
fn now<F: Future>(f: std::pin::Pin<&mut F>) -> Option<F::Output> {
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    match f.poll(&mut cx) {
        std::task::Poll::Ready(out) => Some(out),
        std::task::Poll::Pending => None,
    }
}

#[tokio::test]
async fn bricks_past_the_limit_wait_their_turn() {
    let scratch = Scratch::new();
    let (_client, store, dataset) = bench(&scratch).await;
    let contents = json!({
        "kind": "volume", "width": 8, "height": 4, "planes": 2, "channels": 3, "sample": "u8",
    });
    let id = keep(&store, &dataset, contents, planes([8, 4, 2]));
    let turns = Arc::new(Turns::new(BRICKS_AT_ONCE));

    // The limit's worth of turns taken at once, and the next brick waits.
    let mut held = Vec::new();
    for _ in 0..BRICKS_AT_ONCE {
        let turn = now(std::pin::pin!(turns.take()));
        held.push(turn.expect("a turn under the limit is taken at once"));
    }
    let next = tokio::spawn(whole(&store, &turns, &id));
    while turns.waiting() == 0 && !next.is_finished() {
        tokio::task::yield_now().await;
    }
    assert!(!next.is_finished(), "past the limit, a brick waits");
    assert_eq!(turns.waiting(), 1);

    // One made, and the one waiting has its turn, and its voxels.
    drop(held.pop());
    let answer = next.await.unwrap();
    assert_eq!(answer.status(), StatusCode::OK);
    assert_eq!(turns.waiting(), 0);
    let body = teta_wot::http::axum::body::to_bytes(answer.into_body(), usize::MAX)
        .await
        .unwrap();
    let voxels: Vec<u8> = (0..2)
        .flat_map(|z| {
            (0..4).flat_map(move |y| {
                (0..8).flat_map(move |x| (0..3).map(move |c| sample(x, y, z, c)))
            })
        })
        .collect();
    assert_eq!(&body[HEADER..], voxels);
    // Its turn given back once it was made.
    assert_eq!(turns.permits.available_permits(), 1);
}

#[tokio::test]
async fn a_brick_given_up_while_it_waits_is_never_made() {
    let scratch = Scratch::new();
    let (_client, store, dataset) = bench(&scratch).await;
    let contents = json!({
        "kind": "volume", "width": 8, "height": 4, "planes": 2, "channels": 3, "sample": "u8",
    });
    let id = keep(&store, &dataset, contents, planes([8, 4, 2]));
    let turns = Arc::new(Turns::new(BRICKS_AT_ONCE));
    let mut held = Vec::new();
    for _ in 0..BRICKS_AT_ONCE {
        held.push(turns.take().await);
    }

    // Asked for, waiting, and given up, as a browser does when the brick is no longer needed.
    let mut asked = Box::pin(whole(&store, &turns, &id));
    assert!(now(asked.as_mut()).is_none());
    assert_eq!(turns.waiting(), 1);
    drop(asked);
    assert_eq!(turns.waiting(), 0, "given up, it no longer waits");

    // The turns given back are all there: none went to the brick given up.
    held.clear();
    assert_eq!(turns.permits.available_permits(), BRICKS_AT_ONCE);
}
