//! A worker's process: started with the SDK this Tetera carries, its nodes described and
//! checked, and run; and each way it can go wrong, with what it printed.

use super::{Scratch, python, python_or_skip};
use crate::worker::{Failed, Launch, Worker, sdk};
use crate::{Data, Manifest};
use serde_json::json;
use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

/// So that a test that goes wrong fails, and doesn't hang.
const LONG: Duration = Duration::from_secs(60);

/// The Python of the SDK's environment, which has NumPy.
pub(super) fn interpreter() -> PathBuf {
    static FOUND: OnceLock<PathBuf> = OnceLock::new();
    let find = || {
        let mut asked = python::python(["-c", "import sys; print(sys.executable)"]);
        PathBuf::from(python::printed(&mut asked).unwrap())
    };
    FOUND.get_or_init(find).clone()
}

/// A module `sample` holding `code`, in `scratch`, and how to start its worker.
pub(super) fn launch(scratch: &Scratch, code: &str) -> Launch {
    let folder = scratch.0.join("package");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("sample.py"), code).unwrap();
    let sdk = scratch.0.join("sdk");
    sdk::write(&sdk).unwrap();
    Launch {
        id: "org.example.python".into(),
        python: interpreter(),
        folder,
        entry: "sample".into(),
        sdk,
        log: scratch.0.join("worker.log"),
    }
}

/// A manifest of a Python extension that provides `nodes`.
pub(super) fn manifest(nodes: &str) -> Manifest {
    Manifest::parse(&format!(
        r#"id = "org.example.python"
name = "Python"
publisher = "Tetera"
version = "0.1.0"
license = "MIT"
description = "A test's nodes."
extension-api = "^1"
kind = "python"

[provides]
nodes = {nodes}

[python]
requires-python = ">=3.12"
entry = "sample"
"#
    ))
    .unwrap()
}

/// Two nodes: one thresholds, and one goes wrong.
const NODES: &str = r#"
from typing import Annotated
import numpy as np
from tetera_ext import Between, Image, node

print("imported", flush=True)

@node("sample.threshold", "Keeps the samples above a level.")
def threshold(
    image: Image(channels=1, sample="u8"),
    *,
    level: Annotated[int, Between(0, 255), "The level."] = 128,
) -> {"image": Image(like="image"), "kept": float}:
    kept = image > level
    return np.where(kept, image, 0).astype("uint8"), kept.sum()

@node("sample.fails", "Goes wrong.", version=2)
def fails(image: Image) -> Image(like="image"):
    raise RuntimeError("no good")
"#;

const BOTH: &str = r#"["sample.threshold", "sample.fails"]"#;

fn image(samples: &[u8]) -> Data {
    Data::U8 {
        width: samples.len() as u32,
        height: 1,
        channels: 1,
        samples: samples.to_vec(),
    }
}

/// What `work` logs, on this thread.
///
/// Two more subscribers are kept. While there is only one, tracing asks just the thread that
/// logs at a place first whether anybody listens there, and keeps its answer for every thread:
/// another test's thread would answer no.
pub(super) fn logged(work: impl FnOnce()) -> String {
    static MORE: OnceLock<[tracing::Dispatch; 2]> = OnceLock::new();
    MORE.get_or_init(|| [(); 2].map(|()| tracing::Dispatch::new(tracing_subscriber::registry())));
    #[derive(Clone, Default)]
    struct Kept(Arc<Mutex<Vec<u8>>>);
    impl Write for Kept {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let kept = Kept::default();
    let writer = kept.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(move || writer.clone())
        .finish();
    tracing::subscriber::with_default(subscriber, work);
    String::from_utf8(kept.0.lock().unwrap().clone()).unwrap()
}

#[test]
fn it_carries_every_file_of_the_sdk_as_it_is() {
    let folder = python::sdk().join("src/tetera_ext");
    let there: BTreeSet<String> = std::fs::read_dir(&folder)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(".py"))
        .collect();
    let carried: BTreeSet<String> = sdk::FILES.iter().map(|f| f.0.to_owned()).collect();
    assert_eq!(carried, there);
    let scratch = Scratch::new();
    // Over an older one, too.
    for _ in 0..2 {
        sdk::write(&scratch.0).unwrap();
    }
    for name in there {
        let written = std::fs::read(scratch.0.join("tetera_ext").join(&name)).unwrap();
        assert_eq!(
            written,
            std::fs::read(folder.join(&name)).unwrap(),
            "{name}"
        );
    }
}

