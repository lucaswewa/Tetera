//! The driver: Tucsen's camera opened through the [`Sdk`] trait, its capabilities read
//! (P5.03a″), set as Tetera says (P5.03a′), configured as the HAL says (P5.03a‴), and
//! `tetera-hal`'s [`Camera`], streaming and snapping its frames (P5.03b, [`stream`]). Gone,
//! unplugged or silent, the camera is said to be, and opened again once it is back, by a
//! thread of its own (P5.03c′, [`watch`]).

pub mod watch;

use crate::capabilities::{self, Capabilities};
use crate::configure::{self, Configured};
use crate::sdk::{Handle, MICHROME_20, Sdk, VENDOR, info};
use crate::settings::{self, Read};
use crate::stream::{self, Feed, Plan, Stream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, sync_channel};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use tetera_core::frame::pool::{Allocator, HostAllocator};
use tetera_core::{Clock, Error, Frame, FramePool, Rect, Result, SystemClock, Timestamp};
use tetera_hal::Events;
use tetera_hal::camera::{Camera, CameraCapabilities, CameraConfig, CameraEvent, FrameSink};

/// Frames in a configuration's pool, unless [`Tucsen::with_pool`] says.
pub const POOL: usize = 8;

/// A Tucsen camera, open, and watched; its watch ended, its stream stopped, and the camera
/// closed, when it drops.
pub struct Tucsen {
    inner: Arc<Inner>,
    watch: Option<JoinHandle<()>>,
}

/// What the camera's calls and its watch's thread share.
struct Inner {
    sdk: Arc<dyn Sdk>,
    /// Its number among the cameras the SDK finds, as it was opened.
    index: u32,
    model: String,
    /// Held while the camera is configured, or a stream starts, stops or snaps a frame, or the
    /// watch closes or opens it, so none of them cross; taken before the rest. A sink, on the
    /// stream's thread, may read the configuration and ask whether it streams, and must not
    /// call these.
    turns: Mutex<()>,
    /// Held briefly, while it is read or changed: never while a stream's thread is waited for.
    /// Taken before `stream`.
    state: Mutex<State>,
    stream: Mutex<Option<Stream>>,
    knobs: Mutex<Knobs>,
    events: Arc<Events<CameraEvent>>,
    seq: Arc<AtomicU64>,
    /// Whether the watch opens the camera again once it is back, and says it gone.
    reconnecting: AtomicBool,
    /// Set as it drops: the watch ends.
    ending: Mutex<bool>,
    woken: Condvar,
}

/// What its builders set.
struct Knobs {
    clock: Arc<dyn Clock>,
    pool: usize,
    silence: Duration,
    allocator: Arc<dyn Allocator>,
}

/// How the camera is set, and its frames' pool.
struct State {
    /// As last configured, or as the open left it.
    config: CameraConfig,
    /// The configuration's, made when a stream first needs it.
    pool: Option<FramePool>,
    /// The camera's handle: none once the watch has closed the camera gone.
    camera: Option<Handle>,
    /// As read at the open, or the last reconnection.
    capabilities: Capabilities,
    /// As set at the open, or the last reconnection.
    settings: Vec<Read>,
    /// The sink of the stream last started, until it is stopped or ends otherwise than by the
    /// camera's going: a stream the camera's going stopped starts again into it.
    sink: Option<Arc<dyn FrameSink>>,
    /// Since when the camera has been gone, until it is back.
    gone: Option<Timestamp>,
}

impl State {
    /// The camera's handle, unless it is gone.
    fn connected(&self) -> Result<Handle> {
        match (self.gone, self.camera) {
            (None, Some(camera)) => Ok(camera),
            _ => Err(Error::hardware(
                "the camera is disconnected: it is opened again once it is back",
            )),
        }
    }
}

/// A camera opened, its capabilities read and its settings set, as the open and the watch's
/// reconnection do it.
struct Opened {
    camera: Handle,
    model: String,
    capabilities: Capabilities,
    settings: Vec<Read>,
    config: CameraConfig,
}

