//! The `camera` Thing: its capabilities and configuration, each setting a property of its
//! own; the white balance the preview applies; and a stream into the frame bus, to watch:
//! whether it runs, the frames it has delivered and dropped, and the last frame's metadata.
//!
//! From P4.06a (ADR-0041):
//!
//! - **`configured`** is the configuration as the camera last took it, whoever set it, kept
//!   from the HAL's `Configured` event. Clients observe it: `config` and its parts are read
//!   each time, and teta-wot observes data properties only (Q83).
//! - **A write while the camera streams** stops it, configures it and starts it again into
//!   the frame bus, so one write changes a live camera (Q82). A value the camera refuses is
//!   refused before the stream stops.
//! - **A write while a hardware job runs** is refused, naming the job: a scan, a capture, an
//!   autofocus, a calibration or a workflow sets the camera for itself (Q85).
//! - **The configuration a person sets** through this Thing is kept, and set again at the next
//!   start (P4.11a): the live view's, not what a job sets for itself.
//! - **`disconnected`** says since when the camera has been gone, and why, as its driver says
//!   it, until the driver says it is back (P5.03c″). The driver opens it again, set and
//!   configured as it was, and streaming again if it was: `streaming` stays as it was, the
//!   stream's wish, and the status says the camera disconnected meanwhile.

use crate::error;
use crate::instrument::Instrument;
use crate::kept::Kept;
use anyhow::Context;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, OnceLock, Weak};
use teta_wot::prelude::*;
use tetera_acquire::FrameBus;
use tetera_core::frame::format::Binning;
use tetera_core::frame::meta::FrameMeta;
use tetera_core::{Error, Frame, PixelFormat, Rect, UtcTime};
use tetera_hal::camera::{Camera, CameraCapabilities, CameraConfig, CameraEvent, FrameSink};
use tetera_jobs::JobService;

/// Red's, green's and blue's gains, as the preview balances a raw frame (P1.14a). Each is above
/// zero, as the preview takes them: a write of one that isn't is refused (P4.11a′).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct WhiteBalance {
    /// Red's gain.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub red: f64,
    /// Green's gain.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub green: f64,
    /// Blue's gain.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub blue: f64,
}

impl Default for WhiteBalance {
    fn default() -> Self {
        Self {
            red: 1.0,
            green: 1.0,
            blue: 1.0,
        }
    }
}

/// What a stream has done since it started.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct FrameCount {
    /// Frames delivered.
    pub delivered: u64,
    /// Frames dropped before them.
    pub dropped: u64,
}

/// Since when the camera has been gone, and why: from its driver's word (P5.03c″).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Disconnection {
    /// When its driver said it gone, by the server's clock.
    pub since: UtcTime,
    /// Why, in the driver's words.
    pub why: String,
}

/// The camera.
#[derive(Thing)]
pub struct CameraThing {
    /// The white balance the preview applies: red's, green's and blue's gains. It starts
    /// balanced for the virtual light's colour temperature, unless one was saved;
    /// `balance_for_light` balances it for the light again. Its reset is no balance, 1, 1, 1,
    /// until the next start balances it. A camera that isn't the simulator's starts, and is
    /// balanced for the light, at 1, 1, 1: the simulator's model isn't its (P5.03c″).
    #[setting(default = WhiteBalance::default())]
    white_balance: Prop<WhiteBalance>,
    /// Whether the camera is streaming.
    #[property(readonly, default = false)]
    streaming: Prop<bool>,
    /// The frames the stream has delivered, and dropped, since it started.
    #[property(readonly, default = FrameCount::default())]
    frames: Prop<FrameCount>,
    /// The last frame's metadata: its number, times, settings, and where the stage was.
    #[property(readonly, default = None)]
    last_frame: Prop<Option<FrameMeta>>,
    /// The configuration as the camera last took it, whoever set it.
    ///
    /// This Thing, a scan, a capture or a workflow may have set it. Observe it to follow the
    /// camera's settings; write `config` or one of its parts to change them.
    #[property(readonly, default = None)]
    configured: Prop<Option<CameraConfig>>,
    /// Since when the camera has been disconnected, and why; none while it is there. Its
    /// driver opens it again once it is back, and streams again if it streamed (P5.03c″).
    #[property(readonly, default = None)]
    disconnected: Prop<Option<Disconnection>>,
    camera: OnceLock<Arc<dyn Camera>>,
    /// The jobs, for a write during a hardware job to be refused.
    jobs: OnceLock<Arc<JobService>>,
    /// Held through a write, so that two at once don't both stop and start the stream.
    writing: tokio::sync::Mutex<()>,
    /// The frame bus its stream goes into.
    bus: OnceLock<Arc<FrameBus>>,
    /// Itself, for the stream's sink to update its properties from the camera's thread.
    me: OnceLock<Weak<CameraThing>>,
    /// The configuration as a person last set it, through this Thing, kept for the next start
    /// (P4.11a): the live view's, not a scan's or a capture's.
    kept: OnceLock<Kept<CameraConfig>>,
    /// The instrument, for the light's balance (P4.11a′).
    instrument: OnceLock<Arc<Instrument>>,
}

