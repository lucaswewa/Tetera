//! The reader: a sound package, then each guard on its own hostile package.

use super::raw::{self, Raw};
use super::{MANIFEST, good, hostile, library, refused, sound, with};
use crate::package::copy_exactly;
use crate::{Entry, Guard, Limits, Package, Writer};
use std::io::Cursor;
use tetera_core::digest;

fn refused_by(bytes: Vec<u8>, guard: Guard, words: &str) {
    let refusal = refused(bytes);
    assert_eq!(refusal.guard, guard, "{refusal}");
    assert!(
        refusal.reason.contains(words),
        "`{refusal}` doesn't say `{words}`"
    );
}

#[test]
fn a_package_is_read_with_its_manifest_its_entries_and_its_sha_256() {
    let bytes = good();
    let package = Package::read(Cursor::new(bytes.clone())).unwrap();
    assert_eq!(package.manifest().id, "org.example.invert");
    let names: Vec<_> = package.entries().iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["manifest.toml", "lib/libinvert.so", "README.md"]);
    assert!(package.entries().iter().all(|e| !e.folder));
    assert_eq!(package.unpacked(), (MANIFEST.len() + 4_096 + 9) as u64);
    assert_eq!(package.sha256(), digest::sha256(&bytes));
    assert_eq!(package.sha256_hex(), digest::hex(&digest::sha256(&bytes)));
}

#[test]
fn the_same_files_make_the_same_package_and_the_same_sha_256() {
    assert_eq!(good(), good());
    let once = Package::read(Cursor::new(good())).unwrap();
    let twice = Package::read(Cursor::new(good())).unwrap();
    assert_eq!(once.sha256(), twice.sha256());
    let mut writer = Writer::new();
    writer
        .file("manifest.toml", MANIFEST.as_bytes())
        .unwrap()
        .file("lib/libinvert.so", &library())
        .unwrap()
        .file("README.md", b"# Invert, again\n")
        .unwrap();
    let other = Package::read(Cursor::new(writer.finish().unwrap())).unwrap();
    assert_ne!(once.sha256(), other.sha256());
}

#[test]
fn the_writer_refuses_a_name_the_reader_would() {
    let mut writer = Writer::new();
    for name in ["../x", "/x", "a//b", "a\\b"] {
        assert!(writer.file(name, b"").is_err(), "{name}");
    }
}

#[test]
fn folders_are_taken_and_said_to_be_folders() {
    let mut folder = Raw::stored("lib/", b"");
    folder.mode = 0o040_755;
    let mut entries = vec![folder];
    entries.extend(sound());
    let package = Package::read(Cursor::new(raw::zip(&entries))).unwrap();
    assert!(package.entries()[0].folder);
    assert_eq!(package.entries()[0].name, "lib");
}

#[test]
fn a_python_package_needs_its_project_and_its_lock_file() {
    let manifest = with("kind = \"rust\"", "kind = \"python\"").replace(
        "[rust]\nlibrary = \"lib/libinvert.so\"",
        "[python]\nrequires-python = \">=3.12\"\nentry = \"invert\"",
    );
    let mut entries = vec![
        Raw::stored("manifest.toml", manifest.as_bytes()),
        Raw::stored("pyproject.toml", b"[project]\nname = \"invert\"\n"),
    ];
    refused_by(
        raw::zip(&entries),
        Guard::Missing,
        "the manifest needs `uv.lock`, which isn't in the package",
    );
    entries.push(Raw::stored("uv.lock", b"version = 1\n"));
    let package = Package::read(Cursor::new(raw::zip(&entries))).unwrap();
    assert_eq!(
        package.manifest().code.paths(),
        ["pyproject.toml", "uv.lock"]
    );
}

#[test]
fn a_rust_package_needs_its_library_as_a_file() {
    let manifest = Raw::stored("manifest.toml", MANIFEST.as_bytes());
    refused_by(
        raw::zip(std::slice::from_ref(&manifest)),
        Guard::Missing,
        "needs `lib/libinvert.so`",
    );
    let mut folder = Raw::stored("lib/libinvert.so/", b"");
    folder.mode = 0o040_755;
    refused_by(
        raw::zip(&[manifest, folder]),
        Guard::Missing,
        "needs `lib/libinvert.so`",
    );
}