/// Opens the camera numbered `index`, reads its capabilities, and sets each of
/// [`settings::AT_OPEN`]: refused, and the camera closed again, if a capability can't be read
/// or a setting doesn't hold.
fn opened(sdk: &dyn Sdk, index: u32) -> Result<Opened> {
    let camera = sdk.open(index)?;
    let read = (|| {
        let vendor = sdk.info(camera, info::VENDOR)?.0;
        let product = sdk.info(camera, info::PRODUCT)?.0;
        let model = model(vendor, product);
        let capabilities = capabilities::read(sdk, camera, &model)?;
        let settings = settings::apply(sdk, camera)?;
        let config = configure::at_open(&settings)?;
        Ok(Opened {
            camera,
            model,
            capabilities,
            settings,
            config,
        })
    })();
    if read.is_err() {
        let _ = sdk.close(camera);
    }
    read
}

impl Tucsen {
    /// Opens the camera numbered `index` of those the SDK found, reads its capabilities, and
    /// sets each of [`settings::AT_OPEN`]: refused, and the camera closed again, if a
    /// capability can't be read or a setting doesn't hold. The capabilities are read first, as
    /// reading them sets each mode at each depth, and the settings are Tetera's last word.
    /// Then its watch starts ([`watch`]), from where the camera is plugged in.
    pub fn open(sdk: Arc<dyn Sdk>, index: u32) -> Result<Tucsen> {
        let o = opened(sdk.as_ref(), index)?;
        let device = sdk.device();
        let inner = Arc::new(Inner {
            sdk,
            index,
            model: o.model,
            turns: Mutex::new(()),
            state: Mutex::new(State {
                config: o.config,
                pool: None,
                camera: Some(o.camera),
                capabilities: o.capabilities,
                settings: o.settings,
                sink: None,
                gone: None,
            }),
            stream: Mutex::new(None),
            knobs: Mutex::new(Knobs {
                clock: Arc::new(SystemClock::new()),
                pool: POOL,
                silence: stream::SILENCE,
                allocator: Arc::new(HostAllocator),
            }),
            events: Arc::default(),
            seq: Arc::default(),
            reconnecting: AtomicBool::new(true),
            ending: Mutex::new(false),
            woken: Condvar::new(),
        });
        let mut camera = Tucsen { inner, watch: None };
        let mine = camera.inner.clone();
        camera.watch = Some(
            std::thread::Builder::new()
                .name("tucsen watch".into())
                .spawn(move || watch::run(&mine, device))
                .map_err(|e| Error::internal(format!("couldn't start the camera's watch: {e}")))?,
        );
        Ok(camera)
    }

    /// Its frames timed on `clock`, Tetera's, rather than a clock of its own.
    pub fn with_clock(self, clock: Arc<dyn Clock>) -> Self {
        lock(&self.inner.knobs).clock = clock;
        self
    }

    /// Its frames from a pool of `frames` a configuration, rather than [`POOL`]: at least one.
    pub fn with_pool(self, frames: usize) -> Self {
        lock(&self.inner.knobs).pool = frames.max(1);
        self
    }

    /// Its frames' pools from `allocator`, rather than the host's memory: the GPU's pinned
    /// memory, so a frame goes to the device at the bus's full speed (P5.06b).
    pub fn with_allocator(self, allocator: Arc<dyn Allocator>) -> Self {
        lock(&self.inner.knobs).allocator = allocator;
        self
    }

    /// Its camera taken to have gone silent after `least` without a frame, if longer than
    /// twice a frame's time, rather than after [`stream::SILENCE`].
    pub fn with_silence(self, least: Duration) -> Self {
        lock(&self.inner.knobs).silence = least;
        self
    }

    /// Whether its watch says the camera gone, and opens it again once it is back: it does
    /// unless said.
    pub fn with_reconnecting(self, on: bool) -> Self {
        self.inner.reconnecting.store(on, Ordering::Release);
        self
    }

    /// Its model, by its USB ids: the Linux SDK gives no text for it.
    pub fn model(&self) -> &str {
        &self.inner.model
    }

    /// What it can do, as read at open, or when it was last opened again.
    pub fn capabilities(&self) -> Capabilities {
        lock(&self.inner.state).capabilities.clone()
    }

    /// Each setting set at open, or when it was last opened again, as it was found and left.
    pub fn settings(&self) -> Vec<Read> {
        lock(&self.inner.state).settings.clone()
    }

