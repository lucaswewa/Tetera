//! The SDK a Rust extension of Tetera builds against, L3 (plan §6.12, ADR-0026).
//!
//! - [`abi`]: ABI 1, the C boundary: the tables, values and statuses both sides agree on.
//! - **The glue,** so that an extension's crate builds without unsafe code, as every crate
//!   outside the few allowed it must: an extension implements [`Extension`], and [`export!`]
//!   expands into the library's one symbol and its table, every call guarded against a panic.
//!
//! ```ignore
//! struct Hello;
//!
//! impl tetera_ext_sdk::Extension for Hello {
//!     fn describe(&self) -> tetera_ext_sdk::Description {
//!         tetera_ext_sdk::Description::nodes(["hello.greet"])
//!     }
//! }
//!
//! tetera_ext_sdk::export!(Hello);
//! ```
//!
//! - [`values`]: a step's inputs, read through checked views, and its outputs, written the
//!   same way (P2.02b).
//!
//! - [`node`]: the safe node trait, its descriptor in the pipeline's JSON and its parameters'
//!   schema; `export!(nodes: [A, B])` (P2.02c).
//! - [`memory`]: a node run without Tetera, for its author's tests (P2.02c).
//! - [`owned`]: the host's values, which Tetera's host and the in-memory one both hold.
//! - [`workflow`]: the safe workflow trait, and [`instrument`], what a workflow drives, for an
//!   extension with the `instrument` permission (P2.06a).
//! - [`artifact`]: tables, annotations, images and other outputs that a node or a workflow makes,
//!   and the host keeps (P2.07a′).
//! - [`gpu`]: the host's GPU, for an extension with the `gpu` permission: device buffers,
//!   modules, kernels and launches, through the host's table (P2.03b).
//! - [`stack`]: a z-stack in a dataset, its frames from the lowest and the z of each (P3.07b).

pub mod abi;
pub mod artifact;
pub mod gpu;
pub mod instrument;
pub mod memory;
pub mod node;
pub mod owned;
pub mod stack;
pub mod values;
pub mod workflow;

use abi::{Ctx, HostTable, Status, Str};
pub use gpu::{Arg, DeviceBuffer, Gpu, Kernel, Launch, Module};
pub use instrument::{Instrument, Stop};
pub use memory::{InMemory, prepare_in_memory, run_in_memory};
pub use node::{Backends, Node, NodeDescriptor, Nodes, Port, PortType, Sample};
pub use owned::Data;
use serde::{Deserialize, Serialize};
pub use values::{DeviceValue, Format, Image, ImageMut, Input, Outputs, Raw, RawMut};
pub use workflow::{Workflow, WorkflowDescriptor};

/// What an extension gives, each by its id: the names must be exactly its manifest's
/// `provides`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Description {
    /// Its pipeline nodes.
    #[serde(default)]
    pub nodes: Vec<Item>,
    /// Its workflows.
    #[serde(default)]
    pub workflows: Vec<Item>,
    /// Not read: its UI panels are files of its package, `panels/<id>.json` (P2.07b).
    #[serde(default)]
    pub panels: Vec<Item>,
}

impl Description {
    /// Nodes `ids`, and nothing else.
    pub fn nodes<'a>(ids: impl IntoIterator<Item = &'a str>) -> Self {
        Self {
            nodes: ids.into_iter().map(Item::new).collect(),
            ..Self::default()
        }
    }
}

/// One thing an extension gives: its id, and what more it says of it, which later phases read
/// (a node's descriptor, P2.02c).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Item {
    /// Its dotted id.
    pub id: String,
    /// What more it says.
    #[serde(flatten)]
    pub more: serde_json::Map<String, serde_json::Value>,
}

impl Item {
    /// Id `id`, and nothing more.
    pub fn new(id: &str) -> Self {
        Self {
            id: id.to_owned(),
            more: serde_json::Map::new(),
        }
    }
}

/// A log record's level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// An error.
    Error,
    /// A warning.
    Warn,
    /// Information.
    Info,
    /// Detail, for debugging.
    Debug,
}

/// The host, during one call: its functions, safely.
pub struct Host<'a> {
    table: &'a HostTable,
    ctx: Ctx,
}

