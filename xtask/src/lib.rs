//! Tetera's workspace tasks, run as `cargo xtask <task>`:
//!
//! - `layering` checks the layer rules of ADR-0005;
//! - `links` checks the relative links and anchors in the repository's Markdown (P4.12b);
//! - `gate <quick|phase|checkpoint|milestone>` runs a local gate of plan §8;
//! - `mutants` runs cargo-mutants with each mutant built from clean, safe from WSL's clock;
//! - `ext` runs the extension kit, `tetera-kit` (P2.08a);
//! - `app` builds the app and serves it from the server, or with Vite, or checks it (P4.01b);
//! - `doctor` checks this machine's tools, disk and memory;
//! - `perf` measures Tetera against plan §6.15's budgets (P1.21, P2.08b);
//! - `soak` runs the virtual instrument under load, watching for growth (P1.21).
//!
//! The gates check the app in `web/` too (P4.01a): its lint, types, tests and build; and
//! `web licences` and `web advisories`, what it ships and the tools that build it (P4.01a′);
//! and its end-to-end specs, those the change reaches, each test with a server of its own
//! (P4.01b).
//!
//! Everything runs on Linux, in WSL. The local gates are the merge gate: GitHub runs
//! nothing (ADR-0005).

pub mod advisories;
pub mod app;
pub mod cli;
pub mod doctor;
pub mod e2e;
pub mod exec;
pub mod gate;
pub mod layering;
pub mod licences;
pub mod links;
pub mod metadata;
pub mod mutants;
pub mod perf;
pub mod reach;
pub mod runner;
pub mod soak;
pub mod stress;
pub mod toml_lite;
pub mod web;
