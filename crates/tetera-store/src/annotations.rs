//! The user's annotations (P4.10a, ADR-0044): shapes drawn on a dataset's frames, kept as an
//! `annotations` artifact a frame whose maker is the user; and a table's points, read back, to
//! count those in a shape.
//!
//! - **A frame's are replaced as one:** the new artifact is written, then the frame's old one
//!   removed, one save at a time, so that a frame never has two, nor none while it is saved.
//! - **Each is told** as the dataset's files changing.

pub mod measure;

use crate::artifact::kinds::{Contents, Kind, NewArtifact, Shape};
use crate::artifact::{ARTIFACTS, ArtifactInfo, Maker};
use crate::store::Store;
use serde::{Deserialize, Serialize};
use std::sync::PoisonError;
use tetera_core::{Error, Result};

/// The maker's id of the user's annotations.
pub const USER: &str = "user";

/// A frame's annotations that the user made.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, schemars::JsonSchema)]
pub struct Annotated {
    /// The frame, from 0.
    pub frame: u64,
    /// The artifact that keeps them.
    pub artifact: String,
    /// When they were saved.
    pub saved: tetera_core::UtcTime,
    /// The shapes.
    pub shapes: Vec<Shape>,
}

/// What an `annotations.json` holds.
#[derive(Deserialize)]
struct Kept {
    shapes: Vec<Shape>,
}

/// Whether `info` is the user's annotations.
fn users(info: &ArtifactInfo) -> bool {
    info.kind == Kind::Annotations && info.maker.extension.is_none() && info.maker.id == USER
}

impl Store {
    /// Dataset `dataset`'s annotations that the user made, by frame.
    pub fn annotations(&self, dataset: &str) -> Result<Vec<Annotated>> {
        let mut found: Vec<Annotated> = self
            .artifacts(dataset)?
            .into_iter()
            .filter(users)
            .map(|info| self.annotated(&info))
            .collect::<Result<_>>()?;
        found.sort_by_key(|one| one.frame);
        Ok(found)
    }

    /// Replaces the user's annotations of frame `frame` of dataset `dataset` with `shapes`,
    /// Tetera's `version` their maker's: the artifact kept, or none if there are no shapes, those
    /// of the frame then deleted. A frame it hasn't is not found; a shape that isn't within it is
    /// refused.
    pub fn save_annotations(
        &self,
        dataset: &str,
        frame: u64,
        shapes: Vec<Shape>,
        version: &str,
    ) -> Result<Option<Annotated>> {
        let _one = self.annotating();
        let info = self.dataset(dataset)?;
        if frame >= info.frames {
            return Err(Error::not_found(format!(
                "dataset {dataset} has {} frames, from 0: there is no frame {frame}",
                info.frames
            )));
        }
        let old = self.users_of(dataset, frame)?;
        let made = if shapes.is_empty() {
            None
        } else {
            let spec = self.read(dataset)?.metadata().spec.clone();
            let new = NewArtifact {
                name: "shapes".into(),
                summary: "Shapes drawn on the frame by the user.".into(),
                frame: Some(frame),
                contents: Contents::Annotations {
                    width: spec.width,
                    height: spec.height,
                    shapes,
                },
            };
            let maker = Maker {
                extension: None,
                version: version.to_owned(),
                id: USER.into(),
                parameters: serde_json::Value::Null,
            };
            let info = self.create_artifact(dataset, new, maker, None)?.finish()?;
            Some(self.annotated(&info)?)
        };
        self.remove_all(dataset, &old)?;
        Ok(made)
    }

    /// Deletes the user's annotations of frame `frame` of dataset `dataset`: whether it had any.
    pub fn delete_annotations(&self, dataset: &str, frame: u64) -> Result<bool> {
        let _one = self.annotating();
        let old = self.users_of(dataset, frame)?;
        self.remove_all(dataset, &old)?;
        Ok(!old.is_empty())
    }

    /// Table `id`'s points: each row's `x` and `y`, those without both left out. Refused for an
    /// artifact that isn't a table, or a table without both columns.
    pub fn table_points(&self, id: &str) -> Result<Vec<[f64; 2]>> {
        let (info, dir) = self.shared.index().artifact(id)?;
        if info.kind != Kind::Table {
            return Err(Error::invalid_argument(format!(
                "artifact {id} is a {:?}, not a table",
                info.kind
            )));
        }
        let path = self
            .shared
            .root
            .join(dir)
            .join(ARTIFACTS)
            .join(id)
            .join("table.csv");
        let text = std::fs::read_to_string(&path)
            .map_err(|e| Error::internal(format!("{}: {e}", path.display())))?;
        let rows = crate::artifact::kinds::parse_csv(&text);
        let mut rows = rows.into_iter();
        let header = rows.next().unwrap_or_default();
        let column = |name: &str| {
            header.iter().position(|one| one == name).ok_or_else(|| {
                Error::invalid_argument(format!("table {id} has no column `{name}`"))
            })
        };
        let (x, y) = (column("x")?, column("y")?);
        let number = |row: &[String], at: usize| row.get(at).and_then(|one| one.parse().ok());
        Ok(rows
            .filter_map(|row| Some([number(&row, x)?, number(&row, y)?]))
            .collect())
    }

    /// One save or deletion of annotations at a time.
    fn annotating(&self) -> std::sync::MutexGuard<'_, ()> {
        self.shared
            .annotating
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// The user's annotations of frame `frame` of dataset `dataset`.
    fn users_of(&self, dataset: &str, frame: u64) -> Result<Vec<ArtifactInfo>> {
        Ok(self
            .artifacts(dataset)?
            .into_iter()
            .filter(|info| users(info) && info.frame == Some(frame))
            .collect())
    }

    /// Removes each of `old`, artifacts of dataset `dataset`, and tells of it.
    fn remove_all(&self, dataset: &str, old: &[ArtifactInfo]) -> Result<()> {
        if old.is_empty() {
            return Ok(());
        }
        let folder = self.shared.root.join(&self.dataset(dataset)?.path);
        for info in old {
            let dir = folder.join(ARTIFACTS).join(&info.id);
            self.shared.remove_artifact(&info.id, &dir)?;
        }
        self.shared.tell_files(dataset);
        Ok(())
    }

    /// The annotations `info` keeps.
    fn annotated(&self, info: &ArtifactInfo) -> Result<Annotated> {
        let path = self
            .shared
            .root
            .join(&self.dataset(&info.dataset)?.path)
            .join(ARTIFACTS)
            .join(&info.id)
            .join("annotations.json");
        let text = std::fs::read_to_string(&path)
            .map_err(|e| Error::internal(format!("{}: {e}", path.display())))?;
        let kept: Kept = serde_json::from_str(&text)
            .map_err(|e| Error::internal(format!("{}: {e}", path.display())))?;
        Ok(Annotated {
            frame: info.frame.unwrap_or(0),
            artifact: info.id.clone(),
            saved: info.created,
            shapes: kept.shapes,
        })
    }
}
