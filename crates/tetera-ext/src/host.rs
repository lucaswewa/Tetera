//! The host's table (ADR-0026): the functions Tetera lends an extension for each call, with
//! the call's context.
//!
//! Each catches its own panics, so that none unwinds into the extension's code: a panic is
//! the call's failure, and the server goes on.
//!
//! The GPU's functions (P2.03b) are lent to a node's `prepare` and `run`, each through the
//! extension's access, its buffers the call's ([`crate::gpu`]). A step the pipeline runs on the
//! GPU has its frames and images made there (P2.03c).
//!
//! The instrument's (P2.06a) is lent to a workflow's run, through [`Work`]. Artifacts (P2.07a′)
//! are made by a node's run, and by a workflow's.

use crate::artifacts::{Did, Making};
use crate::gpu::{Access, Buffers};
use crate::workflows::Work;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use tetera_core::{Error, ErrorKind, Result};
use tetera_ext_sdk::__glue::message;
use tetera_ext_sdk::Input;
use tetera_ext_sdk::abi::{self, Arg, Ctx, HostTable, Launch, Status, Str, Value};
use tetera_ext_sdk::owned::{Data, MAX_OUTPUTS};
use tetera_store::Pixels;

/// An output a step made: on the host, or on the GPU, the pipeline's own value (P2.03c).
#[derive(Debug, PartialEq)]
pub(crate) enum Made {
    /// On the host.
    Host(Data),
    /// A frame or an image on the GPU.
    #[cfg(feature = "cuda")]
    Device(tetera_pipeline::Value),
}

/// What one call to an extension told the host: its context, lent to the host's functions.
#[derive(Debug, Default)]
pub(crate) struct Call<'a> {
    /// The extension's id, for its log records.
    pub id: String,
    /// Its description, given during `describe`.
    pub described: Option<String>,
    /// Why the call failed, as the extension and the host's functions said.
    pub failures: Vec<String>,
    /// The host's function to panic in, for the tests of the guard.
    pub panic_in: Option<&'static str>,
    /// Whether a step is running: outputs are made only then.
    pub running: bool,
    /// The outputs made, by index.
    pub outputs: Vec<Option<Made>>,
    /// The GPU the pipeline runs this step on: its frames and images are made there (P2.03c).
    #[cfg(feature = "cuda")]
    pub device: Option<tetera_compute::CudaBackend>,
    /// The extension's GPU, lent to a node's `prepare` and `run` (P2.03b).
    pub gpu: Option<Arc<Access>>,
    /// The device buffers the call allocated, freed when it ends.
    pub buffers: Buffers,
    /// The workflow's run it is, if it is one (P2.06a).
    pub work: Option<Work<'a>>,
    /// The artifacts of a node's run (P2.07a′).
    pub making: Option<Making>,
    /// The last answer about an artifact, lent until the next.
    pub reply: String,
}

impl Call<'_> {
    /// A call to extension `id`.
    pub fn to(id: &str) -> Self {
        Self {
            id: id.to_owned(),
            ..Self::default()
        }
    }

    /// The context to lend with the host's table.
    pub fn ctx(&mut self) -> Ctx {
        std::ptr::from_mut(self).cast()
    }

    /// Why it failed, in one line.
    pub fn why(&self) -> String {
        if self.failures.is_empty() {
            "it said nothing of why".to_owned()
        } else {
            self.failures.join("; ")
        }
    }
}

/// The host's table, ABI 1's.
pub(crate) static HOST: HostTable = HostTable {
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

/// Runs `body` on the call `ctx` is, as the host's function `function`, its panic caught and
/// kept as one of the call's failures.
fn guarded(ctx: Ctx, function: &'static str, body: impl FnOnce(&mut Call<'_>) -> Status) -> Status {
    // SAFETY: the host lends `ctx` as a `Call` it keeps alive for the length of the call, and
    // the extension calls the host's functions one at a time, from the thread the host called
    // it on (ADR-0026), so nothing else holds the call.
    let Some(call) = (unsafe { ctx.cast::<Call>().as_mut() }) else {
        return Status::FAILED;
    };
    let ran = catch_unwind(AssertUnwindSafe(|| {
        if call.panic_in == Some(function) {
            panic!("a test's panic in the host's `{function}`");
        }
        body(call)
    }));
    ran.unwrap_or_else(|panic| {
        call.failures.push(format!(
            "the host's `{function}` panicked: {}",
            message(panic.as_ref())
        ));
        Status::FAILED
    })
}

