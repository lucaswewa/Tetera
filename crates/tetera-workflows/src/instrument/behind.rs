//! A workflow's dataset, written behind its run (P3.04a, ADR-0029): each frame added goes to a
//! thread of its own, so that its write overlaps the next move and frame, as the stock scan's
//! does (ADR-0022).
//!
//! - **`add` returns once the frame is queued.** It waits only while [`DEPTH`] frames are
//!   already waiting.
//! - **A write that fails ends the writing.** It is said at the next `add`, or at the finish.
//!   The dataset is cleared, with the frames written before it, as a scan's is.
//! - **The finish waits for every frame,** then finishes the dataset.

use std::sync::mpsc::{SyncSender, sync_channel};
use std::thread::JoinHandle;
use tetera_core::frame::meta::FrameMeta;
use tetera_core::{Error, Result};
use tetera_store::{DatasetWriter, Samples};

/// How many frames may wait to be written, besides the one being written.
pub(crate) const DEPTH: usize = 2;

/// A frame to write: its samples, its metadata, and its name.
pub(crate) type Item = (Samples, FrameMeta, Option<String>);

/// What writes the frames, one after another: a dataset, or a test's.
pub(crate) trait Sink: Send + 'static {
    /// Writes the next.
    fn write(&mut self, item: Item) -> Result<()>;
}

impl Sink for DatasetWriter {
    fn write(&mut self, (samples, meta, name): Item) -> Result<()> {
        self.append_named(samples, meta, name)
    }
}

/// A dataset being written behind the run.
pub(crate) struct Behind<S: Sink = DatasetWriter> {
    /// Its ID.
    id: String,
    /// How many frames it takes.
    room: u64,
    /// How many have been added.
    added: u64,
    /// Where they go.
    queue: Option<SyncSender<Item>>,
    /// The thread writing them: the sink once all are written, or the write that failed.
    writing: Option<JoinHandle<Result<S>>>,
}

impl<S: Sink> Behind<S> {
    /// Dataset `id`, of `room` frames, written to `sink` by a thread of its own.
    pub(crate) fn start(id: &str, room: u64, sink: S) -> Result<Self> {
        let (queue, frames) = sync_channel::<Item>(DEPTH);
        let named = id.to_owned();
        let writing = std::thread::Builder::new()
            .name("workflow writer".into())
            .spawn(move || {
                let mut sink = sink;
                for (k, item) in frames.into_iter().enumerate() {
                    sink.write(item).map_err(|e| {
                        let why = format!("frame {k} of dataset {named} wasn't written: {e}");
                        Error::new(e.kind(), why)
                    })?;
                }
                Ok(sink)
            })
            .map_err(|e| Error::internal(format!("dataset {id}'s writer won't start: {e}")))?;
        Ok(Self {
            id: id.to_owned(),
            room,
            added: 0,
            queue: Some(queue),
            writing: Some(writing),
        })
    }

    /// Its ID.
    pub(crate) fn id(&self) -> &str {
        &self.id
    }

    /// How many frames have been added.
    pub(crate) fn added(&self) -> u64 {
        self.added
    }

    /// Whether its writing has ended, a write having failed.
    pub(crate) fn ended(&self) -> bool {
        self.writing.is_none()
    }

    /// Whether its writing has stopped, a write having failed, though not yet said.
    #[cfg(test)]
    pub(crate) fn stopped(&self) -> bool {
        self.writing.as_ref().is_none_or(JoinHandle::is_finished)
    }

    /// Queues `item`: how many frames have been added. A write that failed is said now, and
    /// the writing has then ended.
    pub(crate) fn add(&mut self, item: Item) -> Result<u64> {
        if self.added >= self.room {
            return Err(Error::invalid_argument(format!(
                "dataset {} holds {} frames",
                self.id, self.room
            )));
        }
        // A writer that stopped has let go of the queue, so a frame can't be sent to it.
        let queued = self.queue.as_ref().is_some_and(|q| q.send(item).is_ok());
        if !queued {
            return Err(self.failed());
        }
        self.added += 1;
        Ok(self.added)
    }

    /// The sink, once every frame added is written: or the write that failed.
    pub(crate) fn written(mut self) -> Result<S> {
        self.queue = None;
        self.join()
    }

    /// The writing's end.
    fn join(&mut self) -> Result<S> {
        let id = &self.id;
        let writing = self
            .writing
            .take()
            .ok_or_else(|| Error::internal(format!("dataset {id}'s writing has ended")))?;
        writing
            .join()
            .map_err(|_| Error::internal(format!("dataset {id}'s writer panicked")))?
    }

    /// Why the writing stopped.
    fn failed(&mut self) -> Error {
        self.queue = None;
        match self.join() {
            Err(e) => e,
            Ok(_) => Error::internal(format!("dataset {}'s writer stopped", self.id)),
        }
    }
}

impl<S: Sink> Drop for Behind<S> {
    /// Unfinished, its writing ends before the run does: the frames queued are written, and
    /// the dataset is then cleared with them.
    fn drop(&mut self) {
        self.queue = None;
        if let Some(writing) = self.writing.take() {
            let _ = writing.join();
        }
    }
}

#[cfg(test)]
mod tests;
