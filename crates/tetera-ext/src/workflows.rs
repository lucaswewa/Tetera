//! Workflows across the boundary (P2.06a, ADR-0029): an extension's workflow, its parameters
//! checked, run on an instrument, and cancelled.
//!
//! - **The instrument** is whatever answers the calls, an [`Instrument`]: the real one is
//!   `tetera-workflows`'. A call that uses the microscope is answered only for an extension
//!   with the `instrument` permission. Reading a saved dataset needs none (API 1.1).
//! - **Frames** it takes, or reads from datasets, are the run's memory, lent to the workflow
//!   until it releases them, or the run ends.
//! - **The GPU** is lent to a Rust workflow's run whose extension names the `gpu` permission
//!   (P3.06b), as to a node's `prepare` and `run`: its buffers are the run's, freed when it
//!   ends, and counted against the extensions' budget while they live.
//! - **In Rust or in Python:** `Calls` checks and answers each call the same way. A Rust
//!   workflow runs in the server; a Python one in a worker of its own (`worker/work.rs`).
//! - **Cancelled,** every call says so. A Rust workflow that still runs after a while is
//!   reported, as its code can't be stopped; a Python one is stopped with its worker.
//! - **A workflow's failure, or its panic,** is its run's error, never the server's.

use crate::artifacts::{Did, Making};
use crate::host::{Call, HOST};
use crate::installed::Extensions;
use crate::loader::Loaded;
use crate::worker::Supervised;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::Duration;
use tetera_core::{Error, ErrorKind, Result};
use tetera_ext_sdk::Item;
use tetera_ext_sdk::abi::{Status, Str, Value};
use tetera_ext_sdk::artifact;
use tetera_ext_sdk::instrument::{MAX_FRAMES, Request};
use tetera_ext_sdk::owned::Data;
use tetera_store::{ArtifactWriter, MadeArtifact, Maker, NewArtifact, Pixels};

/// How long a cancelled workflow has to stop before it is reported, or stopped.
pub const GRACE: Duration = Duration::from_secs(10);

/// How often a run looks whether it is cancelled, for the grace.
const LOOK: Duration = Duration::from_millis(20);

/// What answers a workflow's calls.
pub trait Instrument {
    /// Answers `request`. It is told of each frame released.
    fn ask(&mut self, request: Request) -> Result<Answer>;

    /// Keeps `made` with `dataset` if it names one (API 1.1), else with the dataset being made,
    /// or the last one finished (P2.07a′).
    fn keep(&mut self, made: MadeArtifact, dataset: Option<String>) -> Result<()> {
        let _ = dataset;
        let name = made.new.name;
        Err(Error::invalid_argument(format!(
            "there is nowhere to keep artifact {name:?}"
        )))
    }

    /// Begins `new`, a pyramid written by regions (P3.02d) or a volume (P3.07a), made by `maker`,
    /// in the store: kept with the dataset that [`keep`](Self::keep) would keep it with. Each
    /// region, or plane, is written to the store's writer as it comes.
    fn begin(
        &mut self,
        new: NewArtifact,
        maker: Maker,
        dataset: Option<String>,
    ) -> Result<ArtifactWriter> {
        let _ = (maker, dataset);
        Err(Error::invalid_argument(format!(
            "there is nowhere to keep artifact {:?}",
            new.name
        )))
    }
}

/// An answer: what it says, as the SDK reads it, and the frame a snap took.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    /// What it says.
    pub json: serde_json::Value,
    /// The frame, its number the answer's `frame`.
    pub frame: Option<Data>,
}

impl Answer {
    /// An answer of `what`, without a frame.
    pub fn of(what: &impl serde::Serialize) -> Result<Self> {
        let json = serde_json::to_value(what)
            .map_err(|e| Error::internal(format!("an answer that isn't JSON: {e}")))?;
        Ok(Self { json, frame: None })
    }

    /// The same answer, lending a copy of `value`, a frame or an image on the host.
    pub fn lending(mut self, value: &tetera_pipeline::Value) -> Result<Self> {
        self.frame = Some(crate::nodes::to_data(value).map_err(Error::internal)?);
        Ok(self)
    }
}

