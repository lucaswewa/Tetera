//! The workflows `scans.raster` and `scans.positions` (P3.04b), from `ext-scans`' library, on a
//! pretend instrument: where each takes its frames and how it comes to them, where it focuses,
//! the names and the plan it gives its dataset, what it refuses before its first move, and a
//! cancel.

use super::libraries::{library, workspace};
use crate::loader::{Loaded, load_library};
use crate::workflows::{Answer, GRACE, Instrument, Run};
use crate::{Data, Manifest};
use serde_json::{Value as Json, json};
use std::sync::atomic::{AtomicBool, Ordering};
use tetera_core::{Error, ErrorKind, Result};
use tetera_ext_sdk::instrument::*;

/// The extension, loaded from its library.
fn loaded() -> Loaded {
    let path = workspace().join("extensions/rust/ext-scans/manifest.toml");
    let manifest = Manifest::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
    load_library(&library("ext-scans"), &manifest, Err("none".into()), None).unwrap()
}

/// Where the stage starts, µm.
const START: [f64; 3] = [5_000.0, 4_000.0, 100.0];

/// Where an autofocus that finds nothing leaves the stage's z.
const LOST: f64 = 9_999.0;

/// What a workflow did, in order: a move, an autofocus, a frame taken where the stage was, and
/// a frame added with its name.
#[derive(Debug, Clone, PartialEq)]
enum Did {
    Move([f64; 3]),
    Focus,
    Snap([f64; 3]),
    Add(String),
}

/// A move to `x`, `y`, `z`.
fn to(x: f64, y: f64, z: f64) -> Did {
    Did::Move([x, y, z])
}

/// A frame taken at `x`, `y`, `z`.
fn snap(x: f64, y: f64, z: f64) -> Did {
    Did::Snap([x, y, z])
}

/// A frame added, named `name`.
fn add(name: &str) -> Did {
    Did::Add(name.to_owned())
}

/// A pretend instrument: a 10× field, the stage at [`START`] within the default travel, and an
/// autofocus that finds each of `focuses` in turn.
#[derive(Default)]
struct Pretend {
    did: Vec<Did>,
    /// Where the stage is, µm, to a nanometre.
    at: [f64; 3],
    /// What each autofocus finds: a z, or nothing.
    focuses: Vec<Option<f64>>,
    /// The dataset asked for.
    dataset: Option<NewDataset>,
    /// Each frame's settle.
    settles: Vec<Option<f64>>,
    /// How much was done, as each progress said.
    progress: Vec<f64>,
    /// The frames lent, and not yet released.
    out: Vec<u64>,
    taken: u64,
    added: u64,
    finished: bool,
    /// How many calls, and the one at which the run is cancelled.
    asked: usize,
    cancel_at: Option<usize>,
    cancel: AtomicBool,
    /// What it had done when it was cancelled.
    did_by_cancel: Option<usize>,
}

impl Pretend {
    fn new(focuses: &[Option<f64>]) -> Self {
        Self {
            at: START,
            focuses: focuses.iter().rev().copied().collect(),
            ..Self::default()
        }
    }

    /// Runs `workflow` on it with `params`.
    fn run(&mut self, workflow: &str, params: Json) -> Result<Json> {
        let cancel = std::mem::take(&mut self.cancel);
        let run = Run {
            instrument: &mut Cancelling(self, &cancel),
            cancelled: &|| cancel.load(Ordering::Relaxed),
            overdue: &|| {},
            grace: GRACE,
        };
        loaded().run_workflow(workflow, &params, run)
    }

    /// The moves it made, the autofocuses, and the frames taken and added.
    fn did(&self) -> &[Did] {
        &self.did
    }

    /// The plan it was given.
    fn plan(&self) -> &Json {
        self.dataset.as_ref().unwrap().plan.as_ref().unwrap()
    }
}

/// To a nanometre, so that a sum is compared as it is meant.
fn nm(v: f64) -> f64 {
    (v * 1e3).round() / 1e3
}

