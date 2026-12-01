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
//! Steps on values come in P2.02b; the safe node trait in P2.02c.

pub mod abi;

use abi::{Ctx, HostTable, Status, Str};
use serde::{Deserialize, Serialize};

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
    /// Its UI panels.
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

    /// Tells the host why the call failed.
    pub fn fail(&self, why: &str) {
        // SAFETY: as for `log`.
        unsafe { (self.table.fail)(self.ctx, Str::of(why)) }
    }

    fn describe(&self, json: &str) -> Status {
        // SAFETY: as for `log`.
        unsafe { (self.table.describe)(self.ctx, Str::of(json)) }
    }
}

/// A Rust extension: what it gives. One value of it is made, the first time the host asks,
/// and kept as long as the library, so it is shared between threads.
pub trait Extension: Send + Sync + 'static {
    /// What it gives: the names must be exactly its manifest's `provides`.
    fn describe(&self) -> Description;
}

/// Exports `$extension`, an expression making an [`Extension`], as the library's one symbol
/// and its table. Use it once, in a `cdylib`; the crate needs no unsafe code of its own.
#[macro_export]
macro_rules! export {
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
    use super::{Extension, Host};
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
    /// `host` must be the host's table, or null, for the length of the call.
    unsafe fn host<'a>(host: *const HostTable, ctx: Ctx) -> Option<Host<'a>> {
        // SAFETY: the caller promises the table is the host's, or null, for the call.
        unsafe { host.as_ref() }.map(|table| Host { table, ctx })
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

    unsafe extern "C" fn prepare(
        host_table: *const HostTable,
        ctx: Ctx,
        node: Str,
        _params: Str,
        _step: *mut *mut c_void,
    ) -> Status {
        // SAFETY: the host lends its table and the node's name for this call.
        let (host, node) = unsafe { (host(host_table, ctx), node.as_str()) };
        guarded(host.as_ref(), || {
            if let Some(host) = &host {
                host.fail(&format!(
                    "`{}`: this SDK's extensions run no steps until P2.02b",
                    node.unwrap_or("?")
                ));
            }
            Status::FAILED
        })
    }

    unsafe extern "C" fn run(
        host_table: *const HostTable,
        ctx: Ctx,
        _step: *mut c_void,
        _inputs: *const Value,
        _count: usize,
    ) -> Status {
        // SAFETY: the host lends its table for this call.
        let host = unsafe { host(host_table, ctx) };
        guarded(host.as_ref(), || {
            if let Some(host) = &host {
                host.fail("this SDK's extensions run no steps until P2.02b");
            }
            Status::FAILED
        })
    }

    unsafe extern "C" fn release(_step: *mut c_void) {}
}

#[cfg(test)]
mod tests;
