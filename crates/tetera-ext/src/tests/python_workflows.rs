//! Python workflows: each of the instrument's calls from Python, frames lent and freed, the
//! permission, cancelling, what goes wrong, and the two spiral scans at the same positions.

use super::libraries::{library, workspace};
use super::process::{interpreter, logged};
use super::workflows::{Cancelling, Pretend};
use super::{Scratch, python, python_or_skip};
use crate::loader::load_library;
use crate::worker::work::Watched;
use crate::worker::{Launch, Python, PythonExtension, Supervised, sdk};
use crate::workflows::{Answer, GRACE, Instrument, Run};
use crate::{Data, ExtensionWorkflow, Extensions, Manifest};
use serde_json::{Value as Json, json};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use tetera_core::{Error, ErrorKind, Result};
use tetera_ext_sdk::instrument::*;

/// So that a test that goes wrong fails, and doesn't hang.
const LONG: Duration = Duration::from_secs(60);

const ID: &str = "sample.does";

/// A workflow that does as its parameters say, and a node.
const CODE: &str = r#"
import ctypes, os, sys, time
from typing import Annotated
from tetera_ext import Between, Cancelled, Instrument, InstrumentError, node, workflow

@node("sample.pid", "Its process's number.")
def pid() -> float:
    return os.getpid()

def tour(instrument, x):
    state = instrument.state()
    instrument.progress(0.25, "moving")
    moved = instrument.move_to(x, state.position.y, state.position.z)
    light = instrument.light("white", on=True, intensity=0.5)
    camera = instrument.camera(exposure_ms=4)
    try:
        instrument.snap("missing")
    except InstrumentError as e:
        refused = str(e)
    instrument.dataset("p", "d", frames=2)
    raw, seen = instrument.snap(), instrument.snap("view", settle_ms=0)
    added = instrument.add(raw)
    focused = instrument.autofocus()
    made = instrument.finish()
    return {
        "state": [state.position, state.objective.name, state.lights[0].channel, state.field],
        "moved": moved,
        "light": [light.channel, light.on, light.intensity, light.colour_temperature_k],
        "camera": [camera.exposure_ms, camera.gain],
        "refused": refused,
        "added": added,
        "raw": [raw.image.sites.tolist(), raw.image.tile, raw.image.bits],
        "seen": [seen.image.tolist(), str(seen.image.dtype)],
        "at": raw.position,
        "numbers": seen.numbers,
        "focused": [focused.z, focused.why],
        "made": [made.id, made.frames],
    }

def lent():
    "The frames' memory that is mapped here, and how much of it the host has given up."
    with open("/proc/self/maps") as maps:
        names = [line for line in maps if "/dev/shm/tetera-" in line]
    return [len(names), sum("(deleted)" in name for name in names)]

def frames(instrument, count, kept):
    held, total = [], 0
    for _ in range(count):
        frame = instrument.snap()
        total += int(frame.image.sites.sum())
        held = (held + [frame])[-kept:] if kept else []
    del frame
    first = held[0].image.sites if held else None
    held = held[1:]
    instrument.progress(1, "done")
    return {
        "total": total,
        "first": None if first is None else first.sum().item(),
        "held": [f.image.sites.sum().item() for f in held],
        "lent": lent(),
    }

def reads(instrument, count):
    "Reads saved dataset d1, then holds `count` of its frames at once."
    about = instrument.dataset_info("d1")
    sums, positions = [], []
    for index in range(about.frames):
        with instrument.read_frame("d1", index) as frame:
            sums.append(int(frame.image.sites.sum()))
            positions.append(list(frame.position))
        instrument.progress((index + 1) / about.frames, "reading")
    try:
        instrument.read_frame("d1", about.frames)
    except InstrumentError as e:
        past = str(e)
    held = [instrument.read_frame("d1", 0) for _ in range(count)]
    return {
        "about": [about.frames, about.bayer, about.bits, [p.time_ms for p in about.each]],
        "sums": sums,
        "positions": positions,
        "past": past,
        "held": len(held),
    }