impl Instrument for &mut Pretend {
    fn ask(&mut self, request: Request) -> Result<Answer> {
        self.asked += 1;
        if self.cancel_at.is_some_and(|n| self.asked >= n) {
            self.cancel.store(true, Ordering::Relaxed);
        }
        match request {
            Request::State => Answer::of(&State {
                position: Position {
                    x: self.at[0],
                    y: self.at[1],
                    z: self.at[2],
                },
                objective: None,
                lights: Vec::new(),
                camera: Camera::default(),
                field: [1_310.0, 870.0],
                geometry: Geometry {
                    pixel_size_um: 0.65,
                    width: 2_016,
                    height: 1_338,
                    angle_deg: 0.0,
                    camera_to_stage: [[0.65, 0.0], [0.0, 0.65]],
                    calibration: None,
                },
                travel: Travel {
                    x: [0.0, 100_000.0],
                    y: [0.0, 75_000.0],
                    z: [0.0, 10_000.0],
                },
                depth_of_field_um: Some(7.87),
            }),
            Request::Move { to } => {
                self.at = [nm(to.x), nm(to.y), nm(to.z)];
                self.did.push(Did::Move(self.at));
                Answer::of(&to)
            }
            Request::Autofocus(_) => {
                self.did.push(Did::Focus);
                let found = self.focuses.pop().expect("an autofocus the test gave");
                self.at[2] = found.unwrap_or(LOST);
                Answer::of(&Focused {
                    z: found,
                    why: found.is_none().then(|| "too dark".to_owned()),
                    sharpness: None,
                })
            }
            Request::Snap(how) => {
                self.did.push(Did::Snap(self.at));
                self.settles.push(how.settle_ms);
                self.taken += 1;
                self.out.push(self.taken);
                let mut answer = Answer::of(&Snapped {
                    frame: self.taken,
                    ..Snapped::default()
                })?;
                answer.frame = Some(Data::Raw {
                    width: 4,
                    height: 2,
                    bayer: 0,
                    bits: 12,
                    sites: vec![0; 8],
                });
                Ok(answer)
            }
            Request::Release { frame } => {
                self.out.retain(|n| *n != frame);
                Answer::of(&())
            }
            Request::Dataset(new) => {
                self.dataset = Some(new);
                Answer::of(&())
            }
            Request::Add { frame, name } => {
                assert!(self.out.contains(&frame), "frame {frame} is lent");
                self.did.push(Did::Add(name.unwrap_or_default()));
                self.added += 1;
                Answer::of(&self.added)
            }
            Request::Progress { done, .. } => {
                self.progress.push(done);
                Answer::of(&())
            }
            Request::Finish => {
                self.finished = true;
                Answer::of(&Made {
                    id: "d1".into(),
                    frames: self.added,
                })
            }
            other => Err(Error::internal(format!("a scan doesn't ask {other:?}"))),
        }
    }
}

/// A pretend instrument whose cancel is the run's.
struct Cancelling<'a>(&'a mut Pretend, &'a AtomicBool);

impl Instrument for Cancelling<'_> {
    fn ask(&mut self, request: Request) -> Result<Answer> {
        let answer = (&mut *self.0).ask(request);
        if self.0.cancel.load(Ordering::Relaxed) && !self.1.swap(true, Ordering::Relaxed) {
            self.0.did_by_cancel = Some(self.0.did.len());
        }
        answer
    }
}

/// A raster from (5,000, 4,000) µm of 3 × 2 tiles of a 10× field at 10 % overlap, exactly: its
/// tiles' middles are 5,655, 6,834 and 8,013 across, and 4,435 and 5,218 up.
fn raster(more: Json) -> Json {
    let mut params = json!({
        "project": "p", "name": "raster",
        "x0": 5_000.0, "y0": 4_000.0, "x1": 5_000.0 + 1_310.0 + 2.0 * 1_179.0, "y1": 4_000.0 + 870.0 + 783.0,
        "overlap": 0.1,
    });
    for (k, v) in more.as_object().unwrap() {
        params[k] = v.clone();
    }
    params
}

