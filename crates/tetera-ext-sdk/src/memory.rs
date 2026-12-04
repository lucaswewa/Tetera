//! A node run without Tetera, for its author's tests (P2.02c): an in-memory host, its rules
//! Tetera's own (ADR-0026).
//!
//! The step is called directly, not through the C boundary, but its inputs are lent and read
//! through the same checked views, and its outputs asked of a host table that makes them as
//! Tetera's host does: each index once, its size checked, the gaps refused.

use crate::abi::{self, Ctx, HostTable, Status, Str, Value};
use crate::artifact::{NewArtifact, Request};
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
    /// Those begun, and those finished.
    begun: Vec<Option<NewArtifact>>,
    artifacts: Vec<NewArtifact>,
    reply: String,
}

impl Memory {
    /// Answers an artifact's `request`: its id, its place among those begun.
    fn artifact(&mut self, request: Option<&str>) -> Result<String, String> {
        let request = request.ok_or("a request that isn't UTF-8")?;
        let request = serde_json::from_str(request).map_err(|e| e.to_string())?;
        let (id, finish) = match request {
            Request::Begin { artifact } => {
                let artifact = serde_json::from_value(artifact).map_err(|e| e.to_string())?;
                self.begun.push(Some(artifact));
                return Ok((self.begun.len() - 1).to_string());
            }
            Request::Part { id, .. } | Request::Region { id, .. } => return Ok(id),
            Request::Finish { id } => (id, true),
            Request::Drop { id } => (id, false),
        };
        let place = id.parse().ok().and_then(|n: usize| self.begun.get_mut(n));
        let artifact = place.and_then(Option::take).ok_or("it wasn't begun")?;
        if finish {
            self.artifacts.push(artifact);
        }
        Ok(id)
    }
}

static MEMORY: HostTable = HostTable {
    abi: abi::ABI,
    reserved: 0,
    describe,
    output,
    fail,
    log,
    gpu_alloc,
    gpu_free,
    gpu_upload,
    gpu_download,
    gpu_module,
    gpu_kernel,
    gpu_launch,
    instrument,
    result,
    artifact,
};

/// Why each GPU function is refused in memory.
const NO_GPU: &str = "in memory, there is no GPU: a node's GPU path is tried on Tetera's host";

/// Refuses a GPU function, saying why in the run's failures.
fn no_gpu(ctx: Ctx, function: &str) -> Status {
    // SAFETY: as for `output`.
    if let Some(memory) = unsafe { memory(ctx) } {
        memory.failures.push(format!("{function}: {NO_GPU}"));
    }
    Status::FAILED
}

unsafe extern "C" fn gpu_alloc(ctx: Ctx, _: usize, _: *mut u64) -> Status {
    no_gpu(ctx, "gpu_alloc")
}

unsafe extern "C" fn gpu_free(ctx: Ctx, _: u64) -> Status {
    no_gpu(ctx, "gpu_free")
}

unsafe extern "C" fn gpu_upload(ctx: Ctx, _: u64, _: usize, _: *const u8, _: usize) -> Status {
    no_gpu(ctx, "gpu_upload")
}

unsafe extern "C" fn gpu_download(ctx: Ctx, _: u64, _: usize, _: *mut u8, _: usize) -> Status {
    no_gpu(ctx, "gpu_download")
}

unsafe extern "C" fn gpu_module(ctx: Ctx, _: *const u8, _: usize, _: *mut u64) -> Status {
    no_gpu(ctx, "gpu_module")
}

unsafe extern "C" fn gpu_kernel(ctx: Ctx, _: u64, _: Str, _: *mut u64, _: *mut usize) -> Status {
    no_gpu(ctx, "gpu_kernel")
}

unsafe extern "C" fn gpu_launch(
    ctx: Ctx,
    _: u64,
    _: *const abi::Launch,
    _: *const abi::Arg,
    _: usize,
) -> Status {
    no_gpu(ctx, "gpu_launch")
}

