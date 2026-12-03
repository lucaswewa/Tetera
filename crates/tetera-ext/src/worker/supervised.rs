//! A worker looked after (P2.04e, ADR-0028): started when it is first needed, kept between
//! calls, stopped when it isn't used, and stopped and started again when it goes wrong. A
//! worker that crashes or hangs costs one call, never the server.
//!
//! A thread for each extension watches the clock. It stops a worker whose call takes too long,
//! and one that nobody has called for a while.

use super::process::{Process, Worker, with_tail};
use super::{Cost, Failed, Python, PythonExtension};
use std::collections::VecDeque;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, TryLockError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use tetera_ext_sdk::owned::Data;
use tetera_store::{MadeArtifact, Maker};

/// How far back failures count.
const LATELY: Duration = Duration::from_secs(60);

/// This many failures lately is too many.
pub const TOO_MANY: usize = 3;

/// How a worker is, for the status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerState {
    /// Its extension's ID.
    pub id: String,
    /// Its process's number, if it is running.
    pub pid: Option<u32>,
    /// How often it failed in the last minute.
    pub failures: usize,
    /// Why it failed last.
    pub last: Option<String>,
    /// What its last run took.
    pub cost: Option<Cost>,
}

/// Why the watch stopped a worker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Expired {
    /// Its call took too long.
    Call,
    /// Nobody called it for a while.
    Idle,
}

/// What the watch sees.
#[derive(Debug, Default)]
struct Watch {
    process: Option<Process>,
    /// The workers of its workflows' runs.
    runs: Vec<Process>,
    /// When to stop it, and why.
    until: Option<(Instant, Expired)>,
    expired: Option<Expired>,
    closed: bool,
    failures: VecDeque<Instant>,
    last: Option<String>,
    cost: Option<Cost>,
}

impl Watch {
    /// Notes that the worker failed, and is gone.
    fn note(&mut self, why: String) {
        self.process = None;
        self.until = None;
        self.failures.push_back(Instant::now());
        // Only as many as matter.
        if self.failures.len() > TOO_MANY {
            self.failures.pop_front();
        }
        self.last = Some(why);
    }
}

type Shared = Arc<(Mutex<Watch>, Condvar)>;

/// The worker, and the shared memory it keeps.
type Slot = Arc<Mutex<Option<Worker>>>;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// An extension's worker, looked after.
#[derive(Debug)]
pub struct Supervised {
    extension: PythonExtension,
    python: Python,
    /// The worker, taken for a whole call: it serves one at a time.
    worker: Slot,
    watch: Shared,
    thread: Mutex<Option<JoinHandle<()>>>,
}

impl Supervised {
    /// The worker of `extension`, not started yet.
    pub fn new(extension: PythonExtension, python: Python) -> Self {
        Self {
            extension,
            python,
            worker: Slot::default(),
            watch: Shared::default(),
            thread: Mutex::new(None),
        }
    }

    /// Its extension.
    pub fn extension(&self) -> &PythonExtension {
        &self.extension
    }

    /// How its workers are started.
    pub(super) fn python(&self) -> &Python {
        &self.python
    }

    /// Notes a run's worker, for the server's stop. Stopped since, it is stopped at once.
    pub(super) fn run_began(&self, process: &Process) {
        let mut watch = lock(&self.watch.0);
        if watch.closed {
            process.stop();
        } else {
            watch.runs.push(process.clone());
        }
    }

    /// Forgets the run's worker numbered `pid`, if it had one.
    pub(super) fn run_ended(&self, pid: Option<u32>) {
        lock(&self.watch.0).runs.retain(|p| Some(p.pid()) != pid);
    }

    /// Whether the server is stopping.
    pub(super) fn closed(&self) -> bool {
        lock(&self.watch.0).closed
    }

    /// Runs `node` once, on a worker started if there is none. It waits for the call before it,
    /// if there is one.
    pub fn run(
        &self,
        node: &str,
        params: serde_json::Value,
        inputs: &[Data],
    ) -> Result<Vec<Data>, String> {
        Ok(self.run_making(node, params, inputs)?.0)
    }

    /// The same, with the artifacts it finished.
    pub(crate) fn run_making(
        &self,
        node: &str,
        params: serde_json::Value,
        inputs: &[Data],
    ) -> Result<(Vec<Data>, Vec<MadeArtifact>), String> {
        self.call(node, |worker| {
            let maker = self.maker(node, &params);
            let made = worker.run_making(node, params.clone(), inputs, maker)?;
            lock(&self.watch.0).cost = worker.cost();
            Ok(made)
        })
    }