#[test]
fn a_raster_takes_each_row_along_x_from_its_start_come_to_from_below() {
    let mut pretend = Pretend::new(&[Some(150.0)]);
    let result = pretend
        .run("scans.raster", raster(json!({ "settle_ms": 80.0 })))
        .unwrap();
    let ([a, b, c], [r1, r2]) = ([5_655.0, 6_834.0, 8_013.0], [4_435.0, 5_218.0]);
    assert_eq!(
        pretend.did(),
        [
            // The first row's start, come to from 20 µm below, and focused there.
            to(a - 20.0, r1 - 20.0, 100.0),
            to(a, r1, 100.0),
            Did::Focus,
            snap(a, r1, 150.0),
            add("r1c1"),
            // Along it, at the focus.
            to(b, r1, 150.0),
            snap(b, r1, 150.0),
            add("r1c2"),
            to(c, r1, 150.0),
            snap(c, r1, 150.0),
            add("r1c3"),
            // Back to the next row's start, come to from below as the first was.
            to(a - 20.0, r2 - 20.0, 150.0),
            to(a, r2, 150.0),
            snap(a, r2, 150.0),
            add("r2c1"),
            to(b, r2, 150.0),
            snap(b, r2, 150.0),
            add("r2c2"),
            to(c, r2, 150.0),
            snap(c, r2, 150.0),
            add("r2c3"),
        ]
    );
    assert_eq!(pretend.settles, [Some(80.0); 6]);
    // Each tile's start told, then the end.
    let sixths: Vec<f64> = (0..=6).map(|k| f64::from(k) / 6.0).collect();
    assert_eq!(pretend.progress, sixths);
    assert!(
        pretend.finished && pretend.out.is_empty(),
        "every frame let go"
    );
    let new = pretend.dataset.as_ref().unwrap();
    assert_eq!(
        (new.project.as_str(), new.name.as_str(), new.frames),
        ("p", "raster", 6)
    );
    let plan = pretend.plan();
    assert_eq!(plan["kind"], "raster");
    assert_eq!(plan["grid"], json!([3, 2]));
    assert_eq!(plan["first"], json!([a, r1]));
    assert_eq!(plan["z"], 100.0);
    assert_eq!(plan["autofocus"], json!({ "at": "first" }));
    assert_eq!(plan["approach_um"], 20.0);
    assert_eq!(plan["corners"][1][0], 8_668.0);
    assert_eq!(
        (&result["dataset"], &result["frames"], &result["grid"]),
        (&json!("d1"), &json!(6), &json!([3, 2]))
    );
    assert_eq!(
        (&result["focused"], &result["unfocused"]),
        (&json!(1), &json!([]))
    );
}

/// The frames a run took: where, and each one's name.
fn taken(did: &[Did]) -> Vec<([f64; 3], String)> {
    let snaps = did.iter().filter_map(|d| match d {
        Did::Snap(at) => Some(*at),
        _ => None,
    });
    let names = did.iter().filter_map(|d| match d {
        Did::Add(name) => Some(name.clone()),
        _ => None,
    });
    snaps.zip(names).collect()
}

