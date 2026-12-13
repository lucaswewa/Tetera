//! P3.03a: deep zoom. Deep Zoom's levels against a pyramid's; paths read to their end; the DZI
//! file; the look; and over HTTP, each level's tiles against the pyramid's pixels, the levels it
//! lacks made by averaging, and what isn't a tile refused. P3.03a′: tiles kept, and within their
//! limits. P3.03b: a pyramid exported as Deep Zoom's files, the same bytes as served.

use super::cache::{Blocks, FOLDER, ZoomLimits};
use super::levels::Levels;
use super::look::{Look, LookQuery};
use super::{Wanted, dzi, dzi_path, export, tile_file, tile_path, wanted};
use crate::instrument::tests::instrument;
use crate::server::{Options, Roots, build_from};
use crate::tests::{Scratch, ended, invoke};
use serde_json::{Value, json};
use std::io::Read;
use std::sync::Arc;
use std::time::Instant;
use teta_wot::testing::TestClient;
use tetera_core::frame::meta::FrameMeta;
use tetera_core::{ErrorKind, PixelFormat};
use tetera_store::artifact::kinds::SampleType;
use tetera_store::{DatasetSpec, Maker, NewArtifact, Pixels, Samples, Store};

/// A server, its store, and a dataset to keep artifacts with.
async fn bench(scratch: &Scratch) -> (TestClient, Arc<Store>, String) {
    bench_with(scratch, ZoomLimits::default()).await
}