impl CameraThing {
    fn camera(&self) -> Result<&Arc<dyn Camera>, PropertyError> {
        self.camera
            .get()
            .ok_or_else(|| PropertyError::failed(anyhow::anyhow!("not started")))
    }

    /// Its frames' size, as its configuration makes it, binning and region included.
    pub(crate) fn frame_size(&self) -> Result<(u32, u32), PropertyError> {
        let camera = self.camera()?;
        camera
            .capabilities()
            .layout(&camera.config())
            .map(|l| (l.width, l.height))
            .map_err(|e| error::property(e, None))
    }

    /// Where its stream's frames go, as `start_streaming` makes it: counted, their metadata
    /// kept, and into the frame bus. A capture restarts the live view with it.
    pub(crate) fn live_sink(&self) -> Arc<dyn FrameSink> {
        Arc::new(Counter {
            thing: self.me.get().cloned().unwrap_or_default(),
            bus: self.bus.get().cloned().unwrap_or_else(FrameBus::new),
        })
    }

    /// The frames the stream has delivered and dropped since it started, and whether it
    /// streams, for the status (P1.20a).
    pub(crate) fn counted(&self) -> (bool, FrameCount) {
        (self.streaming.get(), self.frames.get())
    }

    /// Since when the camera has been disconnected, and why, if it is, for the status
    /// (P5.03c″).
    pub(crate) fn disconnection(&self) -> Option<Disconnection> {
        self.disconnected.get()
    }

    /// The white balance's gains, red's, green's and blue's, for the preview.
    pub(crate) fn gains(&self) -> [f64; 3] {
        let w = self.white_balance.get();
        [w.red, w.green, w.blue]
    }

    /// The configuration, changed by `change`, applied, around a stop and a start if the
    /// camera streams: a 422 for one it doesn't take, and refused while a hardware job runs.
    async fn reconfigure(
        &self,
        value: serde_json::Value,
        change: impl FnOnce(&mut CameraConfig),
    ) -> Result<(), PropertyError> {
        let camera = self.camera()?.clone();
        let _writing = self.writing.lock().await;
        if let Some(job) = self.hardware_job() {
            return Err(error::property(job, Some(&value)));
        }
        let mut config = camera.config();
        change(&mut config);
        let sink = self.live_sink();
        let taken = tokio::task::spawn_blocking(move || {
            configure_live(camera.as_ref(), &config, sink).map(|()| camera.config())
        })
        .await
        .map_err(|e| PropertyError::failed(anyhow::Error::from(e)))?
        .map_err(|e| error::property(e, Some(&value)))?;
        if let Some(kept) = self.kept.get() {
            kept.keep(&taken);
        }
        Ok(())
    }

    /// Why the camera can't be set now: the hardware job running, if one is.
    fn hardware_job(&self) -> Option<Error> {
        crate::jobs::holding(self.jobs.get()?, "camera", "set it")
    }

    /// Keeps `configured` and `disconnected` as the camera's events tell them, on a thread of
    /// its own, until the camera or this Thing has gone.
    fn follow(me: Weak<Self>, camera: &Arc<dyn Camera>) -> anyhow::Result<()> {
        let events = camera.subscribe();
        std::thread::Builder::new()
            .name("camera events".into())
            .spawn(move || {
                while let Ok(event) = events.recv() {
                    let Some(thing) = me.upgrade() else {
                        return;
                    };
                    match event {
                        CameraEvent::Configured { config } => {
                            let _ = thing.configured.set(Some(config));
                        }
                        CameraEvent::Disconnected { message, .. } => {
                            tracing::warn!(why = %message, "the camera is disconnected");
                            let _ = thing.disconnected.set(Some(Disconnection {
                                since: UtcTime::now(),
                                why: message,
                            }));
                        }
                        CameraEvent::Reconnected { .. } => {
                            tracing::info!("the camera is back");
                            let _ = thing.disconnected.set(None);
                        }
                        _ => {}
                    }
                }
            })?;
        Ok(())
    }
}