#[test]
fn a_raster_focused_every_so_many_tiles_keeps_each_focus_and_one_not_found_keeps_the_last() {
    // Tiles 1, 3 and 5 are focused: the second finds nothing, so tiles 3 and 4 are at the first's.
    let mut pretend = Pretend::new(&[Some(150.0), None, Some(170.0)]);
    let params = raster(
        json!({ "autofocus": { "at": "every", "tiles": 2 }, "z": 120.0, "approach_um": 0.0 }),
    );
    let result = pretend.run("scans.raster", params).unwrap();
    let zs: Vec<f64> = taken(pretend.did()).iter().map(|(at, _)| at[2]).collect();
    assert_eq!(zs, [150.0, 150.0, 150.0, 150.0, 170.0, 170.0]);
    // Where the focus wasn't found, the stage is put back before its frame.
    let third = pretend
        .did()
        .iter()
        .position(|d| *d == add("r1c2"))
        .unwrap()
        + 1;
    assert_eq!(
        pretend.did()[third..third + 5],
        [
            to(8_013.0, 4_435.0, 150.0),
            Did::Focus,
            to(8_013.0, 4_435.0, 150.0),
            snap(8_013.0, 4_435.0, 150.0),
            add("r1c3")
        ]
    );
    // Without an approach, a row's start is moved to straight, and once.
    let starts = pretend
        .did()
        .iter()
        .filter(|d| matches!(d, Did::Move([x, ..]) if *x < 5_655.0))
        .count();
    assert_eq!(starts, 0);
    let fourth = pretend
        .did()
        .iter()
        .position(|d| *d == add("r1c3"))
        .unwrap()
        + 1;
    assert_eq!(
        pretend.did()[fourth..fourth + 3],
        [
            to(5_655.0, 5_218.0, 150.0),
            snap(5_655.0, 5_218.0, 150.0),
            add("r2c1")
        ]
    );
    let unfocused = json!([{ "at": "tile r1c3", "why": "too dark" }]);
    assert_eq!(
        (&result["focused"], &result["unfocused"]),
        (&json!(2), &unfocused)
    );
    assert_eq!(pretend.plan()["z"], 120.0);
    // Never focused, every tile is at the raster's z.
    let mut pretend = Pretend::new(&[]);
    pretend
        .run(
            "scans.raster",
            raster(json!({ "autofocus": { "at": "never" } })),
        )
        .unwrap();
    assert!(!pretend.did().contains(&Did::Focus));
    assert!(taken(pretend.did()).iter().all(|(at, _)| at[2] == 100.0));
}

/// Places A and C without their z, and B with it.
fn places(autofocus: bool) -> Json {
    json!({
        "project": "p", "name": "places", "autofocus": autofocus,
        "places": [
            { "name": "A", "x": 1_000.0, "y": 2_000.0 },
            { "name": "B", "x": 500.0, "y": 3_000.0, "z": 300.0 },
            { "name": "C", "x": 40_000.0, "y": 30_000.0 },
        ],
    })
}

#[test]
fn each_place_is_come_to_from_below_focused_if_asked_and_its_frame_named_for_it() {
    let mut pretend = Pretend::new(&[Some(150.0), Some(310.0), Some(160.0)]);
    let result = pretend.run("scans.positions", places(true)).unwrap();
    assert_eq!(
        pretend.did(),
        [
            // A at the start's z, B at its own, and C at the last focus.
            to(980.0, 1_980.0, 100.0),
            to(1_000.0, 2_000.0, 100.0),
            Did::Focus,
            snap(1_000.0, 2_000.0, 150.0),
            add("A"),
            to(480.0, 2_980.0, 300.0),
            to(500.0, 3_000.0, 300.0),
            Did::Focus,
            snap(500.0, 3_000.0, 310.0),
            add("B"),
            to(39_980.0, 29_980.0, 310.0),
            to(40_000.0, 30_000.0, 310.0),
            Did::Focus,
            snap(40_000.0, 30_000.0, 160.0),
            add("C"),
        ]
    );
    assert!(pretend.finished && pretend.out.is_empty());
    let thirds: Vec<f64> = (0..=3).map(|k| f64::from(k) / 3.0).collect();
    assert_eq!(pretend.progress, thirds);
    let plan = pretend.plan();
    assert_eq!(plan["kind"], "positions");
    assert_eq!(plan["places"], places(true)["places"]);
    assert_eq!(
        (&plan["autofocus"], &plan["start_z"]),
        (&json!(true), &json!(100.0))
    );
    assert_eq!(
        (&result["frames"], &result["focused"]),
        (&json!(3), &json!(3))
    );
    // Unfocused, each place without its z is at the start's.
    let mut pretend = Pretend::new(&[]);
    pretend.run("scans.positions", places(false)).unwrap();
    let zs: Vec<_> = taken(pretend.did())
        .iter()
        .map(|(at, name)| (name.clone(), at[2]))
        .collect();
    assert_eq!(
        zs,
        [
            ("A".into(), 100.0),
            ("B".into(), 300.0),
            ("C".to_owned(), 100.0)
        ]
    );
}

