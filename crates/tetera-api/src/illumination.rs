//! The `illumination` Thing: the transmitted light, on or off, its intensity and its colour
//! temperature.
//!
//! **`state`** is the light's state as it last told it, whoever set it: observe it to follow a
//! change made anywhere, by another page or by a job (P4.06c, Q83). `on`, `intensity` and
//! `colour_temperature` still read it, and change it, refused while a hardware job runs, naming
//! the job (Q85).
//!
//! The light as a person last set it is kept, and set so again at the next start (P4.11a).

use crate::error;
use crate::instrument::Instrument;
use crate::kept::Kept;
use anyhow::Context;
use std::sync::{Arc, OnceLock, Weak};
use teta_wot::prelude::*;
use tetera_core::Error;
use tetera_core::frame::meta::LightState;
use tetera_hal::illumination::{Illumination, IlluminationCapabilities, IlluminationEvent};
use tetera_jobs::JobService;
use tetera_sim::light::CHANNEL;

/// The light.
#[derive(Thing)]
pub struct IlluminationThing {
    /// The light's state, as it last told it, whoever set it. Observe it to follow a change;
    /// write `on`, `intensity` or `colour_temperature` to make one.
    #[property(readonly, default = None)]
    state: Prop<Option<LightState>>,
    light: OnceLock<Arc<dyn Illumination>>,
    /// The jobs, for a change during a hardware job to be refused.
    jobs: OnceLock<Arc<JobService>>,
    /// The light as a person last set it, kept for the next start.
    kept: OnceLock<Kept<LightState>>,
}

impl IlluminationThing {
    fn light(&self) -> Result<&Arc<dyn Illumination>, PropertyError> {
        self.light
            .get()
            .ok_or_else(|| PropertyError::failed(anyhow::anyhow!("not started")))
    }

    fn now(&self) -> Result<LightState, PropertyError> {
        self.light()?
            .state(CHANNEL)
            .map_err(|e| error::property(e, None))
    }

    /// The light's state, changed by `change`, set: a 422 for one it doesn't take, and refused
    /// while a hardware job runs.
    fn change(
        &self,
        value: serde_json::Value,
        change: impl FnOnce(&mut LightState),
    ) -> Result<(), PropertyError> {
        if let Some(job) = self.hardware_job() {
            return Err(error::property(job, Some(&value)));
        }
        let mut state = self.now()?;
        change(&mut state);
        self.light()?
            .set(CHANNEL, state)
            .map_err(|e| error::property(e, Some(&value)))?;
        if let Some(kept) = self.kept.get() {
            kept.keep(&state);
        }
        Ok(())
    }

    /// Why the light can't be set now: the hardware job running, if one is.
    fn hardware_job(&self) -> Option<Error> {
        crate::jobs::holding(self.jobs.get()?, "light", "set it")
    }

    /// Keeps `state` as the light's events tell it, its channel's, on a thread of its own,
    /// until the light or this Thing has gone.
    fn follow(me: Weak<Self>, light: &Arc<dyn Illumination>) -> anyhow::Result<()> {
        let events = light.subscribe();
        std::thread::Builder::new()
            .name("light events".into())
            .spawn(move || {
                while let Ok(IlluminationEvent::Changed { channel, state }) = events.recv() {
                    let Some(thing) = me.upgrade() else {
                        return;
                    };
                    if channel == CHANNEL {
                        let _ = thing.state.set(Some(state));
                    }
                }
            })?;
        Ok(())
    }
}

#[thing_impl]
impl IlluminationThing {
    /// Finds the light, follows it, and sets it as it was kept, if it was.
    #[on_start]
    async fn start(&self, ctx: ThingCtx) -> anyhow::Result<()> {
        let instrument = ctx
            .server()
            .service::<Instrument>()
            .context("the server has no instrument")?;
        let light: Arc<dyn Illumination> = instrument.light.clone();
        let me = ctx
            .server()
            .thing_ref::<IlluminationThing>(ctx.name())
            .context("the illumination Thing isn't on the server")?;
        // Subscribed before the first reading, so no change falls between them.
        Self::follow(Arc::downgrade(ThingRef::thing(&me)), &light)?;
        let kept = Kept::<LightState>::of(&ctx)?;
        if let Some(state) = kept.read()
            && let Err(e) = light.set(CHANNEL, state)
        {
            tracing::warn!(error = %e, "the light can't be set as it was kept");
        }
        let _ = self.kept.set(kept);
        self.state.set(light.state(CHANNEL).ok())?;
        let _ = self.light.set(light);
        if let Some(jobs) = ctx.server().service::<JobService>() {
            let _ = self.jobs.set(jobs);
        }
        Ok(())
    }

    /// What the light can do: its channels, whether each dims, and its colour temperatures.
    #[property]
    async fn capabilities(&self) -> Result<IlluminationCapabilities, PropertyError> {
        Ok(self.light()?.capabilities())
    }

    /// Whether the light is on.
    #[property]
    async fn on(&self) -> Result<bool, PropertyError> {
        Ok(self.now()?.on)
    }

    /// Turns the light on or off.
    #[setter(on)]
    async fn set_on(&self, value: bool) -> Result<(), PropertyError> {
        self.change(value.into(), |s| s.on = value)
    }

    /// Its intensity, from 0 to 1.
    #[property(ge = 0, le = 1)]
    async fn intensity(&self) -> Result<f64, PropertyError> {
        Ok(self.now()?.intensity)
    }

    /// Sets its intensity.
    #[setter(intensity)]
    async fn set_intensity(&self, value: f64) -> Result<(), PropertyError> {
        self.change(value.into(), |s| s.intensity = value)
    }

    /// Its colour temperature, K, or `null` for the light's own.
    #[property]
    async fn colour_temperature(&self) -> Result<Option<f64>, PropertyError> {
        Ok(self.now()?.colour_temperature_k)
    }

    /// Sets its colour temperature.
    #[setter(colour_temperature)]
    async fn set_colour_temperature(&self, value: Option<f64>) -> Result<(), PropertyError> {
        let json = serde_json::to_value(value).unwrap_or_default();
        self.change(json, |s| s.colour_temperature_k = value)
    }
}

#[cfg(test)]
mod tests;
