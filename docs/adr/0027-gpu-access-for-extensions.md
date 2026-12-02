# ADR-0027: GPU access for extensions

- Status: Accepted
- Date: 2026-12-02
- Phase: P2.03b (P2.03c adds device values in the pipeline)

## Context

- **Rust extensions have the GPU in Milestone 2** (Q32). Their nodes are image operations, and the GPU is where Tetera's own run.
- **The server holds one CUDA context** for its device, `cudarc`'s primary context, and queues the camera's, the previews' and the batches' work on its stream (ADR-0009). Its memory is shared out as budgets, the camera's and the compute jobs' (`VramBudgets`, P1.04b).
- **An extension that linked CUDA itself** would bring its own copy of the driver's bindings, perhaps another version of them. It would allocate outside every budget, and juggle which context is current on which thread. Its crate would need unsafe code, which the workspace's lints forbid outside five crates (ADR-0005).
- **The manifest names its permissions** (Q60): `gpu` and `instrument`, each lent only if named.
- **Extensions are trusted code** (Q34), installed by Tetera's user and run in the server's process. A kernel can read and write any memory its context can, and the host can't see what a kernel's arguments mean.
- **The driver reads a module's image by its header,** with no length: a short image would be read past its end.
- **The driver says each kernel parameter's size** (`cuFuncGetParamInfo`, CUDA 12.4), but not its type.
- **ABI 1 grows in place** until Milestone 2's close (ADR-0026).

## Decision

1. **The GPU is lent through the host's table.** ABI 1's host table grows in place by seven functions, after P2.02's:
   - `gpu_alloc` and `gpu_free`;
   - `gpu_upload` and `gpu_download`;
   - `gpu_module`, `gpu_kernel` and `gpu_launch`.

   Two structs come with them: `Launch`, a grid, a block, the dynamic shared memory and a reserved zero; and `Arg`, a pointer to an argument's bytes and their size. A buffer's handle is its device address. A module's and a kernel's are numbers the host gives, from 1.
2. **Only to an extension whose manifest names `gpu`,** and only during a node's `prepare` and `run`. The server lends the GPU its previews have, and a budget for the extensions. Without the permission, without a GPU, or outside those calls, each function refuses, and the call's failure says why, named by its function.
3. **Buffers are the call's:**
   - each is zeroed, and granted from **the extensions' one budget** before it is allocated. The budget is reserved from the GPU's budgets, beside the camera's and the compute jobs', 512 MiB unless `Options::extensions_vram_mib` says otherwise;
   - each is freed by `gpu_free`, or by the host at the call's end;
   - an address is taken only if it is one of the call's buffers, and each copy only if it is inside the buffer;
   - a download waits for the work queued before it.
4. **Modules and kernels are the extension's** for as long as the server runs, as nothing loaded is ever unloaded:
   - a module is loaded from the extension's bytes: a fat binary, as ADR-0010 has Tetera's, a cubin, or PTX text, which the driver compiles for the device;
   - an image shorter than its header says is refused before the driver reads it;
   - the same bytes, by their SHA-256, give the same module, and the same name in a module the same kernel;
   - at most 64 modules and 256 kernels.
5. **A launch** runs on the server's stream, the one the pipeline's GPU nodes use, so an extension's work is ordered with theirs:
   - its arguments are counted, and each sized, against the kernel's parameters;
   - its reserved field must be zero;
   - the context is made current on the calling thread by each function, so a step may run on any thread;
   - what the arguments mean is the extension's promise.
6. **The SDK's safe wrappers:**
   - `Host::gpu` gives a `Gpu` for the call;
   - `DeviceBuffer` frees itself when it drops, and lives no longer than its call;
   - `Module` and `Kernel` are handles a step may keep between runs; a `Kernel` knows how many parameters it takes;
   - `Arg` lends a number or a buffer's address for a launch;
   - `Launch` makes a grid. The SDK checks a launch's count, and that its grid and blocks aren't empty, before it asks the host;
   - the in-memory host refuses each function, saying there is no GPU.
7. **`cudarc` stays in `tetera-compute`,** the one crate that links it. It gains modules from images, kernels with their parameters' sizes, copies of bytes from an offset, and an unsafe launch of bytes. `tetera-ext`'s GPU code is behind its `cuda` feature; without it, each function refuses.
8. **The instrument keeps the extensions' GPU,** its budget reserved at its first server's start. An instrument may outlive a server, and the last server's nodes may hold the budget still.

## Consequences

- **Gains:**
  - an extension runs its own kernels on the server's GPU, in one context and on one stream, its memory counted against a budget, without linking CUDA or writing unsafe code;
  - a buffer past the budget, an image that won't load, a kernel not in its module, a launch with the wrong arguments and a call without the permission are each refused as an error, with why, and the server goes on;
  - a step may move between threads.
- **Costs:**
  - until P2.03c, a node's values cross on the host: a GPU node uploads its inputs and downloads its outputs each run;
  - a buffer can't be kept from one run to the next, so data a step needs every run is uploaded every run;
  - modules aren't counted against the budget, and stay loaded until the server restarts;
  - an argument's meaning can't be checked, only its size.
- **To watch:**
  - a kernel that faults leaves an error that sticks to the context, so every later GPU call in the server fails until it restarts, as a stock kernel's fault would;
  - the budget's messages round to whole MiB, so a buffer a byte past the budget reads as "1 MiB won't fit";
  - `cuFuncGetParamInfo` needs a driver of CUDA 12.4 or later. This machine's is CUDA 13.

## Alternatives considered

- **The extension links `cudarc` and is given the context:** no budget, the bindings' versions apart, and unsafe code in every extension's crate.
- **The host compiles CUDA C for the extension with NVRTC:** a compiler at run time for every extension, and slower starts. Fat binaries and PTX are what Tetera's own kernels are already; NVRTC can be added later.
- **Buffers kept by the step between runs:** handles that outlive calls, and leaks when one is forgotten. The call's buffers are enough until device values carry frames (P2.03c).
- **Checking that a pointer argument is one of the extension's buffers:** the driver gives sizes, not types, so a pointer can't be told from a number.