#[test]
fn a_library_must_be_an_x86_64_shared_object() {
    let package = |bytes: Vec<u8>| {
        raw::zip(&[
            Raw::stored("manifest.toml", MANIFEST.as_bytes()),
            Raw::deflated("lib/libinvert.so", &bytes),
        ])
    };
    let elf = |at: usize, value: u8| {
        let mut bytes = library();
        bytes[at] = value;
        bytes
    };
    for (bytes, why) in [
        (b"#!/bin/sh\necho hello\n".to_vec(), "isn't an ELF file"),
        (library()[..40].to_vec(), "isn't an ELF file"),
        (elf(4, 1), "isn't 64-bit"),
        (elf(5, 2), "isn't little-endian"),
        (elf(16, 2), "isn't a shared object (its type is 2)"),
        (elf(18, 183), "is built for AArch64"),
        (elf(18, 40), "is built for Arm"),
        (elf(18, 3), "is built for x86"),
        (elf(18, 243), "is built for RISC-V"),
        (elf(18, 99), "is built for machine 99"),
    ] {
        refused_by(package(bytes), Guard::Platform, why);
    }
    assert!(Package::read(Cursor::new(package(library()))).is_ok());
}

#[test]
fn what_isnt_a_zip_from_its_first_byte_is_refused() {
    refused_by(b"not a zip at all".to_vec(), Guard::Zip, "isn't a zip");
    refused_by(Vec::new(), Guard::Zip, "isn't a zip");
    let mut prefixed = b"#!/bin/sh\nexit 0\n".to_vec();
    prefixed.extend(hostile([]));
    refused_by(prefixed, Guard::Zip, "");
}

#[test]
fn a_package_needs_a_sound_manifest_at_its_root() {
    refused_by(
        raw::zip(&[Raw::deflated("lib/libinvert.so", &library())]),
        Guard::Manifest,
        "has no `manifest.toml` at its root",
    );
    refused_by(
        raw::zip(&[Raw::stored("docs/manifest.toml", MANIFEST.as_bytes())]),
        Guard::Manifest,
        "has no `manifest.toml` at its root",
    );
    refused_by(
        raw::zip(&[Raw::deflated("manifest.toml", &vec![b'#'; (1 << 20) + 1])]),
        Guard::Manifest,
        "more than 1048576",
    );
    let mut largest = MANIFEST.to_owned();
    largest.push('#');
    largest.push_str(&"x".repeat((1 << 20) - largest.len()));
    let bytes = raw::zip(&[
        Raw::deflated("manifest.toml", largest.as_bytes()),
        Raw::deflated("lib/libinvert.so", &library()),
    ]);
    assert!(
        Package::read(Cursor::new(bytes)).is_ok(),
        "a manifest of 1 MiB exactly"
    );
    refused_by(
        raw::zip(&[Raw::stored("manifest.toml", &[0xff, 0xfe, 0x00])]),
        Guard::Manifest,
        "isn't UTF-8",
    );
    refused_by(
        raw::zip(&[Raw::stored(
            "manifest.toml",
            with("\"^1\"", "\"^2\"").as_bytes(),
        )]),
        Guard::Api,
        "needs the extension API ^2",
    );
}

#[test]
fn a_name_that_climbs_out_is_refused() {
    for name in ["../evil.sh", "lib/../../evil.sh", "lib/.."] {
        refused_by(
            hostile([Raw::stored(name, b"x")]),
            Guard::Traversal,
            &format!("`{name}` climbs out of the package with `..`"),
        );
    }
    refused_by(
        hostile([Raw::stored("/etc/profile.d/evil.sh", b"x")]),
        Guard::Traversal,
        "`/etc/profile.d/evil.sh` is an absolute path",
    );
}

#[test]
fn a_name_that_isnt_a_plain_relative_path_is_refused() {
    for (name, why) in [
        ("lib\\evil.dll", "has a backslash"),
        ("lib//evil.so", "has an empty part"),
        ("./evil.so", "has a `.` part"),
        ("evil\u{1b}[2J.so", "has a control character"),
        ("evil\n.so", "has a control character"),
    ] {
        refused_by(hostile([Raw::stored(name, b"x")]), Guard::Name, why);
    }
    let mut latin1 = Raw::stored("x", b"x");
    latin1.name = b"caf\xe9.txt".to_vec();
    refused_by(hostile([latin1]), Guard::Name, "isn't UTF-8");
    let mut empty = Raw::stored("x", b"");
    empty.name = Vec::new();
    refused_by(hostile([empty]), Guard::Name, "an empty name");
}

