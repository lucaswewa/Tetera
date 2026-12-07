//! The workflow `volume.make` (P3.07b), from `ext-volume`'s library, on a pretend z-stack whose
//! voxels say where they are, written to a real store and read back from it.

use super::Scratch;
use super::artifacts::Stores;
use super::libraries::{library, workspace};
use crate::loader::{Loaded, load_library};
use crate::workflows::{Answer, GRACE, Instrument, Run};
use crate::{Data, Manifest};
use serde_json::{Value as Json, json};
use std::sync::atomic::{AtomicBool, Ordering};
use tetera_core::{ErrorKind, Result};
use tetera_ext_sdk::instrument::{DatasetAbout, Geometry, Place, Position, Read, Request};
use tetera_store::artifact::kinds::SampleType;
use tetera_store::{ArtifactWriter, Maker, NewArtifact, Pixels};

/// A frame's width and height, pixels.
const SIZE: [u32; 2] = [24, 16];

/// A pixel at the sample, µm.
const PIXEL: f64 = 0.25;

/// The lowest plane, and the step from one to the next, µm.
const LOWEST: f64 = 50.0;
const STEP: f64 = 0.5;

/// The extension, loaded from its library.
fn loaded() -> Loaded {
    let path = workspace().join("extensions/rust/ext-volume/manifest.toml");
    let manifest = Manifest::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
    let gpu = Err("a test's server lends none".into());
    load_library(&library("ext-volume"), &manifest, gpu, None).unwrap()
}

/// Tile `tile`'s plane `k` from the lowest, its pixel (x, y): each channel says one of them.
fn voxel(tile: u32, k: u32, x: u32, y: u32) -> [u8; 3] {
    [
        (10 * x + k + tile) as u8,
        (15 * y + 2 * k) as u8,
        (200 + x - 30 * k) as u8,
    ]
}

/// A pretend z-stack, its frames taken from the top down, kept in a store's dataset.
struct Stack<'a> {
    stores: Stores,
    about: DatasetAbout,
    /// Each frame's tile and plane from the lowest.
    planes: Vec<(u32, u32)>,
    /// How many times each frame was read, and the progress told, in the last run.
    reads: Vec<usize>,
    told: Vec<f64>,
    /// The run is cancelled once it says it is this far.
    cancel_at: Option<f64>,
    cancel: &'a AtomicBool,
}

impl<'a> Stack<'a> {
    /// `tiles` stacks of `planes` planes from [`LOWEST`], [`STEP`] apart, each tile 100 µm to
    /// the right of the last; named for its tile if there is more than one.
    fn new(scratch: &Scratch, tiles: u32, planes: u32, cancel: &'a AtomicBool) -> Self {
        let stores = Stores::new(scratch);
        let (mut each, mut taken) = (Vec::new(), Vec::new());
        for tile in 0..tiles {
            for k in (0..planes).rev() {
                each.push(Place {
                    position: Some(Position {
                        x: 100.0 * f64::from(tile),
                        y: 50.0,
                        z: LOWEST + STEP * f64::from(k),
                    }),
                    time_ms: each.len() as f64,
                    name: (tiles > 1).then(|| format!("r1c{} z{}", tile + 1, k + 1)),
                });
                taken.push((tile, k));
            }
        }
        let plan = (tiles > 1).then(|| json!({ "kind": "tiled_stack", "planes": planes }));
        let about = DatasetAbout {
            id: stores.dataset.clone(),
            name: "stack".into(),
            frames: each.len() as u64,
            width: SIZE[0],
            height: SIZE[1],
            bayer: Some("RGGB".into()),
            bits: 12,
            pixel_size_um: PIXEL,
            objective: None,
            each,
            geometry: Geometry {
                pixel_size_um: PIXEL,
                width: SIZE[0],
                height: SIZE[1],
                angle_deg: 0.0,
                camera_to_stage: [[PIXEL, 0.0], [0.0, PIXEL]],
                calibration: Some(1),
            },
            plan,
        };
        Self {
            stores,
            about,
            reads: vec![0; taken.len()],
            planes: taken,
            told: Vec::new(),
            cancel_at: None,
            cancel,
        }
    }

    /// Runs the workflow on it with `params` besides the dataset's.
    fn make(&mut self, params: Json) -> Result<Json> {
        self.reads = vec![0; self.planes.len()];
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
        loaded().run_workflow("volume.make", &params, run)
    }

    /// The volumes kept, once the dataset is finished: their names.
    fn kept(&mut self) -> Vec<String> {
        self.stores.finish();
        let kept = self.stores.store.artifacts(&self.stores.dataset).unwrap();
        kept.into_iter().map(|a| a.name).collect()
    }
}

