//! The `datasets` Thing (P1.15d, ADR-0021): the projects, their datasets, a dataset's files
//! and metadata, and delete; its artifacts (P2.07a); and exports, as compute jobs (P1.19c),
//! a pyramid's as Deep Zoom's files among them (P3.03b); each change told as an event, projects
//! and datasets renamed, projects deleted, and a dataset's frames by the page (P4.08a); and an
//! upload imported, as a compute job (P4.08c). A dataset's thumbnail and its files are media
//! routes (`media`).

use crate::error;
use crate::forward::Forwarder;
use crate::uploads::Uploads;
use crate::zoom::look::{Look, LookQuery};
use anyhow::Context;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, OnceLock};
use teta_wot::prelude::*;
use tetera_core::Error;
use tetera_jobs::{Job, JobKind, JobService};
use tetera_store::{
    About, ArtifactInfo, Change, DatasetInfo, ExportFormat, FileInfo, FrameInfo, Project, Store,
};

/// The most frames a page has.
const PAGE: usize = 1_000;

/// A dataset, all of it but its frames, and what is recorded of each.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Dataset {
    /// It, as the index has it.
    pub info: DatasetInfo,
    /// Its files.
    pub files: Vec<FileInfo>,
    /// What it holds, and what it came from: its `metadata.json`, without its frames' part,
    /// which `frames` gives.
    pub metadata: About,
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

/// What an export writes: the store's formats, and a pyramid's deep zoom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ExportAs {
    /// Every frame or plane, as an OME-TIFF.
    OmeTiff,
    /// One frame, as a TIFF.
    Tiff,
    /// One frame, as a PNG.
    Png,
    /// A pyramid artifact as Deep Zoom's files: its DZI file and every tile, in a zip.
    Dzi,
}

impl ExportAs {
    /// The store's format, if it is one.
    fn stored(self) -> Option<ExportFormat> {
        match self {
            Self::OmeTiff => Some(ExportFormat::OmeTiff),
            Self::Tiff => Some(ExportFormat::Tiff),
            Self::Png => Some(ExportFormat::Png),
            Self::Dzi => None,
        }
    }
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
    /// Every change to what the store has: a project or a dataset made, renamed or deleted, or a
    /// dataset's files added to. It says what to read again.
    #[event]
    changed: Event<Change>,
    store: OnceLock<Arc<Store>>,
    jobs: OnceLock<Arc<JobService>>,
    uploads: OnceLock<Arc<Uploads>>,
    forwarder: Forwarder,
}

impl DatasetsThing {
    fn jobs(&self) -> Result<&Arc<JobService>, ActionError> {
        self.jobs
            .get()
            .ok_or_else(|| ActionError::handled("the datasets haven't started"))
    }

    fn uploads(&self) -> Result<&Arc<Uploads>, ActionError> {
        self.uploads
            .get()
            .ok_or_else(|| ActionError::handled("the datasets haven't started"))
    }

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
    /// Finds the store, and follows its changes.
    #[on_start]
    async fn start(&self, ctx: ThingCtx) -> anyhow::Result<()> {
        let store = ctx
            .server()
            .service::<Store>()
            .context("the server has no store")?;
        let jobs = ctx
            .server()
            .service::<JobService>()
            .context("the server has no job service")?;
        let _ = self.jobs.set(jobs);
        let uploads = ctx
            .server()
            .service::<Uploads>()
            .context("the server has no uploads")?;
        let _ = self.uploads.set(uploads);
        let me = ctx
            .server()
            .thing_ref::<DatasetsThing>(ctx.name())
            .context("the datasets Thing isn't on the server")?;
        let me = Arc::downgrade(ThingRef::thing(&me));
        self.forwarder
            .start("datasets Thing", store.subscribe(), move |change| {
                let Some(me) = me.upgrade() else { return false };
                me.changed.emit(change);
                true
            })?;
        let _ = self.store.set(store);
        Ok(())
    }

    /// Stops following them.
    #[on_stop]
    async fn stop_following(&self) {
        self.forwarder.stop().await;
    }

    /// Every project, by name, with how many datasets it has.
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

