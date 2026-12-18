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

use crate::capabilities::ROWS_A_FRAME;
use crate::sdk::{Format, FrameInfo, Handle, Sdk};
use std::panic::AssertUnwindSafe;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;
use tetera_core::{
    Clock, Error, ErrorKind, FrameLayout, FrameMut, FramePool, Rect, Result, Timestamp,
};
use tetera_hal::Events;
use tetera_hal::camera::{CameraConfig, CameraEvent, FrameSink};

/// The timeout each wait is given, which the kit doesn't keep.
pub const WAIT_MS: i32 = 1_000;
/// How often a stream being stopped is aborted again, until its thread ends.
const ABORT_AGAIN: Duration = Duration::from_millis(10);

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
    /// A row's time, as the open read it in the configuration's mode and depth.
    pub row: Duration,
    /// The region of the sensor read out.
    pub roi: Rect,
    /// Whether it says it started and stopped: a snap's stream doesn't.
    pub said: bool,
}

/// A stream running, until it is stopped or ends.
pub struct Stream {
    stop: Arc<AtomicBool>,
    thread: JoinHandle<Result<()>>,
    feed: Feed,
}

impl Stream {
    /// Starts the camera's capture, refused as the SDK refuses it, then the thread that waits
    /// for its frames and delivers them to `sink`.
    pub fn start(feed: &Feed, plan: Plan, sink: Arc<dyn FrameSink>) -> Result<Stream> {
        feed.sdk.start(feed.camera, Format::Raw)?;
        let stop = Arc::new(AtomicBool::new(false));
        let (mine, flag) = (feed.clone(), stop.clone());
        let said = plan.said;
        let spawned = std::thread::Builder::new()
            .name("tucsen stream".into())
            .spawn(move || run(&mine, &plan, &*sink, &flag));
        let thread = match spawned {
            Ok(thread) => thread,
            Err(e) => {
                let _ = feed.sdk.stop(feed.camera);
                return Err(Error::internal(format!(
                    "couldn't start the camera's stream: {e}"
                )));
            }
        };
        if said {
            feed.events.emit(CameraEvent::Started);
        }
        Ok(Stream {
            stop,
            thread,
            feed: feed.clone(),
        })
    }

    /// Whether its thread runs: a stream that met a fault has ended by itself.
    pub fn is_running(&self) -> bool {
        !self.thread.is_finished()
    }

    /// Stops it: the wait in progress aborted, until the thread ends, which stops the capture.
    /// Returns how the stream ended: a fault it met, said already as an event, or a panic.
    pub fn stop(self) -> Result<()> {
        self.stop.store(true, Ordering::Release);
        while !self.thread.is_finished() {
            self.feed.sdk.abort(self.feed.camera);
            std::thread::sleep(ABORT_AGAIN);
        }
        self.thread
            .join()
            .map_err(|_| Error::internal("the camera's stream panicked"))?
    }
}

/// Why a frame the camera made reaches no sink.
enum Lost {
    /// No frame of the pool was free: the sink keeps them.
    NoBuffer,
    /// It isn't the frame configured.
    Wrong(Error),
}

/// The stream's thread: its frames until it is stopped or meets a fault, a panic in the sink
/// among them; then the capture stopped. A fault is said, and returned.
fn run(feed: &Feed, plan: &Plan, sink: &dyn FrameSink, stop: &AtomicBool) -> Result<()> {
    let ended = std::panic::catch_unwind(AssertUnwindSafe(|| frames(feed, plan, sink, stop)))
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

/// Each frame waited for, laid out and delivered, until the stream is stopped or meets a fault.
fn frames(feed: &Feed, plan: &Plan, sink: &dyn FrameSink, stop: &AtomicBool) -> Result<()> {
    let mut dropped = 0;
    loop {
        if stop.load(Ordering::Acquire) {
            return Ok(());
        }
        let mut made = None;
        let waited = feed.sdk.wait(feed.camera, WAIT_MS, &mut |info, data| {
            let at = feed.clock.now();
            made = Some(lay_out(plan, info, data).map(|frame| (frame, at)));
        });
        // Aborted by the stop, or a frame made for no one.
        if stop.load(Ordering::Acquire) {
            return Ok(());
        }
        match waited {
            Ok(()) => {}
            Err(e) if e.kind() == ErrorKind::Timeout => continue,
            Err(e) => return Err(e.context("waiting for the camera's next frame")),
        }
        let Some(made) = made else {
            return Err(Error::hardware(
                "the SDK's wait returned, and lent no frame",
            ));
        };
        let seq = feed.seq.fetch_add(1, Ordering::SeqCst);
        match made {
            Ok((mut frame, at)) => {
                stamp(&mut frame, plan, seq, at, std::mem::take(&mut dropped));
                sink.deliver(frame.freeze());
            }
            Err(lost) => {
                if let Lost::Wrong(e) = lost {
                    feed.events.emit(CameraEvent::Error {
                        kind: e.kind(),
                        message: e.message().to_string(),
                    });
                }
                dropped += 1;
                feed.events.emit(CameraEvent::Dropped { count: 1 });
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

/// A frame's metadata: its number and times, and the configuration it was made in.
fn stamp(frame: &mut FrameMut, plan: &Plan, seq: u64, at: Timestamp, dropped: u64) {
    let readout = plan.row.mul_f64(ROWS_A_FRAME);
    let end = Timestamp::from_duration(at.as_duration().saturating_sub(readout));
    let start = Timestamp::from_duration(end.as_duration().saturating_sub(plan.config.exposure));
    let meta = frame.meta_mut();
    meta.seq = seq;
    meta.exposure_start = start;
    meta.exposure_end = end;
    meta.line_time = Some(plan.row);
    meta.exposure = plan.config.exposure;
    meta.gain = plan.config.gain;
    meta.mode = plan.config.mode;
    meta.binning = plan.config.binning;
    meta.roi = plan.roi;
    meta.dropped_before = dropped;
}

#[cfg(test)]
mod tests;