impl Host<'_> {
    /// Writes `message` into the server's log at `level`, with the extension's id.
    pub fn log(&self, level: Level, message: &str) {
        let level = match level {
            Level::Error => abi::level::ERROR,
            Level::Warn => abi::level::WARN,
            Level::Info => abi::level::INFO,
            Level::Debug => abi::level::DEBUG,
        };
        // SAFETY: the table and its context are the host's for this call (`__glue::host`),
        // and the message outlives it.
        unsafe { (self.table.log)(self.ctx, level, Str::of(message)) }
    }

    /// The host's GPU, for this call (P2.03b): each of its functions needs the `gpu`
    /// permission, and a server with a GPU, or is refused with why.
    pub fn gpu(&self) -> gpu::Gpu<'_> {
        gpu::Gpu::new(self.table, self.ctx)
    }

    /// The artifacts that this run of a node makes (P2.07a′).
    pub fn artifacts(&self) -> artifact::Artifacts<'_> {
        artifact::Artifacts::new(self.table, self.ctx)
    }

    /// Tells the host why the call failed.
    pub fn fail(&self, why: &str) {
        // SAFETY: as for `log`.
        unsafe { (self.table.fail)(self.ctx, Str::of(why)) }
    }

    fn describe(&self, json: &str) -> Status {
        // SAFETY: as for `log`.
        unsafe { (self.table.describe)(self.ctx, Str::of(json)) }
    }

    fn result(&self, json: &str) -> Status {
        // SAFETY: as for `log`.
        unsafe { (self.table.result)(self.ctx, Str::of(json)) }
    }
}

/// A Rust extension: what it gives, and its nodes' steps. One value of it is made, the first
/// time the host asks, and kept as long as the library, so it is shared between threads.
pub trait Extension: Send + Sync + 'static {
    /// What it gives: the names must be exactly its manifest's `provides`.
    fn describe(&self) -> Description;

    /// Prepares node `node` with its parameters, `params`, JSON as the recipe gives them: a
    /// step, or why not.
    fn prepare(&self, node: &str, params: &str) -> Result<Box<dyn Step>, String> {
        let _ = params;
        Err(format!("this extension runs no node `{node}`"))
    }

    /// Whether workflow `workflow` can run with its parameters, `params`, JSON: or why not.
    fn check(&self, workflow: &str, params: &str) -> Result<(), String> {
        let _ = params;
        Err(format!("this extension runs no workflow `{workflow}`"))
    }

    /// Runs workflow `workflow` on `instrument`: its result, as JSON, or why it stopped.
    fn work(
        &self,
        workflow: &str,
        params: &str,
        instrument: &Instrument<'_>,
    ) -> Result<serde_json::Value, Stop> {
        let _ = (params, instrument);
        Err(format!("this extension runs no workflow `{workflow}`").into())
    }
}

/// A node, prepared: it runs on inputs, making outputs, and may keep state between runs. The
/// host runs a step from one thread at a time, and drops it once.
pub trait Step: Send {
    /// Runs on `inputs`, lent for the call, making `outputs`: or why not.
    fn run(
        &mut self,
        host: &Host<'_>,
        inputs: &[Input<'_>],
        outputs: &mut Outputs<'_>,
    ) -> Result<(), String>;
}

/// Exports an extension as the library's one symbol and its table. Use it once, in a
/// `cdylib`; the crate needs no unsafe code of its own.
///
/// - `export!(nodes: [A, B])`: an extension of [`Node`]s, its description their descriptors.
/// - `export!(nodes: [A], workflows: [B])`, `export!(workflows: [B])`: the same, with
///   [`Workflow`]s.
/// - `export!(e)`: `e`, an expression making an [`Extension`] of one's own.
#[macro_export]
macro_rules! export {
    (nodes: [$($node:expr),+ $(,)?]) => {
        $crate::export!($crate::Nodes::new()$(.with($node))+);
    };
    (workflows: [$($workflow:expr),+ $(,)?]) => {
        $crate::export!($crate::Nodes::new()$(.with_workflow($workflow))+);
    };
    (nodes: [$($node:expr),+ $(,)?], workflows: [$($workflow:expr),+ $(,)?]) => {
        $crate::export!($crate::Nodes::new()$(.with($node))+$(.with_workflow($workflow))+);
    };
    ($extension:expr) => {
        /// The library's one symbol: its table (ADR-0026).
        #[unsafe(no_mangle)]
        pub extern "C" fn tetera_extension() -> *const $crate::abi::ExtensionTable {
            $crate::__glue::table(|| -> ::std::boxed::Box<dyn $crate::Extension> {
                ::std::boxed::Box::new($extension)
            })
        }
    };
}

/// Exports a table claiming ABI `$abi`, its functions all failing: for the host's tests of a
/// library built for another ABI. Not for extensions.
#[doc(hidden)]
#[macro_export]
macro_rules! __export_abi {
    ($abi:expr) => {
        /// A table of another ABI, for the host's tests.
        #[unsafe(no_mangle)]
        pub extern "C" fn tetera_extension() -> *const $crate::abi::ExtensionTable {
            static TABLE: $crate::abi::ExtensionTable = $crate::__glue::table_of($abi);
            &TABLE
        }
    };
}

/// What [`export!`] expands into calls: the table, and each of its functions guarded against a
/// panic. Not for extensions to call.
#[doc(hidden)]
pub mod __glue {
    use super::{Extension, Host, Input, Instrument, Step, Stop};
    use crate::abi::{self, Ctx, ExtensionTable, HostTable, Status, Str, Value};
    use std::any::Any;
    use std::ffi::c_void;
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::sync::OnceLock;