    /// Gives project `id` the name `name`, as `create_project` takes it, and its folder with it.
    /// Busy while a job runs or waits, as it may be reading a file there, or be to write in the
    /// project, by its name.
    #[action(global_lock = false)]
    async fn rename_project(&self, id: String, name: String) -> Result<Project, ActionError> {
        let jobs = self.jobs()?.clone();
        self.with(move |s| {
            if let Some(job) = jobs.active().first() {
                return Err(Error::busy(format!(
                    "a project's folder can't be moved while a job may use it: {} is {}, as job {}",
                    job.name,
                    job.state.name(),
                    job.id
                )));
            }
            s.rename_project(&id, &name)
        })
        .await
    }

    /// Deletes project `id`, and every dataset in it, with their results. Busy while one of them
    /// is being written.
    #[action(global_lock = false)]
    async fn delete_project(&self, id: String) -> Result<(), ActionError> {
        self.with(move |s| s.delete_project(&id)).await
    }

    /// Project `project`'s complete datasets, the newest first.
    #[action(global_lock = false)]
    async fn list(&self, project: String) -> Result<Vec<DatasetInfo>, ActionError> {
        self.with(move |s| s.datasets(&project)).await
    }

    /// Dataset `id`: it, its files, what it holds and came from, and its thumbnail's path. What
    /// is recorded of each frame is `frames`'s. One being written is busy.
    #[action(global_lock = false)]
    async fn get(&self, id: String) -> Result<Dataset, ActionError> {
        self.with(move |s| {
            Ok(Dataset {
                info: s.dataset(&id)?,
                files: s.files(&id)?,
                metadata: s.about(&id)?,
                thumbnail: crate::media::thumbnail_path(&id),
            })
        })
        .await
    }

    /// Dataset `id`'s frames, `count` of them from `from`, the first 100 when not given, at most
    /// 1,000: each one's place, name, metadata and values. None past the last.
    #[action(global_lock = false)]
    async fn frames(
        &self,
        id: String,
        #[param(default)] from: Option<u64>,
        #[param(default)] count: Option<usize>,
    ) -> Result<Vec<FrameInfo>, ActionError> {
        self.with(move |s| {
            let count = count.unwrap_or(100);
            if !(1..=PAGE).contains(&count) {
                return Err(Error::invalid_argument(format!(
                    "its count is 1 to {PAGE} frames, not {count}"
                )));
            }
            s.frames(&id, from.unwrap_or(0), count)
        })
        .await
    }

