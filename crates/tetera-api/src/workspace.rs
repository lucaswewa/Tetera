//! The `workspace` Thing (P4.10a, ADR-0044, Q91): what the user makes of a dataset's frames, kept
//! on the server and seen by every page.
//!
//! - **Annotations:** the user's shapes on a frame, kept as an `annotations` artifact whose maker
//!   is the user, replaced as one on each save; and deleted. Each change told by `changed`.
//! - **Measurements,** made by the server on the frame as the viewer shows it, developed as deep
//!   zoom develops it (`tetera_workflows::develop`): each shape's length, area, intensity, and
//!   the count of a table's points in it ([`tetera_store::annotations::measure`]). The frame last developed is kept, as the
//!   measurements of a frame are asked again and again as its shapes change.

use crate::error;
use crate::zoom::Developer;
use anyhow::Context;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use teta_wot::prelude::*;
use tetera_store::annotations::measure::{self, Measure};
use tetera_store::artifact::kinds::{Shape, check_shapes};
use tetera_store::{Annotated, Region, Store};
use tetera_workflows::develop::{Darkroom, develop};

/// A frame whose annotations changed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Changed {
    /// The dataset.
    pub dataset: String,
    /// The frame, from 0.
    pub frame: u64,
}

/// A frame developed, by its dataset and place.
type Developed = ((String, u64), Arc<Region>);

/// The workspace.
#[derive(Thing)]
pub struct WorkspaceThing {
    /// A frame's annotations saved or deleted.
    #[event]
    changed: Event<Changed>,
    store: OnceLock<Arc<Store>>,
    developer: OnceLock<Arc<Developer>>,
    developed: Arc<Mutex<Option<Developed>>>,
}

impl WorkspaceThing {
    fn store(&self) -> Result<Arc<Store>, ActionError> {
        self.store
            .get()
            .cloned()
            .ok_or_else(|| ActionError::handled("the workspace hasn't started"))
    }

    /// `work` with the store, off the async threads.
    async fn with<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Store) -> tetera_core::Result<T> + Send + 'static,
    ) -> Result<T, ActionError> {
        let store = self.store()?;
        tokio::task::spawn_blocking(move || work(&store))
            .await
            .map_err(anyhow::Error::from)?
            .map_err(error::action)
    }
}

#[thing_impl]
impl WorkspaceThing {
    /// Finds the store, and what frames are developed with.
    #[on_start]
    async fn start(&self, ctx: ThingCtx) -> anyhow::Result<()> {
        let server = ctx.server();
        let store = server
            .service::<Store>()
            .context("the server has no store")?;
        let developer = server
            .service::<Developer>()
            .context("the server has nothing to develop frames with")?;
        let _ = self.store.set(store);
        let _ = self.developer.set(developer);
        Ok(())
    }

    /// Dataset `dataset`'s annotations that the user made, by frame: each frame's shapes, in
    /// pixels from its top left corner.
    #[action(global_lock = false)]
    async fn annotations(&self, dataset: String) -> Result<Vec<Annotated>, ActionError> {
        self.with(move |s| s.annotations(&dataset)).await
    }

    /// Replaces the user's annotations of frame `frame` of dataset `dataset` with `shapes`, and
    /// tells of it: them, as kept; none if there are no shapes, which deletes the frame's.
    /// A frame the dataset hasn't is not found; a shape that isn't within it is refused.
    #[action(global_lock = false)]
    async fn save_annotations(
        &self,
        dataset: String,
        frame: u64,
        shapes: Vec<Shape>,
    ) -> Result<Option<Annotated>, ActionError> {
        let id = dataset.clone();
        let saved = self
            .with(move |s| s.save_annotations(&id, frame, shapes, crate::server::API_VERSION))
            .await?;
        self.changed.emit(Changed { dataset, frame });
        Ok(saved)
    }

    /// Deletes the user's annotations of frame `frame` of dataset `dataset`, and tells of it if
    /// there were any: whether there were.
    #[action(global_lock = false)]
    async fn delete_annotations(&self, dataset: String, frame: u64) -> Result<bool, ActionError> {
        let id = dataset.clone();
        let had = self.with(move |s| s.delete_annotations(&id, frame)).await?;
        if had {
            self.changed.emit(Changed { dataset, frame });
        }
        Ok(had)
    }

    /// Each of `shapes` on frame `frame` of dataset `dataset`, measured: its length or perimeter
    /// and its area, in pixels and µm from the dataset's pixel; each channel's intensity over the
    /// pixels it covers of the frame as the viewer shows it; and, given table `table`, an
    /// artifact with `x` and `y` columns in pixels, the count of its points in it. A frame the
    /// dataset hasn't is not found; a shape that isn't within it, or a table that isn't one, is
    /// refused.
    #[action(global_lock = false)]
    async fn measure(
        &self,
        dataset: String,
        frame: u64,
        shapes: Vec<Shape>,
        #[param(default)] table: Option<String>,
    ) -> Result<Vec<Measure>, ActionError> {
        let developer = self
            .developer
            .get()
            .cloned()
            .ok_or_else(|| ActionError::handled("the workspace hasn't started"))?;
        let developed = self.developed.clone();
        self.with(move |s| {
            let spec = s.read(&dataset)?.metadata().spec.clone();
            check_shapes(spec.width, spec.height, &shapes)?;
            let points = table.map(|id| s.table_points(&id)).transpose()?;
            let frame = developed_frame(s, &developer, &developed, &dataset, frame)?;
            Ok(shapes
                .iter()
                .map(|shape| measure::measure(shape, &frame, spec.pixel_size_um, points.as_deref()))
                .collect())
        })
        .await
    }
}

/// Frame `frame` of dataset `dataset` as the viewer shows it: the one kept, if it is that, or
/// developed and kept, the other let go first.
fn developed_frame(
    store: &Store,
    developer: &Developer,
    kept: &Mutex<Option<Developed>>,
    dataset: &str,
    frame: u64,
) -> tetera_core::Result<Arc<Region>> {
    let key = (dataset.to_owned(), frame);
    {
        let mut held = kept.lock().unwrap_or_else(PoisonError::into_inner);
        match &*held {
            Some((at, region)) if *at == key => return Ok(region.clone()),
            _ => *held = None,
        }
    }
    let rig = Darkroom {
        store,
        calibrations: Some(developer.calibration.store()),
        registry: &developer.registry,
        compute: &developer.compute,
    };
    let region = Arc::new(develop(rig, dataset, frame)?);
    *kept.lock().unwrap_or_else(PoisonError::into_inner) = Some((key, region.clone()));
    Ok(region)
}

#[cfg(test)]
mod tests;
