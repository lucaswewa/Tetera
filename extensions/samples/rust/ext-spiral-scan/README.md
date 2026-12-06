# ext-spiral-scan

A sample Rust extension of Tetera (P2.06a″, [ADR-0029](../../../../docs/adr/0029-workflow-extensions.md)). It gives one workflow, `samples.spiral_scan`, which takes pictures along a spiral from where the stage is. They go into a dataset. It is written in safe Rust, `#![forbid(unsafe_code)]`, against the SDK's `Workflow`, and exported with `export!(workflows: [SpiralScan])`.

| Parameter | What it is |
|---|---|
| `project` | The project the dataset goes into |
| `name` | The dataset's name |
| `frames` | How many pictures, from 1 to 10,000 |
| `spacing_um` | How far apart the turns are, and the pictures along them, in µm. By default, nine tenths of the picture's shorter side |

- **The spiral** is Archimedes': its turns are evenly spaced. The first pictures are closer together, as the spiral is most curled in its middle.
- **Each picture is named for its point,** `point 1` from the middle out, and the dataset keeps the spiral as its plan: its kind, its middle, its spacing and how many pictures. Both are M3's calls (P3.04a), so `manifest.toml` asks for the extension API `^1.1`.
- **The pictures are written behind the run,** so adding one takes a copy, not a write. The result says how long each `add` took: `add_ms`, the median and the longest.
- **At the end,** the stage goes back to the middle.
- **Cancelled,** the pictures taken so far are kept, and the stage stays where it is.
- **`manifest.toml`** names the `instrument` permission.

## How to try it

```bash
cargo run --release -p tetera-api --example workflows
```

The tests check the spiral's shape and the parameters refused: `cargo test -p ext-spiral-scan`. Its run on the simulated microscope is in `tetera-api`'s tests.