    /// How it is set: as last configured, or as the open left it.
    pub fn config(&self) -> CameraConfig {
        lock(&self.inner.state).config.clone()
    }

    /// Since when it has been gone, unplugged or silent, if it is.
    pub fn disconnected(&self) -> Option<Timestamp> {
        lock(&self.inner.state).gone
    }

    /// Sets it to `config`: `Busy` while it streams, refused while it is disconnected. Checked
    /// first, against its capabilities and the gain's step in the mode's own range, and refused
    /// as an invalid argument before the SDK is called. Then each setting set in order and read
    /// back ([`configure`]): one that doesn't hold refuses the configuration, by its name, and
    /// the camera is set back as it was. Returns each setting as found and left, and says it
    /// was configured.
    pub fn configure(&self, config: &CameraConfig) -> Result<Configured> {
        let inner = &self.inner;
        let _turn = lock(&inner.turns);
        let mut state = lock(&inner.state);
        let camera = state.connected()?;
        if inner.streaming() {
            return Err(Error::busy(
                "the camera is streaming: stop it to configure it",
            ));
        }
        configure::check(&state.capabilities, config)?;
        match configure::apply(inner.sdk.as_ref(), camera, config) {
            Ok(done) => {
                if state.config != *config {
                    state.pool = None;
                }
                state.config = config.clone();
                inner.events.emit(CameraEvent::Configured {
                    config: config.clone(),
                });
                Ok(done)
            }
            Err(e) => Err(
                match configure::apply(inner.sdk.as_ref(), camera, &state.config) {
                    Ok(_) => e.context("configuring the camera, which was set back as it was"),
                    Err(back) => e.context(format!(
                        "configuring the camera, which couldn't be set back as it was: {back}"
                    )),
                },
            ),
        }
    }
}

impl Inner {
    /// Whether a stream runs: one that met a fault has ended.
    fn streaming(&self) -> bool {
        lock(&self.stream).as_ref().is_some_and(Stream::is_running)
    }

    /// The clock its frames and events are timed on.
    fn clock(&self) -> Arc<dyn Clock> {
        lock(&self.knobs).clock.clone()
    }

    /// What a stream of the camera, `camera`, needs.
    fn feed(&self, camera: Handle) -> Feed {
        Feed {
            sdk: self.sdk.clone(),
            camera,
            clock: self.clock(),
            events: self.events.clone(),
            seq: self.seq.clone(),
        }
    }

    /// A stream's frames in the configuration: its pool, made on first use after each change,
    /// its row's time and the region read out.
    fn plan(&self, state: &mut State, said: bool) -> Result<Plan> {
        let config = state.config.clone();
        let mode = state.capabilities.hal.mode(config.mode)?;
        let roi = config.roi.unwrap_or(Rect {
            x: 0,
            y: 0,
            width: mode.width,
            height: mode.height,
        });
        let row = state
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
        let (frames, silence, allocator) = {
            let knobs = lock(&self.knobs);
            (knobs.pool, knobs.silence, knobs.allocator.clone())
        };
        let pool = match &state.pool {
            Some(pool) => pool.clone(),
            None => {
                let layout = state.capabilities.hal.layout(&config)?;
                let pool = FramePool::new(layout, frames, allocator.as_ref())?;
                state.pool = Some(pool.clone());
                pool
            }
        };
        // The mode's binning, by its size: a frame row is that many of the sensor's.
        let binning = capabilities::MICHROME_20
            .iter()
            .find(|k| (k.width, k.height) == (mode.width, mode.height))
            .map_or(1, |k| k.binning);
        Ok(Plan {
            config,
            pool,
            row,
            binning,
            roi,
            said,
            silence,
        })
    }

    /// Starts a stream into `sink`, which is kept for the stream to start again into, should
    /// the camera go and come back: `Busy` while one runs, refused while it is disconnected.
    /// The caller holds the turn.
    fn stream_into(&self, sink: Arc<dyn FrameSink>) -> Result<()> {
        let mut state = lock(&self.state);
        let camera = state.connected()?;
        let mut stream = lock(&self.stream);
        if stream.as_ref().is_some_and(Stream::is_running) {
            return Err(Error::busy("the camera is streaming already"));
        }
        // One that met a fault has ended, and said so.
        if let Some(ended) = stream.take() {
            let _ = ended.stop();
        }
        let plan = self.plan(&mut state, true)?;
        *stream = Some(Stream::start(&self.feed(camera), plan, sink.clone())?);
        state.sink = Some(sink);
        Ok(())
    }

