//! The workflow `stitch.mosaic` (P3.02e), from `ext-stitch`'s library, on a pretend scan of
//! synthetic colour tiles taken with the stage's errors: its mosaic and tables kept in a real
//! store.

use super::Scratch;
use super::libraries::{library, workspace};
use crate::loader::{Loaded, load_library};
use crate::workflows::{Answer, GRACE, Instrument, Run};
use crate::{Data, Manifest};
use serde_json::{Value as Json, json};
use std::sync::atomic::{AtomicBool, Ordering};
use tetera_core::frame::format::PixelFormat;
use tetera_core::{ErrorKind, Result};
use tetera_ext_sdk::instrument::{DatasetAbout, Geometry, Place, Position, Read, Request};
use tetera_store::{
    ArtifactInfo, ArtifactWriter, Contents, DatasetSpec, DatasetWriter, MadeArtifact, Maker,
    NewArtifact, Samples, Store,
};
use zarrs::array::{Array, ArraySubset};
use zarrs::filesystem::FilesystemStore;

/// A tile's width and height, pixels.
const TILE: [usize; 2] = [240, 180];

/// A pixel at the sample, µm.
const PIXEL: f64 = 0.5;

/// The camera's angle on the stage, degrees.
const ANGLE: f64 = 0.4;

/// The tiles' noise, a Gaussian's σ, in 8-bit levels.
const NOISE: f64 = 2.0;

/// The extension, loaded from its library.
fn loaded() -> Loaded {
    let path = workspace().join("extensions/rust/ext-stitch/manifest.toml");
    let manifest = Manifest::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
    load_library(&library("ext-stitch"), &manifest, Err("none".into()), None).unwrap()
}

/// A random number generator: SplitMix64 (Steele, Lea and Flood, 2014).
struct Random(u64);

impl Random {
    fn uniform(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// A standard normal draw, by Box–Muller.
    fn normal(&mut self) -> f64 {
        let (u, v) = (1.0 - self.uniform(), self.uniform());
        (-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * v).cos()
    }
}

/// A slide of colour, drawn at any point in the mosaic's pixels: waves of many directions and
/// lengths, each its own tint, so that no two places look alike.
struct Slide(Vec<([f64; 2], f64, [f64; 3])>);

impl Slide {
    fn new(random: &mut Random) -> Self {
        let waves = (0..14)
            .map(|_| {
                let (turn, length) = (random.uniform() * 6.3, 4.0 + 20.0 * random.uniform());
                let k = std::f64::consts::TAU / length;
                let tint = [0, 1, 2].map(|_| 6.0 + 10.0 * random.uniform());
                (
                    [k * turn.cos(), k * turn.sin()],
                    random.uniform() * 6.3,
                    tint,
                )
            })
            .collect();
        Self(waves)
    }

    fn at(&self, x: f64, y: f64) -> [f64; 3] {
        let mut colour = [128.0; 3];
        for (k, phase, tint) in &self.0 {
            let wave = (k[0] * x + k[1] * y + phase).sin();
            for c in 0..3 {
                colour[c] += tint[c] * wave;
            }
        }
        colour
    }
}

/// A pretend scan: its tiles, where the stage said each was and where it truly was; and a
/// real store, which keeps the workflow's artifacts with the scan's dataset.
struct Scan<'a> {
    store: Store,
    about: DatasetAbout,
    tiles: Vec<Vec<u8>>,
    /// Where each tile's top-left pixel truly lies, in the slide's pixels.
    truth: Vec<[f64; 2]>,
    writing: Option<DatasetWriter>,
    kept: Vec<MadeArtifact>,
    lent: u64,
    /// How many times each tile was read, and the progress told, in the last stitch.
    reads: Vec<usize>,
    told: Vec<f64>,
    /// The run is cancelled once it says it is this far.
    cancel_at: Option<f64>,
    cancel: &'a AtomicBool,
}