impl Instrument for Stack<'_> {
    fn ask(&mut self, request: Request) -> Result<Answer> {
        match request {
            Request::DatasetInfo { dataset } => {
                assert_eq!(dataset, self.about.id);
                Answer::of(&self.about)
            }
            Request::ReadFrame { index, recipe, .. } => {
                assert_eq!(recipe.as_deref(), Some("raw-to-colour"));
                self.reads[index as usize] += 1;
                let (tile, k) = self.planes[index as usize];
                let samples = (0..SIZE[1])
                    .flat_map(|y| (0..SIZE[0]).flat_map(move |x| voxel(tile, k, x, y)))
                    .collect();
                let read = Read {
                    frame: index + 1,
                    position: self.about.each[index as usize].position,
                    numbers: Default::default(),
                };
                Ok(Answer {
                    frame: Some(Data::U8 {
                        width: SIZE[0],
                        height: SIZE[1],
                        channels: 3,
                        samples,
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

    fn begin(
        &mut self,
        new: NewArtifact,
        maker: Maker,
        dataset: Option<String>,
    ) -> Result<ArtifactWriter> {
        assert_eq!(dataset.as_deref(), Some(self.about.id.as_str()));
        self.stores.begin(new, maker, dataset)
    }
}

/// An 8-bit sRGB sample's optical density, from IEC 61966-2-1's curve.
fn density(sample: u8) -> f64 {
    let c = f64::from(sample) / 255.0;
    let linear = if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    };
    -linear.max(1e-3).log10()
}

#[test]
fn a_stack_becomes_a_volume_from_its_lowest_plane_its_voxel_the_pixel_by_the_step() {
    let (scratch, never) = (Scratch::new(), AtomicBool::new(false));
    let mut stack = Stack::new(&scratch, 1, 6, &never);
    let got = stack.make(json!({})).unwrap();
    // Each frame read once, and the progress told after each plane.
    assert_eq!(stack.reads, [1; 6]);
    assert_eq!(stack.told.len(), 6);
    assert!(
        stack.told.windows(2).all(|w| w[0] < w[1]),
        "{:?}",
        stack.told
    );
    assert!((stack.told[5] - 1.0).abs() < 1e-12);
    // Taken from the top down: the lowest is the last frame.
    assert_eq!(got["frames"], json!([5, 4, 3, 2, 1, 0]));
    assert_eq!(got["z_um"], json!([50.0, 50.5, 51.0, 51.5, 52.0, 52.5]));
    assert_eq!(got["size"], json!([24, 16, 6]));
    assert_eq!(got["voxel_um"], json!([PIXEL, PIXEL, STEP]));
    assert_eq!(got["values"], "colour");
    assert_eq!(got["tile"], Json::Null);
    assert_eq!(
        got["crop"],
        json!({ "x": [0, 24], "y": [0, 16], "planes": [0, 6] })
    );
    assert!(got["seconds"].as_f64().unwrap() > 0.0);
    let id = got["volume"].as_str().unwrap().to_owned();
    assert_eq!(stack.kept(), ["volume"]);
    let store = &stack.stores.store;
    let info = &store.artifacts(&stack.stores.dataset).unwrap()[0];
    assert_eq!(info.id, id);
    assert!(
        info.summary
            .starts_with("The z-stack's 6 planes, 0.500 µm apart, as a volume of 24 × 16 × 6 voxels, each 0.25 µm across: in 8-bit sRGB"),
        "{}",
        info.summary
    );
    let volume = store.volume(&id).unwrap();
    assert_eq!(
        (volume.pixel_size_um(), volume.z_step_um()),
        (Some(PIXEL), Some(STEP))
    );
    assert_eq!((volume.channels(), volume.sample()), (3, SampleType::U8));
    // Every voxel the frame's pixel, plane by plane from the lowest.
    let brick = volume.read(0, [0, 0, 0], [24, 16, 6]).unwrap();
    let want = (0..6)
        .flat_map(|k| (0..16).flat_map(move |y| (0..24).flat_map(move |x| voxel(0, k, x, y))));
    assert_eq!(brick.voxels, Pixels::U8(want.collect()));
}

#[test]
fn as_absorbance_each_voxel_is_its_pixel_s_mean_optical_density() {
    let (scratch, never) = (Scratch::new(), AtomicBool::new(false));
    let mut stack = Stack::new(&scratch, 1, 4, &never);
    let got = stack.make(json!({ "values": "absorbance" })).unwrap();
    assert_eq!(got["values"], "absorbance");
    assert_eq!(stack.kept(), ["absorbance"]);
    let volume = stack
        .stores
        .store
        .volume(got["volume"].as_str().unwrap())
        .unwrap();
    assert_eq!((volume.channels(), volume.sample()), (1, SampleType::F32));
    let brick = volume.read(0, [0, 0, 0], [24, 16, 4]).unwrap();
    let Pixels::F32(got) = brick.voxels else {
        panic!("not floats: {:?}", brick.voxels);
    };
    let mut i = 0;
    for k in 0..4 {
        for y in 0..16 {
            for x in 0..24 {
                let want = voxel(0, k, x, y).map(density).iter().sum::<f64>() / 3.0;
                assert!((f64::from(got[i]) - want).abs() < 1e-5, "({x}, {y}, {k})");
                i += 1;
            }
        }
    }
}

#[test]
fn a_tile_s_stack_is_cropped_to_a_box_in_micrometres() {
    let (scratch, never) = (Scratch::new(), AtomicBool::new(false));
    let mut stack = Stack::new(&scratch, 2, 6, &never);
    let why = stack.make(json!({})).unwrap_err();
    assert!(why.message().contains("name one of its tiles"), "{why}");
    let why = stack.make(json!({ "tile": "r2c1" })).unwrap_err();
    assert!(
        why.message().contains("no frames of a tile named \"r2c1\""),
        "{why}"
    );
    // From 0.5 µm across and 0.25 µm down, 1 µm by 0.5 µm, and from 0.5 µm above the lowest
    // plane for 1 µm: pixels 2 to 5 across, 1 and 2 down, and the 2nd plane to the 4th.
    let crop = json!({ "at_um": [0.5, 0.25, 0.5], "size_um": [1.0, 0.5, 1.0] });
    let got = stack.make(json!({ "tile": "r1c2", "crop": crop })).unwrap();
    assert_eq!(stack.reads, [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 0]);
    assert_eq!(got["frames"], json!([10, 9, 8]));
    assert_eq!(got["z_um"], json!([50.5, 51.0, 51.5]));
    assert_eq!(got["tile"], "r1c2");
    assert_eq!(got["size"], json!([4, 2, 3]));
    assert_eq!(
        got["crop"],
        json!({ "x": [2, 6], "y": [1, 3], "planes": [1, 4] })
    );
    assert_eq!(stack.told, [1.0 / 3.0, 2.0 / 3.0, 1.0]);
    assert_eq!(stack.kept(), ["r1c2, volume"]);
    let volume = stack
        .stores
        .store
        .volume(got["volume"].as_str().unwrap())
        .unwrap();
    let brick = volume.read(0, [0, 0, 0], [4, 2, 3]).unwrap();
    let want =
        (1..4).flat_map(|k| (1..3).flat_map(move |y| (2..6).flat_map(move |x| voxel(1, k, x, y))));
    assert_eq!(brick.voxels, Pixels::U8(want.collect()));
}

#[test]
fn an_uneven_stack_one_plane_or_a_box_of_none_is_refused_before_a_plane_is_read() {
    let (scratch, never) = (Scratch::new(), AtomicBool::new(false));
    let mut stack = Stack::new(&scratch, 1, 5, &never);
    if let Some(p) = stack.about.each[2].position.as_mut() {
        p.z += 0.1;
    }
    let why = stack.make(json!({})).unwrap_err();
    assert!(
        why.message().contains(
            "planes at 50.5 and 51.1 µm are 0.600 µm apart, and the stack's mean step is 0.500"
        ),
        "{why}"
    );
    assert_eq!(stack.reads, [0; 5]);
    let other = Scratch::new();
    let mut stack = Stack::new(&other, 1, 1, &never);
    let why = stack.make(json!({})).unwrap_err();
    assert!(
        why.message()
            .contains("a stack of 1 planes: from 2 to 1000"),
        "{why}"
    );
    let other = Scratch::new();
    let mut stack = Stack::new(&other, 1, 5, &never);
    let crop = json!({ "at_um": [0, 0, 0.1], "size_um": [1, 1, 0.3] });
    let why = stack.make(json!({ "crop": crop })).unwrap_err();
    assert!(why.message().contains("keeps nothing"), "{why}");
    assert_eq!(stack.reads, [0; 5]);
    let crop = json!({ "at_um": [0, 0, 0], "size_um": [1, 0, 1] });
    let why = stack.make(json!({ "crop": crop })).unwrap_err();
    assert!(why.message().contains("sides above 0"), "{why}");
    assert!(stack.kept().is_empty());
}

#[test]
fn a_plane_not_in_colour_or_a_cancel_keeps_no_volume() {
    let (scratch, never) = (Scratch::new(), AtomicBool::new(false));
    let mut stack = Stack::new(&scratch, 1, 5, &never);
    stack.about.height = 12;
    let why = stack.make(json!({})).unwrap_err();
    assert!(
        why.message()
            .contains("is 24 × 16 in 3 channels: 24 × 12 in colour was expected"),
        "{why}"
    );
    assert!(stack.kept().is_empty());
    let (scratch, cancel) = (Scratch::new(), AtomicBool::new(false));
    let mut stack = Stack::new(&scratch, 1, 5, &cancel);
    stack.cancel_at = Some(0.6);
    let why = stack.make(json!({})).unwrap_err();
    assert_eq!(why.kind(), ErrorKind::Cancelled, "{why}");
    // Cancelled once the third plane of five was written.
    assert_eq!(stack.reads, [0, 0, 1, 1, 1]);
    assert!(stack.kept().is_empty());
}
