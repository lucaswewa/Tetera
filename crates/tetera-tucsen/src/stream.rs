//! The stream (P5.03b, ADR-0046): a capture's frames, waited for on a thread of its own, copied
//! into frames from the camera's pool, and delivered to a sink.
//!
//! - **The SDK's wait holds until a frame comes,** whatever its timeout (P5.03b's survey): a
//!   stream is stopped by aborting the wait, again and again until the thread has ended, as an
//!   abort with no wait in progress does nothing. Once [`Stream::stop`] returns, the thread has
//!   ended, and no frame reaches the sink.
//! - **Only the stream's thread** waits, and stops the capture, so a session records its calls
//!   in one order.
//! - **Frames are laid out as the HAL says:** RGGB in 16-bit words, 8 bits widened, 16 as the
//!   SDK gives them; each checked against the configuration's size and depth, and dropped, and
//!   said, if it isn't.
//! - **Times** (Q99): the camera gives none. A frame's exposure ended a readout before it came,
//!   [`ROWS_A_FRAME`] rows' time at the row the open read, and started an exposure before that.
//! - **Numbers:** every frame the camera made counts, delivered or dropped, so a frame's number
//!   less the last one's, less one, is the frames dropped between.
//!
//! What it checks (P5.03b′), each said as a drop with its reason, or an error:
//!
//! - **Gaps:** a frame two or more slots of the frames' pace after the last counts the frames
//!   the camera missed between; one up to [`LATE`] of a frame's time late is in its own slot,
//!   as the link's frames can be ([`Pace`]).
//! - **A camera gone silent:** no frame in twice a frame's time and [`SILENCE`], the first a
//!   frame's time more, as a capture takes up to a second to start. The SDK's wait would hold
//!   for ever, so a watchdog's thread aborts it, and the stream ends with an error, for the driver's
//!   watch to open the camera again (P5.03c′).
//! - **Broken frames** (Q98): the green sites of [`CHECKED`] rows of cells, spread over the
//!   frame, under a quarter of the red and blue sites', as the MIChrome 20 can send in mode 1 at
//!   8 bits; a frame too dark to tell isn't judged.
//! - **The black level** (Q97): [`BLACK`], as the open sets the camera.

use crate::capabilities::ROWS_A_FRAME;
use crate::measure::{self, Mosaic};
use crate::sdk::{Format, FrameInfo, Handle, Sdk};
use std::panic::AssertUnwindSafe;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use tetera_core::{
    Clock, Error, ErrorKind, FrameLayout, FrameMut, FramePool, Rect, Result, Timestamp,
};
use tetera_hal::Events;
use tetera_hal::camera::{CameraConfig, CameraEvent, DropReason, FrameSink};

/// The timeout each wait is given, which the kit doesn't keep.
pub const WAIT_MS: i32 = 1_000;
/// How often a stream being stopped is aborted again, until its thread ends.
const ABORT_AGAIN: Duration = Duration::from_millis(10);
/// The least time without a frame before a camera is taken to have gone silent.
pub const SILENCE: Duration = Duration::from_secs(2);
/// Rows of cells the broken-frame check reads, spread evenly over the frame (Q98).
pub const CHECKED: usize = 32;
/// The frames' black level, in their samples: none, as the open sets the black level's offset
/// to 0 (Q97). Black clips at 0, so a dark's mean lies a little over it; P5.04a's darks
/// measure it.
pub const BLACK: u16 = 0;

/// What a stream needs of its camera.
#[derive(Clone)]
pub struct Feed {
    /// The SDK.
    pub sdk: Arc<dyn Sdk>,
    /// The camera.
    pub camera: Handle,
    /// The clock frames are timed on.
    pub clock: Arc<dyn Clock>,
    /// Where its events are said.
    pub events: Arc<Events<CameraEvent>>,
    /// The next frame's number, shared by every stream of the camera.
    pub seq: Arc<AtomicU64>,
}

