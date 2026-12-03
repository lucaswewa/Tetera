//! A worker: a Python process that runs one extension's nodes, one call at a time, or one of its
//! workflows.
//!
//! What it prints goes to a file of its own. If it can't start, the error ends with that
//! file's last lines, so that its author sees the Python error.

use super::{Body, Channel, Cost, Failed, Hello};
use crate::loader::check_names;
use crate::manifest::Manifest;
use crate::nodes::descriptor;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use tetera_ext_sdk::owned::Data;
use tetera_ext_sdk::{Description, Stop};
use tetera_store::{MadeArtifact, Maker};

/// The most of its output shown in an error, in lines and in bytes.
const TAIL_LINES: usize = 12;
const TAIL_BYTES: usize = 4096;

/// How to start a worker.
#[derive(Debug, Clone)]
pub struct Launch {
    /// The extension's ID, for the log.
    pub id: String,
    /// Its Python.
    pub python: PathBuf,
    /// The folder its module is in, which it runs in.
    pub folder: PathBuf,
    /// Its module.
    pub entry: String,
    /// The folder the SDK was written into ([`super::sdk::write`]).
    pub sdk: PathBuf,
    /// The file for what it prints.
    pub log: PathBuf,
}

impl Launch {
    /// Starts it, and waits for its first message, `limit` at most.
    pub fn start(&self, limit: Duration) -> Result<Worker, String> {
        self.start_seen(limit, |_| {})
    }

    /// The same, its process shown to `seen` as soon as there is one.
    pub(crate) fn start_seen(
        &self,
        limit: Duration,
        seen: impl FnOnce(&Process),
    ) -> Result<Worker, String> {
        let log = || File::create(&self.log).and_then(|f| Ok((f.try_clone()?, f)));
        let (out, err) = log().map_err(|e| {
            format!(
                "its output's file {} can't be made: {e}",
                self.log.display()
            )
        })?;
        let mut command = Command::new(&self.python);
        command
            // Its folder isn't put before the SDK, whose name a module there could take.
            .args(["-P", "-m", "tetera_ext.worker", &self.entry])
            .current_dir(&self.folder)
            .env("PYTHONPATH", &self.sdk)
            .env("PYTHONNOUSERSITE", "1")
            .env("PYTHONDONTWRITEBYTECODE", "1")
            .env("PYTHONUNBUFFERED", "1")
            .env_remove("PYTHONHOME")
            .env_remove("VIRTUAL_ENV")
            .stdin(Stdio::null())
            .stdout(out)
            .stderr(err);
        let (child, mut channel) = Channel::spawn(command)
            .map_err(|e| format!("its Python, {}, didn't start: {e}", self.python.display()))?;
        // Stopped if it isn't welcomed.
        let child = Running(Process(Arc::new(Mutex::new(child))));
        seen(&child.0);
        channel
            .set_timeout(Some(limit))
            .map_err(|e| e.to_string())
            .and_then(|()| channel.welcome().map_err(|e| e.to_string()))
            .map_err(|why| with_tail(&self.log, &format!("its worker didn't start: {why}")))
            .map(|hello| Worker {
                launch: self.clone(),
                child,
                channel,
                hello,
            })
    }
}

/// A worker's process: it can be stopped while its worker is in the middle of a call.
#[derive(Debug, Clone)]
pub(crate) struct Process(Arc<Mutex<Child>>);

impl Process {
    /// Stops it. It may be in the middle of anything, and keeps nothing: killed, it just ends.
    pub(crate) fn stop(&self) {
        let mut child = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let _ = child.kill();
        let _ = child.wait();
    }

    /// Whether it has ended.
    pub(crate) fn ended(&self) -> bool {
        let mut child = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        !matches!(child.try_wait(), Ok(None))
    }

    /// Its number.
    pub(crate) fn pid(&self) -> u32 {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).id()
    }
}

/// A process, stopped when this drops.
#[derive(Debug)]
struct Running(Process);

impl Drop for Running {
    fn drop(&mut self) {
        self.0.stop();
    }
}

/// A worker that is running. It is stopped when this drops.
#[derive(Debug)]
pub struct Worker {
    launch: Launch,
    child: Running,
    channel: Channel,
    hello: Hello,
}

impl Worker {
    /// What it said of itself.
    pub fn hello(&self) -> &Hello {
        &self.hello
    }

    /// Its process's number.
    pub fn pid(&self) -> u32 {
        self.child.0.pid()
    }

    /// Its process.
    pub(crate) fn process(&self) -> &Process {
        &self.child.0
    }

