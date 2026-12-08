//! The workflow `histo.overview` (P3.09a), from `ext-histo`'s library, on a pretend instrument
//! whose slide holds a disc of tissue: the camera binned before the first frame, the tiles
//! taken at one z and placed by where the stage was, the tissue found where it lies, glass
//! alone finding none, and what is refused before the first move. Its focus map (P3.09a′):
//! points over the tissue, the pretend's surface found through them, a point without a focus
//! skipped and one focused wrongly dropped. Its datasets and artifacts are kept in a real store,
//! so that `histo.scan` (P3.09b′) can read its tiles back and write its pyramids.

use super::Scratch;
use super::libraries::{library, workspace};
use crate::loader::{Loaded, load_library};
use crate::workflows::{Answer, GRACE, Instrument, Run};
use crate::{Data, Manifest};
use serde_json::{Value as Json, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tetera_core::frame::format::PixelFormat;
use tetera_core::{Error, Result};
use tetera_ext_sdk::instrument::*;
use tetera_store::{
    ArtifactWriter, Contents, DatasetSpec, DatasetWriter, MadeArtifact, Maker, NewArtifact,
    Samples, Store,
};

mod scan;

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

/// A second disc, for a slide with two regions: its middle and radius, µm.
const SECOND: ([f64; 2], f64) = ([900.0, 200.0], 100.0);

/// The pretend's depth of field, µm.
const DEPTH: f64 = 8.0;

/// The slide's surface under the disc, µm: 50 at its middle, tilted and bowed, in mm from it.
fn surface(x: f64, y: f64) -> f64 {
    let (u, v) = ((x - DISC.0[0]) / 1e3, (y - DISC.0[1]) / 1e3);
    50.0 + 20.0 * u - 10.0 * v + 30.0 * u * u + 10.0 * u * v - 20.0 * v * v
}

/// What it did, in order.
#[derive(Debug, Clone, PartialEq)]
enum Did {
    Camera(Option<u32>),
    Move([f64; 3]),
    Snap,
    Focus,
}

/// A dataset the pretend was asked to make: what it was asked, its id in the store, its writer
/// until it is finished, and each frame added, in colour, with where the stage was.
struct Taken {
    new: NewDataset,
    id: String,
    writer: Option<DatasetWriter>,
    frames: Vec<(Vec<u8>, Position)>,
}

/// A pretend instrument: a stage at (1,000, 1,000, 100) µm, a camera that bins 1, 2 or 4, and
/// a slide of glass with `discs` of stain. Its autofocus finds the surface's z on a disc and
/// nothing on glass, but nothing at its `blank`th search and 30 µm too high at its `dust`th,
/// counted from 1. The run is cancelled once it says a progress whose message holds `cancel_at`.
struct Pretend {
    discs: Vec<([f64; 2], f64)>,
    depth: Option<f64>,
    blank: usize,
    dust: usize,
    searches: usize,
    at: [f64; 3],
    binning: u32,
    did: Vec<Did>,
    ranges: Vec<Option<f64>>,
    progress: Vec<(f64, String)>,
    names: Vec<String>,
    dataset: Option<NewDataset>,
    kept: Vec<MadeArtifact>,
    taken: u64,
    datasets: Vec<Taken>,
    snapped: Option<(Vec<u8>, Position)>,
    begun: Vec<String>,
    lent: u64,
    cancel_at: Option<&'static str>,
    cancel: Arc<AtomicBool>,
    store: Store,
    _scratch: Scratch,
}

impl Pretend {
    fn new(tissue: bool) -> Self {
        let scratch = Scratch::new();
        let store = Store::open(&scratch.0).unwrap();
        store.create_project("p").unwrap();
        Self {
            discs: if tissue { vec![DISC] } else { Vec::new() },
            depth: Some(DEPTH),
            blank: 0,
            dust: 0,
            searches: 0,
            at: [1_000.0, 1_000.0, 100.0],
            binning: 1,
            did: Vec::new(),
            ranges: Vec::new(),
            progress: Vec::new(),
            names: Vec::new(),
            dataset: None,
            kept: Vec::new(),
            taken: 0,
            datasets: Vec::new(),
            snapped: None,
            begun: Vec::new(),
            lent: 0,
            cancel_at: None,
            cancel: Arc::new(AtomicBool::new(false)),
            store,
            _scratch: scratch,
        }
    }

    fn run(&mut self, params: Json) -> Result<Json> {
        self.run_as("histo.overview", params)
    }

    fn run_as(&mut self, workflow: &str, params: Json) -> Result<Json> {
        let cancel = Arc::clone(&self.cancel);
        let run = Run {
            instrument: self,
            cancelled: &|| cancel.load(Ordering::Relaxed),
            overdue: &|| {},
            grace: GRACE,
        };
        loaded().run_workflow(workflow, &params, run)
    }

    /// The artifacts the store holds with dataset `id`, finished: their names.
    fn finished(&self, id: &str) -> Vec<String> {
        let mut names: Vec<String> = self
            .store
            .artifacts(id)
            .unwrap()
            .into_iter()
            .map(|a| a.name)
            .collect();
        names.sort();
        names
    }

    /// A binned frame's size, and its pixel, µm.
    fn frame(&self) -> ([u32; 2], f64) {
        (SENSOR.map(|s| s / self.binning), f64::from(self.binning))
    }

    /// Whether there is tissue at `(x, y)`.
    fn on_tissue(&self, x: f64, y: f64) -> bool {
        self.discs
            .iter()
            .any(|&([cx, cy], r)| (x - cx).hypot(y - cy) < r)
    }

    /// The colour of the slide at `(x, y)`: stain within the disc, else white glass.
    fn colour(&self, x: f64, y: f64) -> [u8; 3] {
        if self.on_tissue(x, y) {
            [150, 90, 160]
        } else {
            [255, 255, 255]
        }
    }

    /// The artifact kept as `name`.
    fn kept(&self, name: &str) -> &MadeArtifact {
        self.kept.iter().find(|m| m.new.name == name).unwrap()
    }

    /// The focus map kept, µm, row by row.
    fn map(&self) -> Vec<f32> {
        let tetera_store::Pixels::F32(zs) = &self.kept("focus_map").parts[0] else {
            panic!("the focus map isn't 32-bit floating point");
        };
        zs.clone()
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
                depth_of_field_um: self.depth,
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
                // The overview's tiles through the recipe, binned; the scan's raw.
                let recipe = (self.binning != 1).then_some("raw-to-colour");
                assert_eq!(how.recipe.as_deref(), recipe);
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
                self.snapped = Some((samples.clone(), at));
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
            Request::Autofocus(options) => {
                assert_eq!(
                    options,
                    FocusOptions {
                        range: options.range,
                        ..FocusOptions::default()
                    },
                    "the stock search, but its range"
                );
                self.ranges.push(options.range);
                self.did.push(Did::Focus);
                self.searches += 1;
                let [x, y, _] = self.at;
                let z = match self.searches {
                    n if n == self.blank || !self.on_tissue(x, y) => None,
                    n if n == self.dust => Some(surface(x, y) + 30.0),
                    _ => Some(surface(x, y)),
                };
                if let Some(z) = z {
                    self.at[2] = z;
                }
                Answer::of(&Focused {
                    z,
                    why: z.is_none().then(|| "no peak".to_owned()),
                    sharpness: Some(1.0),
                })
            }
            Request::Progress { done, message } => {
                if self.cancel_at.is_some_and(|at| message.contains(at)) {
                    self.cancel.store(true, Ordering::Relaxed);
                }
                self.progress.push((done, message));
                Answer::of(&())
            }
            Request::Release { .. } => Answer::of(&()),
            Request::Dataset(new) => {
                let spec = DatasetSpec {
                    name: new.name.clone(),
                    kind: "scan".into(),
                    format: PixelFormat::Mono8,
                    width: 4,
                    height: 4,
                    frames: 1,
                    pixel_size_um: pixel,
                    interval_s: 0.0,
                    z_step_um: None,
                    instrument: json!({}),
                };
                let writer = self.store.create_dataset("p", spec)?;
                self.datasets.push(Taken {
                    new: new.clone(),
                    id: writer.id().to_owned(),
                    writer: Some(writer),
                    frames: Vec::new(),
                });
                self.dataset = Some(new);
                Answer::of(&())
            }
            Request::Add { name, .. } => {
                self.names.push(name.unwrap_or_default());
                let frame = self.snapped.clone().expect("a frame snapped");
                let taken = self.datasets.last_mut().expect("a dataset made");
                taken.frames.push(frame);
                Answer::of(&(taken.frames.len() as u64))
            }
            Request::Finish => {
                let taken = self.datasets.last_mut().expect("a dataset made");
                let mut writer = taken.writer.take().expect("not finished yet");
                let meta = tetera_core::FrameMeta::default();
                writer.append_samples(Samples::U8(vec![0; 16]), meta)?;
                writer.finish()?;
                Answer::of(&Made {
                    id: taken.id.clone(),
                    frames: taken.frames.len() as u64,
                })
            }
            Request::DatasetInfo { dataset } => {
                let taken = self.made(&dataset);
                let [w, h] = SENSOR;
                Answer::of(&DatasetAbout {
                    id: taken.id.clone(),
                    name: taken.new.name.clone(),
                    frames: taken.frames.len() as u64,
                    width: w,
                    height: h,
                    bayer: None,
                    bits: 8,
                    pixel_size_um: 1.0,
                    objective: None,
                    each: taken
                        .frames
                        .iter()
                        .map(|(_, at)| Place {
                            position: Some(*at),
                            time_ms: 0.0,
                            name: None,
                        })
                        .collect(),
                    geometry: Geometry {
                        pixel_size_um: 1.0,
                        width: w,
                        height: h,
                        angle_deg: 0.0,
                        camera_to_stage: [[1.0, 0.0], [0.0, 1.0]],
                        calibration: None,
                    },
                    plan: taken.new.plan.clone(),
                })
            }
            Request::ReadFrame {
                dataset,
                index,
                recipe,
                ..
            } => {
                assert_eq!(recipe.as_deref(), Some("raw-to-colour"));
                let (samples, at) = self.made(&dataset).frames[index as usize].clone();
                self.lent += 1;
                let [w, h] = SENSOR;
                Ok(Answer {
                    frame: Some(Data::U8 {
                        width: w,
                        height: h,
                        channels: 3,
                        samples,
                    }),
                    ..Answer::of(&Read {
                        frame: self.lent,
                        position: Some(at),
                        numbers: Default::default(),
                    })?
                })
            }
            other => Err(Error::internal(format!(
                "a histo workflow doesn't ask {other:?}"
            ))),
        }
    }

    fn keep(&mut self, made: MadeArtifact, dataset: Option<String>) -> Result<()> {
        let dataset = dataset.expect("kept with a dataset");
        self.made(&dataset);
        self.store.keep_artifact(&dataset, made.clone(), None)?;
        self.kept.push(made);
        Ok(())
    }

    fn begin(
        &mut self,
        new: NewArtifact,
        maker: Maker,
        dataset: Option<String>,
    ) -> Result<ArtifactWriter> {
        let dataset = dataset.expect("kept with a dataset");
        self.made(&dataset);
        self.begun.push(new.name.clone());
        self.store.create_artifact(&dataset, new, maker, None)
    }
}

