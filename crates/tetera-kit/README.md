# tetera-kit

Tetera's extension kit, L6 (plan §6.12): it makes a new extension from a template, and packs an extension into a `.tetx` file. Run it as `cargo xtask ext`.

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

## How to try it

```bash
cargo run --release -p tetera-kit --example kit
```

1. It makes an extension from the Rust template, runs its tests, and packs it.
2. A package without one of its panels is refused.
3. It packs every Rust sample in `extensions/samples`.

`-- --python` does the same for Python. It needs uv, and the network the first time. `-- --smoke` runs as it is, and Python only with `TETERA_PYTHON=1`.

The gate runs it when the kit or a sample changes, so the templates and the samples keep working.