    /// What makes artifacts in a run of node or workflow `id`.
    pub(super) fn maker(&self, id: &str, params: &serde_json::Value) -> Maker {
        let manifest = &self.extension.manifest;
        Maker {
            extension: Some(manifest.id.clone()),
            version: manifest.version.to_string(),
            id: id.to_owned(),
            parameters: params.clone(),
        }
    }

    /// Checks `params` for `node`, without running it.
    pub fn check(&self, node: &str, params: serde_json::Value) -> Result<(), String> {
        self.call(node, |worker| worker.check(node, params.clone()))
    }

    /// Checks `params` for `workflow`, without running it.
    pub fn check_workflow(&self, workflow: &str, params: serde_json::Value) -> Result<(), String> {
        self.call(workflow, |worker| {
            worker.check_workflow(workflow, params.clone())
        })
    }

    /// Makes a call of `node`, on a worker started if there is none.
    fn call<T>(
        &self,
        node: &str,
        ask: impl Fn(&mut Worker) -> Result<T, Failed>,
    ) -> Result<T, String> {
        let mut slot = lock(&self.worker);
        let limit = self.limit(node);
        let mut worker = match slot.take() {
            Some(worker) if self.begin(&worker, limit) => worker,
            // None yet, or one that has ended.
            _ => {
                let worker = self.start()?;
                if !self.begin(&worker, limit) {
                    return Err("the server is stopping".into());
                }
                worker
            }
        };
        let answer = ask(&mut worker);
        let expired = self.end();
        match answer {
            Ok(answer) => {
                *slot = Some(worker);
                Ok(answer)
            }
            Err(why @ (Failed::Answer { .. } | Failed::Cancelled)) => {
                *slot = Some(worker);
                Err(why.to_string())
            }
            // The worker is dropped, and so stopped: the next call starts another.
            Err(Failed::Broken(_)) if lock(&self.watch.0).closed => {
                Err("the server is stopping".into())
            }
            Err(Failed::Broken(_)) if expired == Some(Expired::Call) => {
                let s = limit.as_secs_f64();
                Err(self.failed(format!("`{node}` took longer than {s} s, and was stopped")))
            }
            Err(Failed::Broken(why)) => {
                let why = format!("its worker failed during `{node}`: {why}");
                Err(self.failed(with_tail(&self.extension.launch.log, &why)))
            }
        }
    }

    /// How long a call of `node` may take: its own limit, or the server's.
    fn limit(&self, node: &str) -> Duration {
        let described = &self.extension.description.nodes;
        described
            .iter()
            .find(|item| item.id == node)
            .and_then(|item| item.more.get("timeout_s")?.as_f64())
            .and_then(|s| Duration::try_from_secs_f64(s).ok())
            .unwrap_or(self.python.call_limit)
    }

    /// Starts a worker, seen by the watch from its first moment.
    fn start(&self) -> Result<Worker, String> {
        if lock(&self.watch.0).closed {
            return Err("the server is stopping".into());
        }
        self.start_watch();
        let launch = &self.extension.launch;
        let seen = |process: &Process| {
            let mut watch = lock(&self.watch.0);
            // Closed since: it is stopped before it has done anything.
            if watch.closed {
                process.stop();
                return;
            }
            watch.process = Some(process.clone());
            watch.until = None;
            watch.expired = None;
        };
        let started = launch.start_seen(self.python.start_limit, seen);
        match &started {
            Ok(worker) => {
                tracing::info!(extension = %launch.id, "its worker started, {}", worker.pid());
            }
            Err(_) if lock(&self.watch.0).closed => {
                return Err("the server is stopping".into());
            }
            Err(why) => {
                self.failed(why.clone());
            }
        }
        started
    }

    /// Starts a call's clock, if `worker` can still take one.
    fn begin(&self, worker: &Worker, limit: Duration) -> bool {
        let (watch, changed) = &*self.watch;
        let mut watch = lock(watch);
        if watch.closed || watch.expired.take().is_some() {
            return false;
        }
        if worker.process().ended() {
            let log = &self.extension.launch.log;
            let why = with_tail(log, "its worker was found dead, and is started again");
            tracing::warn!(extension = %self.extension.launch.id, "{why}");
            watch.note(why);
            return false;
        }
        watch.until = Some((Instant::now() + limit, Expired::Call));
        changed.notify_all();
        true
    }