/// What a run is given.
pub struct Run<'a> {
    /// What answers its calls: those that use the microscope only if its extension has the
    /// permission.
    pub instrument: &'a mut dyn Instrument,
    /// Whether it is cancelled.
    pub cancelled: &'a (dyn Fn() -> bool + Sync),
    /// Called once, if it still runs `grace` after it was cancelled and can't be stopped. A
    /// Python workflow is stopped then, and its error says so.
    pub overdue: &'a (dyn Fn() + Sync),
    /// How long it has to stop: [`GRACE`].
    pub grace: Duration,
}

/// A run's calls, as every workflow makes them: allowed or refused, answered, and their frames
/// lent, each as an `F`, until it is released or the run ends.
pub(crate) struct Calls<'a, F> {
    /// What answers them.
    instrument: &'a mut dyn Instrument,
    /// Whether the extension has the `instrument` permission, for the calls that use it.
    lent: bool,
    cancelled: &'a (dyn Fn() -> bool + Sync),
    /// Whether the workflow was told that it is cancelled.
    pub(crate) told: bool,
    frames: BTreeMap<u64, F>,
}

impl<F> std::fmt::Debug for Calls<'_, F> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Calls")
            .field("told", &self.told)
            .field("frames", &self.frames.keys())
            .finish_non_exhaustive()
    }
}

impl<'a, F> Calls<'a, F> {
    pub(crate) fn new(
        instrument: &'a mut dyn Instrument,
        lent: bool,
        cancelled: &'a (dyn Fn() -> bool + Sync),
    ) -> Self {
        Self {
            instrument,
            lent,
            cancelled,
            told: false,
            frames: BTreeMap::new(),
        }
    }

    /// Answers `request`: what is said, and a snap's frame, which `lend` makes one to keep, and
    /// one to give to the workflow.
    pub(crate) fn ask<L>(
        &mut self,
        request: serde_json::Result<Request>,
        lend: impl FnOnce(Data) -> std::result::Result<(F, L), String>,
    ) -> Result<(serde_json::Value, Option<L>)> {
        let request = request.map_err(|e| {
            Error::invalid_argument(format!("a call the instrument doesn't have: {e}"))
        })?;
        let answered = self.answer(request, lend);
        self.told |= matches!(&answered, Err(e) if e.kind() == ErrorKind::Cancelled);
        answered
    }

    /// Whether the run goes on: not, once it is cancelled.
    pub(crate) fn goes_on(&mut self) -> Result<()> {
        if (self.cancelled)() {
            self.told = true;
            return Err(Error::cancelled("the run was cancelled"));
        }
        Ok(())
    }

    /// Does an artifact's `request` on `making`: its id. One finished is kept at once.
    pub(crate) fn artifact(
        &mut self,
        making: &mut Making,
        request: serde_json::Result<artifact::Request>,
        pixels: Option<Pixels>,
    ) -> Result<String> {
        // One is dropped even when it is cancelled.
        if !matches!(request, Ok(artifact::Request::Drop { .. })) {
            self.goes_on()?;
        }
        match making.ask(request, pixels)? {
            Did::To(id) => Ok(id),
            Did::Finished(made, dataset) => {
                let id = made.id.clone();
                self.instrument.keep(*made, dataset).map(|()| id)
            }
            Did::Begins(new, dataset) => {
                let maker = making.maker().clone();
                let writer = self.instrument.begin(*new, maker, dataset)?;
                Ok(making.hold(writer))
            }
        }
    }

    fn answer<L>(
        &mut self,
        request: Request,
        lend: impl FnOnce(Data) -> std::result::Result<(F, L), String>,
    ) -> Result<(serde_json::Value, Option<L>)> {
        if request.uses_instrument() && !self.lent {
            return Err(not_lent());
        }
        if let Request::Release { frame } = request {
            self.frames
                .remove(&frame)
                .ok_or_else(|| Error::not_found(format!("there is no frame {frame}")))?;
            // Freed even when it is cancelled.
            return Ok((self.instrument.ask(request)?.json, None));
        }
        if (self.cancelled)() {
            return Err(Error::cancelled("the run was cancelled"));
        }
        let lends = matches!(request, Request::Snap(_) | Request::ReadFrame { .. });
        if lends && self.frames.len() >= MAX_FRAMES {
            return Err(Error::busy(format!(
                "{MAX_FRAMES} frames are lent already: drop one before taking another"
            )));
        }
        let Answer { json, frame } = self.instrument.ask(request)?;
        if !lends {
            return Ok((json, None));
        }
        let no_frame = || Error::internal("the instrument took no frame");
        let frame = frame.ok_or_else(no_frame)?;
        let number = json["frame"].as_u64().ok_or_else(no_frame)?;
        if matches!(frame, Data::Scalar(_) | Data::Table(_)) {
            return Err(no_frame());
        }
        let (kept, lent) = lend(frame).map_err(Error::internal)?;
        self.frames.insert(number, kept);
        Ok((json, Some(lent)))
    }
}

