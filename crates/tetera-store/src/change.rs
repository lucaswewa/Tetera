//! What changes in the store (P4.08a), told to whoever listens; and the changes made to what is
//! there already: a dataset or a project renamed, and a project deleted. A dataset made, its
//! files added to, and one deleted are told from where that is done, in [`crate::store`].

use crate::dataset::{self, IMAGE, METADATA};
use crate::index::{DatasetInfo, FileInfo, Project};
use crate::store::{PROJECTS, Shared, Store, check_name};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;
use std::sync::PoisonError;
use std::sync::mpsc::{Receiver, channel};
use tetera_core::{Error, Result};

/// What happened to a project, or to a dataset.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum What {
    /// It was made: a dataset, once it is complete.
    Made,
    /// It has another name.
    Renamed,
    /// It is gone, and what was in it.
    Deleted,
    /// A dataset has a file it hadn't, or another in its place: an export, or an artifact.
    Files,
}

/// A change to what the store holds. It says what to read again, not what that now is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Change {
    /// What happened.
    pub what: What,
    /// The project's name, a renamed one's new.
    pub project: String,
    /// The dataset it happened to, or none if it happened to the project.
    pub dataset: Option<String>,
    /// For a result, the dataset it came from.
    pub source: Option<String>,
}

impl Change {
    pub(crate) fn of_project(what: What, name: &str) -> Self {
        Self {
            what,
            project: name.to_string(),
            dataset: None,
            source: None,
        }
    }

    pub(crate) fn of(what: What, info: &DatasetInfo) -> Self {
        Self {
            what,
            project: info.project.clone(),
            dataset: Some(info.id.clone()),
            source: info.source.clone(),
        }
    }
}

impl Shared {
    /// Tells every listener of `change`.
    pub(crate) fn tell(&self, change: &Change) {
        self.listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .retain(|l| l.send(change.clone()).is_ok());
    }

    /// Tells that dataset `id` has another file; not while it is being written, as it is told of
    /// once it is made.
    pub(crate) fn tell_files(&self, id: &str) {
        let info = self.index().dataset(id);
        if let Ok(info) = info
            && info.complete
        {
            self.tell(&Change::of(What::Files, &info));
        }
    }
}

/// `json` with the value at `path`, its fields' names and its lists' places, made the text
/// `text`, and the rest byte for byte as it was: read and written again, a number may come back
/// changed in its last digit.
fn with_text(json: &str, path: &[&str], text: &str) -> Result<String> {
    use serde_json::value::RawValue;
    let wrong = |e: serde_json::Error| Error::internal(format!("a dataset's metadata: {e}"));
    let mut at: &RawValue = serde_json::from_str(json).map_err(wrong)?;
    for key in path {
        let inner = match key.parse::<usize>() {
            Ok(i) => serde_json::from_str::<Vec<&RawValue>>(at.get())
                .map_err(wrong)?
                .get(i)
                .copied(),
            Err(_) => serde_json::from_str::<HashMap<String, &RawValue>>(at.get())
                .map_err(wrong)?
                .get(*key)
                .copied(),
        };
        at = inner.ok_or_else(|| {
            Error::internal(format!("a dataset's metadata has no {}", path.join(".")))
        })?;
    }
    // `at` is a part of `json`, borrowed from it.
    let start = at.get().as_ptr() as usize - json.as_ptr() as usize;
    let text = serde_json::to_string(text).map_err(wrong)?;
    Ok([&json[..start], &text, &json[start + at.get().len()..]].concat())
}

/// Gives the dataset in `dir` the name `name` in its `metadata.json` and its image's OME-NGFF
/// metadata, each replaced whole: those files as they now are.
fn rename_on_disk(dir: &Path, name: &str) -> Result<[FileInfo; 2]> {
    let io = |path: &Path, e: std::io::Error| Error::internal(format!("{}: {e}", path.display()));
    let image = format!("{IMAGE}/zarr.json");
    let places: [(&str, &[&str]); 2] = [
        (METADATA, &["spec", "name"]),
        (&image, &["attributes", "ome", "multiscales", "0", "name"]),
    ];
    // Both made before either is put in place.
    let mut made = Vec::new();
    for (file, path) in places {
        let at = dir.join(file);
        let json = std::fs::read_to_string(&at).map_err(|e| io(&at, e))?;
        let aside = dir.join(format!("{file}.new"));
        std::fs::write(&aside, with_text(&json, path, name)?).map_err(|e| io(&aside, e))?;
        made.push((aside, at));
    }
    for (aside, at) in made {
        std::fs::rename(&aside, &at).map_err(|e| io(&at, e))?;
    }
    Ok([
        (METADATA, "metadata", dataset::size_of(&dir.join(METADATA))),
        (IMAGE, "ome-zarr", dataset::size(&dir.join(IMAGE))),
    ]
    .map(|(path, kind, bytes)| FileInfo {
        path: path.into(),
        kind: kind.into(),
        bytes,
    }))
}

