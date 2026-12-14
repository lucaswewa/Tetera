//! The `objective` Thing: the objectives the instrument knows, and which is fitted. They are
//! swapped by hand: the user says which is fitted, and the camera sees through it.
//!
//! **`current`** is the objective fitted as the mount last told it, whoever said so: observe it
//! to follow a change made anywhere (P4.06c, Q83). `fitted` and `objective` still read it, and
//! `fitted` and `remove` change it, refused while a hardware job runs, naming the job (Q85).
//!
//! The objective a person says is fitted is kept, and fitted again at the next start (P4.11a).

use crate::error;
use crate::instrument::Instrument;
use crate::kept::Kept;
use anyhow::Context;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, OnceLock, Weak};
use teta_wot::prelude::*;
use tetera_core::Error;
use tetera_hal::objective::{Objective, ObjectiveEvent, ObjectiveMount};
use tetera_jobs::JobService;

/// The objective mount.
#[derive(Thing)]
pub struct ObjectiveThing {
    /// The objective fitted, in full, or `null` for none, as the mount last told it, whoever
    /// said so. Observe it to follow a change; write `fitted` to make one.
    #[property(readonly, default = None)]
    current: Prop<Option<Objective>>,
    mount: OnceLock<Arc<dyn ObjectiveMount>>,
    /// The jobs, for a change during a hardware job to be refused.
    jobs: OnceLock<Arc<JobService>>,
    /// The objective a person last said is fitted, kept for the next start.
    kept: OnceLock<Kept<Fitted>>,
}

/// The objective kept as fitted, by name, or none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Fitted {
    fitted: Option<String>,
}

impl ObjectiveThing {
    fn mount(&self) -> Result<&Arc<dyn ObjectiveMount>, PropertyError> {
        self.mount
            .get()
            .ok_or_else(|| PropertyError::failed(anyhow::anyhow!("not started")))
    }

    /// Keeps the objective fitted now, for the next start.
    fn keep(&self, mount: &Arc<dyn ObjectiveMount>) {
        if let Some(kept) = self.kept.get() {
            kept.keep(&Fitted {
                fitted: mount.fitted().map(|o| o.name),
            });
        }
    }

    /// Why the objective can't be changed now: the hardware job running, if one is.
    fn hardware_job(&self) -> Option<Error> {
        crate::jobs::holding(self.jobs.get()?, "objective", "change it")
    }

    /// Keeps `current` as the mount's events tell it, on a thread of its own, until the mount
    /// or this Thing has gone.
    fn follow(me: Weak<Self>, mount: &Arc<dyn ObjectiveMount>) -> anyhow::Result<()> {
        let events = mount.subscribe();
        std::thread::Builder::new()
            .name("objective events".into())
            .spawn(move || {
                while let Ok(ObjectiveEvent::Fitted { objective }) = events.recv() {
                    let Some(thing) = me.upgrade() else {
                        return;
                    };
                    let _ = thing.current.set(objective);
                }
            })?;
        Ok(())
    }
}

#[thing_impl]
impl ObjectiveThing {
    /// Finds the objective mount, follows it, and fits the objective kept, if one was.
    #[on_start]
    async fn start(&self, ctx: ThingCtx) -> anyhow::Result<()> {
        let instrument = ctx
            .server()
            .service::<Instrument>()
            .context("the server has no instrument")?;
        let mount: Arc<dyn ObjectiveMount> = instrument.objectives.clone();
        let me = ctx
            .server()
            .thing_ref::<ObjectiveThing>(ctx.name())
            .context("the objective Thing isn't on the server")?;
        // Subscribed before the first reading, so no change falls between them.
        Self::follow(Arc::downgrade(ThingRef::thing(&me)), &mount)?;
        let kept = Kept::<Fitted>::of(&ctx)?;
        if let Some(Fitted { fitted }) = kept.read()
            && let Err(e) = mount.fit(fitted.as_deref())
        {
            tracing::warn!(error = %e, "the objective kept can't be fitted");
        }
        let _ = self.kept.set(kept);
        self.current.set(mount.fitted())?;
        let _ = self.mount.set(mount);
        if let Some(jobs) = ctx.server().service::<JobService>() {
            let _ = self.jobs.set(jobs);
        }
        Ok(())
    }

    /// The objectives it can take: name, model, magnification, NA, working distance.
    #[property]
    async fn catalogue(&self) -> Result<Vec<Objective>, PropertyError> {
        Ok(self.mount()?.catalogue().objectives)
    }

    /// The objective fitted, by name, or `null` for none.
    #[property]
    async fn fitted(&self) -> Result<Option<String>, PropertyError> {
        Ok(self.mount()?.fitted().map(|o| o.name))
    }

    /// Says which objective is fitted, by its name in the catalogue; refused while a hardware
    /// job runs. (teta-wot takes a `null` body as a missing one, so `remove` says that none
    /// is.)
    #[setter(fitted)]
    async fn set_fitted(&self, value: Option<String>) -> Result<(), PropertyError> {
        let json = serde_json::to_value(&value).unwrap_or_default();
        let mount = self.mount()?;
        if let Some(job) = self.hardware_job() {
            return Err(error::property(job, Some(&json)));
        }
        mount
            .fit(value.as_deref())
            .map_err(|e| error::property(e, Some(&json)))?;
        self.keep(mount);
        Ok(())
    }

    /// The objective fitted, in full, or `null` for none.
    #[property]
    async fn objective(&self) -> Result<Option<Objective>, PropertyError> {
        Ok(self.mount()?.fitted())
    }

    /// Says that no objective is fitted: the camera sees nothing but its own noise. Refused
    /// while a hardware job runs.
    #[action(global_lock = false)]
    async fn remove(&self) -> Result<(), ActionError> {
        let mount = self
            .mount
            .get()
            .ok_or_else(|| ActionError::handled("the objective mount hasn't started"))?;
        if let Some(job) = self.hardware_job() {
            return Err(error::action(job));
        }
        mount.fit(None).map_err(error::action)?;
        self.keep(mount);
        Ok(())
    }
}

#[cfg(test)]
mod tests;
