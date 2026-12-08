//! Workflows: their parameters checked, each of the instrument's calls across the boundary,
//! frames lent and freed, the permission, cancelling, and what goes wrong.

use super::Scratch;
use super::libraries::{library, workspace};
use super::python_workflows::name;
use crate::host::{Call, HOST};
use crate::loader::{Loaded, load_library};
use crate::workflows::{Answer, GRACE, Instrument, Run, Work};
use crate::{Data, Extensions, Manifest, Outcome, Writer};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;
use tetera_core::{Error, ErrorKind, Result};
use tetera_ext_sdk::abi::{Kind, Status, Str, Value};
use tetera_ext_sdk::instrument::*;

const ID: &str = "fixture.does";

/// A manifest for the fixture, its permissions as given.
/// The nominal geometry of frames of `width` × `height` pixels, each `pixel_um`.
fn geometry(pixel_um: f64, width: u32, height: u32) -> Geometry {
    Geometry {
        pixel_size_um: pixel_um,
        width,
        height,
        angle_deg: 0.0,
        camera_to_stage: [[pixel_um, 0.0], [0.0, pixel_um]],
        calibration: None,
    }
}

fn manifest(permissions: &str) -> String {
    std::fs::read_to_string(workspace().join("extensions/samples/rust/ext-hello/manifest.toml"))
        .unwrap()
        .replace("org.tetera.samples.hello", "org.example.workflow")
        .replace(
            "nodes = [\"hello.greet\"]",
            "workflows = [\"fixture.does\"]",
        )
        .replace("libext_hello", "libext_fixture_workflow")
        .replace("[provides]", &format!("{permissions}\n[provides]"))
}

const NAMED: &str = "permissions = [\"instrument\"]";

fn loaded(permissions: &str) -> Loaded {
    let manifest = Manifest::parse(&manifest(permissions)).unwrap();
    let path = library("ext-fixture-workflow");
    load_library(&path, &manifest, Err("none".into()), None).unwrap()
}

/// A pretend instrument: what it was asked, the frames that aren't released, and a cancel it
/// sets once it was asked so often.
#[derive(Default)]
pub(super) struct Pretend {
    pub(super) asked: Vec<Request>,
    taken: u64,
    pub(super) out: Vec<u64>,
    pub(super) most_out: usize,
    cancel_at: Option<usize>,
    /// What says that a frame is taken, with none.
    frameless: bool,
    pub(super) cancel: AtomicBool,
}

impl Pretend {
    pub(super) fn cancelling(at: usize) -> Self {
        Self {
            cancel_at: Some(at),
            ..Self::default()
        }
    }

    fn frame(&self) -> Data {
        Data::Raw {
            width: 4,
            height: 2,
            bayer: 0,
            bits: 12,
            sites: vec![self.taken as u16; 8],
        }
    }
}

