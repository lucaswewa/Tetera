//! The workflow `zstack.tiled` (P3.05b), from `ext-zstack`'s library, on a pretend instrument
//! whose section is tilted: where it focuses and how, where it takes each stack's planes, the
//! names and the plan it gives its dataset, a focus it can't find, what it refuses before its
//! first move, and a cancel.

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
    let path = workspace().join("extensions/rust/ext-zstack/manifest.toml");
    let manifest = Manifest::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
    load_library(&library("ext-zstack"), &manifest, Err("none".into()), None).unwrap()
}

/// Where the stage starts, µm.
const START: [f64; 3] = [5_000.0, 4_000.0, 100.0];

/// The depth of field, µm, as the pretend's state says: 10×'s.
const DEPTH: f64 = 7.87;

/// The section's lower face in focus at (`x`, `y`), µm: tilted 3 µm a mm in x and 2 in y, in
/// focus at the start's z at the start.
fn tilted(at: [f64; 2]) -> f64 {
    START[2] + 0.003 * (at[0] - START[0]) + 0.002 * (at[1] - START[1])
}

/// What a workflow did, in order: a move, an autofocus as it was asked, a frame taken where
/// the stage was, and a frame added with its name.
#[derive(Debug, Clone, PartialEq)]
enum Did {
    Move([f64; 3]),
    Focus(FocusOptions),
    Snap([f64; 3]),
    Add(String),
}

/// A pretend instrument: a 10× field, the stage at [`START`], and an autofocus that finds
/// `focus` where the stage is, if it finds one there.
struct Pretend {
    did: Vec<Did>,
    at: [f64; 3],
    focus: Box<dyn Fn([f64; 2]) -> Option<f64>>,
    /// Whether a short search, over a range of its own, finds the curve too flat to call.
    flat_when_short: bool,
    objective: bool,
    dataset: Option<NewDataset>,
    /// How much was done, as each progress said.
    progress: Vec<f64>,
    out: Vec<u64>,
    taken: u64,
    added: u64,
    finished: bool,
    asked: usize,
    cancel_at: Option<usize>,
    cancel: AtomicBool,
}

impl Pretend {
    fn new(focus: impl Fn([f64; 2]) -> Option<f64> + 'static) -> Self {
        Self {
            did: Vec::new(),
            at: START,
            focus: Box::new(focus),
            flat_when_short: false,
            objective: true,
            dataset: None,
            progress: Vec::new(),
            out: Vec::new(),
            taken: 0,
            added: 0,
            finished: false,
            asked: 0,
            cancel_at: None,
            cancel: AtomicBool::new(false),
        }
    }

    fn run(&mut self, params: Json) -> Result<Json> {
        let cancel = std::mem::take(&mut self.cancel);
        let run = Run {
            instrument: &mut Cancelling(self, &cancel),
            cancelled: &|| cancel.load(Ordering::Relaxed),
            overdue: &|| {},
            grace: GRACE,
        };
        loaded().run_workflow("zstack.tiled", &params, run)
    }

    /// The autofocuses, as they were asked.
    fn focuses(&self) -> Vec<FocusOptions> {
        self.did
            .iter()
            .filter_map(|d| match d {
                Did::Focus(o) => Some(*o),
                _ => None,
            })
            .collect()
    }

    /// Each frame taken, where, and the name it was added under.
    fn frames(&self) -> Vec<([f64; 3], String)> {
        let snaps = self.did.iter().filter_map(|d| match d {
            Did::Snap(at) => Some(*at),
            _ => None,
        });
        let names = self.did.iter().filter_map(|d| match d {
            Did::Add(name) => Some(name.clone()),
            _ => None,
        });
        snaps.zip(names).collect()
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
                depth_of_field_um: self.objective.then_some(DEPTH),
            }),
            Request::Move { to } => {
                self.at = [nm(to.x), nm(to.y), nm(to.z)];
                self.did.push(Did::Move(self.at));
                Answer::of(&to)
            }
            Request::Autofocus(options) => {
                self.did.push(Did::Focus(options));
                let flat = self.flat_when_short && options.range.is_some();
                let found = (self.focus)([self.at[0], self.at[1]])
                    .filter(|_| !flat)
                    .map(nm);
                if let Some(z) = found {
                    self.at[2] = z;
                }
                Answer::of(&Focused {
                    z: found,
                    why: found
                        .is_none()
                        .then(|| if flat { "too flat" } else { "too dark" }.to_owned()),
                    sharpness: found.map(|_| 0.4),
                })
            }
            Request::Snap(_) => {
                self.did.push(Did::Snap(self.at));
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
            other => Err(Error::internal(format!("a stack doesn't ask {other:?}"))),
        }
    }
}

