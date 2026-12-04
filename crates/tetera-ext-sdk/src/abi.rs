//! ABI 1: the C boundary between Tetera and a Rust extension's library (ADR-0026).
//!
//! - **One symbol,** [`SYMBOL`], an [`Entry`]: it gives the extension's table, which lives as
//!   long as the library.
//! - **The extension's table,** [`ExtensionTable`]: its ABI version first, then `describe`,
//!   `prepare`, `run` and `release`.
//! - **The host's table,** [`HostTable`], lent to every call with the call's context: its ABI
//!   version first, then `describe`, `output`, `fail` and `log`.
//! - **Values,** [`Value`]: the pipeline's, each in one layout, its [`Kind`] saying which
//!   fields it uses. A frame or an image on the GPU (P2.03c) is a device kind, its `data` a
//!   device address and its `stride` its pitch.
//! - **Statuses,** [`Status`]: OK, FAILED, PANICKED, CANCELLED.
//! - **The GPU,** for an extension with the `gpu` permission (P2.03b): device buffers, modules
//!   from bytes, and launches, through the host's table; [`Launch`] and [`Arg`].
//! - **The instrument,** for a workflow of an extension with the `instrument` permission
//!   (P2.06a): one function, its requests and answers JSON ([`crate::instrument`]).
//!
//! **Ownership:** the host owns every buffer. Inputs are lent for a call; outputs are made by
//! the host through `output`, filled by the extension, and kept by the host. Text, a [`Str`],
//! is borrowed for the call both ways. Nothing is freed across the boundary.
//!
//! **Versions:** every table starts with its ABI version, and the host loads only its own.
//! **ABI 1 is frozen** since Milestone 2's close (P2.08b, Q56): extensions are built against it,
//! so nothing here changes, and a change is ABI 2. Tests pin every layout, number and function.
//!
//! **Kinds and statuses are numbers,** not Rust enums: a value the other side sends that this
//! one doesn't know must be refused, never read as a variant that isn't there.

use std::ffi::c_void;

/// This SDK's ABI version.
pub const ABI: u32 = 1;

/// The name of the one symbol an extension's library exports, with its nul.
pub const SYMBOL: &[u8] = b"tetera_extension\0";

/// What [`SYMBOL`] is: it gives the extension's table, or null if it can't.
pub type Entry = unsafe extern "C" fn() -> *const ExtensionTable;

/// The host's context for one call, opaque to the extension, given back to each of the host's
/// functions.
pub type Ctx = *mut c_void;

/// How a call ended.
#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Status(pub u32);

impl Status {
    /// It did what it was asked.
    pub const OK: Status = Status(0);
    /// It failed, and said why through the host's `fail`.
    pub const FAILED: Status = Status(1);
    /// It panicked; the panic was caught, and its message given through the host's `fail`.
    pub const PANICKED: Status = Status(2);
    /// The run was cancelled (P2.06a).
    pub const CANCELLED: Status = Status(3);
}

/// Text borrowed for a call: UTF-8, not nul-terminated.
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct Str {
    /// Its first byte; anything, if `len` is 0.
    pub ptr: *const u8,
    /// Its length in bytes.
    pub len: usize,
}

impl Str {
    /// `text`, borrowed: it must outlive the call it is lent to.
    pub fn of(text: &str) -> Self {
        Self {
            ptr: text.as_ptr(),
            len: text.len(),
        }
    }

    /// The text, if it is UTF-8.
    ///
    /// # Safety
    ///
    /// `ptr` must point at `len` readable bytes that stay unchanged for `'a`, or `len` must
    /// be 0.
    pub unsafe fn as_str<'a>(self) -> Option<&'a str> {
        if self.len == 0 {
            return Some("");
        }
        if self.ptr.is_null() {
            return None;
        }
        // SAFETY: the caller promises `len` readable bytes at `ptr`, unchanged for `'a`.
        let bytes = unsafe { std::slice::from_raw_parts(self.ptr, self.len) };
        std::str::from_utf8(bytes).ok()
    }
}

/// What a [`Value`] holds.
#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Kind(pub u32);

impl Kind {
    /// Nothing.
    pub const NONE: Kind = Kind(0);
    /// A raw mosaic: 16-bit sites, `bits` of each significant, its first 2 × 2 tile `bayer`.
    pub const RAW: Kind = Kind(1);
    /// An image of `u8` samples, `channels` to a pixel.
    pub const U8: Kind = Kind(2);
    /// An image of `u16` samples.
    pub const U16: Kind = Kind(3);
    /// An image of `f32` samples.
    pub const F32: Kind = Kind(4);
    /// One number, `scalar`.
    pub const SCALAR: Kind = Kind(5);
    /// Named numbers, `text` as a JSON object of numbers.
    pub const TABLE: Kind = Kind(6);
    /// The bit that puts a frame or an image on the host's GPU (P2.03c): its `data` a device
    /// address, its `stride` its pitch, its `len` the bytes there.
    pub const DEVICE: u32 = 0x100;
    /// A raw mosaic on the GPU.
    pub const DEVICE_RAW: Kind = Kind(Self::DEVICE | 1);
    /// An image of `u8` samples on the GPU.
    pub const DEVICE_U8: Kind = Kind(Self::DEVICE | 2);
    /// An image of `u16` samples on the GPU.
    pub const DEVICE_U16: Kind = Kind(Self::DEVICE | 3);
    /// An image of `f32` samples on the GPU.
    pub const DEVICE_F32: Kind = Kind(Self::DEVICE | 4);