fn not_lent() -> Error {
    Error::invalid_argument(
        "the instrument isn't lent: the manifest doesn't name the `instrument` permission",
    )
}

/// A Rust workflow's run, as the host's functions see it.
#[derive(Debug)]
pub(crate) struct Work<'a> {
    calls: Calls<'a, Data>,
    making: Making,
    /// The last answer, lent until the next call.
    reply: String,
    /// Its result, as it gave it.
    pub(crate) result: Option<String>,
}

impl<'a> Work<'a> {
    pub(crate) fn new(
        instrument: &'a mut dyn Instrument,
        lent: bool,
        cancelled: &'a (dyn Fn() -> bool + Sync),
        maker: Maker,
    ) -> Self {
        let mut making = Making::new(maker);
        making.workflow = true;
        Self {
            calls: Calls::new(instrument, lent, cancelled),
            making,
            reply: String::new(),
            result: None,
        }
    }

    /// Does an artifact's `request`: its id. One finished is kept at once.
    pub(crate) fn artifact(
        &mut self,
        request: serde_json::Result<artifact::Request>,
        pixels: Option<Pixels>,
    ) -> Result<String> {
        self.calls.artifact(&mut self.making, request, pixels)
    }

    /// Answers `request`: how it went, what is said, kept until the next, and the frame lent.
    pub(crate) fn answer(&mut self, request: Option<&str>) -> (Status, &str, Value) {
        let answered = request
            .ok_or_else(|| Error::invalid_argument("a request that isn't UTF-8"))
            .and_then(|request| {
                self.calls.ask(serde_json::from_str(request), |frame| {
                    let lent = frame.lend(&mut Vec::new())?;
                    // Its samples stay where `lent` points: moving their owner doesn't move
                    // them.
                    Ok((frame, lent))
                })
            });
        match answered {
            Ok((json, frame)) => {
                self.reply = json.to_string();
                (Status::OK, &self.reply, frame.unwrap_or(Value::NONE))
            }
            Err(e) if e.kind() == ErrorKind::Cancelled => {
                self.reply.clear();
                (Status::CANCELLED, "", Value::NONE)
            }
            Err(e) => {
                self.reply = e.message().to_owned();
                (Status::FAILED, &self.reply, Value::NONE)
            }
        }
    }
}

impl Loaded {
    /// Whether workflow `workflow` can run with its parameters: or why not.
    pub fn check_workflow(&self, workflow: &str, params: &serde_json::Value) -> Result<()> {
        self.has(workflow)?;
        let mut call = Call::to(&self.id);
        let params = params.to_string();
        // SAFETY: the host's table is static, and the call and the texts outlive the call to
        // `check`.
        let status =
            unsafe { (self.table().check)(&HOST, call.ctx(), Str::of(workflow), Str::of(&params)) };
        match status {
            Status::OK => Ok(()),
            Status::FAILED => Err(Error::invalid_argument(format!(
                "`{workflow}`: {}",
                call.why()
            ))),
            _ => Err(self.wrong(workflow, "check", status, &call)),
        }
    }

