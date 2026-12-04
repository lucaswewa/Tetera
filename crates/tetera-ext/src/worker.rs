//! The messages between the server and a Python worker (P2.04b, ADR-0028).
//!
//! - [`message`]: what each side says, as JSON, and a step's values in it.
//! - [`frames`]: frames put into shared memory and taken out, so that a message carries only
//!   the name of the memory.
//! - [`channel`]: the socket the messages go over, and a question with its answer.
//! - [`process`]: a worker started, its nodes described and run (P2.04c); [`sdk`]: the Python
//!   SDK it runs with.
//! - [`environment`]: its own Python and libraries, made at install; [`installed`]: an installed
//!   Python extension (P2.04d).
//! - [`supervised`]: a worker looked after (P2.04e).
//! - `work`: a workflow's run, on a worker of its own (P2.06b).
//! - `drafts`: a worker's artifacts (P2.07a″).

pub mod channel;
pub(crate) mod drafts;
pub mod environment;
pub mod frames;
pub mod installed;
pub mod message;
pub mod process;
pub mod sdk;
pub mod supervised;
pub(crate) mod work;

pub use channel::{Broken, Channel, Failed, MAX_MESSAGE};
pub(crate) use drafts::Drafts;
pub use environment::{Python, PythonOptions};
pub use frames::{Outputs, Pool, Sent};
pub use installed::PythonExtension;
pub(crate) use installed::{prepare, read, write_sdk};
pub use message::{Body, Frame, MemoryFor, Message, PROTOCOL, Sample, Value};
pub use process::{Launch, Worker};
pub use supervised::{Supervised, TOO_MANY, WorkerState};

use serde::Deserialize;
use std::time::{Duration, Instant};
use tetera_ext_sdk::Stop;
use tetera_ext_sdk::owned::Data;
use tetera_store::{MadeArtifact, Maker};

/// What a worker said of itself when it started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hello {
    /// Its SDK's version.
    pub sdk: String,
    /// Its Python's version.
    pub python: String,
}

/// A run's answer.
#[derive(Deserialize)]
struct Ran {
    outputs: Vec<Value>,
    /// How long the node itself took.
    #[serde(default)]
    work_ms: f64,
}

impl Channel {
    /// Waits for the worker's first message, and answers it. A worker that speaks another
    /// version of the protocol is told so, and the channel is of no more use.
    pub fn welcome(&mut self) -> Result<Hello, Broken> {
        let Message { id, body } = self.receive()?;
        let Body::Hello {
            protocol,
            sdk,
            python,
        } = body
        else {
            return Err(Broken::Protocol(format!(
                "its first message is `{}`, not `hello`",
                body.name()
            )));
        };
        if protocol != PROTOCOL {
            let why = format!("it speaks version {protocol}, and this Tetera {PROTOCOL}");
            self.answer(id, Err(why.clone().into()))?;
            return Err(Broken::Protocol(why));
        }
        self.answer(id, Ok(serde_json::Value::Null))?;
        Ok(Hello { sdk, python })
    }

    /// Runs `node` once on `inputs`: its outputs, in order. The frames of both go through
    /// shared memory, which is kept for the next run. Its artifacts are checked, and dropped.
    pub fn run(
        &mut self,
        node: &str,
        params: serde_json::Value,
        inputs: &[Data],
    ) -> Result<Vec<Data>, Failed> {
        let nobody = Maker {
            extension: None,
            version: String::new(),
            id: node.to_owned(),
            parameters: serde_json::Value::Null,
        };
        Ok(self.run_making(node, params, inputs, nobody)?.0)
    }

    /// The same, with the artifacts it finished, made by `maker`.
    pub(crate) fn run_making(
        &mut self,
        node: &str,
        params: serde_json::Value,
        inputs: &[Data],
        maker: Maker,
    ) -> Result<(Vec<Data>, Vec<MadeArtifact>), Failed> {
        let start = Instant::now();
        let mut pool = std::mem::take(&mut self.pool);
        let mut sent = Vec::with_capacity(inputs.len());
        let mut outputs = Outputs::default();
        let mut drafts = Drafts::new(maker);
        let kept = (&mut sent, &mut outputs, &mut drafts);
        let ran = self.run_with(&mut pool, kept, node, params, inputs);
        for segment in sent.into_iter().filter_map(|s| s.segment) {
            pool.give(segment);
        }
        outputs.give(&mut pool);
        let artifacts = drafts.end(&mut pool);
        self.pool = pool;
        let (made, work) = ran?;
        self.cost = Some(Cost {
            whole: start.elapsed(),
            work,
        });
        Ok((made, artifacts))
    }

