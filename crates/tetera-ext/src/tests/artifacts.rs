//! P2.07a′: artifacts across the boundary. Each kind from a Rust node and a Rust workflow, as
//! the store reads it; a wrong one refused; and what isn't finished dropped.

use super::Scratch;
use super::libraries::{library, workspace};
use super::workflows::{Cancelling, Pretend};
use crate::artifacts::{Did, Making};
use crate::calls::Data;
use crate::host::{Call, HOST};
use crate::loader::{Loaded, load_library};
use crate::worker::{Drafts, MemoryFor, Pool};
use crate::workflows::{Answer, GRACE, Instrument, Run, Work};
use crate::{Manifest, Step};
use serde_json::{Value as Json, json};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use tetera_core::frame::format::PixelFormat;
use tetera_core::{Error, ErrorKind, Result};
use tetera_ext_sdk::abi::{Kind, Status, Str, Value};
use tetera_ext_sdk::artifact::{MAX_ARTIFACTS, Request};
use tetera_ext_sdk::instrument;
use tetera_store::artifact::kinds::{SampleType, VolumeLevel, volume_levels};
use tetera_store::{
    ArtifactWriter, Contents, DatasetSpec, DatasetWriter, MadeArtifact, Maker, NewArtifact, Pixels,
    Samples, Store,
};

const ID: &str = "fixture.keeps";

pub(super) fn maker() -> Maker {
    Maker {
        extension: Some("org.example.x".into()),
        version: "0.1.0".into(),
        id: "x.make".into(),
        parameters: json!({}),
    }
}

/// The fixtures' extension.
pub(super) fn loaded_id() -> &'static str {
    "org.example.artifacts"
}

fn loaded(permissions: &str) -> Loaded {
    let manifest = std::fs::read_to_string(
        workspace().join("extensions/samples/rust/ext-hello/manifest.toml"),
    )
    .unwrap()
    .replace("org.tetera.samples.hello", "org.example.artifacts")
    .replace(
        "nodes = [\"hello.greet\"]",
        "nodes = [\"fixture.makes\"]\nworkflows = [\"fixture.keeps\"]",
    )
    .replace(
        "[provides]",
        &format!("permissions = [{permissions}]\n[provides]"),
    );
    let manifest = Manifest::parse(&manifest).unwrap();
    load_library(
        &library("ext-fixture-artifacts"),
        &manifest,
        Err("none".into()),
        None,
    )
    .unwrap()
}

fn step(params: &Json) -> Step {
    let loaded = loaded("");
    loaded
        .prepare("fixture.makes", &params.to_string())
        .unwrap()
}

fn image() -> [Data; 1] {
    [Data::U8 {
        width: 2,
        height: 1,
        channels: 1,
        samples: vec![3, 4],
    }]
}

/// The artifacts one run of the node makes.
fn run(make: Json) -> std::result::Result<Vec<MadeArtifact>, String> {
    let mut step = step(&json!({ "make": make }));
    let out = step.run(&image())?;
    assert_eq!(out, image(), "the image as it was");
    Ok(step.artifacts())
}

pub(super) fn table() -> Json {
    json!({
        "name": "cells", "summary": "What was counted.",
        "contents": {
            "kind": "table",
            "columns": [
                { "name": "cell", "type": "integer" },
                { "name": "area", "type": "number", "unit": "µm²", "summary": "Its area." },
                { "name": "class", "type": "text" },
                { "name": "whole", "type": "boolean" },
            ],
            "rows": [[1, 31.5, "round", true], [2, null, null, false]],
        },
    })
}

/// One of each kind, its parts, and what their samples are.
pub(super) fn each() -> Vec<(Json, Json, Vec<Pixels>)> {
    let u8s = |part: usize, n: usize| Pixels::U8((0..n).map(|i| (i * 7 + part) as u8).collect());
    let u16s = |part: usize, n: usize| Pixels::U16((0..n).map(|i| (i * 7 + part) as u16).collect());
    let f32s = |part: usize, n: usize| Pixels::F32((0..n).map(|i| (i * 7 + part) as f32).collect());
    vec![
        (
            json!({ "name": "mask", "frame": 2, "contents": {
                "kind": "image", "width": 3, "height": 2, "channels": 3, "sample": "u8",
                "pixel_size_um": 0.5,
            }}),
            json!([[0, "u8", 18]]),
            vec![u8s(0, 18)],
        ),
        (
            json!({ "name": "overview", "contents": {
                "kind": "pyramid", "levels": [[4, 2], [2, 1]], "channels": 1, "sample": "u16",
            }}),
            // The smaller level first: any order does.
            json!([[1, "u16", 2], [0, "u16", 8]]),
            vec![u16s(0, 8), u16s(1, 2)],
        ),
        (
            json!({ "name": "depth", "contents": {
                "kind": "volume", "width": 2, "height": 2, "planes": 2, "channels": 3,
                "sample": "f32", "z_step_um": 1.5,
            }}),
            json!([[0, "f32", 12], [1, "f32", 12]]),
            vec![f32s(0, 12), f32s(1, 12)],
        ),
        (table(), json!([]), vec![]),
        (
            json!({ "name": "outlines", "contents": {
                "kind": "annotations", "width": 64, "height": 48, "shapes": [
                    { "at": { "shape": "point", "x": 1.5, "y": 2.0 }, "label": "a",
                      "properties": { "score": 0.5, "kept": true } },
                    { "at": { "shape": "line", "points": [[0.0, 0.0], [64.0, 48.0]] } },
                    { "at": { "shape": "polygon", "points": [[0.0, 0.0], [4.0, 0.0], [4.0, 4.0]] } },
                    { "at": { "shape": "box", "x": 0.0, "y": 0.0, "width": 8.0, "height": 4.0 } },
                ],
            }}),
            json!([]),
            vec![],
        ),
        (
            json!({ "name": "summary", "contents": {
                "kind": "report", "markdown": "# Cells\n", "shows": ["#3"],
            }}),
            json!([]),
            vec![],
        ),
    ]
}