@workflow("sample.does", "Does as its parameters say.")
def does(
    instrument: Instrument,
    *,
    what: str,
    x: Annotated[float, Between(0, 1000)] = 0.0,
    count: int = 0,
    kept: int = 0,
):
    if what == "tour":
        return tour(instrument, x)
    if what == "frames":
        return frames(instrument, count, kept)
    if what == "nothing":
        return {"did": "nothing"}
    if what == "reads":
        return reads(instrument, count)
    if what == "misses":
        return instrument.dataset_info("d2")
    if what == "pid":
        instrument.snap("pid")
        return os.getpid()
    if what == "fails":
        raise ValueError("no good")
    if what == "fibs":
        raise Cancelled
    if what == "unsayable":
        return instrument
    if what == "dies":
        instrument.state()
        print("its last words", file=sys.stderr, flush=True)
        os._exit(7)
    if what == "asks":
        instrument._channel.ask("output", index=0, frame={
            "format": "image", "width": 1, "height": 1, "channels": 1, "sample": "u8"})
    if what == "flies":
        instrument._ask("fly")
    if what == "frozen":
        # With Python's lock held, so that no thread of it runs.
        ctypes.PyDLL(None).sleep(60)
        return "thawed"
    if what == "computes":
        end = time.monotonic() + x
        while time.monotonic() < end:
            pass
        return {"computed": True}
    if what == "sleeps":
        instrument.progress(0.5, str(os.getpid()))
        time.sleep(60)
        return "woken"
    if what == "deaf":
        for _ in range(6_000):
            try:
                instrument.progress(0.5, str(os.getpid()))
            except Cancelled:
                time.sleep(0.01)
        return "ended"
    if what == "late":
        # Goes on for a while after it was told.
        try:
            for _ in range(2000):
                instrument.progress(0.5, "")
        except Cancelled:
            time.sleep(0.5)
            raise
    # If a cancel doesn't reach it, it ends, and its test fails.
    for _ in range(2000):
        try:
            instrument.progress(0.5, "moving")
        except Exception:
            print("stopped a cancel", flush=True)
        except Cancelled:
            if what == "glosses":
                return "all is well"
            raise
    raise RuntimeError("a cancel never came")
"#;

/// The manifest of extension `id`, which provides [`CODE`]'s workflow and node, its permissions
/// as given.
fn fixture(id: &str, permissions: &str) -> Manifest {
    let text = std::fs::read_to_string(spiral().join("manifest.toml")).unwrap();
    let text = text
        .replace("org.tetera.samples.py-spiral-scan", id)
        .replace("samples.py_spiral_scan", ID)
        .replace("[provides]", "[provides]\nnodes = [\"sample.pid\"]")
        .replace("\"spiral_scan\"", "\"sample\"")
        .replace("permissions = [\"instrument\"]", permissions);
    Manifest::parse(&text).unwrap()
}

const NAMED: &str = "permissions = [\"instrument\"]";

/// The extension in `folder`, described as at an install.
fn extension(
    scratch: &Scratch,
    folder: PathBuf,
    manifest: Manifest,
    entry: &str,
) -> Arc<Supervised> {
    let sdk = scratch.0.join("sdk");
    sdk::write(&sdk).unwrap();
    let launch = Launch {
        id: manifest.id.clone(),
        python: interpreter(),
        folder,
        entry: entry.into(),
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

/// [`CODE`]'s extension.
fn sample(scratch: &Scratch, permissions: &str) -> Arc<Supervised> {
    named(scratch, "org.example.python", permissions)
}

fn named(scratch: &Scratch, id: &str, permissions: &str) -> Arc<Supervised> {
    let folder = scratch.0.join("package");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("sample.py"), CODE).unwrap();
    extension(scratch, folder, fixture(id, permissions), "sample")
}

/// Runs workflow `id` on `pretend`: its result, and how often it was said to be overdue.
fn run_for(
    worker: &Supervised,
    id: &str,
    params: Json,
    pretend: &mut Pretend,
    grace: Duration,
) -> (Result<Json>, usize) {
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
    let result = worker.work(id, &params, run);
    (result, overdue.into_inner())
}

fn run(worker: &Supervised, params: Json, pretend: &mut Pretend) -> Result<Json> {
    run_for(worker, ID, params, pretend, GRACE).0
}

/// Its error's message, which must be of `kind`.
fn fails(result: Result<Json>, kind: ErrorKind) -> String {
    let why = result.unwrap_err();
    assert_eq!(why.kind(), kind, "{why:?}");
    why.message().to_owned()
}

#[test]
fn each_call_reaches_the_instrument_and_its_answer_the_workflow() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = sample(&scratch, NAMED);
    let mut pretend = Pretend::default();
    let result = run(&worker, json!({ "what": "tour", "x": 40 }), &mut pretend).unwrap();
    assert_eq!(
        result,
        json!({
            "state": [[1.0, 2.0, 3.0], "10x", "white", [1310.0, 870.0]],
            "moved": [40.0, 2.0, 3.0],
            "light": ["white", true, 0.5, null],
            "camera": [4.0, null],
            "refused": "there is no recipe `missing`",
            "added": 1,
            "raw": [[[1, 1, 1, 1], [1, 1, 1, 1]], "rggb", 12],
            "seen": [[[60_000]], "uint16"],
            "at": [1.0, 2.0, 3.0],
            "numbers": { "mean": 2.5 },
            "focused": [7.5, null],
            "made": ["d1", 1],
        })
    );
    let asked: Vec<&str> = pretend.asked.iter().map(name).collect();
    assert_eq!(
        asked,
        [
            "state",
            "progress",
            "move",
            "light",
            "camera",
            "snap",
            "dataset",
            "snap",
            "snap",
            "add",
            "autofocus",
            "finish"
        ]
    );
    let Request::Snap(Snap { recipe, settle_ms }) = &pretend.asked[8] else {
        panic!("{:?}", pretend.asked)
    };
    assert_eq!((recipe.as_deref(), *settle_ms), (Some("view"), Some(0.0)));
    let name = None;
    assert_eq!(pretend.asked[9], Request::Add { frame: 1, name });
}

