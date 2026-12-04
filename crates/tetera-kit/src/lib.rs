//! Tetera's extension kit (P2.08a, plan §6.12): a new extension from a template, an extension's
//! package, and its install on a server (P2.08a′). `cargo xtask ext` runs it.
//!
//! It is a program of its own, so that `xtask`, which runs the gates, doesn't depend on the
//! code that they check.

pub mod create;
pub mod install;
pub mod pack;

pub use create::{Language, create};
pub use install::{Installed, Server, Start};
pub use pack::{Packed, Tools, pack};

use std::path::{Path, PathBuf};

/// Tetera's folder, where this kit was built: a new extension finds the SDKs there.
pub fn tetera() -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    root.canonicalize().unwrap_or(root)
}

/// `what` failed at `path`: why.
fn at(what: &str, path: &Path, e: impl std::fmt::Display) -> String {
    format!("{what} {}: {e}", path.display())
}

#[cfg(test)]
mod tests;