/// What the fixture is given to make each kind.
pub(super) fn make_each() -> Json {
    let each = each();
    let makes = each
        .iter()
        .map(|(artifact, parts, _)| json!({ "artifact": artifact, "parts": parts }));
    Json::Array(makes.collect())
}

/// Where the volume is in [`each`].
const VOLUME: usize = 2;

/// Whether `made` are [`each`], made by `id`.
pub(super) fn check_each(made: &[MadeArtifact], id: &str, params: &Json) {
    check_these(made, &each(), id, params);
}

/// Whether a workflow's run, of `keeps`, made [`each`], by `id`, and gave their ids, `ids`, in
/// turn: each kept when it was finished, but the volume, written to the store plane by plane
/// (P3.07a).
pub(super) fn check_each_kept(keeps: &mut Keeps, ids: &Json, id: &str, params: &Json) {
    let mut these = each();
    let (_, _, planes) = these.remove(VOLUME);
    check_these(&keeps.kept, &these, id, params);
    let stores = keeps.stores.as_mut().expect("a store for the volume");
    stores.finish();
    let volumes = stores.store.artifacts(&stores.dataset).unwrap();
    assert_eq!(volumes.len(), 1);
    let volume = &volumes[0];
    assert_eq!(volume.name, "depth");
    assert_eq!(volume.maker, made_by(id, params));
    let brick = stores.store.volume(&volume.id).unwrap();
    let brick = brick.read(0, [0, 0, 0], [2, 2, 2]).unwrap();
    let samples = |p: &Pixels| match p {
        Pixels::F32(s) => s.clone(),
        _ => unreachable!("the volume's samples are floats"),
    };
    // A plane's voxels, each its channels together, as they were given.
    assert_eq!(
        brick.voxels,
        Pixels::F32(planes.iter().flat_map(samples).collect())
    );
    let mut kept: Vec<&str> = keeps.kept.iter().map(|m| m.id.as_str()).collect();
    kept.insert(VOLUME, &volume.id);
    assert_eq!(*ids, json!(kept));
}

/// What made `id`'s artifacts, with `params`.
fn made_by(id: &str, params: &Json) -> Maker {
    Maker {
        extension: Some(loaded_id().into()),
        version: "0.1.0".into(),
        id: id.into(),
        parameters: params.clone(),
    }
}

/// Whether `made` are `these` of [`each`], made by `id`.
fn check_these(
    made: &[MadeArtifact],
    these: &[(Json, Json, Vec<Pixels>)],
    id: &str,
    params: &Json,
) {
    assert_eq!(made.len(), these.len());
    let table = &made.iter().find(|m| m.new.name == "cells").unwrap().id;
    for (made, (artifact, _, parts)) in made.iter().zip(these) {
        let mut want: NewArtifact = serde_json::from_value(artifact.clone()).unwrap();
        // The report shows the table, by its id.
        if let Contents::Report { shows, .. } = &mut want.contents {
            *shows = vec![table.clone()];
        }
        assert_eq!(made.parts, *parts, "{}", want.name);
        assert_eq!(made.new.name, want.name);
        assert_eq!(
            (&made.new.summary, made.new.frame),
            (&want.summary, want.frame)
        );
        assert_eq!(made.new.contents, want.contents);
        assert_eq!(made.maker, made_by(id, params));
    }
    let ids: std::collections::BTreeSet<&str> = made.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(ids.len(), made.len(), "each its own id");
}

#[test]
fn a_node_makes_each_kind_as_the_store_reads_it() {
    let params = json!({ "make": make_each() });
    let mut step = step(&params);
    step.run(&image()).unwrap();
    let made = step.artifacts();
    check_each(&made, "fixture.makes", &params);
    assert_eq!(step.artifacts(), [], "taken once");
    // The next run's are its own.
    step.run(&image()).unwrap();
    let again = step.artifacts();
    check_each(&again, "fixture.makes", &params);
    assert_ne!(made[0].id, again[0].id);
}

#[test]
fn one_that_is_wrong_is_refused_with_why() {
    let image = |sample: &str| {
        json!({ "name": "a", "contents": {
            "kind": "image", "width": 2, "height": 1, "channels": 1, "sample": sample,
        }})
    };
    let mut short = table();
    short["contents"]["rows"][1] = json!([2]);
    for (artifact, parts, said) in [
        (
            image("u8"),
            json!([]),
            "artifact \"a\" lacks 1 of its 1 parts",
        ),
        (
            image("u8"),
            json!([[0, "u8", 3]]),
            "part 0 has 3 samples of type U8: it takes 2",
        ),
        (
            image("u8"),
            json!([[0, "u16", 2]]),
            "2 samples of type U16: it takes 2 of type U8",
        ),
        (image("u8"), json!([[1, "u8", 2]]), "1"),
        (
            image("u8"),
            json!([[0, "u8", 2], [0, "u8", 2]]),
            "part 0 was given already",
        ),
        (short, json!([]), "row 1"),
        (
            json!({ "name": "", "contents": { "kind": "report", "markdown": "a" } }),
            json!([]),
            "1 to 64 characters",
        ),
    ] {
        let why = run(json!([{ "artifact": artifact, "parts": parts }])).unwrap_err();
        assert!(why.starts_with("`fixture.makes` failed: "), "{why}");
        assert!(why.contains(said), "{why}, for {said}");
    }
}

