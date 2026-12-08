//! Workflows: what the SDK asks of the host, how it reads each answer, a frame freed when it
//! drops, and a workflow found by its ID.

use super::gpu::REFUSING;
use crate::abi::{self, Ctx, ExtensionTable, HostTable, Kind, Status, Str, Value};
use crate::instrument::*;
use crate::{__glue, Extension, Input, Nodes, Workflow, WorkflowDescriptor};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

/// A host that gives each answer it has in turn, and keeps what it was asked.
#[derive(Default)]
struct Fake {
    asked: Vec<String>,
    answers: Vec<(Status, Vec<u8>)>,
    reply: Vec<u8>,
    samples: Vec<u16>,
    failed: Vec<String>,
    logged: Vec<(u32, String)>,
}

unsafe extern "C" fn fake_instrument(
    ctx: Ctx,
    request: Str,
    reply: *mut Str,
    frame: *mut Value,
) -> Status {
    // SAFETY: each test lends its `Fake`, and the SDK the request, for the call.
    let (fake, request) = unsafe { (&mut *ctx.cast::<Fake>(), request.as_str()) };
    let request = request.unwrap().to_owned();
    let snaps = request.contains("\"snap\"") || request.contains("\"read_frame\"");
    fake.asked.push(request);
    if fake.answers.is_empty() {
        fake.answers.push((Status::OK, b"null".to_vec()));
    }
    let (status, text) = fake.answers.remove(0);
    fake.reply = text;
    let said = Str {
        ptr: fake.reply.as_ptr(),
        len: fake.reply.len(),
    };
    // SAFETY: the SDK lends both places for the call.
    unsafe {
        reply.write(said);
        if snaps {
            frame.write(Value {
                kind: Kind::RAW,
                channels: 1,
                width: 2,
                height: 1,
                stride: 4,
                bits: 12,
                data: fake.samples.as_mut_ptr().cast(),
                len: 4,
                ..Value::NONE
            });
        }
    }
    status
}

unsafe extern "C" fn fake_fail(ctx: Ctx, why: Str) {
    // SAFETY: as for `fake_instrument`.
    let (fake, why) = unsafe { (&mut *ctx.cast::<Fake>(), why.as_str()) };
    fake.failed.push(why.unwrap().to_owned());
}

unsafe extern "C" fn fake_log(ctx: Ctx, level: u32, message: Str) {
    // SAFETY: as for `fake_instrument`.
    let (fake, message) = unsafe { (&mut *ctx.cast::<Fake>(), message.as_str()) };
    fake.logged.push((level, message.unwrap().to_owned()));
}

static FAKE: HostTable = HostTable {
    log: fake_log,
    fail: fake_fail,
    instrument: fake_instrument,
    ..REFUSING
};