#[test]
fn links_and_whatever_isnt_a_file_or_a_folder_are_refused() {
    let mut link = Raw::stored("lib/libc.so", b"../../../lib/x86_64-linux-gnu/libc.so.6");
    link.mode = 0o120_777;
    refused_by(
        hostile([link]),
        Guard::Link,
        "`lib/libc.so` is a symbolic link",
    );
    for mode in [0o010_644, 0o060_644, 0o140_755] {
        let mut odd = Raw::stored("odd", b"");
        odd.mode = mode;
        refused_by(
            hostile([odd]),
            Guard::Link,
            "is neither a file nor a folder",
        );
    }
}

#[test]
fn an_encrypted_entry_is_refused() {
    let mut secret = Raw::stored("secret.bin", b"x");
    secret.flags = 1;
    refused_by(
        hostile([secret]),
        Guard::Encrypted,
        "`secret.bin` is encrypted",
    );
}

#[test]
fn only_stored_and_deflated_entries_are_read() {
    for method in [12, 14, 93, 99] {
        let mut odd = Raw::stored("data.bin", b"x");
        odd.method = method;
        refused_by(
            hostile([odd]),
            Guard::Method,
            "only stored and deflated are read",
        );
    }
}

#[test]
fn a_bomb_that_says_less_than_it_unpacks_is_refused() {
    let bomb = Raw::deflated("weights.bin", &vec![0; 1 << 20]).saying(1_024);
    refused_by(
        hostile([bomb]),
        Guard::Overrun,
        "`weights.bin` unpacks to more than the 1024 bytes it says",
    );
}

#[test]
fn the_readers_own_limit_holds_whatever_unpacks_the_entry() {
    let entry = Entry {
        name: "weights.bin".into(),
        size: 10,
        folder: false,
    };
    let copy = |n: usize| {
        let mut out = Vec::new();
        copy_exactly(Cursor::new(vec![7; n]), &entry, &mut out).map(|()| out.len())
    };
    assert_eq!(copy(10), Ok(10));
    let refusal = copy(11).unwrap_err();
    assert_eq!(refusal.guard, Guard::Overrun, "{refusal}");
    assert!(refusal.reason.contains("more than the 10 bytes it says"));
    let refusal = copy(9).unwrap_err();
    assert_eq!(refusal.guard, Guard::Checksum, "{refusal}");
    assert!(
        refusal
            .reason
            .contains("unpacks to 9 bytes, not the 10 it says")
    );
}

#[test]
fn an_entry_that_unpacks_to_less_than_it_says_is_refused() {
    let short = Raw::deflated("weights.bin", &[7; 100]).saying(1_000);
    refused_by(hostile([short]), Guard::Checksum, "weights.bin");
}

#[test]
fn a_bad_checksum_is_refused() {
    let mut stored = Raw::stored("data.bin", b"the data");
    stored.crc ^= 1;
    refused_by(
        hostile([stored]),
        Guard::Checksum,
        "`data.bin` fails its checksum",
    );
    let mut deflated = Raw::deflated("data.bin", &[1; 70_000]);
    deflated.crc ^= 1;
    refused_by(hostile([deflated]), Guard::Checksum, "fails its checksum");
    let mut broken = Raw::deflated("data.bin", b"the data");
    broken.data[0] = 0b110;
    refused_by(hostile([broken]), Guard::Checksum, "doesn't inflate");
}

#[test]
fn names_the_same_or_differing_only_in_case_are_refused() {
    refused_by(
        hostile([
            Raw::stored("README.md", b"a"),
            Raw::stored("README.md", b"b"),
        ]),
        Guard::Duplicate,
        "two entries have the same name",
    );
    refused_by(
        hostile([
            Raw::stored("README.md", b"a"),
            Raw::stored("readme.MD", b"b"),
        ]),
        Guard::Duplicate,
        "`readme.MD` and `README.md` are the same name, or differ only in case",
    );
    let mut folder = Raw::stored("docs/", b"");
    folder.mode = 0o040_755;
    refused_by(
        hostile([folder, Raw::stored("docs", b"a file")]),
        Guard::Duplicate,
        "are the same name",
    );
}

