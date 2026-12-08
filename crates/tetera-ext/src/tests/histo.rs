//! The workflow `histo.overview` (P3.09a), from `ext-histo`'s library, on a pretend instrument
//! whose slide holds a disc of tissue: the camera binned before the first frame, the tiles
//! taken at one z and placed by where the stage was, the tissue found where it lies, glass
//! alone finding none, and what is refused before the first move.

use super::libraries::{library, workspace};
use crate::loader::{Loaded, load_library};
use crate::workflows::{Answer, GRACE, Instrument, Run};
use crate::{Data, Manifest};
use serde_json::{Value as Json, json};
use tetera_core::{Error, Result};
use tetera_ext_sdk::instrument::*;
use tetera_store::Contents;
use tetera_store::MadeArtifact;

/// The extension, loaded from its library.
fn loaded() -> Loaded {
    let path = workspace().join("extensions/rust/ext-histo/manifest.toml");
    let manifest = Manifest::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
    load_library(&library("ext-histo"), &manifest, Err("none".into()), None).unwrap()
}

/// The sensor, unbinned: 120 × 80 pixels of 1 µm at the sample.
const SENSOR: [u32; 2] = [120, 80];

/// The disc of tissue: its middle and radius, µm.
const DISC: ([f64; 2], f64) = ([300.0, 200.0], 150.0);

/// What it did, in order.
#[derive(Debug, Clone, PartialEq)]
enum Did {
    Camera(Option<u32>),
    Move([f64; 3]),
    Snap,
}

/// A pretend instrument: a stage at (1,000, 1,000, 100) µm, a camera that bins 1, 2 or 4, and
/// a slide of glass with, if `tissue`, a disc of stain.
struct Pretend {
    tissue: bool,
    at: [f64; 3],
    binning: u32,
    did: Vec<Did>,
    names: Vec<String>,
    dataset: Option<NewDataset>,
    kept: Vec<MadeArtifact>,
    taken: u64,
}

impl Pretend {
    fn new(tissue: bool) -> Self {
        Self {
            tissue,
            at: [1_000.0, 1_000.0, 100.0],
            binning: 1,
            did: Vec::new(),
            names: Vec::new(),
            dataset: None,
            kept: Vec::new(),
            taken: 0,
        }
    }

    fn run(&mut self, params: Json) -> Result<Json> {
        let run = Run {
            instrument: self,
            cancelled: &|| false,
            overdue: &|| {},
            grace: GRACE,
        };
        loaded().run_workflow("histo.overview", &params, run)
    }

    /// A binned frame's size, and its pixel, µm.
    fn frame(&self) -> ([u32; 2], f64) {
        (SENSOR.map(|s| s / self.binning), f64::from(self.binning))
    }

    /// The colour of the slide at `(x, y)`: stain within the disc, else white glass.
    fn colour(&self, x: f64, y: f64) -> [u8; 3] {
        let ([cx, cy], r) = DISC;
        if self.tissue && (x - cx).hypot(y - cy) < r {
            [150, 90, 160]
        } else {
            [255, 255, 255]
        }
    }

    /// The artifact kept as `name`.
    fn kept(&self, name: &str) -> &MadeArtifact {
        self.kept.iter().find(|m| m.new.name == name).unwrap()
    }

    /// The tissue's mask kept, and its width.
    fn mask(&self) -> (Vec<bool>, usize) {
        let made = self.kept("tissue");
        let Contents::Image { width, .. } = made.new.contents else {
            panic!("the tissue isn't an image");
        };
        let tetera_store::Pixels::U8(samples) = &made.parts[0] else {
            panic!("the tissue isn't 8-bit");
        };
        (samples.iter().map(|&s| s == 255).collect(), width as usize)
    }
}

