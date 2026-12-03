//! New extensions made, tested and packed; what can't be; and Python's (`TETERA_PYTHON=1`).

use crate::{Language, Packed, Tools, create, pack};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use tetera_ext::{Extensions, Install, Package};

/// A folder of the test's own, removed when it drops.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("tetera-kit-{}-{n}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    /// The tools, building in the folder.
    fn tools(&self) -> Tools {
        Tools {
            target: Some(self.0.join("target")),
            ..Tools::default()
        }
    }

    /// Tools whose uv says that every lock file is right.
    fn agreeing(&self) -> Tools {
        Tools {
            uv: Some("/bin/true".into()),
            ..self.tools()
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn names(packed: &Packed) -> Vec<&str> {
    packed.files.iter().map(|(name, _)| name.as_str()).collect()
}

/// Changes `file`'s `from` to `to`, while `run` runs.
fn changed<T>(file: &Path, from: &str, to: &str, run: impl FnOnce() -> T) -> T {
    let text = fs::read_to_string(file).unwrap();
    assert!(text.contains(from), "{from} in {text}");
    fs::write(file, text.replace(from, to)).unwrap();
    let done = run();
    fs::write(file, text).unwrap();
    done
}

#[test]
fn a_rust_extension_is_made_tested_and_packed() {
    let scratch = Scratch::new();
    let tools = scratch.tools();
    let folder = create(Language::Rust, "org.example.my-own", &scratch.0).unwrap();
    assert_eq!(folder, scratch.0.join("ext-my-own"));
    let tested = Command::new(&tools.cargo)
        .args(["test", "--offline", "--quiet", "--release"])
        .env("CARGO_TARGET_DIR", scratch.0.join("target"))
        .current_dir(&folder)
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&tested.stdout);
    assert!(tested.status.success(), "{tested:?}");
    assert!(said.contains("2 passed"), "{said}");

    fs::write(folder.join("LICENSE-MIT"), "A licence.").unwrap();
    let packed = pack(&folder, None, &tools).unwrap();
    assert_eq!(
        packed.path,
        folder.join("dist/org.example.my-own-0.1.0.tetx")
    );
    assert_eq!(
        (&*packed.id, &*packed.version),
        ("org.example.my-own", "0.1.0")
    );
    assert_eq!(
        names(&packed),
        [
            "LICENSE-MIT",
            "README.md",
            "lib/libext_my_own.so",
            "manifest.toml"
        ]
    );
    let bytes = fs::read(&packed.path).unwrap();
    let read = Package::read(std::io::Cursor::new(&bytes)).unwrap();
    assert_eq!(
        (read.sha256_hex(), bytes.len() as u64),
        (packed.sha256.clone(), packed.bytes)
    );
    // It installs, and the next start loads it.
    let root = scratch.0.join("extensions");
    let mut extensions = Extensions::open(&root).unwrap();
    let installed = extensions.install(std::io::Cursor::new(&bytes)).unwrap();
    assert!(matches!(installed, Install { .. }));
    extensions = Extensions::open(&root).unwrap();
    let loaded = extensions.load();
    assert_eq!(loaded.len(), 1, "{:?}", extensions.plan());

    // Packed again, elsewhere, it is the same.
    let again = pack(&folder, Some(&scratch.0.join("packages")), &tools).unwrap();
    assert_eq!(again.sha256, packed.sha256);
    assert!(again.path.starts_with(scratch.0.join("packages")));

    // Its library is the one that is packed, built in release, also if it is an `rlib` too and
    // uses a crate with a library of its own.
    let helper = scratch.0.join("helper");
    fs::create_dir_all(helper.join("src")).unwrap();
    fs::write(helper.join("src/lib.rs"), "pub fn helps() {}").unwrap();
    let both = "crate-type = [\"cdylib\", \"rlib\"]";
    let text = format!("[package]\nname = \"helper\"\nversion = \"0.1.0\"\n[lib]\n{both}\n");
    fs::write(helper.join("Cargo.toml"), text).unwrap();
    let cargo = folder.join("Cargo.toml");
    let with = format!("{both}\n[dependencies.helper]\npath = {helper:?}\n");
    let library = changed(&cargo, "crate-type = [\"cdylib\"]", &with, || {
        tools.library(&folder)
    });
    let own = scratch.0.join("target/release/libext_my_own.so");
    assert_eq!(library.unwrap(), own);

    // What can't be packed, and why. The package that was there stays as it was.
    let manifest = folder.join("manifest.toml");
    let lib = folder.join("src/lib.rs");
    for (file, from, to, said) in [
        (
            &cargo,
            "panic = \"unwind\"",
            "panic = \"abort\"",
            "its panics don't unwind",
        ),
        (
            &cargo,
            "\"cdylib\"",
            "\"rlib\"",
            "it builds no library that Tetera can load",
        ),
        (
            &lib,
            "pub struct Gain;",
            "pub struct Loss;",
            "cargo can't build it",
        ),
        (
            &manifest,
            "extension-api = \"^1\"",
            "extension-api = \"^9\"",
            "the extension API ^9",
        ),
        (
            &manifest,
            "nodes = [",
            "panels = [\"my_own.panel\"]\nnodes = [",
            "its package wouldn't install: ",
        ),
    ] {
        fs::remove_file(&packed.path).unwrap();
        let why = changed(file, from, to, || pack(&folder, None, &tools)).unwrap_err();
        assert!(why.contains(said), "{why}: {said}");
        let left: Vec<_> = fs::read_dir(folder.join("dist")).unwrap().collect();
        assert!(left.is_empty(), "{left:?}");
        fs::write(&packed.path, "kept").unwrap();
        let _ = changed(file, from, to, || pack(&folder, None, &tools)).unwrap_err();
        assert_eq!(fs::read(&packed.path).unwrap(), b"kept");
    }
    let without = Tools {
        cargo: "/no/cargo".into(),
        ..tools
    };
    let why = pack(&folder, None, &without).unwrap_err();
    assert!(why.contains("cargo doesn't start"), "{why}");
}

#[test]
fn a_python_package_has_the_extensions_files_and_no_others() {
    let scratch = Scratch::new();
    let folder = create(Language::Python, "org.example.mine", &scratch.0).unwrap();
    for (name, text) in [
        ("tables/levels.csv", "1,2"),
        ("tables/__pycache__/levels.pyc", "."),
        ("tables/tests/kept.py", "pass"),
        (".venv/bin/python", "."),
        ("__pycache__/ext_mine.pyc", "."),
        ("dist/old.txt", "."),
        ("old-0.1.0.tetx", "."),
    ] {
        let path = folder.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let packed = pack(&folder, None, &scratch.agreeing()).unwrap();
    assert_eq!(
        names(&packed),
        [
            "README.md",
            "ext_mine.py",
            "manifest.toml",
            "pyproject.toml",
            "tables/levels.csv",
            "tables/tests/kept.py",
            "uv.lock",
        ]
    );
    assert_eq!(packed.files[4].1, 3);

    let refusing = Tools {
        uv: Some("/bin/false".into()),
        ..scratch.tools()
    };
    let why = pack(&folder, None, &refusing).unwrap_err();
    assert!(
        why.contains("its uv.lock isn't what its pyproject.toml asks for"),
        "{why}"
    );
    let none = Tools {
        uv: Some("/no/uv".into()),
        ..scratch.tools()
    };
    let why = pack(&folder, None, &none).unwrap_err();
    assert!(why.contains("uv"), "{why}");
    std::os::unix::fs::symlink("/etc/hostname", folder.join("tables/host")).unwrap();
    let why = pack(&folder, None, &scratch.agreeing()).unwrap_err();
    assert!(
        why.contains("tables/host: it is a link, or not a file"),
        "{why}"
    );
}

#[test]
fn what_cant_be_made_leaves_nothing() {
    let scratch = Scratch::new();
    for id in [
        "mine",
        "org.example.Mine",
        "org.example.",
        "org..mine",
        "",
        "org.example.a/b",
    ] {
        for language in [Language::Rust, Language::Python] {
            let why = create(language, id, &scratch.0).unwrap_err();
            assert!(why.contains("the manifest gives the id"), "{id}: {why}");
        }
    }
    assert_eq!(fs::read_dir(&scratch.0).unwrap().count(), 0);
    let there = scratch.0.join("ext-mine");
    fs::create_dir(&there).unwrap();
    let why = create(Language::Rust, "org.example.mine", &scratch.0).unwrap_err();
    assert!(why.contains("ext-mine: File exists"), "{why}");
    assert_eq!(fs::read_dir(&there).unwrap().count(), 0);
    let why = pack(&there, None, &scratch.tools()).unwrap_err();
    assert!(
        why.contains("ext-mine/manifest.toml: No such file"),
        "{why}"
    );
}

#[test]
fn a_new_extension_is_filled_in() {
    let scratch = Scratch::new();
    for language in [Language::Rust, Language::Python] {
        let id = format!("org.example.a-{language:?}").to_lowercase();
        let folder = create(language, &id, &scratch.0).unwrap();
        let mut folders = vec![folder.clone()];
        while let Some(next) = folders.pop() {
            for entry in fs::read_dir(next).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                    continue;
                }
                let text = fs::read_to_string(&path).unwrap();
                for name in [
                    "{id}",
                    "{crate}",
                    "{module}",
                    "{node}",
                    "{name}",
                    "{publisher}",
                    "{tetera}",
                    "{folder}",
                    "{newest}",
                ] {
                    assert!(!text.contains(name), "{name} in {}", path.display());
                }
            }
        }
        let manifest = fs::read_to_string(folder.join("manifest.toml")).unwrap();
        assert!(manifest.contains("publisher = \"Example\""), "{manifest}");
        let name = format!("name = \"A {language:?}\"").to_lowercase();
        assert!(manifest.to_lowercase().contains(&name), "{manifest}");
    }
}