impl<'a> Scan<'a> {
    /// A snake of `columns` × `rows` tiles overlapping by a quarter, its stage off by its
    /// backlash, 1 µm short the way each row went, and a draw of σ 0.6 µm each move.
    fn new(scratch: &Scratch, grid: [usize; 2], seed: u64, cancel: &'a AtomicBool) -> Self {
        let store = Store::open(&scratch.0).unwrap();
        store.create_project("p").unwrap();
        let spec = DatasetSpec {
            name: "scan".into(),
            kind: "scan".into(),
            format: PixelFormat::Mono8,
            width: 4,
            height: 4,
            frames: 1,
            pixel_size_um: PIXEL,
            interval_s: 0.0,
            z_step_um: None,
            instrument: json!({}),
        };
        let writing = store.create_dataset("p", spec).unwrap();
        let mut random = Random(seed);
        let slide = Slide::new(&mut random);
        let (cos, sin) = (ANGLE.to_radians().cos(), ANGLE.to_radians().sin());
        let to_stage = [[PIXEL * cos, -PIXEL * sin], [PIXEL * sin, PIXEL * cos]];
        let step = TILE.map(|n| n as f64 * 0.75 * PIXEL);
        let (mut each, mut tiles, mut truth) = (Vec::new(), Vec::new(), Vec::new());
        for row in 0..grid[1] {
            let ahead = row % 2 == 0;
            for k in 0..grid[0] {
                let column = if ahead { k } else { grid[0] - 1 - k };
                let sent = [column as f64 * step[0], row as f64 * step[1]];
                let short = if ahead { -0.5 } else { 0.5 };
                let truly = [
                    sent[0] + short + 0.6 * random.normal(),
                    sent[1] + 0.6 * random.normal(),
                ];
                // In the mosaic's pixels: the stage's µm turned back by the geometry.
                let det = PIXEL * PIXEL;
                let at = [
                    (to_stage[1][1] * truly[0] - to_stage[0][1] * truly[1]) / det + 40.0,
                    (to_stage[0][0] * truly[1] - to_stage[1][0] * truly[0]) / det + 40.0,
                ];
                let mut samples = Vec::with_capacity(TILE[0] * TILE[1] * 3);
                for v in 0..TILE[1] {
                    for u in 0..TILE[0] {
                        for c in slide.at(at[0] + u as f64, at[1] + v as f64) {
                            let noisy = c + NOISE * random.normal();
                            samples.push(noisy.round().clamp(0.0, 255.0) as u8);
                        }
                    }
                }
                each.push(Place {
                    position: Some(Position {
                        x: sent[0],
                        y: sent[1],
                        z: 0.0,
                    }),
                    time_ms: 0.0,
                    name: None,
                });
                tiles.push(samples);
                truth.push(at);
            }
        }
        let about = DatasetAbout {
            id: writing.id().to_owned(),
            name: "scan".into(),
            frames: tiles.len() as u64,
            width: TILE[0] as u32,
            height: TILE[1] as u32,
            bayer: Some("RGGB".into()),
            bits: 12,
            pixel_size_um: PIXEL,
            objective: None,
            each,
            geometry: Geometry {
                pixel_size_um: PIXEL,
                width: TILE[0] as u32,
                height: TILE[1] as u32,
                angle_deg: ANGLE,
                camera_to_stage: to_stage,
                calibration: Some(1),
            },
            plan: None,
        };
        Self {
            store,
            about,
            tiles,
            truth,
            writing: Some(writing),
            kept: Vec::new(),
            lent: 0,
            reads: Vec::new(),
            told: Vec::new(),
            cancel_at: None,
            cancel,
        }
    }

    /// Runs the workflow on it with `params` besides the dataset's.
    fn stitch(&mut self, params: Json) -> Result<Json> {
        self.reads = vec![0; self.tiles.len()];
        self.told.clear();
        let mut params = params;
        params["dataset"] = self.about.id.clone().into();
        let cancel = self.cancel;
        let run = Run {
            instrument: self,
            cancelled: &|| cancel.load(Ordering::Relaxed),
            overdue: &|| {},
            grace: GRACE,
        };
        loaded().run_workflow("stitch.mosaic", &params, run)
    }

    /// Finishes its dataset, so that its artifacts may be listed: them.
    fn finished(&mut self) -> Vec<ArtifactInfo> {
        if let Some(mut writing) = self.writing.take() {
            let meta = tetera_core::FrameMeta::default();
            writing
                .append_samples(Samples::U8(vec![0; 16]), meta)
                .unwrap();
            writing.finish().unwrap();
        }
        self.store.artifacts(&self.about.id).unwrap()
    }