    /// Whether it is on the GPU.
    pub fn on_device(self) -> bool {
        self.0 & Self::DEVICE != 0
    }

    /// The same kind on the host: a device kind's frame or image, any other kind itself.
    pub fn on_host(self) -> Kind {
        Kind(self.0 & !Self::DEVICE)
    }

    /// The same kind on the GPU, if it is a frame or an image.
    pub fn on_gpu(self) -> Option<Kind> {
        matches!(self, Self::RAW | Self::U8 | Self::U16 | Self::F32)
            .then_some(Kind(self.0 | Self::DEVICE))
    }
}

/// A raw mosaic's first 2 × 2 tile, in [`Value::bayer`].
pub mod bayer {
    /// Red, green; green, blue.
    pub const RGGB: u32 = 0;
    /// Blue, green; green, red.
    pub const BGGR: u32 = 1;
    /// Green, red; blue, green.
    pub const GRBG: u32 = 2;
    /// Green, blue; red, green.
    pub const GBRG: u32 = 3;
}

/// A value on a port, in one layout for every [`Kind`].
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct Value {
    /// What it holds; the fields it doesn't use are zero.
    pub kind: Kind,
    /// An image's samples to a pixel: 1, 3 or 4. A mosaic's: 1.
    pub channels: u32,
    /// Pixels, or sites, in a row.
    pub width: u32,
    /// Rows.
    pub height: u32,
    /// Bytes from one row's start to the next's: at least `width × channels × the sample's
    /// size`.
    pub stride: usize,
    /// A mosaic's first 2 × 2 tile, one of [`bayer`]'s.
    pub bayer: u32,
    /// A mosaic's significant bits, 1 to 16.
    pub bits: u32,
    /// The samples, row after row, owned by the host: read only for an input, written by
    /// the extension for an output. For a device kind, their device address on the host's
    /// GPU, which the extension's kernels alone may touch.
    pub data: *mut u8,
    /// The bytes at `data`: `stride × height`.
    pub len: usize,
    /// A scalar's number.
    pub scalar: f64,
    /// A table's JSON.
    pub text: Str,
}

impl Value {
    /// Nothing: every field zero.
    pub const NONE: Value = Value {
        kind: Kind::NONE,
        channels: 0,
        width: 0,
        height: 0,
        stride: 0,
        bayer: 0,
        bits: 0,
        data: std::ptr::null_mut(),
        len: 0,
        scalar: 0.0,
        text: Str {
            ptr: std::ptr::null(),
            len: 0,
        },
    };
}

/// A log record's level, for the host's `log`.
pub mod level {
    /// An error.
    pub const ERROR: u32 = 1;
    /// A warning.
    pub const WARN: u32 = 2;
    /// Information.
    pub const INFO: u32 = 3;
    /// Detail, for debugging.
    pub const DEBUG: u32 = 4;
}