#[test]
fn it_starts_describes_its_nodes_and_runs_them() {
    python_or_skip!();
    let scratch = Scratch::new();
    let mut worker = launch(&scratch, NODES).start(LONG).unwrap();
    assert!(worker.hello().python.starts_with("3.12"));
    let described = worker.describe(&manifest(BOTH)).unwrap();
    let [threshold, fails] = &described.nodes[..] else {
        panic!("{described:?}")
    };
    assert_eq!(threshold.id, "sample.threshold");
    assert_eq!(threshold.more["version"], json!(1));
    assert_eq!(fails.id, "sample.fails");
    assert_eq!(fails.more["version"], json!(2));
    let level = &threshold.more["parameters"]["properties"]["level"];
    assert_eq!(level["maximum"], json!(255));
    assert_eq!(level["default"], json!(128));
    assert_eq!(threshold.more["outputs"][1]["name"], "kept");

    let input = [image(&[10, 128, 129, 250])];
    let mut run = |params| worker.run("sample.threshold", params, &input).unwrap();
    let expected = |samples: &[u8], kept| [image(samples), Data::Scalar(kept)];
    assert_eq!(run(json!({})), expected(&[0, 0, 129, 250], 2.0));
    assert_eq!(run(json!({ "level": 200 })), expected(&[0, 0, 0, 250], 1.0));
    // Its own print went to its file.
    let log = std::fs::read_to_string(scratch.0.join("worker.log")).unwrap();
    assert_eq!(log, "imported\n");
}

#[test]
fn a_node_that_goes_wrong_is_its_calls_error_and_the_next_is_served() {
    python_or_skip!();
    let scratch = Scratch::new();
    let mut worker = launch(&scratch, NODES).start(LONG).unwrap();
    let input = [image(&[1])];
    let mut fails = |node: &str, params, inputs: &[Data]| match worker.run(node, params, inputs) {
        Err(Failed::Answer { message, .. }) => message,
        other => panic!("{other:?}"),
    };
    assert_eq!(
        fails("sample.fails", json!({}), &input),
        "RuntimeError: no good"
    );
    let threshold = "sample.threshold";
    for (node, params, inputs, why) in [
        (
            "sample.none",
            json!({}),
            &input[..],
            "there is no node `sample.none`",
        ),
        (threshold, json!({}), &[], "takes 1 inputs, not 0"),
        (
            threshold,
            json!({ "level": 256 }),
            &input,
            "between 0 and 255",
        ),
        (
            threshold,
            json!({ "depth": 1 }),
            &input,
            "no parameter `depth`",
        ),
        (threshold, json!([]), &input, "parameters are named"),
    ] {
        let message = fails(node, params, inputs);
        assert!(message.contains(why), "{message}");
    }
    assert!(worker.run(threshold, json!({}), &input).is_ok());
}

#[test]
fn parameters_are_checked_without_a_run() {
    python_or_skip!();
    let scratch = Scratch::new();
    let mut worker = launch(&scratch, NODES).start(LONG).unwrap();
    let mut check = |node: &str, params| match worker.check(node, params) {
        Ok(()) => Ok(()),
        Err(Failed::Answer { message, .. }) => Err(message),
        Err(other) => panic!("{other:?}"),
    };
    check("sample.threshold", json!({})).unwrap();
    check("sample.threshold", json!({ "level": 3 })).unwrap();
    // Not run: it would fail.
    check("sample.fails", json!({})).unwrap();
    let why = check("sample.threshold", json!({ "level": 999 })).unwrap_err();
    assert!(
        why.contains("`level` is between 0 and 255, not 999"),
        "{why}"
    );
    let why = check("sample.none", json!({})).unwrap_err();
    assert!(why.contains("there is no node `sample.none`"), "{why}");
}

