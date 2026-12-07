//! P2.07a″: artifacts from Python. Each kind from a node and a workflow, checked as Rust's are;
//! a wrong one refused; and what isn't finished dropped, also when its worker dies.

use super::artifacts::{
    Keeps, Stores, check_each, check_each_kept, each, loaded_id, make_each, table,
};
use super::process::interpreter;
use super::{Scratch, python, python_or_skip};
use crate::nodes::PythonNode;
use crate::worker::{Launch, Python, PythonExtension, Supervised, sdk};
use crate::workflows::{GRACE, Instrument, Run};
use crate::{Data, Manifest};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;
use tetera_compute::Compute;
use tetera_core::{ErrorKind, Result};
use tetera_imaging::Image;
use tetera_pipeline::{Context, Node, Plan, Recipe, Registry, Value};
use tetera_store::MadeArtifact;

/// So that a test that goes wrong fails, and doesn't hang.
const LONG: Duration = Duration::from_secs(60);

const NODE: &str = "fixture.makes";
const WORKFLOW: &str = "fixture.keeps";

/// A node and a workflow that make the artifacts that `make` says, as the Rust fixture does.
/// `what` says what goes wrong after them.
const CODE: &str = r##"
import json, os
import numpy as np
from tetera_ext import Image, Instrument, artifacts, node, workflow

TYPES = {"u8": np.uint8, "u16": np.uint16, "f32": np.float32}

def one(artifact, parts, ids):
    contents = dict(artifact["contents"])
    kind = contents.pop("kind")
    more = {k: artifact[k] for k in ("summary", "frame", "dataset") if k in artifact}
    more |= {k: contents[k] for k in ("pixel_size_um", "z_step_um") if k in contents}
    name = artifact["name"]
    samples = {n: (np.arange(count) * 7 + n).astype(TYPES[t]) for n, t, count in parts}
    shape = lambda width, height, channels=1: (height, width, channels)
    if kind == "image":
        size = shape(contents["width"], contents["height"], contents["channels"])
        return artifacts.image(name, samples[0].reshape(size), **more)
    if kind == "pyramid":
        sizes = enumerate(contents["levels"])
        return artifacts.pyramid(name, [samples[n].reshape(h, w) for n, (w, h) in sizes], **more)
    if kind == "volume":
        size = (contents["height"], contents["width"], contents.get("channels", 1))
        planes = [samples[n].reshape(size) for n in range(contents["planes"])]
        return artifacts.volume(name, planes, **more)
    if kind == "table":
        columns = [artifacts.Column(**column) for column in contents["columns"]]
        return artifacts.table(name, columns, contents["rows"], **more)
    if kind == "annotations":
        shapes = [artifacts.Shape(**s) for s in contents["shapes"]]
        return artifacts.annotations(name, shapes, size=(contents["width"], contents["height"]), **more)
    shows = [ids[int(s[1:])] if s.startswith("#") else s for s in contents.get("shows", [])]
    return artifacts.report(name, contents["markdown"], shows=shows, **more)

def made(make, what):
    host = artifacts._MAKER.get()
    image = {"name": "a", "contents": {"kind": "pyramid", "levels": [[2, 1], [1, 1]], "channels": 1, "sample": "u8"}}
    ask = lambda call, **fields: host._ask("artifact", request={"call": call, **fields})
    early = ask("begin", artifact=image) if what == "late" else None
    ids = []
    for m in json.loads(make):
        ids.append(one(m["artifact"], m.get("parts", []), ids))
    if what == "fails":
        raise ValueError("it is meant to fail")
    if what in ("leaves", "dies", "unfilled", "strays", "twice", "mixes", "swaps", "late"):
        id = early or ask("begin", artifact=image)
        if what == "unfilled":
            ask("part", id=id, part=0)
        if what == "strays":
            host._ask("memory", artifact=id, part=2)
        if what == "mixes":
            host._ask("memory", artifact=id, part=0)
            ask("part", id=id, part=1)
        if what == "swaps":
            host._ask("memory", artifact=id, part=0)
            ask("part", id=ask("begin", artifact=image), part=0)
        if what == "twice":
            for _ in range(2):
                host._ask("memory", artifact=id, part=0)
                ask("part", id=id, part=0)
        memory = host._ask("memory", artifact=id, part=0)
        with open("memory.txt", "w") as said:
            said.write(memory)
        if what == "dies":
            os._exit(7)
    return ids

