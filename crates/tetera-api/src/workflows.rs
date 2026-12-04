//! The `workflows` Thing (P2.06a″, ADR-0029): the extensions' workflows, with their parameters'
//! schemas, and a run of one as a job, which the `jobs` Thing follows and cancels. The stock
//! workflows keep their own Things.
//!
//! - **A workflow that may use the microscope** runs as a hardware job, after those before it.
//! - **One whose extension doesn't have the `instrument` permission** runs as a compute job,
//!   beside them (P3.02a): it reads saved datasets, and touches nothing else.

use crate::camera::CameraThing;
use crate::error;
use crate::instrument::Instrument;
use anyhow::Context;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, OnceLock, Weak};
use std::time::Duration;
use teta_wot::prelude::*;
use tetera_core::{Error, Result};
use tetera_ext::{ExtensionWorkflow, Extensions};
use tetera_hal::objective::ObjectiveMount;
use tetera_jobs::{Job, JobContext, JobKind, JobService};
use tetera_store::Store;
use tetera_workflows::{
    ComputeRig, WorkflowControl, WorkflowResult, WorkflowRig, run_compute, run_workflow,
};

/// The extension a workflow is from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Giver {
    /// Its ID.
    pub id: String,
    /// Its version.
    pub version: String,
}

/// A workflow, as the Thing lists it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct WorkflowInfo {
    /// Its ID.
    pub id: String,
    /// What it does.
    pub summary: String,
    /// Its parameters' JSON Schema.
    pub parameters: serde_json::Value,
    /// The extension it is from.
    pub extension: Giver,
}

impl From<&ExtensionWorkflow> for WorkflowInfo {
    fn from(w: &ExtensionWorkflow) -> Self {
        Self {
            id: w.id.clone(),
            summary: w.summary.clone(),
            parameters: w.parameters.clone(),
            extension: Giver {
                id: w.extension().to_owned(),
                version: w.version().to_owned(),
            },
        }
    }
}

/// The extensions' workflows.
#[derive(Thing)]
pub struct WorkflowsThing {
    parts: OnceLock<Parts>,
    /// How long a cancelled run has to stop before its job's log says that it goes on.
    grace: Duration,
}

/// What a run works with, found when the Thing starts.
#[derive(Clone)]
struct Parts {
    instrument: Arc<Instrument>,
    store: Arc<Store>,
    jobs: Arc<JobService>,
    extensions: Arc<Extensions>,
    camera: Weak<CameraThing>,
}

impl Parts {
    /// Runs `workflow` with `params` as `ctx`'s job: on the instrument, the live view restarted
    /// after through the camera Thing's sink, so it goes on counting; or, if it can't use the
    /// microscope, on saved datasets alone.
    fn run(
        &self,
        workflow: &ExtensionWorkflow,
        params: &serde_json::Value,
        grace: Duration,
        ctx: &JobContext,
    ) -> Result<WorkflowResult> {
        let control = WorkflowControl {
            cancelled: &|| ctx.is_cancelled(),
            progress: &|done, message| ctx.progress(done, message),
            made: &|d| {
                ctx.log(format!(
                    "dataset {} in {}: {} frames",
                    d.id, d.project, d.frames
                ));
            },
            overdue: &|| {
                let after = match workflow.uses_instrument() {
                    true => "; the instrument's next jobs wait for it",
                    false => "",
                };
                ctx.log(format!(
                    "`{}` still runs, {:.1} s after it was cancelled{after}",
                    workflow.id,
                    grace.as_secs_f64()
                ));
            },
            grace,
        };
        let instrument = &self.instrument;
        let recipes = instrument.recipe_source();
        let registry = instrument.registry();
        let calibrations = instrument.calibration().map(|c| c.store());
        let result = if workflow.uses_instrument() {
            // The set in use as the run starts: its frames are calibrated with it.
            let calibration = instrument.calibrated();
            let rig = WorkflowRig {
                camera: instrument.camera.as_ref(),
                stage: instrument.stage.as_ref(),
                light: instrument.light.as_ref(),
                bus: &instrument.bus,
                store: &self.store,
                live: self.camera.upgrade().map(|c| c.live_sink()),
                objective: instrument.objectives.fitted(),
                sensor_pixel_um: instrument.sensor_pixel_um(),
                pixel_size_um: instrument.calibrated_pixel_um(),
                instrument: instrument.describe(),
                recipes: &*recipes,
                registry: &registry,
                compute: &instrument.previews,
                calibrations,
                calibration: calibration.as_ref(),
            };
            run_workflow(&rig, workflow, params, &control)?
        } else {
            let rig = ComputeRig {
                store: &self.store,
                calibrations,
                recipes: &*recipes,
                registry: &registry,
                compute: &instrument.previews,
            };
            run_compute(&rig, workflow, params, &control)?
        };
        ctx.log(format!(
            "`{}` ended in {:.1} s",
            workflow.id, result.seconds
        ));
        Ok(result)
    }
}