unsafe extern "C" fn instrument(ctx: Ctx, _: Str, _: *mut Str, _: *mut Value) -> Status {
    // SAFETY: as for `output`.
    if let Some(memory) = unsafe { memory(ctx) } {
        memory
            .failures
            .push("in memory, there is no instrument".into());
    }
    Status::FAILED
}

unsafe extern "C" fn result(_: Ctx, _: Str) -> Status {
    Status::FAILED
}

unsafe extern "C" fn artifact(ctx: Ctx, request: Str, _: *const Value, reply: *mut Str) -> Status {
    // SAFETY: as for `output`.
    let (Some(memory), false) = (unsafe { memory(ctx) }, reply.is_null()) else {
        return Status::FAILED;
    };
    // SAFETY: the step lends the request for the call.
    let answered = memory.artifact(unsafe { request.as_str() });
    let status = if answered.is_ok() {
        Status::OK
    } else {
        Status::FAILED
    };
    memory.reply = answered.unwrap_or_else(|why| why);
    // SAFETY: checked non-null above; the step lends it for the call.
    unsafe { reply.write(Str::of(&memory.reply)) };
    status
}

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
    artifacts: Vec<NewArtifact>,
}

/// Prepares `node` with `params` in memory: its step, to run as often as a test likes.
pub fn prepare_in_memory<N: Node>(node: &N, params: N::Params) -> Result<InMemory, String> {
    let id = node.descriptor().id;
    let step = node.prepare(params)?;
    Ok(InMemory {
        node: id,
        step,
        logged: Vec::new(),
        artifacts: Vec::new(),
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
        let made = memory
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
        self.artifacts.append(&mut memory.artifacts);
        Ok(made)
    }

    /// The artifacts its runs finished so far, as they were begun. Their contents and pixels are
    /// checked on Tetera's host alone.
    pub fn artifacts(&self) -> &[NewArtifact] {
        &self.artifacts
    }

    /// What its runs logged so far, each with its level, one of [`abi::level`]'s.
    pub fn logged(&self) -> &[(u32, String)] {
        &self.logged
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_gpu_function_is_refused_saying_why() {
        let mut memory = Memory::default();
        let ctx: Ctx = (&raw mut memory).cast();
        let (mut address, mut params) = (0, 0);
        let mut byte = 0;
        let launch = abi::Launch {
            grid: [1; 3],
            block: [1; 3],
            shared: 0,
            reserved: 0,
        };
        // SAFETY: the in-memory table's functions, each given `memory` and places to write.
        let statuses = unsafe {
            [
                (MEMORY.gpu_alloc)(ctx, 16, &raw mut address),
                (MEMORY.gpu_free)(ctx, 1),
                (MEMORY.gpu_upload)(ctx, 1, 0, &raw const byte, 1),
                (MEMORY.gpu_download)(ctx, 1, 0, &raw mut byte, 1),
                (MEMORY.gpu_module)(ctx, &raw const byte, 1, &raw mut address),
                (MEMORY.gpu_kernel)(ctx, 1, Str::of("k"), &raw mut address, &raw mut params),
                (MEMORY.gpu_launch)(ctx, 1, &raw const launch, std::ptr::null(), 0),
            ]
        };
        assert_eq!(statuses, [Status::FAILED; 7]);
        let functions: Vec<&str> = memory
            .failures
            .iter()
            .map(|f| f.strip_suffix(&format!(": {NO_GPU}")).unwrap())
            .collect();
        assert_eq!(
            functions,
            [
                "gpu_alloc",
                "gpu_free",
                "gpu_upload",
                "gpu_download",
                "gpu_module",
                "gpu_kernel",
                "gpu_launch"
            ]
        );
        // SAFETY: a null context is refused, nothing read.
        let null = unsafe { (MEMORY.gpu_free)(std::ptr::null_mut(), 1) };
        assert_eq!(null, Status::FAILED);
    }
}