    fn run_with(
        &mut self,
        pool: &mut Pool,
        (sent, outputs, drafts): (&mut Vec<Sent>, &mut Outputs, &mut Drafts),
        node: &str,
        params: serde_json::Value,
        inputs: &[Data],
    ) -> Result<(Vec<Data>, Duration), Failed> {
        let failed = |message: String| Failed::Answer {
            message,
            trace: String::new(),
        };
        for (i, data) in inputs.iter().enumerate() {
            let one = Sent::new(data, pool).map_err(|why| failed(format!("input {i}: {why}")))?;
            sent.push(one);
        }
        let question = Body::Run {
            node: node.to_owned(),
            params,
            inputs: sent.iter().map(|s| s.value.clone()).collect(),
        };
        let answer = self.ask(question, |theirs| match theirs {
            Body::Output { index, frame } => Ok(outputs.make(index, frame, pool)?.into()),
            Body::Memory { artifact, of } => {
                Ok(drafts.make(artifact, of, pool).map_err(said)?.into())
            }
            Body::Artifact { request } => Ok(drafts.ask(request, pool).map_err(said)?.into()),
            other => Err(format!("a run can't ask `{}`", other.name()).into()),
        })?;
        let ran: Ran = serde_json::from_value(answer)
            .map_err(|e| failed(format!("its outputs can't be read: {e}")))?;
        let work = Duration::try_from_secs_f64(ran.work_ms / 1e3).unwrap_or_default();
        Ok((outputs.take(ran.outputs).map_err(failed)?, work))
    }

    /// Checks `params` for `node`, without running it.
    pub fn check(&mut self, node: &str, params: serde_json::Value) -> Result<(), Failed> {
        let node = node.to_owned();
        let none = |_| Err("not while it checks parameters".into());
        self.ask(Body::Check { node, params }, none).map(|_| ())
    }

    /// Checks `params` for `workflow`, without running it.
    pub fn check_workflow(
        &mut self,
        workflow: &str,
        params: serde_json::Value,
    ) -> Result<(), Failed> {
        let workflow = workflow.to_owned();
        let none = |_| Err("not while it checks parameters".into());
        let question = Body::CheckWorkflow { workflow, params };
        self.ask(question, none).map(|_| ())
    }

    /// Runs `workflow`: its result. Each call it makes of the instrument, or about an artifact,
    /// is `theirs` to answer.
    pub fn work(
        &mut self,
        workflow: &str,
        params: serde_json::Value,
        mut theirs: impl FnMut(Body) -> Result<serde_json::Value, Stop>,
    ) -> Result<serde_json::Value, Failed> {
        let workflow = workflow.to_owned();
        self.ask(Body::Work { workflow, params }, |asked| match asked {
            Body::Instrument { .. } | Body::Artifact { .. } | Body::Memory { .. } => theirs(asked),
            other => Err(format!("a workflow can't ask `{}`", other.name()).into()),
        })
    }

    /// What the last run that succeeded took.
    pub fn cost(&self) -> Option<Cost> {
        self.cost
    }

    /// The segments it keeps.
    #[cfg(test)]
    pub(crate) fn memory(&self) -> Vec<std::path::PathBuf> {
        self.pool.paths()
    }

    /// How many segments it has made.
    pub fn segments_made(&self) -> u64 {
        self.pool.made()
    }
}

/// What a run took.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cost {
    /// All of it.
    pub whole: Duration,
    /// The node's own work, by the worker's clock.
    pub work: Duration,
}

impl Cost {
    /// What it took to cross to Python and back.
    pub fn crossing(&self) -> Duration {
        self.whole.saturating_sub(self.work)
    }
}

/// A refusal, as it is answered.
fn said(why: tetera_core::Error) -> Stop {
    Stop::Failed(why.message().to_owned())
}