impl Instrument for &mut Pretend {
    fn ask(&mut self, request: Request) -> Result<Answer> {
        self.asked.push(request.clone());
        // A workflow that a cancel doesn't reach would go on for good: its test fails instead.
        if self.asked.len() > 1_000 {
            return Err(Error::internal("asked far too often"));
        }
        if self.cancel_at.is_some_and(|n| self.asked.len() >= n) {
            self.cancel.store(true, Ordering::Relaxed);
        }
        let at = Position {
            x: 1.0,
            y: 2.0,
            z: 3.0,
        };
        match request {
            Request::State => Answer::of(&State {
                position: at,
                objective: Some(Objective {
                    name: "10x".into(),
                    magnification: 10.0,
                    numerical_aperture: 0.28,
                }),
                lights: vec![Light {
                    channel: "white".into(),
                    ..Light::default()
                }],
                camera: Camera::default(),
                field: [1310.0, 870.0],
                // As calibration 3 measured it.
                geometry: Geometry {
                    angle_deg: 0.6,
                    camera_to_stage: [[0.65, -0.0068], [0.0068, 0.65]],
                    calibration: Some(3),
                    ..geometry(0.65, 2016, 1344)
                },
                travel: Travel {
                    x: [0.0, 100_000.0],
                    y: [0.0, 75_000.0],
                    z: [0.0, 10_000.0],
                },
                depth_of_field_um: Some(7.87),
            }),
            Request::Move { to } => Answer::of(&to),
            Request::Light(light) => Answer::of(&light),
            Request::Camera(camera) => Answer::of(&camera),
            Request::Snap(how) if how.recipe.as_deref() == Some("missing") => {
                Err(Error::not_found("there is no recipe `missing`"))
            }
            Request::Snap(how) => {
                self.taken += 1;
                let number = self.taken;
                self.out.push(number);
                self.most_out = self.most_out.max(self.out.len());
                let mut answer = Answer::of(&Snapped {
                    frame: number,
                    position: at,
                    numbers: [("mean".to_owned(), 2.5)].into(),
                })?;
                answer.frame = match how.recipe {
                    _ if self.frameless => None,
                    None => Some(self.frame()),
                    Some(_) => Some(Data::U16 {
                        width: 1,
                        height: 1,
                        channels: 1,
                        samples: vec![60_000],
                    }),
                };
                Ok(answer)
            }
            Request::Release { frame } => {
                let had = self.out.len();
                self.out.retain(|n| *n != frame);
                assert_eq!(self.out.len() + 1, had, "frame {frame} released twice");
                Answer::of(&())
            }
            Request::Autofocus(_) => Answer::of(&Focused {
                z: Some(7.5),
                why: None,
                sharpness: Some(0.4),
            }),
            Request::Dataset(_) | Request::Progress { .. } => Answer::of(&()),
            Request::Add { .. } => Answer::of(&1),
            Request::Finish => Answer::of(&Made {
                id: "d1".into(),
                frames: 1,
            }),
            // A saved dataset, `d1`, of three frames.
            Request::DatasetInfo { dataset } if dataset == "d1" => Answer::of(&DatasetAbout {
                id: dataset,
                name: "scan".into(),
                frames: 3,
                width: 4,
                height: 2,
                bayer: Some("RGGB".into()),
                bits: 12,
                pixel_size_um: 0.5,
                objective: None,
                geometry: geometry(0.5, 4, 2),
                plan: Some(serde_json::json!({ "kind": "raster" })),
                each: vec![
                    Place {
                        position: Some(at),
                        time_ms: 0.0,
                        name: None,
                    };
                    3
                ],
            }),
            Request::ReadFrame { dataset, index, .. } if dataset == "d1" && index < 3 => {
                self.taken += 1;
                let number = self.taken;
                self.out.push(number);
                self.most_out = self.most_out.max(self.out.len());
                let read = Read {
                    frame: number,
                    position: Some(at),
                    numbers: BTreeMap::new(),
                };
                Ok(Answer {
                    frame: Some(self.frame()),
                    ..Answer::of(&read)?
                })
            }
            Request::ReadFrame { index, .. } if index >= 3 => Err(Error::invalid_argument(
                format!("there is no frame {index} of 3"),
            )),
            Request::DatasetInfo { dataset } | Request::ReadFrame { dataset, .. } => {
                Err(Error::not_found(format!("there is no dataset {dataset}")))
            }
        }
    }
}

/// Runs the fixture on `pretend`: its result, and how often it was said to be overdue.
fn run_for(
    loaded: &Loaded,
    params: Json,
    pretend: &mut Pretend,
    grace: Duration,
) -> (Result<Json>, usize) {
    // The flag is the pretend instrument's, and is read while it is asked.
    let cancel = std::mem::take(&mut pretend.cancel);
    let overdue = AtomicUsize::new(0);
    let mut lent = Cancelling(pretend, &cancel);
    let run = Run {
        instrument: &mut lent,
        cancelled: &|| cancel.load(Ordering::Relaxed),
        overdue: &|| {
            overdue.fetch_add(1, Ordering::Relaxed);
        },
        grace,
    };
    let result = loaded.run_workflow(ID, &params, run);
    (result, overdue.into_inner())
}

/// A pretend instrument whose cancel is the run's.
pub(super) struct Cancelling<'a>(pub(super) &'a mut Pretend, pub(super) &'a AtomicBool);

impl Instrument for Cancelling<'_> {
    fn ask(&mut self, request: Request) -> Result<Answer> {
        let answer = (&mut *self.0).ask(request);
        if self.0.cancel.load(Ordering::Relaxed) {
            self.1.store(true, Ordering::Relaxed);
        }
        answer
    }
}

