//! The workflow `zoom.pyramid` (P3.03b), from `ext-deepzoom`'s library: a frame of a pretend
//! dataset, raw or through a recipe, made into a pyramid kept in a real store, and read back
//! against the frame.

use super::Scratch;
use super::libraries::{library, workspace};
use crate::loader::{Loaded, load_library};
use crate::workflows::{Answer, GRACE, Instrument, Run};
use crate::{Data, Manifest};
use serde_json::{Value as Json, json};
use std::sync::atomic::{AtomicBool, Ordering};
use tetera_core::frame::format::PixelFormat;
use tetera_core::{ErrorKind, Result};
use tetera_ext_sdk::abi::bayer;
use tetera_ext_sdk::instrument::{DatasetAbout, Geometry, Place, Read, Request};
use tetera_store::{
    ArtifactInfo, ArtifactWriter, DatasetSpec, DatasetWriter, MadeArtifact, Maker, NewArtifact,
    Samples, Store,
};
use zarrs::array::{Array, ArraySubset};
use zarrs::filesystem::FilesystemStore;

/// Each frame's width and height: wider than a chunk, so that its regions span two.
const SIZE: [u32; 2] = [700, 300];

/// A pixel at the sample, µm.
const PIXEL: f64 = 0.25;

/// The extension, loaded from its library.
fn loaded() -> Loaded {
    let path = workspace().join("extensions/rust/ext-deepzoom/manifest.toml");
    let manifest = Manifest::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
    load_library(
        &library("ext-deepzoom"),
        &manifest,
        Err("none".into()),
        None,
    )
    .unwrap()
}

/// Frame `n`'s sample of channel `c` at `x`, `y`, before its type keeps it.
fn value(n: u64, x: u32, y: u32, c: u32) -> f64 {
    f64::from((x * 7 + y * 13 + c * 101 + n as u32 * 17) % 4_093)
}

/// Frame `n`'s samples in `channels`, interleaved, each `value` as `kept` keeps it.
fn samples<T>(n: u64, channels: u32, kept: impl Fn(f64) -> T) -> Vec<T> {
    let [w, h] = SIZE;
    let mut out = Vec::with_capacity((w * h * channels) as usize);
    for y in 0..h {
        for x in 0..w {
            for c in 0..channels {
                out.push(kept(value(n, x, y, c)));
            }
        }
    }
    out
}

/// Frame `n` as it is read: raw, a mosaic of 12 bits; through `colour`, 8-bit colour; through
/// `depth`, grey floats; through `deep`, 16-bit colour; through `rgba`, four channels.
fn frame(n: u64, recipe: Option<&str>) -> Data {
    let [width, height] = SIZE;
    match recipe {
        None => Data::Raw {
            width,
            height,
            bayer: bayer::RGGB,
            bits: 12,
            sites: samples(n, 1, |v| v as u16),
        },
        Some("colour") => Data::U8 {
            width,
            height,
            channels: 3,
            samples: samples(n, 3, |v| (v % 256.0) as u8),
        },
        Some("depth") => Data::F32 {
            width,
            height,
            channels: 1,
            samples: samples(n, 1, |v| (v / 3.0) as f32),
        },
        Some("deep") => Data::U16 {
            width,
            height,
            channels: 3,
            samples: samples(n, 3, |v| (v * 16.0) as u16),
        },
        Some("rgba") => Data::U8 {
            width,
            height,
            channels: 4,
            samples: samples(n, 4, |v| (v % 256.0) as u8),
        },
        Some(other) => panic!("no recipe {other:?}"),
    }
}

/// A pretend dataset of two frames, and a real store, which keeps the pyramids with it.
struct Frames<'a> {
    store: Store,
    about: DatasetAbout,
    writing: Option<DatasetWriter>,
    lent: u64,
    /// Each frame read, and its recipe.
    reads: Vec<(u64, Option<String>)>,
    told: Vec<f64>,
    /// The run is cancelled once it says it is this far.
    cancel_at: Option<f64>,
    cancel: &'a AtomicBool,
}

