//! Waits that hear a cancel (P2.06a′): for the stage to be still, and for a frame.

use std::time::{Duration, Instant};
use tetera_acquire::FrameBus;
use tetera_core::{Error, ErrorKind, Frame, Result, Timestamp};
use tetera_hal::stage::{Stage, StageReading};

/// How long a wait goes on before it looks for a cancel.
pub(crate) const SLICE: Duration = Duration::from_millis(50);

/// What a wait looks at: an error from it ends the wait.
pub(crate) type Check<'a> = &'a dyn Fn() -> Result<()>;

/// Waits until `stage` is still, for up to `most`. An error from `check`, or a move that takes
/// too long, stops the stage.
pub(crate) fn still(stage: &dyn Stage, most: Duration, check: Check<'_>) -> Result<StageReading> {
    let until = Instant::now() + most;
    loop {
        let waited = stage.wait(SLICE);
        let gone_on = matches!(&waited, Err(e) if e.kind() == ErrorKind::Timeout);
        if let Err(ended) = check() {
            stage.stop()?;
            return Err(ended);
        }
        if gone_on && Instant::now() < until {
            continue;
        }
        if gone_on {
            stage.stop()?;
        }
        return waited;
    }
}

/// The first frame exposed at `from` or later, waiting up to `most`. An error from `check` ends
/// the wait.
pub(crate) fn frame(
    bus: &FrameBus,
    from: Timestamp,
    most: Duration,
    check: Check<'_>,
) -> Result<Frame> {
    let until = Instant::now() + most;
    let mailbox = bus.latest();
    loop {
        check()?;
        match mailbox.recv(SLICE) {
            Some(frame) if frame.meta().exposure_start >= from => return Ok(frame),
            _ if Instant::now() >= until => {
                return Err(Error::timeout(format!(
                    "the camera gave no frame within {most:?}"
                )));
            }
            _ => {}
        }
    }
}