#[test]
fn only_those_finished_by_a_run_that_goes_well_are_kept() {
    // One left open, and one finished after it.
    let left = json!({ "artifact": table(), "leave": true });
    let made = run(json!([left, { "artifact": table() }])).unwrap();
    assert_eq!(made.len(), 1);
    // The second run fails, having made one: neither its own nor the first's are there.
    let mut step = step(&json!({ "make": [{ "artifact": table() }], "fails_at": 1 }));
    step.run(&image()).unwrap();
    let why = step.run(&image()).unwrap_err();
    assert_eq!(why, "`fixture.makes` failed: it is meant to fail");
    assert_eq!(step.artifacts(), []);
    // And the third goes well.
    step.run(&image()).unwrap();
    assert_eq!(step.artifacts().len(), 1);
}

#[test]
fn a_run_makes_only_so_many() {
    let many = vec![json!({ "artifact": table() }); MAX_ARTIFACTS];
    assert_eq!(run(json!(many)).unwrap().len(), MAX_ARTIFACTS);
    // Open ones count with those finished.
    let mut more = vec![json!({ "artifact": table(), "leave": true })];
    more.extend(many);
    let why = run(json!(more)).unwrap_err();
    assert!(why.ends_with("64 artifacts are made already"), "{why}");
}

/// The id of the artifact a call was about.
fn to(did: Did) -> String {
    match did {
        Did::To(id) => id,
        Did::Finished(made, _) => made.id,
        Did::Begins(new, _) => panic!("{} is to be begun by the instrument", new.name),
    }
}

#[test]
fn a_run_holds_only_so_many_bytes_of_pixels() {
    let begin = |making: &mut Making, sample: &str| {
        let artifact = json!({ "name": "a", "contents": {
            "kind": "image", "width": 3, "height": 1, "channels": 1, "sample": sample,
        }});
        to(making.ask(Ok(Request::Begin { artifact }), None).unwrap())
    };
    let give = |making: &mut Making, id: &str, pixels: &Pixels| {
        let id = id.to_owned();
        making.ask(Ok(Request::Part { id, part: 0 }), Some(pixels.clone()))
    };
    let u8s = Pixels::U8(vec![1; 3]);
    let u16s = Pixels::U16(vec![1; 3]);
    // Each type's three samples, at the limit and a byte over it.
    for (sample, pixels, bytes) in [
        ("u8", &u8s, 3),
        ("u16", &u16s, 6),
        ("f32", &Pixels::F32(vec![1.0; 3]), 12),
    ] {
        let mut making = Making::new(maker());
        let id = begin(&mut making, sample);
        making.most_bytes = bytes - 1;
        let full = give(&mut making, &id, pixels).unwrap_err();
        assert_eq!(full.kind(), ErrorKind::Busy);
        let said = format!("more than {} bytes of pixels at once", bytes - 1);
        assert_eq!(full.message(), said);
        // Nor is there room to write them to, for a worker (P2.07a″).
        assert_eq!(making.room(&id, 0).unwrap_err().message(), said);
        making.most_bytes = bytes;
        let room = making.room(&id, 0).unwrap();
        assert_eq!(room, (pixels.sample(), 3, bytes));
        give(&mut making, &id, pixels).unwrap();
        assert_eq!(making.room(&id, 0).unwrap_err().kind(), ErrorKind::Busy);
    }
    // Two fit, and a third doesn't.
    let mut making = Making::new(maker());
    making.most_bytes = 12;
    let [a, b, c] = [(); 3].map(|()| begin(&mut making, "u16"));
    give(&mut making, &a, &u16s).unwrap();
    give(&mut making, &b, &u16s).unwrap();
    give(&mut making, &c, &u16s).unwrap_err();
    // One dropped makes room; a node's, finished, doesn't, until it is taken.
    making.ask(Ok(Request::Drop { id: b }), None).unwrap();
    give(&mut making, &c, &u16s).unwrap();
    let Did::Finished(made, _) = making.ask(Ok(Request::Finish { id: a }), None).unwrap() else {
        panic!("not finished")
    };
    making.push(*made);
    let d = begin(&mut making, "u8");
    give(&mut making, &d, &u8s).unwrap_err();
    assert_eq!(making.take().len(), 1);
    give(&mut making, &d, &u8s).unwrap();
}

/// What the host's `artifact` says to `request`, with `pixels` if there are some.
fn ask(call: &mut Call<'_>, request: &[u8], pixels: Option<&Value>) -> (Status, String) {
    let request = Str {
        ptr: request.as_ptr(),
        len: request.len(),
    };
    let pixels = pixels.map_or(std::ptr::null(), std::ptr::from_ref);
    let mut reply = Value::NONE.text;
    // SAFETY: the call, the request, the pixels and the reply's place outlive the call.
    let status = unsafe { (HOST.artifact)(call.ctx(), request, pixels, &raw mut reply) };
    // SAFETY: the reply is lent until the next call.
    (status, unsafe { reply.as_str() }.unwrap().to_owned())
}

