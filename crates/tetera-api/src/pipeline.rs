//! The `pipeline` Thing (P1.19b, plan §6.7 and §6.11): the node catalogue; the recipes, the
//! stock ones read only and the saved ones read, checked, saved, changed and deleted; a recipe
//! run on a dataset as a compute job, which the `jobs` Thing follows and cancels, or the
//! results a run of it made already; and a dataset's results, with their provenance.

mod one_node;

use crate::calibration::Calibration;
use crate::error;
use crate::instrument::Instrument;
use anyhow::Context;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, OnceLock};
use teta_wot::prelude::*;
use tetera_core::{Error, UtcTime};
use tetera_jobs::{Job, JobKind, JobService};
use tetera_pipeline::provenance::Provenance;
use tetera_pipeline::{Entry, Plan, Problem, Recipe, Registry};
use tetera_store::recipes::Recipes;
use tetera_store::{DatasetInfo, Store};
use tetera_workflows::batch::{BatchRequest, BatchRig, ColourFrom};

/// The tiles a run takes when it isn't told: 1,024 pixels each way.
pub const TILE: [u32; 2] = [1_024, 1_024];

/// A recipe, as the Thing lists it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RecipeInfo {
    /// Its name.
    pub name: String,
    /// What it does.
    pub summary: String,
    /// Whether it is one of Tetera's own, read only.
    pub stock: bool,
    /// When it was first saved; none for a stock one.
    pub created: Option<UtcTime>,
    /// When it was last changed; none for a stock one.
    pub changed: Option<UtcTime>,
}

/// One of a dataset's results.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ResultInfo {
    /// The recipe's output it holds.
    pub output: String,
    /// It, as the index has it.
    pub dataset: DatasetInfo,
    /// What it came from.
    pub provenance: Provenance,
}

/// What the Thing works with, found when it starts.
#[derive(Clone)]
struct Parts {
    instrument: Arc<Instrument>,
    store: Arc<Store>,
    recipes: Arc<Recipes>,
    calibration: Arc<Calibration>,
    jobs: Arc<JobService>,
    registry: Arc<Registry>,
}

impl Parts {
    /// What a batch runs with: the store, the calibration sets, the stock nodes, and the
    /// backends the previews have, the GPU if there is one.
    fn rig(&self) -> BatchRig<'_> {
        BatchRig {
            store: &self.store,
            calibrations: Some(self.calibration.store()),
            registry: &self.registry,
            compute: &self.instrument.previews,
        }
    }

    /// Starts `request` as a compute job: the job. What the batch would refuse is refused at
    /// once.
    fn start(&self, request: BatchRequest) -> tetera_core::Result<Job> {
        let checked = tetera_workflows::batch::check(&self.rig(), &request)?;
        let parts = self.clone();
        let name = format!("batch {}", request.recipe.name);
        let id = self
            .jobs
            .submit(JobKind::Compute, &name, checked.vram, move |ctx| {
                let r = tetera_workflows::batch::batch(&parts.rig(), &request, &mut |done, m| {
                    ctx.progress(done, m);
                    ctx.check()
                })?;
                ctx.log(format!(
                    "{} result{} of dataset {}, {}: {} frames in {:.1} s, key {}",
                    r.results.len(),
                    if r.results.len() == 1 { "" } else { "s" },
                    request.dataset,
                    if r.reused { "reused" } else { "made" },
                    r.frames,
                    r.seconds,
                    r.provenance.key
                ));
                serde_json::to_value(&r)
                    .map_err(|e| Error::internal(format!("a batch's result: {e}")))
            })?;
        self.jobs.get(&id)
    }

    /// The recipe named `name`: a stock one, or a saved one, read.
    fn recipe(&self, name: &str) -> tetera_core::Result<Recipe> {
        if let Some(stock) = tetera_pipeline::recipe::stock()
            .into_iter()
            .find(|r| r.name == name)
        {
            return Ok(stock);
        }
        Recipe::from_json(&self.recipes.get(name)?.json)
    }
}

/// The pipeline.
#[derive(Thing)]
pub struct PipelineThing {
    parts: OnceLock<Parts>,
}