/// One stream's frames: as configured, laid out, and from where.
pub struct Plan {
    /// The configuration.
    pub config: CameraConfig,
    /// The frames' pool, of the configuration's layout.
    pub pool: FramePool,
    /// A row's time, as the open read it in the configuration's mode and depth: the sensor's.
    pub row: Duration,
    /// The sensor's rows a frame's row bins: a frame row is read in that many rows' times
    /// (P5.06c).
    pub binning: u32,
    /// The region of the sensor read out.
    pub roi: Rect,
    /// Whether it says it started and stopped: a snap's stream doesn't.
    pub said: bool,
    /// The least time without a frame before the camera is taken to have gone silent:
    /// [`SILENCE`], unless the driver says.
    pub silence: Duration,
}

impl Plan {
    /// A frame's time: its readout, [`ROWS_A_FRAME`] rows, or its exposure, the longer, as the
    /// camera exposes one frame while it reads the last out.
    pub fn frame_time(&self) -> Duration {
        self.row.mul_f64(ROWS_A_FRAME).max(self.config.exposure)
    }

    /// How long the camera may send no frame: twice a frame's time, and [`Plan::silence`].
    pub fn allowed(&self) -> Duration {
        (self.frame_time() * 2).max(self.silence)
    }
}

/// The share of a frame's time a frame may come late and still be in its own slot.
pub const LATE: f64 = 0.75;
/// The intervals of one slot the pace is the median of.
const KEPT: usize = 15;
/// How far the pace may stray from a frame's time from the rows: the link, and WSL's clock,
/// move it by several per cent (P5.03a″, P5.03b′).
const STRAY: (f64, f64) = (0.8, 1.25);

/// The frames' pace, by which a gap is told from a late frame (P5.03b′'s survey: the link's
/// frames come up to 10 ms late, and the next as much early). Each frame is in a slot of the
/// pace, counted from the last frame's: one up to [`LATE`] of a frame's time late is in its
/// own, so a late frame counts no gap; a frame in a slot past the next is a gap, and the slots
/// between are the frames the camera missed. The slots are timed from the earliest frames, at
/// once to an earlier one, and to a later one halfway while the pace is learnt, then a quarter
/// of the way; the pace is the median of the
/// last 15 intervals of one slot, a frame's time at first, and kept within 0.8 and 1.25 of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Pace {
    /// A frame's time from the rows and exposure, in seconds.
    expected: f64,
    /// When the last frame's slot began, and when that frame came.
    due: Option<(f64, f64)>,
    /// The last intervals of one slot.
    intervals: std::collections::VecDeque<f64>,
}

impl Pace {
    /// A pace for frames `expected` seconds apart.
    pub fn new(expected: f64) -> Pace {
        Pace {
            expected,
            due: None,
            intervals: std::collections::VecDeque::with_capacity(KEPT),
        }
    }

    /// The interval expected now, in seconds.
    pub fn period(&self) -> f64 {
        let mut kept: Vec<f64> = self.intervals.iter().copied().collect();
        kept.sort_by(f64::total_cmp);
        let median = kept.get(kept.len() / 2).copied().unwrap_or(self.expected);
        median.clamp(STRAY.0 * self.expected, STRAY.1 * self.expected)
    }

    /// A frame came at `at` seconds: the frames the camera missed before it.
    pub fn came(&mut self, at: f64) -> u64 {
        let Some((due, last)) = self.due else {
            self.due = Some((at, at));
            return 0;
        };
        let period = self.period();
        let slots = (((at - due) / period + 1.0 - LATE).floor() as u64).max(1);
        if slots == 1 {
            if self.intervals.len() == KEPT {
                self.intervals.pop_front();
            }
            self.intervals.push_back(at - last);
        }
        let due = due + slots as f64 * period;
        let early = at - due;
        // Halfway to a later frame while the pace is learnt, a quarter once it is.
        let settle = if self.intervals.len() < KEPT {
            2.0
        } else {
            4.0
        };
        let due = due + if early < 0.0 { early } else { early / settle };
        self.due = Some((due, at));
        slots - 1
    }
}

/// A stream's beat: when its last frame came, which its watchdog keeps watch on.
struct Watch {
    beat: Mutex<Beat>,
    changed: Condvar,
    /// Set by the watchdog, before it aborts the wait, when the camera has gone silent.
    silent: AtomicBool,
}