/// A pretend instrument whose cancel is the run's.
struct Cancelling<'a>(&'a mut Pretend, &'a AtomicBool);

impl Instrument for Cancelling<'_> {
    fn ask(&mut self, request: Request) -> Result<Answer> {
        let answer = (&mut *self.0).ask(request);
        if self.0.cancel.load(Ordering::Relaxed) {
            self.1.store(true, Ordering::Relaxed);
        }
        answer
    }
}

/// 4 × 4 stacks from the start, the default 11 planes half the depth of field apart.
fn stacks(more: Json) -> Json {
    let mut params = json!({
        "project": "p", "name": "stacks", "x": START[0], "y": START[1], "tiles": [4, 4],
    });
    for (k, v) in more.as_object().unwrap() {
        params[k] = v.clone();
    }
    params
}

#[test]
fn each_tiles_stack_is_about_its_focus_tracked_with_fewer_autofocus_runs_than_tiles() {
    let mut pretend = Pretend::new(|at| Some(tilted(at)));
    let result = pretend.run(stacks(json!({}))).unwrap();
    // The tiles 1,179 and 783 µm apart: 10 % of the field shared.
    let (dx, dy) = (1_310.0 * 0.9, 870.0 * 0.9);
    // Checked at every tile until three foci are found, the second and third each missing
    // its prediction, the nearest's, by the tilt's 3.5 µm; so the fourth too, which its line
    // predicts. Then at the rows' starts, every fourth.
    let checked: Vec<bool> = result["foci"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["checked"].as_bool().unwrap())
        .collect();
    let due = [0, 1, 2, 3, 4, 8, 12];
    assert_eq!(
        checked,
        (0..16).map(|i| due.contains(&i)).collect::<Vec<_>>()
    );
    assert_eq!(result["autofocus_runs"], 7);
    // The first, the stock search about the start's z; the second and third, the stock search
    // about the nearest's focus, which doesn't follow the tilt; the rest, 2 depths of field
    // either side of a line's or a plane's prediction.
    let asked = pretend.focuses();
    assert_eq!(
        asked[0],
        FocusOptions {
            around: Some(START[2]),
            ..FocusOptions::default()
        }
    );
    for (o, f) in asked[1..].iter().zip(due[1..].iter()) {
        let predicted = result["foci"][*f]["predicted"].as_f64().unwrap();
        let range = (*f >= 3).then_some(2.0);
        assert_eq!((o.around, o.range), (Some(predicted), range), "tile {f}");
    }
    // Every stack about its tile's true focus: found where checked, and on the plane through
    // those found elsewhere, exact on a tilted section.
    let step = DEPTH / 2.0;
    let frames = pretend.frames();
    assert_eq!(frames.len(), 16 * 11);
    for (t, chunk) in frames.chunks(11).enumerate() {
        let (row, col) = (t / 4, t % 4);
        let at = [START[0] + col as f64 * dx, START[1] + row as f64 * dy];
        let truth = tilted(at);
        for (k, (place, name)) in chunk.iter().enumerate() {
            let z = truth + (k as f64 - 5.0) * step;
            assert!((place[0] - at[0]).abs() < 1e-3 && (place[1] - at[1]).abs() < 1e-3);
            assert!(
                (place[2] - z).abs() < 2e-3,
                "tile {t} plane {k}: {place:?} {z}"
            );
            let wanted = format!("r{}c{} z{:02}", row + 1, col + 1, k + 1);
            assert_eq!(*name, wanted);
        }
        let focus = result["foci"][t]["focus"].as_f64().unwrap();
        assert!((focus - truth).abs() < 2e-3, "tile {t}: {focus} {truth}");
    }
    // Each stack come to from below its lowest plane, each plane from the one below.
    let first_stack: Vec<&Did> = pretend
        .did
        .iter()
        .skip_while(|d| !matches!(d, Did::Focus(_)))
        .skip(1)
        .take(4)
        .collect();
    let lowest = START[2] - 5.0 * step;
    assert_eq!(
        first_stack,
        [
            &Did::Move([START[0], START[1], nm(lowest - 10.0)]),
            &Did::Move([START[0], START[1], nm(lowest)]),
            &Did::Snap([START[0], START[1], nm(lowest)]),
            &Did::Add("r1c1 z01".into()),
        ]
    );
    // Each row's start come to from 20 µm below, in x and y, and no other tile.
    let rows: Vec<f64> = (0..4).map(|r| START[1] + f64::from(r) * dy).collect();
    let below = pretend
        .did
        .iter()
        .filter(|d| matches!(d, Did::Move(p) if rows.iter().all(|y| (p[1] - y).abs() > 1e-3)))
        .count();
    assert_eq!(below, 4);
    assert_eq!(
        pretend.did[0],
        Did::Move([START[0] - 20.0, START[1] - 20.0, START[2]])
    );
    // The dataset: its frames, and its plan, with the step.
    let new = pretend.dataset.as_ref().unwrap();
    assert_eq!(new.frames, 176);
    let plan = new.plan.as_ref().unwrap();
    assert_eq!(plan["kind"], "tiled_stack");
    assert_eq!(plan["planes"], 11);
    assert_eq!(plan["z_step_um"], json!(step));
    assert_eq!(plan["tiles"], json!([4, 4]));
    assert_eq!(result["frames"], 176);
    // Progress at each tile's start, then at its end.
    let progress: Vec<f64> = (0..16).map(|i| f64::from(i) / 16.0).chain([1.0]).collect();
    assert_eq!(pretend.progress, progress);
    assert!(pretend.finished && pretend.out.is_empty());
}

