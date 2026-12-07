# tetera-ext

Tetera's extensions, L3 (plan §6.12, [ADR-0025](../../docs/adr/0025-extension-packages.md)): packages, written by others and installed by Tetera's user, that add nodes, workflows and panels. This crate reads, checks, installs and loads them; the `extensions` Thing is `tetera-api`'s (P2.01c).

## Packages

A `.tetx` is a zip with `manifest.toml` at its root:

```toml
id = "org.example.invert"            # reverse DNS, lower case, at most 100 characters
name = "Invert"
publisher = "Example"
version = "0.1.0"                    # semver 2.0
license = "MIT"                      # an SPDX expression, shown, not checked
description = "Inverts an image's samples."
extension-api = "^1"                 # the extension API it works with; this Tetera's is 1.0.0
kind = "rust"                        # or "python"
permissions = ["gpu"]                # "gpu" and "instrument", lent only if named

[provides]                           # dotted names, each once, one at least
nodes = ["example.invert"]
workflows = []
panels = []

[rust]
library = "lib/libinvert.so"         # a Linux x86-64 shared object, in the package

# or, for kind = "python", with `pyproject.toml` and `uv.lock` at the root:
# [python]
# requires-python = ">=3.12"
# entry = "invert.node"
```

- **`Manifest::parse`** reads the range first, so that a manifest for a newer API is refused by its versions, not for a field this Tetera doesn't know. Then every field, and none unknown, so that a typo is caught.
- **`Package::read`** checks a package and writes nothing. A refusal names its guard and says why:
  - **the zip**, read from its first byte;
  - **the directory**, before any data is read:
    - at most 10,000 entries and 4 GiB unpacked;
    - names that are relative, `/`-separated and UTF-8, with no `..`, `.` or empty parts, no backslashes and no control characters;
    - no two names the same, or differing only in case, and no file where another entry needs a folder;
    - files and folders only, no links;
    - nothing encrypted, and only stored or deflated entries;
  - **the manifest:** sound, for this extension API, and every path it needs in the package;
  - **the data:** each entry unpacked, to nowhere, to exactly the bytes it says, with its checksum right;
  - **the platform:** a Rust library is an ELF shared object for x86-64.
- **The package's SHA-256** is that of its bytes, so the same package installed twice is the same.
- **`Writer`** writes a package in memory. Every file is deflated and dated 1980-01-01, so the same files make the same bytes.

## Installed extensions

`Extensions` keeps them in the data root's `extensions/`, and each change takes effect **at the next start** (Q55). teta-wot fixes its Things when the server is built, and a native library can't be unloaded safely.

- **On disk:**
  - `extensions/.incoming/` holds packages as they arrive, and is emptied at each start;
  - `extensions/<id>/state.json` holds the version installed, its package's SHA-256, whether it is enabled, and whether its removal is asked. It is written beside itself, then renamed over itself, so it is never read half-written;
  - `extensions/<id>/<version>/` holds the package, unpacked into a fresh folder, then renamed into place.
- **`install`** checks the package, unpacks it and writes its state:
  - a new extension is enabled;
  - a new version of one already installed stays enabled or disabled as it was, and cancels a removal;
  - the same package again changes nothing;
  - the same id and version from another package is refused;
  - a failure part-way leaves nothing.
- **`enable`, `disable` and `remove`** change the state.
- **A start, `Extensions::open`:**
  - carries out the removals asked;
  - clears what a failure or a crash left: a folder half-unpacked, an older version, a state half-written, an install that never wrote its state;
  - reads each extension's manifest again;
  - makes **the load plan**: each extension's version, and whether it loads, is disabled, is removed, or fails and why. A torn state, missing files, or a manifest this Tetera can no longer take is a failure, and nothing of it is cleared.
- **`next` and `pending`:** the plan the next start will make, and what differs from this one's.

## The loader

`Extensions::load`, at a start, loads each Rust extension the plan loads ([ADR-0026](../../docs/adr/0026-the-rust-extension-abi.md)). It checks, in order:

1. **the library** loads, with `libloading`;
2. **its symbol,** `tetera_extension`, is there, and gives a table;
3. **its ABI version,** the table's first field, is this Tetera's, 1, before anything else of the table is read;
4. **its description,** asked for through the host's table, is ABI 1's JSON, and names exactly what its manifest provides, no more and no less.

