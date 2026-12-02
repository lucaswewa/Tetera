//! The host's GPU, lent to extensions (P2.03b, ADR-0027): the server's CUDA context and
//! stream, device buffers under the extensions' budget, modules from an extension's bytes,
//! and launches with their arguments counted and sized against the kernel's.
//!
//! - **An extension needs the `gpu` permission,** and the server a GPU: else each function
//!   refuses, with why.
//! - **A buffer is its call's:** freed by the extension, or at the call's end, and counted
//!   against the extensions' one budget while it lives.
//! - **A module and a kernel are the extension's** for as long as the server runs: the same
//!   bytes give the same module, and the same name the same kernel. At most [`MAX_MODULES`]
//!   and [`MAX_KERNELS`], as none is ever unloaded.
//! - **The context is made current** on the calling thread by each function, so a step may
//!   run on any thread.
//! - **A kernel runs with what its arguments say,** which the host can't check beyond their
//!   sizes: an extension is trusted code (Q34). A kernel that faults poisons the context, as a
//!   stock kernel's fault would.

#[cfg(feature = "cuda")]
use std::collections::HashMap;
#[cfg(feature = "cuda")]
use std::sync::{Arc, Mutex, PoisonError};
#[cfg(feature = "cuda")]
use tetera_compute::budget::{Budget, Grant};
#[cfg(feature = "cuda")]
use tetera_compute::kernels::{Kernel, Module};
#[cfg(feature = "cuda")]
use tetera_compute::{CudaBackend, DeviceBuffer};
use tetera_ext_sdk::abi::Launch;

/// The most modules one extension may load.
pub const MAX_MODULES: usize = 64;

/// The most kernels one extension may find.
pub const MAX_KERNELS: usize = 256;

/// The host's GPU, as the extensions share it: the server's backend, and the extensions'
/// budget.
#[cfg(feature = "cuda")]
#[derive(Debug, Clone)]
pub struct HostGpu {
    backend: CudaBackend,
    budget: Arc<Budget>,
}

/// The host's GPU, which a build without CUDA never has.
#[cfg(not(feature = "cuda"))]
#[derive(Debug, Clone)]
pub enum HostGpu {}

#[cfg(feature = "cuda")]
impl HostGpu {
    /// `backend`, the server's, with `budget` for every extension's buffers.
    pub fn new(backend: CudaBackend, budget: Budget) -> Self {
        Self {
            backend,
            budget: Arc::new(budget),
        }
    }

    /// The extensions' budget.
    pub fn budget(&self) -> &Budget {
        &self.budget
    }
}

/// What the server lends the extensions: its GPU, or why none.
pub type Lent = Result<HostGpu, String>;

/// One extension's access to the GPU: its permission, the host's GPU, and the modules and
/// kernels it has loaded.
#[derive(Debug)]
pub(crate) struct Access {
    id: String,
    permitted: bool,
    gpu: Lent,
    #[cfg(feature = "cuda")]
    loaded: Mutex<Loaded>,
}

/// The modules and kernels an extension has loaded, each found by its handle, its index
/// plus one.
#[cfg(feature = "cuda")]
#[derive(Debug, Default)]
struct Loaded {
    modules: Vec<([u8; 32], Arc<Module>)>,
    kernels: Vec<(u64, String, Kernel)>,
}

/// A call's device buffers, by address: freed when it ends.
#[derive(Debug, Default)]
pub(crate) struct Buffers {
    #[cfg(feature = "cuda")]
    held: HashMap<u64, (DeviceBuffer<u8>, Grant)>,
}

impl Access {
    /// Extension `id`'s access: `permitted` if its manifest names `gpu`, to `gpu`.
    pub fn new(id: &str, permitted: bool, gpu: Lent) -> Self {
        Self {
            id: id.to_owned(),
            permitted,
            gpu,
            #[cfg(feature = "cuda")]
            loaded: Mutex::default(),
        }
    }

    /// The host's GPU, if the extension may use it: or why not.
    /// Whether its manifest names the `gpu` permission.
    pub fn permitted(&self) -> bool {
        self.permitted
    }

    fn ready(&self) -> Result<&HostGpu, String> {
        if !self.permitted {
            return Err(format!(
                "the GPU needs the `gpu` permission, which {}'s manifest doesn't name",
                self.id
            ));
        }
        self.gpu
            .as_ref()
            .map_err(|why| format!("the server lends no GPU: {why}"))
    }
}

#[cfg(feature = "cuda")]
impl Access {
    /// Its modules and kernels, locked.
    fn loaded(&self) -> std::sync::MutexGuard<'_, Loaded> {
        self.loaded.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// `len` zeroed bytes, granted from the budget first: their address.
    pub fn alloc(&self, buffers: &mut Buffers, len: usize) -> Result<u64, String> {
        let gpu = self.ready()?;
        if len == 0 {
            return Err("a buffer of no bytes".into());
        }
        let grant = gpu
            .budget
            .allocate(len as u64)
            .map_err(|e| e.message().to_owned())?;
        let buffer = gpu
            .backend
            .zeros::<u8>(len)
            .map_err(|e| e.message().to_owned())?;
        let address = gpu.backend.address(&buffer);
        buffers.held.insert(address, (buffer, grant));
        Ok(address)
    }

    /// Frees the buffer at `address`, one of the call's.
    pub fn free(&self, buffers: &mut Buffers, address: u64) -> Result<(), String> {
        self.ready()?;
        buffers
            .held
            .remove(&address)
            .map(drop)
            .ok_or_else(|| no_buffer(address))
    }

