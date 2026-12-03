//! Python extensions installed with their libraries: uv found, an environment made or not, the
//! nodes kept, what a failure leaves, and a start that runs no Python.

use super::libraries::workspace;
use super::{Scratch, python, python_or_skip};
use crate::worker::Python;
use crate::worker::environment::find;
use crate::{Data, Extensions, Outcome, Writer};
use serde_json::json;
use std::ffi::OsStr;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// So that a test that goes wrong fails, and doesn't hang.
const LONG: Duration = Duration::from_secs(60);

/// The sample's folder.
fn sample() -> PathBuf {
    workspace().join("extensions/samples/python/ext-py-threshold")
}

/// The sample's package, with `edit` done to each file's text, and `more` files.
fn package(edit: impl Fn(&str, String) -> String, more: &[(&str, &str)]) -> Vec<u8> {
    let mut writer = Writer::new();
    for name in ["manifest.toml", "pyproject.toml", "uv.lock", "threshold.py"] {
        let text = std::fs::read_to_string(sample().join(name)).unwrap();
        writer.file(name, edit(name, text).as_bytes()).unwrap();
    }
    for (name, text) in more {
        writer.file(name, text.as_bytes()).unwrap();
    }
    writer.finish().unwrap()
}

fn as_it_is(_: &str, text: String) -> String {
    text
}

/// Edits only file `name`, `from` becoming `to`.
fn with(
    name: &'static str,
    from: &'static str,
    to: &'static str,
) -> impl Fn(&str, String) -> String {
    move |file, text| {
        if file != name {
            return text;
        }
        assert!(text.contains(from), "{from} in {name}");
        text.replace(from, to)
    }
}

const ID: &str = "org.tetera.samples.threshold";

fn open(scratch: &Scratch) -> Extensions {
    Extensions::open(&scratch.0.join("extensions")).unwrap()
}

/// What installing `package` is refused for, and that it leaves nothing.
fn refused(package: Vec<u8>, making: Python) -> String {
    let scratch = Scratch::new();
    let mut extensions = open(&scratch);
    extensions.set_python(making);
    let error = extensions.install(Cursor::new(package)).unwrap_err();
    assert!(!extensions.root().join(ID).exists(), "it left something");
    assert!(extensions.next().unwrap().extensions.is_empty());
    error.message().to_owned()
}

#[test]
fn uv_is_the_one_given_or_named_or_on_the_path_or_at_home() {
    let scratch = Scratch::new();
    let place = |name: &str| {
        let folder = scratch.0.join(name);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("uv"), "").unwrap();
        folder
    };
    let (given, named) = (place("given").join("uv"), place("named").join("uv"));
    let (first, second) = (place("first"), place("second"));
    let home = scratch.0.join("home");
    let at_home = place("home/.local/bin").join("uv");
    let empty = scratch.0.join("empty");
    let path = std::env::join_paths([&empty, &first, &second]).unwrap();
    let none = std::env::join_paths([&empty]).unwrap();
    let find = |g: Option<&Path>, n: Option<&Path>, p: &OsStr, h: Option<&Path>| {
        find(g, n.map(Path::as_os_str), Some(p), h.map(Path::as_os_str))
    };
    let home = Some(home.as_path());
    assert_eq!(find(Some(&given), Some(&named), &path, home), Ok(given));
    assert_eq!(find(None, Some(&named), &path, home), Ok(named));
    assert_eq!(find(None, None, &path, home), Ok(first.join("uv")));
    assert_eq!(find(None, None, &none, home), Ok(at_home));
    // One that is named must be there: another isn't taken in its place.
    let gone = empty.join("uv");
    let why = find(Some(&gone), None, &path, home).unwrap_err();
    assert!(
        why.starts_with("uv isn't where the configuration says"),
        "{why}"
    );
    let why = find(None, Some(&gone), &path, home).unwrap_err();
    assert!(why.starts_with("uv isn't where TETERA_UV says"), "{why}");
    for home in [None, Some(empty.as_path())] {
        let why = find(None, None, &none, home).unwrap_err();
        assert!(
            why.starts_with("uv isn't found, and Python extensions need it"),
            "{why}"
        );
    }
}

#[test]
fn without_uv_a_python_extension_isnt_installed_and_a_rust_one_is() {
    let nowhere = || Python {
        uv: Some("/no/such/uv".into()),
        ..Python::default()
    };
    let why = refused(package(as_it_is, &[]), nowhere());
    assert_eq!(why, "uv isn't where the configuration says: /no/such/uv");
    let scratch = Scratch::new();
    let mut extensions = open(&scratch);
    extensions.set_python(nowhere());
    let rust = super::installed::package("1.0.0", "readme");
    assert!(extensions.install(Cursor::new(rust)).unwrap().changed);
}