    /// Runs workflow `workflow` with its parameters: its result. Cancelled, the error's kind
    /// says so.
    pub fn run_workflow(
        &self,
        workflow: &str,
        params: &serde_json::Value,
        run: Run<'_>,
    ) -> Result<serde_json::Value> {
        self.has(workflow)?;
        let Run {
            instrument,
            cancelled,
            overdue,
            grace,
        } = run;
        let mut call = Call::to(&self.id);
        // The GPU, for the whole run, to an extension whose manifest names `gpu` (P3.06b): its
        // buffers are the call's, freed when the run ends, cancelled or not.
        call.gpu = Some(self.gpu.clone());
        let maker = Maker {
            extension: Some(self.id.clone()),
            version: self.version.clone(),
            id: workflow.to_owned(),
            parameters: params.clone(),
        };
        call.work = Some(Work::new(instrument, self.instrument, cancelled, maker));
        let params = params.to_string();
        let status = watched(cancelled, overdue, grace, || {
            // SAFETY: the host's table is static, and the call and the texts outlive the call
            // to `work`.
            unsafe { (self.table().work)(&HOST, call.ctx(), Str::of(workflow), Str::of(&params)) }
        });
        let work = call.work.take().expect("given above");
        match status {
            Status::OK if work.calls.told => Err(stopped(workflow)),
            Status::OK => {
                let json = work.result.ok_or_else(|| {
                    Error::internal(format!("`{workflow}` ended without a result"))
                })?;
                serde_json::from_str(&json)
                    .map_err(|e| Error::internal(format!("`{workflow}`: its result: {e}")))
            }
            Status::CANCELLED if work.calls.told => Err(stopped(workflow)),
            Status::CANCELLED => Err(fibbed(workflow)),
            Status::FAILED => Err(Error::internal(format!(
                "`{workflow}` failed: {}",
                call.why()
            ))),
            _ => Err(self.wrong(workflow, "work", status, &call)),
        }
    }

    fn has(&self, workflow: &str) -> Result<()> {
        // Asked first: an older library's table has no `check` and no `work`.
        if self.description.workflows.iter().any(|w| w.id == workflow) {
            return Ok(());
        }
        let id = &self.id;
        Err(Error::not_found(format!(
            "{id} gives no workflow `{workflow}`"
        )))
    }

    /// Why `function` ended as it shouldn't.
    fn wrong(&self, workflow: &str, function: &str, status: Status, call: &Call<'_>) -> Error {
        Error::internal(match status {
            Status::PANICKED => format!("`{workflow}` panicked: {}", call.why()),
            Status(other) => {
                format!(
                    "`{workflow}`: its `{function}` answered {other}, which ABI 1 doesn't give it"
                )
            }
        })
    }
}

/// The error of a run that was cancelled.
pub(crate) fn stopped(workflow: &str) -> Error {
    Error::cancelled(format!("`{workflow}` was cancelled"))
}

/// The error of a run that says it was cancelled, when it wasn't.
pub(crate) fn fibbed(workflow: &str) -> Error {
    Error::internal(format!("`{workflow}` says it was cancelled, and it wasn't"))
}

/// Does `work`, a run's. If it still goes on `grace` after it was cancelled, `overdue` is called.
pub(crate) fn watched<T>(
    cancelled: &(dyn Fn() -> bool + Sync),
    overdue: &(dyn Fn() + Sync),
    grace: Duration,
    work: impl FnOnce() -> T,
) -> T {
    std::thread::scope(|s| {
        let (ends, ended) = channel::<()>();
        let watch = std::thread::Builder::new().name("workflow-watch".into());
        let watched = watch.spawn_scoped(s, move || {
            if still_runs(&ended, cancelled, grace) {
                overdue();
            }
        });
        if let Err(e) = watched {
            tracing::error!("a workflow's watch can't start: {e}");
        }
        let done = work();
        drop(ends);
        done
    })
}

/// Waits for the run to end, which `ended` hears: whether it still runs `grace` after it was
/// cancelled.
fn still_runs(ended: &Receiver<()>, cancelled: &dyn Fn() -> bool, grace: Duration) -> bool {
    let timed_out = |wait| ended.recv_timeout(wait) == Err(RecvTimeoutError::Timeout);
    while timed_out(LOOK) {
        if cancelled() {
            return timed_out(grace);
        }
    }
    false
}

/// An extension's workflow, as the catalogue says it.
#[derive(Debug, Clone)]
pub struct ExtensionWorkflow {
    /// Its ID.
    pub id: String,
    /// What it does.
    pub summary: String,
    /// Its parameters' JSON Schema.
    pub parameters: serde_json::Value,
    from: Source,
}

