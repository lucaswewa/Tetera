//! The manifest, the reader's guards and the writer.

mod manifest;
mod package;
mod raw;

use crate::{Package, Refusal, Writer};
use raw::Raw;
use std::io::Cursor;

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