/// The same, its deep zoom keeping what it does within `limits`.
pub(super) async fn bench_with(
    scratch: &Scratch,
    limits: ZoomLimits,
) -> (TestClient, Arc<Store>, String) {
    let roots = Roots::make(scratch.0.join("data"), scratch.0.join("scratch")).unwrap();
    let options = Options {
        zoom: limits,
        ..Options::default()
    };
    let service = build_from(Arc::new(instrument()), roots, options).unwrap();
    let store = service.store().clone();
    store.create_project("p").unwrap();
    let spec = DatasetSpec {
        name: "a scan".into(),
        kind: "scan".into(),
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

/// Keeps `contents` with `dataset`, given a part at a time: its id.
pub(super) fn keep(store: &Store, dataset: &str, contents: Value, parts: Vec<Pixels>) -> String {
    let new: NewArtifact =
        serde_json::from_value(json!({ "name": "a", "contents": contents })).unwrap();
    let maker = Maker {
        extension: None,
        version: "1".into(),
        id: "test".into(),
        parameters: Value::Null,
    };
    let mut w = store.create_artifact(dataset, new, maker, None).unwrap();
    for (k, part) in (0..).zip(parts) {
        w.pixels(k, part).unwrap();
    }
    w.finish().unwrap().id
}

/// A picture of `size` and `channels`, its samples interleaved, as numbers.
#[derive(Debug, Clone, PartialEq)]
struct Picture {
    size: [u32; 2],
    channels: usize,
    samples: Vec<f64>,
}

impl Picture {
    fn new(size: [u32; 2], channels: usize, value: impl Fn(u32, u32, usize) -> f64) -> Self {
        let mut samples = Vec::new();
        for y in 0..size[1] {
            for x in 0..size[0] {
                samples.extend((0..channels).map(|c| value(x, y, c)));
            }
        }
        Self {
            size,
            channels,
            samples,
        }
    }

    fn at(&self, x: u32, y: u32, c: usize) -> f64 {
        self.samples[(y as usize * self.size[0] as usize + x as usize) * self.channels + c]
    }

    /// Halved, each pixel the mean of the two by two it halves, or of fewer at an odd edge, then
    /// `kept` as its type keeps it.
    fn halved(&self, kept: fn(f64) -> f64) -> Self {
        let [w, h] = self.size;
        Self::new([w.div_ceil(2), h.div_ceil(2)], self.channels, |x, y, c| {
            let (mut sum, mut n) = (0.0, 0.0);
            for yy in 2 * y..(2 * y + 2).min(h) {
                for xx in 2 * x..(2 * x + 2).min(w) {
                    sum += self.at(xx, yy, c);
                    n += 1.0;
                }
            }
            kept(sum / n)
        })
    }

    /// `size` pixels at `at`, through `show`.
    fn cut(&self, at: [u32; 2], size: [u32; 2], show: impl Fn(f64) -> u8) -> Vec<u8> {
        let part = Self::new(size, self.channels, |x, y, c| {
            self.at(at[0] + x, at[1] + y, c)
        });
        part.samples.into_iter().map(show).collect()
    }

    /// Its samples as `sample`'s.
    fn pixels(&self, sample: SampleType) -> Pixels {
        let s = self.samples.iter();
        match sample {
            SampleType::U8 => Pixels::U8(s.map(|&v| v as u8).collect()),
            SampleType::U16 => Pixels::U16(s.map(|&v| v as u16).collect()),
            SampleType::F32 => Pixels::F32(s.map(|&v| v as f32).collect()),
        }
    }
}

/// Deep Zoom's levels of `first`, from 0, each from the next halved.
fn deep_zoom(first: &Picture, kept: fn(f64) -> f64) -> Vec<Picture> {
    let mut levels = vec![first.clone()];
    while levels[0].size != [1, 1] {
        let next = levels[0].halved(kept);
        levels.insert(0, next);
    }
    levels
}

/// The mosaic the tests serve: smooth, so that JPEG keeps it closely, and different
/// everywhere, so that a tile out of place shows. 1,000 × 700 in colour.
fn mosaic() -> Picture {
    Picture::new([1_000, 700], 3, |x, y, c| {
        let triangle = |v: u32| {
            f64::from(if v % 512 < 256 {
                v % 256
            } else {
                255 - v % 256
            })
        };
        match c {
            0 => (f64::from(x) * 255.0 / 999.0).round(),
            1 => (f64::from(y) * 255.0 / 699.0).round(),
            _ => triangle(x + 2 * y),
        }
    })
}

/// Pyramid `id`'s tile at `level`, `tile`, through `look`, as the server makes it before JPEG.
fn tile(store: &Store, id: &str, level: u32, tile: [u32; 2], look: &Look) -> (Vec<u8>, [u32; 2]) {
    let pyramid = store.pyramid(id).unwrap();
    let levels = Levels::new(pyramid.levels()).unwrap();
    let (image, kept) = levels
        .tile(&pyramid, level, tile, look, &Blocks::new(0))
        .unwrap();
    assert!(!kept, "nothing is kept within a limit of 0");
    (image.data().to_vec(), [image.width(), image.height()])
}

#[test]
fn deep_zooms_levels_halve_to_a_pixel_and_the_pyramids_are_found_among_them() {
    let one = Levels::new(&[[1, 1]]).unwrap();
    assert_eq!((one.top(), one.size(0), one.tiles(0)), (0, [1, 1], [1, 1]));
    let line = Levels::new(&[[257, 1]]).unwrap();
    assert_eq!(line.top(), 9);
    assert_eq!(line.size(8), [129, 1]);
    assert_eq!(line.size(0), [1, 1]);
    assert_eq!(Levels::new(&[[256, 100]]).unwrap().top(), 8);
    assert_eq!(Levels::new(&[[100, 512]]).unwrap().top(), 9);

    // As the store halves a pyramid written by regions: every level down to a tile is one.
    let levels = Levels::new(&[[1_000, 700], [500, 350], [250, 175]]).unwrap();
    assert_eq!(levels.top(), 10);
    let sizes: Vec<[u32; 2]> = (0..=10).map(|n| levels.size(n)).collect();
    assert_eq!(
        sizes,
        [
            [1, 1],
            [1, 1],
            [2, 2],
            [4, 3],
            [8, 6],
            [16, 11],
            [32, 22],
            [63, 44],
            [125, 88],
            [250, 175],
            [500, 350],
            [1_000, 700],
        ][1..]
    );
    let kept: Vec<Option<usize>> = (0..=10).map(|n| levels.kept(n)).collect();
    let mut expected = vec![None; 8];
    expected.extend([Some(2), Some(1), Some(0)]);
    assert_eq!(kept, expected);
    assert_eq!(levels.tiles(10), [4, 3]);
    assert_eq!(levels.tiles(9), [2, 2]);
    assert_eq!(levels.tiles(8), [1, 1]);
    assert!(levels.has(10, [3, 2]));
    assert!(!levels.has(10, [4, 0]));
    assert!(!levels.has(10, [0, 3]));
    assert!(levels.has(0, [0, 0]));
    assert!(!levels.has(11, [0, 0]));

    // Levels that don't halve: only the largest is one of Deep Zoom's.
    let uneven = Levels::new(&[[600, 400], [200, 133]]).unwrap();
    assert_eq!(uneven.top(), 10);
    assert_eq!(
        (0..=10).filter_map(|n| uneven.kept(n)).collect::<Vec<_>>(),
        [0]
    );
    assert_eq!(uneven.kept(10), Some(0));
}

#[test]
fn a_path_is_read_to_its_end() {
    assert_eq!(wanted("image.dzi"), Some(Wanted::Dzi));
    assert_eq!(
        wanted("image_files/0/0_0.jpg"),
        Some(Wanted::Tile(0, [0, 0]))
    );
    assert_eq!(
        wanted("image_files/12/340_5.jpg"),
        Some(Wanted::Tile(12, [340, 5]))
    );
    for path in [
        "",
        "image.DZI",
        "image.dzi/",
        "image.xml",
        "other_files/1/0_0.jpg",
        "image_files/1/0_0.png",
        "image_files/1/0_0.jpeg",
        "image_files/01/0_0.jpg",
        "image_files/1/00_0.jpg",
        "image_files/1/0_01.jpg",
        "image_files/1/0.jpg",
        "image_files/1/0_0_0.jpg",
        "image_files/1/_0.jpg",
        "image_files/1/0_.jpg",
        "image_files/a/0_0.jpg",
        "image_files/1/0_0.jpg/x",
        "image_files//0_0.jpg",
        "image_files/1/2/0_0.jpg",
        "image_files/-1/0_0.jpg",
        "image_files/+1/0_0.jpg",
        "image_files/ 1/0_0.jpg",
        "image_files/4294967296/0_0.jpg",
        "labels.dzi/",
        "labels_files/1/0_0.jpg",
        "labels_files/01/0_0.png",
    ] {
        assert_eq!(wanted(path), None, "{path:?}");
    }
    assert_eq!(wanted("labels.dzi"), Some(Wanted::LabelsDzi));
    assert_eq!(
        wanted("labels_files/3/10_2.png"),
        Some(Wanted::LabelsTile(3, [10, 2]))
    );
    assert_eq!(dzi_path("a"), "/api/v1/zoom/a/image.dzi");
    assert_eq!(
        tile_path("a", 3, [1, 2]),
        "/api/v1/zoom/a/image_files/3/1_2.jpg"
    );
}

#[test]
fn the_dzi_file_gives_the_size_and_the_tiles() {
    assert_eq!(
        dzi([1_000, 700]),
        concat!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n",
            "<Image xmlns=\"http://schemas.microsoft.com/deepzoom/2008\" Format=\"jpg\" Overlap=\"0\" TileSize=\"256\">\n",
            "  <Size Width=\"1000\" Height=\"700\"/>\n",
            "</Image>\n"
        )
    );
}

#[test]
fn a_look_shows_16_bit_and_float_samples() {
    let default = |sample| Look::new(LookQuery::default(), sample).unwrap();
    let u8_look = default(SampleType::U8);
    assert_eq!(u8_look.table_u8(), (0..=255).collect::<Vec<u8>>());
    let u16_look = default(SampleType::U16);
    assert_eq!(
        [0.0, 257.0, 32_896.0, 65_535.0].map(|v| u16_look.show(v)),
        [0, 1, 128, 255]
    );
    let f32_look = default(SampleType::F32);
    assert_eq!(
        [0.0, 0.5, 1.0, 2.0].map(|v| f32_look.show(v)),
        [0, 128, 255, 255]
    );

    let query = |black, white, gamma| LookQuery {
        black: Some(black),
        white: Some(white),
        gamma: Some(gamma),
    };
    let look = Look::new(query(1_000.0, 3_000.0, 2.2), SampleType::U16).unwrap();
    let half = (255.0 * 0.5f64.powf(1.0 / 2.2)).round() as u8;
    assert_eq!(
        [0.0, 1_000.0, 2_000.0, 3_000.0, 65_535.0].map(|v| look.show(v)),
        [0, 0, half, 255, 255]
    );
    let table = look.table_u16();
    assert_eq!(table.len(), 65_536);
    assert!((0..=65_535u16).all(|v| table[usize::from(v)] == look.show(f64::from(v))));
    let float = Look::new(query(-1.0, 1.0, 1.0), SampleType::F32).unwrap();
    assert_eq!(
        [
            -2.0,
            -1.0,
            0.0,
            1.0,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NAN
        ]
        .map(|v| float.show(v)),
        [0, 0, 128, 255, 255, 0, 0]
    );

    let refused = |q: LookQuery| {
        let why = Look::new(q, SampleType::U16).unwrap_err();
        assert_eq!(why.kind(), ErrorKind::InvalidArgument);
        why.message().to_owned()
    };
    assert_eq!(
        refused(query(10.0, 10.0, 1.0)),
        "a look's white, 10, must be above its black, 10"
    );
    assert_eq!(
        refused(query(0.0, 10.0, 0.0)),
        "a look's gamma must be above 0, not 0"
    );
    refused(query(0.0, 10.0, -1.0));
    assert_eq!(
        refused(query(f64::NAN, 10.0, 1.0)),
        "a look's black, white and gamma are numbers, not NaN, 10 and 1"
    );
    refused(query(0.0, f64::INFINITY, 1.0));
    refused(query(0.0, 10.0, f64::INFINITY));
    let only_white = LookQuery {
        white: Some(0.0),
        ..LookQuery::default()
    };
    assert!(Look::new(only_white, SampleType::U8).is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn each_levels_tiles_are_the_pyramids_pixels_to_the_edges() {
    let scratch = Scratch::new();
    let (client, store, dataset) = bench(&scratch).await;
    let first = mosaic();
    let sizes = [[1_000, 700], [500, 350], [250, 175]];
    let mut parts = vec![first.clone()];
    for _ in 1..sizes.len() {
        let next = parts.last().unwrap().halved(f64::round);
        parts.push(next);
    }
    let contents = json!({ "kind": "pyramid", "levels": sizes, "channels": 3, "sample": "u8" });
    let pixels = parts.iter().map(|p| p.pixels(SampleType::U8)).collect();
    let id = keep(&store, &dataset, contents, pixels);
    let expected = deep_zoom(&first, f64::round);
    assert_eq!(expected.len(), 11);

    // Every tile of every level, as made before JPEG: the pyramid's pixels exactly, those
    // below its coarsest made by averaging.
    let look = Look::new(LookQuery::default(), SampleType::U8).unwrap();
    let levels = Levels::new(&sizes).unwrap();
    for (level, picture) in (0..).zip(&expected) {
        let [across, down] = levels.tiles(level);
        for row in 0..down {
            for col in 0..across {
                let at = [col * 256, row * 256];
                let size = [0, 1].map(|k| 256.min(picture.size[k] - at[k]));
                let (got, got_size) = tile(&store, &id, level, [col, row], &look);
                assert_eq!(got_size, size, "level {level}, tile {col}_{row}");
                assert!(
                    got == picture.cut(at, size, |v| v as u8),
                    "level {level}, tile {col}_{row}"
                );
            }
        }
    }

    // The DZI file, and tiles over HTTP: JPEGs, close to the pixels.
    let answer = client.get(&dzi_path(&id)).await;
    assert_eq!(answer.status, 200);
    assert_eq!(answer.header("content-type"), Some("application/xml"));
    assert_eq!(answer.body.to_vec(), dzi([1_000, 700]).into_bytes());
    for (level, col, row) in [
        (10, 0, 0),
        (10, 3, 2),
        (10, 2, 1),
        (9, 1, 1),
        (8, 0, 0),
        (3, 0, 0),
        (0, 0, 0),
    ] {
        let began = Instant::now();
        let answer = client.get(&tile_path(&id, level, [col, row])).await;
        let trip = began.elapsed().as_secs_f64() * 1e3;
        assert_eq!(answer.status, 200, "level {level}, tile {col}_{row}");
        assert_eq!(answer.header("content-type"), Some("image/jpeg"));
        // The server's time, in ms: some, and within the round trip.
        let timing = answer.header("server-timing").unwrap_or_default();
        let took: f64 = timing
            .strip_prefix("read;dur=")
            .and_then(|ms| ms.parse().ok())
            .unwrap_or_else(|| panic!("{timing}"));
        assert!(
            took > 0.0 && took <= trip,
            "{timing}: the round trip {trip} ms"
        );
        let decoded = tetera_imaging::jpeg::decode_rgb(&answer.body).unwrap();
        let picture = &expected[level as usize];
        let at = [col * 256, row * 256];
        let size = [0, 1].map(|k| 256.min(picture.size[k] - at[k]));
        assert_eq!([decoded.width(), decoded.height()], size);
        let want = picture.cut(at, size, |v| v as u8);
        let off: f64 = decoded
            .data()
            .iter()
            .zip(&want)
            .map(|(&a, &b)| f64::from(a.abs_diff(b)))
            .sum::<f64>()
            / want.len() as f64;
        // A tile of a few pixels loses its colour's detail to JPEG's halved chroma: its colour
        // on average stays.
        let mean = |samples: &[u8], c: usize| {
            samples
                .iter()
                .skip(c)
                .step_by(3)
                .map(|&v| f64::from(v))
                .sum::<f64>()
                / (samples.len() / 3) as f64
        };
        let close = match size[0].min(size[1]) >= 64 {
            true => off < 2.0,
            false => (0..3).all(|c| (mean(decoded.data(), c) - mean(&want, c)).abs() < 4.0),
        };
        assert!(
            close,
            "level {level}, tile {col}_{row}: off by {off} on average"
        );
    }
    client.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn levels_a_pyramid_lacks_are_made_and_16_bit_and_float_ones_shown_through_a_look() {
    let scratch = Scratch::new();
    let (client, store, dataset) = bench(&scratch).await;

    // 16-bit grey, its levels uneven: Deep Zoom's 300 × 200 and 150 × 100 are made from its
    // largest, and its 200 × 133 is never shown.
    let first = Picture::new([600, 400], 1, |x, y, _| f64::from(x * 90 + y * 13));
    let smaller = Picture::new([200, 133], 1, |_, _, _| 65_535.0);
    let contents = json!({
        "kind": "pyramid", "levels": [[600, 400], [200, 133]], "channels": 1, "sample": "u16",
    });
    let pixels = vec![
        first.pixels(SampleType::U16),
        smaller.pixels(SampleType::U16),
    ];
    let grey = keep(&store, &dataset, contents, pixels);
    let expected = deep_zoom(&first, f64::round);
    let query = LookQuery {
        black: Some(1_000.0),
        white: Some(50_000.0),
        gamma: Some(2.2),
    };
    let look = Look::new(query, SampleType::U16).unwrap();
    for (level, tiles) in [
        (10, [3, 2]),
        (9, [2, 1]),
        (8, [1, 1]),
        (2, [1, 1]),
        (0, [1, 1]),
    ] {
        let picture = &expected[level as usize];
        for row in 0..tiles[1] {
            for col in 0..tiles[0] {
                let at = [col * 256, row * 256];
                let size = [0, 1].map(|k| 256.min(picture.size[k] - at[k]));
                let (got, _) = tile(&store, &grey, level, [col, row], &look);
                assert!(
                    got == picture.cut(at, size, |v| look.show(v)),
                    "level {level}, {col}_{row}"
                );
            }
        }
    }
    let path = format!(
        "{}?black=1000&white=50000&gamma=2.2",
        tile_path(&grey, 10, [1, 1])
    );
    let answer = client.get(&path).await;
    assert_eq!(answer.status, 200);
    let decoded = tetera_imaging::jpeg::decode_rgb(&answer.body).unwrap();
    let want = expected[10].cut([256, 256], [256, 144], |v| look.show(v));
    let off = decoded
        .data()
        .as_chunks::<3>()
        .0
        .iter()
        .zip(&want)
        .map(|(rgb, &b)| f64::from(rgb[0].abs_diff(b)))
        .sum::<f64>()
        / want.len() as f64;
    assert!(off < 2.0, "off by {off} on average");

    // Float colour of one level: every smaller level is made, down to a pixel.
    let first = Picture::new([300, 200], 3, |x, y, c| {
        (f64::from(x) / 150.0 - 1.0) * if c == 1 { -1.0 } else { 1.0 } + f64::from(y) / 1_000.0
    });
    let contents = json!({
        "kind": "pyramid", "levels": [[300, 200]], "channels": 3, "sample": "f32",
    });
    let float = keep(
        &store,
        &dataset,
        contents,
        vec![first.pixels(SampleType::F32)],
    );
    let first = Picture {
        samples: first.samples.iter().map(|&v| f64::from(v as f32)).collect(),
        ..first
    };
    let expected = deep_zoom(&first, |v| f64::from(v as f32));
    let query = LookQuery {
        black: Some(-1.0),
        white: Some(1.0),
        gamma: None,
    };
    let look = Look::new(query, SampleType::F32).unwrap();
    for level in 0..=9 {
        let picture = &expected[level as usize];
        let size = picture.size.map(|s| s.min(256));
        let (got, _) = tile(&store, &float, level, [0, 0], &look);
        assert!(
            got == picture.cut([0, 0], size, |v| look.show(v)),
            "level {level}"
        );
    }
    let answer = client
        .get(&format!(
            "{}?black=-1&white=1",
            tile_path(&float, 0, [0, 0])
        ))
        .await;
    assert_eq!(answer.status, 200);

    // Grey of one level 1,024 square: Deep Zoom's 512 is a block made from four, each a block
    // of its own; its 256, from the one block of 512 there is.
    let first = Picture::new([1_024, 1_024], 1, |x, y, _| {
        f64::from((x * 3 + y * 7) % 256)
    });
    let contents = json!({
        "kind": "pyramid", "levels": [[1_024, 1_024]], "channels": 1, "sample": "u8",
    });
    let square = keep(
        &store,
        &dataset,
        contents,
        vec![first.pixels(SampleType::U8)],
    );
    let look = Look::new(LookQuery::default(), SampleType::U8).unwrap();
    for (level, picture) in (0..).zip(&deep_zoom(&first, f64::round)) {
        let [across, down] = picture.size.map(|side| side.div_ceil(256));
        for row in 0..down {
            for col in 0..across {
                let at = [col * 256, row * 256];
                let size = [0, 1].map(|k| 256.min(picture.size[k] - at[k]));
                let (got, _) = tile(&store, &square, level, [col, row], &look);
                assert!(
                    got == picture.cut(at, size, |v| v as u8),
                    "level {level}, {col}_{row}"
                );
            }
        }
    }
    client.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_isnt_a_pyramids_tile_is_refused() {
    let scratch = Scratch::new();
    let (client, store, dataset) = bench(&scratch).await;
    let contents =
        json!({ "kind": "pyramid", "levels": [[600, 300]], "channels": 1, "sample": "u8" });
    let id = keep(
        &store,
        &dataset,
        contents,
        vec![Pixels::U8(vec![9; 600 * 300])],
    );
    let table = json!({
        "kind": "table", "columns": [{ "name": "n", "type": "integer" }], "rows": [[1]],
    });
    let table = keep(&store, &dataset, table, vec![]);
    let status = |path: String| {
        let client = &client;
        async move {
            let answer = client.get(&path).await;
            (
                answer.status.as_u16(),
                String::from_utf8_lossy(&answer.body).into_owned(),
            )
        }
    };

    // Artifacts that aren't pyramids, or aren't there.
    let missing = "01938a1e-0000-7000-8000-000000000000";
    assert_eq!(
        status(dzi_path(missing)).await,
        (404, format!("no artifact {missing}"))
    );
    assert_eq!(status(tile_path(missing, 0, [0, 0])).await.0, 404);
    assert_eq!(
        status(dzi_path(&table)).await,
        (
            404,
            format!("artifact {table} is a table, not a pyramid or an image")
        )
    );

    // Paths that aren't tiles, and tiles past the edge: 600 × 300 has levels up to 10, its
    // largest of 3 × 2 tiles.
    for rest in [
        "image.xml",
        "image_files/10/0_0.png",
        "image_files/10/01_0.jpg",
        "image_files/10/0.jpg",
        "image_files/10",
        "image_files/x/0_0.jpg",
    ] {
        let (code, why) = status(format!("/api/v1/zoom/{id}/{rest}")).await;
        assert_eq!(code, 404, "{rest}");
        assert!(why.contains("is neither the DZI file"), "{rest}: {why}");
    }
    assert_eq!(status(tile_path(&id, 10, [2, 1])).await.0, 200);
    assert_eq!(
        status(tile_path(&id, 11, [0, 0])).await,
        (404, format!("pyramid {id}: no level 11: they go up to 10"))
    );
    assert_eq!(
        status(tile_path(&id, 10, [3, 0])).await,
        (
            404,
            format!("pyramid {id}: no tile 3_0 at level 10, of 3 × 2 tiles")
        )
    );
    assert_eq!(status(tile_path(&id, 10, [0, 2])).await.0, 404);
    assert_eq!(status(tile_path(&id, 0, [1, 0])).await.0, 404);

    // Looks that aren't one.
    for query in ["white=0", "gamma=0", "gamma=-1", "black=NaN", "white=inf"] {
        let (code, _) = status(format!("{}?{query}", tile_path(&id, 10, [0, 0]))).await;
        assert_eq!(code, 400, "{query}");
        let (code, _) = status(format!("{}?{query}", dzi_path(&id))).await;
        assert_eq!(code, 400, "{query}");
    }
    for query in ["colour=red", "black=dark", "gamma="] {
        let (code, why) = status(format!("{}?{query}", tile_path(&id, 10, [0, 0]))).await;
        assert_eq!(
            (code, why.as_str()),
            (400, "the query takes black, white and gamma, each a number"),
            "{query}"
        );
    }
    assert_eq!(
        status(format!("{}?black=8&white=10", tile_path(&id, 10, [0, 0])))
            .await
            .0,
        200
    );
    client.stop().await;
}

/// `GET path`: its status, its body, and where `Server-Timing` says it came from.
async fn fetch(client: &TestClient, path: &str) -> (u16, Vec<u8>, String) {
    let answer = client.get(path).await;
    let timing = answer.header("server-timing").unwrap_or_default();
    let from = timing.split(';').next().unwrap_or_default().to_owned();
    (answer.status.as_u16(), answer.body.to_vec(), from)
}

/// The tiles kept in `scratch`'s folder: how many, and their bytes; and whether a file is
/// half written.
fn on_disk(scratch: &Scratch) -> (usize, u64, bool) {
    let dir = scratch.0.join("scratch").join(FOLDER);
    let (mut n, mut bytes, mut part) = (0, 0, false);
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        part |= path.extension().is_some_and(|e| e == "part");
        n += 1;
        bytes += entry.metadata().unwrap().len();
    }
    (n, bytes, part)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_tile_is_kept_and_says_so_and_a_deleted_artifacts_isnt_served() {
    let scratch = Scratch::new();
    let (client, store, dataset) = bench(&scratch).await;
    let first = mosaic();
    let contents =
        json!({ "kind": "pyramid", "levels": [[1_000, 700]], "channels": 3, "sample": "u8" });
    let id = keep(
        &store,
        &dataset,
        contents,
        vec![first.pixels(SampleType::U8)],
    );
    assert_eq!(on_disk(&scratch), (0, 0, false), "the folder starts empty");

    let (_, _, from) = fetch(&client, &dzi_path(&id)).await;
    assert_eq!(from, "dzi");
    let (status, read, from) = fetch(&client, &tile_path(&id, 10, [0, 0])).await;
    assert_eq!((status, from.as_str()), (200, "read"));
    let (_, kept, from) = fetch(&client, &tile_path(&id, 10, [0, 0])).await;
    assert_eq!(from, "kept");
    assert_eq!(kept, read, "the tile kept is the one made");
    // Its neighbour is cut from the same block, kept in memory.
    let (_, beside, from) = fetch(&client, &tile_path(&id, 10, [1, 0])).await;
    assert_eq!(from, "chunk");
    // Another look is another tile, from the same block.
    let brighter = format!("{}?gamma=2", tile_path(&id, 10, [0, 0]));
    let (_, other, from) = fetch(&client, &brighter).await;
    assert_eq!(from, "chunk");
    assert_ne!(other, read);
    let (_, again, from) = fetch(&client, &brighter).await;
    assert_eq!((from.as_str(), &again), ("kept", &other));
    let (files, bytes, part) = on_disk(&scratch);
    assert_eq!((files, part), (3, false));
    assert_eq!(bytes, (read.len() + beside.len() + other.len()) as u64);

    // Once its dataset is deleted, what was kept of it is never served.
    store.delete(&dataset).unwrap();
    let (status, why, _) = fetch(&client, &tile_path(&id, 10, [0, 0])).await;
    assert_eq!(status, 404);
    assert_eq!(String::from_utf8(why).unwrap(), format!("no artifact {id}"));
    client.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_is_kept_stays_within_its_limits_the_least_lately_used_dropped_first() {
    // Grey of one level 1,024 square, all one value: each block 256 KiB, and each tile's JPEG
    // the same size. Room for two of each.
    let grey = tetera_imaging::Image::new(256, 256, 1, vec![100u8; 256 * 256]).unwrap();
    let tile_bytes = tetera_imaging::jpeg::encode(&grey, 85).unwrap().len() as u64;
    let limits = ZoomLimits {
        memory: 2 * 512 * 512,
        disk: 2 * tile_bytes + tile_bytes / 2,
        ..ZoomLimits::default()
    };
    let scratch = Scratch::new();
    let (client, store, dataset) = bench_with(&scratch, limits).await;
    let contents =
        json!({ "kind": "pyramid", "levels": [[1_024, 1_024]], "channels": 1, "sample": "u8" });
    let id = keep(
        &store,
        &dataset,
        contents,
        vec![Pixels::U8(vec![100; 1_024 * 1_024])],
    );

    // Each tile, its block, and where it comes from: blocks are 2 × 2 tiles.
    let steps = [
        ([0, 0], "read"),
        ([2, 0], "read"),
        // Its block kept; tile 0_0 dropped from the disk for it.
        ([1, 0], "chunk"),
        ([0, 0], "chunk"),
        // A third block: 2_0's goes, as 0_0's was used since.
        ([0, 2], "read"),
        ([2, 0], "read"),
        ([2, 0], "kept"),
        ([0, 2], "kept"),
    ];
    for (n, (tile, expected)) in steps.into_iter().enumerate() {
        let (status, jpeg, from) = fetch(&client, &tile_path(&id, 10, tile)).await;
        assert_eq!(
            (status, from.as_str()),
            (200, expected),
            "step {n}, tile {tile:?}"
        );
        assert_eq!(jpeg.len() as u64, tile_bytes);
        let (files, bytes, part) = on_disk(&scratch);
        assert!(
            files <= 2 && bytes <= limits.disk && !part,
            "step {n}: {files} files of {bytes} bytes"
        );
    }
    client.stop().await;
}

/// Exports `body` through `datasets/export` and waits for its job: the job, ended.
async fn export(client: &TestClient, body: Value) -> Value {
    let started = invoke(client, "/datasets/export", body).await;
    assert_eq!(started["status"], "completed", "{started}");
    ended(client, started["output"]["id"].as_str().unwrap()).await
}

/// The zip at `download`: each file's name, and its bytes, each stored as it is.
async fn unzipped(client: &TestClient, download: &str) -> Vec<(String, Vec<u8>)> {
    let bytes = client.get(download).await.body.to_vec();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
    (0..archive.len())
        .map(|i| {
            let mut file = archive.by_index(i).unwrap();
            assert_eq!(file.compression(), zip::CompressionMethod::Stored);
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes).unwrap();
            (file.name().unwrap().into_owned(), bytes)
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pyramid_exports_as_a_zip_of_its_dzi_file_and_every_tile_as_served() {
    let scratch = Scratch::new();
    let (client, store, dataset) = bench(&scratch).await;
    // Colour of one level, 1,000 × 700: Deep Zoom's 11 levels below it made by averaging.
    let contents =
        json!({ "kind": "pyramid", "levels": [[1_000, 700]], "channels": 3, "sample": "u8" });
    let id = keep(
        &store,
        &dataset,
        contents,
        vec![mosaic().pixels(SampleType::U8)],
    );
    let body = json!({ "id": dataset, "format": "dzi", "artifact": id });
    let job = export(&client, body.clone()).await;
    assert_eq!(job["state"], "succeeded", "{job}");
    assert_eq!(job["name"], format!("export {id}.dzi.zip"));
    let file = &job["result"]["file"];
    assert_eq!(file["path"], format!("exports/{id}.dzi.zip"));
    let download = job["result"]["download"].as_str().unwrap();
    let files = unzipped(&client, download).await;

    // The DZI file, then each level's tiles from the largest, a block's at a time: level 10's
    // 4 × 3 tiles in blocks of 2 × 2, level 9's 2 × 2, then one tile each down to a pixel.
    let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names.len(), 1 + 12 + 4 + 9);
    assert_eq!(
        names[..8],
        [
            "image.dzi",
            "image_files/10/0_0.jpg",
            "image_files/10/1_0.jpg",
            "image_files/10/0_1.jpg",
            "image_files/10/1_1.jpg",
            "image_files/10/2_0.jpg",
            "image_files/10/3_0.jpg",
            "image_files/10/2_1.jpg",
        ]
    );
    let levels = Levels::new(&[[1_000, 700]]).unwrap();
    let order: Vec<String> = export::order(&levels)
        .into_iter()
        .map(|(level, tile)| tile_file(level, tile))
        .collect();
    assert_eq!(names[1..], order);
    assert_eq!(*names.last().unwrap(), "image_files/0/0_0.jpg");
    // Each byte for byte what the route serves.
    for (name, bytes) in &files {
        let (status, served, _) = fetch(&client, &format!("/api/v1/zoom/{id}/{name}")).await;
        assert_eq!(status, 200, "{name}");
        assert!(*bytes == served, "{name} isn't as served");
    }
    // Again: the same zip, byte for byte, listed once.
    let again = export(&client, body).await;
    assert_eq!(again["result"]["file"], *file);
    assert!(unzipped(&client, download).await == files);
    let listed = invoke(&client, "/datasets/get", json!({ "id": dataset })).await;
    let exports = listed["output"]["files"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["kind"] == "export")
        .count();
    assert_eq!(exports, 1);

    // 16-bit grey through a look: the same as served through it.
    let grey = Picture::new([300, 200], 1, |x, y, _| f64::from(x * 13 + y * 7));
    let contents =
        json!({ "kind": "pyramid", "levels": [[300, 200]], "channels": 1, "sample": "u16" });
    let deep = keep(
        &store,
        &dataset,
        contents,
        vec![grey.pixels(SampleType::U16)],
    );
    let look = json!({ "white": 4_095, "gamma": 2 });
    let job = export(
        &client,
        json!({ "id": dataset, "format": "dzi", "artifact": deep, "look": look }),
    )
    .await;
    assert_eq!(job["state"], "succeeded", "{job}");
    let files = unzipped(&client, job["result"]["download"].as_str().unwrap()).await;
    assert_eq!(files.len(), 1 + 2 + 1 + 8);
    let mut differs = false;
    for (name, bytes) in &files {
        let path = format!("/api/v1/zoom/{deep}/{name}");
        let (_, served, _) = fetch(&client, &format!("{path}?white=4095&gamma=2")).await;
        assert!(*bytes == served, "{name} isn't as served through the look");
        differs |= name != "image.dzi" && fetch(&client, &path).await.1 != *bytes;
    }
    assert!(differs, "the look shows the tiles otherwise");
    client.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dzi_export_of_what_isnt_the_datasets_pyramid_is_refused() {
    let scratch = Scratch::new();
    let (client, store, dataset) = bench(&scratch).await;
    let contents = json!({ "kind": "pyramid", "levels": [[8, 4]], "channels": 1, "sample": "u8" });
    let id = keep(&store, &dataset, contents, vec![Pixels::U8(vec![9; 32])]);
    let table =
        json!({ "kind": "table", "columns": [{ "name": "n", "type": "integer" }], "rows": [] });
    let table = keep(&store, &dataset, table, vec![]);
    let missing = "01938a1e-0000-7000-8000-000000000000";
    let other = {
        let spec = store.read(&dataset).unwrap().metadata().spec.clone();
        let mut w = store.create_dataset("p", spec).unwrap();
        w.append_samples(Samples::U8(vec![0; 48]), FrameMeta::default())
            .unwrap();
        w.finish().unwrap().id
    };
    for (body, says) in [
        (
            json!({ "id": dataset, "format": "dzi" }),
            "a DZI export names its pyramid: artifact".to_owned(),
        ),
        (
            json!({ "id": dataset, "format": "dzi", "artifact": id, "frame": 0 }),
            "a DZI export is of a pyramid, not a frame".to_owned(),
        ),
        (
            json!({ "id": dataset, "format": "dzi", "artifact": table }),
            format!("artifact {table} is a table, not a pyramid or an image"),
        ),
        (
            json!({ "id": dataset, "format": "dzi", "artifact": missing }),
            format!("no artifact {missing}"),
        ),
        (
            json!({ "id": other, "format": "dzi", "artifact": id }),
            format!("artifact {id} is dataset {dataset}'s, not {other}'s"),
        ),
        (
            json!({ "id": dataset, "format": "dzi", "artifact": id, "look": { "white": 0 } }),
            "white".to_owned(),
        ),
        (
            json!({ "id": dataset, "format": "png", "artifact": id }),
            "only a DZI export takes an artifact and a look".to_owned(),
        ),
        (
            json!({ "id": dataset, "format": "tiff", "look": { "gamma": 2 } }),
            "only a DZI export takes an artifact and a look".to_owned(),
        ),
    ] {
        let refused = invoke(&client, "/datasets/export", body.clone()).await;
        assert_eq!(refused["status"], "error", "{body}: {refused}");
        assert!(
            refused["error"].to_string().contains(&says),
            "{body}: {refused}"
        );
    }
    // Nothing was written.
    let exports = scratch
        .0
        .join("data")
        .join(store.dataset(&dataset).unwrap().path)
        .join("exports");
    assert!(!exports.exists(), "{exports:?}");
    client.stop().await;
}

#[test]
fn an_export_says_how_far_it_is_and_stops_when_told() {
    let scratch = Scratch::new();
    let store = Store::open(&scratch.0).unwrap();
    store.create_project("p").unwrap();
    let spec = DatasetSpec {
        name: "a scan".into(),
        kind: "scan".into(),
        format: PixelFormat::Mono8,
        width: 4,
        height: 4,
        frames: 1,
        pixel_size_um: 0.5,
        interval_s: 0.0,
        z_step_um: None,
        instrument: json!({}),
    };
    let mut w = store.create_dataset("p", spec).unwrap();
    w.append_samples(Samples::U8(vec![0; 16]), FrameMeta::default())
        .unwrap();
    let dataset = w.finish().unwrap().id;
    // 2,000 × 1,500 in grey: 8 × 6 tiles at the largest level, 73 in all.
    let contents =
        json!({ "kind": "pyramid", "levels": [[2_000, 1_500]], "channels": 1, "sample": "u8" });
    let samples = (0..2_000 * 1_500).map(|i| (i % 253) as u8).collect();
    let id = keep(&store, &dataset, contents, vec![Pixels::U8(samples)]);
    let pyramid = store.pyramid(&id).unwrap();
    let look = Look::new(LookQuery::default(), SampleType::U8).unwrap();
    let levels = Levels::new(pyramid.levels()).unwrap();
    let n = export::order(&levels).len();
    assert_eq!(n, 48 + 12 + 4 + 1 + 8);
    let path = scratch.0.join("a.zip");
    let mut told = Vec::new();
    let bytes = export::write(&pyramid, &look, &path, &mut |done, message| {
        told.push((done, message.to_owned()));
        Ok(())
    })
    .unwrap();
    assert_eq!(bytes, std::fs::metadata(&path).unwrap().len());
    // Each hundredth once at most, rising, from none done to all.
    assert!(told.len() <= 101, "{}", told.len());
    assert!(told.windows(2).all(|w| w[0].0 < w[1].0), "{told:?}");
    assert_eq!(told[0], (0.0, format!("0 of {n} tiles")));
    assert_eq!(*told.last().unwrap(), (1.0, format!("{n} tiles")));
    // Told to stop half-way, it stops, with why.
    let mut asked = 0;
    let why = export::write(&pyramid, &look, &path, &mut |done, _| {
        asked += 1;
        if done >= 0.5 {
            Err(tetera_core::Error::cancelled("stopped"))
        } else {
            Ok(())
        }
    })
    .unwrap_err();
    assert_eq!(why.kind(), ErrorKind::Cancelled);
    assert!(asked < told.len());
}

#[test]
fn an_export_is_told_of_the_first_tile_of_each_hundredth_alone() {
    let told = |n: usize| -> Vec<usize> { (0..n).filter(|&i| export::hundredth(i, n)).collect() };
    let tens: Vec<usize> = (0..100).map(|k| k * 10).collect();
    assert_eq!(told(1_000), tens);
    // A hundredth of 250 is 2.5 tiles: each is told at its first.
    let quarter = told(250);
    assert_eq!((quarter.len(), &quarter[..5]), (100, &[0, 3, 5, 8, 10][..]));
    // Fewer than a hundred, each is told.
    assert_eq!(told(73), (0..73).collect::<Vec<_>>());
    assert_eq!(told(1), [0]);
}
