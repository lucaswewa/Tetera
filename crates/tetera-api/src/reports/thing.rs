//! The `reports` Thing (P4.10d″, ADR-0044): report templates, Tetera's own read only and the
//! user's saved, checked, changed and deleted; and a report of a dataset made from one, as a
//! compute job, which the `jobs` Thing follows and cancels, kept as a `report` artifact.

use super::render;
use super::templates::{self, Template};
use crate::error;
use crate::zoom::Developer;
use anyhow::Context;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::sync::{Arc, OnceLock};
use teta_wot::prelude::*;
use tetera_core::{Error, UtcTime};
use tetera_jobs::{Job, JobKind, JobService};
use tetera_store::{ArtifactInfo, Contents, DatasetInfo, Maker, NewArtifact, Store, Templates};
use tetera_workflows::develop::Darkroom;

/// A report's maker, as its artifact names it.
pub const MAKER: &str = "reports.make";

/// A template, as the Thing lists it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct TemplateInfo {
    /// Its name.
    pub name: String,
    /// What it makes.
    pub summary: String,
    /// Whether it is one of Tetera's own, read only.
    pub stock: bool,
    /// When it was first saved; none for a stock one.
    pub created: Option<UtcTime>,
    /// When it was last changed; none for a stock one.
    pub changed: Option<UtcTime>,
}

/// What the Thing works with, found when it starts.
#[derive(Clone)]
pub(super) struct Parts {
    pub(super) store: Arc<Store>,
    pub(super) templates: Arc<Templates>,
    pub(super) jobs: Arc<JobService>,
    pub(super) developer: Arc<Developer>,
}

impl Parts {
    /// What a report's frames are developed with: deep zoom's.
    fn rig(&self) -> Darkroom<'_> {
        Darkroom {
            store: &self.store,
            calibrations: Some(self.developer.calibration.store()),
            registry: &self.developer.registry,
            compute: &self.developer.compute,
        }
    }

    /// Template `name`: one of Tetera's own, or a saved one.
    fn template(&self, name: &str) -> tetera_core::Result<Template> {
        match templates::stock().into_iter().find(|t| t.name == name) {
            Some(stock) => Ok(stock),
            None => templates::read(&self.templates.get(name)?.json),
        }
    }

    /// Tetera's templates, then those saved, each by name.
    fn list(&self) -> tetera_core::Result<Vec<TemplateInfo>> {
        let stock = templates::stock().into_iter().map(|t| TemplateInfo {
            name: t.name,
            summary: t.summary,
            stock: true,
            created: None,
            changed: None,
        });
        let saved = self.templates.list()?.into_iter().map(|s| TemplateInfo {
            summary: templates::read(&s.json)
                .map(|t| t.summary)
                .unwrap_or_default(),
            name: s.name,
            stock: false,
            created: Some(s.created),
            changed: Some(s.changed),
        });
        Ok(stock.chain(saved).collect())
    }
}

/// Dataset `dataset`'s report from `template`, its frames developed by `rig`, made a block at a
/// time, each told to `told`, which stops it with an error, and kept as a `report` artifact
/// once it is whole: nothing is kept of one stopped.
pub(super) fn make(
    rig: Darkroom<'_>,
    template: &Template,
    dataset: &DatasetInfo,
    told: &mut dyn FnMut(f64, &str) -> tetera_core::Result<()>,
) -> tetera_core::Result<ArtifactInfo> {
    let artifacts = rig.store.artifacts(&dataset.id)?;
    let (title, blocks) = templates::filled(template, dataset, &artifacts)?;
    let made = render(rig, &dataset.id, &title, &blocks, told)?;
    let new = NewArtifact {
        name: title,
        summary: template.summary.clone(),
        frame: None,
        contents: Contents::Page {
            html: made.html,
            shows: made.shows,
        },
    };
    let maker = Maker {
        extension: None,
        version: crate::server::API_VERSION.into(),
        id: MAKER.into(),
        parameters: json!({ "template": template.name }),
    };
    rig.store
        .create_artifact(&dataset.id, new, maker, None)?
        .finish()
}

/// Reports.
#[derive(Thing)]
pub struct ReportsThing {
    parts: OnceLock<Parts>,
}

