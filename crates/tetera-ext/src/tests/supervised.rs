//! A worker looked after: one that crashes, hangs, talks nonsense or isn't used, and what each
//! costs. The limits are short, so that the tests cross each in about a second.

use super::process::{launch, manifest};
use super::{Scratch, python, python_or_skip};
use crate::Data;
use crate::worker::{Python, PythonExtension, Supervised};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// So that a test that goes wrong fails, and doesn't hang.
const LONG: Duration = Duration::from_secs(60);

/// Nodes that go wrong as their names say.
const NODES: &str = r#"
import os, sys, time
from tetera_ext import Image, node

@node("bad.pid", "Its process's number.")
def pid() -> float:
    return os.getpid()

@node("bad.sleeps", "Sleeps.")
def sleeps(seconds: float) -> float:
    time.sleep(seconds)
    return seconds

@node("bad.patient", "Sleeps, with a limit of its own.", timeout_s=30)
def patient(seconds: float) -> float:
    time.sleep(seconds)
    return seconds

@node("bad.hurried", "Sleeps, with a short limit of its own.", timeout_s=0.3)
def hurried(seconds: float) -> float:
    time.sleep(seconds)
    return seconds

@node("bad.exits", "Ends its process.")
def exits() -> float:
    print("its last words", file=sys.stderr, flush=True)
    os._exit(7)

@node("bad.nonsense", "Writes nonsense to the host.")
def nonsense() -> float:
    os.write(3, b"\xff\xff\xff\xff")
    time.sleep(60)

@node("bad.prints", "Prints to its standard output.")
def prints() -> float:
    print("a lot " * 20000)
    return 1.0

@node("bad.image", "Copies an image.")
def image(a: Image) -> Image(like="a"):
    return a

@node("bad.raises", "Raises.")
def raises() -> float:
    raise ValueError("no good")
"#;

const IDS: &str = r#"["bad.pid", "bad.sleeps", "bad.patient", "bad.hurried", "bad.exits", "bad.nonsense", "bad.prints", "bad.image", "bad.raises"]"#;

/// Limits no test should cross by chance.
fn patient() -> Python {
    Python {
        start_limit: LONG,
        call_limit: LONG,
        idle_limit: LONG,
        ..Python::default()
    }
}

/// The nodes' worker, not started.
fn supervised(scratch: &Scratch, python: Python) -> Supervised {
    let launch = launch(scratch, NODES);
    let manifest = manifest(IDS);
    let description = launch.start(LONG).unwrap().describe(&manifest).unwrap();
    let extension = PythonExtension {
        manifest,
        description,
        launch,
    };
    Supervised::new(extension, python)
}

fn call(worker: &Supervised, node: &str) -> Result<Vec<Data>, String> {
    worker.run(node, json!({}), &[])
}

fn sleep(worker: &Supervised, node: &str, seconds: f64) -> Result<Vec<Data>, String> {
    worker.run(node, json!({}), &[Data::Scalar(seconds)])
}

/// The process that answers.
fn pid(worker: &Supervised) -> u32 {
    match &call(worker, "bad.pid").unwrap()[..] {
        [Data::Scalar(pid)] => *pid as u32,
        other => panic!("{other:?}"),
    }
}

fn runs(pid: u32) -> bool {
    Path::new("/proc").join(pid.to_string()).exists()
}

/// The shared memory it keeps after a call with an image: one piece in, and one out.
fn memory(worker: &Supervised) -> Vec<PathBuf> {
    let image = Data::U8 {
        width: 4,
        height: 2,
        channels: 1,
        samples: vec![7; 8],
    };
    let start = Instant::now();
    loop {
        let made = worker.run("bad.image", json!({}), std::slice::from_ref(&image));
        assert_eq!(made.unwrap(), std::slice::from_ref(&image));
        let kept = worker.memory();
        // Fewer if it was stopped as unused before this looked.
        if kept.len() == 2 {
            return kept;
        }
        assert!(start.elapsed() < LONG, "it kept {kept:?}");
    }
}

/// Waits for `done`.
fn until(done: impl Fn() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < LONG, "it never came");
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn it_starts_when_it_is_first_needed_and_is_kept() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = supervised(&scratch, patient());
    assert_eq!(worker.state().pid, None);
    let first = pid(&worker);
    assert_eq!(pid(&worker), first);
    let state = worker.state();
    assert_eq!((state.pid, state.failures), (Some(first), 0));
    assert_eq!(state.id, "org.example.python");
    assert_eq!(state.last, None);
    // A Python error costs its call alone.
    assert_eq!(
        call(&worker, "bad.raises").unwrap_err(),
        "ValueError: no good"
    );
    call(&worker, "bad.prints").unwrap();
    assert_eq!(pid(&worker), first);
    assert_eq!(worker.state().failures, 0);
    let watched = worker.watched();
    drop(worker);
    assert!(!runs(first));
    assert_eq!(watched.strong_count(), 0, "its watch ended with it");
}

