//! A Python workflow's run (P2.06b, ADR-0029): on a worker of its own, started for the run and
//! ended with it. The nodes' worker stays free, so a run's frame can go through a recipe of the
//! same extension's nodes.
//!
//! The worker asks for each of the instrument's calls, and waits for the answer. A frame comes
//! back in shared memory of its own. It is never used for another frame, so what the workflow
//! keeps of it doesn't change.

use super::process::{Launch, Process, Worker, with_tail};
use super::{Body, Drafts, Failed, Pool, Sent, Supervised};
use crate::workflows::{Calls, Instrument, Run, fibbed, stopped, watched};
use serde_json::{Value as Json, json};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;
use tetera_core::{Error, ErrorKind, Result};
use tetera_ext_sdk::Stop;
use tetera_shm::Segment;

/// What the runs' workers print goes here, beside the nodes' worker's own.
const LOG: &str = "workflow.log";

/// How long a run's worker may say nothing before it is asked whether it is well: a tenth of
/// the time it has to answer, if that is less.
const QUIET: Duration = Duration::from_secs(5);

/// A run's worker, as its watch sees it: stopped if the run goes on for too long after a cancel.
#[derive(Debug, Default)]
pub(crate) struct Watched {
    process: Mutex<Option<Process>>,
    stopped: AtomicBool,
}

impl Watched {
    /// Its process, as soon as there is one.
    pub(crate) fn seen(&self, process: &Process) {
        let mut seen = self.process.lock().unwrap_or_else(PoisonError::into_inner);
        *seen = Some(process.clone());
        // Too late already.
        if self.stopped() {
            process.stop();
        }
    }

    /// Stops it.
    pub(crate) fn stop(&self) {
        self.stopped.store(true, Ordering::SeqCst);
        let seen = self.process.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(process) = &*seen {
            process.stop();
        }
    }

    /// Its process's number, if it ever had one.
    fn pid(&self) -> Option<u32> {
        let seen = self.process.lock().unwrap_or_else(PoisonError::into_inner);
        seen.as_ref().map(Process::pid)
    }

    fn stopped(&self) -> bool {
        self.stopped.load(Ordering::SeqCst)
    }
}

impl Supervised {
    /// Runs `workflow` with its parameters: its result. Cancelled, the error's kind says so. One
    /// that goes on for the grace after a cancel is stopped with its worker, so it is never
    /// overdue.
    pub fn work(&self, workflow: &str, params: &Json, run: Run<'_>) -> Result<Json> {
        let Run {
            instrument,
            cancelled,
            grace,
            ..
        } = run;
        let lent: Option<&mut dyn Instrument> = if self.extension().instrument() {
            Some(instrument)
        } else {
            None
        };
        let launch = Launch {
            log: self.extension().launch.log.with_file_name(LOG),
            ..self.extension().launch.clone()
        };
        let watch = Watched::default();
        let mut calls = Calls::<Segment>::new(lent, cancelled);
        let mut drafts = Drafts::new(self.maker(workflow, params));
        let ran = watched(cancelled, &|| watch.stop(), grace, || {
            let mut worker = self.begin_run(workflow, &launch, &watch)?;
            Ok::<_, String>(worker.work(workflow, params.clone(), |request| {
                answer(&mut calls, &mut drafts, request).map_err(|e| match e.kind() {
                    ErrorKind::Cancelled => Stop::Cancelled,
                    _ => Stop::Failed(e.message().to_owned()),
                })
            }))
        });
        self.run_ended(watch.pid());
        match ran {
            Ok(Ok(_) | Err(Failed::Cancelled)) if calls.told => Err(stopped(workflow)),
            Ok(Ok(result)) => Ok(result),
            Ok(Err(Failed::Cancelled)) => Err(fibbed(workflow)),
            Ok(Err(Failed::Answer { message, .. })) => {
                Err(Error::internal(format!("`{workflow}` failed: {message}")))
            }
            // Its worker never started, or it ended.
            Err(_) | Ok(Err(Failed::Broken(_))) if watch.stopped() => Err(late(workflow, grace)),
            Err(_) | Ok(Err(Failed::Broken(_))) if self.closed() => {
                Err(Error::internal("the server is stopping"))
            }
            Err(why) => Err(Error::internal(why)),
            Ok(Err(Failed::Broken(why))) => {
                let why = format!("its worker failed during `{workflow}`: {why}");
                Err(Error::internal(with_tail(&launch.log, &why)))
            }
        }
    }

    /// Starts a run's worker, which `watch` sees.
    fn begin_run(
        &self,
        workflow: &str,
        launch: &Launch,
        watch: &Watched,
    ) -> std::result::Result<Worker, String> {
        let seen = |process: &Process| {
            self.run_began(process);
            watch.seen(process);
        };
        let mut worker = launch.start_seen(self.python().start_limit, seen)?;
        // A run takes as long as it takes, but its worker must answer.
        let limit = self.python().call_limit;
        worker
            .set_pings(QUIET.min(limit / 10), limit)
            .map_err(|e| e.to_string())?;
        tracing::info!(extension = %launch.id, "`{workflow}` runs, {}", worker.pid());
        Ok(worker)
    }
}

/// The error of a run that was stopped `grace` after it was cancelled.
fn late(workflow: &str, grace: Duration) -> Error {
    let s = grace.as_secs_f64();
    Error::cancelled(format!(
        "`{workflow}` was cancelled, and was stopped: it still ran {s:.1} s later"
    ))
}

/// Answers what it asked: what is said, and the frame lent.
fn answer(calls: &mut Calls<'_, Segment>, drafts: &mut Drafts, asked: Body) -> Result<Json> {
    // Not used again: an artifact's memory is made for it, as a frame's is.
    let pool = &mut Pool::default();
    let request = match asked {
        Body::Memory { artifact, part } => {
            calls.goes_on()?;
            return Ok(drafts.make(artifact, part, pool)?.into());
        }
        Body::Artifact { request } => {
            let request = serde_json::from_value(request);
            let pixels = drafts.pixels(&request, pool)?;
            return Ok(calls.artifact(&mut drafts.making, request, pixels)?.into());
        }
        Body::Instrument { request } => serde_json::from_value(request),
        other => {
            let why = format!("a workflow can't ask `{}`", other.name());
            return Err(Error::invalid_argument(why));
        }
    };
    let (answer, frame) = calls.ask(request, |frame| {
        let sent = Sent::new(&frame, &mut Pool::default())?;
        let segment = sent.segment.ok_or("it isn't a frame")?;
        Ok((segment, sent.value))
    })?;
    Ok(json!({ "answer": answer, "frame": frame }))
}