#[test]
fn a_call_that_isnt_abi_1s_is_refused() {
    let mut call = Call::to("org.example.x");
    let outside = ask(&mut call, b"{}", None);
    assert_eq!(outside.0, Status::FAILED);
    assert_eq!(
        outside.1,
        "artifacts are made by a node's `run` and a workflow's alone"
    );
    call.making = Some(Making::new(maker()));
    let image = json!({ "call": "begin", "artifact": { "name": "a", "contents": {
        "kind": "image", "width": 2, "height": 1, "channels": 1, "sample": "u8",
    }}});
    let (status, id) = ask(&mut call, image.to_string().as_bytes(), None);
    assert_eq!(status, Status::OK);
    let part = json!({ "call": "part", "id": id, "part": 0 }).to_string();
    let mut samples = [1u16, 2];
    let mosaic = Value {
        kind: Kind::RAW,
        channels: 1,
        width: 2,
        height: 1,
        stride: 4,
        bits: 12,
        data: samples.as_mut_ptr().cast(),
        len: 4,
        ..Value::NONE
    };
    let short = Value {
        kind: Kind::U16,
        len: 3,
        ..mosaic
    };
    for (request, pixels, said) in [
        (&b"\xff"[..], None, "it isn't UTF-8"),
        (b"{}", None, "a call there isn't: missing field `call`"),
        (b"{\"call\":\"fly\"}", None, "unknown variant `fly`"),
        (
            b"{\"call\":\"begin\",\"artifact\":{\"name\":\"a\"}}",
            None,
            "an artifact: missing field `contents`",
        ),
        (
            b"{\"call\":\"finish\",\"id\":\"b\"}",
            None,
            "there is no artifact \"b\"",
        ),
        (
            b"{\"call\":\"drop\",\"id\":\"b\"}",
            None,
            "there is no artifact \"b\"",
        ),
        (part.as_bytes(), None, "a part without its pixels"),
        (part.as_bytes(), Some(&mosaic), "a part that isn't an image"),
        (part.as_bytes(), Some(&short), ""),
    ] {
        let (status, reply) = ask(&mut call, request, pixels);
        assert_eq!(status, Status::FAILED, "{reply}");
        assert!(reply.contains(said), "{reply}, for {said}");
        assert!(!reply.is_empty());
    }
    let request = Str::of("{}");
    // SAFETY: the call and the request outlive the call; a missing place is refused.
    let status =
        unsafe { (HOST.artifact)(call.ctx(), request, std::ptr::null(), std::ptr::null_mut()) };
    assert_eq!(status, Status::FAILED);
    assert_eq!(call.why(), "artifact: no place for its answer");
}

/// A pretend instrument that keeps artifacts, and may be cancelled. With a store, it begins a
/// workflow's volumes in it.
#[derive(Default)]
pub(super) struct Keeps {
    pub(super) stores: Option<Stores>,
    pub(super) kept: Vec<MadeArtifact>,
    /// The dataset each one named, if it did.
    pub(super) named: Vec<Option<String>>,
    pub(super) cancel: Arc<AtomicBool>,
    /// Cancels it once it has kept so many.
    pub(super) cancel_after: Option<usize>,
}

impl Instrument for Keeps {
    fn ask(&mut self, _: instrument::Request) -> Result<Answer> {
        Answer::of(&())
    }

    fn keep(&mut self, made: MadeArtifact, dataset: Option<String>) -> Result<()> {
        self.kept.push(made);
        self.named.push(dataset);
        if self.cancel_after.is_some_and(|n| self.kept.len() >= n) {
            self.cancel.store(true, Ordering::Relaxed);
        }
        Ok(())
    }

    fn begin(
        &mut self,
        new: NewArtifact,
        maker: Maker,
        dataset: Option<String>,
    ) -> Result<ArtifactWriter> {
        match &mut self.stores {
            Some(stores) => stores.begin(new, maker, dataset),
            None => Err(Error::invalid_argument(format!(
                "there is nowhere to keep artifact {:?}",
                new.name
            ))),
        }
    }
}

fn work(
    permissions: &str,
    params: &Json,
    instrument: &mut dyn Instrument,
    cancelled: &(dyn Fn() -> bool + Sync),
) -> Result<Json> {
    let run = Run {
        instrument,
        cancelled,
        overdue: &|| {},
        grace: GRACE,
    };
    loaded(permissions).run_workflow(ID, params, run)
}

#[test]
fn a_workflow_makes_each_kind_each_kept_when_it_is_finished() {
    let makes = make_each();
    let mut acts: Vec<Json> = makes
        .as_array()
        .unwrap()
        .iter()
        .map(|make| json!({ "make": make }))
        .collect();
    acts.push(json!({ "make": { "artifact": table(), "leave": true } }));
    let params = json!({ "acts": acts });
    let scratch = Scratch::new();
    let mut keeps = Keeps {
        stores: Some(Stores::new(&scratch)),
        ..Keeps::default()
    };
    let ids = work("\"instrument\"", &params, &mut keeps, &|| false).unwrap();
    check_each_kept(&mut keeps, &ids, ID, &params);
    // One that fails keeps those it finished, as it keeps its datasets.
    let acts = json!({ "acts": [{ "make": { "artifact": table() } }, "fail"] });
    let mut keeps = Keeps::default();
    let why = work("\"instrument\"", &acts, &mut keeps, &|| false).unwrap_err();
    assert!(why.message().contains("it is meant to fail"), "{why}");
    assert_eq!(keeps.kept.len(), 1);
}

