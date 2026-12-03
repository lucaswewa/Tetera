# {crate}

An extension of Tetera, in Python. Its node, `{node}`, makes an image brighter or darker.

| File | What it is |
|---|---|
| `manifest.toml` | What Tetera needs to know of it |
| `{module}.py` | The node, a function |
| `tests/` | Its tests, which run without Tetera |
| `pyproject.toml`, `uv.lock` | Its libraries, at exact versions |

Test it, in this folder:

```bash
uv run pytest
```

After a change to `pyproject.toml`:

```bash
uv lock
```

Pack it, in Tetera's folder:

```bash
cargo xtask ext pack {folder}
```