/// The host's functions, lent to every call. Each catches its own panics: none unwinds into
/// the extension.
#[repr(C)]
#[derive(Debug)]
pub struct HostTable {
    /// The host's ABI version.
    pub abi: u32,
    /// Zero.
    pub reserved: u32,
    /// Takes the extension's description, as JSON, during `describe`.
    pub describe: unsafe extern "C" fn(ctx: Ctx, json: Str) -> Status,
    /// Makes output `index`'s buffer, as `spec` says: `out` is the value to fill, its `data`
    /// the host's. Each output is made once.
    pub output:
        unsafe extern "C" fn(ctx: Ctx, index: usize, spec: *const Value, out: *mut Value) -> Status,
    /// Takes why the call failed.
    pub fail: unsafe extern "C" fn(ctx: Ctx, why: Str),
    /// Writes `message` into the server's log at `level`, with the extension's id.
    pub log: unsafe extern "C" fn(ctx: Ctx, level: u32, message: Str),
    /// Allocates `bytes` on the host's GPU, under the extensions' budget, for this call:
    /// `buffer` is set to its device pointer. Freed by `gpu_free`, or at the call's end
    /// (P2.03b, ADR-0027). The GPU functions need the `gpu` permission.
    pub gpu_alloc: unsafe extern "C" fn(ctx: Ctx, bytes: usize, buffer: *mut u64) -> Status,
    /// Frees `buffer`, one of this call's.
    pub gpu_free: unsafe extern "C" fn(ctx: Ctx, buffer: u64) -> Status,
    /// Copies `len` bytes from `src` into `buffer`, from `offset`.
    pub gpu_upload: unsafe extern "C" fn(
        ctx: Ctx,
        buffer: u64,
        offset: usize,
        src: *const u8,
        len: usize,
    ) -> Status,
    /// Copies `len` bytes of `buffer`, from `offset`, into `dst`, once the stream's work before
    /// it has run.
    pub gpu_download: unsafe extern "C" fn(
        ctx: Ctx,
        buffer: u64,
        offset: usize,
        dst: *mut u8,
        len: usize,
    ) -> Status,
    /// Loads a module from its `len` bytes at `image`, a fat binary, a cubin or PTX text:
    /// `module` is set to its handle, the extension's for as long as the server runs. The same
    /// bytes give the same handle.
    pub gpu_module:
        unsafe extern "C" fn(ctx: Ctx, image: *const u8, len: usize, module: *mut u64) -> Status,
    /// Finds kernel `name` in `module`: `kernel` is set to its handle, the extension's for as
    /// long as the server runs, and `params` to how many parameters it takes.
    pub gpu_kernel: unsafe extern "C" fn(
        ctx: Ctx,
        module: u64,
        name: Str,
        kernel: *mut u64,
        params: *mut usize,
    ) -> Status,
    /// Launches `kernel` on the host's stream, as `launch` says, with `count` arguments at
    /// `args`, counted and each sized against the kernel's parameters.
    pub gpu_launch: unsafe extern "C" fn(
        ctx: Ctx,
        kernel: u64,
        launch: *const Launch,
        args: *const Arg,
        count: usize,
    ) -> Status,
    /// Asks the instrument for `request`, JSON, during a workflow's run: `reply` is set to the
    /// answer, JSON, lent until the next call of this, or to why it failed. `frame` is set to
    /// the frame a snap took, lent until it is released, or to nothing (P2.06a, ADR-0029).
    pub instrument:
        unsafe extern "C" fn(ctx: Ctx, request: Str, reply: *mut Str, frame: *mut Value) -> Status,
    /// Takes a workflow's result, as JSON, during its run.
    pub result: unsafe extern "C" fn(ctx: Ctx, json: Str) -> Status,
    /// Begins, gives a part of, finishes or drops an artifact, as `request`, JSON, says, during
    /// a node's run or a workflow's. `pixels` is a part's samples, lent for the call, or null.
    /// `reply` is set to the artifact's id, lent until the next call of this, or to why it
    /// failed (P2.07a′, ADR-0030).
    pub artifact: unsafe extern "C" fn(
        ctx: Ctx,
        request: Str,
        pixels: *const Value,
        reply: *mut Str,
    ) -> Status,
}

/// A kernel's launch: its grid, its blocks, and its shared memory (P2.03b).
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Launch {
    /// Blocks in the grid, x, y and z.
    pub grid: [u32; 3],
    /// Threads in a block, x, y and z.
    pub block: [u32; 3],
    /// Dynamic shared memory, bytes.
    pub shared: u32,
    /// Zero.
    pub reserved: u32,
}

/// A kernel's argument: where its value is, and its size in bytes, which must be the
/// kernel's parameter's (P2.03b).
#[repr(C)]
#[derive(Debug, Clone, Copy)]
pub struct Arg {
    /// Its value, lent for the launch.
    pub value: *const c_void,
    /// Its size.
    pub size: usize,
}

/// The extension's functions. Each catches its own panics: none unwinds into the host.
#[repr(C)]
#[derive(Debug)]
pub struct ExtensionTable {
    /// The extension's ABI version, read before anything else.
    pub abi: u32,
    /// Zero.
    pub reserved: u32,
    /// Gives the extension's description, as JSON, through the host's `describe`.
    pub describe: unsafe extern "C" fn(host: *const HostTable, ctx: Ctx) -> Status,
    /// Prepares node `node` with its parameters, `params` as JSON: `step` is set to the step,
    /// which may keep state between runs.
    pub prepare: unsafe extern "C" fn(
        host: *const HostTable,
        ctx: Ctx,
        node: Str,
        params: Str,
        step: *mut *mut c_void,
    ) -> Status,
    /// Runs `step` on `count` inputs at `inputs`, lent for the call: its outputs made through
    /// the host's `output`.
    pub run: unsafe extern "C" fn(
        host: *const HostTable,
        ctx: Ctx,
        step: *mut c_void,
        inputs: *const Value,
        count: usize,
    ) -> Status,
    /// Drops `step`, once.
    pub release: unsafe extern "C" fn(step: *mut c_void),
    /// Checks workflow `workflow`'s parameters, `params` as JSON, without running it. It and
    /// `work` are called only if the description has workflows (P2.06a).
    pub check: unsafe extern "C" fn(
        host: *const HostTable,
        ctx: Ctx,
        workflow: Str,
        params: Str,
    ) -> Status,
    /// Runs workflow `workflow` with its parameters, on the instrument the host's
    /// `instrument` reaches. Its result is given through the host's `result`.
    pub work: unsafe extern "C" fn(
        host: *const HostTable,
        ctx: Ctx,
        workflow: Str,
        params: Str,
    ) -> Status,
}