#[test]
fn a_package_that_has_teteras_own_folder_is_refused() {
    let more = [(".tetera/nodes.json", "{}")];
    let why = refused(package(as_it_is, &more), Python::default());
    assert!(why.contains("its package has a `.tetera`"), "{why}");
}

#[test]
fn it_installs_with_its_libraries_and_a_start_runs_it_without_python() {
    python_or_skip!();
    let scratch = Scratch::new();
    let extensions = open(&scratch);
    let done = extensions
        .install(Cursor::new(package(as_it_is, &[])))
        .unwrap();
    assert_eq!((done.id.as_str(), done.changed), (ID, true));
    let folder = extensions.root().join(ID).join("0.1.0");
    assert!(folder.join(".tetera/venv/bin/python").exists());
    let kept = std::fs::read_to_string(folder.join(".tetera/nodes.json")).unwrap();
    assert!(kept.contains("samples.threshold") && kept.contains("Samples above it are kept."));
    assert!(extensions.python().is_empty(), "at the next start");
    drop(extensions);

    let log = folder.join(".tetera/worker.log");
    std::fs::remove_file(&log).unwrap();
    let mut extensions = open(&scratch);
    extensions.load();
    let [found] = extensions.python() else {
        panic!("{:?}", extensions.plan())
    };
    let found = found.extension();
    assert_eq!(found.description.nodes[0].id, "samples.threshold");
    assert!(!log.exists(), "no worker was started");

    let mut worker = found.launch.start(LONG).unwrap();
    assert_eq!(worker.describe(&found.manifest).unwrap(), found.description);
    let image = |samples: [u8; 4]| Data::U8 {
        width: 2,
        height: 2,
        channels: 1,
        samples: samples.to_vec(),
    };
    let made = worker
        .run(
            "samples.threshold",
            json!({ "level": 100 }),
            &[image([0, 100, 101, 255])],
        )
        .unwrap();
    assert_eq!(made, [image([0, 0, 101, 255]), Data::Scalar(2.0)]);
}

#[test]
fn the_sdk_is_this_teteras_at_each_start() {
    python_or_skip!();
    let scratch = Scratch::new();
    let extensions = open(&scratch);
    extensions
        .install(Cursor::new(package(as_it_is, &[])))
        .unwrap();
    let sdk = extensions.root().join(".sdk/tetera_ext/protocol.py");
    std::fs::write(&sdk, "an older one's").unwrap();
    drop(extensions);
    let mut extensions = open(&scratch);
    extensions.load();
    let text = std::fs::read_to_string(&sdk).unwrap();
    assert!(text.contains("class Channel"));
    // Without a Python extension, it isn't there.
    let scratch = Scratch::new();
    let mut extensions = open(&scratch);
    extensions.load();
    assert!(!extensions.root().join(".sdk").exists());
}

#[test]
fn an_install_that_fails_leaves_nothing_and_says_why() {
    python_or_skip!();
    let cases = [
        // A version of NumPy that there isn't, so that none is kept from before.
        (
            package(
                |name, text| match name {
                    "uv.lock" => text
                        .replace("2.5.5", "99.0.0")
                        .replace("https://files.pythonhosted.org", "file:///no/such"),
                    _ => text,
                },
                &[],
            ),
            "its environment can't be made. The last it printed:",
        ),
        (
            package(with("uv.lock", "version = 1", "version = [["), &[]),
            "its environment can't be made. The last it printed:",
        ),
        (
            package(with("manifest.toml", ">=3.12", ">=3.99"), &[]),
            "its environment can't be made. The last it printed:",
        ),
        (
            package(with("threshold.py", "import numpy", "import no_such"), &[]),
            "No module named 'no_such'",
        ),
        (
            package(
                with("threshold.py", "samples.threshold\"", "samples.other\""),
                &[],
            ),
            "it describes nodes [\"samples.other\"], and its manifest provides",
        ),
        (
            package(
                with(
                    "manifest.toml",
                    "entry = \"threshold\"",
                    "entry = \"missing\"",
                ),
                &[],
            ),
            "No module named 'missing'",
        ),
    ];
    let making = || Python {
        install_limit: LONG,
        start_limit: LONG,
        ..Python::default()
    };
    for (package, why) in cases {
        let said = refused(package, making());
        assert!(
            said.starts_with(&format!("{ID} 0.1.0 can't be installed: ")) && said.contains(why),
            "{why}: {said}"
        );
    }
}

#[test]
fn a_failure_after_its_environment_is_made_leaves_nothing_either() {
    python_or_skip!();
    for step in ["rename", "state"] {
        let scratch = Scratch::new();
        let extensions = open(&scratch);
        extensions.fail_at(Some(step));
        let package = || Cursor::new(package(as_it_is, &[]));
        assert!(extensions.install(package()).is_err(), "{step}");
        assert!(
            !extensions.root().join(ID).exists(),
            "{step} left something"
        );
        extensions.fail_at(None);
        assert!(extensions.install(package()).unwrap().changed, "{step}");
    }
}

