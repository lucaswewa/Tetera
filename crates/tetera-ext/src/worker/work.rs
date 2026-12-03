//! A Python workflow's run (P2.06b, ADR-0029): on a worker of its own, started for the run and
//! ended with it. The nodes' worker stays free, so a run's frame can go through a recipe of the
//! same extension's nodes.
//!
//! The worker asks for each of the instrument's calls, and waits for the answer. A frame comes
//! back in shared memory of its own. It is never used for another frame, so what the workflow
//! keeps of it doesn't change.

use super::process::{Launch, with_tail};
use super::{Failed, Pool, Sent, Supervised};
use crate::workflows::{Calls, Instrument, Run, fibbed, stopped, watched};
use serde_json::{Value as Json, json};
use tetera_core::{Error, ErrorKind, Result};
use tetera_ext_sdk::Stop;
use tetera_shm::Segment;

/// What the runs' workers print goes here, beside the nodes' worker's own.
const LOG: &str = "workflow.log";

impl Supervised {
    /// Runs `workflow` with its parameters: its result. Cancelled, the error's kind says so.
    pub fn work(&self, workflow: &str, params: &Json, run: Run<'_>) -> Result<Json> {
        let Run {
            instrument,
            cancelled,
            overdue,
            grace,
        } = run;
        let launch = Launch {
            log: self.extension().launch.log.with_file_name(LOG),
            ..self.extension().launch.clone()
        };
        let mut worker = launch
            .start(self.python().start_limit)
            .map_err(Error::internal)?;
        // A run takes as long as it takes.
        worker
            .set_timeout(None)
            .map_err(|e| Error::internal(format!("`{workflow}`: {e}")))?;
        tracing::info!(extension = %launch.id, "`{workflow}` runs, {}", worker.pid());
        let lent: Option<&mut dyn Instrument> = if self.extension().instrument() {
            Some(instrument)
        } else {
            None
        };
        let mut calls = Calls::<Segment>::new(lent, cancelled);
        let ran = watched(cancelled, overdue, grace, || {
            worker.work(workflow, params.clone(), |request| {
                answer(&mut calls, request).map_err(|e| match e.kind() {
                    ErrorKind::Cancelled => Stop::Cancelled,
                    _ => Stop::Failed(e.message().to_owned()),
                })
            })
        });
        match ran {
            Ok(_) | Err(Failed::Cancelled) if calls.told => Err(stopped(workflow)),
            Ok(result) => Ok(result),
            Err(Failed::Cancelled) => Err(fibbed(workflow)),
            Err(Failed::Answer { message, .. }) => {
                Err(Error::internal(format!("`{workflow}` failed: {message}")))
            }
            Err(Failed::Broken(why)) => {
                let why = format!("its worker failed during `{workflow}`: {why}");
                Err(Error::internal(with_tail(&launch.log, &why)))
            }
        }
    }
}

/// Answers `request`: what is said, and the frame lent.
fn answer(calls: &mut Calls<'_, Segment>, request: Json) -> Result<Json> {
    let request = serde_json::from_value(request);
    let (answer, frame) = calls.ask(request, |frame| {
        let sent = Sent::new(&frame, &mut Pool::default())?;
        let segment = sent.segment.ok_or("it isn't a frame")?;
        Ok((segment, sent.value))
    })?;
    Ok(json!({ "answer": answer, "frame": frame }))
}