fn run(params: Json, pretend: &mut Pretend) -> Result<Json> {
    run_for(&loaded(NAMED), params, pretend, GRACE).0
}

#[test]
fn each_call_reaches_the_instrument_and_its_answer_the_workflow() {
    let mut pretend = Pretend::default();
    let result = run(json!({ "does": "tour", "x": 40.0 }), &mut pretend).unwrap();
    assert_eq!(
        result,
        json!({
            "state": {
                "position": { "x": 1.0, "y": 2.0, "z": 3.0 },
                "objective": { "name": "10x", "magnification": 10.0, "numerical_aperture": 0.28 },
                "lights": [{ "channel": "white", "on": false, "intensity": 0.0 }],
                "camera": {},
                "field": [1310.0, 870.0],
                "geometry": {
                    "pixel_size_um": 0.65, "width": 2016, "height": 1344, "angle_deg": 0.6,
                    "camera_to_stage": [[0.65, -0.0068], [0.0068, 0.65]], "calibration": 3,
                },
                "travel": { "x": [0.0, 100_000.0], "y": [0.0, 75_000.0], "z": [0.0, 10_000.0] },
                "depth_of_field_um": 7.87,
            },
            "moved": { "x": 40.0, "y": 2.0, "z": 3.0 },
            "light": { "channel": "white", "on": true, "intensity": 0.5 },
            "camera": { "exposure_ms": 4.0 },
            "refused": "there is no recipe `missing`",
            "added": 1,
            "sums": [8, 60_000],
            "at": { "x": 1.0, "y": 2.0, "z": 3.0 },
            "numbers": { "mean": 2.5 },
            "focused": { "z": 7.5, "why": null, "sharpness": 0.4 },
            "made": { "id": "d1", "frames": 1 },
        })
    );
    let recipe = |name: &str, settle_ms| {
        Request::Snap(Snap {
            recipe: Some(name.into()),
            settle_ms,
        })
    };
    assert_eq!(
        pretend.asked[..],
        [
            Request::State,
            Request::Progress {
                done: 0.25,
                message: "moving".into()
            },
            Request::Move {
                to: Position {
                    x: 40.0,
                    y: 2.0,
                    z: 3.0
                }
            },
            Request::Light(Light {
                channel: "white".into(),
                on: true,
                intensity: 0.5,
                colour_temperature_k: None
            }),
            Request::Camera(Camera {
                exposure_ms: Some(4.0),
                gain: None,
                binning: None
            }),
            recipe("missing", None),
            Request::Dataset(NewDataset::new("p", "d", 2)),
            Request::Snap(Snap::default()),
            recipe("view", Some(0.0)),
            Request::Add {
                frame: 1,
                name: None
            },
            Request::Autofocus(FocusOptions::default()),
            Request::Finish,
            // Dropped in reverse.
            Request::Release { frame: 2 },
            Request::Release { frame: 1 },
        ]
    );
}

#[test]
fn a_workflow_is_described_with_its_parameters_schema() {
    let loaded = loaded(NAMED);
    let [item] = &loaded.description.workflows[..] else {
        panic!("{:?}", loaded.description)
    };
    assert_eq!(item.id, ID);
    assert_eq!(item.more["summary"], "Does as its parameters say.");
    assert!(item.more["parameters"]["oneOf"].is_array());
}

#[test]
fn bad_parameters_are_refused_before_a_run_and_by_one() {
    let loaded = loaded(NAMED);
    let check = |params: Json| {
        loaded
            .check_workflow(ID, &params)
            .map_err(|e| e.to_string())
    };
    check(json!({ "does": "tour", "x": 0.0 })).unwrap();
    let why = check(json!({ "does": "tour", "x": -1.0 })).unwrap_err();
    assert!(
        why.ends_with("`fixture.does`: x is 0 or more, not -1"),
        "{why}"
    );
    let why = check(json!({ "does": "what" })).unwrap_err();
    assert!(
        why.contains("its parameters don't parse: unknown variant `what`"),
        "{why}"
    );
    let mut pretend = Pretend::default();
    let why = run(json!({ "does": "tour", "x": -1.0 }), &mut pretend).unwrap_err();
    assert!(
        why.message().contains("x is 0 or more, not -1"),
        "{}",
        why.message()
    );
    assert_eq!(pretend.asked, []);
    let why = loaded
        .check_workflow("fixture.other", &json!({}))
        .unwrap_err();
    assert_eq!(why.kind(), ErrorKind::NotFound);
}

