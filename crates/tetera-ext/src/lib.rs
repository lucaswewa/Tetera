//! Tetera's extensions, L3 (plan §6.12, ADR-0025): packages, written by others and
//! installed by Tetera's user, that add nodes, workflows and panels.
//!
//! - [`installed`]: the extensions installed in the data root, each change acted on at the
//!   next start, and the load plan each start makes.
//! - [`manifest`]: `manifest.toml`, what a package is, what it gives and what it asks for,
//!   read against this Tetera's extension API.
//! - [`package`]: a `.tetx` read and checked, guarded so that a hostile one is refused before
//!   a byte of it is written anywhere; its SHA-256; whether this Tetera can take it.
//! - [`refusal`]: why a package is refused, and by which guard.
//! - [`writer`]: a `.tetx` written, for the tests, the examples and `cargo xtask ext pack`.
//!
//! The `extensions` Thing comes in P2.01c, loading in P2.02a.

pub mod installed;
pub mod manifest;
pub mod package;
pub mod refusal;
pub mod writer;

pub use installed::{Extensions, Install, Outcome, Pending, Plan, Planned, State};
pub use manifest::{Code, EXTENSION_API, Kind, Manifest, Permission, Provides};
pub use package::{Entry, Limits, Package};
pub use refusal::{Guard, Refusal};
pub use writer::Writer;

#[cfg(test)]
mod tests;