/// Where a project named `name` is, in the data root.
fn folder(name: &str) -> String {
    format!("{PROJECTS}/{name}")
}

impl Store {
    /// Every change from now.
    pub fn subscribe(&self) -> Receiver<Change> {
        let (tx, rx) = channel();
        self.shared
            .listeners
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(tx);
        rx
    }

    /// Gives dataset `id`, or a result, the name `name`, in the index and in its files: it, as
    /// it now is.
    pub fn rename(&self, id: &str, name: &str) -> Result<DatasetInfo> {
        let name = name.trim();
        if name.is_empty() {
            return Err(Error::invalid_argument("a dataset's name can't be empty"));
        }
        self.dataset(id)?;
        // Under the index's lock, so that it isn't deleted, or renamed otherwise, in the middle.
        let mut index = self.shared.index();
        let info = index.dataset(id)?;
        if info.name == name {
            return Ok(info);
        }
        let files = rename_on_disk(&self.shared.root.join(&info.path), name)?;
        index.rename_dataset(id, name, &files)?;
        let info = index.dataset(id)?;
        drop(index);
        self.shared.tell(&Change::of(What::Renamed, &info));
        Ok(info)
    }

    /// Gives project `id` the name `name`, and its folder with it: the project, as it now is.
    /// Refused as busy while anything in it is being written; what reads a file of its by its
    /// path, as an export does, fails. Stopped by a crash in the middle, it is finished, or
    /// undone if it hadn't begun, as the store next opens.
    pub fn rename_project(&self, id: &str, name: &str) -> Result<Project> {
        check_name(name)?;
        let mut index = self.shared.index();
        let project = index.project_of(id)?;
        if project.name == name {
            return Ok(project);
        }
        index.settled(&project)?;
        let folders = [folder(&project.name), folder(name)];
        let [from, to] = folders.each_ref().map(|f| self.shared.root.join(f));
        if to.exists() || index.project(name).is_ok() {
            return Err(Error::invalid_argument(format!(
                "a project named {name:?} exists, or a folder of its name"
            )));
        }
        index.intend(id, name)?;
        let moved = std::fs::rename(&from, &to)
            .map_err(|e| Error::internal(format!("{}: {e}", from.display())));
        let done = moved.and_then(|()| {
            index.rename_project(&project, name, folders.each_ref().map(String::as_str))
        });
        if let Err(e) = done {
            // As it was: the folder, if it had moved, and the intent.
            if to.exists() {
                let _ = std::fs::rename(&to, &from);
            }
            index.forget(id)?;
            return Err(e);
        }
        let project = index.project_of(id)?;
        drop(index);
        self.shared
            .tell(&Change::of_project(What::Renamed, &project.name));
        Ok(project)
    }

    /// Deletes project `id`, and every dataset in it, each told as it goes. Refused as busy while
    /// anything in it is being written. A file in its folder that isn't the store's is left, and
    /// the folder with it.
    pub fn delete_project(&self, id: &str) -> Result<()> {
        let (project, datasets) = {
            let index = self.shared.index();
            let project = index.project_of(id)?;
            index.settled(&project)?;
            let datasets = index.datasets(&project.name)?;
            (project, datasets)
        };
        for info in datasets {
            self.delete(&info.id)?;
        }
        self.shared.index().remove_project(&project)?;
        let dir = self.shared.root.join(folder(&project.name));
        if let Err(e) = std::fs::remove_dir(&dir)
            && dir.exists()
        {
            tracing::warn!("{} is left, as it isn't empty: {e}", dir.display());
        }
        self.shared
            .tell(&Change::of_project(What::Deleted, &project.name));
        Ok(())
    }
}

impl Shared {
    /// Finishes each project's renaming that a crash cut short: its folder moved and the index
    /// not yet told; or, its folder not moved, forgets it.
    pub(crate) fn finish_renaming(&self) -> Result<()> {
        let mut index = self.index();
        for (project, name) in index.intended()? {
            let folders = [folder(&project.name), folder(&name)];
            let [from, to] = folders.each_ref().map(|f| self.root.join(f));
            if to.exists() && !from.exists() {
                index.rename_project(&project, &name, folders.each_ref().map(String::as_str))?;
                tracing::info!("project {:?}'s renaming to {name:?} finished", project.name);
            } else {
                index.forget(&project.id)?;
            }
        }
        Ok(())
    }
}