#[test]
fn frames_are_lent_until_they_drop_and_only_so_many() {
    let mut pretend = Pretend::default();
    let result = run(
        json!({ "does": "frames", "count": 30, "kept": 3 }),
        &mut pretend,
    );
    // Frame n's samples are all n: those kept are the last three, unchanged.
    let total: u64 = (1..=30).map(|n| n * 8).sum();
    assert_eq!(
        result.unwrap(),
        json!({ "total": total, "held": [28 * 8, 29 * 8, 30 * 8] })
    );
    assert_eq!((pretend.out.len(), pretend.most_out), (0, 4));

    let mut pretend = Pretend::default();
    let why = run(
        json!({ "does": "frames", "count": 9, "kept": 9 }),
        &mut pretend,
    )
    .unwrap_err();
    assert!(
        why.message().contains("8 frames are lent already"),
        "{}",
        why.message()
    );
    assert_eq!((pretend.out.len(), pretend.most_out), (0, MAX_FRAMES));
    let eight = json!({ "does": "frames", "count": 8, "kept": 8 });
    run(eight, &mut Pretend::default()).unwrap();
}

#[test]
fn a_snap_that_gives_no_frame_fails() {
    let mut pretend = Pretend {
        frameless: true,
        ..Pretend::default()
    };
    let why = run(
        json!({ "does": "frames", "count": 1, "kept": 0 }),
        &mut pretend,
    )
    .unwrap_err();
    assert!(
        why.message().contains("the instrument took no frame"),
        "{}",
        why.message()
    );
}

#[test]
fn without_the_permission_the_instrument_isnt_lent() {
    let loaded = loaded("");
    let mut pretend = Pretend::default();
    let (result, _) = run_for(&loaded, json!({ "does": "moves" }), &mut pretend, GRACE);
    let why = result.unwrap_err();
    assert!(
        why.message()
            .contains("the manifest doesn't name the `instrument` permission"),
        "{}",
        why.message()
    );
    assert_eq!(pretend.asked, []);
    // It runs, if it needs none.
    let (result, _) = run_for(&loaded, json!({ "does": "nothing" }), &mut pretend, GRACE);
    assert_eq!(result.unwrap(), json!({ "did": "nothing" }));
}

/// `fixture.reads`, its extension given `permissions`.
fn reader(permissions: &str) -> Loaded {
    let manifest = manifest(permissions)
        .replace("org.example.workflow", "org.example.reader")
        .replace("fixture.does", "fixture.reads")
        .replace("libext_fixture_workflow", "libext_fixture_reader");
    let manifest = Manifest::parse(&manifest).unwrap();
    let path = library("ext-fixture-reader");
    load_library(&path, &manifest, Err("none".into()), None).unwrap()
}

/// Runs `fixture.reads` on `pretend`: its result.
fn reads(loaded: &Loaded, params: Json, pretend: &mut Pretend) -> Result<Json> {
    let mut lent = pretend;
    let run = Run {
        instrument: &mut lent,
        cancelled: &|| false,
        overdue: &|| {},
        grace: GRACE,
    };
    loaded.run_workflow("fixture.reads", &params, run)
}

#[test]
fn without_the_permission_a_workflow_still_reads_saved_datasets() {
    for permissions in ["", NAMED] {
        let loaded = reader(permissions);
        let mut pretend = Pretend::default();
        let params = json!({ "does": "reads", "dataset": "d1" });
        let result = reads(&loaded, params, &mut pretend).unwrap();
        assert_eq!(result["about"]["frames"], 3, "{permissions:?}");
        assert_eq!(
            result["positions"],
            json!([[1.0, 2.0, 3.0], [1.0, 2.0, 3.0], [1.0, 2.0, 3.0]])
        );
        // Each frame read is lent, then freed: its samples are its number.
        assert_eq!(result["sums"], json!([8, 16, 24]));
        assert_eq!((pretend.out.len(), pretend.most_out), (0, 1));
        let calls: Vec<&str> = pretend.asked.iter().map(name).collect();
        let each = ["read_frame", "progress", "release"];
        let wanted: Vec<&str> = std::iter::once("dataset_info")
            .chain(each.iter().copied().cycle().take(9))
            .collect();
        assert_eq!(calls, wanted, "{permissions:?}");
    }
}