def by_regions(regions, what):
    r = json.loads(regions)
    channels, sample = r["channels"], TYPES[r["sample"]]
    host = artifacts._MAKER.get()
    size = tuple(r["size"])
    with artifacts.pyramid_by_regions(r["name"], size, channels=channels, dtype=sample) as mosaic:
        for n, ((x, y), (w, h)) in enumerate(r["regions"]):
            if what == "dies" and n == 1:
                memory = host._ask("memory", artifact=mosaic.id, at=[x, y], size=[w, h])
                with open("memory.txt", "w") as said:
                    said.write(memory)
                os._exit(7)
            pixels = (np.arange(w * h * channels) * 7 + n).astype(sample)
            mosaic.region(x, y, pixels.reshape((h, w, channels) if channels > 1 else (h, w)))
        if what == "swaps":
            host._ask("memory", artifact=mosaic.id, at=[0, 0], size=[2, 2])
            given = {"call": "region", "id": mosaic.id, "at": [2, 0], "size": [2, 2]}
            host._ask("artifact", request=given)
    return [mosaic.id]

@node("fixture.makes", "Makes the artifacts its parameters say.")
def makes(image: Image(), *, make: str, what: str = "") -> Image(like="image"):
    made(make, what)
    return image

@workflow("fixture.keeps", "Makes the artifacts its parameters say.")
def keeps(instrument: Instrument, *, make: str, what: str = "", regions: str = ""):
    if regions:
        return by_regions(regions, what)
    return made(make, what)
"##;

const NAMED: &str = "permissions = [\"instrument\"]";

/// [`CODE`]'s extension, its permissions as given.
fn extension(scratch: &Scratch, permissions: &str) -> Arc<Supervised> {
    let manifest = format!(
        r#"id = "{}"
name = "Artifacts"
publisher = "Example"
version = "0.1.0"
license = "MIT"
description = "Makes the artifacts its parameters say."
extension-api = "^1"
kind = "python"
{permissions}

[provides]
nodes = ["{NODE}"]
workflows = ["{WORKFLOW}"]

[python]
requires-python = ">=3.12"
entry = "sample"
"#,
        loaded_id()
    );
    let manifest = Manifest::parse(&manifest).unwrap();
    let folder = scratch.0.join("package");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("sample.py"), CODE).unwrap();
    let sdk = scratch.0.join("sdk");
    sdk::write(&sdk).unwrap();
    let launch = Launch {
        id: manifest.id.clone(),
        python: interpreter(),
        folder,
        entry: "sample".into(),
        sdk,
        log: scratch.0.join("worker.log"),
    };
    let description = launch.start(LONG).unwrap().describe(&manifest).unwrap();
    let extension = PythonExtension {
        manifest,
        description,
        launch,
    };
    let python = Python {
        start_limit: LONG,
        call_limit: LONG,
        idle_limit: LONG,
        ..Python::default()
    };
    Arc::new(Supervised::new(extension, python))
}

fn image() -> Data {
    Data::U8 {
        width: 2,
        height: 1,
        channels: 1,
        samples: vec![3, 4],
    }
}

fn params(make: &Json, what: &str) -> Json {
    json!({ "make": make.to_string(), "what": what })
}

/// The artifacts one run of the node makes: or why not.
fn run(worker: &Supervised, params: &Json) -> std::result::Result<Vec<MadeArtifact>, String> {
    let (out, made) = worker.run_making(NODE, params.clone(), &[image()])?;
    assert_eq!(out, [image()], "the image as it was");
    Ok(made)
}

fn work(worker: &Supervised, params: &Json, keeps: &mut Keeps, cancelled: bool) -> Result<Json> {
    let run = Run {
        instrument: keeps,
        cancelled: &|| cancelled,
        overdue: &|| {},
        grace: GRACE,
    };
    worker.work(WORKFLOW, params, run)
}

/// Where the memory is that the last run was given, and left open.
fn memory(scratch: &Scratch) -> PathBuf {
    let said = std::fs::read_to_string(scratch.0.join("package/memory.txt")).unwrap();
    PathBuf::from("/dev/shm").join(said)
}

#[test]
fn a_node_makes_each_kind_as_rusts_does() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = extension(&scratch, "");
    let params = params(&make_each(), "");
    let made = run(&worker, &params).unwrap();
    check_each(&made, NODE, &params);
    // The next run's are its own, and its memory is used again.
    let segments = worker.segments_made();
    let again = run(&worker, &params).unwrap();
    check_each(&again, NODE, &params);
    assert_ne!(made[0].id, again[0].id);
    assert_eq!(worker.segments_made(), segments);
}