impl<'a> Frames<'a> {
    fn new(scratch: &Scratch, cancel: &'a AtomicBool) -> Self {
        let store = Store::open(&scratch.0).unwrap();
        store.create_project("p").unwrap();
        let spec = DatasetSpec {
            name: "two frames".into(),
            kind: "capture".into(),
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
        let [width, height] = SIZE;
        let place = Place {
            position: None,
            time_ms: 0.0,
            name: None,
        };
        let about = DatasetAbout {
            id: writing.id().to_owned(),
            name: "two frames".into(),
            frames: 2,
            width,
            height,
            bayer: Some("RGGB".into()),
            bits: 12,
            pixel_size_um: PIXEL,
            objective: None,
            each: vec![place; 2],
            geometry: Geometry {
                pixel_size_um: PIXEL,
                width,
                height,
                angle_deg: 0.0,
                camera_to_stage: [[PIXEL, 0.0], [0.0, PIXEL]],
                calibration: None,
            },
            plan: None,
        };
        Self {
            store,
            about,
            writing: Some(writing),
            lent: 0,
            reads: Vec::new(),
            told: Vec::new(),
            cancel_at: None,
            cancel,
        }
    }

    /// Runs the workflow on it with `params` besides the dataset's.
    fn pyramid(&mut self, params: Json) -> Result<Json> {
        self.reads.clear();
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
        loaded().run_workflow("zoom.pyramid", &params, run)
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

    /// Level `k` of pyramid `id`: its shape, channels first, and its samples as numbers.
    fn level(&self, scratch: &Scratch, id: &str, k: usize) -> (Vec<u64>, Vec<f64>) {
        let info = self.store.dataset(&self.about.id).unwrap();
        let image = scratch
            .0
            .join(&info.path)
            .join("artifacts")
            .join(id)
            .join("image.ome.zarr");
        let store = std::sync::Arc::new(FilesystemStore::new(image).unwrap());
        let array = Array::open(store, &format!("/{k}")).unwrap();
        let shape = array.shape().to_vec();
        let all = ArraySubset::new_with_shape(shape.clone());
        let named = array.data_type().to_string();
        let numbers = match named.split(' ').next().unwrap_or_default() {
            "uint8" => array
                .retrieve_array_subset::<Vec<u8>>(&all)
                .unwrap()
                .into_iter()
                .map(f64::from)
                .collect(),
            "uint16" => array
                .retrieve_array_subset::<Vec<u16>>(&all)
                .unwrap()
                .into_iter()
                .map(f64::from)
                .collect(),
            "float32" => array
                .retrieve_array_subset::<Vec<f32>>(&all)
                .unwrap()
                .into_iter()
                .map(f64::from)
                .collect(),
            other => panic!("a level of {other}"),
        };
        (shape, numbers)
    }
}

impl Instrument for Frames<'_> {
    fn ask(&mut self, request: Request) -> Result<Answer> {
        match request {
            Request::DatasetInfo { dataset } => {
                assert_eq!(dataset, self.about.id);
                Answer::of(&self.about)
            }
            Request::ReadFrame {
                dataset,
                index,
                recipe,
            } => {
                assert_eq!(dataset, self.about.id);
                self.lent += 1;
                let data = frame(index, recipe.as_deref());
                self.reads.push((index, recipe));
                let read = Read {
                    frame: self.lent,
                    position: None,
                    numbers: Default::default(),
                };
                Ok(Answer {
                    frame: Some(data),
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
        self.store.keep_artifact(&self.about.id, made, None)?;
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

/// Frame `n`'s samples as a level keeps them: a plane a channel, each as `kept` keeps it.
fn planes(n: u64, channels: u32, kept: impl Fn(f64) -> f64) -> Vec<f64> {
    let [w, h] = SIZE;
    let mut out = Vec::with_capacity((w * h * channels) as usize);
    for c in 0..channels {
        for y in 0..h {
            for x in 0..w {
                out.push(kept(value(n, x, y, c)));
            }
        }
    }
    out
}

#[test]
fn a_raw_frame_and_frames_through_recipes_are_made_into_pyramids_of_their_own_samples() {
    let scratch = Scratch::new();
    let never = AtomicBool::new(false);
    let mut frames = Frames::new(&scratch, &never);

    // Raw: its sites, in 16-bit grey, and the look that shows its 12 bits.
    let raw = frames.pyramid(json!({ "frame": 1 })).unwrap();
    assert_eq!(frames.reads, [(1, None)]);
    assert_eq!(raw["size"], json!(SIZE));
    assert_eq!(
        (&raw["channels"], &raw["sample"]),
        (&json!(1), &json!("u16"))
    );
    assert_eq!(raw["look"], json!({ "white": 4_095 }));
    assert_eq!(raw["bands"], 1);
    // The progress rises to 1, a band at a time.
    assert_eq!(frames.told, [0.0, 1.0]);

    // Through a recipe to 8-bit colour, named, in bands of 7 rows.
    let colour = frames
        .pyramid(json!({ "frame": 0, "recipe": "colour", "name": "in colour", "band_rows": 7 }))
        .unwrap();
    assert_eq!(frames.reads, [(0, Some("colour".to_owned()))]);
    assert_eq!(
        (&colour["channels"], &colour["sample"]),
        (&json!(3), &json!("u8"))
    );
    assert_eq!(colour["look"], Json::Null);
    assert_eq!(colour["bands"], SIZE[1].div_ceil(7));
    assert_eq!(frames.told.len(), 1 + SIZE[1].div_ceil(7) as usize);
    assert!(
        frames.told.windows(2).all(|w| w[0] < w[1]),
        "{:?}",
        frames.told
    );

    // Floats in grey, and 16 bits in colour.
    let depth = frames.pyramid(json!({ "recipe": "depth" })).unwrap();
    assert_eq!(
        (&depth["channels"], &depth["sample"]),
        (&json!(1), &json!("f32"))
    );
    let deep = frames
        .pyramid(json!({ "recipe": "deep", "frame": 1 }))
        .unwrap();
    assert_eq!(
        (&deep["channels"], &deep["sample"]),
        (&json!(3), &json!("u16"))
    );

    // Each kept with the dataset, named, its smaller levels made, its pixel the dataset's.
    let kept = frames.finished();
    let names: Vec<&str> = kept.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "two frames, frame 1",
            "in colour",
            "two frames, frame 0",
            "two frames, frame 1"
        ]
    );
    assert_eq!(kept[0].summary, "Frame 1 of two frames, raw.");
    assert_eq!(kept[1].summary, "Frame 0 of two frames, through colour.");
    for (info, made) in kept.iter().zip([&raw, &colour, &depth, &deep]) {
        assert_eq!(info.id, made["pyramid"].as_str().unwrap());
        assert_eq!(info.kind, tetera_store::artifact::Kind::Pyramid);
        assert_eq!(
            info.about["levels"],
            json!([[700, 300], [350, 150], [175, 75]])
        );
        assert_eq!(info.about["pixel_size_um"], PIXEL);
    }
    // Each largest level is its frame's samples, as its type keeps them.
    type Case<'a> = (&'a Json, u64, u32, fn(f64) -> f64);
    let cases: [Case<'_>; 4] = [
        (&raw, 1, 1, |v| v),
        (&colour, 0, 3, |v| v % 256.0),
        (&depth, 0, 1, |v| f64::from((v / 3.0) as f32)),
        (&deep, 1, 3, |v| v * 16.0),
    ];
    for (made, n, channels, kept) in cases {
        let id = made["pyramid"].as_str().unwrap();
        let (shape, samples) = frames.level(&scratch, id, 0);
        assert_eq!(shape, [u64::from(channels), 300, 700]);
        assert!(samples == planes(n, channels, kept), "{made}");
    }
}

#[test]
fn a_frame_that_isnt_one_or_cant_be_a_pyramid_is_refused_and_a_cancel_leaves_nothing() {
    let scratch = Scratch::new();
    let cancel = AtomicBool::new(false);
    let mut frames = Frames::new(&scratch, &cancel);
    let refused = |frames: &mut Frames<'_>, params: Json| {
        let why = frames.pyramid(params).unwrap_err();
        why.message().to_owned()
    };
    let why = refused(&mut frames, json!({ "frame": 2 }));
    assert!(why.contains("frame 2 of a dataset of 2"), "{why}");
    assert!(frames.reads.is_empty(), "refused before it is read");
    let why = refused(&mut frames, json!({ "recipe": "rgba" }));
    assert!(
        why.contains("frame 0 through rgba is in 4 channels: a pyramid takes 1 or 3"),
        "{why}"
    );
    for (params, said) in [
        (json!({ "recipe": " " }), "a recipe of no name"),
        (json!({ "name": "" }), "a pyramid of no name"),
        (json!({ "band_rows": 0 }), "bands of 0 rows"),
        (json!({ "band_rows": 50_000 }), "a region holds"),
        // Rows of 700 pixels of 16-bit colour, 4,200 bytes: 64 MiB holds 15,978.
        (
            json!({ "recipe": "deep", "band_rows": 20_000 }),
            "bands of 20000 rows of 4200 bytes: a region holds 15978",
        ),
        (json!({ "frames": 1 }), "unknown field"),
    ] {
        let why = refused(&mut frames, params.clone());
        assert!(why.contains(said), "{params}: {why}");
    }

    // A cancel once the first band is written: nothing is kept.
    frames.cancel_at = Some(0.01);
    let why = frames
        .pyramid(json!({ "recipe": "colour", "band_rows": 50 }))
        .unwrap_err();
    assert_eq!(why.kind(), ErrorKind::Cancelled, "{why}");
    assert_eq!(frames.finished(), []);
    let info = frames.store.dataset(&frames.about.id).unwrap();
    let folder = scratch.0.join(&info.path).join("artifacts");
    let left = std::fs::read_dir(&folder).map_or(0, Iterator::count);
    assert_eq!(left, 0, "nothing left in {folder:?}");
}
