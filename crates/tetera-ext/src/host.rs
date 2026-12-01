//! The host's table (ADR-0026): the functions Tetera lends an extension for each call, with
//! the call's context.
//!
//! Each catches its own panics, so that none unwinds into the extension's code: a panic is
//! the call's failure, and the server goes on.

use std::panic::{AssertUnwindSafe, catch_unwind};
use tetera_ext_sdk::__glue::message;
use tetera_ext_sdk::abi::{self, Ctx, HostTable, Status, Str, Value};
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
