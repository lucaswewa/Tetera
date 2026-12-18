//! The watch (P5.03c′, ADR-0046): a thread of each camera's that finds it gone, and opens it
//! again once it is back.
//!
//! - **Gone:** its USB device gone, or at another address, as the SDK says nothing when the
//!   camera goes (P5.03c), or its stream gone silent, looked at every [`LOOK`]. Said at once,
//!   [`CameraEvent::Disconnected`]; then a stream is stopped, and its sink kept, a snap ended,
//!   and the camera closed. Until it is back, it is refused to configure, start or snap.
//! - **Back:** its device there again, the SDK is restarted and the camera opened, its
//!   capabilities read and its settings set as at the open, and configured as it was, every
//!   [`AGAIN`] until it opens; then said, [`CameraEvent::Reconnected`], and streaming again
//!   into the same sink if it was. A stop while it was gone leaves it stopped. Its tries are
//!   counted by the SDK's answers, not by the time, so a session of it replays.
//! - **A device it can't tell:** if the SDK gives none at the open, only a silence tells the
//!   camera gone, and the tries don't wait for it.

use super::{Inner, lock, opened};
use crate::configure;
use crate::sdk::UsbAddress;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};
use tetera_core::{Error, Result};
use tetera_hal::camera::CameraEvent;

/// How often the camera is looked at.
pub const LOOK: Duration = Duration::from_millis(50);
/// How long after a try that failed the camera is opened again.
pub const AGAIN: Duration = Duration::from_secs(2);

/// The watch's thread, until the camera drops: the camera plugged in at `known`, if the SDK
/// can tell.
pub(super) fn run(inner: &Inner, mut known: Option<UsbAddress>) {
    let mut next = Instant::now();
    while !inner.rest(LOOK) {
        let reconnecting = inner.reconnecting.load(Ordering::Acquire);
        inner.let_go(reconnecting);
        if !reconnecting {
            continue;
        }
        if lock(&inner.state).gone.is_none() {
            if let Some(why) = inner.gone(known) {
                inner.disconnect(why);
                next = Instant::now();
            }
            continue;
        }
        if Instant::now() < next {
            continue;
        }
        let device = inner.sdk.device();
        if known.is_some() && device.is_none() {
            continue;
        }
        match inner.reconnect() {
            Ok(()) => known = device,
            Err(e) => {
                next = Instant::now() + AGAIN;
                inner.events.emit(CameraEvent::Error {
                    kind: e.kind(),
                    message: format!(
                        "opening the camera again, which is tried again in {AGAIN:?}: {e}"
                    ),
                });
            }
        }
    }
}

impl Inner {
    /// Whether the camera has gone, and how: its device gone or elsewhere than `known`, if
    /// known, or its stream ended silent.
    fn gone(&self, known: Option<UsbAddress>) -> Option<String> {
        if let Some(known) = known {
            match self.sdk.device() {
                None => return Some("its USB device has gone".into()),
                Some(device) if device != known => {
                    return Some(format!(
                        "its USB device is at another address, bus {} address {}, not bus {} \
                         address {}",
                        device.bus, device.address, known.bus, known.address
                    ));
                }
                Some(_) => {}
            }
        }
        lock(&self.stream)
            .as_ref()
            .filter(|s| !s.is_running() && s.silent())
            .map(|_| "its stream went silent".into())
    }

    /// The sink of a stream that ended by itself let go, unless the camera's going ended it
    /// and it is to start again.
    fn let_go(&self, reconnecting: bool) {
        let mut state = lock(&self.state);
        let ended = lock(&self.stream)
            .as_ref()
            .is_some_and(|s| !s.is_running() && !(reconnecting && s.silent()));
        if ended {
            state.sink = None;
        }
    }

    /// The camera gone, `why`: said, its stream stopped, a snap ended, and the camera closed.
    fn disconnect(&self, why: String) {
        let since = self.clock().now();
        lock(&self.state).gone = Some(since);
        self.events.emit(CameraEvent::Disconnected {
            since,
            message: why,
        });
        // A snap in progress ends, the camera gone, and lets the turn go.
        let _turn = lock(&self.turns);
        let stream = lock(&self.stream).take();
        let again = stream
            .as_ref()
            .is_some_and(|s| s.is_running() || s.silent());
        if let Some(stream) = stream {
            let _ = stream.stop();
        }
        let camera = {
            let mut state = lock(&self.state);
            if !again {
                state.sink = None;
            }
            state.camera.take()
        };
        if let Some(camera) = camera {
            let _ = self.sdk.close(camera);
        }
    }

    /// One try: the SDK restarted, the camera opened, its capabilities read, its settings set
    /// and configured as it was; then said, and streaming again into its sink, if it was.
    fn reconnect(&self) -> Result<()> {
        let _turn = lock(&self.turns);
        let found = self.sdk.restart()?;
        if found <= self.index {
            return Err(Error::not_found(format!(
                "the SDK restarted, and found {found} camera(s)"
            )));
        }
        let o = opened(self.sdk.as_ref(), self.index)?;
        let set = if o.model == self.model {
            let config = lock(&self.state).config.clone();
            configure::apply(self.sdk.as_ref(), o.camera, &config).map(drop)
        } else {
            Err(Error::hardware(format!(
                "another camera is there, the {}, not the {}",
                o.model, self.model
            )))
        };
        if let Err(e) = set {
            let _ = self.sdk.close(o.camera);
            return Err(e);
        }
        let since = self.clock().now();
        let sink = {
            let mut state = lock(&self.state);
            state.camera = Some(o.camera);
            // Its pool kept: the same model, configured as it was, lays its frames out the same.
            state.capabilities = o.capabilities;
            state.settings = o.settings;
            state.gone = None;
            state.sink.clone()
        };
        self.events.emit(CameraEvent::Reconnected { since });
        if let Some(sink) = sink
            && let Err(e) = self.stream_into(sink)
        {
            lock(&self.state).sink = None;
            self.events.emit(CameraEvent::Error {
                kind: e.kind(),
                message: format!("streaming again, the camera back: {e}"),
            });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