/// A call's name.
pub(super) fn name(request: &Request) -> &'static str {
    match request {
        Request::State => "state",
        Request::Move { .. } => "move",
        Request::Light(_) => "light",
        Request::Camera(_) => "camera",
        Request::Snap(_) => "snap",
        Request::Release { .. } => "release",
        Request::Autofocus(_) => "autofocus",
        Request::Dataset(_) => "dataset",
        Request::Add { .. } => "add",
        Request::Finish => "finish",
        Request::Progress { .. } => "progress",
        Request::DatasetInfo { .. } => "dataset_info",
        Request::ReadFrame { .. } => "read_frame",
    }
}

#[test]
fn frames_are_lent_until_they_go_and_only_so_many() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = sample(&scratch, NAMED);
    let frames = |count: u64, kept: u64, pretend: &mut Pretend| {
        let params = json!({ "what": "frames", "count": count, "kept": kept });
        run(&worker, params, pretend)
    };
    let mut pretend = Pretend::default();
    // Frame n's samples are all n. Of the last three, the first's array is kept after the frame
    // went: its memory is the worker's alone by then, and unchanged.
    let total: u64 = (1..=30).map(|n| n * 8).sum();
    assert_eq!(
        frames(30, 3, &mut pretend).unwrap(),
        json!({ "total": total, "first": 28 * 8, "held": [29 * 8, 30 * 8], "lent": [3, 1] })
    );
    assert_eq!((&pretend.out[..], pretend.most_out), (&[29, 30][..], 4));
    frames(8, 8, &mut Pretend::default()).unwrap();
    let mut pretend = Pretend::default();
    let why = fails(frames(9, 9, &mut pretend), ErrorKind::Internal);
    assert!(
        why.contains("`sample.does` failed: InstrumentError: 8 frames are lent already"),
        "{why}"
    );
    assert_eq!(pretend.most_out, MAX_FRAMES);
}

#[test]
fn without_the_permission_the_instrument_isnt_lent() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = sample(&scratch, "");
    let mut pretend = Pretend::default();
    let tour = run(&worker, json!({ "what": "tour" }), &mut pretend);
    let why = fails(tour, ErrorKind::Internal);
    assert!(
        why.contains("the manifest doesn't name the `instrument` permission"),
        "{why}"
    );
    assert_eq!(pretend.asked, []);
    // It runs, if it needs none.
    assert_eq!(
        run(&worker, json!({ "what": "nothing" }), &mut pretend).unwrap(),
        json!({ "did": "nothing" })
    );
}