struct Beat {
    /// When the last frame came, or the capture started.
    at: Instant,
    /// Whether a frame has come.
    came: bool,
    /// The stream is ending, or has ended: the watchdog watches no more.
    over: bool,
}

impl Watch {
    fn beat(&self) -> MutexGuard<'_, Beat> {
        self.beat.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A frame came.
    fn came(&self) {
        let mut beat = self.beat();
        beat.at = Instant::now();
        beat.came = true;
    }

    /// The stream is ending: the watchdog, waiting or aborting, ends.
    fn over(&self) {
        self.beat().over = true;
        self.changed.notify_all();
    }
}

/// A stream running, until it is stopped or ends.
pub struct Stream {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<Result<()>>,
    watch: Arc<Watch>,
    watchdog: Option<JoinHandle<()>>,
    feed: Feed,
}

impl Stream {
    /// Starts the camera's capture, refused as the SDK refuses it, then the thread that waits
    /// for its frames and delivers them to `sink`.
    pub fn start(feed: &Feed, plan: Plan, sink: Arc<dyn FrameSink>) -> Result<Stream> {
        feed.sdk.start(feed.camera, Format::Raw)?;
        let stop = Arc::new(AtomicBool::new(false));
        let watch = Arc::new(Watch {
            beat: Mutex::new(Beat {
                at: Instant::now(),
                came: false,
                over: false,
            }),
            changed: Condvar::new(),
            silent: AtomicBool::new(false),
        });
        let (said, allowed, first) = (
            plan.said,
            plan.allowed(),
            plan.allowed() + plan.frame_time(),
        );
        let (mine, flag, beat) = (feed.clone(), stop.clone(), watch.clone());
        let spawned = std::thread::Builder::new()
            .name("tucsen stream".into())
            .spawn(move || run(&mine, &plan, &*sink, &flag, &beat));
        let thread = match spawned {
            Ok(thread) => thread,
            Err(e) => {
                let _ = feed.sdk.stop(feed.camera);
                return Err(Error::internal(format!(
                    "couldn't start the camera's stream: {e}"
                )));
            }
        };
        let (mine, beat) = (feed.clone(), watch.clone());
        let watchdog = std::thread::Builder::new()
            .name("tucsen watchdog".into())
            .spawn(move || watchdog(&mine, &beat, allowed, first));
        let mut stream = Stream {
            stop,
            thread,
            watch,
            watchdog: None,
            feed: feed.clone(),
        };
        match watchdog {
            Ok(watchdog) => stream.watchdog = Some(watchdog),
            Err(e) => {
                let _ = stream.stop();
                return Err(Error::internal(format!(
                    "couldn't start the camera's watchdog: {e}"
                )));
            }
        }
        if said {
            feed.events.emit(CameraEvent::Started);
        }
        Ok(stream)
    }

    /// Whether its thread runs: a stream that met a fault has ended by itself.
    pub fn is_running(&self) -> bool {
        !self.thread.is_finished()
    }

    /// Whether its watchdog found the camera gone silent, and ended it.
    pub fn silent(&self) -> bool {
        self.watch.silent.load(Ordering::Acquire)
    }

    /// Stops it: the wait in progress aborted, until the thread ends, which stops the capture.
    /// Returns how the stream ended: a fault it met, said already as an event, or a panic.
    pub fn stop(self) -> Result<()> {
        self.stop.store(true, Ordering::Release);
        self.watch.over();
        while !self.thread.is_finished() {
            self.feed.sdk.abort(self.feed.camera);
            std::thread::sleep(ABORT_AGAIN);
        }
        if let Some(watchdog) = self.watchdog {
            let _ = watchdog.join();
        }
        self.thread
            .join()
            .map_err(|_| Error::internal("the camera's stream panicked"))?
    }
}