    /// The largest level of the pyramid `id`: its width and height, and its samples, a plane
    /// a channel.
    fn level(&self, scratch: &Scratch, id: &str) -> ([usize; 2], Vec<u8>) {
        let info = self.store.dataset(&self.about.id).unwrap();
        let image = scratch
            .0
            .join(&info.path)
            .join("artifacts")
            .join(id)
            .join("image.ome.zarr");
        let store = std::sync::Arc::new(FilesystemStore::new(image).unwrap());
        let array = Array::open(store, "/0").unwrap();
        let shape = array.shape().to_vec();
        let all = ArraySubset::new_with_shape(shape.clone());
        let samples: Vec<u8> = array.retrieve_array_subset(&all).unwrap();
        ([shape[2] as usize, shape[1] as usize], samples)
    }

    /// Tile `i`'s colour `c` between its pixels, at `u` across and `v` down.
    fn tile_at(&self, i: usize, u: f64, v: f64, c: usize) -> f64 {
        let at = |x: usize, y: usize| f64::from(self.tiles[i][(y * TILE[0] + x) * 3 + c]);
        let (x0, y0) = (u.floor() as usize, v.floor() as usize);
        let (x1, y1) = ((x0 + 1).min(TILE[0] - 1), (y0 + 1).min(TILE[1] - 1));
        let (fx, fy) = (u - x0 as f64, v - y0 as f64);
        let top = at(x0, y0) * (1.0 - fx) + at(x1, y0) * fx;
        let bottom = at(x0, y1) * (1.0 - fx) + at(x1, y1) * fx;
        top * (1.0 - fy) + bottom * fy
    }

    /// The table kept as `name`: its rows.
    fn table(&self, name: &str) -> Vec<Vec<Json>> {
        let made = self.kept.iter().find(|m| m.new.name == name).unwrap();
        let Contents::Table { rows, .. } = &made.new.contents else {
            panic!("{name} isn't a table");
        };
        rows.clone()
    }
}

impl Instrument for Scan<'_> {
    fn ask(&mut self, request: Request) -> Result<Answer> {
        match request {
            Request::DatasetInfo { dataset } => {
                assert_eq!(dataset, self.about.id);
                Answer::of(&self.about)
            }
            Request::ReadFrame { index, recipe, .. } => {
                assert_eq!(recipe.as_deref(), Some("raw-to-colour"));
                self.lent += 1;
                self.reads[index as usize] += 1;
                let read = Read {
                    frame: self.lent,
                    position: self.about.each[index as usize].position,
                    numbers: Default::default(),
                };
                Ok(Answer {
                    frame: Some(Data::U8 {
                        width: TILE[0] as u32,
                        height: TILE[1] as u32,
                        channels: 3,
                        samples: self.tiles[index as usize].clone(),
                    }),
                    ..Answer::of(&read)?
                })
            }
            Request::Progress { done, .. } => {
                self.told.push(done);
                if self.cancel_at.is_some_and(|at| done >= at) {
                    self.cancel.store(true, Ordering::Relaxed);
                }
                Answer::of(&())
            }
            Request::Release { .. } => Answer::of(&()),
            other => panic!("not asked of a compute workflow: {other:?}"),
        }
    }

    fn keep(&mut self, made: MadeArtifact, dataset: Option<String>) -> Result<()> {
        assert_eq!(dataset.as_deref(), Some(self.about.id.as_str()));
        self.store
            .keep_artifact(&self.about.id, made.clone(), None)?;
        self.kept.push(made);
        Ok(())
    }

    fn begin(
        &mut self,
        new: NewArtifact,
        maker: Maker,
        dataset: Option<String>,
    ) -> Result<ArtifactWriter> {
        assert_eq!(dataset.as_deref(), Some(self.about.id.as_str()));
        self.store.create_artifact(&self.about.id, new, maker, None)
    }
}

