# Write an extension

An extension adds your own code to Tetera: a step for the picture, or a program that drives the microscope. You don't change Tetera itself.

This guide starts with one that works. Then it says what else an extension can do.

## Your first extension

It takes about ten minutes. You need Tetera's folder, built as in the [set-up](../setup/toolchain.md). For Python you also need [uv](https://docs.astral.sh/uv/). Run every command in Tetera's folder.

### 1. Make it

Choose one language. In Rust:

```bash
cargo xtask ext new rust org.example.mine
```

In Python:

```bash
cargo xtask ext new python org.example.mine
```

You get a folder, `ext-mine`. Its node, `mine.gain`, makes a picture brighter or darker. A **node** is one step that a picture goes through.

### 2. Test it

Rust:

```bash
(cd ext-mine && cargo test)
```

Python:

```bash
(cd ext-mine && uv run pytest)
```

Tetera needn't be running.

### 3. Pack it

```bash
cargo xtask ext pack ext-mine
```

It makes one file, a **package**: `ext-mine/dist/org.example.mine-0.1.0.tetx`.

### 4. Start Tetera

In a second terminal, and leave it running:

```bash
cargo run --release -p tetera-server
```

It is ready when it says `serving`. If Tetera runs as a service on this PC, it is running already: skip this step.

### 5. Install it

```bash
cargo xtask ext install ext-mine/dist/org.example.mine-0.1.0.tetx
```

It says *Installed org.example.mine 0.1.0*. Tetera uses it **from its next start**, so restart it:

| How Tetera runs | How to restart it |
|---|---|
| In a terminal | Press Ctrl+C there, and start it again |
| As a service | Add `--restart` to the command above |

Then run the same command again. It says *The server has loaded it*.

### 6. See it live

Save a **recipe**, which is a list of nodes. This one has only yours, and halves the picture's brightness:

```bash
curl -X POST http://127.0.0.1:8310/pipeline/save_recipe -H 'Content-Type: application/json' -d '{"recipe": {"name": "mine", "inputs": {"image": {"kind": "image", "channels": 3, "sample": "u8"}}, "nodes": [{"id": "gain", "node": "mine.gain", "params": {"gain": 0.5}, "inputs": {"image": "image"}}], "outputs": {"image": "gain.image"}}}'
```

Start the camera:

```bash
curl -X POST http://127.0.0.1:8310/camera/start_streaming
```

Look at both in a browser. The second is half as bright:

| The picture | Where |
|---|---|
| As it is | <http://localhost:8310/api/v1/preview/mjpeg> |
| Through your node | <http://localhost:8310/api/v1/preview/mjpeg?recipe=mine> |

### 7. Change it

1. Change the code: `ext-mine/src/lib.rs` in Rust, `ext-mine/ext_mine.py` in Python.
2. Give it a new version, such as `0.1.1`, in `manifest.toml`. Tetera refuses a changed package with an old version.
3. Test, pack, install and restart, as above.

### If it doesn't work

| What you see | What to do |
|---|---|
| *doesn't answer* | Start Tetera. Or say where it is: `--server http://127.0.0.1:8310` |
| *It is used from the server's next start* | Restart Tetera |
| *the server hasn't loaded it*, and why | Fix what it says, give it a new version, install it again |
| *is refused*, and why | Fix what it says, pack it again |
| No picture comes through the recipe | Your node fails. In Python, Tetera's log says why. In Rust, [run it on a dataset](#run-a-node-on-a-dataset): the job says why |

## What an extension can add

| It adds | What that is | Where it shows | The sample, in Rust and in Python |
|---|---|---|---|
| A node | A step for a picture | Recipes: the live view, and batches | [`ext-invert`](../../extensions/samples/rust/ext-invert/README.md), [`ext-py-threshold`](../../extensions/samples/python/ext-py-threshold/README.md) |
| A workflow | A program that drives the microscope | A job | [`ext-spiral-scan`](../../extensions/samples/rust/ext-spiral-scan/README.md), [`ext-py-spiral-scan`](../../extensions/samples/python/ext-py-spiral-scan/README.md) |
| Artifacts | What it found: tables, boxes, masks, reports | With the result | [`ext-regions`](../../extensions/samples/rust/ext-regions/README.md), [`ext-py-regions`](../../extensions/samples/python/ext-py-regions/README.md) |
| A panel | A form and buttons | The app (from Milestone 4) | The same two |