    /// `src` copied into the buffer at `address`, from `offset`.
    pub fn upload(
        &self,
        buffers: &mut Buffers,
        address: u64,
        offset: usize,
        src: &[u8],
    ) -> Result<(), String> {
        let gpu = self.ready()?;
        let (buffer, _) = buffers
            .held
            .get_mut(&address)
            .ok_or_else(|| no_buffer(address))?;
        gpu.backend
            .copy_in(buffer, offset, src)
            .map_err(|e| e.message().to_owned())
    }

    /// The buffer at `address`, from `offset`, copied into `dst`.
    pub fn download(
        &self,
        buffers: &Buffers,
        address: u64,
        offset: usize,
        dst: &mut [u8],
    ) -> Result<(), String> {
        let gpu = self.ready()?;
        let (buffer, _) = buffers
            .held
            .get(&address)
            .ok_or_else(|| no_buffer(address))?;
        gpu.backend
            .copy_out(buffer, offset, dst)
            .map_err(|e| e.message().to_owned())
    }

    /// The module whose bytes are `image`: its handle, the one it was given before if the
    /// same bytes were loaded.
    pub fn module(&self, image: &[u8]) -> Result<u64, String> {
        let gpu = self.ready()?;
        let digest = tetera_core::digest::sha256(image);
        let mut loaded = self.loaded();
        if let Some(i) = loaded.modules.iter().position(|(d, _)| *d == digest) {
            return Ok(i as u64 + 1);
        }
        if loaded.modules.len() >= MAX_MODULES {
            return Err(format!("an extension loads at most {MAX_MODULES} modules"));
        }
        let module = Module::from_image(&gpu.backend, image).map_err(|e| e.message().to_owned())?;
        loaded.modules.push((digest, Arc::new(module)));
        Ok(loaded.modules.len() as u64)
    }

    /// Kernel `name` of `module`: its handle, and how many parameters it takes.
    pub fn kernel(&self, module: u64, name: &str) -> Result<(u64, usize), String> {
        self.ready()?;
        let mut loaded = self.loaded();
        let found = loaded
            .kernels
            .iter()
            .position(|(m, n, _)| *m == module && n == name);
        if let Some(i) = found {
            return Ok((i as u64 + 1, loaded.kernels[i].2.params().len()));
        }
        let index = usize::try_from(module).ok().and_then(|m| m.checked_sub(1));
        let Some((_, from)) = index.and_then(|i| loaded.modules.get(i)) else {
            return Err(format!("no module {module} of this extension's"));
        };
        if loaded.kernels.len() >= MAX_KERNELS {
            return Err(format!("an extension finds at most {MAX_KERNELS} kernels"));
        }
        let kernel = from.kernel(name).map_err(|e| e.message().to_owned())?;
        let params = kernel.params().len();
        loaded.kernels.push((module, name.to_owned(), kernel));
        Ok((loaded.kernels.len() as u64, params))
    }

    /// Launches `kernel` as `launch` says, with `args`, each the bytes of its parameter.
    ///
    /// # Safety
    ///
    /// As for [`CudaBackend::launch`]: the arguments must be what the kernel reads them as.
    pub unsafe fn launch(
        &self,
        kernel: u64,
        launch: &Launch,
        args: &[&[u8]],
    ) -> Result<(), String> {
        let gpu = self.ready()?;
        if launch.reserved != 0 {
            return Err("a launch's reserved field isn't zero".into());
        }
        let found = usize::try_from(kernel)
            .ok()
            .and_then(|k| k.checked_sub(1))
            .and_then(|k| self.loaded().kernels.get(k).map(|(_, _, k)| k.clone()));
        let Some(found) = found else {
            return Err(format!("no kernel {kernel} of this extension's"));
        };
        let [gx, gy, gz] = launch.grid;
        let [bx, by, bz] = launch.block;
        // SAFETY: as the caller promises.
        unsafe {
            gpu.backend
                .launch(&found, (gx, gy, gz), (bx, by, bz), launch.shared, args)
        }
        .map_err(|e| e.message().to_owned())
    }
}

/// Why `address` is refused.
#[cfg(feature = "cuda")]
fn no_buffer(address: u64) -> String {
    format!("no buffer at {address:#x} of this call's")
}

/// Without CUDA, each function refuses: the extension lacks the permission, or the server
/// lends no GPU, as a build without CUDA never can.
#[cfg(not(feature = "cuda"))]
impl Access {
    pub fn alloc(&self, _: &mut Buffers, _: usize) -> Result<u64, String> {
        match *self.ready()? {}
    }

    pub fn free(&self, _: &mut Buffers, _: u64) -> Result<(), String> {
        match *self.ready()? {}
    }

    pub fn upload(&self, _: &mut Buffers, _: u64, _: usize, _: &[u8]) -> Result<(), String> {
        match *self.ready()? {}
    }

    pub fn download(&self, _: &Buffers, _: u64, _: usize, _: &mut [u8]) -> Result<(), String> {
        match *self.ready()? {}
    }

    pub fn module(&self, _: &[u8]) -> Result<u64, String> {
        match *self.ready()? {}
    }

    pub fn kernel(&self, _: u64, _: &str) -> Result<(u64, usize), String> {
        match *self.ready()? {}
    }

    /// # Safety
    ///
    /// None: it refuses.
    pub unsafe fn launch(&self, _: u64, _: &Launch, _: &[&[u8]]) -> Result<(), String> {
        match *self.ready()? {}
    }
}