/// `config` given to `camera`: around a stop and a start when it streams, into `sink`, so
/// one write changes a live camera (Q82). A configuration it doesn't take is refused before
/// the stream stops; one it refuses after, it streams on as it was.
fn configure_live(
    camera: &dyn Camera,
    config: &CameraConfig,
    sink: Arc<dyn FrameSink>,
) -> tetera_core::Result<()> {
    if !camera.is_streaming() {
        return camera.configure(config);
    }
    camera.capabilities().check(config)?;
    camera.stop()?;
    let taken = camera.configure(config);
    camera.start(sink)?;
    taken
}

#[thing_impl]
impl CameraThing {
    /// Finds the camera, and sets it as it was kept, if it was.
    #[on_start]
    async fn start(&self, ctx: ThingCtx) -> anyhow::Result<()> {
        let instrument = ctx
            .server()
            .service::<Instrument>()
            .context("the server has no instrument")?;
        let camera: Arc<dyn Camera> = instrument.camera.clone();
        let me = ctx
            .server()
            .thing_ref::<CameraThing>(ctx.name())
            .context("the camera Thing isn't on the server")?;
        // Subscribed before the first reading, so no change falls between them.
        Self::follow(Arc::downgrade(ThingRef::thing(&me)), &camera)?;
        let kept = Kept::<CameraConfig>::of(&ctx)?;
        if let Some(config) = kept.read() {
            let set = camera.clone();
            let taken = tokio::task::spawn_blocking(move || set.configure(&config)).await?;
            if let Err(e) = taken {
                tracing::warn!(error = %e, "the camera can't be set as it was kept");
            }
        }
        let _ = self.kept.set(kept);
        self.configured.set(Some(camera.config()))?;
        let _ = self.camera.set(camera);
        let _ = self.bus.set(instrument.bus.clone());
        if let Some(jobs) = ctx.server().service::<JobService>() {
            let _ = self.jobs.set(jobs);
        }
        // The white balance starts balanced for the virtual light, unless one was saved; a
        // camera that isn't the simulator's, at 1, 1, 1.
        if self.white_balance.get() == WhiteBalance::default() {
            let [red, green, blue] = instrument.white_balance();
            let _ = self.white_balance.set(WhiteBalance { red, green, blue });
        }
        let _ = self.instrument.set(instrument);
        let _ = self.me.set(Arc::downgrade(ThingRef::thing(&me)));
        Ok(())
    }

    /// Stops the stream, if it runs.
    #[on_stop]
    async fn stop_camera(&self) {
        if let Some(camera) = self.camera.get().cloned() {
            let _ = tokio::task::spawn_blocking(move || camera.stop()).await;
        }
    }

    /// What the camera can do: its modes and their bit depths and rates, exposures, gains,
    /// binnings, ROIs and triggers.
    #[property]
    async fn capabilities(&self) -> Result<CameraCapabilities, PropertyError> {
        Ok(self.camera()?.capabilities())
    }

    /// How it is set, all at once.
    #[property]
    async fn config(&self) -> Result<CameraConfig, PropertyError> {
        Ok(self.camera()?.config())
    }

    /// Sets it all at once, around a stop and a start if it streams: refused if it doesn't
    /// take it, or while a hardware job runs.
    #[setter(config)]
    async fn set_config(&self, value: CameraConfig) -> Result<(), PropertyError> {
        let json = serde_json::to_value(&value).unwrap_or_default();
        self.reconfigure(json, |c| *c = value).await
    }

    /// Its readout mode, by number.
    #[property]
    async fn mode(&self) -> Result<u32, PropertyError> {
        Ok(self.camera()?.config().mode)
    }

    /// Sets its mode.
    #[setter(mode)]
    async fn set_mode(&self, value: u32) -> Result<(), PropertyError> {
        self.reconfigure(value.into(), |c| c.mode = value).await
    }

    /// Its exposure, ms.
    #[property]
    async fn exposure(&self) -> Result<f64, PropertyError> {
        Ok(self.camera()?.config().exposure.as_secs_f64() * 1e3)
    }

    /// Sets its exposure, ms.
    #[setter(exposure)]
    async fn set_exposure(&self, value: f64) -> Result<(), PropertyError> {
        let exposure = std::time::Duration::try_from_secs_f64(value / 1e3).map_err(|_| {
            error::property(
                tetera_core::Error::invalid_argument(format!("an exposure of {value} ms")),
                Some(&value.into()),
            )
        })?;
        self.reconfigure(value.into(), |c| c.exposure = exposure)
            .await
    }

    /// Its gain.
    #[property]
    async fn gain(&self) -> Result<f64, PropertyError> {
        Ok(self.camera()?.config().gain)
    }

    /// Sets its gain.
    #[setter(gain)]
    async fn set_gain(&self, value: f64) -> Result<(), PropertyError> {
        self.reconfigure(value.into(), |c| c.gain = value).await
    }

