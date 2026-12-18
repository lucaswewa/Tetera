use crate::capabilities::ROWS_A_FRAME;
use crate::driver::Tucsen;
use crate::session::{Recorder, Replay};
use crate::testing::{Made, Wrong};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tetera_core::{ErrorKind, Frame, Rect};
use tetera_hal::camera::{Camera, CameraConfig, CameraEvent, FrameSink};
use tetera_hal::contract::camera::{self as contract, channel_sink};

/// How long a test waits for what it waits for.
const WAIT: Duration = Duration::from_secs(5);

/// Waits until `done`, for up to [`WAIT`]: what never comes fails the test, rather than hanging
/// it.
fn wait_for(what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(start.elapsed() < WAIT, "never {what}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Mode 2 at `bits`, 1 ms, a gain of 0, and a region of 70 × 48 at the top left: its rows
/// padded, as 140 bytes aren't a multiple of the HAL's alignment.
fn small(camera: &Tucsen, bits: u8) -> CameraConfig {
    CameraConfig {
        mode: 2,
        bit_depth: bits,
        roi: Some(Rect::new(0, 0, 70, 48)),
        exposure: Duration::from_millis(1),
        gain: 0.0,
        ..camera.config()
    }
}

/// A made-up camera, opened with a pool of 4 on the camera's clock, and set [`small`] at 8
/// bits.
fn opened() -> (Arc<Made>, Tucsen) {
    let made = Arc::new(Made::michrome());
    let camera = Tucsen::open(made.clone(), 0)
        .unwrap()
        .with_clock(made.frames.clock.clone())
        .with_pool(4);
    camera.configure(&small(&camera, 8)).unwrap();
    (made, camera)
}

/// A sample of a frame, at (`x`, `y`).
fn sample(frame: &Frame, x: usize, y: usize) -> u16 {
    let at = y * frame.layout().stride + 2 * x;
    u16::from_le_bytes([frame.data()[at], frame.data()[at + 1]])
}

/// Every event said so far.
fn said(events: &Receiver<CameraEvent>) -> Vec<CameraEvent> {
    events.try_iter().collect()
}

/// `body` run on a thread of its own, waited for until it returns: one that would hold for
/// ever, as on a wait not aborted, fails the test rather than hanging it.
fn bounded(what: &str, body: impl FnOnce() + Send + 'static) {
    let done = Arc::new(AtomicBool::new(false));
    let flag = done.clone();
    let thread = std::thread::spawn(move || {
        body();
        flag.store(true, Ordering::SeqCst);
    });
    let start = Instant::now();
    while !done.load(Ordering::SeqCst) && !thread.is_finished() {
        assert!(start.elapsed() < WAIT, "never {what}");
        std::thread::sleep(Duration::from_millis(1));
    }
    if let Err(panic) = thread.join() {
        std::panic::resume_unwind(panic);
    }
}

/// `camera` stopped on a thread of its own, waited for until it returns.
fn stop_and_wait(camera: &Arc<Tucsen>) {
    let camera = camera.clone();
    bounded("the stop returned", move || Camera::stop(&*camera).unwrap());
}

#[test]
fn the_contract_holds_on_the_made_up_camera() {
    contract::all(&|| Box::new(opened().1));
}

#[test]
fn frames_are_laid_out_as_the_hal_says_at_8_and_16_bits() {
    let (_, camera) = opened();
    for (bits, dark, bright) in [(8, 63, 191), (16, 16_383, 49_151)] {
        let config = small(&camera, bits);
        camera.configure(&config).unwrap();
        let frame = camera.snap(WAIT).unwrap();
        assert_eq!(
            *frame.layout(),
            camera.capabilities().hal.layout(&config).unwrap()
        );
        assert!(frame.layout().stride > 140, "{:?}", frame.layout());
        // The made-up camera's checkerboard, of squares 8 wide, its first dark or bright as
        // the frame was lent odd or even.
        let first = sample(&frame, 0, 0);
        assert!([dark, bright].contains(&first), "{bits} bits: {first}");
        let other = if first == dark { bright } else { dark };
        for (x, y) in [(0, 7), (7, 0), (8, 0), (69, 0), (0, 8), (8, 8), (69, 47)] {
            let want = if (x / 8 + y / 8) % 2 == 0 {
                first
            } else {
                other
            };
            assert_eq!(sample(&frame, x, y), want, "{bits} bits, at ({x}, {y})");
        }
    }
}

#[test]
fn frames_are_numbered_and_timed_on_the_cameras_clock() {
    let (made, camera) = opened();
    made.frames.clock.advance(Duration::from_secs(10));
    let config = camera.config();
    let row =
        crate::capabilities::row(&camera.capabilities().ranges(2, 8).unwrap().exposure_ms).unwrap();
    let readout = row.mul_f64(ROWS_A_FRAME);
    let (sink, frames) = channel_sink();
    camera.start(sink).unwrap();
    let got: Vec<Frame> = (0..3).map(|_| frames.recv_timeout(WAIT).unwrap()).collect();
    Camera::stop(&camera).unwrap();
    let first = got[0].meta().seq;
    for (k, frame) in got.iter().enumerate() {
        let meta = frame.meta();
        assert_eq!(meta.seq, first + k as u64, "numbered in order");
        // Lent a frame's time apart on the clock, the readout's, as the exposure is shorter:
        // each ended a readout before it came.
        let came = Duration::from_secs(10) + made.frame_time() * (k as u32 + 1);
        let end = meta.exposure_end.as_duration();
        assert!(
            end.abs_diff(came - readout) < Duration::from_micros(1),
            "frame {k} ended at {end:?}, came at {came:?}"
        );
        assert_eq!(
            meta.exposure_end.saturating_since(meta.exposure_start),
            config.exposure
        );
        assert_eq!(meta.line_time, Some(row));
        assert_eq!(
            (meta.exposure, meta.gain, meta.mode, meta.binning, meta.roi),
            (
                config.exposure,
                config.gain,
                config.mode,
                config.binning,
                config.roi.unwrap()
            )
        );
        assert_eq!(meta.dropped_before, 0);
    }
}

#[test]
fn the_whole_frame_is_the_region_read_out_without_an_roi() {
    let (_, camera) = opened();
    camera
        .configure(&CameraConfig {
            roi: None,
            ..camera.config()
        })
        .unwrap();
    let frame = camera.snap(WAIT).unwrap();
    assert_eq!(frame.meta().roi, Rect::new(0, 0, 1824, 1216));
}

#[test]
fn a_stop_ends_a_stream_whose_wait_holds() {
    let (made, camera) = opened();
    let camera = Arc::new(camera);
    let events = camera.subscribe();
    let (sink, frames) = channel_sink();
    camera.start(sink).unwrap();
    frames.recv_timeout(WAIT).unwrap();
    // As through an exposure that doesn't end, or a camera that has stalled: the SDK's wait
    // holds, whatever its timeout.
    made.hold();
    wait_for("a wait held", || made.waiting());
    stop_and_wait(&camera);
    assert!(!camera.is_streaming());
    assert!(!made.capturing(), "the capture stopped");
    assert_eq!(said(&events).last(), Some(&CameraEvent::Stopped));
    // And it streams again.
    made.release();
    let (sink, frames) = channel_sink();
    camera.start(sink).unwrap();
    frames.recv_timeout(WAIT).unwrap();
    Camera::stop(&*camera).unwrap();
}

#[test]
fn once_stop_returns_no_frame_reaches_the_sink() {
    let (_, camera) = opened();
    let camera = Arc::new(camera);
    // A sink that holds its second frame until it is let go.
    let delivered = Arc::new(AtomicUsize::new(0));
    let holding = Arc::new(AtomicBool::new(false));
    let gate = Arc::new(Mutex::new(()));
    let held = gate.lock().unwrap();
    let sink: Arc<dyn FrameSink> = {
        let (delivered, holding, gate) = (delivered.clone(), holding.clone(), gate.clone());
        Arc::new(move |_: Frame| {
            if delivered.fetch_add(1, Ordering::SeqCst) == 1 {
                holding.store(true, Ordering::SeqCst);
                drop(gate.lock().unwrap());
            }
        })
    };
    camera.start(sink).unwrap();
    wait_for("the sink held a frame", || holding.load(Ordering::SeqCst));
    let stopped = Arc::new(AtomicBool::new(false));
    let (c, s) = (camera.clone(), stopped.clone());
    let stopping = std::thread::spawn(move || {
        Camera::stop(&*c).unwrap();
        s.store(true, Ordering::SeqCst);
    });
    // A delivery in progress: stop waits for it.
    std::thread::sleep(Duration::from_millis(200));
    assert!(
        !stopped.load(Ordering::SeqCst),
        "stop returned while a frame was being delivered"
    );
    drop(held);
    wait_for("the stop returned", || stopped.load(Ordering::SeqCst));
    stopping.join().unwrap();
    let after = delivered.load(Ordering::SeqCst);
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(
        delivered.load(Ordering::SeqCst),
        after,
        "a frame after stop"
    );
    assert_eq!(after, 2, "none after the one held");
}

/// A sink that, from the first frame it is given, stays in it until its gate opens; then reads
/// the camera's configuration. Says when it has entered, and whether it is in.
struct Gated {
    camera: std::sync::Weak<Tucsen>,
    entered: Mutex<std::sync::mpsc::Sender<()>>,
    gate: Mutex<Receiver<()>>,
    inside: AtomicBool,
    read: AtomicUsize,
}

impl Gated {
    fn new(camera: &Arc<Tucsen>) -> (Arc<Gated>, Receiver<()>, std::sync::mpsc::Sender<()>) {
        let (entered, entering) = std::sync::mpsc::channel();
        let (open, gate) = std::sync::mpsc::channel();
        let gated = Arc::new(Gated {
            camera: Arc::downgrade(camera),
            entered: Mutex::new(entered),
            gate: Mutex::new(gate),
            inside: AtomicBool::new(false),
            read: AtomicUsize::new(0),
        });
        (gated, entering, open)
    }
}

impl FrameSink for Gated {
    fn deliver(&self, _: Frame) {
        self.inside.store(true, Ordering::SeqCst);
        let _ = self.entered.lock().unwrap().send(());
        let _ = self.gate.lock().unwrap().recv();
        if let Some(camera) = self.camera.upgrade() {
            assert_eq!(camera.config().bit_depth, 8);
            camera.is_streaming();
            self.read.fetch_add(1, Ordering::SeqCst);
        }
        self.inside.store(false, Ordering::SeqCst);
    }
}

#[test]
fn a_sink_may_read_the_configuration_while_the_camera_stops() {
    let (made, camera) = opened();
    let camera = Arc::new(camera);
    let (gated, entering, open) = Gated::new(&camera);
    camera.start(gated.clone()).unwrap();
    entering.recv_timeout(WAIT).unwrap();
    let stopping = {
        let camera = camera.clone();
        std::thread::spawn(move || {
            bounded("the stop returned", move || Camera::stop(&*camera).unwrap())
        })
    };
    // The stop is in, aborting, when the sink reads the configuration.
    wait_for("the stop aborting", || made.aborts() > 0);
    drop(open);
    stopping.join().unwrap();
    assert!(gated.read.load(Ordering::SeqCst) >= 1);
    assert!(!camera.is_streaming());
}

#[test]
fn a_second_stop_returns_once_the_first_has_ended_the_stream() {
    let (made, camera) = opened();
    let camera = Arc::new(camera);
    let (gated, entering, open) = Gated::new(&camera);
    camera.start(gated.clone()).unwrap();
    entering.recv_timeout(WAIT).unwrap();
    let stop = |camera: &Arc<Tucsen>| {
        let camera = camera.clone();
        std::thread::spawn(move || Camera::stop(&*camera).unwrap())
    };
    let first = stop(&camera);
    wait_for("the first stop aborting", || made.aborts() > 0);
    let second = stop(&camera);
    // A frame is in the sink, so the second may not return yet.
    std::thread::sleep(Duration::from_millis(100));
    assert!(
        !second.is_finished(),
        "the second stop returned while a frame was in the sink"
    );
    drop(open);
    wait_for("the second stop returned", || second.is_finished());
    second.join().unwrap();
    assert!(!gated.inside.load(Ordering::SeqCst), "no frame in the sink");
    wait_for("the first stop returned", || first.is_finished());
    first.join().unwrap();
}

#[test]
fn a_sink_that_keeps_its_frames_makes_the_camera_drop_and_say_so() {
    let (_, camera) = opened();
    let events = camera.subscribe();
    let kept: Arc<Mutex<Vec<Frame>>> = Arc::default();
    let sink: Arc<dyn FrameSink> = {
        let kept = kept.clone();
        Arc::new(move |frame: Frame| kept.lock().unwrap().push(frame))
    };
    camera.start(sink).unwrap();
    let mut drops = 0;
    let mut count = |events: &Receiver<CameraEvent>| {
        for event in events.try_iter() {
            if let CameraEvent::Dropped { count } = event {
                drops += count;
            }
        }
        drops
    };
    wait_for("three frames dropped", || count(&events) >= 3);
    // The pool's four, kept; then, let go, frames come again, saying how many were dropped.
    let last = {
        let mut kept = kept.lock().unwrap();
        assert_eq!(kept.len(), 4, "the pool's frames");
        let last = kept.last().unwrap().meta().seq;
        kept.clear();
        last
    };
    wait_for("a frame again", || !kept.lock().unwrap().is_empty());
    let before = count(&events);
    Camera::stop(&camera).unwrap();
    let next = kept.lock().unwrap()[0].meta().clone();
    assert_eq!(next.dropped_before, next.seq - last - 1);
    // Each drop said as it happened, before the frame after it.
    assert!(next.dropped_before <= before, "{next:?}, {before} said");
    assert!(next.dropped_before >= 3, "{next:?}");
}

#[test]
fn a_capture_that_wont_start_is_refused_and_nothing_runs() {
    let (made, camera) = opened();
    let events = camera.subscribe();
    made.fail("start");
    let (sink, _frames) = channel_sink();
    let e = camera.start(sink).unwrap_err();
    assert_eq!(
        (e.kind(), e.message()),
        (
            ErrorKind::Hardware,
            "the made-up camera's capture won't start"
        )
    );
    assert!(!camera.is_streaming());
    assert_eq!(said(&events), []);
    assert_eq!(camera.snap(WAIT).unwrap_err().kind(), ErrorKind::Hardware);
}

#[test]
fn a_wait_that_fails_ends_the_stream_and_says_so() {
    let (made, camera) = opened();
    let events = camera.subscribe();
    let (sink, frames) = channel_sink();
    camera.start(sink).unwrap();
    frames.recv_timeout(WAIT).unwrap();
    made.fail("wait");
    wait_for("the stream ended", || !camera.is_streaming());
    assert!(!made.capturing(), "the capture stopped");
    let seen = said(&events);
    assert_eq!(seen.first(), Some(&CameraEvent::Started));
    assert_eq!(seen.last(), Some(&CameraEvent::Stopped));
    assert!(
        seen.contains(&CameraEvent::Error {
            kind: ErrorKind::Hardware,
            message: "waiting for the camera's next frame: the made-up camera has gone".into()
        }),
        "{seen:?}"
    );
    Camera::stop(&camera).unwrap();
    // A stream that ended by itself is no longer `Busy`.
    camera.configure(&camera.config()).unwrap();
}

#[test]
fn a_capture_that_wont_stop_says_so() {
    let (made, camera) = opened();
    let events = camera.subscribe();
    let (sink, frames) = channel_sink();
    camera.start(sink).unwrap();
    frames.recv_timeout(WAIT).unwrap();
    made.fail("stop");
    Camera::stop(&camera).unwrap();
    let seen = said(&events);
    assert!(
        seen.contains(&CameraEvent::Error {
            kind: ErrorKind::Hardware,
            message: "stopping the camera's capture: the made-up camera's capture won't stop"
                .into()
        }),
        "{seen:?}"
    );
}

#[test]
fn a_frame_not_as_configured_is_dropped_and_said() {
    for (how, gave) in [
        (
            Wrong::Width,
            "35 × 48, 1 channel(s) of 1 byte(s), 3360 bytes",
        ),
        (
            Wrong::Height,
            "70 × 24, 1 channel(s) of 1 byte(s), 3360 bytes",
        ),
        (
            Wrong::Bytes,
            "70 × 48, 1 channel(s) of 2 byte(s), 3360 bytes",
        ),
        (
            Wrong::Channels,
            "70 × 48, 3 channel(s) of 1 byte(s), 3360 bytes",
        ),
        (
            Wrong::Short,
            "70 × 48, 1 channel(s) of 1 byte(s), 3290 bytes",
        ),
    ] {
        let (made, camera) = opened();
        let events = camera.subscribe();
        made.go_wrong(how);
        let (sink, frames) = channel_sink();
        camera.start(sink).unwrap();
        let mut seen = Vec::new();
        wait_for("a drop", || {
            seen.extend(events.try_iter());
            seen.contains(&CameraEvent::Dropped { count: 1 })
        });
        Camera::stop(&camera).unwrap();
        assert!(frames.try_recv().is_err(), "{how:?}: no frame delivered");
        let said = format!(
            "the camera gave a frame of {gave} in all, where Tetera configured 70 × 48 at 8 \
             bits: dropped"
        );
        assert!(
            seen.contains(&CameraEvent::Error {
                kind: ErrorKind::Hardware,
                message: said.clone()
            }),
            "{how:?}: {seen:?}, not {said}"
        );
    }
}

#[test]
fn a_wait_that_times_out_is_waited_again() {
    let (made, camera) = opened();
    let events = camera.subscribe();
    made.time_out();
    let (sink, frames) = channel_sink();
    camera.start(sink).unwrap();
    frames.recv_timeout(WAIT).unwrap();
    assert!(camera.is_streaming());
    Camera::stop(&camera).unwrap();
    assert_eq!(said(&events), [CameraEvent::Started, CameraEvent::Stopped]);
}

#[test]
fn a_sink_that_panics_ends_the_stream_and_its_capture_and_says_so() {
    let (made, camera) = opened();
    let events = camera.subscribe();
    let sink: Arc<dyn FrameSink> = Arc::new(|_: Frame| panic!("a sink that panics"));
    camera.start(sink).unwrap();
    wait_for("the stream ended", || !camera.is_streaming());
    assert!(!made.capturing(), "the capture stopped");
    assert_eq!(
        said(&events),
        [
            CameraEvent::Started,
            CameraEvent::Error {
                kind: ErrorKind::Internal,
                message: "the camera's stream panicked: a sink that panics".into()
            },
            CameraEvent::Stopped
        ]
    );
    Camera::stop(&camera).unwrap();
    let (sink, frames) = channel_sink();
    camera.start(sink).unwrap();
    frames.recv_timeout(WAIT).unwrap();
    Camera::stop(&camera).unwrap();
}

#[test]
fn a_snap_is_one_frame_and_busy_while_streaming() {
    let (made, camera) = opened();
    let events = camera.subscribe();
    let a = camera.snap(WAIT).unwrap();
    let b = camera.snap(WAIT).unwrap();
    assert!(b.meta().seq > a.meta().seq);
    assert!(!made.capturing(), "each capture stopped");
    assert_eq!(said(&events), [], "a snap starts and stops no stream");
    let (sink, _frames) = channel_sink();
    camera.start(sink).unwrap();
    assert_eq!(camera.snap(WAIT).unwrap_err().kind(), ErrorKind::Busy);
    assert_eq!(
        camera.configure(&camera.config()).unwrap_err().kind(),
        ErrorKind::Busy
    );
    Camera::stop(&camera).unwrap();
}

#[test]
fn a_snap_that_gets_no_frame_times_out_and_stops_the_capture() {
    let (made, camera) = opened();
    made.hold();
    let m = made.clone();
    bounded("the snap returned", move || {
        let e = camera.snap(Duration::from_millis(50)).unwrap_err();
        assert_eq!(
            (e.kind(), e.message()),
            (ErrorKind::Timeout, "the camera gave no frame within 50ms")
        );
        assert!(!m.capturing(), "the capture stopped");
    });
}

#[test]
fn a_snap_whose_wait_fails_says_why() {
    let (made, camera) = opened();
    made.fail("wait");
    let e = camera.snap(WAIT).unwrap_err();
    assert_eq!(
        e.to_string(),
        "waiting for the camera's next frame: the made-up camera has gone"
    );
}

#[test]
fn a_camera_dropped_while_streaming_stops_and_closes() {
    let (made, camera) = opened();
    let (sink, frames) = channel_sink();
    camera.start(sink).unwrap();
    frames.recv_timeout(WAIT).unwrap();
    made.hold();
    wait_for("a wait held", || made.waiting());
    bounded("the camera dropped", move || drop(camera));
    assert!(!made.capturing());
    assert_eq!(made.closes(), 1);
}

/// A stream of three frames or more on a made-up camera, recorded; stopped while the next's
/// wait held, so the session holds an aborted wait.
fn recorded() -> String {
    let made = Arc::new(Made::michrome());
    let recorder = Arc::new(Recorder::new(
        made.clone(),
        Some("2.0.7.0".into()),
        "a stream stopped while a wait held",
        Vec::new(),
    ));
    let camera = Tucsen::open(recorder.clone(), 0).unwrap().with_pool(4);
    camera.configure(&small(&camera, 8)).unwrap();
    let (sink, frames) = channel_sink();
    camera.start(sink).unwrap();
    for _ in 0..3 {
        frames.recv_timeout(WAIT).unwrap();
    }
    made.hold();
    wait_for("a wait held", || made.waiting());
    let camera = Arc::new(camera);
    stop_and_wait(&camera);
    drop(camera);
    recorder.text()
}

/// A camera on `session`, configured as [`recorded`]'s.
fn replayed(session: &str) -> (Arc<Replay>, Tucsen) {
    let replay = Arc::new(Replay::parse(session).unwrap());
    let camera = Tucsen::open(replay.clone(), 0).unwrap().with_pool(4);
    camera.configure(&small(&camera, 8)).unwrap();
    (replay, camera)
}

#[test]
fn a_session_replays_a_stream_stopped_as_it_was() {
    let text = recorded();
    assert!(text.contains("ABORT"), "the wait aborted, recorded");
    let (replay, camera) = replayed(&text);
    let (sink, frames) = channel_sink();
    camera.start(sink).unwrap();
    for _ in 0..replay.frames() {
        frames.recv_timeout(WAIT).unwrap();
    }
    // The recorded abort holds the next wait until the stop.
    assert!(frames.recv_timeout(Duration::from_millis(100)).is_err());
    assert!(camera.is_streaming());
    let camera = Arc::new(camera);
    stop_and_wait(&camera);
    drop(camera);
    assert!(replay.finished(), "every call made, and none more");
}

#[test]
fn a_session_replays_a_stream_stopped_sooner_or_later() {
    let text = recorded();
    // Sooner: after one frame, the rest skipped as made for no one.
    let (replay, camera) = replayed(&text);
    let (sink, frames) = channel_sink();
    camera.start(sink).unwrap();
    frames.recv_timeout(WAIT).unwrap();
    let camera = Arc::new(camera);
    stop_and_wait(&camera);
    drop(camera);
    assert!(replay.finished());
    // Later: a wait past the recorded frames holds, as the camera's would, until the stop.
    let lines: Vec<&str> = text.lines().filter(|l| !l.contains("ABORT")).collect();
    let (replay, camera) = replayed(&lines.join("\n"));
    let (sink, frames) = channel_sink();
    camera.start(sink).unwrap();
    for _ in 0..replay.frames() {
        frames.recv_timeout(WAIT).unwrap();
    }
    assert!(frames.recv_timeout(Duration::from_millis(100)).is_err());
    assert!(camera.is_streaming(), "held, not failed");
    let camera = Arc::new(camera);
    stop_and_wait(&camera);
    drop(camera);
    assert!(replay.finished());
}
