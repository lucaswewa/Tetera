//! The sample and fixture libraries, built by cargo once a run, into a target folder of their
//! own so that no build of the workspace waits on another. Std only, so that the example
//! `loader` can take it too.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

/// The crates built: the sample, and the fixtures the loader's tests need.
pub const CRATES: [&str; 20] = [
    "ext-colour",
    "ext-deepzoom",
    "ext-depth",
    "ext-hello",
    "ext-histo",
    "ext-invert",
    "ext-regions",
    "ext-scans",
    "ext-spiral-scan",
    "ext-stitch",
    "ext-volume",
    "ext-zstack",
    "ext-fixture-abi2",
    "ext-fixture-artifacts",
    "ext-fixture-bare",
    "ext-fixture-echo",
    "ext-fixture-gpu",
    "ext-fixture-panics",
    "ext-fixture-reader",
    "ext-fixture-workflow",
];

/// The workspace's root.
pub fn workspace() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Crate `name`'s library, built if this run hasn't yet.
pub fn library(name: &str) -> PathBuf {
    static BUILT: OnceLock<Result<PathBuf, String>> = OnceLock::new();
    let dir = BUILT
        .get_or_init(build)
        .as_ref()
        .unwrap_or_else(|e| panic!("the extensions' libraries won't build: {e}"));
    dir.join(format!("lib{}.so", name.replace('-', "_")))
}

/// Builds [`CRATES`]: the folder their libraries are in.
fn build() -> Result<PathBuf, String> {
    let target = workspace().join("target").join("extensions");
    // As what takes them is built, so that a release example times release code.
    let release = !cfg!(debug_assertions);
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
    let mut command = Command::new(cargo);
    command
        .arg("build")
        .arg("--quiet")
        .current_dir(workspace())
        .env("CARGO_TARGET_DIR", &target);
    if release {
        command.arg("--release");
    }
    for name in CRATES {
        command.args(["-p", name]);
    }
    let status = command.status().map_err(|e| e.to_string())?;
    if !status.success() {
        return Err(format!("cargo build: {status}"));
    }
    Ok(target.join(if release { "release" } else { "debug" }))
}