#[test]
fn a_recipes_run_has_those_its_python_node_made() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = extension(&scratch, "");
    let nodes = &worker.extension().description.nodes;
    let mut registry = Registry::stock();
    let node = Arc::new(PythonNode::new(worker.clone(), &nodes[0]).unwrap());
    registry.register(node.clone()).unwrap();
    let params = params(&json!([{ "artifact": table() }]), "");
    let recipe = json!({
        "name": "made",
        "inputs": { "image": { "kind": "image", "channels": 1, "sample": "u8" } },
        "nodes": [{ "id": "makes", "node": NODE, "inputs": { "image": "image" },
                    "params": params }],
        "outputs": { "image": "makes.image" }
    });
    let recipe = Recipe::from_json(&recipe.to_string()).unwrap();
    let mut plan = Plan::new(&recipe, &registry).unwrap();
    let compute = Compute::cpu_only().unwrap();
    let context = Context { compute: &compute };
    let image = Value::U8(Image::new(2, 1, 1, vec![3, 4]).unwrap());
    for _ in 0..2 {
        let inputs = BTreeMap::from([("image".to_owned(), image.clone())]);
        plan.run(&context, inputs).unwrap();
        let made = plan.take_artifacts();
        assert_eq!(made.len(), 1);
        assert_eq!((&*made[0].new.name, &*made[0].maker.id), ("cells", NODE));
        assert!(plan.take_artifacts().is_empty(), "they are taken once");
    }
    let mut step = node.prepare(&params).unwrap();
    step.run(&context, &[&image]).unwrap();
    assert_eq!([step.artifacts().len(), step.artifacts().len()], [1, 0]);
}

#[test]
fn a_workflow_makes_each_kind_each_kept_when_it_is_finished() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = extension(&scratch, NAMED);
    let params = params(&make_each(), "");
    let mut keeps = Keeps {
        stores: Some(Stores::new(&scratch)),
        ..Keeps::default()
    };
    let ids = work(&worker, &params, &mut keeps, false).unwrap();
    check_each_kept(&mut keeps, &ids, WORKFLOW, &params);
}

#[test]
fn one_that_is_wrong_is_refused_with_the_stores_words() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = extension(&scratch, "");
    let mut short = table();
    short["contents"]["rows"][1] = json!([2]);
    let nameless = json!({ "name": "", "contents": { "kind": "report", "markdown": "a" } });
    let stray = json!({ "name": "a", "contents": {
        "kind": "annotations", "width": 8, "height": 8,
        "shapes": [{ "at": { "shape": "point", "x": 9, "y": 1 } }],
    }});
    for (artifact, said) in [
        (short, "row 1"),
        (nameless, "1 to 64 characters"),
        (stray, "9"),
    ] {
        let why = run(&worker, &params(&json!([{ "artifact": artifact }]), "")).unwrap_err();
        assert!(why.starts_with("ArtifactError: "), "{why}");
        assert!(why.contains(said), "{why}, for {said}");
    }
    // The memory is made for the part it is of, once, and only for a part there is.
    for (what, said) in [
        ("unfilled", "part 0, without memory that was made for it"),
        ("strays", "part 2 of pyramid, which has 2"),
        ("mixes", "part 1, without memory that was made for it"),
        ("swaps", "part 0, without memory that was made for it"),
        ("twice", "part 0 was given already"),
    ] {
        let why = run(&worker, &params(&json!([]), what)).unwrap_err();
        assert!(why.contains(said), "{why}, for {said}");
    }
    // The worker is as well as before.
    let one = params(&json!([{ "artifact": table() }]), "");
    assert_eq!(run(&worker, &one).unwrap().len(), 1);
}

#[test]
fn only_those_finished_by_a_run_that_goes_well_are_kept() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = extension(&scratch, NAMED);
    let makes = json!([{ "artifact": table() }]);
    let made = run(&worker, &params(&makes, "leaves")).unwrap();
    assert_eq!(made.len(), 1, "the one left open isn't there");
    let left = memory(&scratch);
    assert!(worker.memory().contains(&left), "kept for the next run");
    let why = run(&worker, &params(&makes, "fails")).unwrap_err();
    assert!(why.contains("it is meant to fail"), "{why}");
    assert_eq!(run(&worker, &params(&makes, "")).unwrap().len(), 1);
    // A workflow's that it finished stay.
    let mut keeps = Keeps::default();
    work(&worker, &params(&makes, "fails"), &mut keeps, false).unwrap_err();
    assert_eq!(keeps.kept.len(), 1);
}