#[test]
fn a_call_that_takes_too_long_is_stopped_and_the_next_is_served_by_another() {
    python_or_skip!();
    let scratch = Scratch::new();
    let limits = Python {
        call_limit: Duration::from_millis(500),
        ..patient()
    };
    let worker = supervised(&scratch, limits);
    let first = pid(&worker);
    let start = Instant::now();
    let why = sleep(&worker, "bad.sleeps", 20.0).unwrap_err();
    assert_eq!(why, "`bad.sleeps` took longer than 0.5 s, and was stopped");
    assert!(start.elapsed() < Duration::from_secs(20));
    assert!(!runs(first));
    let state = worker.state();
    assert_eq!((state.pid, state.failures), (None, 1));
    assert_eq!(state.last, Some(why));
    let second = pid(&worker);
    assert_ne!(second, first);
    // Each call has the whole of its time.
    for _ in 0..4 {
        sleep(&worker, "bad.sleeps", 0.2).unwrap();
    }
    assert_eq!(pid(&worker), second);
}

#[test]
fn a_node_may_have_a_limit_of_its_own() {
    python_or_skip!();
    let scratch = Scratch::new();
    let limits = Python {
        call_limit: Duration::from_millis(300),
        ..patient()
    };
    let worker = supervised(&scratch, limits);
    assert_eq!(
        sleep(&worker, "bad.patient", 0.8).unwrap(),
        [Data::Scalar(0.8)]
    );
    let other = Scratch::new();
    let worker = supervised(&other, patient());
    let why = sleep(&worker, "bad.hurried", 20.0).unwrap_err();
    assert_eq!(why, "`bad.hurried` took longer than 0.3 s, and was stopped");
}

#[test]
fn one_that_ends_during_a_call_fails_it_with_its_last_words() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = supervised(&scratch, patient());
    let first = pid(&worker);
    let why = call(&worker, "bad.exits").unwrap_err();
    assert_eq!(
        why,
        "its worker failed during `bad.exits`: it closed the channel. The last it printed:\n\
         its last words"
    );
    assert_eq!(worker.state().failures, 1);
    assert_ne!(pid(&worker), first);
}

#[test]
fn one_that_talks_nonsense_is_stopped() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = supervised(&scratch, patient());
    let first = pid(&worker);
    let why = call(&worker, "bad.nonsense").unwrap_err();
    assert!(why.contains("it broke the protocol"), "{why}");
    assert!(!runs(first), "it isn't left to sleep");
    assert_ne!(pid(&worker), first);
}

#[test]
fn one_found_dead_is_started_again_and_its_call_served() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = supervised(&scratch, patient());
    let first = pid(&worker);
    let killed = std::process::Command::new("kill")
        .args(["-9", &first.to_string()])
        .status();
    assert!(killed.unwrap().success());
    until(|| {
        // Ended, all its threads too, whether or not it has been waited for.
        let threads = std::fs::read_dir(format!("/proc/{first}/task"));
        let status = std::fs::read_to_string(format!("/proc/{first}/status"));
        status.map_or(true, |s| s.contains("State:\tZ")) && threads.map_or(true, |t| t.count() <= 1)
    });
    assert_ne!(pid(&worker), first);
    let state = worker.state();
    assert_eq!(state.failures, 1);
    assert!(state.last.unwrap().starts_with("its worker was found dead"));
}

#[test]
fn one_that_isnt_used_is_stopped_and_that_is_no_failure() {
    python_or_skip!();
    let scratch = Scratch::new();
    let limits = Python {
        idle_limit: Duration::from_millis(300),
        ..patient()
    };
    let worker = supervised(&scratch, limits);
    let first = pid(&worker);
    until(|| worker.state().pid.is_none());
    assert!(!runs(first));
    // It kept shared memory until then.
    let kept = memory(&worker);
    until(|| !kept.iter().any(|path| path.exists()));
    assert_ne!(pid(&worker), first);
    let state = worker.state();
    assert_eq!((state.failures, state.last), (0, None));
    // A call longer than the idle time isn't cut short by it.
    sleep(&worker, "bad.sleeps", 0.8).unwrap();
}

#[test]
fn failures_are_counted_so_that_too_many_are_seen() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = supervised(&scratch, patient());
    for n in 1..=4 {
        call(&worker, "bad.exits").unwrap_err();
        assert_eq!(worker.state().failures, n.min(3));
    }
    assert_eq!(crate::worker::TOO_MANY, 3);
}