#[test]
fn without_the_permission_the_microscope_is_refused_and_frames_read_are_counted() {
    let loaded = reader("");
    let mut pretend = Pretend::default();
    let mut refused = |params: Json| {
        let why = reads(&loaded, params, &mut pretend).unwrap_err();
        why.message().to_owned()
    };
    let why = refused(json!({ "does": "moves" }));
    assert!(
        why.contains("doesn't name the `instrument` permission"),
        "{why}"
    );
    let why = refused(json!({ "does": "holds", "dataset": "d1", "count": 9 }));
    assert!(why.contains("8 frames are lent already"), "{why}");
    let why = refused(json!({ "does": "frame", "dataset": "d1", "index": 3 }));
    assert!(why.contains("there is no frame 3 of 3"), "{why}");
    let why = refused(json!({ "does": "frame", "dataset": "d2", "index": 0 }));
    assert!(why.contains("there is no dataset d2"), "{why}");
    // The move never reached the instrument; eight frames read were lent at once.
    assert!(
        !pretend
            .asked
            .iter()
            .any(|r| matches!(r, Request::Move { .. }))
    );
    assert_eq!((pretend.most_out, pretend.out.len()), (8, 0));
}

#[test]
fn cancelled_its_next_call_says_so_and_it_ends() {
    let mut pretend = Pretend::cancelling(3);
    let why = run(json!({ "does": "moves" }), &mut pretend).unwrap_err();
    assert_eq!(why.kind(), ErrorKind::Cancelled);
    assert_eq!(pretend.asked.len(), 3, "no call reaches it after");
    // One that says that all is well is cancelled all the same.
    let mut pretend = Pretend::cancelling(3);
    let why = run(json!({ "does": "glosses" }), &mut pretend).unwrap_err();
    assert_eq!(why.kind(), ErrorKind::Cancelled);
}

#[test]
fn cancelled_its_frames_are_still_freed() {
    let mut pretend = Pretend::cancelling(2);
    let why = run(
        json!({ "does": "frames", "count": 5, "kept": 5 }),
        &mut pretend,
    )
    .unwrap_err();
    assert_eq!(why.kind(), ErrorKind::Cancelled);
    assert_eq!((pretend.taken, pretend.out.len()), (2, 0));
}

#[test]
fn one_that_goes_on_after_a_cancel_is_reported_once() {
    let loaded = loaded(NAMED);
    let linger = |ms: u64, grace| {
        let mut pretend = Pretend::cancelling(1);
        let params = json!({ "does": "lingers", "ms": ms });
        let (result, overdue) = run_for(&loaded, params, &mut pretend, grace);
        assert_eq!(result.unwrap_err().kind(), ErrorKind::Cancelled);
        overdue
    };
    assert_eq!(linger(1_000, Duration::from_millis(50)), 1);
    assert_eq!(linger(0, GRACE), 0);
    assert_eq!(GRACE, Duration::from_secs(10));
    // One that isn't cancelled is never overdue.
    let (result, overdue) = run_for(
        &loaded,
        json!({ "does": "nothing" }),
        &mut Pretend::default(),
        Duration::ZERO,
    );
    assert_eq!((result.is_ok(), overdue), (true, 0));
}

#[test]
fn what_goes_wrong_in_it_is_its_runs_error() {
    for (does, said) in [
        ("fails", "`fixture.does` failed: it is meant to fail"),
        (
            "panics",
            "`fixture.does` panicked: it panicked: a fixture's workflow panics",
        ),
        (
            "fibs",
            "`fixture.does` says it was cancelled, and it wasn't",
        ),
    ] {
        let why = run(json!({ "does": does }), &mut Pretend::default()).unwrap_err();
        assert_eq!((why.message(), why.kind()), (said, ErrorKind::Internal));
    }
}