A library that fails is failed in the load plan, with why, and the status says so. The server goes on. **Libraries are never unloaded,** not even one that failed: it may have run code in the process already.

**Calls** (`calls`, P2.02b):

- `Loaded::prepare` makes a `Step` from a node the extension describes and its parameters;
- `Step::run` runs it on the host's values, `Data`: mosaics, images of `u8`, `u16` and `f32`, scalars and tables. Inputs are lent read only, and checked against their sizes before the call;
- each output is made by the host through its `output`: once, its size checked, at most 64 of them and 4 GiB each, its buffer the host's;
- a run's outputs come back in order, with no gap;
- a step's failure or panic is the call's error;
- a step is released once, when it drops, and can move to another thread.

**The host's table** lends `describe`, `output`, `fail` and `log` to each call, with the call's context. Each catches its own panics, so none unwinds into the extension: a panic is the call's failure. `log` writes into the server's log with the extension's id.

## Extension nodes

`nodes` (P2.03a) makes each loaded extension's node a pipeline node, beside the stock nodes in the server's one registry:

- **its descriptor** is read from the extension's description, the pipeline's own JSON, with its extension and version added for the catalogue;
- **`Extensions::register_nodes`,** at a start, checks each node as the registry checks a stock node:
  - its id may clash with no node already registered, whatever its version;
  - it must run on the CPU, until P2.03c;
  - it must not be fusable;
  - none of its ports may carry an encoded image.

  An extension one of whose nodes fails is refused whole, and its plan says why;
- **its steps** convert the pipeline's values on the host to `Data` and back. The pipeline moves a value from the GPU first, counting the copy, for a node on the CPU alone;
- **a step's failure or panic** is its frame's or its job's error, never the server's.

## The GPU

`gpu` (P2.03b, [ADR-0027](../../docs/adr/0027-gpu-access-for-extensions.md)) lends the host's GPU to each extension whose manifest names the `gpu` permission, through the host's table. The extension links no CUDA.

- **`Extensions::lend_gpu`,** before `load`, lends the server's CUDA backend and the extensions' one budget (`HostGpu`), or says why none. The server reserves the budget from the GPU's budgets, beside the camera's and the compute jobs', once for its instrument.
- **The functions,** lent to a node's `prepare` and `run`:
  - `gpu_alloc` and `gpu_free`: zeroed buffers, each granted from the budget first, and freed by the extension or at the call's end;
  - `gpu_upload` and `gpu_download`: copies into and out of a buffer, from an offset, each checked against its size. A download waits for the work queued before it;
  - `gpu_module`: a module from the extension's bytes, a fat binary, a cubin or PTX text. An image shorter than its header says is refused before the driver reads it. The same bytes give the same handle; at most 64 modules;
  - `gpu_kernel`: a kernel by name, and how many parameters it takes; at most 256;
  - `gpu_launch`: on the backend's stream, its arguments counted and each sized against the kernel's parameters, its reserved field zero.
- **Each makes the context current** on the calling thread, so a step may run on any thread.
- **Each refuses, with why,** without the permission, without a GPU, outside a node's `prepare` and `run`, or given a buffer, module or kernel that isn't the call's or the extension's. The refusal is the call's failure, named by its function.
- **What a kernel's arguments mean** can't be checked: an extension is trusted code (Q34).
- **A node on the GPU** (P2.03c), its extension naming the permission, runs there when the backends have a GPU (`device`): each frame or image is lent where it is, by its device address and pitch, and its outputs are made there by `output`, as the pipeline's own device values, so nothing is copied to the host. Without the permission, a node on both runs on the CPU, and one on the GPU alone is refused.

## Workflows

An extension's workflow is checked, run on an `Instrument`, and cancelled (P2.06a, [ADR-0029](../../docs/adr/0029-workflow-extensions.md)):

- **`Extensions::register_workflows`** lists the workflows of the extensions loaded. Call it before `register_nodes`.
- **`ExtensionWorkflow::check`** says whether it can run with its parameters.
- **`ExtensionWorkflow::run`** runs it. An `Instrument` answers each call; the real one is `tetera-workflows`' (P2.06a′).
- **A Python workflow** (P2.06b) runs in a worker of its own, started for the run and ended with it. The same checks answer its calls. A worker that dies fails its own run.

