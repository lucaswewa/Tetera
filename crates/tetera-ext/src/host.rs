//! The host's table (ADR-0026): the functions Tetera lends an extension for each call, with
//! the call's context.
//!
//! Each catches its own panics, so that none unwinds into the extension's code: a panic is
//! the call's failure, and the server goes on.
//!
//! The GPU's functions (P2.03b) are lent to a node's `prepare` and `run`, each through the
//! extension's access, its buffers the call's ([`crate::gpu`]).

use crate::gpu::{Access, Buffers};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use tetera_ext_sdk::__glue::message;
use tetera_ext_sdk::abi::{self, Arg, Ctx, HostTable, Launch, Status, Str, Value};
use tetera_ext_sdk::owned::{Data, MAX_OUTPUTS};

/// What one call to an extension told the host: its context, lent to the host's functions.
#[derive(Debug, Default)]
pub(crate) struct Call {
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
    pub outputs: Vec<Option<Data>>,
    /// The extension's GPU, lent to a node's `prepare` and `run` (P2.03b).
    pub gpu: Option<Arc<Access>>,
    /// The device buffers the call allocated, freed when it ends.
    pub buffers: Buffers,
}

impl Call {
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
};

/// Runs `body` on the call `ctx` is, as the host's function `function`, its panic caught and
/// kept as one of the call's failures.
fn guarded(ctx: Ctx, function: &'static str, body: impl FnOnce(&mut Call) -> Status) -> Status {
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
        let refuse = |call: &mut Call, why: String| {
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
        let mut made = match Data::made(spec) {
            Ok(made) => made,
            Err(why) => return refuse(call, why),
        };
        let mut value = match made.lend(&mut Vec::new()) {
            Ok(value) => value,
            Err(why) => return refuse(call, why),
        };
        value.data = made.samples_mut();
        // A table's JSON, lent above, is gone with this call: the extension wrote it.
        value.text = Str {
            ptr: std::ptr::null(),
            len: 0,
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
