//! A node run without Tetera, for its author's tests (P2.02c): an in-memory host, its rules
//! Tetera's own (ADR-0026).
//!
//! The step is called directly, not through the C boundary, but its inputs are lent and read
//! through the same checked views, and its outputs asked of a host table that makes them as
//! Tetera's host does: each index once, its size checked, the gaps refused.

use crate::abi::{self, Ctx, HostTable, Status, Str, Value};
use crate::node::Node;
use crate::owned::{Data, MAX_OUTPUTS};
use crate::{__glue, Host, Input, Outputs, Step};
use std::panic::{AssertUnwindSafe, catch_unwind};

/// What one in-memory run was told: its context, lent to the in-memory host's functions.
#[derive(Default)]
struct Memory {
    outputs: Vec<Option<Data>>,
    failures: Vec<String>,
    logged: Vec<(u32, String)>,
}

static MEMORY: HostTable = HostTable {
    abi: abi::ABI,
    reserved: 0,
    describe,
    output,
    fail,
    log,
};

/// The run `ctx` is.
///
/// # Safety
///
/// `ctx` must be a `Memory` that a run keeps alive and lends to no one else, or null.
unsafe fn memory<'a>(ctx: Ctx) -> Option<&'a mut Memory> {
    // SAFETY: as the caller promises.
    unsafe { ctx.cast::<Memory>().as_mut() }
}

unsafe extern "C" fn describe(_: Ctx, _: Str) -> Status {
    Status::FAILED
}

unsafe extern "C" fn output(ctx: Ctx, index: usize, spec: *const Value, out: *mut Value) -> Status {
    // SAFETY: the run lends its `Memory`, and the step the spec and the value to fill, for the
    // call; null is refused.
    let (Some(memory), Some(spec), false) = (
        unsafe { memory(ctx) },
        unsafe { spec.as_ref() },
        out.is_null(),
    ) else {
        return Status::FAILED;
    };
    let refuse = |memory: &mut Memory, why: String| {
        memory.failures.push(format!("output {index}: {why}"));
        Status::FAILED
    };
    if index >= MAX_OUTPUTS {
        return refuse(memory, format!("a run makes at most {MAX_OUTPUTS} outputs"));
    }
    if memory.outputs.get(index).is_some_and(Option::is_some) {
        return refuse(memory, "made twice".into());
    }
    let mut made = match Data::made(spec) {
        Ok(made) => made,
        Err(why) => return refuse(memory, why),
    };
    let mut value = match made.lend(&mut Vec::new()) {
        Ok(value) => value,
        Err(why) => return refuse(memory, why),
    };
    value.data = made.samples_mut();
    value.text = Str {
        ptr: std::ptr::null(),
        len: 0,
    };
    // SAFETY: checked non-null above; the step lends it for the call.
    unsafe { out.write(value) };
    if memory.outputs.len() <= index {
        memory.outputs.resize_with(index + 1, || None);
    }
    memory.outputs[index] = Some(made);
    Status::OK
}

unsafe extern "C" fn fail(ctx: Ctx, why: Str) {
    // SAFETY: as for `output`.
    if let Some(memory) = unsafe { memory(ctx) } {
        // SAFETY: the step lends the text for the call.
        let why = unsafe { why.as_str() }.unwrap_or("a reason that isn't UTF-8");
        memory.failures.push(why.to_owned());
    }
}

unsafe extern "C" fn log(ctx: Ctx, level: u32, message: Str) {
    // SAFETY: as for `output`.
    if let Some(memory) = unsafe { memory(ctx) } {
        // SAFETY: the step lends the text for the call.
        let message = unsafe { message.as_str() }.unwrap_or("a message that isn't UTF-8");
        memory.logged.push((level, message.to_owned()));
    }
}

/// A node's step, prepared in memory.
pub struct InMemory {
    node: String,
    step: Box<dyn Step>,
    logged: Vec<(u32, String)>,
}

/// Prepares `node` with `params` in memory: its step, to run as often as a test likes.
pub fn prepare_in_memory<N: Node>(node: &N, params: N::Params) -> Result<InMemory, String> {
    let id = node.descriptor().id;
    let step = node.prepare(params)?;
    Ok(InMemory {
        node: id,
        step,
        logged: Vec::new(),
    })
}

/// Runs `node` once, with `params`, on `inputs`, in memory: its outputs, or why not.
pub fn run_in_memory<N: Node>(
    node: &N,
    params: N::Params,
    inputs: &[Data],
) -> Result<Vec<Data>, String> {
    prepare_in_memory(node, params)?.run(inputs)
}

impl InMemory {
    /// Runs the step on `inputs`: its outputs in order, or why not, as Tetera's host would say.
    pub fn run(&mut self, inputs: &[Data]) -> Result<Vec<Data>, String> {
        let node = self.node.clone();
        let mut texts = Vec::with_capacity(inputs.len());
        let mut lent = Vec::with_capacity(inputs.len());
        for (i, input) in inputs.iter().enumerate() {
            lent.push(
                input
                    .lend(&mut texts)
                    .map_err(|e| format!("`{node}`: input {i}: {e}"))?,
            );
        }
        let mut views = Vec::with_capacity(lent.len());
        for (i, value) in lent.iter().enumerate() {
            // SAFETY: each input's samples and text are `inputs`' and `texts`', alive and
            // unchanged for the run.
            views.push(
                unsafe { Input::read(value) }.map_err(|e| format!("`{node}`: input {i}: {e}"))?,
            );
        }
        let mut memory = Memory::default();
        let ctx: Ctx = (&raw mut memory).cast();
        let host = Host {
            table: &MEMORY,
            ctx,
        };
        // SAFETY: the in-memory table is static, and `memory` outlives the run.
        let mut outputs = unsafe { Outputs::new(&MEMORY, ctx) };
        let ran = catch_unwind(AssertUnwindSafe(|| {
            self.step.run(&host, &views, &mut outputs)
        }));
        self.logged.append(&mut memory.logged);
        let mut failures = std::mem::take(&mut memory.failures);
        match ran {
            Ok(Ok(())) => {}
            Ok(Err(why)) => {
                failures.push(why);
                return Err(format!("`{node}` failed: {}", failures.join("; ")));
            }
            Err(panic) => {
                return Err(format!(
                    "`{node}` panicked: it panicked: {}",
                    __glue::message(panic.as_ref())
                ));
            }
        }
        let count = memory.outputs.len();
        memory
            .outputs
            .into_iter()
            .enumerate()
            .map(|(i, made)| {
                made.ok_or_else(|| {
                    format!("`{node}` made no output {i}, though it made {count} outputs")
                })
            })
            .collect()
    }

    /// What its runs logged so far, each with its level, one of [`abi::level`]'s.
    pub fn logged(&self) -> &[(u32, String)] {
        &self.logged
    }
}