#[test]
fn odd_answers_are_refused() {
    use tetera_ext_sdk::{Description, Item};
    let description = Description {
        workflows: vec![Item::new("fake.odd"), Item::new("fake.silent")],
        ..Description::default()
    };
    let fake = Loaded::fake(&super::calls::FAKE, description);
    let why = fake.check_workflow("fake.odd", &json!({})).unwrap_err();
    assert_eq!(
        why.message(),
        "`fake.odd`: its `check` answered 8, which ABI 1 doesn't give it"
    );
    for (id, said) in [
        (
            "fake.odd",
            "`fake.odd`: its `work` answered 6, which ABI 1 doesn't give it",
        ),
        ("fake.silent", "`fake.silent` ended without a result"),
    ] {
        let run = Run {
            instrument: &mut (&mut Pretend::default()),
            cancelled: &|| false,
            overdue: &|| {},
            grace: GRACE,
        };
        let why = fake.run_workflow(id, &json!({}), run).unwrap_err();
        assert_eq!(why.message(), said);
    }
}

/// What the host's `instrument` says to `request`, on `work` if there is one.
fn ask(work: Option<Work<'_>>, request: &[u8]) -> (Status, String, Value) {
    let mut call = Call::to("org.example.x");
    call.work = work;
    let request = Str {
        ptr: request.as_ptr(),
        len: request.len(),
    };
    let (mut reply, mut frame) = (Value::NONE.text, Value::NONE);
    // SAFETY: the call, the request and both places outlive the call.
    let status = unsafe { (HOST.instrument)(call.ctx(), request, &raw mut reply, &raw mut frame) };
    // SAFETY: the reply is lent until the call drops, below.
    let reply = unsafe { reply.as_str() }.unwrap().to_owned();
    (status, reply, frame)
}

#[test]
fn a_call_that_isnt_abi_1s_is_refused() {
    let never = || false;
    let mut pretend = Pretend::default();
    let mut lent = &mut pretend;
    let refused = |work: Option<Work<'_>>, request: &[u8], said: &str| {
        let (status, reply, frame) = ask(work, request);
        assert_eq!((status, frame.kind), (Status::FAILED, Kind::NONE));
        assert!(reply.contains(said), "{reply}");
    };
    refused(None, b"{}", "is lent to a workflow's run alone");
    for (request, said) in [
        (&b"\xff"[..], "a request that isn't UTF-8"),
        (b"{}", "a call the instrument doesn't have"),
        (b"{\"call\":\"fly\"}", "unknown variant `fly`"),
        (
            b"{\"call\":\"move\",\"to\":{\"x\":null,\"y\":0,\"z\":0}}",
            "invalid type: null",
        ),
        (
            b"{\"call\":\"move\",\"to\":{\"x\":0,\"y\":0,\"z\":0},\"fast\":true}",
            "unknown field `fast`",
        ),
        (b"{\"call\":\"release\",\"frame\":5}", "there is no frame 5"),
    ] {
        let work = Work::new(&mut lent, true, &never, super::artifacts::maker());
        refused(Some(work), request, said);
    }
    assert_eq!(pretend.asked, []);

    let mut call = Call::to("org.example.x");
    let mut reply = Value::NONE.text;
    let (none, text) = (std::ptr::null_mut(), Str::of("{}"));
    // SAFETY: the call and the places given outlive the calls; a missing one is refused.
    unsafe {
        assert_eq!(
            (HOST.instrument)(call.ctx(), text, &raw mut reply, none),
            Status::FAILED
        );
        let mut frame = Value::NONE;
        assert_eq!(
            (HOST.instrument)(call.ctx(), text, std::ptr::null_mut(), &raw mut frame),
            Status::FAILED
        );
        assert_eq!((HOST.result)(call.ctx(), text), Status::FAILED);
    }
    assert_eq!(
        call.why(),
        "instrument: no place for its answer; instrument: no place for its answer; a result given outside a workflow's run"
    );
}

/// Extensions in `scratch`, each the fixture under an ID of its own, with the `instrument`.
fn installed(scratch: &Scratch, ids: &[&str]) -> Extensions {
    installed_with(scratch, ids, NAMED)
}