#[test]
fn a_newer_version_that_fails_leaves_the_one_installed() {
    python_or_skip!();
    let scratch = Scratch::new();
    let extensions = open(&scratch);
    extensions
        .install(Cursor::new(package(as_it_is, &[])))
        .unwrap();
    let newer = |name: &str, text: String| {
        let text = with("manifest.toml", "0.1.0", "0.2.0")(name, text);
        with("threshold.py", "import numpy", "import no_such")(name, text)
    };
    extensions
        .install(Cursor::new(package(newer, &[])))
        .unwrap_err();
    let mut names: Vec<String> = std::fs::read_dir(extensions.root().join(ID))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    assert_eq!(names, ["0.1.0", "state.json"]);
    drop(extensions);
    let mut extensions = open(&scratch);
    extensions.load();
    assert_eq!(extensions.python().len(), 1);
}

/// A uv that sleeps, or does nothing: it stands in for one that hangs, or one that lies.
fn false_uv(scratch: &Scratch, does: &str) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let uv = scratch.0.join("uv");
    std::fs::write(&uv, format!("#!/bin/sh\necho said\n{does}\n")).unwrap();
    std::fs::set_permissions(&uv, std::fs::Permissions::from_mode(0o755)).unwrap();
    uv
}

#[test]
fn an_environment_that_takes_too_long_is_given_up() {
    let scratch = Scratch::new();
    let making = Python {
        uv: Some(false_uv(&scratch, "exec sleep 600")),
        install_limit: Duration::from_millis(500),
        ..Python::default()
    };
    let start = Instant::now();
    let why = refused(package(as_it_is, &[]), making);
    assert!(
        why.ends_with("making its environment took too long. The last it printed:\nsaid"),
        "{why}"
    );
    assert!(start.elapsed() < LONG);
}

#[test]
fn an_environment_that_isnt_there_after_all_is_refused() {
    let scratch = Scratch::new();
    let making = Python {
        uv: Some(false_uv(&scratch, "exit 0")),
        ..Python::default()
    };
    let why = refused(package(as_it_is, &[]), making);
    assert!(
        why.contains("its Python, ") && why.contains("didn't start"),
        "{why}"
    );
}

#[test]
fn what_is_missing_or_wrong_at_a_start_fails_its_plan_and_not_the_server() {
    python_or_skip!();
    let installed = Scratch::new();
    let extensions = open(&installed);
    extensions
        .install(Cursor::new(package(as_it_is, &[])))
        .unwrap();
    drop(extensions);
    let ours = installed
        .0
        .join("extensions")
        .join(ID)
        .join("0.1.0/.tetera");
    let nodes = ours.join("nodes.json");
    let good = std::fs::read_to_string(&nodes).unwrap();
    let fails = || {
        let mut extensions = open(&installed);
        extensions.load();
        assert!(extensions.python().is_empty());
        match &extensions.plan().get(ID).unwrap().outcome {
            Outcome::Failed(why) => why.clone(),
            other => panic!("{other:?}"),
        }
    };
    for (text, why) in [
        (
            good.replace("samples.threshold", "samples.other"),
            "it describes nodes",
        ),
        (
            good.replace("\"cuda\": false", "\"cuda\": true"),
            "runs on the GPU",
        ),
        (good[..good.len() / 2].to_owned(), "its nodes can't be read"),
    ] {
        assert_ne!(text, good);
        std::fs::write(&nodes, text).unwrap();
        let said = fails();
        assert!(said.contains(why), "{said}");
    }
    std::fs::remove_file(&nodes).unwrap();
    assert!(fails().contains("install it again, with another version"));
    std::fs::write(&nodes, &good).unwrap();
    std::fs::rename(ours.join("venv"), ours.join("gone")).unwrap();
    assert!(fails().starts_with("its environment is missing"));
    std::fs::rename(ours.join("gone"), ours.join("venv")).unwrap();
    let mut extensions = open(&installed);
    extensions.load();
    assert_eq!(extensions.python().len(), 1);
}

