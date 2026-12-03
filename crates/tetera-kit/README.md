# tetera-kit

Tetera's extension kit, L6 (plan §6.12): it makes a new extension from a template, packs an extension into a `.tetx` file, and installs it on a server. Run it as `cargo xtask ext`.

To learn it step by step, read [the guide](../../docs/extensions/guide.md).

## Make an extension

```bash
cargo xtask ext new rust org.example.mine
```

```bash
cargo xtask ext new python org.example.mine
```

Each makes a folder, `ext-mine`, with a node that works, its tests, its manifest and a README. `--into` says where.

- **It needs no network.** The libraries are the versions that Tetera itself uses.
- **It finds Tetera's SDK** in the folder that the kit was built from.
- **A wrong ID is refused,** and so is a folder that is already there. Then nothing is written.

## Pack an extension

```bash
cargo xtask ext pack ext-mine
```

It writes `ext-mine/dist/org.example.mine-0.1.0.tetx`. `--into` says where else, and several folders may be given.

| Language | What is done first | What is packed |
|---|---|---|
| Rust | It is built in release. Its panics must unwind, so that Tetera can catch them | The manifest, the library, `panels/`, and the README and licence files |
| Python | Its `uv.lock` must fit its `pyproject.toml` | Every file, but not `tests/`, `dist/`, packages, caches and hidden files |

- **The package is read back** as an install reads it, before it is written. So a package that wouldn't install isn't made, and an older one stays as it was.
- **The same files make the same package,** byte for byte.
- **A link is refused.**

## Install a package

```bash
cargo xtask ext install ext-mine/dist/org.example.mine-0.1.0.tetx
```

It sends the package to the server at `http://127.0.0.1:8310`. `--server` says another.

- **The server uses it from its next start.** Run the command again after that, and it says whether the server loaded it, or why not.
- **`--restart`** restarts the server's service, and waits up to 90 s for it to be back. It is for a Tetera that runs as a service.
- **A refusal** is the server's own words, and the command fails.

## How to try it

```bash
cargo run --release -p tetera-kit --example kit
```

1. It makes an extension from the Rust template, runs its tests, and packs it.
2. A package without one of its panels is refused.
3. It packs every Rust sample in `extensions/samples`.

`-- --python` does the same for Python. It needs uv, and the network the first time. `-- --smoke` runs as it is, and Python only with `TETERA_PYTHON=1`.

```bash
cargo run --release -p tetera-kit --example install
```

1. It makes an extension from the Rust template, and packs it.
2. It starts a server with the virtual microscope, installs the package, and starts the server again.
3. It shows the live view through the new node, at half its brightness.

`-- --python` does both for Python too. `-- --smoke` uses a tiny camera, without the GPU.

The gate runs both when the kit or a sample changes, so the templates and the samples keep working.