#[test]
fn without_the_permission_a_python_workflow_still_reads_saved_datasets() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = sample(&scratch, "");
    let mut pretend = Pretend::default();
    let read = run(
        &worker,
        json!({ "what": "reads", "count": 8 }),
        &mut pretend,
    )
    .unwrap();
    assert_eq!(read["about"], json!([3, "RGGB", 12, [0.0, 0.0, 0.0]]));
    // Each frame read is lent, then freed: its samples are its number.
    assert_eq!(read["sums"], json!([8, 16, 24]));
    let at = json!([1.0, 2.0, 3.0]);
    assert_eq!(read["positions"], json!([at, at, at]));
    assert_eq!(read["past"], "there is no frame 3 of 3");
    assert_eq!((read["held"].as_u64(), pretend.most_out), (Some(8), 8));
    let calls: Vec<&str> = pretend.asked.iter().map(name).collect();
    let each = ["read_frame", "release", "progress"];
    let wanted: Vec<&str> = std::iter::once("dataset_info")
        .chain(each.iter().copied().cycle().take(9))
        .chain(["read_frame"])
        .collect();
    assert_eq!(calls[..11], wanted);
    // A ninth frame at once is refused, and so are a missing dataset and the microscope.
    let mut pretend = Pretend::default();
    let nine = run(
        &worker,
        json!({ "what": "reads", "count": 9 }),
        &mut pretend,
    );
    let why = fails(nine, ErrorKind::Internal);
    assert!(
        why.contains("InstrumentError: 8 frames are lent already"),
        "{why}"
    );
    let misses = run(&worker, json!({ "what": "misses" }), &mut pretend);
    let why = fails(misses, ErrorKind::Internal);
    assert!(
        why.contains("InstrumentError: there is no dataset d2"),
        "{why}"
    );
    let tour = run(&worker, json!({ "what": "tour" }), &mut pretend);
    let why = fails(tour, ErrorKind::Internal);
    assert!(
        why.contains("doesn't name the `instrument` permission"),
        "{why}"
    );
    assert!(!pretend.asked.iter().any(|r| name(r) == "state"));
}

#[test]
fn cancelled_its_next_call_raises_and_it_ends() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = sample(&scratch, NAMED);
    // One whose `except Exception` is round the call, and one that says that all is well.
    for what in ["moves", "glosses"] {
        let mut pretend = Pretend::cancelling(3);
        let result = run(&worker, json!({ "what": what }), &mut pretend);
        assert_eq!(
            fails(result, ErrorKind::Cancelled),
            "`sample.does` was cancelled"
        );
        assert_eq!(pretend.asked.len(), 3, "no call reaches it after");
    }
    assert_eq!(std::fs::read_to_string(log(&scratch)).unwrap(), "");
}

/// What the runs' workers print.
fn log(scratch: &Scratch) -> PathBuf {
    scratch.0.join("workflow.log")
}

/// The process that a run's `progress` named.
fn named_pid(pretend: &Pretend) -> u64 {
    match pretend.asked.first() {
        Some(Request::Progress { message, .. }) => message.parse().unwrap(),
        other => panic!("{other:?}"),
    }
}

fn runs(pid: u64) -> bool {
    Path::new("/proc").join(pid.to_string()).exists()
}

#[test]
fn one_that_goes_on_after_a_cancel_is_stopped_with_its_worker() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = sample(&scratch, NAMED);
    let [Data::Scalar(nodes)] = worker.run("sample.pid", json!({}), &[]).unwrap()[..] else {
        panic!()
    };
    // One that makes no more calls, and one whose calls are in vain.
    for what in ["sleeps", "deaf"] {
        let mut pretend = Pretend::cancelling(1);
        let params = json!({ "what": what });
        let grace = Duration::from_millis(60);
        let (result, overdue) = run_for(&worker, ID, params, &mut pretend, grace);
        assert_eq!(
            fails(result, ErrorKind::Cancelled),
            "`sample.does` was cancelled, and was stopped: it still ran 0.1 s later"
        );
        assert_eq!(overdue, 0, "it doesn't go on");
        assert!(!runs(named_pid(&pretend)));
    }
    // The nodes' worker was none of it, and the next run is a run like any other.
    assert!(runs(nodes as u64));
    let nothing = json!({ "what": "nothing" });
    run(&worker, nothing, &mut Pretend::default()).unwrap();
    // One that is slow to end isn't stopped in its time.
    let late = json!({ "what": "late" });
    let (result, _) = run_for(&worker, ID, late, &mut Pretend::cancelling(1), LONG);
    assert_eq!(
        fails(result, ErrorKind::Cancelled),
        "`sample.does` was cancelled"
    );
}