/// Runs `f` on an instrument whose host gives `answers`: what it was asked.
fn asking(answers: &[(Status, &str)], f: impl FnOnce(&Instrument<'_>)) -> Vec<String> {
    let mut fake = Fake {
        answers: answers
            .iter()
            .map(|(s, t)| (*s, t.as_bytes().to_vec()))
            .collect(),
        samples: vec![7, 8],
        ..Fake::default()
    };
    // SAFETY: the table is static, and the fake outlives the instrument, on this thread.
    f(&unsafe { Instrument::new(&FAKE, (&raw mut fake).cast()) });
    fake.asked
}

#[test]
fn each_request_has_one_json() {
    let at = Position {
        x: 1.0,
        y: 2.0,
        z: 3.5,
    };
    let each = [
        (Request::State, json!({ "call": "state" })),
        (
            Request::Move { to: at },
            json!({ "call": "move", "to": { "x": 1.0, "y": 2.0, "z": 3.5 } }),
        ),
        (
            Request::Light(Light {
                channel: "white".into(),
                on: true,
                intensity: 0.5,
                colour_temperature_k: Some(5000.0),
            }),
            json!({
                "call": "light", "channel": "white", "on": true, "intensity": 0.5,
                "colour_temperature_k": 5000.0,
            }),
        ),
        (
            Request::Camera(Camera {
                exposure_ms: None,
                gain: Some(2.0),
                binning: None,
            }),
            json!({ "call": "camera", "gain": 2.0 }),
        ),
        (
            Request::Camera(Camera {
                binning: Some(3),
                ..Camera::default()
            }),
            json!({ "call": "camera", "binning": 3 }),
        ),
        (Request::Snap(Snap::default()), json!({ "call": "snap" })),
        (
            Request::Snap(Snap {
                recipe: Some("view".into()),
                settle_ms: Some(20.0),
            }),
            json!({ "call": "snap", "recipe": "view", "settle_ms": 20.0 }),
        ),
        (
            Request::Release { frame: 4 },
            json!({ "call": "release", "frame": 4 }),
        ),
        (
            Request::Autofocus(FocusOptions::default()),
            json!({ "call": "autofocus" }),
        ),
        (
            Request::Autofocus(FocusOptions {
                around: Some(1_002.5),
                range: Some(2.0),
                step: Some(0.5),
                measure: Some(FocusMeasure::LaplacianVariance),
            }),
            json!({ "call": "autofocus", "around": 1_002.5, "range": 2.0, "step": 0.5, "measure": "laplacian_variance" }),
        ),
        (
            Request::Dataset(NewDataset::new("p", "d", 9)),
            json!({ "call": "dataset", "project": "p", "name": "d", "frames": 9 }),
        ),
        (
            Request::Dataset(NewDataset::new("p", "d", 9).plan(json!({ "rows": 2 }))),
            json!({ "call": "dataset", "project": "p", "name": "d", "frames": 9, "plan": { "rows": 2 } }),
        ),
        (
            Request::Add {
                frame: 4,
                name: None,
            },
            json!({ "call": "add", "frame": 4 }),
        ),
        (
            Request::Add {
                frame: 4,
                name: Some("A1".into()),
            },
            json!({ "call": "add", "frame": 4, "name": "A1" }),
        ),
        (Request::Finish, json!({ "call": "finish" })),
        (
            Request::Progress {
                done: 0.5,
                message: "half".into(),
            },
            json!({ "call": "progress", "done": 0.5, "message": "half" }),
        ),
        (
            Request::DatasetInfo {
                dataset: "d1".into(),
            },
            json!({ "call": "dataset_info", "dataset": "d1" }),
        ),
        (
            Request::ReadFrame {
                dataset: "d1".into(),
                index: 2,
                recipe: None,
            },
            json!({ "call": "read_frame", "dataset": "d1", "index": 2 }),
        ),
        (
            Request::ReadFrame {
                dataset: "d1".into(),
                index: 2,
                recipe: Some("raw-to-colour".into()),
            },
            json!({ "call": "read_frame", "dataset": "d1", "index": 2, "recipe": "raw-to-colour" }),
        ),
    ];
    for (request, written) in each {
        assert_eq!(serde_json::to_value(&request).unwrap(), written);
        assert_eq!(serde_json::from_value::<Request>(written).unwrap(), request);
    }
}

#[test]
fn each_answer_is_read_as_the_host_gives_it() {
    let said = |status, text: &str| {
        let mut read = None;
        asking(&[(status, text)], |i| read = Some(i.finish()));
        read.unwrap()
    };
    let made = Made {
        id: "d1".into(),
        frames: 3,
    };
    assert_eq!(said(Status::OK, r#"{"id":"d1","frames":3}"#), Ok(made));
    assert_eq!(said(Status::CANCELLED, ""), Err(Stop::Cancelled));
    assert_eq!(
        said(Status::FAILED, "no dataset is open"),
        Err(Stop::Failed("no dataset is open".into()))
    );
    assert_eq!(
        said(Status(9), "odd"),
        Err(Stop::Failed("odd".into())),
        "a status it doesn't know is a failure"
    );
    let Err(Stop::Failed(why)) = said(Status::OK, r#"{"id":5}"#) else {
        panic!("it was read")
    };
    assert!(
        why.starts_with("the instrument's answer can't be read: "),
        "{why}"
    );

    let mut fake = Fake {
        answers: vec![(Status::OK, vec![0xff])],
        ..Fake::default()
    };
    // SAFETY: as in `asking`.
    let instrument = unsafe { Instrument::new(&FAKE, (&raw mut fake).cast()) };
    assert_eq!(
        instrument.state().unwrap_err().to_string(),
        "the instrument's answer isn't UTF-8"
    );
    assert_eq!(Stop::Cancelled.to_string(), "the run was cancelled");
}

#[test]
fn a_camera_without_its_binning_is_the_whole_sensor() {
    // A host's answer from before P3.09a, and one binned.
    let before: Camera = serde_json::from_str(r#"{"exposure_ms":12,"gain":2}"#).unwrap();
    assert_eq!((before.binning, before.binning()), (None, 1));
    let binned: Camera = serde_json::from_str(r#"{"exposure_ms":12,"binning":2}"#).unwrap();
    assert_eq!(binned.binning(), 2);
    // A binning left out isn't sent, so a host from before P3.09a takes the call.
    assert_eq!(
        serde_json::to_value(before).unwrap(),
        json!({ "exposure_ms": 12.0, "gain": 2.0 })
    );
    let e = serde_json::from_str::<Camera>(r#"{"binning":2.5}"#).unwrap_err();
    assert!(e.to_string().contains("invalid type"), "{e}");
}

#[test]
fn each_call_asks_for_its_own_and_gives_the_hosts_answer() {
    let answers = [
        r#"{"x":1,"y":2,"z":3.5}"#,
        r#"{"channel":"white","on":true,"intensity":0.5}"#,
        r#"{"exposure_ms":12,"gain":2}"#,
        r#"{"z":7.5,"why":null}"#,
        "null",
    ]
    .map(|text| (Status::OK, text));
    let at = Position {
        x: 1.0,
        y: 2.0,
        z: 3.5,
    };
    let light = Light {
        channel: "white".into(),
        on: true,
        intensity: 0.5,
        colour_temperature_k: None,
    };
    let camera = Camera {
        exposure_ms: Some(12.0),
        gain: Some(2.0),
        binning: None,
    };
    let new = NewDataset::new("p", "d", 9).plan(json!({ "places": ["A1"] }));
    let asked = asking(&answers, |i| {
        assert_eq!(i.move_to(Position::default()), Ok(at));
        assert_eq!(i.light(Light::default()), Ok(light));
        assert_eq!(i.camera(Camera::default()), Ok(camera));
        let z = Some(7.5);
        // An answer without its sharpness, as a host's before P3.05b, has none.
        let sharpness = None;
        let focused = Focused {
            z,
            why: None,
            sharpness,
        };
        assert_eq!(i.autofocus(), Ok(focused));
        assert_eq!(i.dataset(new.clone()), Ok(()));
    });
    let wanted = [
        Request::Move {
            to: Position::default(),
        },
        Request::Light(Light::default()),
        Request::Camera(Camera::default()),
        Request::Autofocus(FocusOptions::default()),
        Request::Dataset(new.clone()),
    ];
    let asked: Vec<Request> = asked
        .iter()
        .map(|json| serde_json::from_str(json).unwrap())
        .collect();
    assert_eq!(asked, wanted);
}

#[test]
fn its_log_is_the_hosts() {
    let mut fake = Fake::default();
    // SAFETY: as in `asking`.
    let instrument = unsafe { Instrument::new(&FAKE, (&raw mut fake).cast()) };
    instrument.log(crate::Level::Warn, "the light is off");
    assert_eq!(fake.logged, [(abi::level::WARN, "the light is off".into())]);
}

#[test]
fn a_frame_is_read_where_it_is_and_freed_when_it_drops() {
    let snapped = r#"{"frame":6,"position":{"x":1,"y":2,"z":3},"numbers":{"mean":2.5}}"#;
    let answers = [(Status::OK, snapped), (Status::OK, "1"), (Status::OK, "2")];
    let asked = asking(&answers, |instrument| {
        let frame = instrument.snap(&Snap::default()).unwrap();
        assert_eq!(frame.position().z, 3.0);
        assert_eq!(frame.numbers()["mean"], 2.5);
        let Ok(Input::Raw(raw)) = frame.image() else {
            panic!("not raw")
        };
        assert_eq!(raw.sites.row(0), [7, 8]);
        assert_eq!(instrument.add(&frame), Ok(1));
        assert_eq!(instrument.add_named(&frame, "B2"), Ok(2));
    });
    assert_eq!(
        asked,
        [
            r#"{"call":"snap"}"#,
            r#"{"call":"add","frame":6}"#,
            r#"{"call":"add","frame":6,"name":"B2"}"#,
            r#"{"call":"release","frame":6}"#,
        ]
    );
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Steps {
    /// How many.
    steps: u32,
}

struct Walk;

impl Workflow for Walk {
    type Params = Steps;

    fn descriptor(&self) -> WorkflowDescriptor {
        WorkflowDescriptor::new("test.walk", "Walks.")
    }

    fn check(&self, params: &Steps) -> Result<(), String> {
        match params.steps {
            0 => Err("no steps".into()),
            _ => Ok(()),
        }
    }

    fn run(&self, instrument: &Instrument<'_>, p: Steps) -> Result<serde_json::Value, Stop> {
        for i in 0..p.steps {
            instrument.progress(f64::from(i), "walking")?;
        }
        Ok(json!(p.steps))
    }
}

struct Plain;

impl Workflow for Plain {
    type Params = Steps;

    fn descriptor(&self) -> WorkflowDescriptor {
        WorkflowDescriptor::new("test.plain", "Does nothing.")
    }

    fn run(&self, _: &Instrument<'_>, _: Steps) -> Result<serde_json::Value, Stop> {
        Ok(json!(null))
    }
}

#[test]
fn workflows_are_described_found_by_id_checked_and_run() {
    let both = Nodes::new().with_workflow(Walk).with_workflow(Plain);
    let described = both.describe();
    let ids: Vec<&str> = described.workflows.iter().map(|w| w.id.as_str()).collect();
    assert_eq!(ids, ["test.walk", "test.plain"]);
    assert!(described.nodes.is_empty());
    let more = &described.workflows[0].more;
    assert_eq!(more["summary"], "Walks.");
    assert_eq!(
        more["parameters"]["properties"]["steps"]["description"],
        "How many."
    );

    assert_eq!(both.check("test.walk", r#"{"steps":2}"#), Ok(()));
    assert_eq!(
        both.check("test.walk", r#"{"steps":0}"#),
        Err("no steps".into())
    );
    assert_eq!(both.check("test.plain", r#"{"steps":0}"#), Ok(()));
    let why = both.check("test.walk", "{}").unwrap_err();
    assert!(
        why.starts_with("its parameters don't parse: missing field `steps`"),
        "{why}"
    );
    let none = "this extension has no workflow `test.run`";
    assert_eq!(both.check("test.run", "{}"), Err(none.into()));

    let asked = asking(&[], |i| {
        assert_eq!(both.work("test.walk", r#"{"steps":2}"#, i), Ok(json!(2)));
        assert_eq!(
            both.work("test.walk", r#"{"steps":0}"#, i),
            Err("no steps".into())
        );
        assert_eq!(both.work("test.run", "{}", i), Err(none.into()));
    });
    assert_eq!(asked.len(), 2);
    asking(&[(Status::CANCELLED, "")], |i| {
        let ran = both.work("test.walk", r#"{"steps":2}"#, i);
        assert_eq!(ran, Err(Stop::Cancelled));
    });
}

struct NoWorkflows;

impl Extension for NoWorkflows {
    fn describe(&self) -> crate::Description {
        crate::Description::default()
    }
}

#[test]
fn an_extension_without_workflows_runs_none() {
    let said = "this extension runs no workflow `a.b`";
    assert_eq!(NoWorkflows.check("a.b", "{}"), Err(said.into()));
    asking(&[], |i| {
        assert_eq!(NoWorkflows.work("a.b", "{}", i), Err(said.into()));
    });
}

#[test]
fn a_call_to_a_workflow_that_isnt_abi_1s_fails() {
    static TABLE: ExtensionTable = __glue::table_of(abi::ABI);
    let bad = [0xff];
    let not_utf8 = Str {
        ptr: bad.as_ptr(),
        len: 1,
    };
    let mut fake = Fake::default();
    let ctx: Ctx = (&raw mut fake).cast();
    // SAFETY: the table and the fake outlive each call, and so do the texts; a missing host is
    // refused.
    unsafe {
        for (call, name) in [(TABLE.check, "check"), (TABLE.work, "work")] {
            let said =
                format!("the call to `{name}` isn't ABI 1's: no extension, workflow or parameters");
            for texts in [[not_utf8, Str::of("{}")], [Str::of("a.b"), not_utf8]] {
                assert_eq!(call(&FAKE, ctx, texts[0], texts[1]), Status::FAILED);
                let fake = &mut *ctx.cast::<Fake>();
                assert_eq!(std::mem::take(&mut fake.failed), [said.as_str()]);
            }
            let none = std::ptr::null();
            assert_eq!(
                call(none, ctx, Str::of("a.b"), Str::of("{}")),
                Status::FAILED
            );
        }
    }
}

#[test]
fn only_the_calls_that_use_the_microscope_need_the_permission() {
    let free = [
        Request::Progress {
            done: 0.5,
            message: "half".into(),
        },
        Request::Release { frame: 1 },
        Request::DatasetInfo {
            dataset: "d1".into(),
        },
        Request::ReadFrame {
            dataset: "d1".into(),
            index: 0,
            recipe: Some("raw-to-colour".into()),
        },
    ];
    for request in free {
        assert!(!request.uses_instrument(), "{request:?}");
    }
    let to = Position::default();
    for request in [
        Request::State,
        Request::Move { to },
        Request::Autofocus(FocusOptions::default()),
        Request::Finish,
    ] {
        assert!(request.uses_instrument(), "{request:?}");
    }
    assert!(Request::Snap(Snap::default()).uses_instrument());
}

#[test]
fn a_saved_dataset_is_described_and_its_frames_read_lent_and_freed() {
    let about = json!({
        "id": "d1", "name": "scan", "frames": 2, "width": 2, "height": 1, "bayer": "RGGB",
        "bits": 12, "pixel_size_um": 0.65, "objective": null,
        "geometry": {
            "pixel_size_um": 0.65, "width": 2, "height": 1, "angle_deg": 0.6,
            "camera_to_stage": [[0.65, -0.0068], [0.0068, 0.65]], "calibration": 2,
        },
        "each": [
            { "position": { "x": 1.0, "y": 2.0, "z": 3.0 }, "time_ms": 0.0, "name": "A1" },
            { "position": null, "time_ms": 40.5 },
        ],
    });
    let answers = [
        (Status::OK, about.to_string()),
        (
            Status::OK,
            r#"{"frame":5,"position":{"x":1,"y":2,"z":3}}"#.to_owned(),
        ),
        (Status::OK, "null".to_owned()),
        (Status::OK, r#"{"frame":6,"position":null}"#.to_owned()),
        (Status::OK, "null".to_owned()),
        (
            Status::OK,
            r#"{"frame":7,"position":null,"numbers":{"mean":101.5}}"#.to_owned(),
        ),
        (Status::OK, "null".to_owned()),
        (
            Status::FAILED,
            "dataset d1 has 2 frames: there is no frame 2".to_owned(),
        ),
    ];
    let answers: Vec<(Status, &str)> = answers.iter().map(|(s, t)| (*s, t.as_str())).collect();
    let asked = asking(&answers, |i| {
        let info = i.dataset_info("d1").unwrap();
        assert_eq!(
            (info.frames, info.bayer.as_deref(), info.bits),
            (2, Some("RGGB"), 12)
        );
        assert_eq!(
            info.each[0].position,
            Some(Position {
                x: 1.0,
                y: 2.0,
                z: 3.0
            })
        );
        assert_eq!((info.each[1].position, info.each[1].time_ms), (None, 40.5));
        // A name, if the dataset's frame has one (P3.04a).
        assert_eq!(info.each[0].name.as_deref(), Some("A1"));
        assert_eq!(info.each[1].name, None);
        let geometry = &info.geometry;
        assert_eq!((geometry.angle_deg, geometry.calibration), (0.6, Some(2)));
        assert_eq!(geometry.camera_to_stage[1], [0.0068, 0.65]);
        {
            let frame = i.read_frame("d1", 0).unwrap();
            assert_eq!(
                frame.position(),
                Position {
                    x: 1.0,
                    y: 2.0,
                    z: 3.0
                }
            );
            let Input::Raw(raw) = frame.image().unwrap() else {
                panic!("not raw")
            };
            assert_eq!(raw.sites.row(0), [7, 8]);
        }
        // A frame whose place the dataset doesn't hold is nowhere, not at 0.
        let frame = i.read_frame("d1", 1).unwrap();
        assert!(frame.position().x.is_nan(), "{:?}", frame.position());
        assert!(frame.numbers().is_empty(), "raw, through no recipe");
        drop(frame);
        // Through a recipe: its numbers come with the frame.
        let frame = i.read_frame_through("d1", 1, "raw-to-colour").unwrap();
        assert_eq!(frame.numbers()["mean"], 101.5);
        drop(frame);
        let why = i.read_frame("d1", 2).err().unwrap();
        assert_eq!(
            why,
            Stop::Failed("dataset d1 has 2 frames: there is no frame 2".into())
        );
    });
    let asked: Vec<serde_json::Value> = asked
        .iter()
        .map(|a| serde_json::from_str(a).unwrap())
        .collect();
    assert_eq!(
        asked,
        [
            json!({ "call": "dataset_info", "dataset": "d1" }),
            json!({ "call": "read_frame", "dataset": "d1", "index": 0 }),
            json!({ "call": "release", "frame": 5 }),
            json!({ "call": "read_frame", "dataset": "d1", "index": 1 }),
            json!({ "call": "release", "frame": 6 }),
            json!({ "call": "read_frame", "dataset": "d1", "index": 1, "recipe": "raw-to-colour" }),
            json!({ "call": "release", "frame": 7 }),
            json!({ "call": "read_frame", "dataset": "d1", "index": 2 }),
        ]
    );
}

#[test]
fn the_stages_travel_holds_a_place_or_says_which_coordinate_it_doesnt() {
    let travel: Travel = serde_json::from_value(json!({
        "x": [0.0, 100.0], "y": [-50.0, 50.0], "z": [0.0, 10.0],
    }))
    .unwrap();
    let at = |x, y, z| Position { x, y, z };
    for inside in [
        at(0.0, -50.0, 0.0),
        at(100.0, 50.0, 10.0),
        at(50.0, 0.0, 5.0),
    ] {
        assert_eq!(travel.check(inside), Ok(()), "{inside:?}");
    }
    for (outside, said) in [
        (
            at(-0.1, 0.0, 5.0),
            "x -0.1 µm is beyond the stage's travel, 0 to 100 µm",
        ),
        (
            at(0.0, 50.5, 5.0),
            "y 50.5 µm is beyond the stage's travel, -50 to 50 µm",
        ),
        (
            at(0.0, 0.0, 11.0),
            "z 11 µm is beyond the stage's travel, 0 to 10 µm",
        ),
        (
            at(f64::NAN, 0.0, 5.0),
            "x NaN µm is beyond the stage's travel, 0 to 100 µm",
        ),
    ] {
        assert_eq!(travel.check(outside), Err(said.into()));
    }
}
