//! Installed extensions: each change, each across a start, and what a failure or a crash
//! leaves.

use super::{MANIFEST, Scratch, library, with};
use crate::installed::{INCOMING, STATE};
use crate::{Extensions, Outcome, Package, Pending, State, Writer};
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use tetera_core::ErrorKind;

const ID: &str = "org.example.invert";

/// The sound package at `version`, its README saying `readme`.
pub(super) fn package(version: &str, readme: &str) -> Vec<u8> {
    let manifest = with("version = \"1.2.3\"", &format!("version = \"{version}\""));
    let mut writer = Writer::new();
    writer
        .file("manifest.toml", manifest.as_bytes())
        .unwrap()
        .file("lib/libinvert.so", &library())
        .unwrap()
        .file("README.md", readme.as_bytes())
        .unwrap();
    writer.finish().unwrap()
}

/// The extensions' folder in a scratch data root.
fn root(scratch: &Scratch) -> PathBuf {
    scratch.0.join("extensions")
}

fn install(extensions: &Extensions, bytes: Vec<u8>) -> crate::Install {
    extensions.install(Cursor::new(bytes)).unwrap()
}

fn state(root: &Path) -> State {
    serde_json::from_slice(&fs::read(root.join(ID).join(STATE)).unwrap()).unwrap()
}

pub(super) fn outcome(plan: &crate::Plan) -> Option<(String, Outcome)> {
    plan.get(ID).map(|p| {
        (
            p.state
                .as_ref()
                .map(|s| s.version.clone())
                .unwrap_or_default(),
            p.outcome.clone(),
        )
    })
}

fn loads(version: &str) -> Option<(String, Outcome)> {
    Some((version.into(), Outcome::Load))
}

/// The names in a folder, sorted.
fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .map(|entries| {
            entries
                .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

#[test]
fn a_package_installs_for_the_next_start_and_loads_at_it() {
    let scratch = Scratch::new();
    let root = root(&scratch);
    let extensions = Extensions::open(&root).unwrap();
    assert!(extensions.plan().extensions.is_empty());
    assert_eq!(names(&root), [INCOMING]);
    assert_eq!(extensions.incoming(), root.join(INCOMING));
    assert_eq!(extensions.root(), root);
    assert!(format!("{extensions:?}").contains(&format!("{root:?}")));
    let bytes = package("1.2.3", "# Invert\n");
    let sha = Package::read(Cursor::new(bytes.clone()))
        .unwrap()
        .sha256_hex();
    let done = install(&extensions, bytes);
    assert_eq!(
        (done.id.as_str(), done.version.as_str(), done.changed),
        (ID, "1.2.3", true)
    );
    assert_eq!(done.sha256, sha);
    // Nothing loads until the next start.
    assert!(extensions.plan().extensions.is_empty());
    assert_eq!(outcome(&extensions.next().unwrap()), loads("1.2.3"));
    assert_eq!(
        extensions.pending().unwrap(),
        [Pending {
            id: ID.into(),
            now: None,
            next: loads("1.2.3")
        }]
    );
    let folder = root.join(ID);
    assert_eq!(names(&folder), ["1.2.3", STATE]);
    assert_eq!(
        fs::read(folder.join("1.2.3/lib/libinvert.so")).unwrap(),
        library()
    );
    assert_eq!(
        fs::read_to_string(folder.join("1.2.3/manifest.toml")).unwrap(),
        MANIFEST
    );
    assert_eq!(
        state(&root),
        State {
            version: "1.2.3".into(),
            sha256: sha,
            enabled: true,
            remove: false
        }
    );
    drop(extensions);

    let extensions = Extensions::open(&root).unwrap();
    let planned = extensions.plan().get(ID).unwrap();
    assert_eq!(planned.outcome, Outcome::Load);
    assert_eq!(planned.manifest.as_ref().unwrap().id, ID);
    assert_eq!(extensions.plan().loading().count(), 1);
    assert!(extensions.pending().unwrap().is_empty());
}

#[test]
fn the_same_package_again_changes_nothing() {
    let scratch = Scratch::new();
    let root = root(&scratch);
    let extensions = Extensions::open(&root).unwrap();
    install(&extensions, package("1.2.3", "# Invert\n"));
    let before = fs::read(root.join(ID).join(STATE)).unwrap();
    let again = install(&extensions, package("1.2.3", "# Invert\n"));
    assert!(!again.changed);
    assert_eq!(fs::read(root.join(ID).join(STATE)).unwrap(), before);
}

#[test]
fn the_same_id_and_version_from_another_package_is_refused() {
    let scratch = Scratch::new();
    let root = root(&scratch);
    let extensions = Extensions::open(&root).unwrap();
    install(&extensions, package("1.2.3", "# Invert\n"));
    let error = extensions
        .install(Cursor::new(package("1.2.3", "# Invert, rebuilt\n")))
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::InvalidArgument);
    assert!(
        error.message().contains(
            "org.example.invert 1.2.3 is installed from another package; give this one another version"
        ),
        "{error}"
    );
    assert_eq!(
        fs::read_to_string(root.join(ID).join("1.2.3/README.md")).unwrap(),
        "# Invert\n"
    );
}

#[test]
fn a_hostile_package_is_refused_and_nothing_is_written() {
    let scratch = Scratch::new();
    let root = root(&scratch);
    let extensions = Extensions::open(&root).unwrap();
    let bytes = super::hostile([super::raw::Raw::stored("../evil.sh", b"x")]);
    let error = extensions.install(Cursor::new(bytes)).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::InvalidArgument);
    assert!(error.message().contains("climbs out"), "{error}");
    assert_eq!(names(&root), [INCOMING]);
    assert!(!scratch.0.join("evil.sh").exists());
}