#[test]
fn a_workflows_artifacts_need_a_run_and_somewhere_to_keep_them() {
    // Without the instrument, one is kept all the same, with the dataset it names (API 1.1).
    let mut named = table();
    named["dataset"] = json!("d1");
    let acts = json!({ "acts": [{ "make": { "artifact": named } }] });
    let mut keeps = Keeps::default();
    work("", &acts, &mut keeps, &|| false).unwrap();
    assert_eq!(keeps.named, [Some("d1".to_owned())]);
    assert_eq!(keeps.kept[0].new.name, "cells");
    // Nowhere to keep it.
    let acts = json!({ "acts": [{ "make": { "artifact": table() } }] });
    let mut keeps = Keeps::default();
    let cancel = AtomicBool::new(false);
    let mut pretend = Pretend::default();
    let mut lent = Cancelling(&mut pretend, &cancel);
    let why = work("\"instrument\"", &acts, &mut lent, &|| false).unwrap_err();
    assert!(
        why.message()
            .contains("there is nowhere to keep artifact \"cells\""),
        "{why}"
    );
    // Cancelled.
    let why = work("\"instrument\"", &acts, &mut keeps, &|| true).unwrap_err();
    assert_eq!(why.kind(), ErrorKind::Cancelled);
    assert_eq!(keeps.kept, []);
}

#[test]
fn a_cancel_stops_a_workflow_at_its_next_artifact() {
    let acts = vec![json!({ "make": { "artifact": table() } }); 3];
    let params = json!({ "acts": acts });
    let mut keeps = Keeps {
        cancel_after: Some(2),
        ..Keeps::default()
    };
    let cancel = keeps.cancel.clone();
    let cancelled = || cancel.load(Ordering::Relaxed);
    let why = work("\"instrument\"", &params, &mut keeps, &cancelled).unwrap_err();
    assert_eq!(why.kind(), ErrorKind::Cancelled);
    assert_eq!(keeps.kept.len(), 2);
}

#[test]
fn a_cancelled_workflow_can_still_drop_what_it_began() {
    let cancel = AtomicBool::new(false);
    let cancelled = || cancel.load(Ordering::Relaxed);
    let mut keeps = Keeps::default();
    let mut call = Call::to("org.example.x");
    call.work = Some(Work::new(&mut keeps, true, &cancelled, maker()));
    let begin = json!({ "call": "begin", "artifact": table() }).to_string();
    let (status, id) = ask(&mut call, begin.as_bytes(), None);
    assert_eq!(status, Status::OK);
    cancel.store(true, Ordering::Relaxed);
    let finish = json!({ "call": "finish", "id": id }).to_string();
    let (status, why) = ask(&mut call, finish.as_bytes(), None);
    assert_eq!(
        (status, why.as_str()),
        (Status::CANCELLED, "the run was cancelled")
    );
    let drop = json!({ "call": "drop", "id": id }).to_string();
    assert_eq!(ask(&mut call, drop.as_bytes(), None).0, Status::OK);
    let (status, why) = ask(&mut call, drop.as_bytes(), None);
    assert_eq!(status, Status::FAILED);
    assert!(why.contains("there is no artifact"), "{why}");
}

#[test]
fn only_a_workflows_artifact_names_the_dataset_it_is_kept_with() {
    let naming = |dataset: Json| {
        let mut artifact = table();
        artifact["dataset"] = dataset;
        Ok(Request::Begin { artifact })
    };
    // A node's is kept with its frames.
    let mut node = Making::new(maker());
    let why = node.ask(naming(json!("d1")), None).unwrap_err();
    assert!(
        why.message()
            .contains("a node's artifact is kept with its frames"),
        "{why}"
    );
    // A workflow's names one by its ID, or none.
    let mut workflow = Making::new(maker());
    workflow.workflow = true;
    for wrong in [json!(""), json!(7), json!(["d1"])] {
        let why = workflow.ask(naming(wrong.clone()), None).unwrap_err();
        assert!(
            why.message().contains("an artifact's dataset is an ID"),
            "{wrong}: {why}"
        );
    }
    for (dataset, kept_with) in [(json!("d1"), Some("d1")), (json!(null), None)] {
        let id = to(workflow.ask(naming(dataset), None).unwrap());
        let finished = workflow.ask(Ok(Request::Finish { id }), None).unwrap();
        let Did::Finished(made, named) = finished else {
            panic!("not finished: {finished:?}")
        };
        assert_eq!(
            (made.new.name.as_str(), named.as_deref()),
            ("cells", kept_with)
        );
    }
}

