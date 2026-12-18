use super::*;
use crate::driver::Tucsen;
use crate::sdk::{capability as c, property as p};
use crate::settings::Knob;
use crate::testing::Made;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use tetera_core::{ErrorKind, Frame, Rect};
use tetera_hal::camera::{Camera, CameraConfig};
use tetera_hal::contract::camera::channel_sink;

/// How long a test waits for what it waits for: a try that failed, and the next, among it.
const WAIT: Duration = Duration::from_secs(10);

/// Mode 1 at 16 bits, 1 ms, a gain of 0, a region of 70 × 48: not as [`Made::plug`] leaves it.
fn config(camera: &Tucsen) -> CameraConfig {
    CameraConfig {
        mode: 1,
        bit_depth: 16,
        roi: Some(Rect::new(0, 0, 70, 48)),
        exposure: Duration::from_millis(1),
        gain: 0.0,
        ..camera.config()
    }
}

/// The made-up camera, open, configured as [`config`] says, and its events.
fn opened() -> (Arc<Made>, Tucsen, Receiver<CameraEvent>) {
    let made = Arc::new(Made::left());
    let camera = Tucsen::open(made.clone(), 0).unwrap().with_pool(4);
    camera.configure(&config(&camera)).unwrap();
    let events = camera.subscribe();
    (made, camera, events)
}

/// The camera's settings and configuration, as the made-up camera has them.
fn set(made: &Made) -> Vec<Option<f64>> {
    let mut knobs: Vec<_> = [c::RESOLUTION, c::BIT_DEPTH, c::FLIP_HORIZONTAL]
        .into_iter()
        .map(Knob::Capability)
        .chain(
            [p::GAMMA, p::SHARPNESS, p::GAIN, p::EXPOSURE_MS]
                .into_iter()
                .map(|id| Knob::Property(id, 0)),
        )
        .map(|knob| made.value(knob))
        .collect();
    let roi = made.roi_now();
    knobs.extend([roi.enabled, roi.width, roi.height].map(|v| Some(f64::from(v))));
    knobs
}

/// The events said until `last` is, which must come within [`WAIT`].
fn until(events: &Receiver<CameraEvent>, last: fn(&CameraEvent) -> bool) -> Vec<CameraEvent> {
    let mut seen = Vec::new();
    loop {
        match events.recv_timeout(WAIT) {
            Ok(event) => {
                let done = last(&event);
                seen.push(event);
                if done {
                    return seen;
                }
            }
            Err(_) => panic!("never said; said {seen:?}"),
        }
    }
}

fn disconnected(event: &CameraEvent) -> bool {
    matches!(event, CameraEvent::Disconnected { .. })
}

fn reconnected(event: &CameraEvent) -> bool {
    matches!(event, CameraEvent::Reconnected { .. })
}

fn started(event: &CameraEvent) -> bool {
    *event == CameraEvent::Started
}

fn error(event: &CameraEvent) -> bool {
    matches!(event, CameraEvent::Error { .. })
}

/// What it says gone, its message.
fn why(seen: &[CameraEvent]) -> &str {
    match seen.iter().find(|e| disconnected(e)) {
        Some(CameraEvent::Disconnected { message, .. }) => message,
        _ => panic!("not said gone: {seen:?}"),
    }
}

/// The next frame `frames` gives, within [`WAIT`].
fn next(frames: &Receiver<Frame>) -> Frame {
    frames.recv_timeout(WAIT).unwrap()
}

/// Waits until `frames` gives no more: its sink let go.
fn let_go(frames: &Receiver<Frame>) {
    loop {
        match frames.recv_timeout(WAIT) {
            Ok(_) => {}
            Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => panic!("its sink kept"),
        }
    }
}

/// Waits until `done`, for up to [`WAIT`].
fn wait_for(what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < WAIT, "never {what}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Refused as disconnected.
fn refused<T: std::fmt::Debug>(done: tetera_core::Result<T>) {
    let e = done.unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Hardware, "{e}");
    assert!(e.message().contains("disconnected"), "{e}");
}

#[test]
fn unplugged_while_streaming_it_is_said_gone_and_streams_again_into_the_same_sink_as_it_was_set() {
    let (made, camera, events) = opened();
    let before = set(&made);
    let (sink, frames) = channel_sink();
    camera.start(sink).unwrap();
    let first = next(&frames).meta().seq;
    made.unplug();
    let seen = until(&events, disconnected);
    assert_eq!(why(&seen), "its USB device has gone");
    wait_for("its stream stopped", || !camera.is_streaming());
    assert!(camera.disconnected().is_some());
    refused(camera.configure(&config(&camera)));
    let (other, _) = channel_sink();
    refused(camera.start(other));
    refused(camera.snap(WAIT));
    made.plug();
    let seen = until(&events, started);
    let at = |is: fn(&CameraEvent) -> bool| seen.iter().position(is);
    assert!(
        at(|e| *e == CameraEvent::Stopped) < at(reconnected) && at(reconnected) < at(started),
        "stopped, back, and streaming again: {seen:?}"
    );
    assert!(camera.disconnected().is_none());
    // The same sink, its frames numbered on.
    let again = next(&frames).meta().seq;
    assert!(again > first, "{again} after {first}");
    assert_eq!(
        set(&made),
        before,
        "plugged in as another program left it, set as it was"
    );
    assert_eq!(made.restarts(), 1);
    camera.stop().unwrap();
}