/// Extensions in `scratch`, each the fixture under an ID of its own, with `permissions`.
fn installed_with(scratch: &Scratch, ids: &[&str], permissions: &str) -> Extensions {
    let root = scratch.0.join("extensions");
    for id in ids {
        let mut writer = Writer::new();
        let manifest = manifest(permissions).replace("org.example.workflow", id);
        let library = std::fs::read(library("ext-fixture-workflow")).unwrap();
        writer
            .file("manifest.toml", manifest.as_bytes())
            .unwrap()
            .file("lib/libext_fixture_workflow.so", &library)
            .unwrap();
        let package = std::io::Cursor::new(writer.finish().unwrap());
        Extensions::open(&root).unwrap().install(package).unwrap();
    }
    let mut extensions = Extensions::open(&root).unwrap();
    extensions.load();
    extensions.register_workflows();
    extensions
}

#[test]
fn the_workflows_loaded_are_listed_and_found() {
    let scratch = Scratch::new();
    let extensions = installed(&scratch, &["org.example.one"]);
    let [only] = extensions.workflows() else {
        panic!("{:?}", extensions.workflows())
    };
    assert_eq!(
        (only.id.as_str(), only.extension(), &only.version()[..]),
        (ID, "org.example.one", "0.1.0")
    );
    assert_eq!(only.summary, "Does as its parameters say.");
    assert!(only.parameters.is_object());
    let found = extensions.workflow(ID).unwrap();
    found.check(&json!({ "does": "nothing" })).unwrap();
    found.check(&json!({ "does": "what" })).unwrap_err();
    let mut pretend = Pretend::default();
    let run = Run {
        instrument: &mut (&mut pretend),
        cancelled: &|| false,
        overdue: &|| {},
        grace: GRACE,
    };
    assert_eq!(
        found.run(&json!({ "does": "nothing" }), run).unwrap(),
        json!({ "did": "nothing" })
    );
    assert_eq!(
        extensions.workflow("fixture.other").unwrap_err().kind(),
        ErrorKind::NotFound
    );
}

#[test]
fn a_workflow_uses_the_microscope_only_if_its_extension_asks_for_it() {
    // The server runs one that doesn't as a compute job, beside the microscope's jobs.
    for (permissions, uses) in [(NAMED, true), ("", false)] {
        let scratch = Scratch::new();
        let extensions = installed_with(&scratch, &["org.example.one"], permissions);
        let workflow = extensions.workflow(ID).unwrap();
        assert_eq!(workflow.uses_instrument(), uses, "{permissions:?}");
    }
}

#[test]
fn an_extension_whose_workflow_is_anothers_is_refused_whole() {
    let scratch = Scratch::new();
    let extensions = installed(&scratch, &["org.example.one", "org.example.two"]);
    assert_eq!(extensions.workflows().len(), 1);
    let [kept] = extensions.loaded() else {
        panic!("{:?}", extensions.loaded())
    };
    assert_eq!(kept.id, "org.example.one");
    let outcome = |id: &str| {
        let plan = &extensions.plan().extensions;
        plan.iter().find(|p| p.id == id).unwrap().outcome.clone()
    };
    assert_eq!(outcome("org.example.one"), Outcome::Load);
    assert_eq!(
        outcome("org.example.two"),
        Outcome::Failed("workflow `fixture.does` is org.example.one's already".into())
    );
}

#[test]
fn a_workflow_without_a_summary_or_a_schema_is_refused() {
    for (more, said) in [
        (json!({ "parameters": {} }), "has no summary"),
        (
            json!({ "summary": " ", "parameters": {} }),
            "has no summary",
        ),
        (json!({ "summary": "Does." }), "has no schema"),
        (
            json!({ "summary": "Does.", "parameters": 3 }),
            "has no schema",
        ),
    ] {
        let mut loaded = loaded(NAMED);
        loaded.description.workflows[0].more = serde_json::from_value(more).unwrap();
        let scratch = Scratch::new();
        let mut extensions = Extensions::open(&scratch.0.join("extensions")).unwrap();
        extensions.loaded.push(loaded);
        assert_eq!(extensions.register_workflows().len(), 0, "{said}");
        assert_eq!(extensions.loaded().len(), 0);
    }
}

/// The fixture, its manifest naming `permissions`, lent `gpu` (P3.06b).
fn lent(permissions: &str, gpu: crate::gpu::Lent) -> Loaded {
    let manifest = Manifest::parse(&manifest(permissions)).unwrap();
    load_library(&library("ext-fixture-workflow"), &manifest, gpu, None).unwrap()
}

const GPU: &str = "permissions = [\"gpu\"]";