    /// The frame `frame` gives within `timeout`: `None` if it gives none, or its stream ends,
    /// and the camera's refusal if it goes meanwhile.
    fn await_frame(
        &self,
        frame: &Receiver<Frame>,
        timeout: Duration,
    ) -> std::result::Result<Frame, Option<Error>> {
        let until = Instant::now() + timeout;
        loop {
            let left = until.saturating_duration_since(Instant::now());
            match frame.recv_timeout(left.min(watch::LOOK)) {
                Ok(frame) => return Ok(frame),
                Err(RecvTimeoutError::Disconnected) => return Err(None),
                Err(RecvTimeoutError::Timeout) => {
                    if let Err(e) = lock(&self.state).connected() {
                        return Err(Some(e));
                    }
                    if left <= watch::LOOK {
                        return Err(None);
                    }
                }
            }
        }
    }

    /// Waits `time`, or until the camera drops: whether it is dropping.
    fn rest(&self, time: Duration) -> bool {
        let ending = lock(&self.ending);
        if *ending {
            return true;
        }
        *self
            .woken
            .wait_timeout(ending, time)
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .0
    }

    /// The camera is dropping: its watch ends.
    fn end(&self) {
        *lock(&self.ending) = true;
        self.woken.notify_all();
    }
}

impl Camera for Tucsen {
    fn capabilities(&self) -> CameraCapabilities {
        lock(&self.inner.state).capabilities.hal.clone()
    }

    fn config(&self) -> CameraConfig {
        Tucsen::config(self)
    }

    fn configure(&self, config: &CameraConfig) -> Result<()> {
        Tucsen::configure(self, config).map(drop)
    }

    /// Streams into `sink`: refused while it is disconnected; started again into it, should
    /// the camera go and come back, until stopped.
    fn start(&self, sink: Arc<dyn FrameSink>) -> Result<()> {
        let _turn = lock(&self.inner.turns);
        self.inner.stream_into(sink)
    }

    /// Stops the stream, if one runs, and lets its sink go: a stream the camera's going stopped
    /// doesn't start again. Another stop, or a start, waits for it. A fault the stream met, a
    /// panic in its sink among them, was said as it happened.
    fn stop(&self) -> Result<()> {
        let _turn = lock(&self.inner.turns);
        let stream = lock(&self.inner.stream).take();
        lock(&self.inner.state).sink = None;
        if let Some(stream) = stream {
            let _ = stream.stop();
        }
        Ok(())
    }

    fn is_streaming(&self) -> bool {
        self.inner.streaming()
    }

    /// A stream of one frame: the first the capture gives, within `timeout`, which the
    /// driver keeps, as the SDK doesn't. Refused while it is disconnected, and ended if it goes.
    fn snap(&self, timeout: Duration) -> Result<Frame> {
        let inner = &self.inner;
        let _turn = lock(&inner.turns);
        let (camera, plan) = {
            let mut state = lock(&inner.state);
            let camera = state.connected()?;
            if inner.streaming() {
                return Err(Error::busy(
                    "the camera is streaming: stop it to snap a frame",
                ));
            }
            (camera, inner.plan(&mut state, false)?)
        };
        let (one, frame) = sync_channel(1);
        let sink: Arc<dyn FrameSink> = Arc::new(move |f: Frame| {
            let _ = one.try_send(f);
        });
        let stream = Stream::start(&inner.feed(camera), plan, sink)?;
        let got = inner.await_frame(&frame, timeout);
        let ended = stream.stop();
        match got {
            Ok(frame) => Ok(frame),
            Err(Some(gone)) => Err(gone),
            Err(None) => Err(ended.err().unwrap_or_else(|| {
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
        self.inner.events.subscribe()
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
        self.inner.end();
        if let Some(watch) = self.watch.take() {
            let _ = watch.join();
        }
        let _ = Camera::stop(self);
        let camera = lock(&self.inner.state).camera.take();
        if let Some(camera) = camera {
            let _ = self.inner.sdk.close(camera);
        }
    }
}

#[cfg(test)]
mod tests;