    /// The extension, made the first time the host asks for the table.
    static EXTENSION: OnceLock<Box<dyn Extension>> = OnceLock::new();

    static TABLE: ExtensionTable = table_of(abi::ABI);

    /// This SDK's table, claiming ABI `abi`.
    pub const fn table_of(abi: u32) -> ExtensionTable {
        ExtensionTable {
            abi,
            reserved: 0,
            describe,
            prepare,
            run,
            release,
            check,
            work,
        }
    }

    /// The table, the extension made by `make` first; null if making it panicked.
    pub fn table(make: fn() -> Box<dyn Extension>) -> *const ExtensionTable {
        let made = catch_unwind(|| {
            EXTENSION.get_or_init(make);
        });
        match made {
            Ok(()) => &TABLE,
            Err(_) => std::ptr::null(),
        }
    }

    /// A panic's message.
    pub fn message(panic: &(dyn Any + Send)) -> String {
        panic
            .downcast_ref::<&str>()
            .map(|s| (*s).to_owned())
            .or_else(|| panic.downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "a panic without a message".to_owned())
    }

    /// The host for this call, from what it lent.
    ///
    /// # Safety
    ///
    /// `host` must be the host's table, or null, for the length of the call. A table of
    /// another ABI is refused: none is given.
    unsafe fn host<'a>(host: *const HostTable, ctx: Ctx) -> Option<Host<'a>> {
        // SAFETY: the caller promises the table is the host's, or null, for the call.
        let table = unsafe { host.as_ref() }?;
        // A host of another ABI: nothing of its table but its version is read (P2.02c).
        (table.abi == abi::ABI).then_some(Host { table, ctx })
    }

    /// Runs `call` with the host, its panic caught and told to the host as the call's failure.
    fn guarded(host: Option<&Host<'_>>, call: impl FnOnce() -> Status) -> Status {
        match catch_unwind(AssertUnwindSafe(call)) {
            Ok(status) => status,
            Err(panic) => {
                if let Some(host) = host {
                    host.fail(&format!("it panicked: {}", message(panic.as_ref())));
                }
                Status::PANICKED
            }
        }
    }

    unsafe extern "C" fn describe(host_table: *const HostTable, ctx: Ctx) -> Status {
        // SAFETY: the host lends its table for this call.
        let Some(host) = (unsafe { host(host_table, ctx) }) else {
            return Status::FAILED;
        };
        guarded(Some(&host), || {
            let Some(extension) = EXTENSION.get() else {
                host.fail("the extension wasn't made");
                return Status::FAILED;
            };
            match serde_json::to_string(&extension.describe()) {
                Ok(json) => host.describe(&json),
                Err(e) => {
                    host.fail(&format!("its description won't serialise: {e}"));
                    Status::FAILED
                }
            }
        })
    }

    /// A step, as the glue keeps it behind the handle the host holds.
    type Kept = Box<dyn Step>;

    unsafe extern "C" fn prepare(
        host_table: *const HostTable,
        ctx: Ctx,
        node: Str,
        params: Str,
        step: *mut *mut c_void,
    ) -> Status {
        // SAFETY: the host lends its table, the node's name and the parameters for this call.
        let (host, node, params) =
            unsafe { (host(host_table, ctx), node.as_str(), params.as_str()) };
        let Some(host) = host else {
            return Status::FAILED;
        };
        guarded(Some(&host), || {
            let (Some(extension), Some(node), Some(params), false) =
                (EXTENSION.get(), node, params, step.is_null())
            else {
                host.fail(
                    "the call to `prepare` isn't ABI 1's: no extension, node, parameters or step",
                );
                return Status::FAILED;
            };
            match extension.prepare(node, params) {
                Ok(made) => {
                    let kept: *mut Kept = Box::into_raw(Box::new(made));
                    // SAFETY: the host lends the step's place for this call, checked non-null.
                    unsafe { step.write(kept.cast()) };
                    Status::OK
                }
                Err(why) => {
                    host.fail(&why);
                    Status::FAILED
                }
            }
        })
    }