impl WorkflowsThing {
    /// The Thing, whose cancelled runs have `grace` to stop.
    pub fn new(grace: Duration) -> Self {
        Self {
            grace,
            ..Self::default()
        }
    }
}

#[thing_impl]
impl WorkflowsThing {
    /// Finds the instrument, the store, the job service, the extensions and the camera.
    #[on_start]
    async fn find_parts(&self, ctx: ThingCtx) -> anyhow::Result<()> {
        let server = ctx.server();
        let camera = server
            .thing_ref::<CameraThing>(crate::server::CAMERA)
            .context("the camera Thing isn't on the server")?;
        let parts = Parts {
            instrument: server
                .service::<Instrument>()
                .context("the server has no instrument")?,
            store: server
                .service::<Store>()
                .context("the server has no store")?,
            jobs: server
                .service::<JobService>()
                .context("the server has no job service")?,
            extensions: server
                .service::<Extensions>()
                .context("the server has no extensions")?,
            camera: Arc::downgrade(ThingRef::thing(&camera)),
        };
        let _ = self.parts.set(parts);
        Ok(())
    }

    /// The loaded extensions' workflows: each one's id, what it does, its parameters' schema,
    /// and the extension it is from.
    #[property]
    async fn catalogue(&self) -> Result<Vec<WorkflowInfo>, PropertyError> {
        let parts = self
            .parts
            .get()
            .ok_or_else(|| PropertyError::failed(anyhow::anyhow!("not started")))?;
        Ok(parts
            .extensions
            .workflows()
            .iter()
            .map(Into::into)
            .collect())
    }

    /// Runs workflow `workflow` with `parameters`, none when not given, as a hardware job after
    /// those before it, or, if its extension doesn't have the `instrument` permission, as a
    /// compute job beside them: the job, which the `jobs` Thing follows and cancels, its result
    /// the workflow's, the datasets made and the time taken. Refused at once with a workflow
    /// that isn't there, or with parameters it can't run with. The camera is put back as it was at
    /// the end, whatever happens; the stage and the light stay where the workflow leaves them.
    /// A run that goes on ten seconds after it is cancelled is reported in the job's log if it
    /// is Rust's; a Python one is stopped, and its job's error says so.
    #[action(global_lock = false)]
    async fn run(
        &self,
        workflow: String,
        #[param(default)] parameters: Option<serde_json::Value>,
    ) -> Result<Job, ActionError> {
        let parameters = parameters.unwrap_or_else(|| serde_json::json!({}));
        self.submit(workflow, parameters).await
    }
}

impl WorkflowsThing {
    /// Runs `workflow` with `parameters` as a hardware job, or a compute job if it can't use
    /// the microscope: the job.
    pub(crate) async fn submit(
        &self,
        workflow: String,
        parameters: serde_json::Value,
    ) -> Result<Job, ActionError> {
        let parts = self
            .parts
            .get()
            .cloned()
            .ok_or_else(|| ActionError::handled("the workflows haven't started"))?;
        let grace = self.grace;
        // Off the async threads, as the extension checks its parameters in its own code.
        tokio::task::spawn_blocking(move || {
            let workflow = parts.extensions.workflow(&workflow)?.clone();
            workflow.check(&parameters)?;
            let jobs = parts.jobs.clone();
            let name = format!("workflow {}", workflow.id);
            let kind = if workflow.uses_instrument() {
                JobKind::Hardware
            } else {
                JobKind::Compute
            };
            let id = jobs.submit(kind, &name, 0, move |ctx| {
                let result = parts.run(&workflow, &parameters, grace, ctx)?;
                serde_json::to_value(&result)
                    .map_err(|e| Error::internal(format!("a workflow's result: {e}")))
            })?;
            jobs.get(&id)
        })
        .await
        .map_err(anyhow::Error::from)?
        .map_err(error::action)
    }
}

#[cfg(test)]
mod tests;
