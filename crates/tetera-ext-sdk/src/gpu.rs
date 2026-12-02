//! The host's GPU, in safe Rust (P2.03b, ADR-0027): device buffers that free themselves,
//! modules from an extension's bytes, kernels found by name, and launches on the host's
//! stream, all through the host's table. The extension links no CUDA.
//!
//! - **Each function needs the `gpu` permission,** and a server with a GPU. Refused, the host
//!   says why in the call's failure, and the function gives an error.
//! - **A buffer is the call's:** it frees itself when it drops, and the host frees any left at
//!   the call's end. Its size is counted against the extensions' budget while it lives.
//! - **A module and a kernel are the extension's,** as long as the server runs: their handles
//!   may be kept in a step, between runs.
//!
//! ```ignore
//! let gpu = host.gpu();
//! let module = gpu.module(PTX)?;
//! let kernel = gpu.kernel(module, "add_f32")?;
//! let mut samples = gpu.upload(&input)?;
//! let n = input.len() as u32;
//! gpu.launch(kernel, Launch::linear(n, 256), &[Arg::buffer(&samples), Arg::value(&n)])?;
//! samples.download(0, &mut output)?;
//! ```

pub use crate::abi::Launch;
use crate::abi::{self, Ctx, HostTable, Status, Str};
use std::marker::PhantomData;

/// The host's GPU, during one call: from [`Host::gpu`](crate::Host::gpu).
#[derive(Clone, Copy)]
pub struct Gpu<'a> {
    table: &'a HostTable,
    ctx: Ctx,
}

/// A module, loaded from an extension's bytes: its handle, the extension's as long as the
/// server runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Module(u64);

/// A kernel, found by name in a module: its handle, the extension's as long as the server
/// runs, and how many parameters it takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Kernel {
    handle: u64,
    params: usize,
}

impl Kernel {
    /// How many parameters it takes.
    pub fn params(&self) -> usize {
        self.params
    }
}

/// Bytes on the host's GPU, for one call: freed when it drops.
pub struct DeviceBuffer<'a> {
    gpu: Gpu<'a>,
    address: u64,
    len: usize,
}

/// A value a kernel's parameter takes: a number, which any bytes of its size are.
pub trait Param: Copy + sealed::Sealed {}

mod sealed {
    pub trait Sealed {}
}

macro_rules! params {
    ($($t:ty),+) => {$(
        impl sealed::Sealed for $t {}
        impl Param for $t {}
    )+};
}

params!(u8, i8, u16, i16, u32, i32, u64, i64, f32, f64);

/// The bytes of `values`.
fn bytes_of<T: Param>(values: &[T]) -> &[u8] {
    // SAFETY: a `Param` is a number, with no padding, so each of its bytes is initialised;
    // the bytes are borrowed as long as the values.
    unsafe { std::slice::from_raw_parts(values.as_ptr().cast(), size_of_val(values)) }
}

/// The bytes of `values`, to write.
fn bytes_of_mut<T: Param>(values: &mut [T]) -> &mut [u8] {
    // SAFETY: as for `bytes_of`; and any bytes are a valid number, so whatever is written is.
    unsafe { std::slice::from_raw_parts_mut(values.as_mut_ptr().cast(), size_of_val(values)) }
}

/// A kernel's argument, lent for its launch.
#[derive(Clone, Copy)]
pub struct Arg<'a> {
    raw: abi::Arg,
    lent: PhantomData<&'a ()>,
}

impl<'a> Arg<'a> {
    /// A number.
    pub fn value<T: Param>(value: &'a T) -> Self {
        Self {
            raw: abi::Arg {
                value: std::ptr::from_ref(value).cast(),
                size: size_of::<T>(),
            },
            lent: PhantomData,
        }
    }

    /// A buffer's device address.
    pub fn buffer(buffer: &'a DeviceBuffer<'_>) -> Self {
        Self::value(&buffer.address)
    }
}

impl Launch {
    /// A grid of `grid` blocks of `block` threads, each in x, y and z.
    pub fn new(grid: [u32; 3], block: [u32; 3]) -> Self {
        Self {
            grid,
            block,
            shared: 0,
            reserved: 0,
        }
    }

    /// Enough blocks of `block` threads in x for `items` threads.
    pub fn linear(items: u32, block: u32) -> Self {
        Self::new([items.div_ceil(block.max(1)), 1, 1], [block, 1, 1])
    }

    /// With `bytes` of dynamic shared memory.
    pub fn shared(mut self, bytes: u32) -> Self {
        self.shared = bytes;
        self
    }
}

impl<'a> Gpu<'a> {
    /// The GPU of the host whose `table` and `ctx` they are, for a call.
    pub(crate) fn new(table: &'a HostTable, ctx: Ctx) -> Self {
        Self { table, ctx }
    }

