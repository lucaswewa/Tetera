//! The driver: Tucsen's camera opened through the [`Sdk`] trait, its capabilities read
//! (P5.03a″), set as Tetera says (P5.03a′), configured as the HAL says (P5.03a‴), and
//! `tetera-hal`'s [`Camera`], streaming and snapping its frames (P5.03b, [`stream`]).

use crate::capabilities::{self, Capabilities};
use crate::configure::{self, Configured};
use crate::sdk::{Handle, MICHROME_20, Sdk, VENDOR, info};
use crate::settings::{self, Read};
use crate::stream::{self, Feed, Plan, Stream};
use std::sync::atomic::AtomicU64;
use std::sync::mpsc::{Receiver, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tetera_core::frame::pool::HostAllocator;
use tetera_core::{Clock, Error, Frame, FramePool, Rect, Result, SystemClock};
use tetera_hal::Events;
use tetera_hal::camera::{Camera, CameraCapabilities, CameraConfig, CameraEvent, FrameSink};

/// Frames in a configuration's pool, unless [`Tucsen::with_pool`] says.
pub const POOL: usize = 8;

/// A Tucsen camera, open; its stream stopped, and the camera closed, when it drops.
pub struct Tucsen {
    sdk: Arc<dyn Sdk>,
    camera: Handle,
    model: String,
    capabilities: Capabilities,
    settings: Vec<Read>,
    /// Held while the camera is configured, or a stream starts, stops or snaps a frame, so
    /// none of them cross; taken before the rest. A sink, on the stream's thread, may read the
    /// configuration and ask whether it streams, and must not call these.
    turns: Mutex<()>,
    /// Held briefly, while it is read or changed: never while a stream's thread is waited for.
    state: Mutex<State>,
    stream: Mutex<Option<Stream>>,
    clock: Arc<dyn Clock>,
    events: Arc<Events<CameraEvent>>,
    seq: Arc<AtomicU64>,
    pool: usize,
    silence: Duration,
}

/// How the camera is set, and its frames' pool.
struct State {
    /// As last configured, or as the open left it.
    config: CameraConfig,
    /// The configuration's, made when a stream first needs it.
    pool: Option<FramePool>,
}

impl Tucsen {
    /// Opens the camera numbered `index` of those the SDK found, reads its capabilities, and
    /// sets each of [`settings::AT_OPEN`]: refused, and the camera closed again, if a
    /// capability can't be read or a setting doesn't hold. The capabilities are read first, as
    /// reading them sets each mode at each depth, and the settings are Tetera's last word.
    pub fn open(sdk: Arc<dyn Sdk>, index: u32) -> Result<Tucsen> {
        let camera = sdk.open(index)?;
        let opened = (|| {
            let vendor = sdk.info(camera, info::VENDOR)?.0;
            let product = sdk.info(camera, info::PRODUCT)?.0;
            let model = model(vendor, product);
            let capabilities = capabilities::read(sdk.as_ref(), camera, &model)?;
            let settings = settings::apply(sdk.as_ref(), camera)?;
            let config = configure::at_open(&settings)?;
            Ok((model, capabilities, settings, config))
        })();
        match opened {
            Ok((model, capabilities, settings, config)) => Ok(Tucsen {
                sdk,
                camera,
                model,
                capabilities,
                settings,
                turns: Mutex::new(()),
                state: Mutex::new(State { config, pool: None }),
                stream: Mutex::new(None),
                clock: Arc::new(SystemClock::new()),
                events: Arc::default(),
                seq: Arc::default(),
                pool: POOL,
                silence: stream::SILENCE,
            }),
            Err(e) => {
                let _ = sdk.close(camera);
                Err(e)
            }
        }
    }

    /// Its frames timed on `clock`, Tetera's, rather than a clock of its own.
    pub fn with_clock(mut self, clock: Arc<dyn Clock>) -> Self {
        self.clock = clock;
        self
    }

    /// Its frames from a pool of `frames` a configuration, rather than [`POOL`]: at least one.
    pub fn with_pool(mut self, frames: usize) -> Self {
        self.pool = frames.max(1);
        self
    }

    /// Its camera taken to have gone silent after `least` without a frame, if longer than
    /// twice a frame's time, rather than after [`stream::SILENCE`].
    pub fn with_silence(mut self, least: Duration) -> Self {
        self.silence = least;
        self
    }

    /// Its model, by its USB ids: the Linux SDK gives no text for it.
    pub fn model(&self) -> &str {
        &self.model
    }

    /// What it can do, as read at open.
    pub fn capabilities(&self) -> &Capabilities {
        &self.capabilities
    }

    /// Each setting set at open, as it was found and left.
    pub fn settings(&self) -> &[Read] {
        &self.settings
    }

    /// How it is set: as last configured, or as the open left it.
    pub fn config(&self) -> CameraConfig {
        lock(&self.state).config.clone()
    }

    /// Sets it to `config`: `Busy` while it streams. Checked first, against its capabilities
    /// and the gain's step in the mode's own range, and refused as an invalid argument before
    /// the SDK is called. Then each setting set in order and read back ([`configure`]): one
    /// that doesn't hold refuses the configuration, by its name, and the camera is set back as
    /// it was. Returns each setting as found and left, and says it was configured.
    pub fn configure(&self, config: &CameraConfig) -> Result<Configured> {
        let _turn = lock(&self.turns);
        let mut state = lock(&self.state);
        if self.streaming() {
            return Err(Error::busy(
                "the camera is streaming: stop it to configure it",
            ));
        }
        configure::check(&self.capabilities, config)?;
        match configure::apply(self.sdk.as_ref(), self.camera, config) {
            Ok(done) => {
                if state.config != *config {
                    state.pool = None;
                }
                state.config = config.clone();
                self.events.emit(CameraEvent::Configured {
                    config: config.clone(),
                });
                Ok(done)
            }
            Err(e) => Err(
                match configure::apply(self.sdk.as_ref(), self.camera, &state.config) {
                    Ok(_) => e.context("configuring the camera, which was set back as it was"),
                    Err(back) => e.context(format!(
                        "configuring the camera, which couldn't be set back as it was: {back}"
                    )),
                },
            ),
        }
    }

    /// Whether a stream runs: one that met a fault has ended.
    fn streaming(&self) -> bool {
        lock(&self.stream).as_ref().is_some_and(Stream::is_running)
    }

    /// What a stream of the camera needs.
    fn feed(&self) -> Feed {
        Feed {
            sdk: self.sdk.clone(),
            camera: self.camera,
            clock: self.clock.clone(),
            events: self.events.clone(),
            seq: self.seq.clone(),
        }
    }

    /// A stream's frames in the configuration: its pool, made on first use after each change,
    /// its row's time and the region read out.
    fn plan(&self, state: &mut State, said: bool) -> Result<Plan> {
        let config = state.config.clone();
        let mode = self.capabilities.hal.mode(config.mode)?;
        let roi = config.roi.unwrap_or(Rect {
            x: 0,
            y: 0,
            width: mode.width,
            height: mode.height,
        });
        let row = self
            .capabilities
            .ranges(config.mode, config.bit_depth)
            .and_then(|r| capabilities::row(&r.exposure_ms))
            .ok_or_else(|| {
                Error::hardware(format!(
                    "the camera gave mode {} at {} bits no row's time, so its frames can't be \
                     timed",
                    config.mode, config.bit_depth
                ))
            })?;
        let pool = match &state.pool {
            Some(pool) => pool.clone(),
            None => {
                let layout = self.capabilities.hal.layout(&config)?;
                let pool = FramePool::new(layout, self.pool, &HostAllocator)?;
                state.pool = Some(pool.clone());
                pool
            }
        };
        Ok(Plan {
            config,
            pool,
            row,
            roi,
            said,
            silence: self.silence,
        })
    }
}

impl Camera for Tucsen {
    fn capabilities(&self) -> CameraCapabilities {
        self.capabilities.hal.clone()
    }

    fn config(&self) -> CameraConfig {
        Tucsen::config(self)
    }

    fn configure(&self, config: &CameraConfig) -> Result<()> {
        Tucsen::configure(self, config).map(drop)
    }

    fn start(&self, sink: Arc<dyn FrameSink>) -> Result<()> {
        let _turn = lock(&self.turns);
        let mut state = lock(&self.state);
        let mut stream = lock(&self.stream);
        if stream.as_ref().is_some_and(Stream::is_running) {
            return Err(Error::busy("the camera is streaming already"));
        }
        // One that met a fault has ended, and said so.
        if let Some(ended) = stream.take() {
            let _ = ended.stop();
        }
        let plan = self.plan(&mut state, true)?;
        *stream = Some(Stream::start(&self.feed(), plan, sink)?);
        Ok(())
    }

    /// Stops the stream, if one runs; another stop, or a start, waits for it. A fault the
    /// stream met, a panic in its sink among them, was said as it happened.
    fn stop(&self) -> Result<()> {
        let _turn = lock(&self.turns);
        let stream = lock(&self.stream).take();
        if let Some(stream) = stream {
            let _ = stream.stop();
        }
        Ok(())
    }

    fn is_streaming(&self) -> bool {
        self.streaming()
    }

    /// A stream of one frame: the first the capture gives, within `timeout`, which the
    /// driver keeps, as the SDK doesn't.
    fn snap(&self, timeout: Duration) -> Result<Frame> {
        let _turn = lock(&self.turns);
        if self.streaming() {
            return Err(Error::busy(
                "the camera is streaming: stop it to snap a frame",
            ));
        }
        let plan = self.plan(&mut lock(&self.state), false)?;
        let (one, frame) = sync_channel(1);
        let sink: Arc<dyn FrameSink> = Arc::new(move |f: Frame| {
            let _ = one.try_send(f);
        });
        let stream = Stream::start(&self.feed(), plan, sink)?;
        let got = frame.recv_timeout(timeout);
        let ended = stream.stop();
        match got {
            Ok(frame) => Ok(frame),
            Err(_) => Err(ended.err().unwrap_or_else(|| {
                Error::timeout(format!("the camera gave no frame within {timeout:?}"))
            })),
        }
    }

    fn trigger(&self) -> Result<()> {
        Err(Error::invalid_argument(
            "the camera free-runs: it takes no software trigger",
        ))
    }

    fn subscribe(&self) -> Receiver<CameraEvent> {
        self.events.subscribe()
    }
}

/// The lock, even if a thread panicked holding it: a configuration is whole or not set.
fn lock<T>(held: &Mutex<T>) -> MutexGuard<'_, T> {
    held.lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A camera's model, by its USB ids.
pub fn model(vendor: i32, product: i32) -> String {
    match (u16::try_from(vendor), u16::try_from(product)) {
        (Ok(VENDOR), Ok(MICHROME_20)) => "Tucsen MIChrome 20".to_string(),
        _ => format!("a Tucsen camera, {vendor:04x}:{product:04x}"),
    }
}

impl Drop for Tucsen {
    fn drop(&mut self) {
        let _ = Camera::stop(self);
        let _ = self.sdk.close(self.camera);
    }
}

#[cfg(test)]
mod tests;