/// The workflow's places, each tile's from the first's, against the truth's: the most either
/// is off.
fn off(scan: &Scan<'_>, places: &Json) -> f64 {
    let places: Vec<[f64; 2]> = serde_json::from_value(places.clone()).unwrap();
    let mut most = 0.0f64;
    for (i, p) in places.iter().enumerate() {
        for k in 0..2 {
            let found = p[k] - places[0][k];
            let truly = scan.truth[i][k] - scan.truth[0][k];
            most = most.max((found - truly).abs());
        }
    }
    most
}

#[test]
fn a_scan_is_stitched_each_tile_within_a_pixel_and_in_bands_as_in_one() {
    let scratch = Scratch::new();
    let never = AtomicBool::new(false);
    let mut scan = Scan::new(&scratch, [3, 3], 5, &never);
    let banded = scan
        .stitch(json!({ "name": "in bands", "band_rows": 37 }))
        .unwrap();
    // Each tile read twice: once to place it, once to blend it, kept for each band it reaches.
    assert_eq!(scan.reads, [2; 9]);
    // The progress rises to 0.4 as the tiles are placed, a tile at a time, then to 1, a band
    // at a time.
    let told = scan.told.clone();
    assert_eq!(told.len(), 9 + banded["bands"].as_u64().unwrap() as usize);
    assert!(told.windows(2).all(|w| w[0] <= w[1]), "{told:?}");
    assert!((told[0] - 0.4 / 9.0).abs() < 1e-12, "{told:?}");
    assert!((told[8] - 0.4).abs() < 1e-12, "{told:?}");
    assert!((told[told.len() - 1] - 1.0).abs() < 1e-12, "{told:?}");
    let whole = scan.stitch(json!({ "name": "whole" })).unwrap();
    assert_eq!(whole["bands"], 1);
    let off = off(&scan, &banded["places"]);
    assert!(off < 0.5, "a tile {off} pixels off its truth");
    assert_eq!(banded["used"], 12, "{banded}");
    let size: [usize; 2] = serde_json::from_value(banded["size"].clone()).unwrap();
    assert_eq!(banded["bands"], size[1].div_ceil(37));
    assert_eq!(banded["places"], whole["places"]);
    assert_eq!(banded["pixel_size_um"], PIXEL);
    assert_eq!(banded["radius_px"], 64.0, "the default radius");
    // Kept with the scan: each mosaic, and its two tables.
    let kept = scan.finished();
    let names: Vec<&str> = kept.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(
        names,
        ["in bands", "tiles", "pairs", "whole", "tiles", "pairs"]
    );
    let ([w, h], pixels) = scan.level(&scratch, banded["mosaic"].as_str().unwrap());
    assert_eq!([w, h], size);
    assert_eq!(kept[0].about["levels"][0], json!(size));
    let (_, one) = scan.level(&scratch, whole["mosaic"].as_str().unwrap());
    assert!(pixels == one, "the bands make the same mosaic as one");
    // Where tiles overlap, the mosaic differs from each by no more than noise: one tile's
    // against another's, √2 σ.
    let places: Vec<[f64; 2]> = serde_json::from_value(banded["places"].clone()).unwrap();
    let reach = |i: usize, x: usize, y: usize| {
        let (u, v) = (x as f64 - places[i][0], y as f64 - places[i][1]);
        (0.0..=(TILE[0] - 1) as f64).contains(&u) && (0.0..=(TILE[1] - 1) as f64).contains(&v)
    };
    let (mut squares, mut n) = (0.0, 0);
    for y in 0..h {
        for x in 0..w {
            let over: Vec<usize> = (0..9).filter(|&i| reach(i, x, y)).collect();
            if over.len() < 2 {
                continue;
            }
            for &i in &over {
                for c in 0..3 {
                    let tile = scan.tile_at(i, x as f64 - places[i][0], y as f64 - places[i][1], c);
                    let mosaic = f64::from(pixels[(c * h + y) * w + x]);
                    squares += (mosaic - tile).powi(2);
                    n += 1;
                }
            }
        }
    }
    let rms = (squares / f64::from(n)).sqrt();
    assert!(n > 10_000 && rms < 2f64.sqrt() * NOISE, "{rms} over {n}");
    // The tables: each tile's place and its offset from the stage's; each pair.
    let tiles = scan.table("tiles");
    assert_eq!(tiles.len(), 9);
    for (i, row) in tiles.iter().enumerate() {
        assert_eq!(row[0], i);
        assert_eq!(
            [&row[3], &row[4]],
            [&json!(places[i][0]), &json!(places[i][1])]
        );
        let moved = [row[5].as_f64().unwrap(), row[6].as_f64().unwrap()];
        assert!(moved.iter().all(|m| m.abs() < 6.0), "{row:?}");
    }
    // From the stage, on average none: the stage's places moved as the solve's were.
    for k in [5, 6] {
        let mean = tiles.iter().map(|r| r[k].as_f64().unwrap()).sum::<f64>() / 9.0;
        assert!(mean.abs() < 1e-9, "{mean}");
    }
    let pairs = scan.table("pairs");
    assert_eq!(pairs.len(), 12);
    for pair in &pairs {
        assert_eq!(pair[5], "used", "{pair:?}");
        let confidence = pair[4].as_f64().unwrap();
        assert!(confidence > 0.25 && confidence <= 1.0, "{pair:?}");
    }
}