#[test]
fn a_python_extension_is_made_tested_packed_and_installed() {
    if !std::env::var("TETERA_PYTHON").is_ok_and(|v| v == "1") {
        eprintln!("skipped: set TETERA_PYTHON=1 to run Python tests");
        return;
    }
    let scratch = Scratch::new();
    // Its name comes first among the lock file's packages.
    let folder = create(Language::Python, "org.example.a-b", &scratch.0).unwrap();
    let uv = tetera_ext::worker::Python::default().find_uv().unwrap();
    let tested = Command::new(&uv)
        .args(["run", "--locked", "pytest"])
        .current_dir(&folder)
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&tested.stdout);
    assert!(
        tested.status.success() && said.contains("1 passed"),
        "{tested:?}"
    );
    let packed = pack(&folder, None, &scratch.tools()).unwrap();
    let mut extensions = Extensions::open(&scratch.0.join("extensions")).unwrap();
    extensions
        .install(fs::File::open(&packed.path).unwrap())
        .unwrap();
    extensions = Extensions::open(&scratch.0.join("extensions")).unwrap();
    extensions.load();
    assert_eq!(extensions.python().len(), 1, "{:?}", extensions.plan());

    // Its libraries changed, and not its lock file.
    let project = folder.join("pyproject.toml");
    let why = changed(&project, "numpy>=2.3", "numpy>=2.2", || {
        pack(&folder, None, &scratch.tools())
    });
    let why = why.unwrap_err();
    assert!(why.contains("run `uv lock` in its folder"), "{why}");
}