#[test]
fn every_worker_is_listed_and_stopped_together() {
    python_or_skip!();
    let scratch = Scratch::new();
    let extensions = open(&scratch);
    extensions
        .install(Cursor::new(package(as_it_is, &[])))
        .unwrap();
    drop(extensions);
    let mut extensions = open(&scratch);
    extensions.load();
    let image = Data::U8 {
        width: 1,
        height: 1,
        channels: 1,
        samples: vec![200],
    };
    let run =
        || extensions.python()[0].run("samples.threshold", json!({}), std::slice::from_ref(&image));
    run().unwrap();
    let workers = extensions.workers();
    assert_eq!(workers.len(), 1);
    assert_eq!(workers[0].id, ID);
    let process = Path::new("/proc").join(workers[0].pid.unwrap().to_string());
    assert!(process.exists());
    extensions.stop_workers();
    assert!(!process.exists());
    assert_eq!(run().unwrap_err(), "the server is stopping");
}

#[test]
fn a_start_clears_the_shared_memory_of_ended_processes() {
    let mut ended = std::process::Command::new("true").spawn().unwrap();
    let left = Path::new("/dev/shm").join(format!("tetera-{}-1", ended.id()));
    ended.wait().unwrap();
    std::fs::write(&left, b"left").unwrap();
    open(&Scratch::new());
    assert!(!left.exists());
}

#[test]
fn one_that_is_disabled_isnt_read() {
    python_or_skip!();
    let scratch = Scratch::new();
    let extensions = open(&scratch);
    extensions
        .install(Cursor::new(package(as_it_is, &[])))
        .unwrap();
    extensions.disable(ID).unwrap();
    drop(extensions);
    let mut extensions = open(&scratch);
    extensions.load();
    assert!(extensions.python().is_empty());
}

/// A wheel of a library `tinylib`, and the lock file of a project that needs it.
fn wheelhouse(scratch: &Scratch) -> (PathBuf, String) {
    let folder = scratch.0.join("wheels");
    std::fs::create_dir_all(&folder).unwrap();
    let code = r#"
import sys, zipfile, hashlib, pathlib
wheel = pathlib.Path(sys.argv[1]) / "tinylib-1.0-py3-none-any.whl"
info = "tinylib-1.0.dist-info/"
with zipfile.ZipFile(wheel, "w") as z:
    z.writestr("tinylib.py", "ANSWER = 42\n")
    z.writestr(info + "METADATA", "Metadata-Version: 2.1\nName: tinylib\nVersion: 1.0\n")
    z.writestr(info + "WHEEL", "Wheel-Version: 1.0\nRoot-Is-Purelib: true\nTag: py3-none-any\n")
    z.writestr(info + "RECORD", "")
print(hashlib.sha256(wheel.read_bytes()).hexdigest())
"#;
    let hash =
        python::printed(&mut python::python(["-c", code, folder.to_str().unwrap()])).unwrap();
    let lock = format!(
        r#"version = 1
requires-python = ">=3.12"

[[package]]
name = "tiny"
version = "0.1.0"
source = {{ virtual = "." }}
dependencies = [{{ name = "tinylib" }}]

[package.metadata]
requires-dist = [{{ name = "tinylib" }}]

[[package]]
name = "tinylib"
version = "1.0"
source = {{ registry = "https://pypi.org/simple" }}
wheels = [
    {{ url = "https://files.pythonhosted.org/tinylib-1.0-py3-none-any.whl", hash = "sha256:{hash}" }},
]
"#
    );
    (folder, lock)
}

#[test]
fn a_wheelhouse_stands_in_for_the_network_and_its_wheels_must_be_the_locks() {
    python_or_skip!();
    let scratch = Scratch::new();
    let (wheels, lock) = wheelhouse(&scratch);
    let making = Python {
        wheelhouse: Some(wheels.clone()),
        install_limit: LONG,
        ..Python::default()
    };
    let uv = making.find_uv().unwrap();
    let project = "[project]\nname = \"tiny\"\nversion = \"0.1.0\"\nrequires-python = \">=3.12\"\n\
                   dependencies = [\"tinylib\"]\n";
    let make = |name: &str, lock: &str| {
        let folder = scratch.0.join(name);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("pyproject.toml"), project).unwrap();
        std::fs::write(folder.join("uv.lock"), lock).unwrap();
        making.make(&uv, &folder, ">=3.12").map(|()| folder)
    };
    let folder = make("good", &lock).unwrap();
    let mut asked = std::process::Command::new(folder.join(".tetera/venv/bin/python"));
    asked.args(["-c", "import tinylib; print(tinylib.ANSWER)"]);
    assert_eq!(python::printed(&mut asked).unwrap(), "42");

    let at = lock.find("sha256:").unwrap() + "sha256:".len();
    let mut other = lock.clone();
    other.replace_range(at..at + 64, &"0".repeat(64));
    let why = make("other", &other).unwrap_err();
    assert!(
        why.contains("can't be made") && why.to_lowercase().contains("hash"),
        "{why}"
    );
    std::fs::remove_dir_all(&wheels).unwrap();
    let why = make("none", &lock).unwrap_err();
    assert!(why.contains("its environment can't be made"), "{why}");
}