impl Pretend {
    /// The dataset it made with id `id`.
    fn made(&self, id: &str) -> &Taken {
        self.datasets
            .iter()
            .find(|d| d.id == id)
            .unwrap_or_else(|| panic!("no dataset {id}"))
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
    let done = pretend.run(overview(json!({ "focus_points": 0 }))).unwrap();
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
    assert_eq!(done["focus"], Json::Null);
    assert!(!pretend.did.contains(&Did::Focus));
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
    // No tissue, no points: the map is flat at the overview's z, and nothing is focused.
    assert_eq!(done["focus"]["kind"], "flat");
    assert_eq!(
        (&done["focus"]["points"], &done["focus"]["rms_um"]),
        (&json!(0), &Json::Null)
    );
    assert_eq!(
        done["focus"]["coefficients"],
        json!([50.0, 0.0, 0.0, 0.0, 0.0, 0.0])
    );
    assert!(!pretend.did.contains(&Did::Focus));
    let Contents::Table { ref rows, .. } = pretend.kept("focus_points").new.contents else {
        panic!("the focus points aren't a table");
    };
    assert!(rows.is_empty());
    assert!(pretend.map().iter().all(|&z| z == 50.0));
}

#[test]
fn a_focus_map_finds_the_surface_through_points_over_the_tissue() {
    let mut pretend = Pretend::new(true);
    (pretend.blank, pretend.dust) = (3, 7);
    let done = pretend
        .run(overview(json!({ "focus_inset_um": 20.0 })))
        .unwrap();
    // After the tiles, each of 16 points moved to, then focused.
    let snapped = pretend.did.iter().rposition(|d| *d == Did::Snap).unwrap();
    let after = &pretend.did[snapped + 1..];
    assert_eq!(after.len(), 32, "{after:?}");
    let points: Vec<[f64; 3]> = after
        .chunks(2)
        .map(|pair| match pair {
            [Did::Move(at), Did::Focus] => *at,
            other => panic!("not a move and a search: {other:?}"),
        })
        .collect();
    // Over the tissue, 20 µm in from its edge at least, but for a pixel; the first the
    // deepest, at the overview's z; the next at the first's focus; and spread apart.
    let ([cx, cy], r) = DISC;
    let from = |p: &[f64; 3]| (p[0] - cx).hypot(p[1] - cy);
    assert!(
        points.iter().all(|p| from(p) <= r - 20.0 + 5.0),
        "{points:?}"
    );
    assert!(from(&points[0]) <= 5.0, "{:?}", points[0]);
    assert_eq!(points[0][2], 50.0);
    assert_eq!(points[1][2], surface(points[0][0], points[0][1]));
    for (i, a) in points.iter().enumerate() {
        for b in &points[i + 1..] {
            assert!((a[0] - b[0]).hypot(a[1] - b[1]) >= 30.0, "{a:?} {b:?}");
        }
    }
    // The third found no focus and was skipped; the seventh, 30 µm too high, dropped; the
    // surface through the other 14 is the pretend's.
    let focus = &done["focus"];
    assert_eq!(focus["kind"], "quadratic");
    assert_eq!(
        ["points", "focused", "used", "skipped", "dropped"].map(|k| focus[k].as_u64().unwrap()),
        [16, 15, 14, 1, 1]
    );
    assert_eq!(focus["depth_of_field_um"], DEPTH);
    assert!(focus["rms_um"].as_f64().unwrap() < 1e-6, "{focus}");
    let centre: Vec<f64> = serde_json::from_value(focus["centre_um"].clone()).unwrap();
    let c: Vec<f64> = serde_json::from_value(focus["coefficients"].clone()).unwrap();
    for [x, y] in [[300.0, 200.0], [180.0, 250.0], [420.0, 120.0], [0.0, 400.0]] {
        let (u, v) = ((x - centre[0]) / 1e3, (y - centre[1]) / 1e3);
        let z = c[0] + c[1] * u + c[2] * v + c[3] * u * u + c[4] * u * v + c[5] * v * v;
        assert!((z - surface(x, y)).abs() < 1e-6, "at ({x}, {y}): {z}");
    }
    // The points' table says so.
    let Contents::Table {
        ref columns,
        ref rows,
    } = pretend.kept("focus_points").new.contents
    else {
        panic!("the focus points aren't a table");
    };
    let names: Vec<&str> = columns.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(names, ["x", "y", "z", "map_z", "miss", "used", "why"]);
    assert!(columns.iter().all(|c| !c.summary.is_empty()), "{columns:?}");
    assert_eq!(rows.len(), 16);
    assert_eq!(
        (&rows[2][2], &rows[2][5], &rows[2][6]),
        (&Json::Null, &json!(false), &json!("no focus: no peak"))
    );
    assert_eq!(rows[6][5], false);
    assert!(rows[6][6].as_str().unwrap().starts_with("dropped"));
    assert!((rows[6][4].as_f64().unwrap() - 30.0).abs() < 1e-6);
    for (i, row) in rows.iter().enumerate().filter(|(i, _)| ![2, 6].contains(i)) {
        assert_eq!((&row[5], &row[6]), (&json!(true), &Json::Null), "row {i}");
        assert!(row[4].as_f64().unwrap().abs() < 1e-6, "row {i}");
    }
    // The map is the surface at each of the overview's pixels' middles.
    let map = pretend.map();
    assert_eq!(map.len(), 120 * 80);
    for (i, &z) in map.iter().enumerate() {
        let (x, y) = ((i % 120) as f64 * 5.0 + 2.5, (i / 120) as f64 * 5.0 + 2.5);
        assert!(
            (f64::from(z) - surface(x, y)).abs() < 1e-3,
            "pixel {i}: {z}"
        );
    }
    let Contents::Report {
        ref markdown,
        ref shows,
    } = pretend.kept("summary").new.contents
    else {
        panic!("the summary isn't a report");
    };
    assert!(
        markdown.contains("a quadratic through 14 of 16 points"),
        "{markdown}"
    );
    assert_eq!(shows.len(), 5);
    // The stock search at each point; or over a range asked for.
    assert_eq!(pretend.ranges, [None; 16]);
    let mut narrow = Pretend::new(true);
    narrow
        .run(overview(json!({ "focus_points": 2, "focus_range": 2.5 })))
        .unwrap();
    assert_eq!(narrow.ranges, [Some(2.5); 2]);
    // Its progress: the tiles to 0.8, then the tissue, then each point to 0.95.
    let tiles = &pretend.progress[..36];
    for (i, (done, message)) in tiles.iter().enumerate() {
        assert!((done - 0.8 * (i + 1) as f64 / 36.0).abs() < 1e-12, "{done}");
        assert_eq!(message, &format!("tile {} of 36", i + 1));
    }
    assert_eq!(pretend.progress[36], (0.8, "finding the tissue".to_owned()));
    let focused = &pretend.progress[37..];
    assert_eq!(focused.len(), 16);
    for (i, (done, message)) in focused.iter().enumerate() {
        assert!(
            (done - (0.8 + 0.15 * (i + 1) as f64 / 16.0)).abs() < 1e-12,
            "{done}"
        );
        assert_eq!(message, &format!("focus point {} of 16", i + 1));
    }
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
    // A pixel as large as a binned frame's is the overview's to take.
    let mut equal = Pretend::new(true);
    equal
        .run(overview(json!({ "binning": 4, "pixel_um": 4.0 })))
        .unwrap();
    // Parameters out of range: before the instrument is asked anything.
    let e = pretend
        .run(overview(json!({ "overlap": 0.9 })))
        .unwrap_err();
    assert!(e.message().contains("overlap is 0 to 0.5"), "{e}");
    assert_eq!(pretend.did.len(), 1);
    // A focus map without the objective's depth of field: before the camera is touched; and
    // without a map, the run goes ahead.
    let mut pretend = Pretend::new(true);
    pretend.depth = None;
    let e = pretend.run(overview(json!({}))).unwrap_err();
    assert!(
        e.message().contains("needs the objective's depth of field"),
        "{e}"
    );
    assert!(pretend.did.is_empty());
    let done = pretend.run(overview(json!({ "focus_points": 0 }))).unwrap();
    assert_eq!(done["focus"], Json::Null);
}