#[test]
fn a_newer_version_is_installed_beside_and_the_older_cleared_at_the_next_start() {
    let scratch = Scratch::new();
    let root = root(&scratch);
    let extensions = Extensions::open(&root).unwrap();
    install(&extensions, package("1.2.3", "# Invert\n"));
    drop(extensions);
    let extensions = Extensions::open(&root).unwrap();
    extensions.disable(ID).unwrap();
    install(&extensions, package("1.3.0", "# Invert 1.3\n"));
    // It keeps being disabled, and the version this start loaded stays until the next.
    assert_eq!(state(&root).version, "1.3.0");
    assert!(!state(&root).enabled);
    assert_eq!(names(&root.join(ID)), ["1.2.3", "1.3.0", STATE]);
    assert_eq!(
        extensions.pending().unwrap(),
        [Pending {
            id: ID.into(),
            now: loads("1.2.3"),
            next: Some(("1.3.0".into(), Outcome::Disabled)),
        }]
    );
    // The older one again, before the start: its folder may be in use.
    let error = extensions
        .install(Cursor::new(package("1.2.3", "# Invert\n")))
        .unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Busy);
    assert!(
        error.message().contains("kept until the next start"),
        "{error}"
    );
    drop(extensions);

    let extensions = Extensions::open(&root).unwrap();
    assert_eq!(names(&root.join(ID)), ["1.3.0", STATE]);
    assert_eq!(
        outcome(extensions.plan()),
        Some(("1.3.0".into(), Outcome::Disabled))
    );
}

#[test]
fn enable_disable_and_remove_change_only_the_next_start() {
    let scratch = Scratch::new();
    let root = root(&scratch);
    let extensions = Extensions::open(&root).unwrap();
    install(&extensions, package("1.2.3", "# Invert\n"));
    drop(extensions);
    let start = || Extensions::open(&root).unwrap();

    let extensions = start();
    assert!(!extensions.disable(ID).unwrap().enabled);
    assert_eq!(outcome(extensions.plan()), loads("1.2.3"));
    assert_eq!(
        outcome(&extensions.next().unwrap()),
        Some(("1.2.3".into(), Outcome::Disabled))
    );
    drop(extensions);

    let extensions = start();
    assert_eq!(
        outcome(extensions.plan()),
        Some(("1.2.3".into(), Outcome::Disabled))
    );
    assert!(extensions.enable(ID).unwrap().enabled);
    assert_eq!(outcome(&extensions.next().unwrap()), loads("1.2.3"));
    assert!(extensions.remove(ID).unwrap().remove);
    assert_eq!(
        outcome(&extensions.next().unwrap()),
        Some(("1.2.3".into(), Outcome::Removed))
    );
    // Enabling withdraws the removal; removing asks it again.
    assert!(!extensions.enable(ID).unwrap().remove);
    assert!(extensions.remove(ID).unwrap().remove);
    assert!(root.join(ID).exists());
    drop(extensions);

    let extensions = start();
    assert_eq!(
        outcome(extensions.plan()),
        Some(("1.2.3".into(), Outcome::Removed))
    );
    assert!(!root.join(ID).exists());
    assert!(extensions.pending().unwrap().is_empty());
    drop(extensions);
    let extensions = start();
    assert!(extensions.plan().extensions.is_empty());

    for error in [
        extensions.enable(ID).unwrap_err(),
        extensions.disable(ID).unwrap_err(),
        extensions.remove(ID).unwrap_err(),
        extensions.remove("../escape").unwrap_err(),
    ] {
        assert_eq!(error.kind(), ErrorKind::NotFound, "{error}");
    }
}

