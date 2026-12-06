//! Workflows over HTTP, on a tiny instrument on the CPU: the catalogue; a run as a job, queued
//! with the others, into a dataset; what is refused before a job; a cancel, heard or not; a
//! run that goes wrong; and Python's (`TETERA_PYTHON=1`).

use super::*;
use crate::extensions::tests::libraries;
use crate::instrument::{ObjectivesConfig, SensorSize, SimulatorConfig};
use crate::server::{Options, Roots, build_from};
use crate::tests::{CPU, Scratch, ended, invoke};
use serde_json::{Value, json};
use std::time::Instant;
use teta_wot::testing::TestClient;
use tetera_ext::Writer;
use tetera_hal::camera::Camera;
use tetera_hal::stage::Stage;

/// `ext-fixture-workflow`'s manifest.
const FIXTURE: &str = r#"id = "org.example.workflow"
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

[rust]
library = "lib/libext_fixture_workflow.so"
"#;

fn package(manifest: &str, name: &str) -> Vec<u8> {
    let library = libraries::library(name);
    let file = library.file_name().unwrap().to_string_lossy().into_owned();
    let mut writer = Writer::new();
    writer
        .file("manifest.toml", manifest.as_bytes())
        .unwrap()
        .file(&format!("lib/{file}"), &std::fs::read(&library).unwrap())
        .unwrap();
    writer.finish().unwrap()
}

/// A server with both extensions, a project `p`, and its live view streaming.
struct Bench {
    client: TestClient,
    instrument: Arc<Instrument>,
    jobs: Arc<JobService>,
    store: Arc<Store>,
}

async fn bench(scratch: &Scratch, grace: Duration) -> Bench {
    bench_with(scratch, grace, &[]).await
}

/// The same, with more `packages`.
async fn bench_with(scratch: &Scratch, grace: Duration, packages: &[Vec<u8>]) -> Bench {
    let roots = Roots::make(scratch.0.join("data"), scratch.0.join("scratch")).unwrap();
    let folder = roots.data.join(tetera_ext::installed::FOLDER);
    let spiral = std::fs::read_to_string(
        libraries::workspace().join("extensions/samples/rust/ext-spiral-scan/manifest.toml"),
    )
    .unwrap();
    for (manifest, name) in [
        (FIXTURE, "ext-fixture-workflow"),
        (&spiral, "ext-spiral-scan"),
    ] {
        let package = std::io::Cursor::new(package(manifest, name));
        Extensions::open(&folder).unwrap().install(package).unwrap();
    }
    for package in packages {
        let package = std::io::Cursor::new(package.clone());
        Extensions::open(&folder).unwrap().install(package).unwrap();
    }
    let instrument = Instrument::new(
        &SimulatorConfig {
            gpu: false,
            sensor: SensorSize::Tiny,
            ..SimulatorConfig::default()
        },
        &ObjectivesConfig::default(),
    );
    let instrument = Arc::new(instrument.unwrap());
    let options = Options {
        workflow_grace: grace,
        ..Options::default()
    };
    let service = build_from(instrument.clone(), roots, options).unwrap();
    let (jobs, store) = (service.jobs().clone(), service.store().clone());
    store.create_project("p").unwrap();
    let client = TestClient::start(service.into_inner()).await.unwrap();
    Bench {
        client,
        instrument,
        jobs,
        store,
    }
}

impl Bench {
    /// How a run of `workflow` is answered.
    async fn run(&self, workflow: &str, parameters: Value) -> Value {
        let body = json!({ "workflow": workflow, "parameters": parameters });
        invoke(&self.client, "/workflows/run", body).await
    }

    /// The job of a run of `fixture.does`, doing `what`: its ID.
    async fn does(&self, what: Value) -> String {
        let answer = self.run("fixture.does", what).await;
        answer["output"]["id"]
            .as_str()
            .unwrap_or_else(|| panic!("{answer}"))
            .to_owned()
    }