#[test]
fn cancelled_while_its_worker_starts_it_is_stopped() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = sample(&scratch, NAMED);
    let code = format!("import time\ntime.sleep(60)\n{CODE}");
    std::fs::write(scratch.0.join("package/sample.py"), code).unwrap();
    let mut pretend = Pretend::default();
    pretend.cancel = true.into();
    let params = json!({ "what": "nothing" });
    let (result, _) = run_for(&worker, ID, params, &mut pretend, Duration::ZERO);
    assert_eq!(
        fails(result, ErrorKind::Cancelled),
        "`sample.does` was cancelled, and was stopped: it still ran 0.0 s later"
    );
}

#[test]
fn a_worker_that_starts_after_its_run_was_stopped_is_stopped_too() {
    python_or_skip!();
    let scratch = Scratch::new();
    let launch = sample(&scratch, NAMED).extension().launch.clone();
    let [mut early, late] = [(); 2].map(|()| launch.start(LONG).unwrap());
    let watch = Watched::default();
    watch.seen(early.process());
    early
        .check_workflow(ID, json!({ "what": "nothing" }))
        .unwrap();
    watch.stop();
    assert!(early.process().ended());
    assert!(!late.process().ended());
    watch.seen(late.process());
    assert!(late.process().ended());
}

#[test]
fn it_may_compute_for_long_but_must_answer_pings() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = sample(&scratch, NAMED);
    let hurried = |call_limit| {
        let python = Python {
            call_limit,
            ..Python::default()
        };
        Supervised::new(worker.extension().clone(), python)
    };
    // For much longer than it may take to answer a ping.
    let computes = json!({ "what": "computes", "x": 5 });
    let patient = hurried(Duration::from_millis(1500));
    let result = run(&patient, computes, &mut Pretend::default());
    assert_eq!(result.unwrap(), json!({ "computed": true }));
    let frozen = json!({ "what": "frozen" });
    let hasty = hurried(Duration::from_millis(400));
    let why = fails(
        run(&hasty, frozen, &mut Pretend::default()),
        ErrorKind::Internal,
    );
    assert_eq!(
        why,
        "its worker failed during `sample.does`: it didn't answer a ping within 0.4 s"
    );
    let nothing = json!({ "what": "nothing" });
    run(&hasty, nothing, &mut Pretend::default()).unwrap();
}

#[test]
fn the_servers_stop_stops_a_runs_worker() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = sample(&scratch, NAMED);
    let mut pretend = Pretend::default();
    let (tells, told) = std::sync::mpsc::channel();
    let mut instrument = Told(&mut pretend, tells);
    let result = std::thread::scope(|s| {
        let worker = &worker;
        s.spawn(move || {
            told.recv_timeout(LONG).unwrap();
            // A run that ends is forgotten, and no other.
            let before = worker.run_pids();
            let nothing = json!({ "what": "nothing" });
            let result = run(worker, nothing, &mut Pretend::default());
            let after = worker.run_pids();
            worker.stop();
            assert!(result.is_ok(), "{result:?}");
            assert_eq!(before.len(), 1);
            assert_eq!(after, before);
        });
        let run = Run {
            instrument: &mut instrument,
            cancelled: &|| false,
            overdue: &|| {},
            grace: GRACE,
        };
        worker.work(ID, &json!({ "what": "sleeps" }), run)
    });
    assert_eq!(fails(result, ErrorKind::Internal), "the server is stopping");
    assert!(!runs(named_pid(&pretend)));
    // Nor does another start.
    let sleeps = json!({ "what": "sleeps" });
    let result = run(&worker, sleeps, &mut Pretend::default());
    assert_eq!(fails(result, ErrorKind::Internal), "the server is stopping");
}

/// An instrument that tells of each call.
struct Told<'a>(&'a mut Pretend, std::sync::mpsc::Sender<()>);

impl Instrument for Told<'_> {
    fn ask(&mut self, request: Request) -> Result<Answer> {
        let _ = self.1.send(());
        (&mut *self.0).ask(request)
    }
}

