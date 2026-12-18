//! What the camera's tests share: a scratch folder, the switch, the camera held by one test at
//! a time, and a limit on each test's time.

#![allow(dead_code)]

use std::path::PathBuf;
use std::time::Duration;

/// A folder of the test's own for the SDK's files, removed when it drops.
pub struct Scratch(pub PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Scratch {
    pub fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("tetera-tucsen-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }
}

/// Whether the camera's tests run; if not, says so.
pub fn enabled() -> bool {
    let on = tetera_tucsen::tests_enabled();
    if !on {
        eprintln!("skipped: set TETERA_TUCSEN=1, with the camera attached, to run it");
    }
    on
}

/// How long a camera test may take: the probe's, the longest, takes about 10 s.
pub const LIMIT: Duration = Duration::from_secs(120);

/// Runs a camera test's `body` on a thread of its own, and fails it if it isn't done within
/// [`LIMIT`]. When the camera stops sending, the SDK's wait for a frame blocks for ever,
/// whatever its timeout (P5.03a), and the test would hold the gate as long.
pub fn within(body: impl FnOnce() + Send + 'static) {
    within_for(LIMIT, body);
}

/// As [`within`], for a test that takes longer: done within `limit`.
pub fn within_for(limit: Duration, body: impl FnOnce() + Send + 'static) {
    let (done, finished) = std::sync::mpsc::channel();
    let test = std::thread::current()
        .name()
        .unwrap_or("a camera test")
        .to_string();
    let thread = std::thread::Builder::new()
        .name(test.clone())
        .spawn(move || {
            body();
            let _ = done.send(());
        })
        .unwrap();
    match finished.recv_timeout(limit) {
        Ok(()) => thread.join().unwrap(),
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
            if let Err(panic) = thread.join() {
                std::panic::resume_unwind(panic);
            }
        }
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => panic!(
            "{test} wasn't done in {} s: is the camera sending frames? The SDK's wait blocks \
             for ever when it stops; unplug it and plug it back in",
            limit.as_secs()
        ),
    }
}

/// The camera, held: it opens in one process at a time, so a run of this test waits for
/// another's to let it go (the gate's stress runs each test binary three at once).
pub fn camera() -> std::fs::File {
    let path = std::env::temp_dir().join("tetera-tucsen-camera.lock");
    let file = std::fs::File::create(&path).unwrap();
    file.lock().unwrap();
    file
}