    /// Waits, for up to a minute, until job `id` is as `is` says: it.
    async fn until(&self, id: &str, is: impl Fn(&Job) -> bool) -> Job {
        for _ in 0..6_000 {
            let job = self.jobs.get(id).unwrap();
            if is(&job) {
                return job;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("{:?}", self.jobs.get(id));
    }
}

fn log(job: &Value) -> Vec<&str> {
    let lines = job["log"].as_array().unwrap();
    lines.iter().map(|l| l["text"].as_str().unwrap()).collect()
}

fn running(job: &Job) -> bool {
    job.state == tetera_jobs::JobState::Running
}

const LONG: Duration = Duration::from_secs(60);

#[tokio::test(flavor = "multi_thread")]
async fn the_catalogue_says_each_workflow_its_parameters_and_its_extension() {
    let scratch = Scratch::new();
    let b = bench(&scratch, LONG).await;
    let catalogue = b.client.get("/workflows/catalogue").await.json();
    let found = catalogue.as_array().unwrap();
    let ids: Vec<_> = found.iter().map(|w| w["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["fixture.does", "samples.spiral_scan"], "{catalogue}");
    let spiral = &found[1];
    assert_eq!(
        spiral["summary"],
        "Takes frames along a spiral from where the stage is, into a dataset."
    );
    assert_eq!(
        spiral["extension"],
        json!({ "id": "org.tetera.samples.spiral-scan", "version": "0.2.0" })
    );
    let required = &spiral["parameters"]["required"];
    assert_eq!(required, &json!(["project", "name", "frames"]));
    b.client.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_it_cant_run_is_refused_before_a_job() {
    let scratch = Scratch::new();
    let b = bench(&scratch, LONG).await;
    let spiral = |frames: i64| json!({ "project": "p", "name": "n", "frames": frames });
    for (workflow, parameters, kind, said) in [
        (
            "none.such",
            json!({}),
            "not_found",
            "there is no workflow `none.such`",
        ),
        (
            "samples.spiral_scan",
            spiral(0),
            "invalid_argument",
            "its frames are from 1 to 10000, not 0",
        ),
        (
            "samples.spiral_scan",
            spiral(-1),
            "invalid_argument",
            "its parameters don't parse",
        ),
        (
            "samples.spiral_scan",
            json!({}),
            "invalid_argument",
            "missing field `project`",
        ),
        (
            "fixture.does",
            json!({ "does": "tour", "x": -1.0 }),
            "invalid_argument",
            "x is 0 or more, not -1",
        ),
    ] {
        let answer = b.run(workflow, parameters).await;
        assert_eq!(answer["status"], "error", "{answer}");
        let why = answer["error"].to_string();
        assert!(why.contains(kind) && why.contains(said), "{why}: {said}");
    }
    // Without any parameters, as with none.
    let body = json!({ "workflow": "samples.spiral_scan" });
    let answer = invoke(&b.client, "/workflows/run", body).await;
    let why = answer["error"].to_string();
    assert!(why.contains("missing field `project`"), "{why}");
    assert_eq!(b.jobs.recent(10).unwrap(), [], "no job was made");
    b.client.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_spiral_is_a_job_into_a_dataset_and_the_live_view_goes_on() {
    let _cpu = CPU.write().await;
    let scratch = Scratch::new();
    let b = bench(&scratch, LONG).await;
    invoke(&b.client, "/camera/start_streaming", json!({})).await;
    let live = b.instrument.camera.config();
    let here = b.client.get("/stage/position").await.json();
    let spiral = json!({ "project": "p", "name": "a spiral", "frames": 5, "spacing_um": 8.0 });
    let answer = b.run("samples.spiral_scan", spiral.clone()).await;
    let job = &answer["output"];
    assert_eq!(
        (&job["name"], &job["kind"]),
        (&json!("workflow samples.spiral_scan"), &json!("hardware")),
        "{answer}"
    );
    let job = ended(&b.client, job["id"].as_str().unwrap()).await;
    assert_eq!(job["state"], "succeeded", "{job}");
    assert_eq!(
        (&job["progress"], &job["message"]),
        (&json!(1.0), &json!("back to the middle"))
    );
    let dataset = &job["result"]["datasets"][0];
    let id = dataset["id"].as_str().unwrap();
    let mut result = job["result"]["result"].clone();
    let adds = result["add_ms"].take();
    assert!(adds["median"].as_f64().unwrap() <= adds["longest"].as_f64().unwrap());
    assert_eq!(
        result,
        json!({ "dataset": id, "frames": 5, "spacing_um": 8.0, "add_ms": null })
    );
    assert!(job["result"]["seconds"].as_f64().unwrap() > 0.0);
    assert_eq!(log(&job)[0], format!("dataset {id} in p: 5 frames"));
    assert!(
        log(&job)[1].starts_with("`samples.spiral_scan` ended in "),
        "{job}"
    );
    // Each frame where the spiral goes, from the middle out; the stage back in it.
    let read = b.store.read(id).unwrap();
    let metadata = read.metadata();
    assert!(dataset["complete"].as_bool().unwrap());
    let instrument = &metadata.spec.instrument;
    assert!(
        instrument
            .to_string()
            .contains("org.tetera.samples.spiral-scan"),
        "{instrument}"
    );
    // Each frame named, and the spiral kept as the plan (P3.04a).
    let names: Vec<_> = (0..5).map(|i| metadata.name(i).unwrap()).collect();
    assert_eq!(
        names,
        ["point 1", "point 2", "point 3", "point 4", "point 5"]
    );
    let plan = &instrument["plan"];
    assert_eq!(
        (&plan["kind"], &plan["spacing_um"]),
        (&json!("spiral"), &json!(8.0))
    );
    let centre = ["x", "y", "z"].map(|axis| here[axis].clone());
    assert_eq!(plan["centre"], json!(centre), "{plan}");
    let at: Vec<[f64; 2]> = metadata
        .frames
        .iter()
        .map(|f| f.position.unwrap())
        .map(|p| [p.x.um(), p.y.um()])
        .collect();
    let centre = ["x", "y"].map(|axis| here[axis].as_f64().unwrap());
    let due = [
        [0.0, 0.0],
        [-4.06, -0.21],
        [0.11, -6.02],
        [6.94, -2.85],
        [7.30, 4.81],
    ];
    assert_eq!(at.len(), due.len());
    for (at, due) in at.iter().zip(due) {
        let off = [0, 1].map(|axis| at[axis] - centre[axis] - due[axis]);
        assert!(
            off[0].hypot(off[1]) < 0.5,
            "{at:?}, from {centre:?}: {due:?}"
        );
    }
    let now = b.client.get("/stage/position").await.json();
    for axis in ["x", "y", "z"] {
        let off = now[axis].as_f64().unwrap() - here[axis].as_f64().unwrap();
        assert!(off.abs() < 0.5, "{here} and {now}");
    }
    assert!(b.instrument.camera.is_streaming());
    assert_eq!(b.instrument.camera.config(), live);
    // The live view's frames still reach the camera Thing.
    // Spaced, when it isn't said, by the frame's shorter side: 72 of the 2.4 µm pixels at 20×.
    let one = json!({ "project": "p", "name": "one", "frames": 1 });
    let one = b.run("samples.spiral_scan", one).await;
    let one = ended(&b.client, one["output"]["id"].as_str().unwrap()).await;
    let spacing = one["result"]["result"]["spacing_um"].as_f64().unwrap();
    assert!((spacing - 0.9 * 8.64).abs() < 1e-9, "{one}");
    let frames = async || {
        let frames = b.client.get("/camera/frames").await.json();
        frames["delivered"].as_u64().unwrap()
    };
    let before = frames().await;
    let until = Instant::now() + LONG;
    while frames().await <= before && Instant::now() < until {
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(frames().await > before);
    b.client.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_waits_for_the_hardware_jobs_before_it() {
    let scratch = Scratch::new();
    let b = bench(&scratch, LONG).await;
    let (go, gone) = std::sync::mpsc::channel::<()>();
    let first = b.jobs.submit(JobKind::Hardware, "first", 0, move |_| {
        let _ = gone.recv_timeout(LONG);
        Ok(json!(null))
    });
    let first = first.unwrap();
    b.until(&first, running).await;
    let second = b.does(json!({ "does": "nothing" })).await;
    let queued = b.jobs.get(&second).unwrap();
    assert_eq!(queued.state, tetera_jobs::JobState::Queued);
    go.send(()).unwrap();
    let second = ended(&b.client, &second).await;
    assert_eq!(second["state"], "succeeded", "{second}");
    assert_eq!(second["result"]["result"], json!({ "did": "nothing" }));
    let (first, second) = (b.jobs.get(&first).unwrap(), second["started"].clone());
    assert!(serde_json::to_value(first.finished).unwrap().as_str() <= second.as_str());
    b.client.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cancel_stops_a_spiral_and_its_frames_are_kept() {
    let _cpu = CPU.write().await;
    let scratch = Scratch::new();
    let b = bench(&scratch, LONG).await;
    let spiral = json!({ "project": "p", "name": "a long spiral", "frames": 5_000 });
    let answer = b.run("samples.spiral_scan", spiral).await;
    let id = answer["output"]["id"].as_str().unwrap();
    let job = b.until(id, |job| job.message == "frame 4 of 5000").await;
    assert_eq!(job.progress, 3.0 / 5_000.0);
    let told = Instant::now();
    invoke(&b.client, "/jobs/cancel", json!({ "id": id })).await;
    // Timed until its frames are kept. The camera is put back after, once it has finished its
    // frame, which a busy CPU draws slowly.
    b.until(id, |job| !job.log.is_empty()).await;
    let took = told.elapsed();
    assert!(took < Duration::from_secs(1), "{took:?}");
    let job = ended(&b.client, id).await;
    assert_eq!(job["state"], "cancelled", "{job}");
    assert!(b.instrument.stage.reading().unwrap().state.is_still());
    assert!(!b.instrument.camera.is_streaming());
    // It says what it kept, and nothing of going on.
    let [kept] = log(&job)[..] else {
        panic!("{job}")
    };
    let dataset = kept.split(' ').nth(1).unwrap();
    let frames = b.store.read(dataset).unwrap().metadata().frames.len();
    assert!((3..10).contains(&frames), "{frames}");
    b.client.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_that_ignores_a_cancel_is_reported_in_its_jobs_log() {
    let scratch = Scratch::new();
    let b = bench(&scratch, Duration::from_millis(20)).await;
    let id = b.does(json!({ "does": "lingers", "ms": 3_000 })).await;
    b.until(&id, running).await;
    invoke(&b.client, "/jobs/cancel", json!({ "id": id })).await;
    // Said while it goes on.
    let job = b.until(&id, |job| !job.log.is_empty()).await;
    assert!(running(&job), "{job:?}");
    let job = ended(&b.client, &id).await;
    assert_eq!(job["state"], "cancelled", "{job}");
    assert_eq!(
        log(&job),
        [
            "`fixture.does` still runs, 0.0 s after it was cancelled; the instrument's next jobs wait for it"
        ]
    );
    b.client.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_that_goes_wrong_fails_its_job_and_the_next_runs() {
    let scratch = Scratch::new();
    let b = bench(&scratch, LONG).await;
    for (does, said) in [
        ("fails", "`fixture.does` failed: it is meant to fail"),
        ("panics", "panicked: a fixture's workflow panics"),
        (
            "fibs",
            "`fixture.does` says it was cancelled, and it wasn't",
        ),
    ] {
        let id = b.does(json!({ "does": does })).await;
        let job = ended(&b.client, &id).await;
        assert_eq!(job["state"], "failed", "{job}");
        assert!(job["error"].as_str().unwrap().contains(said), "{job}");
    }
    let id = b.does(json!({ "does": "nothing" })).await;
    assert_eq!(ended(&b.client, &id).await["state"], "succeeded");
    b.client.stop().await;
}

/// The Python sample's package, each file's text edited.
fn python(edit: impl Fn(&str, String) -> String) -> Vec<u8> {
    let folder = libraries::workspace().join("extensions/samples/python/ext-py-spiral-scan");
    let mut writer = Writer::new();
    for name in [
        "manifest.toml",
        "pyproject.toml",
        "uv.lock",
        "spiral_scan.py",
    ] {
        let text = std::fs::read_to_string(folder.join(name)).unwrap();
        writer.file(name, edit(name, text).as_bytes()).unwrap();
    }
    writer.finish().unwrap()
}

/// A workflow that takes no notice of a cancel.
const STUBBORN: &str = r#"
import time
from tetera_ext import workflow

@workflow("samples.py_stubborn", "Never ends.")
def stubborn(instrument):
    instrument.progress(0.5, "begun")
    time.sleep(60)
"#;

#[tokio::test(flavor = "multi_thread")]
async fn a_python_workflow_is_a_job_and_one_that_wont_stop_is_stopped() {
    if !std::env::var("TETERA_PYTHON").is_ok_and(|v| v == "1") {
        eprintln!("skipped: set TETERA_PYTHON=1 to run Python tests");
        return;
    }
    let _cpu = CPU.write().await;
    let scratch = Scratch::new();
    let stubborn = python(|name, text| match name {
        "manifest.toml" => text
            .replace("py-spiral-scan", "py-stubborn")
            .replace("samples.py_spiral_scan", "samples.py_stubborn"),
        "spiral_scan.py" => STUBBORN.to_owned(),
        _ => text,
    });
    let packages = [python(|_, text| text), stubborn];
    let b = bench_with(&scratch, Duration::from_millis(100), &packages).await;
    let catalogue = b.client.get("/workflows/catalogue").await.json();
    let last = &catalogue.as_array().unwrap()[2..];
    let ids: Vec<_> = last.iter().map(|w| w["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["samples.py_spiral_scan", "samples.py_stubborn"]);

    let spiral = |frames: i64| json!({ "project": "p", "name": "a spiral", "frames": frames });
    let answer = b.run("samples.py_spiral_scan", spiral(0)).await;
    let why = answer["error"].to_string();
    assert!(
        why.contains("invalid_argument") && why.contains("`frames` is between 1 and 10000"),
        "{why}"
    );
    let answer = b.run("samples.py_spiral_scan", spiral(3)).await;
    let job = ended(&b.client, answer["output"]["id"].as_str().unwrap()).await;
    assert_eq!(job["state"], "succeeded", "{job}");
    let dataset = job["result"]["datasets"][0]["id"].as_str().unwrap();
    let frames = b.store.read(dataset).unwrap().metadata().frames.len();
    assert_eq!(frames, 3);

    let answer = b.run("samples.py_stubborn", json!({})).await;
    let id = answer["output"]["id"].as_str().unwrap();
    b.until(id, |job| job.message == "begun").await;
    invoke(&b.client, "/jobs/cancel", json!({ "id": id })).await;
    let job = ended(&b.client, id).await;
    assert_eq!(job["state"], "cancelled", "{job}");
    let why = job["error"].as_str().unwrap();
    assert!(
        why.ends_with("was cancelled, and was stopped: it still ran 0.1 s later"),
        "{why}"
    );
    assert_eq!(log(&job), [""; 0], "it isn't said to go on");
    // The instrument is free for the next.
    let next = b.does(json!({ "does": "nothing" })).await;
    assert_eq!(ended(&b.client, &next).await["state"], "succeeded");
    b.client.stop().await;
}

/// `ext-fixture-reader`'s manifest: it doesn't ask for the instrument, and its workflow reads
/// saved datasets (P3.02a).
const READER: &str = r#"id = "org.example.reader"
name = "Reader"
publisher = "Example"
version = "0.1.0"
license = "MIT"
description = "A workflow that reads saved datasets."
extension-api = "^1.1"
kind = "rust"

[provides]
workflows = ["fixture.reads"]

[rust]
library = "lib/libext_fixture_reader.so"
"#;

/// A saved scan of three frames in `store`, frame `k` at (10 k, 20 k, 30) µm: its ID.
fn scan(store: &Store) -> String {
    use tetera_core::frame::format::{BayerPattern, PixelFormat};
    use tetera_core::frame::meta::FrameMeta;
    use tetera_core::{StagePos, Um};
    let spec = tetera_store::DatasetSpec {
        name: "scan".into(),
        kind: "scan".into(),
        format: PixelFormat::Bayer16 {
            pattern: BayerPattern::Rggb,
            significant_bits: 12,
        },
        width: 4,
        height: 2,
        frames: 3,
        pixel_size_um: 0.65,
        interval_s: 0.0,
        z_step_um: None,
        instrument: json!({}),
    };
    let mut writer = store.create_dataset("p", spec).unwrap();
    for k in 0..3_u16 {
        let at = f64::from(k);
        let meta = FrameMeta {
            position: Some(StagePos::new(Um(10.0 * at), Um(20.0 * at), Um(30.0))),
            ..FrameMeta::default()
        };
        let samples = tetera_store::Samples::U16(vec![k; 8]);
        writer.append_samples(samples, meta).unwrap();
    }
    writer.finish().unwrap().id
}

/// A hardware job that holds the instrument until it is let go: its ID, and what lets it go.
fn holding(b: &Bench) -> (String, std::sync::mpsc::Sender<()>) {
    let (go, gone) = std::sync::mpsc::channel::<()>();
    let id = b.jobs.submit(JobKind::Hardware, "holds", 0, move |_| {
        let _ = gone.recv_timeout(LONG);
        Ok(json!(null))
    });
    (id.unwrap(), go)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_workflow_without_the_instrument_reads_a_scan_while_a_hardware_job_runs() {
    let scratch = Scratch::new();
    let b = bench_with(&scratch, LONG, &[package(READER, "ext-fixture-reader")]).await;
    let scan = scan(&b.store);
    let (hardware, go) = holding(&b);
    b.until(&hardware, running).await;
    // It doesn't wait for the hardware job: it ends while that one still runs.
    let reads = json!({ "does": "reads", "dataset": scan, "table": true });
    let answer = b.run("fixture.reads", reads).await;
    let id = answer["output"]["id"]
        .as_str()
        .unwrap_or_else(|| panic!("{answer}"));
    assert_eq!(b.jobs.get(id).unwrap().kind, JobKind::Compute);
    let job = ended(&b.client, id).await;
    assert_eq!(job["state"], "succeeded", "{job}");
    assert_eq!(
        b.jobs.get(&hardware).unwrap().state,
        tetera_jobs::JobState::Running
    );
    let result = &job["result"]["result"];
    let at = json!([[0.0, 0.0, 30.0], [10.0, 20.0, 30.0], [20.0, 40.0, 30.0]]);
    assert_eq!(result["positions"], at, "{job}");
    assert_eq!(result["sums"], json!([0, 8, 16]));
    assert_eq!(job["result"]["datasets"], json!([]));
    // Its table is kept with the scan.
    let kept = b.store.artifacts(&scan).unwrap();
    assert_eq!(
        kept.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(),
        ["positions"]
    );
    go.send(()).unwrap();
    b.client.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn two_workflows_without_the_instrument_run_at_once_and_neither_may_move_it() {
    let scratch = Scratch::new();
    let b = bench_with(&scratch, LONG, &[package(READER, "ext-fixture-reader")]).await;
    let (hardware, go) = holding(&b);
    b.until(&hardware, running).await;
    let id = |answer: Value| answer["output"]["id"].as_str().unwrap().to_owned();
    // One that tries to move the stage is refused, and the stage stays where it was.
    let before = b.instrument.stage.reading().unwrap().position;
    let moves = id(b.run("fixture.reads", json!({ "does": "moves" })).await);
    let job = ended(&b.client, &moves).await;
    assert_eq!(job["state"], "failed", "{job}");
    let why = job["error"].as_str().unwrap();
    assert!(why.contains("the instrument isn't lent"), "{why}");
    assert_eq!(b.instrument.stage.reading().unwrap().position, before);
    // Two at once, while the hardware job runs.
    let first = id(b.run("fixture.reads", json!({ "does": "waits" })).await);
    let second = id(b.run("fixture.reads", json!({ "does": "waits" })).await);
    b.until(&first, running).await;
    b.until(&second, running).await;
    assert_eq!(
        b.jobs.get(&first).unwrap().state,
        tetera_jobs::JobState::Running
    );
    assert_eq!(
        b.jobs.get(&hardware).unwrap().state,
        tetera_jobs::JobState::Running
    );
    for waiting in [&first, &second] {
        invoke(&b.client, "/jobs/cancel", json!({ "id": waiting })).await;
        let job = ended(&b.client, waiting).await;
        assert_eq!(job["state"], "cancelled", "{job}");
    }
    go.send(()).unwrap();
    b.client.stop().await;
}

/// The Python reader's package (P3.02a′): its manifest and code, with `ext-py-spiral-scan`'s
/// `pyproject.toml` and `uv.lock`, as it too needs only NumPy. It doesn't ask for the
/// instrument either.
fn python_reader() -> Vec<u8> {
    let sample = libraries::workspace().join("extensions/samples/python/ext-py-spiral-scan");
    let mut writer = Writer::new();
    writer
        .file(
            "manifest.toml",
            include_bytes!("../../examples/python/manifest.toml"),
        )
        .unwrap()
        .file(
            "reader.py",
            include_bytes!("../../examples/python/reader.py"),
        )
        .unwrap();
    for name in ["pyproject.toml", "uv.lock"] {
        let text = std::fs::read(sample.join(name)).unwrap();
        writer.file(name, &text).unwrap();
    }
    writer.finish().unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_python_and_a_rust_workflow_without_the_instrument_run_at_once_beside_a_hardware_job() {
    if !std::env::var("TETERA_PYTHON").is_ok_and(|v| v == "1") {
        eprintln!("skipped: set TETERA_PYTHON=1 to run Python tests");
        return;
    }
    let _cpu = CPU.write().await;
    let scratch = Scratch::new();
    let packages = [package(READER, "ext-fixture-reader"), python_reader()];
    let b = bench_with(&scratch, LONG, &packages).await;
    let scan = scan(&b.store);
    let (hardware, go) = holding(&b);
    b.until(&hardware, running).await;
    let id = |answer: Value| {
        let id = answer["output"]["id"].as_str();
        id.unwrap_or_else(|| panic!("{answer}")).to_owned()
    };
    // The Python one may not move the stage either.
    let before = b.instrument.stage.reading().unwrap().position;
    let moves = id(b.run("fixture.py_reads", json!({ "does": "moves" })).await);
    let job = ended(&b.client, &moves).await;
    assert_eq!(job["state"], "failed", "{job}");
    let why = job["error"].as_str().unwrap();
    assert!(why.contains("the instrument isn't lent"), "{why}");
    assert_eq!(b.instrument.stage.reading().unwrap().position, before);
    // A frame past the end is refused, and the Python workflow is told why.
    let past = json!({ "does": "frame", "dataset": scan, "index": 3 });
    let job = ended(&b.client, &id(b.run("fixture.py_reads", past).await)).await;
    assert_eq!(job["state"], "failed", "{job}");
    let why = job["error"].as_str().unwrap();
    let said = format!("InstrumentError: dataset {scan} has 3 frames: there is no frame 3");
    assert!(why.contains(&said), "{why}");
    // The Rust one waits, so that the two run at once.
    let rust = id(b.run("fixture.reads", json!({ "does": "waits" })).await);
    b.until(&rust, running).await;
    let reads = json!({ "dataset": scan, "table": true });
    let python = id(b.run("fixture.py_reads", reads).await);
    assert_eq!(b.jobs.get(&python).unwrap().kind, JobKind::Compute);
    let job = ended(&b.client, &python).await;
    assert_eq!(job["state"], "succeeded", "{job}");
    for still in [&rust, &hardware] {
        let state = b.jobs.get(still).unwrap().state;
        assert_eq!(state, tetera_jobs::JobState::Running, "{still}");
    }
    let result = &job["result"]["result"];
    let at = json!([[0.0, 0.0, 30.0], [10.0, 20.0, 30.0], [20.0, 40.0, 30.0]]);
    assert_eq!(result["positions"], at, "{job}");
    assert_eq!(result["sums"], json!([0, 8, 16]));
    assert_eq!(result["bayer"], "RGGB");
    // Its table is kept with the scan it names.
    let kept = b.store.artifacts(&scan).unwrap();
    let names: Vec<&str> = kept.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["positions, from Python"]);
    invoke(&b.client, "/jobs/cancel", json!({ "id": rust })).await;
    assert_eq!(ended(&b.client, &rust).await["state"], "cancelled");
    go.send(()).unwrap();
    b.client.stop().await;
}