## Artifacts

A Rust extension's node or workflow makes artifacts through the host's `artifact` function (P2.07a′, [ADR-0030](../../docs/adr/0030-artifacts-and-ui-panels-from-extensions.md)). A Python one asks in messages, and writes pixels to memory that the host made (P2.07a″). For both:

- **The store's own checks** are used. A wrong one is refused, with why.
- **Pixels stay in memory** until the artifact is finished, but for a pyramid written by regions (P3.02d) and a workflow's volume (P3.07a): each is begun in the store, and a region or a plane is written as it comes. The run holds one only while it is written.
- **`Step::artifacts`** gives those that a node's last run finished, if it went well.
- **`Instrument::keep`** is given each one that a workflow finishes, at once.

## Panels

A panel is a part of the app that an extension describes as data (P2.07b, [ADR-0030](../../docs/adr/0030-artifacts-and-ui-panels-from-extensions.md)). It holds a form, buttons, and the artifacts to show. The app draws it (M4). None of the extension's code runs for it.

It is a file in the package, `panels/<id>.json`, and the manifest names it under `panels`:

```json
{
  "id": "example.regions",
  "title": "Regions",
  "tab": "workspace",
  "icon": "panels/regions.png",
  "form": {
    "type": "object",
    "properties": { "level": { "type": "number", "title": "Level", "default": 128 } }
  },
  "actions": [{ "id": "find", "label": "Find regions", "node": "example.find" }],
  "results": [{ "title": "The regions", "kind": "table", "artifact": "regions" }]
}
```

| Part | What it may be |
|---|---|
| `tab` | `live`, `scan`, `gallery` or `workspace` |
| `icon` | A PNG, JPEG or WebP file in `panels/`, up to 1 MiB. Not an SVG, as it can hold code |
| `form` | A JSON Schema: fields of type `number`, `integer`, `string` or `boolean`, shown in this order |
| `actions` | Buttons. Each runs one node or one workflow **of this extension** |
| `results` | The artifacts to show, by kind, and by name if one is given |

- **A field** may have a `title`, a `description` and a `default`. A number may have a `minimum` and a `maximum`; a string, an `enum` and a `maxLength`.
- **It is checked when its package is installed,** and again at each start. A wrong one is refused, with why.
- **Its limits:** 64 KiB, and 32 fields, buttons or results.

A press of a button is `extensions/act` (P2.07b′, [`tetera-api`](../tetera-api/README.md)). The form's values become the parameters.

| The button runs | What it runs on | Its job |
|---|---|---|
| A node | Every frame of the dataset in view | A batch, with the other compute jobs |
| A workflow | The microscope | A hardware job |

**A node that a button runs** must:

- have **one input**, which takes the dataset's frames. Raw frames are turned into RGB first, if the node takes an image;
- give **an image**, in 8 or 16 bits. A batch keeps images, and needs one to keep.

Values that the app leaves out aren't sent, so the node's own defaults hold. The form's `default` is only what the app shows first.

## Python workers

`worker` (P2.04b, [ADR-0028](../../docs/adr/0028-the-python-extension-runtime.md)) carries messages to and from a Python extension's worker, over a socket:

- **`Channel::spawn`** starts a program with the other end of the socket as its file descriptor 3.
- **`Channel::welcome`** waits for its first message, and checks the protocol's version.
- **`Channel::run`** runs one node: its inputs go through shared memory, and its outputs come back the same way. A Python exception is the run's error, with its traceback, and the channel stays good (`Failed::Answer`).
- **A broken channel** (`Failed::Broken`) is one that closed, took too long, or carried something that isn't a message. It is of no more use.

`Launch::start` starts a worker (P2.04c) for one extension: its Python, its folder and its module, and the SDK this Tetera carries (`worker::sdk`). `Worker::describe` gives its nodes, which must be exactly those its manifest provides, and ones the pipeline takes on the CPU. `Worker::run` runs one; a Python error's traceback goes to the log. What it prints goes to a file, whose last lines are in the error when it can't start. Dropped, it is stopped.

`Extensions::install` gives a Python extension its own environment (P2.04d), made by uv from its lock file, online or from a folder of wheels (`worker::Python`). Its worker is started once to describe its nodes, which are kept, so `Extensions::load` runs no Python. `Extensions::python` gives those found, each with its nodes and how to start its worker. An install that fails leaves nothing, and says why.