impl ReportsThing {
    /// `work` with the parts, off the async threads: SQLite, the disk and the pictures block.
    async fn with<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Parts) -> tetera_core::Result<T> + Send + 'static,
    ) -> Result<T, ActionError> {
        let parts = self
            .parts
            .get()
            .cloned()
            .ok_or_else(|| ActionError::handled("the reports haven't started"))?;
        tokio::task::spawn_blocking(move || work(&parts))
            .await
            .map_err(anyhow::Error::from)?
            .map_err(error::action)
    }
}

#[thing_impl]
impl ReportsThing {
    /// Finds the store, the templates, the job service, and what frames are developed with.
    #[on_start]
    async fn find_parts(&self, ctx: ThingCtx) -> anyhow::Result<()> {
        let server = ctx.server();
        let parts = Parts {
            store: server
                .service::<Store>()
                .context("the server has no store")?,
            templates: server
                .service::<Templates>()
                .context("the server has no templates")?,
            jobs: server
                .service::<JobService>()
                .context("the server has no job service")?,
            developer: server
                .service::<Developer>()
                .context("the server has nothing to develop frames with")?,
        };
        let _ = self.parts.set(parts);
        Ok(())
    }

    /// The templates: Tetera's own, read only, then those saved, each by name.
    #[property]
    async fn templates(&self) -> Result<Vec<TemplateInfo>, PropertyError> {
        let parts = self
            .parts
            .get()
            .cloned()
            .ok_or_else(|| PropertyError::failed(anyhow::anyhow!("not started")))?;
        tokio::task::spawn_blocking(move || parts.list())
            .await
            .map_err(|e| PropertyError::failed(anyhow::Error::from(e)))?
            .map_err(|e| error::property(e, None))
    }

    /// Template `name`: one of Tetera's own, or a saved one.
    #[action(global_lock = false)]
    async fn get_template(&self, name: String) -> Result<Template, ActionError> {
        self.with(move |p| p.template(&name)).await
    }

    /// Saves `template` under its name, or changes the saved one of that name, keeping when it
    /// was first saved. Refused for a block that no dataset could show, text with a brace alone
    /// or a name it isn't filled with, a block that names no artifact, or the name of one of
    /// Tetera's own.
    #[action(global_lock = false)]
    async fn save_template(&self, template: Template) -> Result<TemplateInfo, ActionError> {
        self.with(move |p| {
            if templates::is_stock(&template.name) {
                return Err(Error::invalid_argument(format!(
                    "template {:?} is Tetera's own: save yours under another name",
                    template.name
                )));
            }
            templates::check(&template)?;
            let json = serde_json::to_string(&template)
                .map_err(|e| Error::internal(format!("a template: {e}")))?;
            let saved = p.templates.save(&template.name, &json)?;
            Ok(TemplateInfo {
                name: saved.name,
                summary: template.summary,
                stock: false,
                created: Some(saved.created),
                changed: Some(saved.changed),
            })
        })
        .await
    }

    /// Deletes saved template `name`. Refused for one of Tetera's own.
    #[action(global_lock = false)]
    async fn delete_template(&self, name: String) -> Result<(), ActionError> {
        self.with(move |p| {
            if templates::is_stock(&name) {
                return Err(Error::invalid_argument(format!(
                    "template {name:?} is Tetera's own, and stays"
                )));
            }
            p.templates.delete(&name)
        })
        .await
    }

    /// Makes a report of dataset `dataset` from template `template`, by name, as a compute job:
    /// the job, which the `jobs` Thing follows and cancels, its result the report,
    /// `{"artifact": id}`, a `report` artifact holding `report.html`, named by the template's
    /// title. A block whose artifact the dataset hasn't is a line saying so. Cancelled, it
    /// keeps nothing. Refused at once for a template or a dataset that isn't there.
    #[action(global_lock = false)]
    async fn make(&self, template: String, dataset: String) -> Result<Job, ActionError> {
        self.with(move |p| {
            let template = p.template(&template)?;
            let info = p.store.dataset(&dataset)?;
            let parts = p.clone();
            let name = format!("report {}", template.name);
            let job = p.jobs.submit(JobKind::Compute, &name, 0, move |ctx| {
                let kept = make(parts.rig(), &template, &info, &mut |done, message| {
                    ctx.progress(done, message);
                    ctx.check()
                })?;
                ctx.log(format!(
                    "report {} of dataset {}, from {:?}",
                    kept.id, info.id, template.name
                ));
                Ok(json!({ "artifact": kept.id }))
            })?;
            p.jobs.get(&job)
        })
        .await
    }
}

#[cfg(test)]
mod tests;
