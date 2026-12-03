# ext-py-threshold

A sample Python extension of Tetera (P2.04d, [ADR-0028](../../../../docs/adr/0028-the-python-extension-runtime.md)): one node, `samples.threshold`. It keeps an 8-bit image's samples above `level`, makes the rest 0, and counts the ones kept.

- **`threshold.py`:** the node, a function.
- **`manifest.toml`:** what Tetera needs to know of it.
- **`pyproject.toml` and `uv.lock`:** its libraries, NumPy alone, at exact versions. Tetera brings `tetera_ext` itself.

A package is these four files, zipped.

## How to try it

```bash
cargo run --release -p tetera-ext --example python-node
```

It needs uv. It packs this extension, installs it with its libraries, starts again without running Python, and thresholds an image with it.
