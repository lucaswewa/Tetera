# Milestone 4's performance baseline

Plan §6.15's budgets, measured by `cargo xtask perf` (P4.12b): each budget example in release, with CUDA, and the app's against the release server in Chromium. Written by the task; run it again to measure again.

| Measured on | |
|---|---|
| Commit | 86b9f57 |
| Day | 2026-12-15 |
| CPU | 12th Gen Intel(R) Core(TM) i9-12900, 24 CPUs in WSL |
| Memory | 31.2 GiB |
| GPU | NVIDIA RTX A2000 12GB, driver 621.40, 12282 MiB |
| Kernel | 6.18.58.1-microsoft-standard-WSL2 |

## The budgets

| What | Budget | Measured | |
|---|---|---|---|
| Virtual camera, full frame, GPU, still | ≤ 40.0 ms | 50.9 ms | missed: the RTX A2000 is slower than the RTX 3070 Ti, where P1.12c measured 40 ms or less; the camera still keeps its 14.49 fps, none dropped, as a frame has 69 ms. M5 tunes the budget, or the renderer |
| Virtual camera, full frame, GPU, jogging at 1 mm/s at 20× | ≤ 40.0 ms | 190 ms | missed: at 1 mm/s at 20× each frame makes the tiles newly in view, about 150 (P1.12c), which took 74 ms on the RTX 3070 Ti and take longer on the RTX A2000, which then drops frames; at 100 µm/s a frame is within it, and at 250 µm/s the camera keeps its rate. Making tiles ahead of the jog is M5's |
| Virtual camera, CPU fallback, its 912 × 608 sensor | ≤ 400 ms | 187 ms | met |
| Fused ISP, 20 MP to a 1920 × 1280 preview, GPU | ≤ 10.0 ms | 7.97 ms | met |
| JPEG, 1920 × 1280, quality 80 | ≤ 10.0 ms | 4.16 ms | met |
| Preview, exposure end to its receipt, localhost, 95th percentile | ≤ 100 ms | 82.2 ms | met |
| Live view rate, full resolution, 8 bits: the camera's 14.49 fps | ≥ 14.2 fps | 14.5 fps | met |
| Live view rate, binned 2 × 2, 8 bits | ≥ 30.0 fps | 53.1 fps | met |
| Recorder, sustained to scratch: every frame of the camera's 289 MB/s kept | ≥ 289 MB/s | 289 MB/s | met |
| Autofocus at 10×, simulated, the median of 10 | ≤ 5.00 s | 3.48 s | met |
| A Rust node, its call alone, CPU | ≤ 0.10 ms | 0.0008 ms | met |
| A Rust node beyond its work, a full frame in 8 bits, CPU | ≤ 20.0 ms | 13.3 ms | met |
| A Rust node, its call alone, GPU | ≤ 0.50 ms | 0.0539 ms | met |
| To Python and back, 1920 × 1280 in 8 bits | ≤ 3.00 ms | 0.98 ms | met |
| To Python and back, a full frame in 8 bits | ≤ 20.0 ms | 5.80 ms | met |
| Live view through a Rust and a Python node, 1920 × 1280, binned 2 × 2 | ≥ 20.0 fps | 22.9 fps | met |
| Stitching tiles of 5,472 × 3,648, each read through `raw-to-colour`: a 10 × 10 scan in 5.6 min | ≥ 0.30 tiles/s | 0.34 tiles/s | met |
| A deep-zoom tile the first time, the median | ≤ 10.0 ms | 1.10 ms | met |
| A deep-zoom tile kept, the median | ≤ 1.00 ms | 0.0870 ms | met |
| Depth from focus, 21 full frames, GPU, from reading to keeping | ≤ 15.0 s | 13.9 s | met |
| Depth from focus, 21 full frames, CPU, from reading to keeping | ≤ 30.0 s | 14.2 s | met |
| Nuclei found in a full frame at 20×, a batch through `raw-to-colour` | ≤ 20.0 s | 24.5 s | **missed** |
| A brick of 512³ colour voxels, the round trip | ≤ 1000 ms | 250 ms | met |
| The app: what the page loads first, gzipped | ≤ 100 kB | 128 kB | missed: Vue's runtime with Vue Router, vue-i18n with its message compiler, as the strings are plain objects compiled as the app runs, and the shell's Reka UI and Floating UI: 128 kB. Precompiled strings would leave the compiler out, through a build plugin, a dependency the owner hasn't seen (P4.12b's notes) |
| The app: its largest chunk, gzipped | ≤ 300 kB | 244 kB | met |
| The app: the whole of it, gzipped | ≤ 1200 kB | 728 kB | met |
| The app: the first frame after opening the Control tab, the median of 5 | ≤ 2000 ms | 243 ms | met |
| The app: a frame not seen before in deep zoom, sharp, the median of 20 | ≤ 150 ms | 54.0 ms | met |
| The app: the live view's rate, the share of the camera's frames it draws | ≥ 95.0 % | 99.0 % | met |
| The app: the live view's rate after a burst of 20 is captured | ≥ 95.0 % | 81.0 % | missed: after a capture the server's exposure to acknowledgement rises from about 42 ms to 65, the camera's settings as they were, and two frames unacknowledged carry about 43 a second of the camera's 53; its cause is followed in a task of its own (P4.12b's notes) |
| The app: exposure end to the page's paint, the 95th percentile | ≤ 100 ms | 77.9 ms | met |

## Every measurement

Each `perf:` line the examples printed, the budgets' among them.

| Key | Measured |
|---|---|
| `app.chunk.largest.gzip` | 244 kB |
| `app.control.first_frame` | 243 ms |
| `app.deepzoom.cold` | 54.0 ms |
| `app.entry.gzip` | 128 kB |
| `app.exposure_to_paint.p95` | 77.9 ms |
| `app.live.share` | 99.0 % |
| `app.live.share.after_capture` | 81.0 % |
| `app.total.gzip` | 728 kB |
| `autofocus.10x.median` | 3.48 s |
| `camera.cpu.jogging` | 154 ms |
| `camera.cpu.mode0.12bit` | 246 ms |
| `camera.cpu.mode0.8bit` | 187 ms |
| `camera.cpu.mode1.12bit` | 72.7 ms |
| `camera.cpu.mode1.8bit` | 59.6 ms |
| `camera.cpu.mode2.12bit` | 62.1 ms |
| `camera.cpu.mode2.8bit` | 51.4 ms |
| `camera.gpu.jogging` | 190 ms |
| `camera.gpu.mode0.12bit` | 51.2 ms |
| `camera.gpu.mode0.8bit` | 50.9 ms |
| `camera.gpu.mode1.12bit` | 11.1 ms |
| `camera.gpu.mode1.8bit` | 11.2 ms |
| `camera.gpu.mode2.12bit` | 5.21 ms |
| `camera.gpu.mode2.8bit` | 7.07 ms |
| `depth.cpu.all` | 14.2 s |
| `depth.cpu.computing` | 1.63 s |
| `depth.gpu.all` | 13.9 s |
| `depth.gpu.computing` | 1.00 s |
| `isp.binned.fused` | 12.8 ms |
| `isp.full.fused` | 7.97 ms |
| `jpeg.1920x1280.q80` | 4.16 ms |
| `live.cpu.mode0.12bit` | 5.92 fps |
| `live.cpu.mode0.8bit` | 6.04 fps |
| `live.cpu.mode1.12bit` | 18.6 fps |
| `live.cpu.mode1.8bit` | 20.5 fps |
| `live.cpu.mode2.12bit` | 21.7 fps |
| `live.cpu.mode2.8bit` | 21.5 fps |
| `live.gpu.mode0.12bit` | 7.24 fps |
| `live.gpu.mode0.8bit` | 14.5 fps |
| `live.gpu.mode1.12bit` | 26.6 fps |
| `live.gpu.mode1.8bit` | 53.1 fps |
| `live.gpu.mode2.12bit` | 33.9 fps |
| `live.gpu.mode2.8bit` | 67.3 fps |
| `live.mixed` | 22.9 fps |
| `live.plain` | 53.2 fps |
| `nuclei.20x` | 24.5 s |
| `nuclei.50x` | 16.9 s |
| `preview.quick.median` | 72.2 ms |
| `preview.quick.p95` | 82.2 ms |
| `preview.slow.median` | 283 ms |
| `preview.slow.p95` | 305 ms |
| `python.crossing.1920x1280` | 0.98 ms |
| `python.crossing.full` | 5.80 ms |
| `recorder.average` | 285 MB/s |
| `recorder.sustained` | 289 MB/s |
| `rust.cpu.1920x1280` | 0.22 ms |
| `rust.cpu.call` | 0.0008 ms |
| `rust.cpu.full` | 13.3 ms |
| `rust.gpu.call` | 0.0539 ms |
| `stitch.tiles` | 0.34 tiles/s |
| `volume.brick.512` | 250 ms |
| `volume.brick.512.server` | 70.9 ms |
| `zoom.cold.median` | 1.10 ms |
| `zoom.kept.median` | 0.0870 ms |

## The examples

- `cargo run --release -p tetera-sim --features cuda --example virtual-camera`
- `cargo run --release -p tetera-sim --features cuda --example virtual-camera -- --cpu`
- `cargo run --release -p tetera-imaging --features cuda --example isp`
- `cargo run --release -p tetera-imaging --features cuda --example demosaic`
- `cargo run --release -p tetera-api --features cuda --example preview-stream`
- `cargo run --release -p tetera-acquire --features cuda --example recorder`
- `cargo run --release -p tetera-api --features cuda --example autofocus -- --perf`
- `cargo run --release -p tetera-api --features cuda --example ext-nodes -- --perf`
- `cargo run --release -p tetera-api --features cuda --example mixed-recipe`
- `cargo run --release -p tetera-api --features cuda --example stitch`
- `cargo run --release -p tetera-api --features cuda --example deep-zoom`
- `cargo run --release -p tetera-api --features cuda --example depth -- --gpu`
- `cargo run --release -p tetera-api --features cuda --example nuclei`
- `cargo run --release -p tetera-api --features cuda --example volume-routes`
