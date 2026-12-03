//! A panel's buttons, pressed over HTTP (P2.07b′): one that runs a node, over a grey dataset and
//! a raw one; one that runs a workflow; and what is refused, before any job.

use super::*;
use crate::tests::ended;
use tetera_core::PixelFormat;
use tetera_store::{DatasetSpec, Samples, Store};

const REGIONS: &str = "org.tetera.samples.regions";
const FIXTURE: &str = "org.example.workflow";

/// `ext-regions`' package, as it is in its folder.
fn regions_package() -> Vec<u8> {
    let sample = libraries::workspace().join("extensions/samples/rust/ext-regions");
    let library = std::fs::read(libraries::library("ext-regions")).unwrap();
    let mut writer = Writer::new();
    for name in [
        "manifest.toml",
        "panels/samples.regions_panel.json",
        "panels/regions.png",
    ] {
        let bytes = std::fs::read(sample.join(name)).unwrap();
        writer.file(name, &bytes).unwrap();
    }
    writer.file("lib/libext_regions.so", &library).unwrap();
    writer.finish().unwrap()
}

/// `ext-fixture-workflow`'s package, with a panel whose button runs its workflow.
fn workflow_package() -> Vec<u8> {
    let manifest = format!(
        r#"id = "{FIXTURE}"
name = "Workflow"
publisher = "Example"
version = "0.1.0"
license = "MIT"
description = "A workflow that does as its parameters say."
extension-api = "^1"
kind = "rust"
permissions = ["instrument"]

[provides]
workflows = ["fixture.does"]
panels = ["fixture.panel"]

[rust]
library = "lib/libext_fixture_workflow.so"
"#
    );
    let panel = json!({
        "id": "fixture.panel", "title": "Fixture", "tab": "live",
        "form": { "type": "object", "properties": {
            "does": { "type": "string", "enum": ["nothing", "tour"] },
            "x": { "type": "number", "minimum": -5, "maximum": 5 },
        }, "required": ["does"] },
        "actions": [{ "id": "do", "label": "Do it", "workflow": "fixture.does" }],
    });
    let library = std::fs::read(libraries::library("ext-fixture-workflow")).unwrap();
    let mut writer = Writer::new();
    for (name, bytes) in [
        ("manifest.toml", manifest.as_bytes()),
        ("lib/libext_fixture_workflow.so", &library),
        ("panels/fixture.panel.json", panel.to_string().as_bytes()),
    ] {
        writer.file(name, bytes).unwrap();
    }
    writer.finish().unwrap()
}

/// A start with `packages` installed, and its store.
async fn start_with(scratch: &Scratch, packages: &[Vec<u8>]) -> (TestClient, Arc<Store>) {
    let roots = Roots::make(scratch.0.join("data"), scratch.0.join("scratch")).unwrap();
    let folder = roots.data.join(tetera_ext::installed::FOLDER);
    for package in packages {
        let package = std::io::Cursor::new(package.clone());
        Extensions::open(&folder).unwrap().install(package).unwrap();
    }
    let service = build_from(Arc::new(instrument()), roots, Options::default()).unwrap();
    let store = service.store().clone();
    let client = TestClient::start(service.into_inner()).await.unwrap();
    (client, store)
}

/// A grey dataset of a 64 × 48 frame, dark but for two boxes, of 8 × 9 and 5 × 6 pixels: its ID.
fn grey_dataset(store: &Store) -> String {
    let _ = store.create_project("p");
    let spec = DatasetSpec {
        name: "cells".into(),
        kind: "capture".into(),
        format: PixelFormat::Mono8,
        width: 64,
        height: 48,
        frames: 1,
        pixel_size_um: 0.5,
        interval_s: 0.0,
        z_step_um: None,
        instrument: json!({ "instrument": { "calibration": null } }),
    };
    let bright = |i: usize| {
        let (x, y) = (i % 64, i / 64);
        ((4..12).contains(&x) && (3..12).contains(&y))
            || ((40..45).contains(&x) && (30..36).contains(&y))
    };
    let frame = (0..64 * 48).map(|i| if bright(i) { 200 } else { 20 });
    let mut w = store.create_dataset("p", spec).unwrap();
    w.append_samples(Samples::U8(frame.collect()), Default::default())
        .unwrap();
    w.finish().unwrap().id
}