#[test]
fn one_that_cant_start_is_a_failure_and_is_tried_again() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = supervised(&scratch, patient());
    let module = worker.extension().launch.folder.join("sample.py");
    let good = std::fs::read_to_string(&module).unwrap();
    std::fs::write(&module, "import no_such_module\n").unwrap();
    let why = call(&worker, "bad.pid").unwrap_err();
    assert!(why.contains("No module named 'no_such_module'"), "{why}");
    let state = worker.state();
    assert_eq!((state.pid, state.failures), (None, 1));
    std::fs::write(&module, good).unwrap();
    pid(&worker);
}

#[test]
fn stopped_for_good_it_fails_the_call_it_is_in_and_takes_no_more() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = Arc::new(supervised(&scratch, patient()));
    let first = pid(&worker);
    let calling = worker.clone();
    let call_made = std::thread::spawn(move || sleep(&calling, "bad.sleeps", 50.0));
    // In its call: it would answer at once if it weren't.
    std::thread::sleep(Duration::from_millis(200));
    let start = Instant::now();
    worker.stop();
    assert_eq!(
        call_made.join().unwrap().unwrap_err(),
        "the server is stopping"
    );
    assert!(start.elapsed() < Duration::from_secs(20));
    assert!(!runs(first));
    assert_eq!(
        call(&worker, "bad.pid").unwrap_err(),
        "the server is stopping"
    );
    assert_eq!(worker.state().pid, None);
    assert_eq!(worker.state().failures, 0);
    worker.stop();
}

#[test]
fn stopped_for_good_it_frees_its_shared_memory() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = supervised(&scratch, patient());
    let kept = memory(&worker);
    worker.stop();
    assert!(!kept.iter().any(|path| path.exists()));
}

#[test]
fn one_started_since_the_last_was_stopped_isnt_freed() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = supervised(&scratch, patient());
    let first = pid(&worker);
    let kept = memory(&worker);
    worker.free();
    assert!(kept.iter().all(|path| path.exists()));
    assert_eq!(pid(&worker), first);
}

#[test]
fn stopped_while_it_starts_it_doesnt_start() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = Arc::new(supervised(&scratch, patient()));
    let module = worker.extension().launch.folder.join("sample.py");
    std::fs::write(&module, "import time\ntime.sleep(50)\n").unwrap();
    let calling = worker.clone();
    let call_made = std::thread::spawn(move || call(&calling, "bad.pid"));
    until(|| worker.state().pid.is_some());
    let start = Instant::now();
    worker.stop();
    assert_eq!(
        call_made.join().unwrap().unwrap_err(),
        "the server is stopping"
    );
    assert!(start.elapsed() < Duration::from_secs(20));
}

#[test]
fn two_calls_at_once_are_served_one_after_the_other() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = Arc::new(supervised(&scratch, patient()));
    let pids: Vec<u32> = std::thread::scope(|s| {
        let calls: Vec<_> = (0..4).map(|_| s.spawn(|| pid(&worker))).collect();
        calls.into_iter().map(|c| c.join().unwrap()).collect()
    });
    assert!(pids.iter().all(|p| *p == pids[0]), "{pids:?}");
}

#[test]
fn the_settings_say_their_times_in_seconds_and_each_is_above_0() {
    use crate::worker::PythonOptions;
    let options = PythonOptions::default();
    let python = options.python().unwrap();
    assert_eq!(python.install_limit, Duration::from_secs(600));
    assert_eq!(python.start_limit, Duration::from_secs(120));
    assert_eq!(python.call_limit, Duration::from_secs(120));
    assert_eq!(python.idle_limit, Duration::from_secs(300));
    let options = PythonOptions {
        uv: Some("/a/uv".into()),
        wheelhouse: Some("/wheels".into()),
        install_s: 1.5,
        start_s: 2.0,
        call_s: 3.0,
        idle_s: 4.0,
    };
    let python = options.python().unwrap();
    assert_eq!(python.uv, Some("/a/uv".into()));
    assert_eq!(python.wheelhouse, Some("/wheels".into()));
    let limits = [
        python.install_limit,
        python.start_limit,
        python.call_limit,
        python.idle_limit,
    ];
    assert_eq!(limits.map(|l| l.as_millis()), [1500, 2000, 3000, 4000]);
    for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let options = PythonOptions {
            call_s: bad,
            ..PythonOptions::default()
        };
        let why = options.python().unwrap_err();
        assert!(
            why.starts_with("`call_s` is a time in seconds above 0"),
            "{why}"
        );
    }
}
