//! Tetera's dataset store, L2 (plan §6.2 and §6.9, ADR-0021): projects of datasets under the
//! data root, each dataset's frames in OME-Zarr v3 with OME-NGFF 0.5's metadata, its
//! `metadata.json` and a JPEG thumbnail, and their index in SQLite.
//!
//! - [`store`]: the store: projects, and datasets written through a [`DatasetWriter`], listed
//!   once finished; one abandoned leaves nothing behind. Results (P1.19a), derived from a
//!   dataset, beside it.
//! - [`change`]: each change to what the store holds, told; and renaming, and a project deleted
//!   (P4.08a).
//! - [`dataset`]: a dataset's folder: its OME-Zarr image, metadata and thumbnail, read back;
//!   raw, grey or colour frames.
//! - [`index`]: the index of projects, datasets and their files.
//! - [`framelog`]: the scratch frame log: raw frames appended to segment files as fast as the
//!   camera makes them.
//! - [`ingest`](mod@ingest): a frame log into a dataset, step by step, stopped when told.
//! - [`named`]: what the user saves by name, as JSON, in `tetera.db`: [`recipes`] (P1.19b),
//!   and [`templates`], reports' (P4.10d″).
//! - [`artifact`]: artifacts, the outputs of known kinds kept with a dataset (P2.07a).
//! - [`export`](mod@export): a dataset as an OME-TIFF, or a frame as a TIFF or PNG, in its
//!   `exports/` (P1.19c); [`export::tiff`] and [`export::png`] read them back, and what other
//!   programs write (P4.08c).
//! - [`import`](mod@import): a PNG, TIFF or JPEG made a dataset (P4.08c).

pub mod annotations;
pub mod artifact;
pub mod calibration;
pub mod change;
pub mod dataset;
pub mod export;
pub mod framelog;
pub mod import;
pub mod index;
pub mod ingest;
pub mod named;
pub mod recipes;
pub mod reports;
pub mod store;
pub mod templates;

pub use annotations::Annotated;
pub use artifact::{
    ArtifactInfo, ArtifactWriter, Brick, Contents, Kind, MadeArtifact, Maker, NewArtifact, Pixels,
    PyramidReader, Region, VolumeReader,
};
pub use change::{Change, What};
pub use dataset::{
    About, DatasetReader, DatasetSpec, Derivation, FrameInfo, Metadata, Samples, Stack,
};
pub use export::ExportFormat;
pub use framelog::{FrameLog, FrameLogWriter, LogEntry, LogHeader};
pub use index::{DatasetInfo, FileInfo, Index, Project};
pub use ingest::{ingest, ingest_first};
pub use named::{Named, Saved};
pub use recipes::Recipes;
pub use reports::{ReportText, ShapesText, TableText};
pub use store::{DatasetWriter, Store};
pub use templates::Templates;

#[cfg(test)]
mod tests;