    unsafe extern "C" fn run(
        host_table: *const HostTable,
        ctx: Ctx,
        step: *mut c_void,
        inputs: *const Value,
        count: usize,
    ) -> Status {
        // SAFETY: the host lends its table for this call.
        let Some(host) = (unsafe { host(host_table, ctx) }) else {
            return Status::FAILED;
        };
        guarded(Some(&host), || {
            if step.is_null() || (inputs.is_null() && count > 0) {
                host.fail("the call to `run` isn't ABI 1's: no step, or no inputs");
                return Status::FAILED;
            }
            // SAFETY: the handle is one `prepare` made and the host hasn't released, and the
            // host runs a step from one thread at a time, so nothing else holds it.
            let step = unsafe { &mut *step.cast::<Kept>() };
            let lent: &[Value] = if count == 0 {
                &[]
            } else {
                // SAFETY: the host lends `count` inputs at `inputs` for the call.
                unsafe { std::slice::from_raw_parts(inputs, count) }
            };
            let mut read = Vec::with_capacity(lent.len());
            for (i, value) in lent.iter().enumerate() {
                // SAFETY: the host lends each input's samples and text for the call.
                match unsafe { Input::read(value) } {
                    Ok(input) => read.push(input),
                    Err(why) => {
                        host.fail(&format!("input {i}: {why}"));
                        return Status::FAILED;
                    }
                }
            }
            // SAFETY: the table and its context are the host's for this call.
            let mut outputs = unsafe { crate::Outputs::new(host.table, ctx) };
            match step.run(&host, &read, &mut outputs) {
                Ok(()) => Status::OK,
                Err(why) => {
                    host.fail(&why);
                    Status::FAILED
                }
            }
        })
    }

    /// Calls `call` with the host, the extension, and workflow `workflow` and its parameters,
    /// for the host's function `function`.
    ///
    /// # Safety
    ///
    /// The host must lend its table, and both texts, for this call.
    unsafe fn on_workflow(
        host_table: *const HostTable,
        ctx: Ctx,
        texts: [Str; 2],
        function: &str,
        call: impl FnOnce(&Host<'_>, &dyn Extension, &str, &str) -> Status,
    ) -> Status {
        // SAFETY: as the caller promises.
        let (host, [workflow, params]) =
            unsafe { (host(host_table, ctx), texts.map(|t| t.as_str())) };
        let Some(host) = host else {
            return Status::FAILED;
        };
        guarded(Some(&host), || {
            let (Some(extension), Some(workflow), Some(params)) =
                (EXTENSION.get(), workflow, params)
            else {
                host.fail(&format!(
                    "the call to `{function}` isn't ABI 1's: no extension, workflow or parameters"
                ));
                return Status::FAILED;
            };
            call(&host, extension.as_ref(), workflow, params)
        })
    }

    unsafe extern "C" fn check(
        host_table: *const HostTable,
        ctx: Ctx,
        workflow: Str,
        params: Str,
    ) -> Status {
        let check = |host: &Host<'_>, extension: &dyn Extension, workflow: &str, params: &str| {
            extension
                .check(workflow, params)
                .map_or_else(|why| failed(host, &why), |()| Status::OK)
        };
        // SAFETY: the host lends its table and both texts for this call.
        unsafe { on_workflow(host_table, ctx, [workflow, params], "check", check) }
    }

    unsafe extern "C" fn work(
        host_table: *const HostTable,
        ctx: Ctx,
        workflow: Str,
        params: Str,
    ) -> Status {
        let work = |host: &Host<'_>, extension: &dyn Extension, workflow: &str, params: &str| {
            // SAFETY: the table and its context are the host's for this call, on this thread.
            let instrument = unsafe { Instrument::new(host.table, ctx) };
            match extension.work(workflow, params, &instrument) {
                Ok(result) => host.result(&result.to_string()),
                Err(Stop::Cancelled) => Status::CANCELLED,
                Err(Stop::Failed(why)) => failed(host, &why),
            }
        };
        // SAFETY: the host lends its table and both texts for this call.
        unsafe { on_workflow(host_table, ctx, [workflow, params], "work", work) }
    }

    /// Says why the call failed.
    fn failed(host: &Host<'_>, why: &str) -> Status {
        host.fail(why);
        Status::FAILED
    }

    unsafe extern "C" fn release(step: *mut c_void) {
        if step.is_null() {
            return;
        }
        // A step that panics as it drops has no host to tell: the panic is caught, and dropped.
        let _ = catch_unwind(|| {
            // SAFETY: the handle is one `prepare` made, and the host releases each once.
            drop(unsafe { Box::from_raw(step.cast::<Kept>()) });
        });
    }
}

#[cfg(test)]
mod tests;