#[test]
fn a_tile_without_a_focus_takes_its_stack_about_its_guess_and_the_next_searches_again() {
    // Nothing to focus on at the first tile: bare glass.
    let mut pretend = Pretend::new(|at| (at[0] > START[0] + 1.0).then(|| tilted(at)));
    let result = pretend
        .run(stacks(
            json!({ "tiles": [3, 1], "planes": 3, "step_um": 2.0 }),
        ))
        .unwrap();
    assert_eq!(
        result["unfocused"],
        json!([{ "tile": "r1c1", "why": "too dark" }])
    );
    let frames = pretend.frames();
    let zs: Vec<f64> = frames[..3].iter().map(|f| f.0[2]).collect();
    assert_eq!(zs, [98.0, 100.0, 102.0], "about the start's z");
    // The second still has no focus to go by, and the third only one: the stock search again.
    let asked = pretend.focuses();
    assert_eq!(asked.len(), 3);
    assert_eq!(asked[1].around, Some(START[2]));
    assert!(asked.iter().all(|o| o.range.is_none()));
    let first = result["foci"][1]["focus"].as_f64().unwrap();
    assert_eq!(asked[2].around, Some(first));
    assert_eq!(result["foci"][1]["predicted"], Json::Null);
}

#[test]
fn a_check_that_misses_forces_the_next_tile_to_be_checked() {
    // A level section with a step 5 µm up beyond x 9,000 µm, the fifth tile's.
    let mut pretend = Pretend::new(|at| Some(if at[0] > 9_000.0 { 105.0 } else { 100.0 }));
    let result = pretend
        .run(stacks(
            json!({ "tiles": [8, 1], "planes": 1, "check_every": 3, "approach_um": 0.0 }),
        ))
        .unwrap();
    // The first three, to find three; the fourth by its schedule. The step is unseen at the
    // fifth and sixth; the seventh's check finds it, a miss, which forces the eighth's.
    let foci = result["foci"].as_array().unwrap();
    let checked: Vec<bool> = foci
        .iter()
        .map(|f| f["checked"].as_bool().unwrap())
        .collect();
    assert_eq!(checked, [true, true, true, true, false, false, true, true]);
    assert_eq!(result["autofocus_runs"], 6);
    let focus = |t: usize| foci[t]["focus"].as_f64().unwrap();
    assert_eq!((focus(4), focus(5)), (100.0, 100.0), "the step unseen");
    assert_eq!((focus(6), focus(7)), (105.0, 105.0), "found");
    assert_eq!(foci[6]["predicted"], 100.0);
    // Without an approach, the row's start is moved to once, and focused there.
    assert_eq!(pretend.did[0], Did::Move(START));
    assert!(
        matches!(pretend.did[1], Did::Focus(_)),
        "{:?}",
        pretend.did[1]
    );
}