#[test]
fn whats_beyond_the_stages_travel_is_refused_before_the_first_move() {
    let beyond = |workflow: &str, params: Json| {
        let mut pretend = Pretend::new(&[]);
        let why = pretend.run(workflow, params).unwrap_err();
        assert_eq!(pretend.asked, 1, "only its state asked");
        assert!(pretend.dataset.is_none());
        why.message().to_owned()
    };
    let at = |y0: f64| raster(json!({ "y0": y0, "y1": y0 + 1_653.0 }));
    // The last row's tiles are past y's travel; then the first row's approach is below it.
    assert_eq!(
        beyond("scans.raster", at(74_000.0)),
        "`scans.raster` failed: tile r2c1: y 75218 µm is beyond the stage's travel, 0 to 75000 µm"
    );
    assert_eq!(
        beyond("scans.raster", at(-420.0)),
        "`scans.raster` failed: tile r1c1, come to from 20 µm below: y -5 µm is beyond the stage's travel, 0 to 75000 µm"
    );
    let far = beyond("scans.raster", raster(json!({ "x1": 1e9 })));
    assert!(far.ends_with("a raster takes 10000 at most"), "{far}");
    let mut list = places(false);
    list["places"][2]["x"] = json!(200_000.0);
    assert_eq!(
        beyond("scans.positions", list.clone()),
        "`scans.positions` failed: place \"C\": x 200000 µm is beyond the stage's travel, 0 to 100000 µm"
    );
    list["places"][2]["x"] = json!(10.0);
    assert_eq!(
        beyond("scans.positions", list.clone()),
        "`scans.positions` failed: place \"C\", come to from 20 µm below: x -10 µm is beyond the stage's travel, 0 to 100000 µm"
    );
    list["places"][2]["z"] = json!(12_000.0);
    list["places"][2]["x"] = json!(1_000.0);
    assert!(
        beyond("scans.positions", list)
            .ends_with("z 12000 µm is beyond the stage's travel, 0 to 10000 µm")
    );
}

#[test]
fn a_list_not_fit_to_take_is_refused_before_the_run() {
    for (list, why) in [
        (json!([]), "its places are from 1 to 1000, not 0"),
        (
            json!([{ "name": "A", "x": 1, "y": 1 }, { "name": "A", "x": 2, "y": 2 }]),
            "two places are named \"A\"",
        ),
    ] {
        let mut params = places(false);
        params["places"] = list;
        let checked = loaded()
            .check_workflow("scans.positions", &params)
            .unwrap_err();
        assert!(checked.to_string().ends_with(why), "{checked}");
        let mut pretend = Pretend::new(&[]);
        assert!(pretend.run("scans.positions", params).is_err());
        assert_eq!(pretend.asked, 0, "the instrument isn't asked");
    }
}

#[test]
fn a_cancel_ends_a_scan_at_its_next_call_its_frames_let_go() {
    for (workflow, params) in [
        (
            "scans.raster",
            raster(json!({ "autofocus": { "at": "never" } })),
        ),
        ("scans.positions", places(false)),
    ] {
        let mut pretend = Pretend {
            cancel_at: Some(8),
            ..Pretend::new(&[])
        };
        let why = pretend.run(workflow, params).unwrap_err();
        assert_eq!(why.kind(), ErrorKind::Cancelled, "{workflow}");
        // A frame taken and added, and let go: nothing moves after.
        assert_eq!(pretend.did_by_cancel, Some(4), "{workflow}");
        assert_eq!(pretend.did().len(), 4, "{workflow}: nothing done after");
        assert!(!pretend.finished && pretend.out.is_empty(), "{workflow}");
    }
}