#[test]
fn a_pyramid_by_regions_is_a_workflows_and_one_held_whole_takes_no_region() {
    let mosaic = json!({
        "name": "mosaic",
        "contents": { "kind": "pyramid", "size": [4_000, 3_000], "channels": 3, "sample": "u8" },
    });
    let begin = || {
        Ok(Request::Begin {
            artifact: mosaic.clone(),
        })
    };
    // A node's are kept once its run ends, so it can't write one as it comes.
    let why = Making::new(maker()).ask(begin(), None).unwrap_err();
    assert!(
        why.message()
            .contains("a pyramid written by regions is a workflow's"),
        "{why}"
    );
    // A workflow's is begun in the store, by its instrument.
    let mut workflow = Making::new(maker());
    workflow.workflow = true;
    let Did::Begins(new, None) = workflow.ask(begin(), None).unwrap() else {
        panic!("not begun by the instrument")
    };
    assert_eq!(new.contents.by_regions(), Some([4_000, 3_000]));
    let mut keeps = Keeps::default();
    let acts = json!({ "acts": [{ "regions": {
        "name": "mosaic", "size": [4_000, 3_000], "channels": 3, "sample": "u8",
    }}]});
    let why = work("\"instrument\"", &acts, &mut keeps, &|| false).unwrap_err();
    assert!(
        why.message()
            .contains("there is nowhere to keep artifact \"mosaic\""),
        "{why}"
    );
    // One held until it is finished takes parts, not regions.
    let id = to(workflow
        .ask(Ok(Request::Begin { artifact: table() }), None)
        .unwrap());
    let region = |id: &str| {
        let id = id.to_owned();
        Ok(Request::Region {
            id,
            at: [0, 0],
            size: [1, 1],
        })
    };
    let why = workflow
        .ask(region(&id), Some(Pixels::U8(vec![0])))
        .unwrap_err();
    assert!(
        why.message()
            .contains("is given a part at a time, not by regions"),
        "{why}"
    );
    let why = workflow
        .ask(region("none"), Some(Pixels::U8(vec![0])))
        .unwrap_err();
    assert!(why.message().contains("there is no artifact"), "{why}");
}

/// A pretend instrument that begins pyramids by regions in a real store, with its one dataset,
/// written while they are.
pub(super) struct Stores {
    pub(super) store: Store,
    pub(super) dataset: String,
    writing: Option<DatasetWriter>,
}

impl Stores {
    pub(super) fn new(scratch: &Scratch) -> Self {
        let store = Store::open(&scratch.0).unwrap();
        store.create_project("p").unwrap();
        let spec = DatasetSpec {
            name: "d".into(),
            kind: "capture".into(),
            format: PixelFormat::Mono8,
            width: 4,
            height: 4,
            frames: 1,
            pixel_size_um: 1.0,
            interval_s: 0.0,
            z_step_um: None,
            instrument: json!({}),
        };
        let writing = store.create_dataset("p", spec).unwrap();
        Self {
            dataset: writing.id().to_owned(),
            writing: Some(writing),
            store,
        }
    }

    /// Finishes its dataset, of one frame, so that its artifacts may be listed.
    pub(super) fn finish(&mut self) {
        let mut writing = self.writing.take().unwrap();
        let meta = tetera_core::FrameMeta::default();
        writing
            .append_samples(Samples::U8(vec![0; 16]), meta)
            .unwrap();
        writing.finish().unwrap();
    }
}

impl Instrument for Stores {
    fn ask(&mut self, _: instrument::Request) -> Result<Answer> {
        Answer::of(&())
    }

    fn begin(
        &mut self,
        new: NewArtifact,
        maker: Maker,
        _: Option<String>,
    ) -> Result<ArtifactWriter> {
        self.store.create_artifact(&self.dataset, new, maker, None)
    }
}

#[test]
fn a_workflows_regions_go_to_the_store_as_they_come() {
    let scratch = Scratch::new();
    let mut stores = Stores::new(&scratch);
    let pyramid = |leave: bool| {
        json!({ "regions": {
            "name": "mosaic", "size": [600, 300], "channels": 1, "sample": "u8",
            "regions": [[[0, 0], [600, 300]], [[10, 10], [2, 2]]], "leave": leave,
        }})
    };
    // The second is left open, so it goes when the run ends.
    let acts = json!({ "acts": [pyramid(false), pyramid(true)] });
    let ids = work("", &acts, &mut stores, &|| false).unwrap();
    stores.finish();
    let kept = stores.store.artifacts(&stores.dataset).unwrap();
    assert_eq!(ids, json!(kept.iter().map(|a| &a.id).collect::<Vec<_>>()));
    assert_eq!(kept.len(), 1);
    assert_eq!(
        kept[0].about["levels"],
        json!([[600, 300], [300, 150], [150, 75]])
    );
    let info = stores.store.dataset(&stores.dataset).unwrap();
    let folder = scratch.0.join(&info.path).join("artifacts");
    let left = || std::fs::read_dir(&folder).unwrap().count();
    assert_eq!(left(), 1);
    // A region is held only while it is written, within the run's bytes.
    let mosaic = json!({
        "name": "m", "contents": { "kind": "pyramid", "size": [4, 2], "channels": 1, "sample": "u8" },
    });
    let new: NewArtifact = serde_json::from_value(mosaic).unwrap();
    let writer = stores.begin(new, maker(), None).unwrap();
    let mut making = Making::new(maker());
    let id = making.hold(writer);
    assert_eq!(left(), 2);
    // It counts among the run's artifacts.
    let begin = || Ok(Request::Begin { artifact: table() });
    for _ in 1..MAX_ARTIFACTS {
        making.ask(begin(), None).unwrap();
    }
    let why = making.ask(begin(), None).unwrap_err();
    assert!(
        why.message().ends_with("64 artifacts are made already"),
        "{why}"
    );
    making.most_bytes = 7;
    let region = || {
        let id = id.clone();
        Ok(Request::Region {
            id,
            at: [0, 0],
            size: [4, 2],
        })
    };
    let why = making
        .ask(region(), Some(Pixels::U8(vec![1; 8])))
        .unwrap_err();
    assert_eq!(why.kind(), ErrorKind::Busy, "{why}");
    making.most_bytes = 8;
    making.ask(region(), Some(Pixels::U8(vec![1; 8]))).unwrap();
    let part = making.ask(
        Ok(Request::Part {
            id: id.clone(),
            part: 0,
        }),
        Some(Pixels::U8(vec![1; 8])),
    );
    assert!(
        part.unwrap_err()
            .message()
            .contains("is written by regions, not a part at a time")
    );
    // Dropped, it leaves nothing.
    making
        .ask(Ok(Request::Drop { id: id.clone() }), None)
        .unwrap();
    assert_eq!(stores.store.artifacts(&stores.dataset).unwrap(), kept);
    assert_eq!(left(), 1);
    let finish = making.ask(Ok(Request::Finish { id }), None).unwrap_err();
    assert!(
        finish.message().contains("there is no artifact"),
        "{finish}"
    );
}

