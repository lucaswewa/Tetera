//! A dataset written behind the run, to a sink of the test's that writes only when let: frames
//! queued while none is written, written in order with their names, and a write that fails
//! said at the next `add`, or at the finish.

use super::{Behind, DEPTH, Item, Sink};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tetera_core::frame::meta::FrameMeta;
use tetera_core::{Error, ErrorKind, Result};
use tetera_store::Samples;

/// The frames a sink wrote, each its sequence number and its name.
type Written = Arc<Mutex<Vec<(u64, Option<String>)>>>;

/// A sink that writes a frame each time it is let, and fails at frame `fails`.
struct Gated {
    gate: Receiver<()>,
    fails: Option<u64>,
    written: Written,
    dropped: Arc<AtomicBool>,
}

impl Sink for Gated {
    fn write(&mut self, (_, meta, name): Item) -> Result<()> {
        self.gate.recv().expect("the test lets it");
        if self.fails == Some(meta.seq) {
            return Err(Error::internal("the disk is full"));
        }
        self.written.lock().unwrap().push((meta.seq, name));
        Ok(())
    }
}

impl Drop for Gated {
    fn drop(&mut self) {
        self.dropped.store(true, Ordering::SeqCst);
    }
}

/// What the test sees of a [`Gated`].
struct Seen {
    let_: Sender<()>,
    written: Written,
    dropped: Arc<AtomicBool>,
}

impl Seen {
    fn written(&self) -> Vec<(u64, Option<String>)> {
        self.written.lock().unwrap().clone()
    }

    /// Lets `n` more frames be written.
    fn let_(&self, n: usize) {
        for _ in 0..n {
            self.let_.send(()).unwrap();
        }
    }
}

/// Dataset `d`, of `room` frames, written to a [`Gated`] that fails at frame `fails`.
fn gated(room: u64, fails: Option<u64>) -> (Behind<Gated>, Seen) {
    let (let_, gate) = channel();
    let written = Arc::default();
    let dropped = Arc::new(AtomicBool::new(false));
    let sink = Gated {
        gate,
        fails,
        written: Arc::clone(&written),
        dropped: Arc::clone(&dropped),
    };
    let seen = Seen {
        let_,
        written,
        dropped,
    };
    (Behind::start("d", room, sink).unwrap(), seen)
}

/// Frame `seq`, named `name`.
fn item(seq: u64, name: Option<&str>) -> Item {
    let meta = FrameMeta {
        seq,
        ..FrameMeta::default()
    };
    (Samples::U16(vec![0; 4]), meta, name.map(str::to_owned))
}

/// Waits until `done`, for 20 s at most.
fn until(what: &str, done: impl Fn() -> bool) {
    let most = Instant::now() + Duration::from_secs(20);
    while !done() {
        assert!(Instant::now() < most, "never {what}");
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// Waits until the writing has stopped, a write having failed.
fn stopped(behind: &Behind<Gated>) {
    until("stopped", || behind.stopped());
}

#[test]
fn frames_are_queued_while_one_is_written_then_written_in_order_with_their_names() {
    let (mut behind, seen) = gated(4, None);
    assert_eq!(behind.id(), "d");
    // One being written, held by the sink, and the DEPTH that wait.
    assert_eq!(DEPTH, 2);
    for (k, name) in [(0, Some("A1")), (1, None), (2, Some("A3"))] {
        assert_eq!(behind.add(item(k, name)).unwrap(), k + 1);
    }
    assert_eq!(behind.added(), 3);
    assert!(seen.written().is_empty(), "none written yet");
    seen.let_(1);
    until("the first written", || seen.written().len() == 1);
    assert_eq!(behind.add(item(3, Some("A4"))).unwrap(), 4);
    let why = behind.add(item(4, None)).unwrap_err();
    assert_eq!(why.message(), "dataset d holds 4 frames");
    assert!(
        !behind.ended(),
        "a frame too many isn't a write that failed"
    );
    seen.let_(3);
    let sink = behind.written().unwrap();
    assert_eq!(
        sink.written.lock().unwrap().clone(),
        [
            (0, Some("A1".into())),
            (1, None),
            (2, Some("A3".into())),
            (3, Some("A4".into()))
        ]
    );
}

#[test]
fn a_write_that_fails_is_said_at_the_next_add_and_the_writing_ends() {
    let (mut behind, seen) = gated(5, Some(1));
    seen.let_(5);
    behind.add(item(0, None)).unwrap();
    behind.add(item(1, None)).unwrap();
    stopped(&behind);
    assert!(!behind.ended(), "not yet said");
    let why = behind.add(item(2, None)).unwrap_err();
    assert_eq!(why.kind(), ErrorKind::Internal);
    assert_eq!(
        why.message(),
        "frame 1 of dataset d wasn't written: the disk is full"
    );
    assert!(behind.ended());
    assert!(seen.dropped.load(Ordering::SeqCst), "its dataset dropped");
    assert_eq!(seen.written(), [(0, None)]);
    let why = behind.add(item(3, None)).unwrap_err();
    assert_eq!(why.message(), "dataset d's writing has ended");
    assert_eq!(
        behind.written().err().unwrap().message(),
        "dataset d's writing has ended"
    );
}

#[test]
fn a_write_that_fails_after_the_last_add_is_said_at_the_finish() {
    let (mut behind, seen) = gated(3, Some(2));
    for k in 0..3 {
        behind.add(item(k, None)).unwrap();
    }
    seen.let_(3);
    let why = behind.written().err().unwrap();
    assert_eq!(
        why.message(),
        "frame 2 of dataset d wasn't written: the disk is full"
    );
    assert_eq!(seen.written(), [(0, None), (1, None)]);
}

#[test]
fn a_dataset_dropped_unfinished_has_its_frames_written_and_is_dropped_before_the_run_ends() {
    let (mut behind, seen) = gated(3, None);
    behind.add(item(0, None)).unwrap();
    behind.add(item(1, None)).unwrap();
    seen.let_(2);
    drop(behind);
    assert_eq!(seen.written().len(), 2, "written before the drop returned");
    assert!(seen.dropped.load(Ordering::SeqCst), "and the sink dropped");
}
