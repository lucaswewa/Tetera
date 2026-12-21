use crate::capabilities::ROWS_A_FRAME;
use crate::driver::Tucsen;
use crate::session::{Recorder, Replay};
use crate::stream::{BLACK, Pace, Plan, SILENCE};
use crate::testing::{Made, Shows, Wrong};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tetera_core::frame::pool::HostAllocator;
use tetera_core::{ErrorKind, Frame, FramePool, Rect};
use tetera_hal::camera::{Camera, CameraConfig, CameraEvent, DropReason, FrameSink};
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
        .with_pool(4)
        // The stream's own checks, not the watch's (P5.03c′).
        .with_reconnecting(false);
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

/// Host memory, its buffers counted.
#[derive(Default)]
struct Counted(AtomicUsize);

impl tetera_core::frame::pool::Allocator for Counted {
    fn allocate(
        &self,
        len: usize,
    ) -> tetera_core::Result<Box<dyn tetera_core::frame::pool::BufferStorage>> {
        self.0.fetch_add(1, Ordering::SeqCst);
        tetera_core::frame::pool::Allocator::allocate(&HostAllocator, len)
    }
}

#[test]
fn frames_come_from_the_allocator_given_a_pool_a_configuration() {
    // The GPU's pinned memory, in the instrument (P5.06b); here, buffers counted.
    let made = Arc::new(Made::michrome());
    let counted = Arc::new(Counted::default());
    let camera = Tucsen::open(made.clone(), 0)
        .unwrap()
        .with_clock(made.frames.clock.clone())
        .with_pool(3)
        .with_allocator(counted.clone())
        .with_reconnecting(false);
    camera.configure(&small(&camera, 8)).unwrap();
    assert_eq!(
        counted.0.load(Ordering::SeqCst),
        0,
        "none before a stream needs them"
    );
    camera.snap(WAIT).unwrap();
    camera.snap(WAIT).unwrap();
    assert_eq!(counted.0.load(Ordering::SeqCst), 3, "the pool's, once");
    camera.configure(&small(&camera, 16)).unwrap();
    camera.snap(WAIT).unwrap();
    assert_eq!(
        counted.0.load(Ordering::SeqCst),
        6,
        "a new configuration's pool"
    );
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
        // A frame row's time: mode 2 bins 3 of the sensor's rows (P5.06c).
        assert_eq!(meta.line_time, Some(row * 3));
        assert!(meta.times_estimated, "from its arrival, and said so");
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
            if let CameraEvent::Dropped { count, reason } = event {
                assert_eq!(reason, DropReason::NoBuffer);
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
            seen.contains(&CameraEvent::Dropped {
                count: 1,
                reason: DropReason::Malformed,
            })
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

/// The frames a pace for frames `expected` ms apart counts missed, one by one, for frames
/// that came at `at`, in ms.
fn counted(expected: f64, at: &[f64]) -> Vec<u64> {
    let mut pace = Pace::new(expected / 1e3);
    at.iter().map(|&t| pace.came(t / 1e3)).collect()
}

/// Frames every `period` ms from 0, `n` of them, each `late` ms late by its number, and those
/// numbered in `missed` left out.
fn arrivals(period: f64, n: usize, late: &[(usize, f64)], missed: &[usize]) -> Vec<f64> {
    (0..n)
        .filter(|k| !missed.contains(k))
        .map(|k| {
            let late = late
                .iter()
                .find(|(at, _)| *at == k)
                .map_or(0.0, |(_, ms)| *ms);
            k as f64 * period + late
        })
        .collect()
}

#[test]
fn a_pace_counts_the_frames_a_gap_missed() {
    let at = arrivals(15.7, 40, &[], &[10, 20, 21, 22, 30]);
    let missed = counted(15.7, &at);
    assert_eq!(missed.iter().sum::<u64>(), 5);
    assert_eq!(missed[10], 1, "the frame after frame 9");
    assert_eq!(missed[19], 3, "after frame 19, three missed");
    assert_eq!(missed[26], 1);
}

#[test]
fn a_late_frame_isnt_a_gap_nor_is_a_pace_a_little_off_the_rows() {
    // The survey's: a frame 8.7 ms late, the next on time, the rows saying 15.7 ms, the frames
    // 16.97 apart on WSL's clock.
    let mut at = vec![0.0];
    for interval in [16.6, 17.1, 17.0, 25.7, 8.5, 17.1, 16.8].repeat(200) {
        at.push(at.last().unwrap() + interval);
    }
    assert_eq!(counted(15.7, &at).iter().sum::<u64>(), 0);
    // Frames up to three quarters of a frame's time late, among others on time, the first too.
    let late = [(0, 8.0), (5, 11.0), (50, 11.7), (51, 6.0), (300, 10.0)];
    for (expected, period) in [(15.7, 16.9), (13.9, 13.9), (18.3, 16.9), (280.0, 300.0)] {
        let late: Vec<(usize, f64)> = late
            .iter()
            .map(|&(k, ms)| (k, ms * period / 16.9))
            .collect();
        let at = arrivals(period, 1_000, &late, &[]);
        assert_eq!(
            counted(expected, &at).iter().sum::<u64>(),
            0,
            "{period} ms apart, the rows saying {expected}"
        );
        let at = arrivals(period, 1_000, &late, &[100, 500, 501]);
        assert_eq!(counted(expected, &at).iter().sum::<u64>(), 3);
    }
}

#[test]
fn a_gap_just_after_late_frames_is_counted() {
    // Once the pace is learnt, a frame 0.7 of its time late, then one missed.
    let at = arrivals(10.0, 40, &[(20, 7.0)], &[21]);
    assert_eq!(counted(10.0, &at).iter().sum::<u64>(), 1);
    // Four frames late, which draw the slots later, a frame on time, which brings them back at
    // once, then one missed.
    let late: Vec<(usize, f64)> = (20..24).map(|k| (k, 7.0)).collect();
    let at = arrivals(10.0, 40, &late, &[25]);
    assert_eq!(counted(10.0, &at).iter().sum::<u64>(), 1);
}

#[test]
fn a_frame_later_than_three_quarters_of_its_time_is_taken_for_a_gap() {
    let at = arrivals(10.0, 20, &[(10, 7.4)], &[]);
    assert_eq!(counted(10.0, &at).iter().sum::<u64>(), 0);
    let at = arrivals(10.0, 20, &[(10, 7.6)], &[]);
    assert_eq!(counted(10.0, &at)[10], 1, "late past its slot");
}

#[test]
fn a_pace_is_the_median_interval_kept_near_the_rows() {
    let mut pace = Pace::new(0.010);
    assert_eq!(pace.period(), 0.010, "the rows' at first");
    for k in 0..20 {
        pace.came(k as f64 * 0.011);
    }
    assert!((pace.period() - 0.011).abs() < 1e-12, "{}", pace.period());
    pace.came(20.0 * 0.011 + 0.001);
    assert!(
        (pace.period() - 0.011).abs() < 1e-12,
        "the median, not the last: {}",
        pace.period()
    );
    // Intervals far longer, or shorter, than the rows say move it no further than a quarter
    // above or a fifth below.
    let mut slow = Pace::new(0.010);
    let mut fast = Pace::new(0.010);
    for k in 0..40 {
        slow.came(k as f64 * 0.016);
        fast.came(k as f64 * 0.006);
    }
    assert!((slow.period() - 0.0125).abs() < 1e-12, "{}", slow.period());
    assert!((fast.period() - 0.008).abs() < 1e-12, "{}", fast.period());
}

#[test]
fn a_frames_time_is_its_readout_or_its_exposure_and_its_silence_twice_that_or_the_least() {
    let (_, camera) = opened();
    let plan = |exposure: Duration, silence: Duration| {
        let config = CameraConfig {
            exposure,
            ..small(&camera, 8)
        };
        let layout = Camera::capabilities(&camera).layout(&config).unwrap();
        Plan {
            config,
            pool: FramePool::new(layout, 1, &HostAllocator).unwrap(),
            row: Duration::from_micros(4),
            binning: 1,
            roi: Rect::new(0, 0, 70, 48),
            said: false,
            silence,
        }
    };
    let ms = Duration::from_millis;
    let readout = Duration::from_micros(4 * 3_743);
    for (exposure, silence, time, allowed) in [
        (ms(1), SILENCE, readout, SILENCE),
        (ms(100), SILENCE, ms(100), SILENCE),
        (ms(3_000), SILENCE, ms(3_000), ms(6_000)),
        (ms(1), ms(10), readout, readout * 2),
    ] {
        let plan = plan(exposure, silence);
        assert_eq!(
            (plan.frame_time(), plan.allowed()),
            (time, allowed),
            "{exposure:?}"
        );
    }
}

#[test]
fn a_gap_counts_the_frames_the_camera_missed_and_says_so() {
    let (made, camera) = opened();
    let events = camera.subscribe();
    let (sink, frames) = channel_sink();
    camera.start(sink).unwrap();
    let mut before = frames.recv_timeout(WAIT).unwrap().meta().seq;
    made.skip(3);
    let start = Instant::now();
    let after = loop {
        assert!(
            start.elapsed() < WAIT,
            "never a frame after the gap, saying so"
        );
        let frame = frames.recv_timeout(WAIT).unwrap();
        if frame.meta().dropped_before > 0 {
            break frame;
        }
        before = frame.meta().seq;
    };
    Camera::stop(&camera).unwrap();
    assert_eq!(
        (after.meta().seq, after.meta().dropped_before),
        (before + 4, 3),
        "numbered as the camera made them"
    );
    let missed: Vec<CameraEvent> = said(&events)
        .into_iter()
        .filter(|e| matches!(e, CameraEvent::Dropped { .. }))
        .collect();
    assert_eq!(
        missed,
        [CameraEvent::Dropped {
            count: 3,
            reason: DropReason::Missed
        }]
    );
}

/// The message of a made-up camera gone silent, [`opened`] and taken to be after `least`.
fn silent(made: &Made, least: Duration) -> String {
    let allowed = (made.frame_time() * 2).max(least);
    format!("the camera sent no frame in {allowed:?}: it has gone silent")
}

#[test]
fn a_camera_gone_silent_is_aborted_its_stream_ended_and_said() {
    let least = Duration::from_millis(50);
    let (made, camera) = opened();
    let camera = camera.with_silence(least);
    let events = camera.subscribe();
    let (sink, frames) = channel_sink();
    camera.start(sink).unwrap();
    frames.recv_timeout(WAIT).unwrap();
    made.hold();
    wait_for("the stream ended", || !camera.is_streaming());
    assert!(!made.capturing(), "the capture stopped");
    assert!(made.aborts() > 0, "the wait aborted");
    let seen = said(&events);
    assert!(
        seen.contains(&CameraEvent::Error {
            kind: ErrorKind::Hardware,
            message: silent(&made, least),
        }),
        "{seen:?}"
    );
    assert_eq!(seen.last(), Some(&CameraEvent::Stopped));
    // Once it sends again, it streams again.
    made.release();
    let (sink, frames) = channel_sink();
    camera.start(sink).unwrap();
    frames.recv_timeout(WAIT).unwrap();
    Camera::stop(&camera).unwrap();
}

#[test]
fn a_camera_silent_from_its_start_is_given_a_frames_time_more() {
    let least = Duration::from_millis(50);
    let (made, camera) = opened();
    let camera = camera.with_silence(least);
    let events = camera.subscribe();
    made.hold();
    let (sink, _frames) = channel_sink();
    let start = Instant::now();
    camera.start(sink).unwrap();
    wait_for("the stream ended", || !camera.is_streaming());
    let first = (made.frame_time() * 2).max(least) + made.frame_time();
    assert!(start.elapsed() >= first, "{:?}", start.elapsed());
    assert!(said(&events).contains(&CameraEvent::Error {
        kind: ErrorKind::Hardware,
        message: silent(&made, least),
    }));
}

#[test]
fn a_streams_watchdog_says_nothing_while_frames_come() {
    let least = Duration::from_millis(50);
    let (made, camera) = opened();
    let camera = camera.with_silence(least);
    let events = camera.subscribe();
    let (sink, frames) = channel_sink();
    camera.start(sink).unwrap();
    // Frames come every millisecond, for longer than the camera may be silent.
    let start = Instant::now();
    while start.elapsed() < least * 4 {
        frames.recv_timeout(WAIT).unwrap();
    }
    assert!(camera.is_streaming());
    let aborts = made.aborts();
    Camera::stop(&camera).unwrap();
    assert_eq!(aborts, 0, "nothing aborted before the stop");
    // A slow receiver may make the pool drop frames, but nothing goes wrong.
    let seen = said(&events);
    assert!(
        !seen.iter().any(|e| matches!(e, CameraEvent::Error { .. })),
        "{seen:?}"
    );
}

#[test]
fn a_broken_frame_is_dropped_and_said_and_a_dark_one_isnt() {
    for (bits, full) in [(8, 255), (16, 65_535)] {
        let (made, camera) = opened();
        camera.configure(&small(&camera, bits)).unwrap();
        let events = camera.subscribe();
        made.show(Some(Shows::Broken));
        let (sink, frames) = channel_sink();
        camera.start(sink).unwrap();
        let mut broken = 0;
        wait_for("three broken frames dropped", || {
            for event in events.try_iter() {
                match event {
                    CameraEvent::Dropped { count, reason } => {
                        assert_eq!(reason, DropReason::Broken);
                        broken += count;
                    }
                    CameraEvent::Started => {}
                    other => panic!("{other:?}"),
                }
            }
            broken >= 3
        });
        assert!(frames.try_recv().is_err(), "no broken frame delivered");
        // Its green missing on all but its first row of cells: read on every row of this small
        // frame, it is broken too.
        made.show(Some(Shows::PartlyBroken));
        wait_for("a partly broken frame dropped", || {
            events.try_iter().any(|e| {
                e == CameraEvent::Dropped {
                    count: 1,
                    reason: DropReason::Broken,
                }
            })
        });
        assert!(frames.try_recv().is_err(), "no broken frame delivered");
        made.show(Some(Shows::Dark));
        let dark = frames.recv_timeout(WAIT).unwrap();
        Camera::stop(&camera).unwrap();
        assert_eq!(
            (
                sample(&dark, 0, 0),
                sample(&dark, 1, 0),
                sample(&dark, 0, 1)
            ),
            (full / 100, 0, 0),
            "{bits} bits: too dark to tell, so delivered"
        );
        assert!(
            dark.meta().dropped_before >= 3,
            "the broken frames before it"
        );
        assert_eq!(dark.meta().black_level, BLACK);
    }
}