#[test]
fn a_scan_of_one_tile_is_that_tile() {
    let scratch = Scratch::new();
    let never = AtomicBool::new(false);
    let mut scan = Scan::new(&scratch, [1, 1], 6, &never);
    let one = scan.stitch(json!({})).unwrap();
    assert_eq!(one["size"], json!(TILE));
    assert_eq!(one["places"], json!([[0.0, 0.0]]));
    assert_eq!((&one["used"], &one["bands"]), (&json!(0), &json!(1)));
    let kept = scan.finished();
    assert_eq!(kept[0].name, "scan, stitched");
    let ([w, h], pixels) = scan.level(&scratch, one["mosaic"].as_str().unwrap());
    assert_eq!([w, h], TILE);
    let tile = &scan.tiles[0];
    for (k, sample) in tile.iter().enumerate() {
        let (pixel, c) = (k / 3, k % 3);
        assert_eq!(pixels[c * w * h + pixel], *sample, "sample {k}");
    }
    assert_eq!(scan.table("tiles").len(), 1);
    assert_eq!(scan.table("pairs").len(), 0);
}

#[test]
fn a_cancel_half_way_leaves_no_artifact() {
    let scratch = Scratch::new();
    let cancel = AtomicBool::new(false);
    let mut scan = Scan::new(&scratch, [2, 2], 7, &cancel);
    // Once the first band is written, half-way through the mosaic.
    scan.cancel_at = Some(0.45);
    let why = scan.stitch(json!({ "band_rows": 20 })).unwrap_err();
    assert_eq!(why.kind(), ErrorKind::Cancelled, "{why}");
    assert!(scan.kept.is_empty());
    assert_eq!(scan.finished(), []);
    let info = scan.store.dataset(&scan.about.id).unwrap();
    let folder = scratch.0.join(&info.path).join("artifacts");
    let left = std::fs::read_dir(&folder).map_or(0, Iterator::count);
    assert_eq!(left, 0, "nothing left in {folder:?}");
}

#[test]
fn a_scan_without_positions_or_colour_is_refused() {
    let scratch = Scratch::new();
    let never = AtomicBool::new(false);
    let mut scan = Scan::new(&scratch, [2, 1], 8, &never);
    scan.about.each[1].position = None;
    let why = scan.stitch(json!({})).unwrap_err();
    assert!(
        why.message().contains("tile 1 has no stage position"),
        "{why}"
    );
    let other = Scratch::new();
    let mut scan = Scan::new(&other, [2, 1], 8, &never);
    scan.about.width = 100;
    let why = scan.stitch(json!({})).unwrap_err();
    assert!(
        why.message()
            .contains("is 240 × 180 in 3 channels: 100 × 180 in colour was expected"),
        "{why}"
    );
    let why = scan.stitch(json!({ "radius_px": 0.0 })).unwrap_err();
    assert!(why.message().contains("a radius of 0 pixels"), "{why}");
    // The radius asked for is the one searched, and said so.
    let third = Scratch::new();
    let mut scan = Scan::new(&third, [2, 1], 8, &never);
    assert_eq!(
        scan.stitch(json!({ "radius_px": 2.5 })).unwrap()["radius_px"],
        2.5
    );
}