impl PipelineThing {
    /// `work` with the parts, off the async threads: SQLite, the disk and the plans block.
    async fn with<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Parts) -> tetera_core::Result<T> + Send + 'static,
    ) -> Result<T, ActionError> {
        let parts = self
            .parts
            .get()
            .cloned()
            .ok_or_else(|| ActionError::handled("the pipeline hasn't started"))?;
        tokio::task::spawn_blocking(move || work(&parts))
            .await
            .map_err(anyhow::Error::from)?
            .map_err(error::action)
    }
}

impl PipelineThing {
    /// Runs `node` with `params` over `dataset`'s whole frames, as a batch named `name`: its job
    /// (P2.07b′).
    pub(crate) async fn run_node(
        &self,
        name: String,
        node: String,
        params: serde_json::Value,
        dataset: String,
    ) -> Result<Job, ActionError> {
        self.with(move |p| {
            let found = p.registry.find(&node, None).map_err(Error::not_found)?;
            let spec = p.store.read(&dataset)?.metadata().spec.clone();
            p.start(BatchRequest {
                recipe: one_node::recipe(&name, found.descriptor(), params, &spec)?,
                dataset,
                frames: None,
                tile: None,
                colour: ColourFrom::default(),
            })
        })
        .await
    }
}

/// Each problem, said in one error.
fn problems(recipe: &str, problems: &[Problem]) -> Error {
    let all: Vec<String> = problems.iter().map(Problem::to_string).collect();
    Error::invalid_argument(format!(
        "recipe `{recipe}` has {} problem{}: {}",
        problems.len(),
        if problems.len() == 1 { "" } else { "s" },
        all.join("; ")
    ))
}

#[thing_impl]
impl PipelineThing {
    /// Finds the instrument, the store, the recipes, the calibration sets and the job
    /// service; the registry is the server's, the stock nodes and the extensions' (P2.03a).
    #[on_start]
    async fn find_parts(&self, ctx: ThingCtx) -> anyhow::Result<()> {
        let server = ctx.server();
        let parts = Parts {
            instrument: server
                .service::<Instrument>()
                .context("the server has no instrument")?,
            store: server
                .service::<Store>()
                .context("the server has no store")?,
            recipes: server
                .service::<Recipes>()
                .context("the server has no recipes")?,
            calibration: server
                .service::<Calibration>()
                .context("the server has no calibration sets")?,
            jobs: server
                .service::<JobService>()
                .context("the server has no job service")?,
            registry: server
                .service::<Registry>()
                .context("the server has no registry")?,
        };
        let _ = self.parts.set(parts);
        Ok(())
    }

    /// The nodes: each one's id, version, summary, ports, parameters' schema, backends, how
    /// far it reaches, and whether it keeps state.
    #[property]
    async fn catalogue(&self) -> Result<Vec<Entry>, PropertyError> {
        let parts = self
            .parts
            .get()
            .ok_or_else(|| PropertyError::failed(anyhow::anyhow!("not started")))?;
        Ok(parts.registry.catalogue())
    }

    /// The recipes: Tetera's own, read only, then those saved, each by name.
    #[property]
    async fn recipes(&self) -> Result<Vec<RecipeInfo>, PropertyError> {
        let parts = self
            .parts
            .get()
            .cloned()
            .ok_or_else(|| PropertyError::failed(anyhow::anyhow!("not started")))?;
        tokio::task::spawn_blocking(move || list(&parts))
            .await
            .map_err(|e| PropertyError::failed(anyhow::Error::from(e)))?
            .map_err(|e| error::property(e, None))
    }

    /// Recipe `name`: one of Tetera's own, or a saved one.
    #[action(global_lock = false)]
    async fn get_recipe(&self, name: String) -> Result<Recipe, ActionError> {
        self.with(move |p| p.recipe(&name)).await
    }

    /// `recipe`'s problems, all at once, each where it is, in words and by structure, and what
    /// is wrong: none for a recipe that runs.
    #[action(global_lock = false)]
    async fn check(&self, recipe: Recipe) -> Result<Vec<Problem>, ActionError> {
        self.with(move |p| Ok(Plan::check(&recipe, &p.registry).err().unwrap_or_default()))
            .await
    }

