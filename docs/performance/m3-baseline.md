# Milestone 3's performance baseline

Plan §6.15's budgets, measured by `cargo xtask perf` (P3.10): each budget example in release, with CUDA. Written by the task; run it again to measure again.

| Measured on | |
|---|---|
| Commit | 8362cd6 |
| Day | 2026-12-09 |
| CPU | 12th Gen Intel(R) Core(TM) i9-12900, 24 CPUs in WSL |
| Memory | 31.2 GiB |
| GPU | NVIDIA RTX A2000 12GB, driver 621.40, 12282 MiB |
| Kernel | 6.18.58.1-microsoft-standard-WSL2 |

## The budgets

| What | Budget | Measured | |
|---|---|---|---|
| Virtual camera, full frame, GPU, still | ≤ 40.0 ms | 26.9 ms | met |
| Virtual camera, full frame, GPU, jogging at 1 mm/s at 20× | ≤ 40.0 ms | 191 ms | missed: at 1 mm/s at 20× each frame makes the tiles newly in view, about 150 (P1.12c), which took 74 ms on the RTX 3070 Ti and take longer on the RTX A2000, which then drops frames; at 100 µm/s a frame is within it, and at 250 µm/s the camera keeps its rate. Making tiles ahead of the jog is M5's |
| Virtual camera, CPU fallback, its 912 × 608 sensor | ≤ 400 ms | 81.8 ms | met |
| Fused ISP, 20 MP to a 1920 × 1280 preview, GPU | ≤ 10.0 ms | 7.27 ms | met |
| JPEG, 1920 × 1280, quality 80 | ≤ 10.0 ms | 5.06 ms | met |
| Preview, exposure end to its receipt, localhost, 95th percentile | ≤ 100 ms | 73.8 ms | met |
| Live view rate, full resolution, 8 bits: the camera's 14.49 fps | ≥ 14.2 fps | 14.5 fps | met |
| Live view rate, binned 2 × 2, 8 bits | ≥ 30.0 fps | 53.1 fps | met |
| Recorder, sustained to scratch: every frame of the camera's 289 MB/s kept | ≥ 289 MB/s | 289 MB/s | met |
| Autofocus at 10×, simulated, the median of 10 | ≤ 5.00 s | 3.12 s | met |
| A Rust node, its call alone, CPU | ≤ 0.10 ms | 0.0008 ms | met |
| A Rust node beyond its work, a full frame in 8 bits, CPU | ≤ 20.0 ms | 12.3 ms | met |
| A Rust node, its call alone, GPU | ≤ 0.50 ms | 0.0116 ms | met |
| To Python and back, 1920 × 1280 in 8 bits | ≤ 3.00 ms | 0.81 ms | met |
| To Python and back, a full frame in 8 bits | ≤ 20.0 ms | 5.35 ms | met |
| Live view through a Rust and a Python node, 1920 × 1280, binned 2 × 2 | ≥ 20.0 fps | 33.3 fps | met |
| Stitching tiles of 5,472 × 3,648, each read through `raw-to-colour`: a 10 × 10 scan in 5.6 min | ≥ 0.30 tiles/s | 0.33 tiles/s | met |
| A deep-zoom tile the first time, the median | ≤ 10.0 ms | 1.07 ms | met |
| A deep-zoom tile kept, the median | ≤ 1.00 ms | 0.0930 ms | met |
| Depth from focus, 21 full frames, GPU, from reading to keeping | ≤ 15.0 s | 12.5 s | met |
| Depth from focus, 21 full frames, CPU, from reading to keeping | ≤ 30.0 s | 13.9 s | met |
| Nuclei found in a full frame at 20×, a batch through `raw-to-colour` | ≤ 20.0 s | 13.1 s | met |
| A brick of 512³ colour voxels, the round trip | ≤ 1000 ms | 260 ms | met |

## Every measurement

Each `perf:` line the examples printed, the budgets' among them.

| Key | Measured |
|---|---|
| `autofocus.10x.median` | 3.12 s |
| `camera.cpu.jogging` | 162 ms |
| `camera.cpu.mode0.12bit` | 95.6 ms |
| `camera.cpu.mode0.8bit` | 81.8 ms |
| `camera.cpu.mode1.12bit` | 56.1 ms |
| `camera.cpu.mode1.8bit` | 47.7 ms |
| `camera.cpu.mode2.12bit` | 59.1 ms |
| `camera.cpu.mode2.8bit` | 49.3 ms |
| `camera.gpu.jogging` | 191 ms |
| `camera.gpu.mode0.12bit` | 24.0 ms |
| `camera.gpu.mode0.8bit` | 26.9 ms |
| `camera.gpu.mode1.12bit` | 6.04 ms |
| `camera.gpu.mode1.8bit` | 7.98 ms |
| `camera.gpu.mode2.12bit` | 2.80 ms |
| `camera.gpu.mode2.8bit` | 5.97 ms |
| `depth.cpu.all` | 13.9 s |
| `depth.cpu.computing` | 1.73 s |
| `depth.gpu.all` | 12.5 s |
| `depth.gpu.computing` | 0.70 s |
| `isp.binned.fused` | 9.36 ms |
| `isp.full.fused` | 7.27 ms |
| `jpeg.1920x1280.q80` | 5.06 ms |
| `live.cpu.mode0.12bit` | 7.24 fps |
| `live.cpu.mode0.8bit` | 14.5 fps |
| `live.cpu.mode1.12bit` | 22.9 fps |
| `live.cpu.mode1.8bit` | 26.6 fps |
| `live.cpu.mode2.12bit` | 22.2 fps |
| `live.cpu.mode2.8bit` | 24.9 fps |
| `live.gpu.mode0.12bit` | 7.24 fps |
| `live.gpu.mode0.8bit` | 14.5 fps |
| `live.gpu.mode1.12bit` | 26.6 fps |
| `live.gpu.mode1.8bit` | 53.1 fps |
| `live.gpu.mode2.12bit` | 33.9 fps |
| `live.gpu.mode2.8bit` | 67.3 fps |
| `live.mixed` | 33.3 fps |
| `live.plain` | 53.3 fps |
| `nuclei.20x` | 13.1 s |
| `nuclei.50x` | 11.2 s |
| `preview.quick.median` | 64.0 ms |
| `preview.quick.p95` | 73.8 ms |
| `preview.slow.median` | 276 ms |
| `preview.slow.p95` | 287 ms |
| `python.crossing.1920x1280` | 0.81 ms |
| `python.crossing.full` | 5.35 ms |
| `recorder.average` | 285 MB/s |
| `recorder.sustained` | 289 MB/s |
| `rust.cpu.1920x1280` | 0.21 ms |
| `rust.cpu.call` | 0.0008 ms |
| `rust.cpu.full` | 12.3 ms |
| `rust.gpu.call` | 0.0116 ms |
| `stitch.tiles` | 0.33 tiles/s |
| `volume.brick.512` | 260 ms |
| `volume.brick.512.server` | 67.2 ms |
| `zoom.cold.median` | 1.07 ms |
| `zoom.kept.median` | 0.0930 ms |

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