#[test]
fn a_workflow_is_lent_the_gpu_only_if_its_extension_asks_for_it() {
    let refused = |permissions: &str, why: &str| {
        let loaded = lent(permissions, Err("a test's server lends none".into()));
        let params = json!({ "does": "gpu", "bytes": 16 });
        let err = run_for(&loaded, params, &mut Pretend::default(), GRACE).0;
        let err = err.unwrap_err().to_string();
        assert!(err.contains(why), "{err}");
    };
    refused(
        "",
        "gpu_alloc: the GPU needs the `gpu` permission, which org.example.workflow's manifest doesn't name",
    );
    // Asked for, the run is lent what the server has: here, none.
    refused(
        GPU,
        "gpu_alloc: the server lends no GPU: a test's server lends none",
    );
}

#[cfg(feature = "cuda")]
mod on_the_gpu {
    use super::*;
    use crate::HostGpu;
    use tetera_compute::budget::{Budget, VramBudgets};

    /// One MiB.
    const MIB: u64 = 1 << 20;

    /// The host's GPU, the extensions' budget `limit` bytes; or the test skipped.
    macro_rules! gpu_or_skip {
        ($limit:expr) => {{
            let backend = tetera_compute::cuda_or_skip!();
            let budgets = VramBudgets::new(1 << 30);
            HostGpu::new(backend, budgets.reserve("extensions", $limit).unwrap())
        }};
    }

    #[test]
    fn lent_the_gpu_a_workflow_uses_its_buffers_and_the_run_frees_them() {
        let gpu = gpu_or_skip!(MIB);
        let loaded = lent(GPU, Ok(gpu.clone()));
        let run = |params: Json| run_for(&loaded, params, &mut Pretend::default(), GRACE).0;
        let did = run(json!({ "does": "gpu", "bytes": 1024 })).unwrap();
        assert_eq!(did["back"], json!([1, 2, 3, 4]));
        assert_eq!(gpu.budget().used(), 0);
        // One it never frees, the host frees when the run ends.
        run(json!({ "does": "gpu", "bytes": 1024, "leaks": true })).unwrap();
        assert_eq!(gpu.budget().used(), 0, "the run's buffer freed by the host");
        // Past the budget, its buffer is refused, and the run fails saying why.
        let err = run(json!({ "does": "gpu", "bytes": 2 * MIB })).unwrap_err();
        assert!(err.to_string().contains("gpu_alloc"), "{err}");
        assert_eq!(gpu.budget().used(), 0);
    }

    /// An instrument that, at each progress, sees what the budget lends, and cancels the run
    /// at the third.
    struct Watching<'a> {
        budget: &'a Budget,
        seen: Vec<u64>,
        cancel: &'a AtomicBool,
    }

    impl Instrument for Watching<'_> {
        fn ask(&mut self, request: Request) -> Result<Answer> {
            if matches!(request, Request::Progress { .. }) {
                self.seen.push(self.budget.used());
                if self.seen.len() == 3 {
                    self.cancel.store(true, Ordering::Relaxed);
                }
            }
            Answer::of(&())
        }
    }

    #[test]
    fn a_runs_buffers_live_until_it_ends_and_are_freed_when_it_is_cancelled() {
        let gpu = gpu_or_skip!(MIB);
        let loaded = lent(GPU, Ok(gpu.clone()));
        let cancel = AtomicBool::new(false);
        let mut watching = Watching {
            budget: gpu.budget(),
            seen: Vec::new(),
            cancel: &cancel,
        };
        let run = Run {
            instrument: &mut watching,
            cancelled: &|| cancel.load(Ordering::Relaxed),
            overdue: &|| {},
            grace: GRACE,
        };
        let params = json!({ "does": "gpu", "bytes": 4096, "leaks": true, "holds": true });
        let why = loaded.run_workflow(ID, &params, run).unwrap_err();
        assert_eq!(why.kind(), ErrorKind::Cancelled, "{why}");
        assert_eq!(
            watching.seen.len(),
            3,
            "no call reaches it after the cancel"
        );
        assert!(
            watching.seen.iter().all(|&used| used >= 4096),
            "held while it runs: {:?}",
            watching.seen
        );
        assert_eq!(gpu.budget().used(), 0, "freed by the host at the cancel");
    }
}
