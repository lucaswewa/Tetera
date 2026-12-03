//! Calls across the boundary (P2.02b, ADR-0026): an extension's node prepared into a step,
//! the step run on the host's values, its outputs the host's, and the step released once.
//!
//! - **Inputs** are lent for a call, never written.
//! - **Outputs** are made by the host through its `output`, each index once, of the size its
//!   value says, filled by the extension, and kept by the host. A run's outputs must have no
//!   gap.
//! - **A step's failure, or its panic,** is the call's error, never the server's.
//! - **A step the pipeline runs on the GPU** (P2.03c) is lent its frames and images there, and
//!   its outputs are made there.

use crate::artifacts::Making;
use crate::gpu::Access;
use crate::host::{Call, HOST, Made};
use crate::loader::Loaded;
use std::borrow::Cow;
use std::ffi::c_void;
use std::sync::Arc;
use tetera_ext_sdk::abi::{ExtensionTable, Status, Str, Value};
pub use tetera_ext_sdk::owned::{Data, MAX_OUTPUT, MAX_OUTPUTS};
use tetera_store::{MadeArtifact, Maker};

/// An extension's node, prepared: it runs on the host's values, and is released once, when it
/// drops.
#[derive(Debug)]
pub struct Step {
    id: String,
    node: String,
    table: &'static ExtensionTable,
    handle: *mut c_void,
    gpu: Arc<Access>,
    /// The host's function to panic in during a run, for the tests of its guard.
    pub(crate) panic_in: Option<&'static str>,
    /// What made its artifacts, and those its last run finished (P2.07a′).
    maker: Maker,
    artifacts: Vec<MadeArtifact>,
}

// SAFETY: a step's handle is the extension's, which ABI 1 lets the host use from any thread,
// one at a time: `run` takes the step mutably, and only `drop` releases it.
unsafe impl Send for Step {}

impl Loaded {
    /// Prepares node `node` with its parameters, `params` as JSON: a step, or why not.
    pub fn prepare(&self, node: &str, params: &str) -> Result<Step, String> {
        if !self.description.nodes.iter().any(|n| n.id == node) {
            return Err(format!("{} gives no node `{node}`", self.id));
        }
        let table = self.table();
        let mut call = Call::to(&self.id);
        call.gpu = Some(self.gpu.clone());
        let mut handle: *mut c_void = std::ptr::null_mut();
        // SAFETY: the host's table is static, and the call, the texts and the step's place
        // outlive the call to `prepare`.
        let status = unsafe {
            (table.prepare)(
                &HOST,
                call.ctx(),
                Str::of(node),
                Str::of(params),
                &raw mut handle,
            )
        };
        if status == Status::OK && !handle.is_null() {
            return Ok(Step {
                id: self.id.clone(),
                node: node.to_owned(),
                table,
                handle,
                gpu: self.gpu.clone(),
                panic_in: None,
                maker: Maker {
                    extension: Some(self.id.clone()),
                    version: self.version.clone(),
                    id: node.to_owned(),
                    parameters: serde_json::from_str(params).unwrap_or_default(),
                },
                artifacts: Vec::new(),
            });
        }
        if !handle.is_null() {
            // A step given with a failure: released, as the host keeps none.
            // SAFETY: the handle is the extension's, from this `prepare`, released once here.
            unsafe { (table.release)(handle) };
        }
        Err(match status {
            Status::OK => format!("`{node}`: its `prepare` gave no step"),
            Status::FAILED => format!("`{node}` can't be prepared: {}", call.why()),
            Status::PANICKED => format!("`{node}`: its `prepare` panicked: {}", call.why()),
            Status(other) => {
                format!("`{node}`: its `prepare` answered {other}, which ABI 1 has no status for")
            }
        })
    }
}

impl Step {
    /// The node it runs.
    pub fn node(&self) -> &str {
        &self.node
    }

    /// The artifacts its last run finished, taken.
    pub fn artifacts(&mut self) -> Vec<MadeArtifact> {
        std::mem::take(&mut self.artifacts)
    }

    /// Runs on `inputs`, on the host, lent for the call: its outputs, in order, or why not.
    pub fn run(&mut self, inputs: &[Data]) -> Result<Vec<Data>, String> {
        let lends: Vec<Lend<'_>> = inputs
            .iter()
            .map(|d| Lend::Host(Cow::Borrowed(d)))
            .collect();
        self.call(&lends, |_| {})?
            .into_iter()
            .map(|made| match made {
                Made::Host(data) => Ok(data),
                #[cfg(feature = "cuda")]
                Made::Device(_) => Err(format!("`{}` made an output on the GPU", self.node)),
            })
            .collect()
    }

    /// Runs on `inputs`, lent for the call, `on` readying the call first: its outputs, in
    /// order, or why not.
    pub(crate) fn call(
        &mut self,
        inputs: &[Lend<'_>],
        on: impl FnOnce(&mut Call<'_>),
    ) -> Result<Vec<Made>, String> {
        let node = self.node.clone();
        let mut texts = Vec::with_capacity(inputs.len());
        let mut lent = Vec::with_capacity(inputs.len());
        for (i, input) in inputs.iter().enumerate() {
            lent.push(match input {
                Lend::Host(data) => data
                    .lend(&mut texts)
                    .map_err(|e| format!("`{node}`: input {i}: {e}"))?,
                Lend::Lent(value) => *value,
            });
        }
        let mut call = Call::to(&self.id);
        call.running = true;
        call.panic_in = self.panic_in;
        call.gpu = Some(self.gpu.clone());
        call.making = Some(Making::new(self.maker.clone()));
        self.artifacts.clear();
        on(&mut call);
        // SAFETY: the host's table is static; the call, the inputs lent and their texts outlive
        // the call to `run`; the handle is the step's, not released, and taken mutably here.
        let status =
            unsafe { (self.table.run)(&HOST, call.ctx(), self.handle, lent.as_ptr(), lent.len()) };
        match status {
            Status::OK => {}
            Status::FAILED => return Err(format!("`{node}` failed: {}", call.why())),
            Status::PANICKED => return Err(format!("`{node}` panicked: {}", call.why())),
            Status(other) => {
                return Err(format!(
                    "`{node}`: its `run` answered {other}, which ABI 1 has no status for"
                ));
            }
        }
        let count = call.outputs.len();
        let made = call
            .outputs
            .into_iter()
            .enumerate()
            .map(|(i, made)| {
                made.ok_or_else(|| {
                    format!("`{node}` made no output {i}, though it made {count} outputs")
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        // Only a run that went well keeps its artifacts.
        self.artifacts = call.making.map(|mut m| m.take()).unwrap_or_default();
        Ok(made)
    }
}

/// A step's input: a value on the host, lent as ABI 1's for the call, or one lent already, a
/// frame or an image on the GPU (P2.03c).
#[derive(Debug)]
pub(crate) enum Lend<'a> {
    /// On the host.
    Host(Cow<'a, Data>),
    /// Lent already: its buffer outlives the call.
    #[cfg_attr(
        not(feature = "cuda"),
        expect(dead_code, reason = "only a value on the GPU is lent already")
    )]
    Lent(Value),
}

impl Drop for Step {
    fn drop(&mut self) {
        // SAFETY: the handle is the step's, from `prepare`, and is released here, once.
        unsafe { (self.table.release)(self.handle) }
    }
}