#[test]
fn what_goes_wrong_in_it_is_its_runs_error() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = sample(&scratch, NAMED);
    let fails = |what: &str| {
        let result = run(&worker, json!({ "what": what }), &mut Pretend::default());
        fails(result, ErrorKind::Internal)
    };
    for (what, said) in [
        ("fails", "`sample.does` failed: ValueError: no good"),
        ("fibs", "`sample.does` says it was cancelled, and it wasn't"),
        (
            "asks",
            "`sample.does` failed: HostError: a workflow can't ask `output`",
        ),
    ] {
        assert_eq!(fails(what), said);
    }
    for (what, said) in [
        (
            "unsayable",
            "Object of type Instrument is not JSON serializable",
        ),
        (
            "flies",
            "a call the instrument doesn't have: unknown variant `fly`",
        ),
    ] {
        let why = fails(what);
        assert!(why.contains(said), "{why}");
    }
    let mut why = String::new();
    let log = logged(|| why = fails("fails"));
    assert!(
        log.contains("workflow `sample.does` failed: ValueError: no good") && log.contains("line "),
        "{log}"
    );
    // One that dies costs its own run.
    assert_eq!(
        fails("dies"),
        "its worker failed during `sample.does`: it closed the channel. The last it printed:\nits last words"
    );
    let nothing = json!({ "what": "nothing" });
    run(&worker, nothing, &mut Pretend::default()).unwrap();
}

#[test]
fn bad_parameters_are_refused_before_a_run_and_by_one() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = sample(&scratch, NAMED);
    let mut extensions = Extensions::open(&scratch.0.join("extensions")).unwrap();
    extensions.python.push(worker.clone());
    let [flow] = extensions.register_workflows() else {
        panic!("{:?}", extensions.workflows())
    };
    flow.check(&json!({ "what": "tour", "x": 5 })).unwrap();
    let bad = json!({ "what": "tour", "x": -1 });
    let said = "ParameterError: `x` is between 0 and 1000, not -1";
    let why = flow.check(&bad).unwrap_err();
    assert_eq!(why.kind(), ErrorKind::InvalidArgument);
    assert!(why.message().contains(said), "{why:?}");
    let mut pretend = Pretend::default();
    let why = fails(run(&worker, bad, &mut pretend), ErrorKind::Internal);
    assert!(why.contains(said), "{why}");
    assert_eq!(pretend.asked, []);
    let none = "there is no workflow `sample.other`";
    let why = worker
        .check_workflow("sample.other", json!({}))
        .unwrap_err();
    assert!(why.contains(none), "{why}");
    let (result, _) = run_for(&worker, "sample.other", json!({}), &mut pretend, GRACE);
    assert!(fails(result, ErrorKind::Internal).contains(none));
}

/// An instrument whose recipe is the same extension's node.
struct Recipe<'a>(&'a Supervised, Pretend, Vec<f64>);

impl Instrument for Recipe<'_> {
    fn ask(&mut self, request: Request) -> Result<Answer> {
        if matches!(&request, Request::Snap(how) if how.recipe.as_deref() == Some("pid")) {
            let made = self.0.run("sample.pid", json!({}), &[]);
            let [Data::Scalar(pid)] = made.map_err(Error::internal)?[..] else {
                return Err(Error::internal("not a number"));
            };
            self.2.push(pid);
        }
        (&mut self.1).ask(request)
    }
}

#[test]
fn a_run_has_a_worker_of_its_own_which_ends_with_it() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = sample(&scratch, NAMED);
    let mut instrument = Recipe(&worker, Pretend::default(), Vec::new());
    let run = Run {
        instrument: &mut instrument,
        cancelled: &|| false,
        overdue: &|| {},
        grace: GRACE,
    };
    // Its frame goes through a node of its own extension, in the middle of the run.
    let pid = worker.work(ID, &json!({ "what": "pid" }), run).unwrap();
    let pid = pid.as_u64().unwrap();
    let Recipe(_, _, nodes) = instrument;
    let nodes = nodes[0] as u64;
    assert_ne!(nodes, pid);
    assert!(runs(nodes), "the nodes' worker is kept");
    assert!(!runs(pid), "the run's isn't");
}

