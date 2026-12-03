//! The `datasets` Thing (P1.15d, ADR-0021): the projects, their datasets, a dataset's files
//! and metadata, and delete; its artifacts (P2.07a); and exports, as compute jobs (P1.19c). A
//! dataset's thumbnail and its files are media routes (`media`).

use crate::error;
use anyhow::Context;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, OnceLock};
use teta_wot::prelude::*;
use tetera_jobs::{Job, JobKind, JobService};
use tetera_store::{ArtifactInfo, DatasetInfo, ExportFormat, FileInfo, Metadata, Project, Store};

/// A dataset, all of it but its frames.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Dataset {
    /// It, as the index has it.
    pub info: DatasetInfo,
    /// Its files.
    pub files: Vec<FileInfo>,
    /// Its `metadata.json`: what it holds, and each frame's metadata.
    pub metadata: Metadata,
    /// Its thumbnail's path on the server.
    pub thumbnail: String,
}

/// An artifact, with the paths to download its files.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Artifact {
    /// It, as the index has it.
    pub info: ArtifactInfo,
    /// Each of its files' path on the server, in the order it lists them. A folder's is where
    /// its own files' paths begin.
    pub downloads: Vec<String>,
}

/// An export, as its job gives it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Exported {
    /// The file, as the dataset's files list it.
    pub file: FileInfo,
    /// Its path on the server, to download it.
    pub download: String,
}

/// The datasets.
#[derive(Thing)]
pub struct DatasetsThing {
    store: OnceLock<Arc<Store>>,
    jobs: OnceLock<Arc<JobService>>,
}

impl DatasetsThing {
    /// `work` with the store, off the async threads: SQLite and the disk block.
    async fn with<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Arc<Store>) -> tetera_core::Result<T> + Send + 'static,
    ) -> Result<T, ActionError> {
        let store = self
            .store
            .get()
            .cloned()
            .ok_or_else(|| ActionError::handled("the datasets haven't started"))?;
        tokio::task::spawn_blocking(move || work(&store))
            .await
            .map_err(anyhow::Error::from)?
            .map_err(error::action)
    }
}

#[thing_impl]
impl DatasetsThing {
    /// Finds the store.
    #[on_start]
    async fn start(&self, ctx: ThingCtx) -> anyhow::Result<()> {
        let store = ctx
            .server()
            .service::<Store>()
            .context("the server has no store")?;
        let _ = self.store.set(store);
        let jobs = ctx
            .server()
            .service::<JobService>()
            .context("the server has no job service")?;
        let _ = self.jobs.set(jobs);
        Ok(())
    }

    /// Every project, by name.
    #[property]
    async fn projects(&self) -> Result<Vec<Project>, PropertyError> {
        let store = self
            .store
            .get()
            .cloned()
            .ok_or_else(|| PropertyError::failed(anyhow::anyhow!("not started")))?;
        tokio::task::spawn_blocking(move || store.projects())
            .await
            .map_err(|e| PropertyError::failed(anyhow::Error::from(e)))?
            .map_err(|e| error::property(e, None))
    }

    /// A new project named `name`, and its folder: 1 to 64 letters, digits, spaces, dots,
    /// dashes or underscores.
    #[action(global_lock = false)]
    async fn create_project(&self, name: String) -> Result<Project, ActionError> {
        self.with(move |s| s.create_project(&name)).await
    }

    /// Project `project`'s complete datasets, the newest first.
    #[action(global_lock = false)]
    async fn list(&self, project: String) -> Result<Vec<DatasetInfo>, ActionError> {
        self.with(move |s| s.datasets(&project)).await
    }

    /// Dataset `id`: it, its files, its metadata, and its thumbnail's path. One being
    /// written is busy.
    #[action(global_lock = false)]
    async fn get(&self, id: String) -> Result<Dataset, ActionError> {
        self.with(move |s| {
            Ok(Dataset {
                info: s.dataset(&id)?,
                files: s.files(&id)?,
                metadata: s.read(&id)?.metadata().clone(),
                thumbnail: crate::media::thumbnail_path(&id),
            })
        })
        .await
    }

    /// Dataset `id`'s artifacts, or a result's, the oldest first: each with what made it, what it
    /// holds, and the paths to download its files.
    #[action(global_lock = false)]
    async fn artifacts(&self, id: String) -> Result<Vec<Artifact>, ActionError> {
        self.with(move |s| {
            let with_paths = |info: ArtifactInfo| {
                let path = |f: &FileInfo| crate::media::file_path(&id, &f.path);
                Artifact {
                    downloads: info.files.iter().map(path).collect(),
                    info,
                }
            };
            Ok(s.artifacts(&id)?.into_iter().map(with_paths).collect())
        })
        .await
    }

    /// Exports dataset `id`, or a result, as `format` into its folder's `exports/`, as a
    /// compute job: the job, which the `jobs` Thing follows and cancels, its result the file as
    /// the dataset's files list it and the path to download it. An OME-TIFF holds every frame
    /// or plane, its OME-XML in its first page, BigTIFF past 4 GB; a TIFF or PNG is of
    /// `frame`, 0 when not given. Exporting again replaces the file. Refused at once for a
    /// dataset that isn't there, or a frame it hasn't.
    #[action(global_lock = false)]
    async fn export(
        &self,
        id: String,
        format: ExportFormat,
        #[param(default)] frame: Option<u64>,
    ) -> Result<Job, ActionError> {
        let jobs = self
            .jobs
            .get()
            .cloned()
            .ok_or_else(|| ActionError::handled("the datasets haven't started"))?;
        self.with(move |s| {
            let frames = s.dataset(&id)?.frames;
            let at = frame.unwrap_or(0);
            if format != ExportFormat::OmeTiff && at >= frames {
                return Err(tetera_core::Error::invalid_argument(format!(
                    "frame {at} of a dataset of {frames}"
                )));
            }
            let store = s.clone();
            let name = format!("export {}", format.file(at));
            let job = jobs.submit(JobKind::Compute, &name, 0, move |ctx| {
                let file = store.export(&id, format, frame, &mut |done, message| {
                    ctx.progress(done, message);
                    ctx.check()
                })?;
                ctx.log(format!(
                    "{} of dataset {id}, {} bytes",
                    file.path, file.bytes
                ));
                let download = crate::media::file_path(&id, &file.path);
                serde_json::to_value(Exported { file, download })
                    .map_err(|e| tetera_core::Error::internal(format!("an export: {e}")))
            })?;
            jobs.get(&job)
        })
        .await
    }

    /// Deletes dataset `id`: its folder, and its place in the index. One being written is
    /// busy.
    #[action(global_lock = false)]
    async fn delete(&self, id: String) -> Result<(), ActionError> {
        self.with(move |s| s.delete(&id)).await
    }
}

#[cfg(test)]
mod tests;