/// The watchdog's thread: once no frame has come in `allowed`, or `first` for the first, the
/// camera has gone silent, so the stream's wait, which would hold for ever, is aborted, again
/// until the stream's thread has ended.
fn watchdog(feed: &Feed, watch: &Watch, allowed: Duration, first: Duration) {
    let mut beat = watch.beat();
    loop {
        if beat.over {
            return;
        }
        let due = beat.at + if beat.came { allowed } else { first };
        let now = Instant::now();
        if now >= due {
            break;
        }
        beat = watch
            .changed
            .wait_timeout(beat, due - now)
            .unwrap_or_else(PoisonError::into_inner)
            .0;
    }
    watch.silent.store(true, Ordering::Release);
    while !beat.over {
        drop(beat);
        feed.sdk.abort(feed.camera);
        beat = watch.beat();
        if beat.over {
            break;
        }
        beat = watch
            .changed
            .wait_timeout(beat, ABORT_AGAIN)
            .unwrap_or_else(PoisonError::into_inner)
            .0;
    }
}

/// Why a frame the camera made reaches no sink.
enum Lost {
    /// No frame of the pool was free: the sink keeps them.
    NoBuffer,
    /// Its green sites are missing (Q98).
    Broken,
    /// It isn't the frame configured.
    Wrong(Error),
}

impl Lost {
    /// As the HAL says it.
    fn reason(&self) -> DropReason {
        match self {
            Lost::NoBuffer => DropReason::NoBuffer,
            Lost::Broken => DropReason::Broken,
            Lost::Wrong(_) => DropReason::Malformed,
        }
    }
}

/// The stream's thread: its frames until it is stopped or meets a fault, a panic in the sink
/// among them; then the capture stopped. A fault is said, and returned.
fn run(
    feed: &Feed,
    plan: &Plan,
    sink: &dyn FrameSink,
    stop: &AtomicBool,
    watch: &Watch,
) -> Result<()> {
    let ended =
        std::panic::catch_unwind(AssertUnwindSafe(|| frames(feed, plan, sink, stop, watch)))
            .unwrap_or_else(|panic| {
                let text = panic
                    .downcast_ref::<&str>()
                    .map(|s| s.to_string())
                    .or_else(|| panic.downcast_ref::<String>().cloned())
                    .unwrap_or_default();
                Err(Error::internal(format!(
                    "the camera's stream panicked: {text}"
                )))
            });
    watch.over();
    let stopped = feed
        .sdk
        .stop(feed.camera)
        .map_err(|e| e.context("stopping the camera's capture"));
    let ended = ended.and(stopped);
    if let Err(e) = &ended {
        feed.events.emit(CameraEvent::Error {
            kind: e.kind(),
            message: e.to_string(),
        });
    }
    if plan.said {
        feed.events.emit(CameraEvent::Stopped);
    }
    ended
}

/// Each frame waited for, laid out and delivered, until the stream is stopped or meets a fault;
/// gaps counted, and a silence ended.
fn frames(
    feed: &Feed,
    plan: &Plan,
    sink: &dyn FrameSink,
    stop: &AtomicBool,
    watch: &Watch,
) -> Result<()> {
    let mut dropped = 0;
    let mut pace = Pace::new(plan.frame_time().as_secs_f64());
    loop {
        if stop.load(Ordering::Acquire) {
            return Ok(());
        }
        let mut lent = None;
        let waited = feed.sdk.wait(feed.camera, WAIT_MS, &mut |info, data| {
            lent = Some((feed.clock.now(), lay_out(plan, info, data)));
        });
        // Aborted by the stop, or a frame made for no one.
        if stop.load(Ordering::Acquire) {
            return Ok(());
        }
        if watch.silent.load(Ordering::Acquire) {
            return Err(Error::hardware(format!(
                "the camera sent no frame in {:?}: it has gone silent",
                plan.allowed()
            )));
        }
        match waited {
            Ok(()) => {}
            Err(e) if e.kind() == ErrorKind::Timeout => continue,
            Err(e) => return Err(e.context("waiting for the camera's next frame")),
        }
        let Some((at, made)) = lent else {
            return Err(Error::hardware(
                "the SDK's wait returned, and lent no frame",
            ));
        };
        watch.came();
        let missed = pace.came(at.as_duration().as_secs_f64());
        if missed > 0 {
            feed.seq.fetch_add(missed, Ordering::SeqCst);
            dropped += missed;
            feed.events.emit(CameraEvent::Dropped {
                count: missed,
                reason: DropReason::Missed,
            });
        }
        let seq = feed.seq.fetch_add(1, Ordering::SeqCst);
        match made {
            Ok(mut frame) => {
                stamp(&mut frame, plan, seq, at, std::mem::take(&mut dropped));
                sink.deliver(frame.freeze());
            }
            Err(lost) => {
                if let Lost::Wrong(e) = &lost {
                    feed.events.emit(CameraEvent::Error {
                        kind: e.kind(),
                        message: e.message().to_string(),
                    });
                }
                dropped += 1;
                feed.events.emit(CameraEvent::Dropped {
                    count: 1,
                    reason: lost.reason(),
                });
            }
        }
    }
}