/// The extension a workflow is from.
#[derive(Debug, Clone)]
enum Source {
    Rust(Loaded),
    Python(Arc<Supervised>),
}

impl Source {
    fn id(&self) -> &str {
        match self {
            Self::Rust(loaded) => &loaded.id,
            Self::Python(worker) => &worker.extension().manifest.id,
        }
    }

    fn workflows(&self) -> &[Item] {
        match self {
            Self::Rust(loaded) => &loaded.description.workflows,
            Self::Python(worker) => &worker.extension().description.workflows,
        }
    }
}

impl ExtensionWorkflow {
    /// The workflow `item` describes: or why it can't be one.
    fn new(from: &Source, item: &Item) -> std::result::Result<Self, String> {
        let id = &item.id;
        let summary = item.more.get("summary").and_then(|s| s.as_str());
        let parameters = item.more.get("parameters").filter(|p| p.is_object());
        match (summary.filter(|s| !s.trim().is_empty()), parameters) {
            (Some(summary), Some(parameters)) => Ok(Self {
                id: id.clone(),
                summary: summary.to_owned(),
                parameters: parameters.clone(),
                from: from.clone(),
            }),
            (None, _) => Err(format!("workflow `{id}` has no summary")),
            (_, None) => Err(format!("workflow `{id}` has no schema for its parameters")),
        }
    }

    /// The extension it is from.
    pub fn extension(&self) -> &str {
        self.from.id()
    }

    /// That extension's version.
    pub fn version(&self) -> String {
        match &self.from {
            Source::Rust(loaded) => loaded.version.clone(),
            Source::Python(worker) => worker.extension().manifest.version.to_string(),
        }
    }

    /// Whether its extension has the `instrument` permission, and so may use the microscope:
    /// if not, it runs as a compute job, beside the microscope's (API 1.1).
    pub fn uses_instrument(&self) -> bool {
        match &self.from {
            Source::Rust(loaded) => loaded.instrument,
            Source::Python(worker) => worker.extension().instrument(),
        }
    }

    /// Whether it can run with `params`: or why not.
    pub fn check(&self, params: &serde_json::Value) -> Result<()> {
        match &self.from {
            Source::Rust(loaded) => loaded.check_workflow(&self.id, params),
            Source::Python(worker) => worker
                .check_workflow(&self.id, params.clone())
                .map_err(|why| Error::invalid_argument(format!("`{}`: {why}", self.id))),
        }
    }

    /// Runs it with `params`: its result.
    pub fn run(&self, params: &serde_json::Value, run: Run<'_>) -> Result<serde_json::Value> {
        match &self.from {
            Source::Rust(loaded) => loaded.run_workflow(&self.id, params, run),
            Source::Python(worker) => worker.work(&self.id, params, run),
        }
    }
}

impl Extensions {
    /// Finds each loaded extension's workflows, Rust's and then Python's. An extension whose
    /// workflow isn't sound, or has another's ID, is refused whole. It goes before
    /// `register_nodes`, so that a refused extension's nodes aren't registered.
    pub fn register_workflows(&mut self) -> &[ExtensionWorkflow] {
        let rust = self.loaded.iter().cloned().map(Source::Rust);
        let python = self.python.iter().cloned().map(Source::Python);
        for from in rust.chain(python).collect::<Vec<_>>() {
            let found = from
                .workflows()
                .iter()
                .map(|item| match self.workflow(&item.id) {
                    Ok(other) => Err(format!(
                        "workflow `{}` is {}'s already",
                        item.id,
                        other.extension()
                    )),
                    Err(_) => ExtensionWorkflow::new(&from, item),
                })
                .collect::<std::result::Result<Vec<_>, String>>();
            match found {
                Ok(found) => self.workflows.extend(found),
                Err(why) => self.refuse(from.id(), why),
            }
        }
        &self.workflows
    }

    /// The extensions' workflows.
    pub fn workflows(&self) -> &[ExtensionWorkflow] {
        &self.workflows
    }

    /// Workflow `id`.
    pub fn workflow(&self, id: &str) -> Result<&ExtensionWorkflow> {
        self.workflows
            .iter()
            .find(|w| w.id == id)
            .ok_or_else(|| Error::not_found(format!("there is no workflow `{id}`")))
    }
}
