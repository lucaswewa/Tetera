# ADR-0028: The Python extension runtime

- Status: Accepted
- Date: 2026-12-02
- Phase: P2.04a, shared memory. P2.04b adds the protocol, P2.04c environments and the worker, P2.04d supervision

## Context

- **Each Python extension runs in a worker process of its own,** in its own environment made by uv (D11). A worker that crashes or hangs must not take the server with it.
- **Frames are large:** 40 MB for the camera's 20 MP frame of 16-bit samples. Sending one through a socket copies it several times on the way.
- **NumPy is how Python reads images** (D11, Q58), and an array can sit on memory that something else owns.
- **An input is the host's:** other nodes may read the same frame, so a Python node must not change it.
- **Python's own `multiprocessing.shared_memory`** has a tracker that, before Python 3.13, unlinks segments the process only opened. Tetera's Python is 3.12 (D22).
- **The gate had a placeholder** for its Python step (plan §8).

## Decision

1. **Frames cross in shared-memory segments,** made by `tetera-shm` through `rustix`, which was already in the lock file:
   - **The host makes and owns each one.** A worker only maps it, by its name: `tetera-<pid>-<n>`.
   - **Its memory is taken when it is made** (`fallocate`). A machine without enough refuses then, with why. Otherwise the server would be killed by a signal (SIGBUS) when it touched a page that isn't there.
   - **Only the server's own user can open it** (mode 0600).
   - **Its name goes when the host drops it.** A worker that still maps it keeps the memory until it lets go.
2. **The Rust side copies in and out, and never lends a reference.** Another process maps the same bytes, so Rust can't promise that they keep still. The copies hold `u8`, `u16` and `f32` samples, and one past the segment's end is refused.
3. **The Python side maps, and copies nothing** (`tetera_ext.shm.array`), with `mmap` on `/dev/shm`:
   - an input is mapped read-only by the system, not only marked so by NumPy: it can't be made writable;
   - an output is mapped to write;
   - only a segment's name is opened, never a path or a link;
   - a segment smaller than its array is refused before it is mapped.
4. **A segment holds samples alone.** Their shape and format travel in the message (P2.04b), so a segment can be used again for another frame (P2.05).
5. **The SDK's Python code is in `python/tetera-ext`,** its dependencies NumPy and, for its tests, pytest (Q58). `uv.lock` pins them, none newer than two weeks when it was made (`exclude-newer`). It is not built into a wheel: the host puts it in each extension's environment (P2.04c).
6. **The gate's Python step, G1p:**
   - it runs pytest through uv from the lock file, then, with `TETERA_PYTHON=1`, the tests and examples that run Python;
   - a package says that its tests run Python, and which examples do, in its `Cargo.toml`, under `[package.metadata.tetera.python]`;
   - it runs when the change reaches such a package, or Python code (`python/`, `extensions/samples/python/`), which then brings every such package; and always at a checkpoint;
   - the quick gate runs pytest when Python code changed;
   - uv is needed from now on, and `doctor` says so.

## Consequences

- **Gains:**
  - a 20 MP frame reaches Python in one copy in and one out, about 12 ms each on this machine, instead of through a socket;
  - a Python node that writes to its input gets an exception, and the host's frame is unchanged;
  - no new Rust package from outside: `rustix` was there already.
- **Costs:**
  - one copy each way on the Rust side, as the pipeline's own buffers aren't in shared memory;
  - a segment takes its memory for as long as it lives, used or not;
  - Python's tests need uv, and the network the first time.
- **To watch:**
  - **a server that is killed** leaves its segments' names, and so their memory, until the machine restarts. P2.04d clears those of dead processes when the server starts;
  - **a worker could cut a segment short** (`ftruncate`) and so crash the server with SIGBUS. Extensions are trusted code (Q34), and the SDK never does;
  - **shared memory is limited** by the size of `/dev/shm`: half of the machine's memory by default.

## Alternatives considered

- **Frames through the socket:** simpler, and several copies of 40 MB for each frame, each way.
- **`memfd` with the descriptor passed over the socket:** no name to leave behind, and it can be sealed against being cut short. Passing descriptors needs more unsafe code on the Rust side, and the spec's segments are named (P2.04a). A later version can change to it without a change in what a node sees.
- **`multiprocessing.shared_memory`:** its tracker, above.
- **Apache Arrow or a shared-memory library:** a new class of dependency, for one array in one process.