    /// How long one message may keep it waiting. No limit if `None`.
    pub fn set_timeout(&self, limit: Option<Duration>) -> std::io::Result<()> {
        self.channel.set_timeout(limit)
    }

    /// From now on it is pinged, as [`Channel::set_pings`] says.
    pub fn set_pings(&mut self, quiet: Duration, limit: Duration) -> std::io::Result<()> {
        self.channel.set_pings(quiet, limit)
    }

    /// Its nodes and workflows, which must be just those that `manifest` provides, its nodes
    /// ones the pipeline can take.
    pub fn describe(&mut self, manifest: &Manifest) -> Result<Description, String> {
        let answer = self
            .channel
            .ask(Body::Describe, |_| Err("not while it describes".into()))
            .map_err(|why| with_tail(&self.launch.log, &why.to_string()))?;
        let description: Description = serde_json::from_value(answer)
            .map_err(|e| format!("its description can't be read: {e}"))?;
        check(&description, manifest)?;
        Ok(description)
    }

    /// Checks `params` for `node`, without running it.
    pub fn check(&mut self, node: &str, params: serde_json::Value) -> Result<(), Failed> {
        self.channel.check(node, params)
    }

    /// What the last run that succeeded took.
    pub fn cost(&self) -> Option<Cost> {
        self.channel.cost()
    }

    /// How many pieces of shared memory it has made.
    pub fn segments_made(&self) -> u64 {
        self.channel.segments_made()
    }

    /// The shared memory it keeps.
    #[cfg(test)]
    pub(crate) fn memory(&self) -> Vec<PathBuf> {
        self.channel.memory()
    }

    /// Runs `node` once. A Python error's traceback goes to the log.
    pub fn run(
        &mut self,
        node: &str,
        params: serde_json::Value,
        inputs: &[Data],
    ) -> Result<Vec<Data>, Failed> {
        let ran = self.channel.run(node, params, inputs);
        self.log("node", node, ran)
    }

    /// The same, with the artifacts it finished, made by `maker`.
    pub(crate) fn run_making(
        &mut self,
        node: &str,
        params: serde_json::Value,
        inputs: &[Data],
        maker: Maker,
    ) -> Result<(Vec<Data>, Vec<MadeArtifact>), Failed> {
        let ran = self.channel.run_making(node, params, inputs, maker);
        self.log("node", node, ran)
    }

    /// Checks `params` for `workflow`, without running it.
    pub fn check_workflow(
        &mut self,
        workflow: &str,
        params: serde_json::Value,
    ) -> Result<(), Failed> {
        self.channel.check_workflow(workflow, params)
    }

    /// Runs `workflow`: its result. Each call it makes of the instrument, or about an artifact,
    /// is `theirs` to answer. A Python error's traceback goes to the log.
    pub fn work(
        &mut self,
        workflow: &str,
        params: serde_json::Value,
        theirs: impl FnMut(Body) -> Result<serde_json::Value, Stop>,
    ) -> Result<serde_json::Value, Failed> {
        let ran = self.channel.work(workflow, params, theirs);
        self.log("workflow", workflow, ran)
    }

    /// `ran`, its traceback logged if it has one.
    fn log<T>(&self, what: &str, id: &str, ran: Result<T, Failed>) -> Result<T, Failed> {
        if let Err(Failed::Answer { message, trace }) = &ran
            && !trace.is_empty()
        {
            tracing::warn!(
                extension = %self.launch.id,
                "{what} `{id}` failed: {message}\n{trace}"
            );
        }
        ran
    }
}

/// Whether `description` is what `manifest` provides, its nodes ones the pipeline takes from a
/// Python extension.
pub(crate) fn check(description: &Description, manifest: &Manifest) -> Result<(), String> {
    check_names(description, manifest)?;
    for item in &description.nodes {
        if descriptor(item)?.backends.cuda {
            return Err(format!(
                "node `{}` runs on the GPU: a Python node runs on the CPU",
                item.id
            ));
        }
    }
    Ok(())
}

/// `why`, and the last lines of the file `log`.
pub(crate) fn with_tail(log: &Path, why: &str) -> String {
    match tail(log) {
        Some(tail) => format!("{why}. The last it printed:\n{tail}"),
        None => why.to_owned(),
    }
}

/// The last lines of the file at `path`, if it holds any.
fn tail(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let text = String::from_utf8_lossy(&bytes[bytes.len().saturating_sub(TAIL_BYTES)..]);
    let lines: Vec<&str> = text.trim().lines().collect();
    let last = lines[lines.len().saturating_sub(TAIL_LINES)..].join("\n");
    (!last.is_empty()).then_some(last)
}
