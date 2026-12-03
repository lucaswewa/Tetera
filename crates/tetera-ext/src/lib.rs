//! Tetera's extensions, L3 (plan §6.12, ADR-0025): packages, written by others and
//! installed by Tetera's user, that add nodes, workflows and panels.
//!
//! - [`installed`]: the extensions installed in the data root, each change acted on at the
//!   next start, and the load plan each start makes.
//! - [`loader`]: each Rust extension a start loads, its library checked against ABI 1 and its
//!   manifest, and never unloaded (ADR-0026).
//! - [`nodes`]: an extension's node as a pipeline node, registered beside the stock nodes at
//!   a start (P2.03a).
//! - [`manifest`]: `manifest.toml`, what a package is, what it gives and what it asks for,
//!   read against this Tetera's extension API.
//! - [`package`]: a `.tetx` read and checked, guarded so that a hostile one is refused before
//!   a byte of it is written anywhere; its SHA-256; whether this Tetera can take it.
//! - [`refusal`]: why a package is refused, and by which guard.
//! - [`writer`]: a `.tetx` written, for the tests, the examples and `cargo xtask ext pack`.
//!
//! - [`calls`]: a node prepared into a step, run on the host's values, its outputs the host's,
//!   released once (P2.02b).
//!
//! - [`workflows`]: an extension's workflow checked, run on the instrument and cancelled
//!   (P2.06a).
//!
//! - [`panels`]: a UI panel, described as data and checked (P2.07b).
//!
//! - [`worker`]: the messages to and from a Python extension's worker (P2.04b).
//!
//! The `extensions` Thing is `tetera-api`'s (P2.01c).

mod artifacts;
pub mod calls;
#[cfg(feature = "cuda")]
mod device;
pub mod gpu;
mod host;
pub mod installed;
pub mod loader;
pub mod manifest;
pub mod nodes;
pub mod package;
pub mod panels;
pub mod refusal;
pub mod worker;
pub mod workflows;
pub mod writer;

pub use calls::{Data, Step};
pub use gpu::{HostGpu, Lent};
pub use installed::{Extensions, Install, Outcome, Pending, Plan, Planned, State};
pub use loader::Loaded;
pub use manifest::{Code, EXTENSION_API, Kind, Manifest, Permission, Provides};
pub use nodes::ExtensionNode;
pub use package::{Entry, Limits, Package};
pub use panels::Panel;
pub use refusal::{Guard, Refusal};
pub use workflows::{Answer, ExtensionWorkflow, Instrument, Run};
pub use writer::Writer;

#[cfg(test)]
mod tests;