#[test]
fn what_a_run_took_is_its_nodes_work_and_the_crossing() {
    python_or_skip!();
    let scratch = Scratch::new();
    let code = "
import time
from tetera_ext import node

@node('sample.sleeps', 'Sleeps.')
def sleeps(seconds: float) -> float:
    time.sleep(seconds)
    return seconds
";
    let mut worker = launch(&scratch, code).start(LONG).unwrap();
    assert_eq!(worker.cost(), None);
    worker
        .run("sample.sleeps", json!({}), &[Data::Scalar(0.2)])
        .unwrap();
    let cost = worker.cost().unwrap();
    assert!(cost.work >= Duration::from_millis(200), "{cost:?}");
    assert!(cost.whole > cost.work, "{cost:?}");
    assert_eq!(cost.crossing(), cost.whole - cost.work);
}

#[test]
fn its_errors_traceback_is_logged_with_its_extension() {
    python_or_skip!();
    let scratch = Scratch::new();
    let mut worker = launch(&scratch, NODES).start(LONG).unwrap();
    let logged = logged(|| {
        let _ = worker.run("sample.fails", json!({}), &[image(&[1])]);
    });
    for part in [
        "org.example.python",
        "node `sample.fails` failed: RuntimeError: no good",
        "sample.py",
        "in fails",
    ] {
        assert!(logged.contains(part), "{part}: {logged}");
    }
}

