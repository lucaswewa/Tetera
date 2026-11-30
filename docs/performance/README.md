# Performance

Each milestone's budgets, measured, and what keeps the instrument from growing as it runs (plan §6.15, §8's G3).

| Document | What it is |
|---|---|
| [Milestone 1's baseline](m1-baseline.md) | Plan §6.15's budgets against what `cargo xtask perf` measured, the machine it ran on, and each miss explained |

## `cargo xtask perf`

Runs the budget examples in release builds, with CUDA. Each example prints what it measured as `perf: <key> <value> <unit>` lines:

- `tetera-sim`'s `virtual-camera`, on the GPU and with `--cpu`;
- `tetera-imaging`'s `isp` and `demosaic`;
- `tetera-api`'s `preview-stream`, and `autofocus` with `--perf`;
- `tetera-acquire`'s `recorder`.

The task reads the lines and judges each budget in `xtask/src/perf.rs`: met, missed, or missed with the reason it is accepted. Then it writes [the baseline](m1-baseline.md). It passes when every budget is met or explained. The examples' logs are in `target/perf/`.

```bash
cargo xtask perf
```

## `cargo xtask soak`

Runs the release server, with CUDA, on a data root and a port of its own, its power actions dry runs:

- **the load:** a master dark first. Then a preview client reads the MJPEG stream throughout, while a loop captures a frame, runs `denoise and colour` over it, and takes a z-scan of three planes, deleting the datasets each time;
- **the watch:** every 10 s, the server's memory, threads and open handles, the GPU's memory, and the disk its roots take;
- **the verdict:** after a warm-up, a sixth of the run and at least a minute, each series' Theil–Sen slope. A series grows when its slope is past its limit an hour, and the lower end of its 95 % confidence interval is above zero. Growth fails the soak, and so do the server stopping, a cycle failing, or a preview with no frames.

| Series | Its limit an hour |
|---|---|
| Memory (`VmRSS`) | 64 MiB |
| VRAM (the GPU's in all, as WSL's `nvidia-smi` doesn't say a process's) | 64 MiB |
| Open handles | 8 |
| Threads | 4 |
| The data root's disk | 256 MiB |

```bash
cargo xtask soak --hours 1                 # as G3 runs it
cargo xtask soak --minutes 5 --every 5     # a short look
cargo xtask soak --minutes 5 --every 5 --leak
```

`--leak` builds the server with its `soak-leak` feature, which leaks a mebibyte a second on purpose. The soak must fail on its memory. Each run writes `target/soak/<time>/`: `summary.md`, `samples.csv`, and the server's and the build's logs.