#[test]
fn a_short_check_that_finds_nothing_is_followed_by_the_stock_search_about_its_prediction() {
    let mut pretend = Pretend::new(|at| Some(tilted(at)));
    pretend.flat_when_short = true;
    let result = pretend
        .run(stacks(
            json!({ "tiles": [5, 1], "planes": 1, "check_every": 1 }),
        ))
        .unwrap();
    // Three stock searches to find three; then at each tile a short one, too flat, and the
    // stock search about the same prediction, which finds the focus.
    let asked: Vec<Option<f64>> = pretend.focuses().iter().map(|o| o.range).collect();
    assert_eq!(asked, [None, None, None, Some(2.0), None, Some(2.0), None]);
    assert_eq!(result["autofocus_runs"], 7);
    assert_eq!(result["unfocused"], json!([]));
    let foci = result["foci"].as_array().unwrap();
    for (t, f) in foci.iter().enumerate() {
        assert_eq!(f["searches"], if t < 3 { 1 } else { 2 }, "tile {t}");
        let at = [START[0] + t as f64 * 1_179.0, START[1]];
        let focus = f["focus"].as_f64().unwrap();
        assert!((focus - tilted(at)).abs() < 2e-3, "tile {t}: {focus}");
    }
    let around: Vec<Option<f64>> = pretend.focuses().iter().map(|o| o.around).collect();
    assert_eq!(around[3], around[4], "both about the prediction");
    assert_eq!(around[3], foci[3]["predicted"].as_f64());
}

#[test]
fn whats_beyond_the_stages_travel_or_without_an_objective_is_refused_before_the_first_move() {
    let refused = |pretend: &mut Pretend, params: Json| {
        let why = pretend.run(params).unwrap_err();
        assert_eq!(pretend.asked, 1, "only its state asked");
        assert!(pretend.dataset.is_none());
        why.message().to_owned()
    };
    let mut pretend = Pretend::new(|at| Some(tilted(at)));
    assert_eq!(
        refused(&mut pretend, stacks(json!({ "y": 73_000.0 }))),
        "`zstack.tiled` failed: tile r4c1: y 75349 µm is beyond the stage's travel, 0 to 75000 µm"
    );
    let mut pretend = Pretend::new(|at| Some(tilted(at)));
    assert_eq!(
        refused(&mut pretend, stacks(json!({ "x": 10.0 }))),
        "`zstack.tiled` failed: tile r1c1: come to from 20 µm below: x -10 µm is beyond the stage's travel, 0 to 100000 µm"
    );
    let mut pretend = Pretend::new(|at| Some(tilted(at)));
    pretend.objective = false;
    let why = refused(&mut pretend, stacks(json!({})));
    assert!(
        why.ends_with("needs an objective fitted, to know its depth of field"),
        "{why}"
    );
}

#[test]
fn a_cancel_ends_a_stack_at_its_next_call_its_frames_let_go() {
    let mut pretend = Pretend::new(|at| Some(tilted(at)));
    pretend.cancel_at = Some(12);
    let why = pretend.run(stacks(json!({}))).unwrap_err();
    assert_eq!(why.kind(), ErrorKind::Cancelled);
    assert!(!pretend.finished && pretend.out.is_empty());
    assert!(pretend.frames().len() < 11, "within the first stack");
}
