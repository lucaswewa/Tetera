# Milestone 2's performance baseline

Plan §6.15's budgets, measured by `cargo xtask perf` (P2.08b): each budget example in release, with CUDA. Written by the task; run it again to measure again.

| Measured on | |
|---|---|
| Commit | 97ebcf8 |
| Day | 2026-12-04 |
| CPU | 12th Gen Intel(R) Core(TM) i9-12900, 24 CPUs in WSL |
| Memory | 31.2 GiB |
| GPU | NVIDIA RTX A2000 12GB, driver 621.40, 12282 MiB |
| Kernel | 6.18.58.1-microsoft-standard-WSL2 |

## The budgets

| What | Budget | Measured | |
|---|---|---|---|
| Virtual camera, full frame, GPU, still | ≤ 40.0 ms | 32.9 ms | met |
| Virtual camera, full frame, GPU, jogging at 1 mm/s at 20× | ≤ 40.0 ms | 78.6 ms | missed: at 1 mm/s at 20× each frame makes the tiles newly in view, about 150 (P1.12c), which took 74 ms on the RTX 3070 Ti and take longer on the RTX A2000, which then drops frames; at 100 µm/s a frame is within it, and at 250 µm/s the camera keeps its rate. Making tiles ahead of the jog is M5's |
| Virtual camera, CPU fallback, its 912 × 608 sensor | ≤ 400 ms | 198 ms | met |
| Fused ISP, 20 MP to a 1920 × 1280 preview, GPU | ≤ 10.0 ms | 7.97 ms | met |
| JPEG, 1920 × 1280, quality 80 | ≤ 10.0 ms | 3.88 ms | met |
| Preview, exposure end to its receipt, localhost, 95th percentile | ≤ 100 ms | 40.7 ms | met |
| Live view rate, full resolution, 8 bits: the camera's 14.49 fps | ≥ 14.2 fps | 14.5 fps | met |
| Live view rate, binned 2 × 2, 8 bits | ≥ 30.0 fps | 53.1 fps | met |
| Recorder, sustained to scratch: every frame of the camera's 289 MB/s kept | ≥ 289 MB/s | 289 MB/s | met |
| Autofocus at 10×, simulated, the median of 10 | ≤ 5.00 s | 2.95 s | met |
| A Rust node, its call alone, CPU | ≤ 0.10 ms | 0.0008 ms | met |
| A Rust node beyond its work, a full frame in 8 bits, CPU | ≤ 20.0 ms | 10.7 ms | met |
| A Rust node, its call alone, GPU | ≤ 0.50 ms | 0.0329 ms | met |
| To Python and back, 1920 × 1280 in 8 bits | ≤ 3.00 ms | 0.79 ms | met |
| To Python and back, a full frame in 8 bits | ≤ 20.0 ms | 4.92 ms | met |
| Live view through a Rust and a Python node, 1920 × 1280, binned 2 × 2 | ≥ 20.0 fps | 38.7 fps | met |

## Every measurement

Each `perf:` line the examples printed, the budgets' among them.

| Key | Measured |
|---|---|
| `autofocus.10x.median` | 2.95 s |
| `camera.cpu.jogging` | 107 ms |
| `camera.cpu.mode0.12bit` | 177 ms |
| `camera.cpu.mode0.8bit` | 198 ms |
| `camera.cpu.mode1.12bit` | 63.4 ms |
| `camera.cpu.mode1.8bit` | 55.1 ms |
| `camera.cpu.mode2.12bit` | 54.7 ms |
| `camera.cpu.mode2.8bit` | 47.4 ms |
| `camera.gpu.jogging` | 78.6 ms |
| `camera.gpu.mode0.12bit` | 25.7 ms |
| `camera.gpu.mode0.8bit` | 32.9 ms |
| `camera.gpu.mode1.12bit` | 5.86 ms |
| `camera.gpu.mode1.8bit` | 8.00 ms |
| `camera.gpu.mode2.12bit` | 3.77 ms |
| `camera.gpu.mode2.8bit` | 5.79 ms |
| `isp.binned.fused` | 12.8 ms |
| `isp.full.fused` | 7.97 ms |
| `jpeg.1920x1280.q80` | 3.88 ms |
| `live.cpu.mode0.12bit` | 7.24 fps |
| `live.cpu.mode0.8bit` | 7.25 fps |
| `live.cpu.mode1.12bit` | 22.8 fps |
| `live.cpu.mode1.8bit` | 22.6 fps |
| `live.cpu.mode2.12bit` | 23.3 fps |
| `live.cpu.mode2.8bit` | 24.3 fps |
| `live.gpu.mode0.12bit` | 7.24 fps |
| `live.gpu.mode0.8bit` | 14.5 fps |
| `live.gpu.mode1.12bit` | 26.6 fps |
| `live.gpu.mode1.8bit` | 53.1 fps |
| `live.gpu.mode2.12bit` | 33.9 fps |
| `live.gpu.mode2.8bit` | 67.3 fps |
| `live.mixed` | 38.7 fps |
| `live.plain` | 53.1 fps |
| `preview.quick.median` | 35.8 ms |
| `preview.quick.p95` | 40.7 ms |
| `preview.slow.median` | 247 ms |
| `preview.slow.p95` | 255 ms |
| `python.crossing.1920x1280` | 0.79 ms |
| `python.crossing.full` | 4.92 ms |
| `recorder.average` | 285 MB/s |
| `recorder.sustained` | 289 MB/s |
| `rust.cpu.1920x1280` | 0.20 ms |
| `rust.cpu.call` | 0.0008 ms |
| `rust.cpu.full` | 10.7 ms |
| `rust.gpu.call` | 0.0329 ms |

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
