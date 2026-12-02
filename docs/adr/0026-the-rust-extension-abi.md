# ADR-0026: The Rust extension ABI

- Status: Accepted
- Date: 2026-12-01
- Phase: P2.02a (P2.02b adds calls with values, P2.02c the SDK's node trait)

## Context

- **Rust extensions run in the server's process** as `cdylib`s (Q29). Rust has no stable ABI: two crates built by different compilers, or the same compiler with other flags, can't share Rust types safely. Only a C ABI is stable.
- **The boundary carries frames:** raw mosaics and images, large and on the hot path of a live recipe. They mustn't be copied more than the pipeline already copies them.
- **A panic must not cross the boundary.** Unwinding out of an `extern "C"` function aborts the process, and the server with it.
- **The extension API changes over Milestone 2** (Q56), and no extension lives outside the repository until its close.
- **Every crate outside five takes the workspace's lints,** which forbid unsafe code (ADR-0005). An extension's crate is one of them, so its glue must come from the SDK.
- **A native library can't be unloaded safely:** its code may still be running on a thread, or hold state the process relies on.
- **OScope's documents** describe a C ABI with tables of function pointers and a version first (its ADR-0019, read for the idea under ADR-0002).

## Decision

1. **The boundary is C, ABI 1,** in `tetera-ext-sdk`'s `abi` module, `#[repr(C)]`:
   - **one symbol,** `tetera_extension`, which gives the extension's table;
   - **the extension's table:** its ABI version first, then `describe`, `prepare`, `run` and `release`;
   - **the host's table,** lent to every call with the call's context: its ABI version first, then `describe`, `output`, `fail` and `log`;
   - **values,** one layout for every kind:
     - raw mosaics with their Bayer tile and significant bits;
     - images of `u8`, `u16` and `f32` with 1, 3 or 4 channels and a row stride;
     - scalars;
     - tables as JSON;
   - **statuses:** OK, FAILED, PANICKED;
   - **numbers, not enums:** kinds, statuses, levels and Bayer tiles are plain numbers, so that a value one side doesn't know is refused, never read as a variant that isn't there.
2. **The host owns every buffer.** Inputs are lent for a call, read only. Outputs are made by the host through `output`, filled by the extension, and kept by the host. Text is borrowed both ways. Nothing is freed across the boundary.
   - **Outputs** (P2.02b) are asked for by index: each once, its size checked, at most 64 to a run and 4 GiB each. A run's outputs come back in order, with no gap.
   - **A step** is the extension's, behind a handle the host holds. It is made by `prepare`, run from one thread at a time, and released once, when the host drops it. A step given with a failure is released at once.
3. **Versions:** every table starts with its ABI version, a `u32`, and the host reads it before anything else of the table, loading only its own. ABI 1 grows in place until Milestone 2's close, then is frozen (Q56). A test pins every size, alignment and offset, and changes in the pull request that changes the ABI.
4. **Panics are caught on both sides of every call.**
   - The SDK's glue wraps each of the extension's functions, and tells the host the panic's message through `fail`.
   - The host wraps each of its own functions.
   - A panic is the call's failure, PANICKED or FAILED.
   - Extensions build with `panic = "unwind"`, without which nothing can be caught.
5. **The host's functions are called during the call they are lent to,** on the thread the host called on, one at a time. Their context is the host's, for that call only.
6. **The loader,** at each start, takes each Rust extension the load plan loads:
   1. its library, through `libloading`;
   2. its symbol;
   3. its version;
   4. its description, whose names must be exactly its manifest's `provides`.

   One that fails is failed in the load plan, with why, and the server goes on. **Libraries are never unloaded,** not even one that failed.
7. **The SDK's glue:**
   - an extension implements `Extension`;
   - `export!` expands into the symbol and the table, made from an SDK macro, so that the extension's crate needs no unsafe code;
   - the extension is made once, the first time the host asks, and kept for the library's life.
   - **the node trait** (P2.02c): a `Node` gives its descriptor, in the pipeline's JSON, and its steps from parameters that serde reads and `schemars` describes. `export!(nodes: [A, B])` makes the extension from them;
   - **the SDK checks the host's version** too, and refuses a host of another ABI, reading nothing of its table but its version;
   - **`run_in_memory`** runs a node on an in-memory host with Tetera's host's rules, so that an extension's tests need no Tetera. The host's values, `Data`, are the SDK's for it.

## Consequences

- **Gains:**
  - an extension built by any Rust compiler, or any language with a C ABI, loads, and frames cross without a copy;
  - a panic, an extension of another version, a missing symbol and a description that doesn't match are each refused with why, and the server goes on;
  - an extension's crate has no unsafe code.
- **Costs:**
  - values are the pipeline's on the CPU only, in one flat layout, until P2.03c adds the GPU's ([ADR-0027](0027-gpu-access-for-extensions.md));
  - a library loaded once stays loaded, until the server restarts;
  - extension authors must keep `panic = "unwind"`.
- **To watch:**
  - an extension that calls the host's functions from a thread of its own breaks rule 5, and nothing can stop it but the SDK's safe API;
  - a library's initialisers run when it loads, before any check but the package's: extensions are trusted code (Q34).

## Alternatives considered

- **A Rust ABI, through `abi_stable` or by building extensions with Tetera's compiler:** a new class of dependency, or one compiler for every author.
- **WebAssembly:** safe and portable, but frames would be copied into its memory, and CUDA isn't there (Q29).
- **Extensions free their own outputs:** two allocators, and a free across the boundary for every frame. The host owning everything is simpler, and is how the pipeline's own buffers work.
- **Unloading libraries on removal:** not safe, as above. Changes take effect at the next start (Q55).