/// How a press of `button`, its extension, panel and action, is answered.
async fn press(
    client: &TestClient,
    button: [&str; 3],
    values: Value,
    dataset: Option<&str>,
) -> Value {
    let [extension, panel, action] = button;
    let mut body = json!({ "extension": extension, "panel": panel, "action": action });
    if !values.is_null() {
        body["values"] = values;
    }
    if let Some(dataset) = dataset {
        body["dataset"] = json!(dataset);
    }
    invoke(client, "/extensions/act", body).await
}

const FIND: [&str; 3] = [REGIONS, "samples.regions_panel", "find"];
const DO: [&str; 3] = [FIXTURE, "fixture.panel", "do"];

/// The ended job that a press was answered with.
async fn job_of(client: &TestClient, answer: &Value) -> Value {
    let id = answer["output"]["id"].as_str();
    ended(client, id.unwrap_or_else(|| panic!("{answer}"))).await
}

/// The table and the outlines of `job`'s first result: the table's CSV, and how many outlines.
async fn found(client: &TestClient, job: &Value) -> (String, usize) {
    let result = &job["result"]["results"][0]["dataset"]["id"];
    let listed = invoke(client, "/datasets/artifacts", json!({ "id": result })).await;
    let listed = listed["output"].as_array().unwrap().clone();
    let of = |name: &str| {
        let mut named = listed.iter().filter(|a| a["info"]["name"] == name);
        let one = named.next().unwrap_or_else(|| panic!("{name}: {listed:?}"));
        one["downloads"][0].as_str().unwrap().to_owned()
    };
    let csv = client.get(&of("regions")).await.body;
    let outlines = client.get(&of("outlines")).await.json();
    let shapes = outlines["shapes"].as_array().unwrap().len();
    (String::from_utf8(csv.to_vec()).unwrap(), shapes)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_button_runs_its_node_over_the_dataset_in_view() {
    let scratch = Scratch::new();
    let (client, store) = start_with(&scratch, &[regions_package()]).await;
    let grey = grey_dataset(&store);
    let values = json!({ "level": 100.5, "smallest": 31 });
    let answer = press(&client, FIND, values, Some(&grey)).await;
    let job = &answer["output"];
    assert_eq!(
        (&job["name"], &job["kind"]),
        (&json!("batch Regions: Find regions"), &json!("compute")),
        "{answer}"
    );
    let job = job_of(&client, &answer).await;
    assert_eq!(job["state"], "succeeded", "{job}");
    let (csv, shapes) = found(&client, &job).await;
    let rows: Vec<_> = csv.lines().skip(1).collect();
    assert_eq!((rows, shapes), (vec!["1,72,7.5,7.0,200.0"], 1), "{csv}");
    // All that the node gives is kept: its image, and the number of regions.
    let results = job["result"]["results"].as_array().unwrap();
    assert_eq!(results[0]["output"], "image", "{job}");

    // Without values, with the node's own: both boxes.
    let answer = press(&client, FIND, json!(null), Some(&grey)).await;
    let (csv, shapes) = found(&client, &job_of(&client, &answer).await).await;
    assert_eq!((csv.lines().count(), shapes), (3, 2), "{csv}");

    // A raw dataset's frames are demosaiced first.
    let raw = raw_dataset(&store);
    let answer = press(&client, FIND, json!({ "level": 60000.0 }), Some(&raw)).await;
    let job = job_of(&client, &answer).await;
    assert_eq!(job["state"], "succeeded", "{job}");
    let nodes = &job["result"]["provenance"]["recipe"]["nodes"];
    let names: Vec<_> = nodes
        .as_array()
        .unwrap()
        .iter()
        .map(|n| &n["node"])
        .collect();
    assert_eq!(names, ["tetera.demosaic", "samples.regions"], "{job}");
    let (csv, _) = found(&client, &job).await;
    assert_eq!(csv.lines().count(), 1, "nothing is that bright: {csv}");
    client.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_button_runs_its_workflow_with_the_forms_values() {
    let scratch = Scratch::new();
    let (client, _) = start_with(&scratch, &[workflow_package()]).await;
    let answer = press(&client, DO, json!({ "does": "nothing" }), None).await;
    let job = &answer["output"];
    assert_eq!(
        (&job["name"], &job["kind"]),
        (&json!("workflow fixture.does"), &json!("hardware")),
        "{answer}"
    );
    let job = job_of(&client, &answer).await;
    assert_eq!(job["state"], "succeeded", "{job}");
    assert_eq!(job["result"]["result"], json!({ "did": "nothing" }));
    client.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_press_that_cant_be_is_refused_before_a_job() {
    let scratch = Scratch::new();
    let hello = panel_package("hello.greet");
    let packages = [regions_package(), workflow_package(), hello];
    let (client, store) = start_with(&scratch, &packages).await;
    let (grey, nothing) = (grey_dataset(&store), json!({ "does": "nothing" }));
    let grey = Some(&*grey);
    let panel = "samples.regions_panel";
    for (button, values, dataset, kind, said) in [
        (
            ["org.example.none", panel, "find"],
            json!({}),
            grey,
            "not_found",
            "no extension `org.example.none` has a panel `samples.regions_panel`",
        ),
        // Another extension's panel.
        (
            [FIXTURE, panel, "find"],
            json!({}),
            grey,
            "not_found",
            "no extension `org.example.workflow` has a panel `samples.regions_panel`",
        ),
        (
            [REGIONS, "samples.none", "find"],
            json!({}),
            grey,
            "not_found",
            "no extension `org.tetera.samples.regions` has a panel `samples.none`",
        ),
        // Another panel's action.
        (
            [REGIONS, panel, "do"],
            json!({}),
            grey,
            "not_found",
            "panel `samples.regions_panel` has no action `do`",
        ),
        // What isn't a panel's, a node by its name.
        (
            [REGIONS, panel, "samples.regions"],
            json!({}),
            grey,
            "not_found",
            "panel `samples.regions_panel` has no action `samples.regions`",
        ),
        (
            FIND,
            json!({ "smallest": 0 }),
            grey,
            "invalid_argument",
            "panel `samples.regions_panel`: `smallest` ",
        ),
        (
            FIND,
            json!({ "bright": 1 }),
            grey,
            "invalid_argument",
            "panel `samples.regions_panel`: the form has no `bright`",
        ),
        (
            DO,
            json!({}),
            None,
            "invalid_argument",
            "panel `fixture.panel`: `does` is missing",
        ),
        // The form takes it, and the workflow doesn't.
        (
            DO,
            json!({ "does": "tour", "x": -1 }),
            None,
            "invalid_argument",
            "x is 0 or more, not -1",
        ),
        (
            DO,
            nothing,
            grey,
            "invalid_argument",
            "workflow `fixture.does` takes no dataset",
        ),
        (
            FIND,
            json!({}),
            None,
            "invalid_argument",
            "node `samples.regions` runs on a dataset: say which",
        ),
        (FIND, json!({}), Some("none"), "not_found", "none"),
        // A node that gives no image to keep.
        (
            ["org.tetera.samples.hello", "hello.panel", "greet"],
            json!({ "name": "you" }),
            grey,
            "invalid_argument",
            "gives no image or frame for a result",
        ),
    ] {
        let answer = press(&client, button, values, dataset).await;
        assert_eq!(answer["status"], "error", "{said}: {answer}");
        let why = answer["error"].to_string();
        assert!(why.contains(kind) && why.contains(said), "{why}: {said}");
    }
    let jobs = invoke(&client, "/jobs/list", json!({})).await;
    assert_eq!(jobs["output"], json!([]), "no job was made");
    client.stop().await;
}
