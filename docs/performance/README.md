# Performance

Each milestone's budgets, measured, and what keeps the instrument from growing as it runs (plan §6.15, §8's G3).

| Document | What it is |
|---|---|
| [Milestone 1's baseline](m1-baseline.md) | Plan §6.15's budgets against what `cargo xtask perf` measured, the machine it ran on, and each miss explained |
| [Milestone 2's baseline](m2-baseline.md) | The same, with the extensions' budgets |
| [Milestone 3's baseline](m3-baseline.md) | The same, with the stitch, deep zoom, depth from focus, nuclei and volumes |
| [Milestone 4's baseline](m4-baseline.md) | The same, with the app's |
| [The real camera's baseline](m5-camera-baseline.md) | The MIChrome 20's recorder, preview and page over this PC's USB link, from `cargo xtask perf --camera` (P5.06a) |

## `cargo xtask perf`

Runs the budget examples in release builds, with CUDA. Each example prints what it measured as `perf: <key> <value> <unit>` lines:

- `tetera-sim`'s `virtual-camera`, on the GPU and with `--cpu`;
- `tetera-imaging`'s `isp` and `demosaic`;
- `tetera-api`'s `preview-stream`, and `autofocus` with `--perf`;
- `tetera-acquire`'s `recorder`;
- `tetera-api`'s `ext-nodes` with `--perf`, what a Rust extension's node costs beyond its work;
- `tetera-api`'s `mixed-recipe`, the way to Python and back, and the live view through a node of each language. It needs uv;
- `tetera-api`'s `stitch`, the tiles stitched a second; `deep-zoom`, a tile the first time and kept; `depth` with `--gpu`, depth from focus on the GPU and the CPU; `nuclei`, a frame's nuclei in a batch, which needs uv; and `volume-routes`, a brick of 512³ voxels.

Then the app's part (P4.12b): the app and the release server built, the server started on a port of its own with its data in a scratch folder, the simulator as configured by default, and two scripts of `web/` run against it in Chromium, printing the same lines:

- `npm run budgets`: the bundles gzipped, what the page loads first, the largest chunk and the whole app; the first frame after opening the Control tab, the median of five loads, nothing cached; the share of the frames sent that the live view draws; and a frame not seen before in deep zoom, sharp, the median of 20;
- `npm run latency -- <url> 200`: exposure end to the page's paint, the 95th percentile.

The task reads the lines and judges each budget in `xtask/src/perf.rs`: met, missed, or missed with the reason it is accepted. Then it writes [the milestone's baseline](m4-baseline.md). It passes when every budget is met or explained. The logs are in `target/perf/`.

```bash
cargo xtask perf
```

`cargo xtask perf --app` runs the app's part alone, and writes no baseline.

### The real camera's

`cargo xtask perf --camera` measures the real camera's budgets alone (P5.06a), `camera.tucsen.*` in `xtask/src/perf.rs`, with the MIChrome 20 attached to WSL:

- `tetera-api`'s `camera-budgets`: the recorder in mode 0 at 8 bits for 10 minutes, each segment of its log deleted once the next is begun, so the disk holds two; and the preview's stream in modes 0 and 1 to a client that acknowledges each frame at once, from each frame's exposure end, estimated, to its receipt, that less the readout, and the share of the camera's frames it got;
- the app and the release server on `configs/instrument.toml`, its keys for the task added, and in each mode `npm run latency` under the mode's key: exposure end to the page's paint, and the share of the camera's frames the page got.

It writes [the real camera's baseline](m5-camera-baseline.md). Without `TETERA_TUCSEN=1` it runs nothing, says each budget not measured, leaves the baseline as it was, and fails. The rates are this link's: the SDK lengthens each row for the link it measures as it opens the camera.

```bash
TETERA_TUCSEN=1 cargo xtask perf --camera
```

## `cargo xtask soak`

Runs the release server, with CUDA, on a data root and a port of its own, its power actions dry runs, and glibc's mmap threshold fixed at 1 MiB, so that each freed block of a mebibyte or more is handed back and the server's memory follows what it holds (P3.10):

- **the extensions:** three samples and `ext-stitch` are packed, installed, and loaded by a second start: a Rust node, a Python node, a workflow and the stitch. It needs uv;
- **the load:** the camera's exposure set to 5 ms, then a master dark, and a master flat with the sample off the stage. Then two preview clients read the MJPEG stream throughout, one of them through both nodes. A loop captures a frame, runs `denoise and colour` over it, takes a z-scan of three planes, runs the workflow, and takes a raster scan of 2 × 2 tiles, which `stitch.mosaic` stitches, deleting the datasets each time. A job that doesn't end within its limit, 10 min, or 2 min for the stitch, fails its cycle, and is cancelled. The Python worker is killed every two minutes, and must be back and serving within 30 s;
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
cargo xtask soak --minutes 5 --leak-vram
cargo xtask soak --camera --minutes 60     # the real camera (P5.06b)
```

**A 5-minute run can fail on the graphics memory (VRAM) by chance.** It climbs for the first 6 minutes, then stays level. If that is all that fails, run 20 minutes.

`--leak` builds the server with its `soak-leak` feature, which leaks a mebibyte a second on purpose. `--leak-node` takes an extension whose node leaks about as much. The soak must fail on the server's memory, both times. `--leak-vram`, the server's `soak-leak-vram` feature, leaks a mebibyte of the GPU's memory a second, and the soak must fail on the VRAM (P5.06b). Each run writes `target/soak/<time>/`: `summary.md`, `samples.csv`, `gpu.csv`, `gpu.json`, and the server's and the build's logs.

**The GPU's clocks** are sampled with the rest, and the summary says each clock's median against its most, and how often each power state was seen. The driver lowers them between bursts of work, as Windows' power settings say; those are the owner's, so they are reported, not changed (Q106). `gpu.json` keeps them, and `cargo xtask doctor` reports the newest soak's.

### On the real camera

`--camera` soaks the MIChrome 20 beside the virtual stage, as `configs/instrument.toml` has them, instead of the simulator (P5.06b):

- **the camera:** mode 0 at 8 bits, its most frames a second and its most bytes, as `perf --camera` sets it;
- **the live view:** three pages read the MJPEG stream throughout, one asking every frame, one three a second and one a frame a second;
- **the load:** a loop of a capture, a burst of 20 through the recorder, and a z-scan of three planes on the virtual stage, deleting the datasets each time; after each, a minute of the live view alone;
- **the pages' share:** in those minutes each page's frames are counted against the camera's own, `/camera/frames`. A page that gets less than four fifths of what it asked, or of the camera's rate if less, fails the soak.

It leaves out what needs the simulator or the owner's hands: the master dark and flat, which need the lamp off and the sample out; the batch, whose recipes all take a dark; and the extensions, whose stitch needs a field that moves under the camera. With no extensions, no worker is killed, and the workers' memory is nothing.