impl Instrument for Pretend {
    fn ask(&mut self, request: Request) -> Result<Answer> {
        let ([w, h], pixel) = self.frame();
        match request {
            Request::State => Answer::of(&State {
                position: Position {
                    x: self.at[0],
                    y: self.at[1],
                    z: self.at[2],
                },
                objective: None,
                lights: Vec::new(),
                camera: Camera {
                    binning: (self.binning != 1).then_some(self.binning),
                    ..Camera::default()
                },
                field: [f64::from(SENSOR[0]), f64::from(SENSOR[1])],
                geometry: Geometry {
                    pixel_size_um: pixel,
                    width: w,
                    height: h,
                    angle_deg: 0.0,
                    camera_to_stage: [[pixel, 0.0], [0.0, pixel]],
                    calibration: None,
                },
                travel: Travel {
                    x: [0.0, 100_000.0],
                    y: [0.0, 75_000.0],
                    z: [0.0, 10_000.0],
                },
                depth_of_field_um: None,
            }),
            Request::Camera(camera) => {
                self.did.push(Did::Camera(camera.binning));
                let b = camera.binning();
                if ![1, 2, 4].contains(&b) {
                    return Err(Error::invalid_argument(format!("no mode binned {b} × {b}")));
                }
                self.binning = b;
                Answer::of(&camera)
            }
            Request::Move { to } => {
                self.at = [to.x, to.y, to.z];
                self.did.push(Did::Move(self.at));
                Answer::of(&to)
            }
            Request::Snap(how) => {
                assert_eq!(how.recipe.as_deref(), Some("raw-to-colour"));
                self.did.push(Did::Snap);
                self.taken += 1;
                let mut samples = Vec::with_capacity((w * h * 3) as usize);
                for row in 0..h {
                    for col in 0..w {
                        let dx = (f64::from(col) + 0.5 - f64::from(w) / 2.0) * pixel;
                        let dy = (f64::from(row) + 0.5 - f64::from(h) / 2.0) * pixel;
                        samples.extend(self.colour(self.at[0] + dx, self.at[1] + dy));
                    }
                }
                let at = Position {
                    x: self.at[0],
                    y: self.at[1],
                    z: self.at[2],
                };
                Ok(Answer {
                    frame: Some(Data::U8 {
                        width: w,
                        height: h,
                        channels: 3,
                        samples,
                    }),
                    ..Answer::of(&Snapped {
                        frame: self.taken,
                        position: at,
                        numbers: Default::default(),
                    })?
                })
            }
            Request::Release { .. } | Request::Progress { .. } => Answer::of(&()),
            Request::Dataset(new) => {
                self.dataset = Some(new);
                Answer::of(&())
            }
            Request::Add { name, .. } => {
                self.names.push(name.unwrap_or_default());
                Answer::of(&(self.names.len() as u64))
            }
            Request::Finish => Answer::of(&Made {
                id: "d1".into(),
                frames: self.names.len() as u64,
            }),
            other => Err(Error::internal(format!(
                "an overview doesn't ask {other:?}"
            ))),
        }
    }

    fn keep(&mut self, made: MadeArtifact, dataset: Option<String>) -> Result<()> {
        assert_eq!(dataset.as_deref(), Some("d1"));
        self.kept.push(made);
        Ok(())
    }
}

/// An overview of the rectangle from (0, 0) to (600, 400) µm, binned 2, its pixel 5 µm.
fn overview(more: Json) -> Json {
    let mut p = json!({
        "project": "p", "name": "overview", "x0": 600.0, "y0": 400.0, "x1": 0.0, "y1": 0.0,
        "overlap": 0.1, "pixel_um": 5.0, "z": 50.0,
    });
    p.as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    p
}