    /// Saves `recipe` under its name, or changes the saved one of that name, keeping when it
    /// was first saved. Refused with each of its problems, or under the name of one of
    /// Tetera's own.
    #[action(global_lock = false)]
    async fn save_recipe(&self, recipe: Recipe) -> Result<RecipeInfo, ActionError> {
        self.with(move |p| {
            if is_stock(&recipe.name) {
                return Err(Error::invalid_argument(format!(
                    "recipe `{}` is Tetera's own: save yours under another name",
                    recipe.name
                )));
            }
            if let Err(found) = Plan::check(&recipe, &p.registry) {
                return Err(problems(&recipe.name, &found));
            }
            let saved = p.recipes.save(&recipe.name, &recipe.to_json())?;
            Ok(RecipeInfo {
                name: saved.name,
                summary: recipe.summary,
                stock: false,
                created: Some(saved.created),
                changed: Some(saved.changed),
            })
        })
        .await
    }

    /// Deletes saved recipe `name`. Refused for one of Tetera's own.
    #[action(global_lock = false)]
    async fn delete_recipe(&self, name: String) -> Result<(), ActionError> {
        self.with(move |p| {
            if is_stock(&name) {
                return Err(Error::invalid_argument(format!(
                    "recipe `{name}` is Tetera's own, and stays"
                )));
            }
            p.recipes.delete(&name)
        })
        .await
    }

    /// Runs recipe `recipe`, by name, on dataset `dataset`, as a compute job: the job, which
    /// the `jobs` Thing follows and cancels, its result the batch's: its results, whether
    /// they were there already, their provenance, the frames and the time. In tiles of
    /// `tile`, 1,024 × 1,024 when not given, or whole frames with `whole`; `frames` names the
    /// recipe's input for the frames when it has several; `colour` is `calibration` when not
    /// given. Refused at once for a dataset or recipe that isn't there, a result, a recipe with
    /// problems, or one the batch can't run on the dataset.
    #[action(global_lock = false)]
    async fn run(
        &self,
        dataset: String,
        recipe: String,
        #[param(default)] frames: Option<String>,
        #[param(default)] tile: Option<[u32; 2]>,
        #[param(default)] whole: Option<bool>,
        #[param(default)] colour: Option<ColourFrom>,
    ) -> Result<Job, ActionError> {
        self.with(move |p| {
            p.start(BatchRequest {
                dataset,
                recipe: p.recipe(&recipe)?,
                frames,
                tile: if whole.unwrap_or(false) {
                    None
                } else {
                    Some(tile.unwrap_or(TILE))
                },
                colour: colour.unwrap_or_default(),
            })
        })
        .await
    }

    /// Dataset `dataset`'s results, the newest first: each with the output it holds and its
    /// provenance.
    #[action(global_lock = false)]
    async fn results(&self, dataset: String) -> Result<Vec<ResultInfo>, ActionError> {
        self.with(move |p| {
            p.store
                .results(&dataset)?
                .into_iter()
                .map(|d| {
                    let derived =
                        p.store
                            .read(&d.id)?
                            .metadata()
                            .derived
                            .clone()
                            .ok_or_else(|| {
                                Error::internal(format!(
                                    "result {} says nothing of its making",
                                    d.id
                                ))
                            })?;
                    let provenance = serde_json::from_value(derived.provenance).map_err(|e| {
                        Error::internal(format!("result {}'s provenance: {e}", d.id))
                    })?;
                    Ok(ResultInfo {
                        output: derived.output,
                        dataset: d,
                        provenance,
                    })
                })
                .collect()
        })
        .await
    }
}

/// The recipes, Tetera's own first.
fn list(parts: &Parts) -> tetera_core::Result<Vec<RecipeInfo>> {
    let mut all: Vec<RecipeInfo> = tetera_pipeline::recipe::stock()
        .into_iter()
        .map(|r| RecipeInfo {
            name: r.name,
            summary: r.summary,
            stock: true,
            created: None,
            changed: None,
        })
        .collect();
    for saved in parts.recipes.list()? {
        let summary = Recipe::from_json(&saved.json)
            .map(|r| r.summary)
            .unwrap_or_default();
        all.push(RecipeInfo {
            name: saved.name,
            summary,
            stock: false,
            created: Some(saved.created),
            changed: Some(saved.changed),
        });
    }
    Ok(all)
}

/// Whether `name` is one of Tetera's own recipes.
fn is_stock(name: &str) -> bool {
    tetera_pipeline::recipe::stock()
        .iter()
        .any(|r| r.name == name)
}

#[cfg(test)]
mod tests;