/// The SDK's frame copied into a frame of the pool, laid out as the HAL says: 8 bits widened to
/// 16-bit words, 16 as they are, little-endian both. Refused if it isn't the frame configured.
fn lay_out(plan: &Plan, info: FrameInfo, data: &[u8]) -> std::result::Result<FrameMut, Lost> {
    let layout: &FrameLayout = plan.pool.layout();
    let bytes = if plan.config.bit_depth > 8 { 2 } else { 1 };
    let (width, height) = (layout.width as usize, layout.height as usize);
    if info.channels != 1
        || usize::from(info.element_bytes) != bytes
        || usize::from(info.width) != width
        || usize::from(info.height) != height
        || data.len() != width * height * bytes
    {
        return Err(Lost::Wrong(Error::hardware(format!(
            "the camera gave a frame of {} × {}, {} channel(s) of {} byte(s), {} bytes in all, \
             where Tetera configured {width} × {height} at {} bits: dropped",
            info.width,
            info.height,
            info.channels,
            info.element_bytes,
            data.len(),
            plan.config.bit_depth
        ))));
    }
    if broken(data, width, height, bytes, plan.config.bit_depth) {
        return Err(Lost::Broken);
    }
    let mut frame = plan.pool.try_take().ok_or(Lost::NoBuffer)?;
    let stride = layout.stride;
    let out = frame.data_mut();
    for (y, row) in data.chunks_exact(width * bytes).enumerate() {
        let to = &mut out[y * stride..y * stride + width * 2];
        if bytes == 2 {
            to.copy_from_slice(row);
        } else {
            for (word, &sample) in to.as_chunks_mut::<2>().0.iter_mut().zip(row) {
                word.copy_from_slice(&u16::from(sample).to_le_bytes());
            }
        }
    }
    Ok(frame)
}

/// Whether a raw RGGB frame of `width` × `height` samples of `bytes`, at `bits`, came with its
/// green sites missing: read on [`CHECKED`] rows of cells (Q98).
fn broken(data: &[u8], width: usize, height: usize, bytes: usize, bits: u8) -> bool {
    let stride = (height / 2 / CHECKED).max(1);
    let full = f64::from((1u32 << bits.min(16)) - 1);
    let sites = measure::sites(data, width, height, bytes, Mosaic::Rggb, stride);
    measure::broken(sites, full)
}

/// A frame's metadata: its number and times, and the configuration it was made in.
fn stamp(frame: &mut FrameMut, plan: &Plan, seq: u64, at: Timestamp, dropped: u64) {
    let readout = plan.row.mul_f64(ROWS_A_FRAME);
    let end = Timestamp::from_duration(at.as_duration().saturating_sub(readout));
    let start = Timestamp::from_duration(end.as_duration().saturating_sub(plan.config.exposure));
    let meta = frame.meta_mut();
    meta.seq = seq;
    meta.exposure_start = start;
    meta.exposure_end = end;
    meta.times_estimated = true;
    // A frame row's time, from one of its rows to the next: the sensor's rows it bins, each a
    // row's time (P5.06c).
    meta.line_time = Some(plan.row * plan.binning.max(1));
    meta.exposure = plan.config.exposure;
    meta.gain = plan.config.gain;
    meta.mode = plan.config.mode;
    meta.binning = plan.config.binning;
    meta.roi = plan.roi;
    meta.black_level = BLACK;
    meta.dropped_before = dropped;
}

#[cfg(test)]
mod tests;
