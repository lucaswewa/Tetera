# ext-py-spiral-scan

A sample Python extension of Tetera (P2.06b, [ADR-0029](../../../../docs/adr/0029-workflow-extensions.md)): one workflow, `samples.py_spiral_scan`. It takes frames along a spiral from where the stage is, into a dataset. It is [`ext-spiral-scan`](../../rust/ext-spiral-scan/README.md) in Python, and goes to the same positions.

- **`spiral_scan.py`:** the workflow, a function.
- **`manifest.toml`:** what Tetera needs to know of it. It names the `instrument` permission, so that the workflow may drive the microscope.
- **`pyproject.toml` and `uv.lock`:** its libraries, NumPy alone, at exact versions. Tetera brings `tetera_ext` itself.

A package is these four files, zipped.

| Parameter | What it is |
|---|---|
| `project`, `name` | The dataset's project and name |
| `frames` | How many frames, from 1 to 10,000 |
| `spacing_um` | How far apart the frames are, in µm. If left out, nine tenths of the frame's shorter side |

Each frame is named for its point, `point 1` from the middle out, and the dataset keeps the spiral as its plan (P3.04a). The frames are written behind the run: the result says how long each `add` took, `add_ms`.

At the end, the stage goes back to where it started. If the run is cancelled, it stays where it is.

## How to try it

```bash
cargo run --release -p tetera-ext --example workflow -- --python
```

It needs uv. It packs this extension, installs it, runs it on a pretend microscope, and then cancels a second run.