    /// `function`'s status as a result.
    fn told(function: &str, status: Status) -> Result<(), String> {
        if status == Status::OK {
            Ok(())
        } else {
            Err(format!(
                "the host's `{function}` refused, saying why in the call's failure"
            ))
        }
    }

    /// `len` zeroed bytes on the GPU.
    pub fn alloc(&self, len: usize) -> Result<DeviceBuffer<'a>, String> {
        let mut address = 0;
        // SAFETY: the table and its context are the host's for this call (`Host::gpu`); the
        // address is written, nothing else.
        let status = unsafe { (self.table.gpu_alloc)(self.ctx, len, &raw mut address) };
        Self::told("gpu_alloc", status)?;
        Ok(DeviceBuffer {
            gpu: *self,
            address,
            len,
        })
    }

    /// `values` copied to a buffer of their own on the GPU.
    pub fn upload<T: Param>(&self, values: &[T]) -> Result<DeviceBuffer<'a>, String> {
        let mut buffer = self.alloc(size_of_val(values))?;
        buffer.upload(0, values)?;
        Ok(buffer)
    }

    /// The module whose bytes are `image`: a fat binary, a cubin or PTX text.
    pub fn module(&self, image: &[u8]) -> Result<Module, String> {
        let mut handle = 0;
        // SAFETY: as for `alloc`; the image is lent for the call.
        let status = unsafe {
            (self.table.gpu_module)(self.ctx, image.as_ptr(), image.len(), &raw mut handle)
        };
        Self::told("gpu_module", status)?;
        Ok(Module(handle))
    }

    /// The kernel called `name` in `module`.
    pub fn kernel(&self, module: Module, name: &str) -> Result<Kernel, String> {
        let (mut handle, mut params) = (0, 0);
        // SAFETY: as for `alloc`; the name is lent for the call.
        let status = unsafe {
            (self.table.gpu_kernel)(
                self.ctx,
                module.0,
                Str::of(name),
                &raw mut handle,
                &raw mut params,
            )
        };
        Self::told("gpu_kernel", status)?;
        Ok(Kernel { handle, params })
    }

    /// Launches `kernel` on the host's stream, as `launch` says, with `args`: as many as it
    /// takes, and its grid and its blocks not empty. The host sizes each argument against
    /// its parameter. It returns once the launch is queued; a buffer's download waits for it.
    pub fn launch(&self, kernel: Kernel, launch: Launch, args: &[Arg<'_>]) -> Result<(), String> {
        if args.len() != kernel.params {
            return Err(format!(
                "the kernel takes {} arguments, and was given {}",
                kernel.params,
                args.len()
            ));
        }
        if launch.grid.contains(&0) || launch.block.contains(&0) {
            return Err(format!(
                "a launch of {:?} blocks of {:?} threads is empty",
                launch.grid, launch.block
            ));
        }
        let raw: Vec<abi::Arg> = args.iter().map(|a| a.raw).collect();
        // SAFETY: as for `alloc`; the launch and the arguments, and what they point to, are
        // lent for the call.
        let status = unsafe {
            (self.table.gpu_launch)(
                self.ctx,
                kernel.handle,
                &raw const launch,
                raw.as_ptr(),
                raw.len(),
            )
        };
        Self::told("gpu_launch", status)
    }
}

impl DeviceBuffer<'_> {
    /// Its device address, as a kernel takes it.
    pub fn address(&self) -> u64 {
        self.address
    }

    /// Its size, in bytes.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether it has no bytes.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// `values` copied into it from byte `offset`.
    pub fn upload<T: Param>(&mut self, offset: usize, values: &[T]) -> Result<(), String> {
        let bytes = bytes_of(values);
        // SAFETY: as for `Gpu::alloc`; the bytes are lent for the call.
        let status = unsafe {
            (self.gpu.table.gpu_upload)(
                self.gpu.ctx,
                self.address,
                offset,
                bytes.as_ptr(),
                bytes.len(),
            )
        };
        Gpu::told("gpu_upload", status)
    }

    /// Its bytes from `offset` copied into `values`, once the work queued before is done.
    pub fn download<T: Param>(&self, offset: usize, values: &mut [T]) -> Result<(), String> {
        let bytes = bytes_of_mut(values);
        // SAFETY: as for `Gpu::alloc`; the bytes are lent for the call, to write.
        let status = unsafe {
            (self.gpu.table.gpu_download)(
                self.gpu.ctx,
                self.address,
                offset,
                bytes.as_mut_ptr(),
                bytes.len(),
            )
        };
        Gpu::told("gpu_download", status)
    }
}

impl Drop for DeviceBuffer<'_> {
    fn drop(&mut self) {
        // SAFETY: as for `Gpu::alloc`: a buffer lives no longer than its call. Refused, it is
        // the host's to free at the call's end.
        unsafe { (self.gpu.table.gpu_free)(self.gpu.ctx, self.address) };
    }
}