`Extensions::python` gives them as `Supervised` workers (P2.04e): started when first needed, kept, stopped when unused, and started again after they crash, hang or break the protocol. Each failure costs the call it was in. `Extensions::workers` says how each is, for the status.

`Extensions::register_nodes` registers Python nodes beside Rust's (P2.05), so a recipe can mix them with the stock nodes. A recipe's bad parameters are refused when it is made. Shared memory is kept from call to call, and each call's crossing is timed (`Cost`).

## How to try it

```bash
cargo run --release -p tetera-ext --example tetx
```

It writes a package in memory, reads it back, and prints its manifest, its entries and its SHA-256. It writes the same files again and gets the same SHA-256; with the README edited, it gets another. Then it reads eleven hostile packages and prints how each is refused: a name climbing out, an absolute path, a link, an encrypted entry, a bomb of 16 MiB that says 1 KiB, a bad checksum, names differing only in case, 10,001 entries, two entries that each say 3 GiB, a newer extension API, and a library built for AArch64. `-- --smoke` runs it the same way, as it is brief.

```bash
cargo run --release -p tetera-ext --example installed
```

This example works in a scratch data root through five starts:

1. It installs two extensions, which wait for the next start.
2. Both load. It installs a newer version of one and disables the other. The same package again changes nothing, and another package of the same version is refused.
3. The newer version loads, and the other is disabled. It asks for a removal.
4. The removal is carried out.
5. The disabled extension is all that is left.

After each start it prints the load plan and what waits for the next one. `-- --smoke` runs it the same way.

```bash
cargo run --release -p tetera-ext --example loader
```

It builds `ext-hello`, `ext-invert` and three fixture libraries with cargo, into `target/extensions/`. It installs each as a package in a scratch data root, and loads them at a start. `ext-hello` loads, and the example prints its table's ABI and its description. The fixtures are refused, each with why: one built for ABI 2, one without `tetera_extension`, and one whose `describe` panics. Then it runs `hello.greet` on a 640 × 480 frame and a number, and prints its table. Last, it loads `ext-invert`, prints its parameter's schema, inverts a 12-bit frame and refuses a misspelt parameter. Then the process goes on. `-- --smoke` runs it the same way.

```bash
cargo run --release -p tetera-ext --features cuda --example gpu
```

It builds `ext-fixture-gpu`, which links no CUDA, and installs it twice in a scratch data root: once with the `gpu` permission, once without. At a start it lends them the GPU, with a budget of 1 MiB. The fixture's own kernel, PTX written by hand, adds 0.5 to each sample of a 4 × 2 image on the GPU, and the example prints the result. A buffer of 2 MiB is refused, past the budget, and the extension without the permission is refused its first GPU call. Without the `cuda` feature, or without a GPU, it shows each refusal and why. `-- --smoke` runs it the same way.

```bash
cargo run -p tetera-ext --example workflow
```

It loads a workflow from a test extension, and runs it on a pretend instrument:

1. Bad parameters are refused before the run.
2. A run moves the stage and takes two frames.
3. Without the `instrument` permission, no call reaches the instrument.
4. A run that would never end is cancelled.

`-- --python` then installs the Python sample `ext-py-spiral-scan`, prints where its spiral goes, and cancels a longer run. That needs uv, and the network the first time. `-- --smoke` runs it all the same way, the Python part only with `TETERA_PYTHON=1`.

```bash
cargo run --release -p tetera-ext --example shm
```

It needs uv. It starts a Python worker, sends it a 20 MP raw frame, and checks the inverted frame that comes back, with the time of each trip. Then it gives the node a number instead of a frame: that is refused, and the next frame is served. `-- --smoke` takes a small frame, and runs only with `TETERA_PYTHON=1`.

```bash
cargo run --release -p tetera-ext --example python-node
```

It needs uv, and the network the first time. It packs the sample `ext-py-threshold`, installs it with its libraries, starts again without running Python, and thresholds an image with it. Then a parameter out of its range is refused, and so is a package whose code can't be imported, which leaves nothing. `-- --smoke` runs it only with `TETERA_PYTHON=1`. `-- --crash` also runs a node that ends its own process and one that never ends: each costs its own call, and the next call is served by a new worker.
