# ADR-0028: The Python extension runtime

- Status: Accepted
- Date: 2026-12-02
- Phase: P2.04a, shared memory; amended in P2.04b, the protocol, P2.04c, nodes and the worker, P2.04d, environments, P2.04e, supervision, P2.05, recipes, P2.06b, workflows, P2.07a″, artifacts, and P3.02d′, a region's memory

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
5. **The SDK's Python code is in `python/tetera-ext`,** its dependencies NumPy and, for its tests, pytest (Q58). `uv.lock` pins them, none newer than two weeks when it was made (`exclude-newer`). It is not built into a wheel: the host puts it in each extension's environment (P2.04d).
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
  - **a server that is killed** leaves its segments' names, and so their memory, until the machine restarts. P2.04e clears those of dead processes when the server starts;
  - **a worker could cut a segment short** (`ftruncate`) and so crash the server with SIGBUS. Extensions are trusted code (Q34), and the SDK never does;
  - **shared memory is limited** by the size of `/dev/shm`: half of the machine's memory by default.

## Alternatives considered

- **Frames through the socket:** simpler, and several copies of 40 MB for each frame, each way.
- **`memfd` with the descriptor passed over the socket:** no name to leave behind, and it can be sealed against being cut short. Passing descriptors needs more unsafe code on the Rust side, and the spec's segments are named (P2.04a). A later version can change to it without a change in what a node sees.
- **`multiprocessing.shared_memory`:** its tracker, above.
- **Apache Arrow or a shared-memory library:** a new class of dependency, for one array in one process.

## Amendment, P2.04b: the protocol

- **The channel is a socket pair** (Q59). The worker has its end as file descriptor 3. Its standard output and error stay free, so a stray `print` can't break a message.
- **A message** is its length, a little-endian 32-bit number, then that many bytes of UTF-8 JSON. The longest is 16 MiB. A longer one is refused as soon as its length is read.
- **Either side can ask.** Each message has an ID, and an answer (`done` or `error`) has its question's. Each side counts its own questions.
- **The messages:**
  - from the worker: `hello`, first, with the protocol's version; and `output`, during a run, to ask for an output's memory;
  - from the server: `ping`, `describe` and `run`.
- **A worker that speaks another version** is told so, and isn't used.
- **Frames are only named in a message.** An input's memory is made before the question is sent, and goes after the answer. An output's memory is made when the worker asks, once for each output. The answer must name that memory and that frame, or it is refused. So a worker can't make the server read memory it chose itself.
- **JSON has no NaN and no infinity.** Those three numbers are sent as the texts `nan`, `inf` and `-inf`.
- **Two kinds of failure:**
  - an error in the answer, such as a Python exception, with its traceback. The channel stays good;
  - a broken channel: closed, too slow, or a message that isn't one or can't come now. The channel is of no more use, and P2.04e starts another worker.
- **In Python,** a frame comes as a NumPy array, or as a `Raw` with its tile and bits. An output is copied into the memory asked for.
- **Costs:** one copy of an output in Python, as a node makes its own array; and `rustix`, now used by `tetera-ext` too, to give the worker its descriptor between its fork and its start.

## Amendment, P2.04c: nodes and the worker

- **A node is a Python function** with `@node(id, summary)`:
  - its positional parameters are its inputs: an `Image`, a `Raw` frame, a `float` or a `dict`;
  - its keyword-only parameters are the node's parameters, their JSON Schema from type hints, and checked before the function is called;
  - its return hint is its output, or a `dict` of outputs by name;
  - the function itself isn't changed, so its author can call and test it.
- **One worker runs one extension,** one call at a time: `python -P -m tetera_ext.worker <module>`, in the package's folder. It imports the module, says hello, and answers until the server closes the channel.
- **The server carries the SDK** inside its own program, and writes it out for its workers. So both sides of the protocol always agree, and an extension's lock file doesn't pin it. The extension's own lock file must have NumPy.
- **No module of the extension's can stand in for the SDK** (`-P`, and the SDK's folder first). Its folder comes before Python's own modules, as for any program.
- **Its nodes must be exactly those its manifest provides,** each one the pipeline can take, and on the CPU (Q32).
- **What a worker prints goes to a file.** When it can't start, the error ends with that file's last 12 lines, so an author sees the Python error. A node's traceback goes to the server's log.
- **A worker is stopped (killed) when the server lets it go.** It keeps nothing that needs saving.
- **Costs:** the parameters are checked at each run, not once; and a node keeps no state between runs.

## Amendment, P2.04d: environments