#[test]
fn a_file_where_another_entry_needs_a_folder_is_refused() {
    refused_by(
        hostile([
            Raw::stored("docs", b"a file"),
            Raw::stored("docs/guide.md", b""),
        ]),
        Guard::Duplicate,
        "`docs/guide.md` needs `docs` to be a folder, and it is a file",
    );
    refused_by(
        hostile([
            Raw::stored("Docs", b"a file"),
            Raw::stored("docs/a/b.md", b""),
        ]),
        Guard::Duplicate,
        "needs `docs` to be a folder",
    );
}

#[test]
fn too_many_entries_are_refused() {
    let many = (0..10_000).map(|n| Raw::stored(&format!("data/{n:05}"), b""));
    refused_by(
        hostile(many),
        Guard::Entries,
        "the package has 10002 entries, more than 10000",
    );
    let small = Limits {
        entries: 3,
        ..Limits::default()
    };
    let bytes = hostile([Raw::stored("a", b""), Raw::stored("b", b"")]);
    let refusal = Package::read_with(Cursor::new(bytes), small).unwrap_err();
    assert_eq!(refusal.guard, Guard::Entries, "{refusal}");
    let bytes = hostile([Raw::stored("a", b"")]);
    assert!(Package::read_with(Cursor::new(bytes), small).is_ok());
}

#[test]
fn too_many_bytes_unpacked_are_refused_before_any_is_unpacked() {
    // Each says 3 GiB, and holds 1 KiB: the directory alone refuses them.
    let big = |name| Raw::deflated(name, &[0; 1_024]).saying(3 << 30);
    refused_by(
        hostile([big("a.bin"), big("b.bin")]),
        Guard::Size,
        "the package unpacks to more than 4294967296 bytes",
    );
    // The sound entries, and 1,500 bytes more.
    let small = Limits {
        bytes: (MANIFEST.len() + 4_096 + 1_500) as u64,
        ..Limits::default()
    };
    let bytes = hostile([Raw::stored("a.bin", &[0; 2_048])]);
    let refusal = Package::read_with(Cursor::new(bytes), small).unwrap_err();
    assert_eq!(refusal.guard, Guard::Size, "{refusal}");
    let bytes = hostile([Raw::stored("a.bin", &[0; 1_024])]);
    assert!(Package::read_with(Cursor::new(bytes), small).is_ok());
    let bytes = hostile([Raw::stored("a.bin", &[0; 1_500])]);
    let exactly = Package::read_with(Cursor::new(bytes), small);
    assert!(exactly.is_ok(), "exactly the limit: {exactly:?}");
}

#[test]
fn a_refusal_becomes_an_invalid_argument() {
    let error: tetera_core::Error = refused(b"nope".to_vec()).into();
    assert_eq!(error.kind(), tetera_core::ErrorKind::InvalidArgument);
    assert!(
        error
            .message()
            .starts_with("the package is refused: the package isn't a zip")
    );
}

#[test]
fn a_package_unpacks_into_a_fresh_folder_as_it_was_checked() {
    let scratch = super::Scratch::new();
    let mut folder = Raw::stored("docs/", b"");
    folder.mode = 0o040_755;
    let mut entries = sound();
    entries.extend([folder, Raw::stored("docs/a/b.md", b"# B\n")]);
    let bytes = raw::zip(&entries);
    let package = Package::read(Cursor::new(bytes.clone())).unwrap();
    let into = scratch.0.join("1.2.3");
    package.unpack(Cursor::new(bytes.clone()), &into).unwrap();
    assert_eq!(
        std::fs::read_to_string(into.join("manifest.toml")).unwrap(),
        MANIFEST
    );
    assert_eq!(
        std::fs::read(into.join("lib/libinvert.so")).unwrap(),
        library()
    );
    assert_eq!(std::fs::read(into.join("docs/a/b.md")).unwrap(), b"# B\n");
    assert!(into.join("docs").is_dir());
    // Into a folder that is there already: refused.
    let error = package.unpack(Cursor::new(bytes), &into).unwrap_err();
    assert!(error.message().contains("can't be written"), "{error}");
    // Other bytes than those read: refused before a byte is written.
    let elsewhere = scratch.0.join("other");
    let error = package.unpack(Cursor::new(good()), &elsewhere).unwrap_err();
    assert_eq!(error.kind(), tetera_core::ErrorKind::InvalidArgument);
    assert!(
        error
            .message()
            .contains("the package changed after it was read")
    );
    assert!(!elsewhere.exists());
}