unsafe extern "C" fn describe(ctx: Ctx, json: Str) -> Status {
    guarded(ctx, "describe", |call| {
        // SAFETY: the extension lends the text for the call.
        let Some(json) = (unsafe { json.as_str() }) else {
            call.failures.push("its description isn't UTF-8".into());
            return Status::FAILED;
        };
        if call.described.is_some() {
            call.failures.push("it gave its description twice".into());
            return Status::FAILED;
        }
        call.described = Some(json.to_owned());
        Status::OK
    })
}

unsafe extern "C" fn output(ctx: Ctx, index: usize, spec: *const Value, out: *mut Value) -> Status {
    guarded(ctx, "output", |call| {
        let refuse = |call: &mut Call<'_>, why: String| {
            call.failures.push(format!("output {index}: {why}"));
            Status::FAILED
        };
        if !call.running {
            return refuse(call, "asked for outside a step's run".into());
        }
        // SAFETY: the extension lends the spec, and the value to fill, for the call to
        // `output`; null is refused.
        let (Some(spec), false) = (unsafe { spec.as_ref() }, out.is_null()) else {
            return refuse(call, "no spec, or no value to fill".into());
        };
        if index >= MAX_OUTPUTS {
            return refuse(call, format!("a run makes at most {MAX_OUTPUTS} outputs"));
        }
        if call.outputs.get(index).is_some_and(Option::is_some) {
            return refuse(call, "made twice".into());
        }
        let made = if spec.kind.on_device() {
            on_device(call, spec)
        } else {
            on_host(spec)
        };
        let (value, made) = match made {
            Ok(made) => made,
            Err(why) => return refuse(call, why),
        };
        // SAFETY: checked non-null above; the extension lends it for the call.
        unsafe { out.write(value) };
        if call.outputs.len() <= index {
            call.outputs.resize_with(index + 1, || None);
        }
        // The buffer stays where `value.data` points: moving its owner doesn't move it.
        call.outputs[index] = Some(made);
        Status::OK
    })
}

/// An output on the host, made as `spec` asks, and its value for the extension to fill.
fn on_host(spec: &Value) -> Result<(Value, Made), String> {
    let mut made = Data::made(spec)?;
    let mut value = made.lend(&mut Vec::new())?;
    value.data = made.samples_mut();
    // A table's JSON, lent above, is gone with this call: the extension wrote it.
    value.text = Str {
        ptr: std::ptr::null(),
        len: 0,
    };
    Ok((value, Made::Host(made)))
}

/// A frame or an image on the GPU, made as `spec` asks for a step the pipeline runs there.
#[cfg(feature = "cuda")]
fn on_device(call: &Call<'_>, spec: &Value) -> Result<(Value, Made), String> {
    let gpu = call.device.as_ref().ok_or(NOT_ON_GPU)?;
    let (made, value) = crate::device::make(gpu, spec)?;
    Ok((value, Made::Device(made)))
}

/// None, without CUDA.
#[cfg(not(feature = "cuda"))]
fn on_device(_: &Call<'_>, _: &Value) -> Result<(Value, Made), String> {
    Err(NOT_ON_GPU.into())
}

/// Why an output on the GPU is refused a step not run there.
const NOT_ON_GPU: &str = "on the GPU, made only for a step the host runs there";

unsafe extern "C" fn fail(ctx: Ctx, why: Str) {
    guarded(ctx, "fail", |call| {
        // SAFETY: the extension lends the text for the call.
        let why = unsafe { why.as_str() }.unwrap_or("a reason that isn't UTF-8");
        call.failures.push(why.to_owned());
        Status::OK
    });
}

unsafe extern "C" fn log(ctx: Ctx, level: u32, message: Str) {
    guarded(ctx, "log", |call| {
        // SAFETY: the extension lends the text for the call.
        let message = unsafe { message.as_str() }.unwrap_or("a message that isn't UTF-8");
        let id = call.id.as_str();
        match level {
            abi::level::ERROR => tracing::error!(extension = id, "{message}"),
            abi::level::WARN => tracing::warn!(extension = id, "{message}"),
            abi::level::INFO => tracing::info!(extension = id, "{message}"),
            _ => tracing::debug!(extension = id, "{message}"),
        }
        Status::OK
    });
}