#[test]
fn its_nodes_must_be_those_its_manifest_provides_and_ones_the_pipeline_takes() {
    python_or_skip!();
    let scratch = Scratch::new();
    let mut worker = launch(&scratch, NODES).start(LONG).unwrap();
    for nodes in [
        r#"["sample.threshold"]"#,
        r#"["sample.threshold", "sample.fails", "sample.more"]"#,
    ] {
        let why = worker.describe(&manifest(nodes)).unwrap_err();
        assert!(why.starts_with("it describes nodes"), "{why}");
    }
    worker.describe(&manifest(BOTH)).unwrap();
    // An extension may speak the protocol itself, and say anything.
    let says = |backends: &str, name: &str| {
        let code = format!(
            r#"
from tetera_ext import nodes
node = {{"id": "odd.node", "version": 1, "summary": "Odd.", "inputs": [], "outputs": [
    {{"name": "{name}", "type": {{"kind": "scalar"}}, "summary": "A number."}}],
    "parameters": {{}}, "backends": {backends}, "fusable": False, "stateful": False}}
class Odd:
    def describe(self):
        return node
nodes._NODES["odd.node"] = Odd()
"#
        );
        let scratch = Scratch::new();
        let mut worker = launch(&scratch, &code).start(LONG).unwrap();
        worker.describe(&manifest(r#"["odd.node"]"#))
    };
    let cpu = r#"{"cpu": True, "cuda": False}"#;
    says(cpu, "number").unwrap();
    let why = says(r#"{"cpu": True, "cuda": True}"#, "number").unwrap_err();
    assert_eq!(
        why,
        "node `odd.node` runs on the GPU: a Python node runs on the CPU"
    );
    let why = says(cpu, "Number").unwrap_err();
    assert!(why.contains("isn't a lower-case word"), "{why}");
}

/// Why a worker of `code` doesn't start.
fn wont_start(code: &str) -> String {
    let scratch = Scratch::new();
    launch(&scratch, code).start(LONG).unwrap_err()
}

#[test]
fn one_that_cant_start_says_why_with_the_last_it_printed() {
    python_or_skip!();
    let why = wont_start("import no_such_module\n");
    let start = "its worker didn't start: it closed the channel. The last it printed:\n";
    assert!(why.starts_with(start), "{why}");
    assert!(
        why.ends_with("ModuleNotFoundError: No module named 'no_such_module'"),
        "{why}"
    );
    let why = wont_start("def broken(:\n");
    assert!(why.ends_with("SyntaxError: invalid syntax"), "{why}");
    let why =
        wont_start("from tetera_ext import node\n@node('a.b', 'x')\ndef f(image) -> float: pass\n");
    assert!(
        why.ends_with("TypeError: node `a.b`: `image` has no type hint"),
        "{why}"
    );
    // Only its last lines.
    let why = wont_start("for i in range(100): print('line', i)\nraise SystemExit(1)\n");
    assert!(
        why.contains("line 99") && !why.contains("line 87\n"),
        "{why}"
    );
    assert_eq!(why.lines().count(), 13);
    // One that says nothing has nothing to show.
    let why = wont_start("import os; os._exit(1)");
    assert_eq!(why, "its worker didn't start: it closed the channel");

    let scratch = Scratch::new();
    let good = launch(&scratch, NODES);
    let missing = Launch {
        entry: "missing".into(),
        ..good.clone()
    };
    let why = missing.start(LONG).unwrap_err();
    assert!(why.contains("No module named 'missing'"), "{why}");
    let no_python = Launch {
        python: "/no/such/python".into(),
        ..good.clone()
    };
    let why = no_python.start(LONG).unwrap_err();
    assert!(
        why.starts_with("its Python, /no/such/python, didn't start"),
        "{why}"
    );
    let no_log = Launch {
        log: "/no/such/folder/log".into(),
        ..good
    };
    let why = no_log.start(LONG).unwrap_err();
    assert!(why.contains("/no/such/folder/log can't be made"), "{why}");
}

#[test]
fn one_that_takes_too_long_to_start_is_stopped() {
    python_or_skip!();
    let scratch = Scratch::new();
    let code = "import os, time\nprint(os.getpid(), flush=True)\ntime.sleep(600)\n";
    let start = Instant::now();
    let why = launch(&scratch, code)
        .start(Duration::from_secs(3))
        .unwrap_err();
    assert!(start.elapsed() < LONG);
    assert!(
        why.starts_with("its worker didn't start: it took too long"),
        "{why}"
    );
    let pid = why.lines().last().unwrap();
    assert!(!Path::new("/proc").join(pid).exists(), "{pid} still runs");
}

#[test]
fn a_node_that_takes_longer_than_its_limit_breaks_the_channel() {
    python_or_skip!();
    let scratch = Scratch::new();
    let code = "
import time
from tetera_ext import node

@node('sample.sleeps', 'Sleeps.')
def sleeps(seconds: float) -> float:
    time.sleep(seconds)
    return seconds
";
    let mut worker = launch(&scratch, code).start(LONG).unwrap();
    let sleep = |worker: &mut Worker, seconds| {
        worker.run("sample.sleeps", json!({}), &[Data::Scalar(seconds)])
    };
    assert_eq!(sleep(&mut worker, 0.0).unwrap(), [Data::Scalar(0.0)]);
    worker
        .set_timeout(Some(Duration::from_millis(300)))
        .unwrap();
    let start = Instant::now();
    let Err(Failed::Broken(why)) = sleep(&mut worker, 20.0) else {
        panic!("it waited")
    };
    assert_eq!(why.to_string(), "it took too long");
    assert!(start.elapsed() < Duration::from_secs(20));
}

#[test]
fn it_is_stopped_when_it_is_dropped() {
    python_or_skip!();
    let scratch = Scratch::new();
    let worker = launch(&scratch, NODES).start(LONG).unwrap();
    let process = Path::new("/proc").join(worker.pid().to_string());
    assert!(process.exists());
    drop(worker);
    assert!(!process.exists());
}

#[test]
fn its_module_is_its_folders_and_cant_stand_in_for_the_sdk() {
    python_or_skip!();
    let scratch = Scratch::new();
    let launch = launch(&scratch, "import os\nimport helper\nprint(os.getcwd())\n");
    std::fs::write(launch.folder.join("helper.py"), "print('helped')\n").unwrap();
    std::fs::write(
        launch.folder.join("tetera_ext.py"),
        "raise SystemExit('not this')\n",
    )
    .unwrap();
    let worker: Worker = launch.start(LONG).unwrap();
    let log = std::fs::read_to_string(&launch.log).unwrap();
    let folder = launch.folder.canonicalize().unwrap();
    assert_eq!(log, format!("helped\n{}\n", folder.display()));
    drop(worker);
    assert!(
        !launch.folder.join("__pycache__").exists(),
        "the package is left as it was"
    );
}