    /// The bits each sample carries: 12 or 16 in 16-bit words, or 8.
    #[property]
    async fn bit_depth(&self) -> Result<u8, PropertyError> {
        Ok(self.camera()?.config().bit_depth)
    }

    /// Sets the bits each sample carries.
    #[setter(bit_depth)]
    async fn set_bit_depth(&self, value: u8) -> Result<(), PropertyError> {
        self.reconfigure(value.into(), |c| c.bit_depth = value)
            .await
    }

    /// The frames' pixel format, as the configuration makes it.
    #[property]
    async fn pixel_format(&self) -> Result<PixelFormat, PropertyError> {
        let camera = self.camera()?;
        camera
            .capabilities()
            .layout(&camera.config())
            .map(|l| l.format)
            .map_err(|e| error::property(e, None))
    }

    /// Its binning, on top of the mode's.
    #[property]
    async fn binning(&self) -> Result<Binning, PropertyError> {
        Ok(self.camera()?.config().binning)
    }

    /// Sets its binning.
    #[setter(binning)]
    async fn set_binning(&self, value: Binning) -> Result<(), PropertyError> {
        let json = serde_json::to_value(value).unwrap_or_default();
        self.reconfigure(json, |c| c.binning = value).await
    }

    /// The region read out, or `null` for the whole sensor.
    #[property]
    async fn roi(&self) -> Result<Option<Rect>, PropertyError> {
        Ok(self.camera()?.config().roi)
    }

    /// Sets the region read out.
    #[setter(roi)]
    async fn set_roi(&self, value: Option<Rect>) -> Result<(), PropertyError> {
        let json = serde_json::to_value(value).unwrap_or_default();
        self.reconfigure(json, |c| c.roi = value).await
    }

    /// Starts the stream into the frame bus: `frames` and `last_frame` follow it. Refused if
    /// it runs.
    #[action(global_lock = false)]
    async fn start_streaming(&self) -> Result<(), ActionError> {
        let camera = self
            .camera
            .get()
            .cloned()
            .ok_or_else(|| ActionError::handled("the camera hasn't started"))?;
        let sink = self.live_sink();
        self.frames.set(FrameCount::default())?;
        camera.start(sink).map_err(error::action)?;
        self.streaming.set(true)?;
        Ok(())
    }

    /// Balances the white for the light's colour temperature as it is now, as the camera
    /// starts when no balance was saved, and saves it: the Settings tab's reset of the
    /// balance (P4.11a′). On a camera that isn't the simulator's, 1, 1, 1 (P5.03c″).
    #[action(global_lock = false)]
    async fn balance_for_light(&self) -> Result<WhiteBalance, ActionError> {
        let instrument = self
            .instrument
            .get()
            .ok_or_else(|| ActionError::handled("the camera hasn't started"))?;
        let [red, green, blue] = instrument.white_balance();
        let balance = WhiteBalance { red, green, blue };
        self.white_balance.set(balance)?;
        Ok(balance)
    }

    /// Stops the stream: no frame comes after it ends.
    #[action(global_lock = false)]
    async fn stop_streaming(&self) -> Result<(), ActionError> {
        let camera = self
            .camera
            .get()
            .cloned()
            .ok_or_else(|| ActionError::handled("the camera hasn't started"))?;
        tokio::task::spawn_blocking(move || camera.stop())
            .await
            .map_err(anyhow::Error::from)?
            .map_err(error::action)?;
        self.streaming.set(false)?;
        Ok(())
    }
}

#[cfg(test)]
impl CameraThing {
    /// A sink for this Thing, as `start_streaming` makes.
    pub(crate) fn sink_for_tests(self: &Arc<Self>) -> Arc<dyn FrameSink> {
        Arc::new(Counter {
            thing: Arc::downgrade(self),
            bus: self.bus.get().cloned().unwrap_or_else(FrameBus::new),
        })
    }

    /// The frames counted.
    pub(crate) fn frame_count(&self) -> FrameCount {
        self.frames.get()
    }

    /// The last frame's number.
    pub(crate) fn last_seq(&self) -> Option<u64> {
        self.last_frame.get().map(|m| m.seq)
    }
}

#[cfg(test)]
mod tests;

/// Where a stream's frames go: counted, their metadata kept, and into the frame bus, which
/// lets them go once its readers have.
struct Counter {
    thing: Weak<CameraThing>,
    bus: Arc<FrameBus>,
}

impl FrameSink for Counter {
    fn deliver(&self, frame: Frame) {
        let Some(thing) = self.thing.upgrade() else {
            return;
        };
        let meta = frame.meta().clone();
        self.bus.publish(frame);
        let _ = thing.frames.update(|count| {
            count.delivered += 1;
            count.dropped += meta.dropped_before;
        });
        let _ = thing.last_frame.set(Some(meta));
    }
}
