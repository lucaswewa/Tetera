//! Artifacts (P2.07a, ADR-0030): outputs of known kinds, kept with the dataset or the result
//! that they belong to.
//!
//! - **What one holds** is [`Contents`], of one of six [`Kind`]s. It is checked before anything
//!   is written ([`kinds`]).
//! - **Where it is kept:** a folder of its own in the dataset's `artifacts/`, with its
//!   `artifact.json` ([`write`](mod@write)).
//! - **It is listed once it is finished.** One that is dropped unfinished, or left by a crash,
//!   leaves nothing behind.
//! - **A pyramid is read back by regions** ([`read`]), for deep zoom (P3.03a).
//! - **A volume is kept in levels,** made when it is finished, and read back by boxes
//!   ([`volume`]), for the browser (P3.07a).

pub mod kinds;
pub mod read;
mod regions;
pub mod volume;
pub mod write;

use crate::index::FileInfo;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tetera_core::UtcTime;

pub use kinds::{Contents, Kind, NewArtifact, Pixels};
pub use read::{PyramidReader, Region};
pub use volume::{Brick, VolumeReader};
pub use write::ArtifactWriter;

/// The artifacts' folder in a dataset's.
pub const ARTIFACTS: &str = "artifacts";
/// An artifact's own description, in its folder.
pub const DESCRIPTION: &str = "artifact.json";
/// An extension's report's file: its Markdown.
pub const MARKDOWN: &str = "report.md";
/// A report's page's file (P4.10d): the report made whole.
pub const PAGE: &str = "report.html";

/// What made an artifact.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Maker {
    /// The extension's id: none if Tetera made it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extension: Option<String>,
    /// The extension's version, or Tetera's.
    pub version: String,
    /// The node's id, or the workflow's.
    pub id: String,
    /// Its parameters.
    #[serde(default)]
    pub parameters: serde_json::Value,
}

/// An artifact made, its pixels with it, and not kept yet: an extension's (P2.07a′).
#[derive(Debug, Clone, PartialEq)]
pub struct MadeArtifact {
    /// Its id.
    pub id: String,
    /// What it is.
    pub new: NewArtifact,
    /// Its parts' pixels, in order.
    pub parts: Vec<Pixels>,
    /// What made it.
    pub maker: Maker,
}

/// An artifact, as the index has it, and as its `artifact.json` says.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ArtifactInfo {
    /// Its id.
    pub id: String,
    /// The dataset it is kept with.
    pub dataset: String,
    /// Its kind.
    pub kind: Kind,
    /// Its name.
    pub name: String,
    /// What it is, in a sentence.
    #[serde(default)]
    pub summary: String,
    /// The dataset's frame that it is about, if it is about one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<u64>,
    /// When it was made.
    pub created: UtcTime,
    /// What made it.
    pub maker: Maker,
    /// Its provenance's key, if it was made by a run of a recipe.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub key: Option<String>,
    /// What it holds: a table's columns, an image's size, and so on.
    pub about: serde_json::Value,
    /// Its files, by their paths in the dataset's folder.
    #[serde(default)]
    pub files: Vec<FileInfo>,
}
