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
  - it must run on the CPU, until P2.03b;
  - it must not be fusable;
  - none of its ports may carry an encoded image.

  An extension one of whose nodes fails is refused whole, and its plan says why;
- **its steps** convert the pipeline's values on the host to `Data` and back. The pipeline moves a value from the GPU first, counting the copy, for a node on the CPU alone;
- **a step's failure or panic** is its frame's or its job's error, never the server's.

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