#[test]
fn a_failure_part_way_through_an_install_leaves_nothing() {
    let scratch = Scratch::new();
    let root = root(&scratch);
    let extensions = Extensions::open(&root).unwrap();
    for step in [
        "unpack manifest.toml",
        "unpack lib/libinvert.so",
        "unpack README.md",
        "rename",
        "state",
    ] {
        extensions.fail_at(Some(step));
        let error = extensions
            .install(Cursor::new(package("1.2.3", "# Invert\n")))
            .unwrap_err();
        assert!(error.message().contains(step), "{step}: {error}");
        assert_eq!(names(&root), [INCOMING], "{step}");
        assert!(extensions.next().unwrap().extensions.is_empty(), "{step}");
    }
    extensions.fail_at(None);
    install(&extensions, package("1.2.3", "# Invert\n"));

    // An upgrade that fails leaves the version installed as it was.
    for step in ["unpack lib/libinvert.so", "rename", "state"] {
        extensions.fail_at(Some(step));
        assert!(
            extensions
                .install(Cursor::new(package("1.3.0", "# Invert 1.3\n")))
                .is_err()
        );
        assert_eq!(state(&root).version, "1.2.3", "{step}");
        assert!(!root.join(ID).join("1.3.0").exists(), "{step}");
        assert!(!root.join(ID).join(".partial").exists(), "{step}");
        assert_eq!(outcome(&extensions.next().unwrap()), loads("1.2.3"));
    }
    extensions.fail_at(None);
    install(&extensions, package("1.3.0", "# Invert 1.3\n"));
    assert_eq!(state(&root).version, "1.3.0");
}

#[test]
fn a_state_write_that_fails_part_way_leaves_the_last_state() {
    let scratch = Scratch::new();
    let root = root(&scratch);
    let extensions = Extensions::open(&root).unwrap();
    install(&extensions, package("1.2.3", "# Invert\n"));
    extensions.fail_at(Some("state"));
    assert!(extensions.disable(ID).is_err());
    assert!(extensions.remove(ID).is_err());
    assert!(state(&root).enabled);
    assert!(!state(&root).remove);
    assert_eq!(outcome(&extensions.next().unwrap()), loads("1.2.3"));
    drop(extensions);
    // The torn new state, half of it written, is a leftover the start clears.
    let torn = fs::read(root.join(ID).join("state.json.new")).unwrap();
    assert!(torn.len() > 20, "{torn:?}");
    assert!(serde_json::from_slice::<State>(&torn).is_err());
    let extensions = Extensions::open(&root).unwrap();
    assert_eq!(outcome(extensions.plan()), loads("1.2.3"));
    assert_eq!(names(&root.join(ID)), ["1.2.3", STATE]);
}

#[test]
fn a_torn_state_is_refused_not_half_read() {
    let scratch = Scratch::new();
    let root = root(&scratch);
    let extensions = Extensions::open(&root).unwrap();
    install(&extensions, package("1.2.3", "# Invert\n"));
    drop(extensions);
    fs::write(root.join(ID).join(STATE), "{\"version\": \"1.2.3\", \"sha2").unwrap();
    let extensions = Extensions::open(&root).unwrap();
    let planned = extensions.plan().get(ID).unwrap();
    assert!(planned.state.is_none());
    match &planned.outcome {
        Outcome::Failed(why) => assert!(why.contains("its state can't be read"), "{why}"),
        other => panic!("{other:?}"),
    }
    // Nothing is cleared from an extension whose state can't be read.
    assert_eq!(names(&root.join(ID)), ["1.2.3", STATE]);
    assert!(extensions.enable(ID).is_err());
    // It can still be removed.
    assert!(extensions.remove(ID).unwrap().remove);
    drop(extensions);
    let extensions = Extensions::open(&root).unwrap();
    assert_eq!(extensions.plan().get(ID).unwrap().outcome, Outcome::Removed);
    assert!(!root.join(ID).exists());
}

