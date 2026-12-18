//! The camera unplugged while it streams, and found again (P5.03c): `cameras --unplug`'s steps,
//! and its tests', on the camera unplugged by `usbipd detach`, or on a session of that.
//!
//! As P5.03c's survey found: the camera unplugged sends nothing, and the SDK says nothing, its
//! wait holding until aborted, its old handle answering as if it were there; so the camera's
//! going is told by its device ([`Sdk::device`]), and it opens again only once the SDK has
//! restarted ([`Sdk::restart`]).

use crate::driver::Tucsen;
use crate::sdk::{Sdk, UsbAddress};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tetera_core::{Error, Result};
use tetera_hal::camera::Camera;
use tetera_hal::contract::camera::channel_sink;

/// How long the camera's device has to go, and then to come back, once it is unplugged.
pub const BACK: Duration = Duration::from_secs(30);
/// How many times the SDK is restarted, and the camera opened, before it is given up on.
pub const TRIES: u32 = 40;
/// The time between tries.
pub const AGAIN: Duration = Duration::from_millis(250);
/// How often the device is looked at.
pub const LOOK: Duration = Duration::from_millis(5);
/// How long a frame may take to come.
pub const FRAME: Duration = Duration::from_secs(10);

/// How long [`run`] waits, and how often it tries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Patience {
    /// For the camera's device to go, and then to come back.
    pub back: Duration,
    /// Restarts of the SDK, and opens, before the camera is given up on.
    pub tries: u32,
    /// Between tries.
    pub again: Duration,
}

impl Default for Patience {
    /// [`BACK`], [`TRIES`] and [`AGAIN`].
    fn default() -> Self {
        Patience {
            back: BACK,
            tries: TRIES,
            again: AGAIN,
        }
    }
}

/// What the camera did, unplugged and found again.
#[derive(Debug, Clone, PartialEq)]
pub struct Unplugged {
    /// Where it was plugged in.
    pub before: UsbAddress,
    /// Where it came back.
    pub after: UsbAddress,
    /// Frames that came once it was unplugged: none, as it sends none.
    pub late: usize,
    /// From its last frame, when its device went.
    pub gone: Duration,
    /// From its last frame, when its device came back.
    pub back: Duration,
    /// How long its stream took to stop, its wait held.
    pub stopped: Duration,
    /// How long it took to close.
    pub closed: Duration,
    /// How many restarts of the SDK it took to open it again.
    pub tries: u32,
    /// From its device's coming back, when it was open again.
    pub reopened: Duration,
    /// From its stream's start again, when its first frame came.
    pub first: Duration,
}

/// `camera`, opened through `sdk` and configured, streams `frames` frames; `unplug` unplugs it;
/// its device is watched until it goes and comes back; its stream is stopped and it is closed;
/// the SDK is restarted and the camera opened, every [`AGAIN`] until it opens; configured as it
/// was, it streams `frames` more. The camera open again, and what it did. Its tries are counted
/// by the SDK's answers, not by the time, so a session of it replays as it was recorded.
pub fn run(
    sdk: &Arc<dyn Sdk>,
    camera: Tucsen,
    frames: u32,
    unplug: impl FnOnce() -> Result<()>,
) -> Result<(Tucsen, Unplugged)> {
    run_with(sdk, camera, frames, Patience::default(), unplug)
}

/// As [`run`], waiting and trying as `patience` says.
pub fn run_with(
    sdk: &Arc<dyn Sdk>,
    camera: Tucsen,
    frames: u32,
    patience: Patience,
    unplug: impl FnOnce() -> Result<()>,
) -> Result<(Tucsen, Unplugged)> {
    // Its watchdog's silence past the camera's return, so only the stop ends its stream, and a
    // session of it makes the same calls however long it took.
    let camera = camera.with_silence(patience.back * 2);
    let config = camera.config();
    let before = sdk
        .device()
        .ok_or_else(|| Error::not_found("the camera isn't plugged in: it can't be unplugged"))?;
    let (sink, came) = channel_sink();
    camera.start(sink)?;
    for _ in 0..frames {
        came.recv_timeout(FRAME)
            .map_err(|_| Error::timeout(format!("no frame came in {FRAME:?}")))?;
    }
    while came.try_recv().is_ok() {}
    let last = Instant::now();
    unplug()?;
    let watch = |want: &dyn Fn(Option<UsbAddress>) -> bool, what: &str| {
        loop {
            let seen = sdk.device();
            if want(seen) {
                return Ok((last.elapsed(), seen));
            }
            if last.elapsed() > patience.back {
                return Err(Error::timeout(format!(
                    "the camera's device {what} in {:?}",
                    patience.back
                )));
            }
            std::thread::sleep(LOOK);
        }
    };
    let (gone, _) = watch(&|d| d.is_none(), "didn't go")?;
    let (back, after) = watch(&|d| d.is_some(), "didn't come back")?;
    let came_back = Instant::now();
    let after = after.unwrap_or(before);
    let late = came.try_iter().count();
    let t = Instant::now();
    Camera::stop(&camera)?;
    let stopped = t.elapsed();
    let t = Instant::now();
    drop(camera);
    let closed = t.elapsed();
    let mut tries = 0;
    let camera = loop {
        tries += 1;
        let opened = sdk.restart().and_then(|found| match found {
            0 => Err(Error::not_found("the SDK found no camera")),
            _ => Tucsen::open(sdk.clone(), 0),
        });
        match opened {
            Ok(camera) => break camera,
            Err(e) if tries >= patience.tries => {
                return Err(e.context(format!("the camera didn't open again in {tries} tries")));
            }
            Err(_) => std::thread::sleep(patience.again),
        }
    };
    let reopened = came_back.elapsed();
    camera.configure(&config)?;
    let (sink, came) = channel_sink();
    let t = Instant::now();
    camera.start(sink)?;
    let mut first = None;
    for _ in 0..frames {
        came.recv_timeout(FRAME)
            .map_err(|_| Error::timeout(format!("no frame came in {FRAME:?}, opened again")))?;
        first.get_or_insert(t.elapsed());
    }
    Camera::stop(&camera)?;
    Ok((
        camera,
        Unplugged {
            before,
            after,
            late,
            gone,
            back,
            stopped,
            closed,
            tries,
            reopened,
            first: first.unwrap_or_default(),
        },
    ))
}

#[cfg(test)]
mod tests;
