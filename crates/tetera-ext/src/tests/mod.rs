//! The manifest, the reader's guards and the writer.

mod artifacts;
mod calls;
mod colour;
mod deepzoom;
mod depth;
mod environment;
mod gpu;
mod histo;
mod installed;
mod libraries;
mod loader;
mod manifest;
mod nodes;
mod package;
mod panels;
mod process;
#[allow(
    dead_code,
    reason = "the tests take what they need of tetera-shm's helper"
)]
#[path = "../../../tetera-shm/src/tests/python.rs"]
mod python;
mod python_artifacts;
mod python_workflows;
mod raw;
mod scans;
mod stitch;
mod supervised;
mod volume;
mod worker;
mod workflows;
mod zstack;

use crate::{Package, Refusal, Writer};
use raw::Raw;
use std::io::Cursor;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

/// A folder of the test's own, removed when it drops.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("tetera-ext-test-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A sound manifest for a Rust extension, every field given.
const MANIFEST: &str = r#"id = "org.example.invert"
name = "Invert"
publisher = "Example"
version = "1.2.3"
license = "MIT OR Apache-2.0"
description = "Inverts an image's samples."
extension-api = "^1"
kind = "rust"
permissions = ["gpu"]

[provides]
nodes = ["example.invert"]

[rust]
library = "lib/libinvert.so"
"#;

/// The manifest with `from` replaced by `to`, which must be in it.
fn with(from: &str, to: &str) -> String {
    assert!(MANIFEST.contains(from), "`{from}` isn't in the manifest");
    MANIFEST.replace(from, to)
}

/// A library's bytes: an x86-64 shared object's ELF header, and some more.
fn library() -> Vec<u8> {
    let mut bytes = raw::elf(3, 62);
    bytes.resize(4_096, 0x90);
    bytes
}

/// A sound package, written by the writer.
fn good() -> Vec<u8> {
    let mut writer = Writer::new();
    writer
        .file("manifest.toml", MANIFEST.as_bytes())
        .unwrap()
        .file("lib/libinvert.so", &library())
        .unwrap()
        .file("README.md", b"# Invert\n")
        .unwrap();
    writer.finish().unwrap()
}

/// A sound package's entries, written by hand, for a hostile one to add to.
fn sound() -> Vec<Raw> {
    vec![
        Raw::stored("manifest.toml", MANIFEST.as_bytes()),
        Raw::deflated("lib/libinvert.so", &library()),
    ]
}

/// The sound entries and `more`, zipped by hand.
fn hostile(more: impl IntoIterator<Item = Raw>) -> Vec<u8> {
    let mut entries = sound();
    entries.extend(more);
    raw::zip(&entries)
}

/// Why `bytes` are refused.
fn refused(bytes: Vec<u8>) -> Refusal {
    match Package::read(Cursor::new(bytes)) {
        Ok(package) => panic!(
            "a package was taken: {:?}",
            package
                .entries()
                .iter()
                .map(|e| &e.name)
                .collect::<Vec<_>>()
        ),
        Err(refusal) => refusal,
    }
}

/// Python is run, or the test skipped.
macro_rules! python_or_skip {
    () => {
        if !python::enabled() {
            eprintln!("skipped: set TETERA_PYTHON=1 to run Python tests");
            return;
        }
    };
}
use python_or_skip;