    /// Gives dataset `id`, or a result, the name `name`.
    #[action(global_lock = false)]
    async fn rename(&self, id: String, name: String) -> Result<DatasetInfo, ActionError> {
        self.with(move |s| s.rename(&id, &name)).await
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
    /// `frame`, 0 when not given. A DZI (P3.03b) is of `artifact`, a pyramid of the dataset's:
    /// a zip of its DZI file and every tile, through `look`, the same bytes as the deep-zoom
    /// route serves. Exporting again replaces the file. Refused at once for a dataset that
    /// isn't there, a frame it hasn't, a DZI without a pyramid of the dataset's, or an artifact
    /// or a look for any other format.
    #[action(global_lock = false)]
    async fn export(
        &self,
        id: String,
        format: ExportAs,
        #[param(default)] frame: Option<u64>,
        #[param(default)] artifact: Option<String>,
        #[param(default)] look: Option<LookQuery>,
    ) -> Result<Job, ActionError> {
        let jobs = self.jobs()?.clone();
        self.with(move |s| {
            let refused = |why: String| Err(tetera_core::Error::invalid_argument(why));
            let store = s.clone();
            let job = match format.stored() {
                Some(format) => {
                    if artifact.is_some() || look.is_some() {
                        return refused("only a DZI export takes an artifact and a look".into());
                    }
                    let frames = s.dataset(&id)?.frames;
                    let at = frame.unwrap_or(0);
                    if format != ExportFormat::OmeTiff && at >= frames {
                        return refused(format!("frame {at} of a dataset of {frames}"));
                    }
                    let name = format!("export {}", format.file(at));
                    jobs.submit(JobKind::Compute, &name, 0, move |ctx| {
                        let file = store.export(&id, format, frame, &mut |done, message| {
                            ctx.progress(done, message);
                            ctx.check()
                        })?;
                        exported(ctx, &id, file)
                    })?
                }
                None => {
                    let Some(artifact) = artifact else {
                        return refused("a DZI export names its pyramid: artifact".into());
                    };
                    if frame.is_some() {
                        return refused("a DZI export is of a pyramid, not a frame".into());
                    }
                    let info = s.artifact(&artifact)?;
                    if info.dataset != id {
                        return refused(format!(
                            "artifact {artifact} is dataset {}'s, not {id}'s",
                            info.dataset
                        ));
                    }
                    let pyramid = s.pyramid(&artifact)?;
                    let look = Look::new(look.unwrap_or_default(), pyramid.sample())?;
                    let file = crate::zoom::export::file(&artifact);
                    let name = format!("export {file}");
                    jobs.submit(JobKind::Compute, &name, 0, move |ctx| {
                        let made = store.export_as(&id, &file, &mut |part| {
                            crate::zoom::export::write(&pyramid, &look, part, &mut |d, m| {
                                ctx.progress(d, m);
                                ctx.check()
                            })
                        })?;
                        exported(ctx, &id, made)
                    })?
                }
            };
            jobs.get(&job)
        })
        .await
    }

    /// Imports upload `upload`, a PNG, TIFF or JPEG staged through `POST /api/v1/uploads`, into
    /// project `project` as a dataset of kind `import` (P4.08c), named `name`, or its file's
    /// name without its extension: a compute job, whose result is the dataset's id. A TIFF's
    /// pages are its frames. The upload is used up, its file removed when the job ends, however
    /// it ends. Refused at once for a project that isn't there or an upload that isn't, and for
    /// a file that is none of the three, which is removed.
    #[action(global_lock = false)]
    async fn import(
        &self,
        project: String,
        upload: String,
        #[param(default)] name: Option<String>,
    ) -> Result<Job, ActionError> {
        let (jobs, uploads) = (self.jobs()?.clone(), self.uploads()?.clone());
        self.with(move |s| {
            s.project(&project)?;
            let file = uploads.take(&upload)?;
            tetera_store::import::Format::of_file(file.path())?;
            let name = name
                .map(|n| n.trim().to_owned())
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| stem(file.name()).to_owned());
            let store = s.clone();
            let title = format!("import {}", file.name());
            let job = jobs.submit(JobKind::Compute, &title, 0, move |ctx| {
                let info = store.import(
                    &project,
                    file.path(),
                    &name,
                    file.name(),
                    &mut |done, message| {
                        ctx.progress(done, message);
                        ctx.check()
                    },
                )?;
                ctx.log(format!(
                    "{} as dataset {}, {} frames",
                    file.name(),
                    info.id,
                    info.frames
                ));
                Ok(serde_json::json!({ "dataset": info.id }))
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

/// A file's name without its extension, or all of it when that leaves nothing.
fn stem(name: &str) -> &str {
    match name.rsplit_once('.') {
        Some((stem, _)) if !stem.trim().is_empty() => stem,
        _ => name,
    }
}

/// An export's job's result: `file`, of dataset `id`, and the path to download it; logged.
fn exported(
    ctx: &tetera_jobs::JobContext,
    id: &str,
    file: FileInfo,
) -> tetera_core::Result<serde_json::Value> {
    ctx.log(format!(
        "{} of dataset {id}, {} bytes",
        file.path, file.bytes
    ));
    let download = crate::media::file_path(id, &file.path);
    serde_json::to_value(Exported { file, download })
        .map_err(|e| tetera_core::Error::internal(format!("an export: {e}")))
}

#[cfg(test)]
impl DatasetsThing {
    /// Whether it follows the store's changes.
    pub(crate) fn following(&self) -> bool {
        self.forwarder.running()
    }
}

#[cfg(test)]
mod changes;
#[cfg(test)]
pub(crate) mod tests;