    /// Stops a call's clock, and starts the idle one: whether the call had expired.
    fn end(&self) -> Option<Expired> {
        let (watch, changed) = &*self.watch;
        let mut watch = lock(watch);
        watch.until = Some((Instant::now() + self.python.idle_limit, Expired::Idle));
        changed.notify_all();
        watch.expired.take()
    }

    /// Counts a failure, and says it.
    fn failed(&self, why: String) -> String {
        tracing::warn!(extension = %self.extension.launch.id, "{why}");
        lock(&self.watch.0).note(why.clone());
        why
    }

    /// How many pieces of shared memory its worker has made.
    pub fn segments_made(&self) -> u64 {
        lock(&self.worker).as_ref().map_or(0, Worker::segments_made)
    }

    /// How it is.
    pub fn state(&self) -> WorkerState {
        let watch = lock(&self.watch.0);
        WorkerState {
            id: self.extension.launch.id.clone(),
            pid: watch.process.as_ref().map(Process::pid),
            failures: watch
                .failures
                .iter()
                .filter(|at| at.elapsed() < LATELY)
                .count(),
            last: watch.last.clone(),
            cost: watch.cost,
        }
    }

    /// Stops it for good, and its runs' workers, and frees its shared memory. A call it is in
    /// fails, and so does a run.
    pub fn stop(&self) {
        {
            let (watch, changed) = &*self.watch;
            let mut watch = lock(watch);
            watch.closed = true;
            let runs = std::mem::take(&mut watch.runs);
            for process in runs.into_iter().chain(watch.process.take()) {
                process.stop();
            }
            changed.notify_all();
        }
        if let Some(thread) = lock(&self.thread).take() {
            let _ = thread.join();
        }
        // Its call, if it was in one, has failed by now.
        drop(lock(&self.worker).take());
    }

    /// The numbers of the runs' workers.
    #[cfg(test)]
    pub(crate) fn run_pids(&self) -> Vec<u32> {
        lock(&self.watch.0).runs.iter().map(Process::pid).collect()
    }

    /// The shared memory it keeps.
    #[cfg(test)]
    pub(crate) fn memory(&self) -> Vec<std::path::PathBuf> {
        lock(&self.worker)
            .as_ref()
            .map_or_else(Vec::new, Worker::memory)
    }

    /// What the watch does after it stopped a worker.
    #[cfg(test)]
    pub(crate) fn free(&self) {
        free(&self.worker);
    }

    /// Whether the watch is kept: it isn't once nothing holds it.
    #[cfg(test)]
    pub(crate) fn watched(&self) -> std::sync::Weak<impl Sized + use<>> {
        Arc::downgrade(&self.watch)
    }

    /// Starts the watch, once.
    fn start_watch(&self) {
        let mut thread = lock(&self.thread);
        if thread.is_none() {
            let (watch, slot) = (self.watch.clone(), self.worker.clone());
            let id = self.extension.launch.id.clone();
            let started = std::thread::Builder::new()
                .name("worker-watch".into())
                .spawn(move || keep_watch(&watch, &slot, &id));
            match started {
                Ok(started) => *thread = Some(started),
                Err(e) => tracing::error!("a worker's watch can't start: {e}"),
            }
        }
    }
}

impl Drop for Supervised {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Stops the worker when its time is up, until it is closed.
fn keep_watch(shared: &Shared, slot: &Slot, id: &str) {
    let (watch, changed) = &**shared;
    let mut watch = lock(watch);
    while !watch.closed {
        let Some((until, why)) = watch.until else {
            watch = changed.wait(watch).unwrap_or_else(PoisonError::into_inner);
            continue;
        };
        let now = Instant::now();
        if now < until {
            watch = changed
                .wait_timeout(watch, until - now)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
            continue;
        }
        watch.until = None;
        watch.expired = Some(why);
        if let Some(process) = watch.process.take() {
            process.stop();
            tracing::info!(extension = id, ?why, "its worker is stopped");
        }
        // Its shared memory is freed, unless a call has the worker: that call will free it.
        drop(watch);
        free(slot);
        watch = lock(&shared.0);
    }
}

/// Frees the worker, if it has ended and no call has it.
fn free(slot: &Slot) {
    let mut slot = match slot.try_lock() {
        Ok(slot) => slot,
        Err(TryLockError::Poisoned(slot)) => slot.into_inner(),
        Err(TryLockError::WouldBlock) => return,
    };
    if slot.as_ref().is_some_and(|w| w.process().ended()) {
        *slot = None;
    }
}
