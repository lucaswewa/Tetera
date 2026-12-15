//! The `logs` Thing (P1.20b, plan §6.14): the newest records, from the ring `tetera-log`
//! keeps, searched by level, target, time and text, or those after a record, to fill a gap in
//! the tail (P4.11c); each new record as it comes, a live tail;
//! the log's files, which a media route downloads; and the filter in force, which the
//! `settings` Thing changes.

// The `search` action takes a query's fields, each a parameter as HTTP gives it, and teta-wot's
// macro makes a function of them all, where an attribute on the action can't reach.
#![allow(clippy::too_many_arguments)]

use anyhow::Context;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::sync::mpsc::{RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};
use std::thread::JoinHandle;
use std::time::Duration;
use teta_wot::prelude::*;
use tetera_core::{LogEntry, LogLevel, LogQuery, UtcTime};
use tetera_log::{LogFile, LogHandle};

/// How often the tail looks for new records.
pub const TAIL_EVERY: Duration = Duration::from_millis(100);

/// The ring as it stands.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct RingInfo {
    /// The records it holds at most.
    pub capacity: usize,
    /// The records it holds.
    pub held: usize,
    /// The records pushed out of it, the oldest, to make room.
    pub dropped: u64,
    /// The newest record's number, 0 before the first.
    pub last_seq: u64,
}

/// The logs.
#[derive(Thing)]
pub struct LogsThing {
    /// Each new record, as it comes: the live tail.
    #[event]
    record: Event<LogEntry>,
    logs: OnceLock<LogHandle>,
    /// The tail's thread, and what stops it.
    tail: Mutex<Option<(Sender<()>, JoinHandle<()>)>>,
}

impl LogsThing {
    fn logs(&self) -> Result<&LogHandle, ActionError> {
        self.logs
            .get()
            .ok_or_else(|| ActionError::handled("the logs haven't started"))
    }
}

#[thing_impl]
impl LogsThing {
    /// Finds the logs, and starts the tail from the newest record.
    #[on_start]
    async fn start_tail(&self, ctx: ThingCtx) -> anyhow::Result<()> {
        let server = ctx.server();
        let logs = (*server
            .service::<LogHandle>()
            .context("the server has no logs")?)
        .clone();
        let me: Weak<LogsThing> = Arc::downgrade(ThingRef::thing(
            &server
                .thing_ref::<LogsThing>(ctx.name())
                .context("the logs Thing isn't on the server")?,
        ));
        let ring = logs.ring().clone();
        // From the newest record now, not when the thread first runs: a record pushed between
        // is the tail's.
        let mut last = ring.last_seq();
        let (stop, stopped) = std::sync::mpsc::channel::<()>();
        let thread = std::thread::Builder::new()
            .name("log tail".into())
            .spawn(move || {
                while stopped.recv_timeout(TAIL_EVERY) == Err(RecvTimeoutError::Timeout) {
                    let Some(thing) = me.upgrade() else { break };
                    for entry in ring.since(last) {
                        last = entry.seq;
                        thing.record.emit(entry);
                    }
                }
            })
            .context("the log tail's thread won't start")?;
        let _ = self.logs.set(logs);
        *self.tail.lock().unwrap_or_else(PoisonError::into_inner) = Some((stop, thread));
        Ok(())
    }

    /// Stops the tail.
    #[on_stop]
    async fn stop_tail(&self) {
        let tail = self
            .tail
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some((stop, thread)) = tail {
            let _ = stop.send(());
            let _ = tokio::task::spawn_blocking(move || thread.join()).await;
        }
    }

    /// The ring: the records it holds at most and now, those pushed out, and the newest's
    /// number.
    #[property]
    async fn ring(&self) -> Result<RingInfo, PropertyError> {
        let logs = self
            .logs
            .get()
            .ok_or_else(|| PropertyError::failed(anyhow::anyhow!("not started")))?;
        let ring = logs.ring();
        Ok(RingInfo {
            capacity: ring.capacity(),
            held: ring.len(),
            dropped: ring.dropped(),
            last_seq: ring.last_seq(),
        })
    }

    /// The filter in force, as `RUST_LOG` takes it; the `settings` Thing changes it.
    #[property]
    async fn filter(&self) -> Result<String, PropertyError> {
        self.logs
            .get()
            .map(LogHandle::filter)
            .ok_or_else(|| PropertyError::failed(anyhow::anyhow!("not started")))
    }

    /// The log's files, the current one first, then the rotated ones, newest first: each one's
    /// name, size and when it was last written. `/api/v1/logs/files/{name}` downloads one.
    #[property]
    async fn files(&self) -> Result<Vec<LogFile>, PropertyError> {
        self.logs
            .get()
            .map(LogHandle::files)
            .ok_or_else(|| PropertyError::failed(anyhow::anyhow!("not started")))
    }

    /// The records in the ring that match, oldest first: at `level` or above, from `target` or
    /// a module inside it, between `since` and `until`, with `text` in the message or a field,
    /// whatever its case; the newest `limit` of them, 200 when not given. Each part left out
    /// matches every record. With `after_seq`, those after record `after_seq` instead, and the
    /// oldest `limit` of them: a gap in a tail filled, and asked again after the last while
    /// there are more (P4.11c).
    #[action(global_lock = false)]
    async fn search(
        &self,
        #[param(default)] level: Option<LogLevel>,
        #[param(default)] target: Option<String>,
        #[param(default)] since: Option<UtcTime>,
        #[param(default)] until: Option<UtcTime>,
        #[param(default)] text: Option<String>,
        #[param(default)] limit: Option<usize>,
        #[param(default)] after_seq: Option<u64>,
    ) -> Result<Vec<LogEntry>, ActionError> {
        let limit = limit.unwrap_or(200);
        let query = LogQuery {
            level,
            target,
            since,
            until,
            text,
            limit: Some(limit),
        };
        let ring = self.logs()?.ring();
        Ok(match after_seq {
            None => query.search(ring),
            Some(after) => ring
                .since(after)
                .into_iter()
                .filter(|entry| query.matches(&entry.record))
                .take(limit)
                .collect(),
        })
    }
}

#[cfg(test)]
mod tests;