#[test]
fn unplugged_idle_it_is_said_gone_and_opened_again_not_streaming() {
    let (made, camera, events) = opened();
    let before = set(&made);
    made.unplug();
    until(&events, disconnected);
    made.plug();
    let seen = until(&events, reconnected);
    assert!(!seen.contains(&CameraEvent::Stopped), "{seen:?}");
    assert!(!camera.is_streaming());
    assert_eq!(set(&made), before);
    camera.snap(WAIT).unwrap();
    assert!(
        !events.try_iter().any(|e| started(&e)),
        "a snap's stream isn't said"
    );
}

#[test]
fn unplugged_while_snapping_the_snap_ends_refused_and_snaps_once_it_is_back() {
    let (made, camera, events) = opened();
    let camera = Arc::new(camera);
    made.hold();
    let snap = {
        let camera = camera.clone();
        std::thread::spawn(move || camera.snap(Duration::from_secs(60)))
    };
    wait_for("the snap waited", || made.waiting());
    let start = Instant::now();
    made.unplug();
    refused(snap.join().unwrap());
    assert!(start.elapsed() < WAIT, "ended, not timed out");
    until(&events, disconnected);
    made.release();
    made.plug();
    until(&events, reconnected);
    camera.snap(WAIT).unwrap();
}

#[test]
fn a_stop_while_disconnected_leaves_it_stopped_and_lets_its_sink_go() {
    let (made, camera, events) = opened();
    let (sink, frames) = channel_sink();
    camera.start(sink).unwrap();
    next(&frames);
    made.unplug();
    until(&events, disconnected);
    camera.stop().unwrap();
    made.plug();
    until(&events, reconnected);
    assert!(!camera.is_streaming());
    let_go(&frames);
}

#[test]
fn plugged_back_in_at_once_its_device_elsewhere_it_is_found_gone_and_opened_again() {
    let (made, camera, events) = opened();
    let (sink, frames) = channel_sink();
    camera.start(sink).unwrap();
    next(&frames);
    // Its device elsewhere, never gone: its frames stopped, and not yet silent.
    made.unplug();
    made.plug();
    let seen = until(&events, disconnected);
    assert_eq!(
        why(&seen),
        "its USB device is at another address, bus 2 address 4, not bus 2 address 3"
    );
    until(&events, started);
    next(&frames);
    camera.stop().unwrap();
}

#[test]
fn a_stream_gone_silent_is_said_gone_and_the_camera_opened_again() {
    let (made, camera, events) = opened();
    let camera = camera.with_silence(Duration::from_millis(200));
    let (sink, frames) = channel_sink();
    camera.start(sink).unwrap();
    next(&frames);
    made.hold();
    // The stream's own error, then its watch's.
    until(&events, error);
    made.release();
    let seen = until(&events, disconnected);
    assert_eq!(why(&seen), "its stream went silent");
    until(&events, started);
    next(&frames);
    assert_eq!(made.restarts(), 1);
    camera.stop().unwrap();
}

#[test]
fn a_stream_ended_by_another_fault_lets_its_sink_go_and_isnt_taken_for_the_camera_gone() {
    let (made, camera, events) = opened();
    let (sink, frames) = channel_sink();
    camera.start(sink).unwrap();
    next(&frames);
    made.fail("wait");
    let_go(&frames);
    assert!(!events.try_iter().any(|e| disconnected(&e)));
    assert!(camera.disconnected().is_none());
    assert_eq!(made.restarts(), 0);
}

#[test]
fn a_restart_refused_is_said_and_tried_again_until_it_opens() {
    let (made, camera, events) = opened();
    made.refuse_restarts(1);
    made.unplug();
    until(&events, disconnected);
    made.plug();
    let seen = until(&events, error);
    let refused = Instant::now();
    let seen = [seen, until(&events, reconnected)].concat();
    assert!(
        refused.elapsed() >= AGAIN / 2,
        "tried again {AGAIN:?} later, not at once: {:?}",
        refused.elapsed()
    );
    let tried = seen.iter().find_map(|e| match e {
        CameraEvent::Error { kind, message } => Some((*kind, message.clone())),
        _ => None,
    });
    let (kind, message) = tried.expect("the refused try said");
    assert_eq!(kind, ErrorKind::Hardware);
    assert!(
        message.starts_with("opening the camera again, which is tried again in 2s:"),
        "{message}"
    );
    assert_eq!(made.restarts(), 1, "the one refused not made");
    camera.snap(WAIT).unwrap();
}

#[test]
fn another_camera_in_its_place_isnt_taken_for_it() {
    let (made, camera, events) = opened();
    made.unplug();
    until(&events, disconnected);
    made.plug_another();
    let seen = until(&events, error);
    match seen.last() {
        Some(CameraEvent::Error { message, .. }) => assert!(
            message.ends_with(
                "another camera is there, the a Tucsen camera, 5453:ec0c, not the Tucsen \
                 MIChrome 20"
            ),
            "{message}"
        ),
        _ => unreachable!(),
    }
    assert!(camera.disconnected().is_some());
    assert_eq!(made.closes(), 2, "the old camera, and the other");
}

#[test]
fn reconnecting_off_its_watch_lets_a_silent_streams_sink_go_and_says_nothing_gone() {
    let (made, camera, events) = opened();
    let camera = camera
        .with_silence(Duration::from_millis(50))
        .with_reconnecting(false);
    let (sink, frames) = channel_sink();
    camera.start(sink).unwrap();
    next(&frames);
    made.unplug();
    let_go(&frames);
    assert!(!events.try_iter().any(|e| disconnected(&e)));
    assert!(camera.disconnected().is_none());
    assert_eq!(made.restarts(), 0);
}

#[test]
fn dropped_while_disconnected_its_watch_ends() {
    let (made, camera, events) = opened();
    made.unplug();
    until(&events, disconnected);
    drop(camera);
    assert_eq!(made.closes(), 1, "closed once, when found gone");
}