/// Runs `body` as the host's GPU function `function`, guarded, with the call's buffers and
/// the extension's access: its refusal kept, with the function's name, as the call's failure.
fn on_gpu(
    ctx: Ctx,
    function: &'static str,
    body: impl FnOnce(&mut Buffers, &Access) -> Result<(), String>,
) -> Status {
    guarded(ctx, function, |call| {
        let done = match call.gpu.clone() {
            Some(access) => body(&mut call.buffers, &access),
            None => Err("the GPU is lent to a node's `prepare` and `run` alone".into()),
        };
        done.map_or_else(
            |why| {
                call.failures.push(format!("{function}: {why}"));
                Status::FAILED
            },
            |()| Status::OK,
        )
    })
}

/// `place`, written with `value`; refused if null.
///
/// # Safety
///
/// `place` must be null, or the extension's, lent to write for the call.
unsafe fn put<T>(place: *mut T, value: T) -> Result<(), String> {
    if place.is_null() {
        return Err("no place for its answer".into());
    }
    // SAFETY: as the caller promises; checked non-null.
    unsafe { place.write(value) };
    Ok(())
}

/// The `len` bytes at `ptr`, lent by the extension for the call: refused if null and not
/// empty.
///
/// # Safety
///
/// `ptr` must be null, or `len` bytes the extension lends for the call.
unsafe fn lent<'a>(ptr: *const u8, len: usize) -> Result<&'a [u8], String> {
    if len == 0 {
        return Ok(&[]);
    }
    if ptr.is_null() {
        return Err(format!("{len} bytes at null"));
    }
    // SAFETY: as the caller promises; checked non-null.
    Ok(unsafe { std::slice::from_raw_parts(ptr, len) })
}

unsafe extern "C" fn gpu_alloc(ctx: Ctx, len: usize, address: *mut u64) -> Status {
    on_gpu(ctx, "gpu_alloc", |buffers, access| {
        let made = access.alloc(buffers, len)?;
        // SAFETY: the extension lends the place for the call. Refused, the buffer is freed at
        // the call's end.
        unsafe { put(address, made) }
    })
}

unsafe extern "C" fn gpu_free(ctx: Ctx, address: u64) -> Status {
    on_gpu(ctx, "gpu_free", |buffers, access| {
        access.free(buffers, address)
    })
}

unsafe extern "C" fn gpu_upload(
    ctx: Ctx,
    address: u64,
    offset: usize,
    src: *const u8,
    len: usize,
) -> Status {
    on_gpu(ctx, "gpu_upload", |buffers, access| {
        // SAFETY: the extension lends `len` bytes at `src` for the call.
        let src = unsafe { lent(src, len) }?;
        access.upload(buffers, address, offset, src)
    })
}

unsafe extern "C" fn gpu_download(
    ctx: Ctx,
    address: u64,
    offset: usize,
    dst: *mut u8,
    len: usize,
) -> Status {
    on_gpu(ctx, "gpu_download", |buffers, access| {
        if len == 0 {
            return access.download(buffers, address, offset, &mut []);
        }
        if dst.is_null() {
            return Err(format!("{len} bytes at null"));
        }
        // SAFETY: the extension lends `len` bytes at `dst` for the call, to write; checked
        // non-null.
        let dst = unsafe { std::slice::from_raw_parts_mut(dst, len) };
        access.download(buffers, address, offset, dst)
    })
}

unsafe extern "C" fn gpu_module(
    ctx: Ctx,
    image: *const u8,
    len: usize,
    module: *mut u64,
) -> Status {
    on_gpu(ctx, "gpu_module", |_, access| {
        // SAFETY: the extension lends `len` bytes at `image` for the call.
        let image = unsafe { lent(image, len) }?;
        let handle = access.module(image)?;
        // SAFETY: the extension lends the place for the call.
        unsafe { put(module, handle) }
    })
}

unsafe extern "C" fn gpu_kernel(
    ctx: Ctx,
    module: u64,
    name: Str,
    kernel: *mut u64,
    params: *mut usize,
) -> Status {
    on_gpu(ctx, "gpu_kernel", |_, access| {
        // SAFETY: the extension lends the name for the call.
        let name = unsafe { name.as_str() }.ok_or("a kernel's name that isn't UTF-8")?;
        let (handle, count) = access.kernel(module, name)?;
        // SAFETY: the extension lends both places for the call.
        unsafe {
            put(kernel, handle)?;
            put(params, count)
        }
    })
}