#[test]
fn a_worker_that_dies_while_it_writes_one_leaves_nothing_of_it() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = extension(&scratch, NAMED);
    let makes = json!([{ "artifact": table() }]);
    let why = run(&worker, &params(&makes, "dies")).unwrap_err();
    assert!(
        why.contains("its worker failed during `fixture.makes`"),
        "{why}"
    );
    assert!(!memory(&scratch).exists());
    // The next run starts another, and has only its own.
    assert_eq!(run(&worker, &params(&makes, "")).unwrap().len(), 1);
    // A workflow's that it finished stays, and the one it was writing isn't there.
    let mut keeps = Keeps::default();
    let why = work(&worker, &params(&makes, "dies"), &mut keeps, false).unwrap_err();
    assert!(why.message().contains("its worker failed during"), "{why}");
    let names: Vec<&str> = keeps.kept.iter().map(|m| m.new.name.as_str()).collect();
    assert_eq!(names, ["cells"]);
    assert!(!memory(&scratch).exists());
}

#[test]
fn a_workflows_need_no_permission_but_a_run_that_isnt_cancelled() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = extension(&scratch, "");
    let (artifact, parts, _) = &each()[0];
    let makes = json!([{ "artifact": artifact, "parts": parts }]);
    // Without the instrument, it is kept all the same, with the dataset it names (API 1.1).
    let mut named = artifact.clone();
    named["dataset"] = json!("d1");
    let naming = json!([{ "artifact": named, "parts": parts }]);
    let mut keeps = Keeps::default();
    work(&worker, &params(&naming, ""), &mut keeps, false).unwrap();
    assert_eq!(keeps.kept.len(), 1);
    assert_eq!(keeps.named, [Some("d1".to_owned())]);
    drop(worker);
    let other = Scratch::new();
    let worker = extension(&other, NAMED);
    let mut keeps = Keeps::default();
    let why = work(&worker, &params(&makes, ""), &mut keeps, true).unwrap_err();
    assert_eq!(why.kind(), ErrorKind::Cancelled);
    assert!(keeps.kept.is_empty());
    assert!(!keeps.cancel.load(Ordering::Relaxed));
}

#[test]
fn a_cancelled_workflow_gets_no_memory_for_one_it_began() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = extension(&scratch, NAMED);
    // The first one kept cancels the run.
    let mut keeps = Keeps {
        cancel_after: Some(1),
        ..Keeps::default()
    };
    let makes = params(&json!([{ "artifact": table() }]), "late");
    let cancel = keeps.cancel.clone();
    let run = Run {
        instrument: &mut keeps,
        cancelled: &|| cancel.load(Ordering::Relaxed),
        overdue: &|| {},
        grace: GRACE,
    };
    let why = worker.work(WORKFLOW, &makes, run).unwrap_err();
    assert_eq!(why.kind(), ErrorKind::Cancelled);
    assert_eq!(keeps.kept.len(), 1, "the one before the cancel");
    assert!(!scratch.0.join("package/memory.txt").exists());
}

/// A run of the workflow that writes a pyramid by regions, as `what` says, into `stores`.
fn by_regions(worker: &Supervised, what: &str, stores: &mut Stores) -> Result<Json> {
    let regions = json!({
        "name": "mosaic", "size": [600, 300], "channels": 3, "sample": "u16",
        "regions": [[[0, 0], [600, 300]], [[10, 10], [2, 2]]],
    });
    let params = json!({ "make": "[]", "what": what, "regions": regions.to_string() });
    let run = Run {
        instrument: stores as &mut dyn Instrument,
        cancelled: &|| false,
        overdue: &|| {},
        grace: GRACE,
    };
    worker.work(WORKFLOW, &params, run)
}

#[test]
fn a_workflows_pyramid_by_regions_comes_through_memory_made_for_each_region() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = extension(&scratch, "");
    let mut stores = Stores::new(&scratch);
    let ids = by_regions(&worker, "", &mut stores).unwrap();
    stores.finish();
    let kept = stores.store.artifacts(&stores.dataset).unwrap();
    assert_eq!(ids, json!([kept[0].id]));
    let levels = json!([[600, 300], [300, 150], [150, 75]]);
    assert_eq!(kept[0].about["levels"], levels);
    // Memory made for one region, and given for another, is refused, and nothing is kept.
    let why = by_regions(&worker, "swaps", &mut stores).unwrap_err();
    let other = "a region of 2 × 2 at (2, 0), without memory that was made for it";
    assert!(why.message().contains(other), "{why}");
    assert_eq!(stores.store.artifacts(&stores.dataset).unwrap(), kept);
    let info = stores.store.dataset(&stores.dataset).unwrap();
    let folder = scratch.0.join(&info.path).join("artifacts");
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
    // A worker that dies half-way leaves nothing of it, nor its memory.
    let why = by_regions(&worker, "dies", &mut stores).unwrap_err();
    assert!(why.message().contains("its worker failed during"), "{why}");
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
    assert!(!memory(&scratch).exists());
    assert_eq!(
        by_regions(&worker, "", &mut stores)
            .unwrap()
            .as_array()
            .unwrap()
            .len(),
        1
    );
}