#[test]
fn what_a_crash_leaves_is_cleared_at_a_start() {
    let scratch = Scratch::new();
    let root = root(&scratch);
    let extensions = Extensions::open(&root).unwrap();
    install(&extensions, package("1.2.3", "# Invert\n"));
    drop(extensions);
    let folder = root.join(ID);
    fs::create_dir_all(folder.join(".partial/lib")).unwrap();
    fs::write(folder.join(".partial/lib/half.so"), b"\x7fEL").unwrap();
    fs::create_dir_all(folder.join("0.9.0")).unwrap();
    fs::write(folder.join("state.json.new"), b"{\"vers").unwrap();
    // An install that stopped before its first state.
    let other = root.join("org.example.blur");
    fs::create_dir_all(other.join("0.3.0")).unwrap();
    fs::write(other.join("0.3.0/manifest.toml"), b"id = ").unwrap();
    fs::write(root.join(INCOMING).join("upload-1.tetx"), b"PK").unwrap();

    let extensions = Extensions::open(&root).unwrap();
    assert_eq!(names(&folder), ["1.2.3", STATE]);
    assert!(!other.exists());
    assert!(names(&root.join(INCOMING)).is_empty());
    assert_eq!(extensions.plan().extensions.len(), 1);
    assert_eq!(outcome(extensions.plan()), loads("1.2.3"));
}

#[test]
fn an_extension_this_tetera_can_no_longer_take_fails_its_plan() {
    let scratch = Scratch::new();
    let root = root(&scratch);
    let extensions = Extensions::open(&root).unwrap();
    install(&extensions, package("1.2.3", "# Invert\n"));
    drop(extensions);
    let manifest = root.join(ID).join("1.2.3/manifest.toml");
    let failed = |why: &str| {
        let extensions = Extensions::open(&root).unwrap();
        match &extensions.plan().get(ID).unwrap().outcome {
            Outcome::Failed(said) => assert!(said.contains(why), "{said}"),
            other => panic!("{other:?}"),
        }
    };
    fs::write(&manifest, with("\"^1\"", "\"^2\"")).unwrap();
    failed("it needs the extension API ^2, and this Tetera offers 1.1.0");
    fs::write(&manifest, with("org.example.invert", "org.example.other")).unwrap();
    failed("its folder holds org.example.other 1.2.3, not org.example.invert 1.2.3");
    fs::write(&manifest, with("\"1.2.3\"", "\"1.2.4\"")).unwrap();
    failed("its folder holds org.example.invert 1.2.4");
    fs::remove_dir_all(root.join(ID).join("1.2.3")).unwrap();
    failed("its files are missing");
    let extensions = Extensions::open(&root).unwrap();
    assert_eq!(
        extensions.plan().get(ID).unwrap().outcome.words(),
        format!(
            "fails: its files are missing: {}: No such file or directory (os error 2)",
            root.join(ID).join("1.2.3").display()
        )
    );
}

#[test]
fn what_isnt_an_extensions_folder_is_left_alone() {
    let scratch = Scratch::new();
    let root = root(&scratch);
    fs::create_dir_all(root.join("notes")).unwrap();
    fs::write(root.join("README.txt"), b"mine").unwrap();
    fs::write(root.join("org.example.file"), b"a file, not a folder").unwrap();
    let extensions = Extensions::open(&root).unwrap();
    assert!(extensions.plan().extensions.is_empty());
    assert_eq!(
        names(&root),
        [INCOMING, "README.txt", "notes", "org.example.file"]
    );
}

#[test]
fn outcomes_say_themselves() {
    assert_eq!(Outcome::Load.words(), "loads");
    assert_eq!(Outcome::Disabled.words(), "disabled");
    assert_eq!(Outcome::Removed.words(), "removed");
    assert_eq!(Outcome::Failed("why".into()).words(), "fails: why");
}

#[test]
fn a_state_that_cant_be_read_for_another_reason_fails_and_is_kept() {
    let scratch = Scratch::new();
    let root = root(&scratch);
    let extensions = Extensions::open(&root).unwrap();
    install(&extensions, package("1.2.3", "# Invert\n"));
    drop(extensions);
    // A folder where the state should be: reading it fails, but not as missing.
    let path = root.join(ID).join(STATE);
    fs::remove_file(&path).unwrap();
    fs::create_dir(&path).unwrap();
    let extensions = Extensions::open(&root).unwrap();
    match &extensions.plan().get(ID).unwrap().outcome {
        Outcome::Failed(why) => assert!(why.contains("can't be read"), "{why}"),
        other => panic!("{other:?}"),
    }
    assert!(root.join(ID).join("1.2.3").exists());
}