#[test]
fn its_workflows_are_listed_and_refused_if_they_are_anothers() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = sample(&scratch, NAMED);
    let registered = |python: &[&Arc<Supervised>]| {
        let mut extensions = Extensions::open(&scratch.0.join("extensions")).unwrap();
        extensions.python = python.iter().map(|w| (*w).clone()).collect();
        extensions.register_workflows();
        extensions
    };
    let extensions = registered(&[&worker]);
    let [only] = extensions.workflows() else {
        panic!("{:?}", extensions.workflows())
    };
    let ExtensionWorkflow {
        id,
        summary,
        parameters,
        ..
    } = only;
    assert_eq!((&id[..], &summary[..]), (ID, "Does as its parameters say."));
    assert_eq!(parameters["properties"]["x"]["maximum"], json!(1000));
    assert_eq!(
        (only.extension(), &only.version()[..]),
        ("org.example.python", "0.2.0")
    );
    let mut pretend = Pretend::default();
    let run = Run {
        instrument: &mut (&mut pretend),
        cancelled: &|| false,
        overdue: &|| {},
        grace: GRACE,
    };
    let nothing = json!({ "what": "nothing" });
    assert_eq!(
        only.run(&nothing, run).unwrap(),
        json!({ "did": "nothing" })
    );

    let second = Scratch::new();
    let second = named(&second, "org.example.second", NAMED);
    let extensions = registered(&[&worker, &second]);
    let from: Vec<&str> = extensions
        .workflows()
        .iter()
        .map(|w| w.extension())
        .collect();
    assert_eq!(from, ["org.example.python"]);
    assert_eq!(extensions.python().len(), 1, "the second is refused whole");
}

#[test]
fn a_worker_that_doesnt_start_in_the_servers_time_fails_its_run() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = sample(&scratch, NAMED);
    let code = format!("import time\ntime.sleep(60)\n{CODE}");
    std::fs::write(scratch.0.join("package/sample.py"), code).unwrap();
    let hurried = Python {
        start_limit: Duration::from_millis(300),
        ..Python::default()
    };
    let worker = Supervised::new(worker.extension().clone(), hurried);
    let mut pretend = Pretend::default();
    let why = fails(
        run(&worker, json!({ "what": "nothing" }), &mut pretend),
        ErrorKind::Internal,
    );
    assert!(
        why.starts_with("its worker didn't start: it took too long"),
        "{why}"
    );
}

/// Where the sample is.
fn spiral() -> PathBuf {
    workspace().join("extensions/samples/python/ext-py-spiral-scan")
}

#[test]
fn the_two_spiral_scans_ask_for_the_same_and_go_to_the_same_positions() {
    python_or_skip!();
    let text = |file: PathBuf| std::fs::read_to_string(file).unwrap();
    let manifest = Manifest::parse(&text(spiral().join("manifest.toml"))).unwrap();
    let scratch = Scratch::new();
    let python = extension(&scratch, spiral(), manifest, "spiral_scan");
    let rust = workspace().join("extensions/samples/rust/ext-spiral-scan/manifest.toml");
    let rust = load_library(
        &library("ext-spiral-scan"),
        &Manifest::parse(&text(rust)).unwrap(),
        Err("none".into()),
        None,
    )
    .unwrap();
    for more in [json!({}), json!({ "spacing_um": 12.5 })] {
        let mut params = json!({ "project": "p", "name": "d", "frames": 60 });
        params
            .as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        let mut ours = Pretend::default();
        let run = Run {
            instrument: &mut (&mut ours),
            cancelled: &|| false,
            overdue: &|| {},
            grace: GRACE,
        };
        let mut said = rust
            .run_workflow("samples.spiral_scan", &params, run)
            .unwrap();
        let mut theirs = Pretend::default();
        let id = "samples.py_spiral_scan";
        let (result, _) = run_for(&python, id, params, &mut theirs, GRACE);
        // The same result, but for how long each took to add its frames.
        let mut result = result.unwrap();
        for times in [&mut result["add_ms"], &mut said["add_ms"]] {
            assert!(times["median"].as_f64().unwrap() <= times["longest"].as_f64().unwrap());
            times.take();
        }
        assert_eq!(result, said);
        // The same calls, in the same order: 60 frames of five calls, and the rest.
        assert_eq!(theirs.asked.len(), ours.asked.len());
        assert_eq!(ours.asked.len(), 60 * 5 + 5);
        for (theirs, ours) in theirs.asked.iter().zip(&ours.asked) {
            let (Request::Move { to: a }, Request::Move { to: b }) = (theirs, ours) else {
                assert_eq!(theirs, ours);
                continue;
            };
            for (a, b) in [(a.x, b.x), (a.y, b.y), (a.z, b.z)] {
                assert!((a - b).abs() < 1e-6, "{a} µm, and {b}");
            }
        }
    }
}
