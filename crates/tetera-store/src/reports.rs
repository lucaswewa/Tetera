//! What a report reads back of a dataset's artifacts (P4.10d): a table's cells, as its file has
//! them, annotations' shapes (P4.10d′), and a report's own text: an extension's Markdown, or a
//! page made whole.

use crate::artifact::kinds::{Kind, Shape, parse_csv};
use crate::artifact::{ARTIFACTS, ArtifactInfo, MARKDOWN, PAGE};
use crate::store::Store;
use tetera_core::{Error, Result};

/// A table's cells, as text: its columns' names, and each row's cells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableText {
    /// Its columns' names.
    pub columns: Vec<String>,
    /// Its rows, a cell for each column, empty where there is no value.
    pub rows: Vec<Vec<String>>,
}

/// Annotations, as their file has them: the frame's size, and the shapes in its pixels.
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
pub struct ShapesText {
    /// The frame's width, pixels.
    pub width: u32,
    /// The frame's height, pixels.
    pub height: u32,
    /// The shapes.
    pub shapes: Vec<Shape>,
}

/// A report's text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReportText {
    /// An extension's section, in Markdown.
    Markdown(String),
    /// A report made whole, one HTML page.
    Page(String),
}

/// A kind of artifact, as a sentence says it.
fn named(kind: Kind) -> &'static str {
    match kind {
        Kind::Image => "an image",
        Kind::Pyramid => "a pyramid",
        Kind::Volume => "a volume",
        Kind::Table => "a table",
        Kind::Annotations => "annotations",
        Kind::Report => "a report",
    }
}

impl Store {
    /// Artifact `id`, as the index has it, and its file `name`, read as text.
    fn artifact_text(&self, id: &str, kind: Kind, name: &str) -> Result<(ArtifactInfo, String)> {
        let (info, dir) = self.shared.index().artifact(id)?;
        if info.kind != kind {
            return Err(Error::invalid_argument(format!(
                "artifact {id} is {}, not {}",
                named(info.kind),
                named(kind)
            )));
        }
        let path = self
            .shared
            .root
            .join(dir)
            .join(ARTIFACTS)
            .join(id)
            .join(name);
        let text = std::fs::read_to_string(&path)
            .map_err(|e| Error::internal(format!("{}: {e}", path.display())))?;
        Ok((info, text))
    }

    /// Table `id`, and its cells. Refused for an artifact that isn't a table.
    pub fn table_text(&self, id: &str) -> Result<(ArtifactInfo, TableText)> {
        let (info, text) = self.artifact_text(id, Kind::Table, "table.csv")?;
        let mut rows = parse_csv(&text).into_iter();
        let columns = rows.next().unwrap_or_default();
        let rows = rows.collect();
        Ok((info, TableText { columns, rows }))
    }

    /// Annotations `id`, and their shapes. Refused for an artifact that isn't annotations.
    pub fn annotations_text(&self, id: &str) -> Result<(ArtifactInfo, ShapesText)> {
        let (info, text) = self.artifact_text(id, Kind::Annotations, "annotations.json")?;
        let shapes = serde_json::from_str(&text)
            .map_err(|e| Error::internal(format!("annotations {id}: {e}")))?;
        Ok((info, shapes))
    }

    /// Report `id`, and its text, by the file it keeps. Refused for an artifact that isn't a
    /// report.
    pub fn report_text(&self, id: &str) -> Result<(ArtifactInfo, ReportText)> {
        let (info, _) = self.shared.index().artifact(id)?;
        let page = info
            .files
            .iter()
            .any(|f| f.path.ends_with(&format!("/{PAGE}")));
        if page {
            let (info, html) = self.artifact_text(id, Kind::Report, PAGE)?;
            Ok((info, ReportText::Page(html)))
        } else {
            let (info, markdown) = self.artifact_text(id, Kind::Report, MARKDOWN)?;
            Ok((info, ReportText::Markdown(markdown)))
        }
    }
}