**Copy a sample to start from it.** Each has a README.

### Rust or Python?

| | Rust | Python |
|---|---|---|
| Speed | Fast. Good for the live view | Slower. Each picture is copied to another process |
| The GPU | Yes | No |
| Libraries | Any crate | Any library with a lock file, such as SciPy |
| If it crashes | **It can end Tetera.** A panic is caught, but not a crash in a library in C | Only its own process ends. Tetera starts it again |
| If it hangs | Tetera can't stop it | Tetera stops it after a time limit |

An extension is **trusted**: it can do whatever Tetera can. Install only what you trust.

## The package

A package is a zip file that ends in `.tetx`. `ext pack` makes it. Its `manifest.toml` says what is in it:

| Field | What it is |
|---|---|
| `id` | Its name everywhere, such as `org.example.mine`. It can't change |
| `version` | Such as `0.1.0`. A changed package needs a new one |
| `name`, `publisher`, `license`, `description` | What people see |
| `extension-api` | The version of Tetera's extension API it works with: `^1` |
| `kind` | `rust` or `python` |
| `permissions` | What it asks for: `gpu`, `instrument` (the microscope), or neither |
| `[provides]` | The nodes, workflows and panels it adds. **These must be exactly the ones in its code** |

Every rule: [`tetera-ext`](../../crates/tetera-ext/README.md#packages).

To see what is installed, or to turn one off, use Tetera's API at <http://localhost:8310/docs>:

| Call | What it does |
|---|---|
| `extensions/installed` | Lists them |
| `extensions/plan` | Says what the last start did with each, and why |
| `extensions/disable`, `enable`, `remove` | Turns one off, on, or takes it away, at the next start |

## What Tetera promises

Extensions work with **version 1 of Tetera's extension API**.

- **Rust:** any Rust compiler will do, as the two meet through plain C functions. Build with `panic = "unwind"`, as the template does, so that Tetera can catch a panic.
- **Python:** each extension has its own process and its own libraries, at the exact versions in its `uv.lock`.
- **An extension for another version** is refused, and Tetera says why. It is never half-loaded.
- **One that fails to load** doesn't stop the others, or Tetera.

**Version 1 is frozen** (since Milestone 2's close). An extension that works with it today keeps working after an update of Tetera, for as long as Tetera has version 1.

Why it is so: [ADR-0026](../adr/0026-the-rust-extension-abi.md) for Rust, [ADR-0028](../adr/0028-the-python-extension-runtime.md) for Python.

## The SDKs

Tetera gives each language a library, its **SDK**. The templates use it already.

| | Rust | Python |
|---|---|---|
| The SDK | [`tetera-ext-sdk`](../../crates/tetera-ext-sdk/README.md) | [`tetera_ext`](../../python/tetera-ext/README.md) |
| A node is | A type with the `Node` trait | A function with `@node` |
| Its parameters are | A struct. Its comments are what users see | The arguments after `*` |
| A workflow is | A type with the `Workflow` trait | A function with `@workflow` |
| To test without Tetera | `run_in_memory` | Call the function |

## Nodes

A node takes some values, and gives some values.

| Value | In Rust | In Python |
|---|---|---|
| A picture, of 8-bit, 16-bit or decimal samples | `Input::U8`, `U16`, `F32` | A NumPy array |
| A raw frame from the camera | `Input::Raw` | `Raw` |
| A number | `Input::Scalar` | `float` |
| Named numbers | `Input::Table` | `dict` |

- **An input can't be changed,** and is only good during its call. Copy what you keep.
- **An output** is made new each time.
- **Say no early.** A wrong parameter is best refused in `prepare` (Rust) or by its hint (Python). Then the recipe is refused, before any picture comes.
- **A node that fails** fails its own frame. The live view goes on.

**A slow node** makes the live view skip frames. It doesn't slow the camera.

### Run a node on a dataset

A dataset holds raw frames, as the camera gave them. So its recipe makes a picture first, with two of Tetera's own nodes:

```bash
curl -X POST http://127.0.0.1:8310/pipeline/save_recipe -H 'Content-Type: application/json' -d '{"recipe": {"name": "mine_batch", "inputs": {"raw": {"kind": "raw"}}, "nodes": [{"id": "rgb", "node": "tetera.demosaic", "inputs": {"raw": "raw"}}, {"id": "show", "node": "tetera.display", "params": {"levels": [{"black": 0, "white": 4095}]}, "inputs": {"image": "rgb.image"}}, {"id": "gain", "node": "mine.gain", "params": {"gain": 0.5}, "inputs": {"image": "show.image"}}], "outputs": {"image": "gain.image"}}}'
```

Then run it, with your dataset's ID:

```bash
curl -X POST http://127.0.0.1:8310/pipeline/run -H 'Content-Type: application/json' -d '{"dataset": "<the ID>", "recipe": "mine_batch"}'
```

`jobs/list` shows how it goes. If your node fails, the job's `error` says why.

## The GPU

Only for Rust. Add `permissions = ["gpu"]` to the manifest, and `.on_gpu()` to the node's description. You bring your kernels as bytes; you don't link CUDA.

- **Pictures stay on the GPU,** so nothing is copied.
- **With `.on_gpu()`,** your node must also work without a GPU. With `.on_gpu_alone()`, it is unavailable there.
- **Tetera can't check what your kernel does.** A wrong one can spoil the GPU until Tetera restarts.

More: [the SDK](../../crates/tetera-ext-sdk/README.md#the-gpu), and [`ext-invert`](../../extensions/samples/rust/ext-invert/README.md).

## Workflows

A workflow moves the stage, sets the light and the camera, takes frames, and saves them in a dataset. Add `permissions = ["instrument"]` to the manifest.

- **It runs as a job,** after the jobs before it. The live view is back at the end.
- **It can be cancelled.** Then its next call to the microscope fails. Let that end it: `?` in Rust; in Python, don't catch it.
- **The stage and the light stay** where the workflow leaves them.

Start one through `workflows/run`. More: [Rust](../../crates/tetera-ext-sdk/README.md#writing-a-workflow), [Python](../../python/tetera-ext/README.md#workflows).

## Artifacts

An artifact is something your code found or made, kept with the result.

| Kind | Such as |
|---|---|
| Image, pyramid, volume | A mask |
| Table | One row for each cell |
| Annotations | A box around each cell |
| Report | A text that shows the others |

- **From a node,** they are kept when it runs in a batch. The live view keeps none.
- **From a workflow,** they are kept at once, with its dataset.
- **A pyramid larger than memory,** such as a stitched mosaic, a workflow writes a region at a time: in Rust with `begin_by_regions`, in Python with `pyramid_by_regions`. Tetera writes each to disk as it comes, and makes the smaller levels at the end.

Each can be downloaded, such as a table as CSV. More: [Rust](../../crates/tetera-ext-sdk/README.md#making-artifacts), [Python](../../python/tetera-ext/README.md#artifacts).

## Panels

A panel is a form, some buttons, and the artifacts to show. It is a JSON file, `panels/<id>.json`: you write no code for it, and Tetera's app draws it (from Milestone 4).

A button runs one of your nodes on every frame of a dataset, or one of your workflows. The form's values become its parameters.

More: [what a panel may hold](../../crates/tetera-ext/README.md#panels), and [a whole one](../../extensions/samples/rust/ext-regions/panels/samples.regions_panel.json).

## Before you share it

1. Its tests pass, and `ext pack` takes it.
2. It works in a live recipe, and in a batch, if it has a node.
3. Its README says what it does, and its manifest has its licence.
4. Its version is new.
