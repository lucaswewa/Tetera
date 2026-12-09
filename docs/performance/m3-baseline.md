# Milestone 3's performance baseline

Plan §6.15's budgets, measured by `cargo xtask perf` (P3.10): each budget example in release, with CUDA. Written by the task; run it again to measure again.

| Measured on | |
|---|---|
| Commit | 77e291a |
| Day | 2026-12-09 |
| CPU | 12th Gen Intel(R) Core(TM) i9-12900, 24 CPUs in WSL |
| Memory | 31.2 GiB |
| GPU | NVIDIA RTX A2000 12GB, driver 621.40, 12282 MiB |
| Kernel | 6.18.58.1-microsoft-standard-WSL2 |

## The budgets

| What | Budget | Measured | |
|---|---|---|---|
| Virtual camera, full frame, GPU, still | ≤ 40.0 ms | 26.3 ms | met |
| Virtual camera, full frame, GPU, jogging at 1 mm/s at 20× | ≤ 40.0 ms | 199 ms | missed: at 1 mm/s at 20× each frame makes the tiles newly in view, about 150 (P1.12c), which took 74 ms on the RTX 3070 Ti and take longer on the RTX A2000, which then drops frames; at 100 µm/s a frame is within it, and at 250 µm/s the camera keeps its rate. Making tiles ahead of the jog is M5's |
| Virtual camera, CPU fallback, its 912 × 608 sensor | ≤ 400 ms | 171 ms | met |
| Fused ISP, 20 MP to a 1920 × 1280 preview, GPU | ≤ 10.0 ms | 7.97 ms | met |
| JPEG, 1920 × 1280, quality 80 | ≤ 10.0 ms | 3.85 ms | met |
| Preview, exposure end to its receipt, localhost, 95th percentile | ≤ 100 ms | 72.5 ms | met |
| Live view rate, full resolution, 8 bits: the camera's 14.49 fps | ≥ 14.2 fps | 14.5 fps | met |
| Live view rate, binned 2 × 2, 8 bits | ≥ 30.0 fps | 53.1 fps | met |
| Recorder, sustained to scratch: every frame of the camera's 289 MB/s kept | ≥ 289 MB/s | 289 MB/s | met |
| Autofocus at 10×, simulated, the median of 10 | ≤ 5.00 s | 3.12 s | met |
| A Rust node, its call alone, CPU | ≤ 0.10 ms | 0.0009 ms | met |
| A Rust node beyond its work, a full frame in 8 bits, CPU | ≤ 20.0 ms | 13.0 ms | met |
| A Rust node, its call alone, GPU | ≤ 0.50 ms | 0.0138 ms | met |
| To Python and back, 1920 × 1280 in 8 bits | ≤ 3.00 ms | 0.92 ms | met |
| To Python and back, a full frame in 8 bits | ≤ 20.0 ms | 5.34 ms | met |
| Live view through a Rust and a Python node, 1920 × 1280, binned 2 × 2 | ≥ 20.0 fps | 31.6 fps | met |
| Stitching tiles of 5,472 × 3,648, each read through `raw-to-colour`: a 10 × 10 scan in 5 min | ≥ 0.33 tiles/s | 0.35 tiles/s | met |
| A deep-zoom tile the first time, the median | ≤ 10.0 ms | 1.06 ms | met |
| A deep-zoom tile kept, the median | ≤ 1.00 ms | 0.0780 ms | met |
| Depth from focus, 21 full frames, GPU, from reading to keeping | ≤ 15.0 s | 12.4 s | met |
| Depth from focus, 21 full frames, CPU, from reading to keeping | ≤ 30.0 s | 13.0 s | met |
| Nuclei found in a full frame at 20×, a batch through `raw-to-colour` | ≤ 20.0 s | 12.3 s | met |
| A brick of 512³ colour voxels, the round trip | ≤ 1000 ms | 260 ms | met |

## Every measurement

Each `perf:` line the examples printed, the budgets' among them.

| Key | Measured |
|---|---|
| `autofocus.10x.median` | 3.12 s |
| `camera.cpu.jogging` | 149 ms |
| `camera.cpu.mode0.12bit` | 156 ms |
| `camera.cpu.mode0.8bit` | 171 ms |
| `camera.cpu.mode1.12bit` | 67.9 ms |
| `camera.cpu.mode1.8bit` | 55.3 ms |
| `camera.cpu.mode2.12bit` | 58.1 ms |
| `camera.cpu.mode2.8bit` | 52.2 ms |
| `camera.gpu.jogging` | 199 ms |
| `camera.gpu.mode0.12bit` | 23.2 ms |
| `camera.gpu.mode0.8bit` | 26.3 ms |
| `camera.gpu.mode1.12bit` | 6.33 ms |
| `camera.gpu.mode1.8bit` | 8.11 ms |
| `camera.gpu.mode2.12bit` | 3.31 ms |
| `camera.gpu.mode2.8bit` | 6.64 ms |
| `depth.cpu.all` | 13.0 s |
| `depth.cpu.computing` | 1.49 s |
| `depth.gpu.all` | 12.4 s |
| `depth.gpu.computing` | 0.72 s |
| `isp.binned.fused` | 8.20 ms |
| `isp.full.fused` | 7.97 ms |
| `jpeg.1920x1280.q80` | 3.85 ms |
| `live.cpu.mode0.12bit` | 7.24 fps |
| `live.cpu.mode0.8bit` | 7.54 fps |
| `live.cpu.mode1.12bit` | 21.3 fps |
| `live.cpu.mode1.8bit` | 21.4 fps |
| `live.cpu.mode2.12bit` | 23.3 fps |
| `live.cpu.mode2.8bit` | 23.1 fps |
| `live.gpu.mode0.12bit` | 7.24 fps |
| `live.gpu.mode0.8bit` | 14.5 fps |
| `live.gpu.mode1.12bit` | 26.6 fps |
| `live.gpu.mode1.8bit` | 53.1 fps |
| `live.gpu.mode2.12bit` | 33.9 fps |
| `live.gpu.mode2.8bit` | 67.3 fps |
| `live.mixed` | 31.6 fps |
| `live.plain` | 53.3 fps |
| `nuclei.20x` | 12.3 s |
| `nuclei.50x` | 10.8 s |
| `preview.quick.median` | 63.0 ms |
| `preview.quick.p95` | 72.5 ms |
| `preview.slow.median` | 271 ms |
| `preview.slow.p95` | 282 ms |
| `python.crossing.1920x1280` | 0.92 ms |
| `python.crossing.full` | 5.34 ms |
| `recorder.average` | 285 MB/s |
| `recorder.sustained` | 289 MB/s |
| `rust.cpu.1920x1280` | 0.24 ms |
| `rust.cpu.call` | 0.0009 ms |
| `rust.cpu.full` | 13.0 ms |
| `rust.gpu.call` | 0.0138 ms |
| `stitch.tiles` | 0.35 tiles/s |
| `volume.brick.512` | 260 ms |
| `volume.brick.512.server` | 73.5 ms |
| `zoom.cold.median` | 1.06 ms |
| `zoom.kept.median` | 0.0780 ms |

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
