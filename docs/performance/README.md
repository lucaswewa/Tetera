# Performance

Each milestone's budgets, measured, and what keeps the instrument from growing as it runs (plan §6.15, §8's G3).

| Document | What it is |
|---|---|
| [Milestone 1's baseline](m1-baseline.md) | Plan §6.15's budgets against what `cargo xtask perf` measured, the machine it ran on, and each miss explained |
| [Milestone 2's baseline](m2-baseline.md) | The same, with the extensions' budgets |

## `cargo xtask perf`

Runs the budget examples in release builds, with CUDA. Each example prints what it measured as `perf: <key> <value> <unit>` lines:

- `tetera-sim`'s `virtual-camera`, on the GPU and with `--cpu`;
- `tetera-imaging`'s `isp` and `demosaic`;
- `tetera-api`'s `preview-stream`, and `autofocus` with `--perf`;
- `tetera-acquire`'s `recorder`;
- `tetera-api`'s `ext-nodes` with `--perf`, what a Rust extension's node costs beyond its work;
- `tetera-api`'s `mixed-recipe`, the way to Python and back, and the live view through a node of each language. It needs uv.

The task reads the lines and judges each budget in `xtask/src/perf.rs`: met, missed, or missed with the reason it is accepted. Then it writes [the milestone's baseline](m2-baseline.md). It passes when every budget is met or explained. The examples' logs are in `target/perf/`.

```bash
cargo xtask perf
```

## `cargo xtask soak`

Runs the release server, with CUDA, on a data root and a port of its own, its power actions dry runs:

- **the extensions:** three samples are packed, installed, and loaded by a second start: a Rust node, a Python node and a workflow. It needs uv;
- **the load:** a master dark first. Then two preview clients read the MJPEG stream throughout, one of them through both nodes. A loop captures a frame, runs `denoise and colour` over it, takes a z-scan of three planes, and runs the workflow, deleting the datasets each time. The Python worker is killed every two minutes, and must be back and serving within 30 s;
- **the watch:** every 10 s, the server's memory, threads and open handles, the GPU's memory, the disk its roots take, the Python workers' memory, and the shared memory;
- **the verdict:** after a warm-up, a sixth of the run and at least a minute, each series' Theil–Sen slope. A series grows when its slope is past its limit an hour, and the lower end of its 95 % confidence interval is above zero. Growth fails the soak, and so do the server stopping, a cycle failing, a preview with no frames, or a killed worker that doesn't serve again.

| Series | Its limit an hour |
|---|---|
| Memory (`VmRSS`) | 64 MiB |
| VRAM (the GPU's in all, as WSL's `nvidia-smi` doesn't say a process's) | 64 MiB |
| Open handles | 8 |
| Threads | 4 |
| The data root's disk | 256 MiB |
| The Python workers' memory | 64 MiB |
| Shared memory | 64 MiB |

```bash
cargo xtask soak --hours 1                 # as G3 runs it
cargo xtask soak --minutes 5 --every 5     # a short look
cargo xtask soak --minutes 5 --every 5 --leak
cargo xtask soak --minutes 5 --every 5 --leak-node
```

**A 5-minute run can fail on the graphics memory (VRAM) by chance.** It climbs for the first 6 minutes, then stays level. If that is all that fails, run 20 minutes.

`--leak` builds the server with its `soak-leak` feature, which leaks a mebibyte a second on purpose. `--leak-node` takes an extension whose node leaks about as much. The soak must fail on the server's memory, both times. Each run writes `target/soak/<time>/`: `summary.md`, `samples.csv`, and the server's and the build's logs.