#[test]
fn a_workflows_volume_goes_to_the_store_a_plane_at_a_time() {
    let scratch = Scratch::new();
    let mut stores = Stores::new(&scratch);
    let volume = |leave: bool| {
        json!({ "planes": {
            "name": "stack", "size": [300, 20, 6], "channels": 3, "sample": "u8",
            "pixel_size_um": 1.0, "z_step_um": 2.0, "leave": leave,
        }})
    };
    // The second is left open, so it goes when the run ends.
    let acts = json!({ "acts": [volume(false), volume(true)] });
    let ids = work("", &acts, &mut stores, &|| false).unwrap();
    stores.finish();
    let kept = stores.store.artifacts(&stores.dataset).unwrap();
    assert_eq!(ids, json!([kept[0].id]));
    assert_eq!(kept.len(), 1);
    let levels = volume_levels([300, 20, 6], Some(1.0), Some(2.0));
    // Deep voxels: z isn't halved at the first level.
    assert_eq!(
        levels,
        [
            VolumeLevel {
                size: [300, 20, 6],
                scale: [1, 1, 1]
            },
            VolumeLevel {
                size: [150, 10, 6],
                scale: [2, 2, 1]
            },
        ]
    );
    assert_eq!(kept[0].about["channels"], 3);
    assert_eq!(kept[0].about["levels"], json!(levels));
    let reader = stores.store.volume(&kept[0].id).unwrap();
    let brick = reader.read(0, [0, 0, 0], [300, 20, 6]).unwrap();
    let voxel =
        |x: u32, y: u32, z: u32| (0..3).map(move |c| ((x + 2 * y + 3 * z + 85 * c) % 256) as u8);
    let all =
        (0..6).flat_map(|z| (0..20).flat_map(move |y| (0..300).flat_map(move |x| voxel(x, y, z))));
    assert_eq!(brick.voxels, Pixels::U8(all.collect()));
    let info = stores.store.dataset(&stores.dataset).unwrap();
    let folder = scratch.0.join(&info.path).join("artifacts");
    let left = || std::fs::read_dir(&folder).unwrap().count();
    assert_eq!(left(), 1);

    // A plane is held only while it is written, within the run's bytes.
    let stack = json!({
        "name": "s", "contents": {
            "kind": "volume", "width": 2, "height": 2, "planes": 2, "channels": 3, "sample": "u16",
        },
    });
    let mut making = Making::new(maker());
    making.workflow = true;
    let Did::Begins(new, None) = making
        .ask(
            Ok(Request::Begin {
                artifact: stack.clone(),
            }),
            None,
        )
        .unwrap()
    else {
        panic!("a workflow's volume is begun in the store");
    };
    let id = making.hold(stores.begin(*new, maker(), None).unwrap());
    assert_eq!(left(), 2);
    assert_eq!(making.room(&id, 1).unwrap(), (SampleType::U16, 12, 24));
    let why = making.room(&id, 2).unwrap_err();
    assert!(
        why.message().contains("part 2 of volume, which has 2"),
        "{why}"
    );
    let part = |part| {
        Ok(Request::Part {
            id: id.clone(),
            part,
        })
    };
    let plane = || Some(Pixels::U16(vec![9; 12]));
    making.most_bytes = 23;
    let why = making.ask(part(0), plane()).unwrap_err();
    assert_eq!(why.kind(), ErrorKind::Busy, "{why}");
    making.most_bytes = 24;
    making.ask(part(0), plane()).unwrap();
    // Held no longer: the next plane fits too.
    making.ask(part(1), plane()).unwrap();
    let why = making.ask(part(1), plane()).unwrap_err();
    assert!(why.message().contains("written already"), "{why}");
    let region = Request::Region {
        id: id.clone(),
        at: [0, 0],
        size: [1, 1],
    };
    let why = making.ask(Ok(region), plane()).unwrap_err();
    assert!(
        why.message().contains("a part at a time, not by regions"),
        "{why}"
    );
    // One that lacks a plane is refused at its finish, and leaves nothing.
    let id = making.hold(
        stores
            .begin(
                serde_json::from_value(stack.clone()).unwrap(),
                maker(),
                None,
            )
            .unwrap(),
    );
    making
        .ask(
            Ok(Request::Part {
                id: id.clone(),
                part: 1,
            }),
            plane(),
        )
        .unwrap();
    let why = making.ask(Ok(Request::Finish { id }), None).unwrap_err();
    assert!(why.message().contains("lacks 1 of its 2 parts"), "{why}");
    assert_eq!(left(), 2);
    // A node's is kept once its run ends, as before.
    let mut node = Making::new(maker());
    assert!(matches!(
        node.ask(Ok(Request::Begin { artifact: stack }), None)
            .unwrap(),
        Did::To(_)
    ));
}