#[test]
fn an_overview_bins_the_camera_and_finds_the_tissue_where_it_lies() {
    let mut pretend = Pretend::new(true);
    let done = pretend.run(overview(json!({}))).unwrap();
    // Binned before the first move; 6 × 6 tiles of a 120 × 80 µm field, at z 50.
    assert_eq!(pretend.did[0], Did::Camera(Some(2)));
    let moves: Vec<[f64; 3]> = pretend
        .did
        .iter()
        .filter_map(|d| match d {
            Did::Move(at) => Some(*at),
            _ => None,
        })
        .collect();
    assert_eq!(moves.len(), 36);
    assert!(moves.iter().all(|m| m[2] == 50.0));
    assert_eq!([moves[0][0], moves[0][1]], [60.0, 40.0]);
    assert_eq!(
        [moves[6][0], moves[6][1]],
        [540.0, 104.0],
        "the second row backwards"
    );
    assert_eq!(pretend.did.iter().filter(|d| **d == Did::Snap).count(), 36);
    assert_eq!(
        (&pretend.names[0], &pretend.names[6]),
        (&"r1c1".to_owned(), &"r2c6".to_owned())
    );
    let new = pretend.dataset.as_ref().unwrap();
    assert_eq!(
        (new.frames, &new.plan.as_ref().unwrap()["tiles"]),
        (36, &json!([6, 6]))
    );
    assert_eq!(done["tiles"], json!([6, 6]));
    assert_eq!(done["overview"]["size"], json!([120, 80]));
    assert_eq!(done["overview"]["origin_um"], json!([0.0, 0.0]));
    // The disc is π 150² of 600 × 400 µm: 29.5 %.
    let share = done["tissue_share"].as_f64().unwrap();
    assert!((share - 0.2945).abs() < 0.01, "{share}");
    // Each of the overview's pixels against the disc, but those its edge crosses.
    let (mask, width) = pretend.mask();
    let ([cx, cy], r) = DISC;
    let mut wrong = 0;
    for (i, &tissue) in mask.iter().enumerate() {
        let (x, y) = (
            (i % width) as f64 * 5.0 + 2.5,
            (i / width) as f64 * 5.0 + 2.5,
        );
        let from = (x - cx).hypot(y - cy) - r;
        if from.abs() > 5.0 && tissue != (from < 0.0) {
            wrong += 1;
        }
    }
    assert_eq!(wrong, 0);
    // One region, the disc's box grown by 100 µm, kept within the rectangle.
    let regions = done["regions"].as_array().unwrap();
    assert_eq!(regions.len(), 1, "{regions:?}");
    for (axis, wanted) in [("x", [50.0, 550.0]), ("y", [0.0, 400.0])] {
        let got: Vec<f64> = regions[0][axis]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v.as_f64().unwrap())
            .collect();
        assert!(
            (got[0] - wanted[0]).abs() <= 5.0 && (got[1] - wanted[1]).abs() <= 5.0,
            "{axis}: {got:?}"
        );
    }
    let names: Vec<&str> = pretend.kept.iter().map(|m| m.new.name.as_str()).collect();
    assert_eq!(names, ["overview", "tissue", "regions", "summary"]);
    let Contents::Image {
        channels,
        pixel_size_um,
        ..
    } = pretend.kept("overview").new.contents
    else {
        panic!("the overview isn't an image");
    };
    assert_eq!((channels, pixel_size_um), (3, Some(5.0)));
    let Contents::Annotations { ref shapes, .. } = pretend.kept("regions").new.contents else {
        panic!("the regions aren't annotations");
    };
    assert_eq!(shapes[0].label, "1");
}

#[test]
fn a_slide_of_glass_alone_has_no_tissue() {
    let mut pretend = Pretend::new(false);
    let done = pretend.run(overview(json!({ "binning": 4 }))).unwrap();
    assert_eq!(pretend.did[0], Did::Camera(Some(4)));
    assert_eq!(done["tissue_share"], 0.0);
    assert_eq!(done["regions"], json!([]));
    assert!(
        (done["level"].as_f64().unwrap() - 0.05).abs() < 1e-6,
        "the floor"
    );
    assert!(pretend.mask().0.iter().all(|&t| !t));
}

#[test]
fn what_it_cant_do_is_refused_before_the_first_move() {
    // Beyond the stage's travel: before the camera is touched.
    let mut pretend = Pretend::new(true);
    let e = pretend.run(overview(json!({ "x1": -10.0 }))).unwrap_err();
    assert!(e.message().contains("beyond the stage's travel"), "{e}");
    assert!(pretend.did.is_empty());
    // A binning the camera has no mode for: said, and nothing moves.
    let e = pretend.run(overview(json!({ "binning": 3 }))).unwrap_err();
    assert!(e.message().contains("no mode binned 3 × 3"), "{e}");
    assert_eq!(pretend.did, [Did::Camera(Some(3))]);
    // A pixel smaller than a binned frame's: after the camera is binned, before any move.
    let mut pretend = Pretend::new(true);
    let e = pretend
        .run(overview(json!({ "binning": 4, "pixel_um": 2.0 })))
        .unwrap_err();
    assert!(
        e.message()
            .contains("smaller than a frame's binned 4, 4 µm"),
        "{e}"
    );
    assert_eq!(pretend.did, [Did::Camera(Some(4))]);
    // Parameters out of range: before the instrument is asked anything.
    let e = pretend
        .run(overview(json!({ "overlap": 0.9 })))
        .unwrap_err();
    assert!(e.message().contains("overlap is 0 to 0.5"), "{e}");
    assert_eq!(pretend.did.len(), 1);
}