unsafe extern "C" fn gpu_launch(
    ctx: Ctx,
    kernel: u64,
    launch: *const Launch,
    args: *const Arg,
    count: usize,
) -> Status {
    on_gpu(ctx, "gpu_launch", |_, access| {
        // SAFETY: the extension lends the launch for the call; null is refused.
        let launch = unsafe { launch.as_ref() }.ok_or("no launch")?;
        let args: &[Arg] = if count == 0 {
            &[]
        } else if args.is_null() {
            return Err(format!("{count} arguments at null"));
        } else {
            // SAFETY: the extension lends `count` arguments at `args` for the call.
            unsafe { std::slice::from_raw_parts(args, count) }
        };
        let bytes = args
            .iter()
            .enumerate()
            .map(|(i, a)| {
                // SAFETY: the extension lends each argument's `size` bytes for the call.
                unsafe { lent(a.value.cast(), a.size) }
                    .map_err(|why| format!("argument {i}: {why}"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        // SAFETY: what the arguments mean is the extension's promise, trusted code (Q34):
        // the host has checked their count and their sizes, and nothing more can be checked.
        unsafe { access.launch(kernel, launch, &bytes) }
    })
}

unsafe extern "C" fn instrument(
    ctx: Ctx,
    request: Str,
    reply: *mut Str,
    frame: *mut Value,
) -> Status {
    guarded(ctx, "instrument", |call| {
        if reply.is_null() || frame.is_null() {
            call.failures
                .push("instrument: no place for its answer".into());
            return Status::FAILED;
        }
        let (status, text, lent) = match &mut call.work {
            // SAFETY: the extension lends the request for the call.
            Some(work) => work.answer(unsafe { request.as_str() }),
            None => (
                Status::FAILED,
                "the instrument is lent to a workflow's run alone",
                Value::NONE,
            ),
        };
        // SAFETY: checked non-null above; the extension lends both places for the call. The
        // text and the frame are the run's, which keeps them as long as they are lent.
        unsafe {
            reply.write(Str::of(text));
            frame.write(lent);
        }
        status
    })
}

unsafe extern "C" fn result(ctx: Ctx, json: Str) -> Status {
    guarded(ctx, "result", |call| {
        // SAFETY: the extension lends the text for the call.
        match (&mut call.work, unsafe { json.as_str() }) {
            (Some(work), Some(json)) => {
                work.result = Some(json.to_owned());
                Status::OK
            }
            (None, _) => {
                call.failures
                    .push("a result given outside a workflow's run".into());
                Status::FAILED
            }
            (_, None) => {
                call.failures.push("its result isn't UTF-8".into());
                Status::FAILED
            }
        }
    })
}

impl Call<'_> {
    /// Answers an artifact's `request`: its id, or why not.
    fn artifact(
        &mut self,
        request: Option<&str>,
        pixels: Result<Option<Pixels>>,
    ) -> Result<String> {
        let request = request.ok_or_else(|| Error::invalid_argument("it isn't UTF-8"))?;
        let request = serde_json::from_str(request);
        match (&mut self.work, &mut self.making) {
            (Some(work), _) => work.artifact(request, pixels?),
            (None, Some(making)) => match making.ask(request, pixels?)? {
                Did::To(id) => Ok(id),
                Did::Finished(made, _) => {
                    let id = made.id.clone();
                    making.push(*made);
                    Ok(id)
                }
            },
            (None, None) => Err(Error::invalid_argument(
                "artifacts are made by a node's `run` and a workflow's alone",
            )),
        }
    }
}

unsafe extern "C" fn artifact(
    ctx: Ctx,
    request: Str,
    pixels: *const Value,
    reply: *mut Str,
) -> Status {
    guarded(ctx, "artifact", |call| {
        if reply.is_null() {
            call.failures
                .push("artifact: no place for its answer".into());
            return Status::FAILED;
        }
        // SAFETY: the extension lends the pixels, if it gives some, for the call.
        let given = match unsafe { pixels.as_ref() } {
            // SAFETY: the same, for the samples that the value says it has.
            Some(value) => unsafe { Input::read(value) }
                .map_err(Error::invalid_argument)
                .and_then(|input| crate::artifacts::pixels(&input).map(Some)),
            None => Ok(None),
        };
        // SAFETY: the extension lends the request for the call.
        let answered = call.artifact(unsafe { request.as_str() }, given);
        let status = match &answered {
            Ok(_) => Status::OK,
            Err(e) if e.kind() == ErrorKind::Cancelled => Status::CANCELLED,
            Err(_) => Status::FAILED,
        };
        call.reply = answered.unwrap_or_else(|e| e.message().to_owned());
        // SAFETY: checked non-null above; the extension lends it for the call. The text is the
        // call's, which keeps it until the next.
        unsafe { reply.write(Str::of(&call.reply)) };
        status
    })
}