#[test]
fn a_workers_region_comes_through_memory_made_for_it_alone() {
    let scratch = Scratch::new();
    let mut stores = Stores::new(&scratch);
    let begin = |stores: &mut Stores, contents: Json| {
        let new = serde_json::from_value(json!({ "name": "m", "contents": contents })).unwrap();
        stores.begin(new, maker(), None).unwrap()
    };
    let mosaic = json!({ "kind": "pyramid", "size": [600, 300], "channels": 3, "sample": "u16" });
    let mut drafts = Drafts::new(maker());
    let id = drafts.making.hold(begin(&mut stores, mosaic));
    let pool = &mut Pool::default();
    let region = |at, size| MemoryFor::Region { at, size };
    let given = |at, size| {
        Ok(Request::Region {
            id: id.clone(),
            at,
            size,
        })
    };
    // As large as the region, and the worker's pixels copied out of it.
    let name = drafts
        .make(id.clone(), region([590, 0], [10, 2]), pool)
        .unwrap();
    let path = std::path::Path::new("/dev/shm").join(&name);
    assert_eq!(std::fs::metadata(&path).unwrap().len(), 10 * 2 * 3 * 2);
    let samples: Vec<u16> = (0..60).map(|i| i * 1_000).collect();
    let bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
    std::fs::write(&path, bytes).unwrap();
    let pixels = drafts.pixels(&given([590, 0], [10, 2]), pool).unwrap();
    assert_eq!(pixels, Some(Pixels::U16(samples)));
    drafts.making.ask(given([590, 0], [10, 2]), pixels).unwrap();
    // Memory made for one region, given for another, is refused; and given twice.
    drafts
        .make(id.clone(), region([0, 0], [2, 2]), pool)
        .unwrap();
    let why = drafts.pixels(&given([2, 0], [2, 2]), pool).unwrap_err();
    let other = "a region of 2 × 2 at (2, 0), without memory that was made for it";
    assert_eq!(why.message(), other);
    // It stays for the region it was made for, once.
    assert!(
        drafts
            .pixels(&given([0, 0], [2, 2]), pool)
            .unwrap()
            .is_some()
    );
    let why = drafts.pixels(&given([0, 0], [2, 2]), pool).unwrap_err();
    assert!(why.message().contains("at (0, 0), without memory"), "{why}");
    // A region is checked before its memory is made: inside, within the run's bytes, and of a
    // pyramid written by regions; nor is a part's made for one.
    let why = drafts
        .make(id.clone(), region([599, 0], [2, 2]), pool)
        .unwrap_err();
    assert!(
        why.message()
            .contains("not inside artifact \"m\"'s 600 × 300"),
        "{why}"
    );
    drafts.making.most_bytes = 23;
    let why = drafts
        .make(id.clone(), region([0, 0], [2, 2]), pool)
        .unwrap_err();
    assert_eq!(why.kind(), ErrorKind::Busy, "{why}");
    drafts.making.most_bytes = 24;
    drafts
        .make(id.clone(), region([0, 0], [2, 2]), pool)
        .unwrap();
    let why = drafts
        .make(id.clone(), MemoryFor::Part { part: 0 }, pool)
        .unwrap_err();
    assert!(
        why.message()
            .contains("is written by regions, not a part at a time")
    );
    let image = json!({ "kind": "image", "width": 2, "height": 2, "channels": 3, "sample": "u8" });
    let artifact = json!({ "name": "i", "contents": image });
    let image = to(drafts
        .making
        .ask(Ok(Request::Begin { artifact }), None)
        .unwrap());
    let why = drafts
        .make(image.clone(), region([0, 0], [2, 2]), pool)
        .unwrap_err();
    assert!(
        why.message()
            .contains("is given a part at a time, not by regions")
    );
    // A part's, as before: in memory used again, and as many pixels copied out as it takes.
    let part = MemoryFor::Part { part: 0 };
    let name = drafts.make(image.clone(), part, pool).unwrap();
    let path = std::path::Path::new("/dev/shm").join(&name);
    // In place: the segment is larger than the part.
    let mut segment = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
    let samples: Vec<u8> = (1..=12).collect();
    std::io::Write::write_all(&mut segment, &samples).unwrap();
    let given = Ok(Request::Part { id: image, part: 0 });
    let pixels = drafts.pixels(&given, pool).unwrap();
    assert_eq!(pixels, Some(Pixels::U8(samples)));
    assert!(drafts.end(pool).is_empty());
}