- **Each Python extension has its own environment,** made by uv when it is installed, in `<version>/.tetera/venv`: a Python that its manifest allows, and exactly what its `uv.lock` says. The package's own code isn't installed there: the worker imports it from the package's folder.
- **uv is found** where the server is told, or as `TETERA_UV` says, or on the path, or in `~/.local/bin`. One that is named must be there. Without uv, a Python extension isn't installed, saying so. Rust extensions are unaffected.
- **Online, or from a folder of wheels** (a wheelhouse), for a machine without a network. A wheel must have the hash in the lock file.
- **Its worker is started once, at install,** to describe its nodes. They are checked, and kept in `.tetera/nodes.json`. So code that can't run is refused at install, and a start runs no Python.
- **If any step fails, the install fails and leaves nothing.** A newer version that fails leaves the one installed. The error ends with the last lines uv or Python printed.
- **Making an environment has a limit,** ten minutes by default.
- **A package may not bring a `.tetera` folder** of its own.
- **At a start,** the SDK is written out afresh, and each Python extension's nodes are read and checked again. One whose environment or nodes are missing or wrong fails in the plan, and the server goes on.
- **Costs:**
  - an install may take minutes, and no other change to the extensions can be made meanwhile;
  - an environment takes disk: about 54 MB for NumPy alone. uv shares files with its own store where it can;
  - building a library that has no wheel runs its author's code, as installing any Python library does. Extensions are trusted code (Q34).

## Amendment, P2.04e: supervision

- **A worker is started when it is first needed,** kept between calls, and stopped when nobody has called it for a while (five minutes by default). It answers one call at a time.
- **A call has a limit:** its node's own (`timeout_s`), or the server's (two minutes by default). Past it, the worker is killed and the call fails.
- **A worker that crashes, hangs or talks nonsense** costs the call it was in, whose error ends with the last lines it printed. The next call starts another worker. One found dead before a call is started again, and the call is served.
- **A thread for each extension watches the clock,** and kills the process. So a limit holds whatever the worker does, or doesn't do.
- **At the server's stop,** every worker is killed. A call that is running fails.
- **A worker ends when its server does,** even in the middle of a node: a thread in it waits for the socket to close. Linux's own signal for a parent's death (`PR_SET_PDEATHSIG`) is sent when the *thread* that started the process ends, which would kill workers started from a pool's thread.
- **Shared memory that killed processes left** is cleared at each start, by the process number in its name.
- **The status** says which workers run. It is Degraded while one has failed three times in a minute, with why.
- **The server's `[python]` settings:** uv's path, a folder of wheels, and the four limits.
- **Costs:** a frame is lost with each failure; a worker's state, as it has none, isn't; and a thread for each Python extension in use.

## Amendment, P2.05: recipes

- **A Python node is a pipeline node,** on the CPU, beside the stock nodes and Rust's, in the same registry. An extension whose node clashes is refused whole, as a Rust one is.
- **Its parameters are checked by its worker when a recipe is made** (`check`), so a bad one is refused when the recipe is saved.
- **Shared memory is kept from call to call,** at most eight pieces for each worker, and grown when a frame needs more. The worker keeps its side mapped too.
- **The memory is freed** when its worker is stopped, for good or as unused.
- **So an input is only good during its call.** What a node keeps of a frame must be a copy.
- **The crossing is timed:** the whole call, less the node's own work by the worker's clock.

## Amendment, P2.06b: workflows

- **A workflow's run has a worker of its own,** beside the nodes' one ([ADR-0029](0029-workflow-extensions.md)). So an extension can have two processes while a workflow runs.
- **New messages:** `work` and `check_workflow` from the server, `instrument` from the worker, and `cancelled` as an answer, both ways.

## Amendment, P2.07a″: artifacts

- **Two new messages from the worker,** during a run: `artifact` asks something about an artifact, and `memory` asks for memory for one of its parts ([ADR-0030](0030-artifacts-and-ui-panels-from-extensions.md)).
- **The protocol's version stays 1.** The server carries the SDK that its workers use, so the two always match.

## Amendment, P3.02d′: a region's memory

- **`memory` may ask for a region instead of a part,** of a pyramid written by regions: `at`, its top left, and `size`, its width and height, in place of `part` ([ADR-0030](0030-artifacts-and-ui-panels-from-extensions.md#amendment-p302d-pyramids-larger-than-memory-from-python)). The host checks the region before it makes the memory, and the region given must be the one it was made for.
- **The protocol's version stays 1,** for the same reason.
