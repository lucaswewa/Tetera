//! A Thing's thread that passes on what a service tells through a channel, as an event (the
//! `jobs` Thing's, P1.15; the `datasets` Thing's too, P4.08a).

use anyhow::Context;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

/// The thread, and what stops it: none before it starts, and once it is stopped.
#[derive(Default)]
pub(crate) struct Forwarder(Mutex<Option<(Arc<AtomicBool>, JoinHandle<()>)>>);

impl Forwarder {
    fn lock(&self) -> MutexGuard<'_, Option<(Arc<AtomicBool>, JoinHandle<()>)>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Starts a thread named `name` that gives `pass` each thing told, until it is stopped, or
    /// `pass` says that there is no one left to pass it to.
    pub(crate) fn start<T: Send + 'static>(
        &self,
        name: &str,
        told: Receiver<T>,
        mut pass: impl FnMut(T) -> bool + Send + 'static,
    ) -> anyhow::Result<()> {
        let stop = Arc::new(AtomicBool::new(false));
        let stopping = stop.clone();
        let thread = std::thread::Builder::new()
            .name(name.into())
            .spawn(move || {
                while !stopping.load(Ordering::Acquire) {
                    match told.recv_timeout(Duration::from_millis(100)) {
                        Ok(one) => {
                            if !pass(one) {
                                break;
                            }
                        }
                        Err(RecvTimeoutError::Timeout) => {}
                        Err(RecvTimeoutError::Disconnected) => break,
                    }
                }
            })
            .with_context(|| format!("the {name}'s thread won't start"))?;
        *self.lock() = Some((stop, thread));
        Ok(())
    }

    /// Stops it, and waits for it to end.
    pub(crate) async fn stop(&self) {
        let running = self.lock().take();
        if let Some((stop, thread)) = running {
            stop.store(true, Ordering::Release);
            let _ = tokio::task::spawn_blocking(move || thread.join()).await;
        }
    }

    /// Whether it was started, and not stopped.
    #[cfg(test)]
    pub(crate) fn running(&self) -> bool {
        self.lock().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::channel;

    /// Whether what `passing` gives gets no more: its thread has ended, and dropped it.
    fn over(passing: &Receiver<u32>) -> bool {
        let end = passing.recv_timeout(Duration::from_secs(10));
        end == Err(RecvTimeoutError::Disconnected)
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn it_passes_each_on_in_order_until_it_is_stopped() {
        let (tell, told) = channel();
        let (pass, passed) = channel();
        let forwarder = Forwarder::default();
        assert!(!forwarder.running());
        let on = move |one| pass.send(one).is_ok();
        forwarder.start("test", told, on).unwrap();
        assert!(forwarder.running());
        for one in [1, 2, 3] {
            tell.send(one).unwrap();
        }
        let next = || passed.recv_timeout(Duration::from_secs(10)).unwrap();
        assert_eq!([next(), next(), next()], [1, 2, 3]);
        forwarder.stop().await;
        assert!(!forwarder.running());
        assert!(over(&passed));
        forwarder.stop().await;
    }

    #[test]
    fn it_ends_by_itself_with_no_one_to_pass_to_and_no_more_to_be_told() {
        for gone in [true, false] {
            let (tell, told) = channel();
            let (pass, passed) = channel();
            let forwarder = Forwarder::default();
            let on = move |one| pass.send(one).is_ok() && !gone;
            forwarder.start("test", told, on).unwrap();
            tell.send(1).unwrap();
            assert_eq!(passed.recv_timeout(Duration::from_secs(10)), Ok(1));
            // What it is told by, kept, if it is to end by what `pass` says.
            let kept = gone.then_some(tell);
            assert!(over(&passed), "gone: {gone}");
            drop(kept);
        }
    }
}
