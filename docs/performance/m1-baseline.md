# Milestone 1's performance baseline

Plan §6.15's budgets, measured by `cargo xtask perf` (P1.21): each budget example in release, with CUDA. Written by the task; run it again to measure again.

| Measured on | |
|---|---|
| Commit | d0eda06 |
| Day | 2026-11-30 |
| CPU | 12th Gen Intel(R) Core(TM) i9-12900, 24 CPUs in WSL |
| Memory | 31.2 GiB |
| GPU | NVIDIA RTX A2000 12GB, driver 621.40, 12282 MiB |
| Kernel | 6.18.58.1-microsoft-standard-WSL2 |

## The budgets

| What | Budget | Measured | |
|---|---|---|---|
| Virtual camera, full frame, GPU, still | ≤ 40.0 ms | 41.0 ms | missed: the RTX A2000 is slower than the RTX 3070 Ti, where P1.12c measured 40 ms or less; the camera still keeps its 14.49 fps, none dropped, as a frame has 69 ms. M5 tunes the budget, or the renderer |
| Virtual camera, full frame, GPU, jogging at 1 mm/s at 20× | ≤ 40.0 ms | 123 ms | missed: at 1 mm/s at 20× each frame makes the tiles newly in view, about 150 (P1.12c), which took 74 ms on the RTX 3070 Ti and take longer on the RTX A2000, which then drops frames; at 100 µm/s a frame is within it, and at 250 µm/s the camera keeps its rate. Making tiles ahead of the jog is M5's |
| Virtual camera, CPU fallback, its 912 × 608 sensor | ≤ 400 ms | 214 ms | met |
| Fused ISP, 20 MP to a 1920 × 1280 preview, GPU | ≤ 10.0 ms | 7.97 ms | met |
| JPEG, 1920 × 1280, quality 80 | ≤ 10.0 ms | 4.98 ms | met |
| Preview, exposure end to its receipt, localhost, 95th percentile | ≤ 100 ms | 71.3 ms | met |
| Live view rate, full resolution, 8 bits: the camera's 14.49 fps | ≥ 14.2 fps | 14.5 fps | met |
| Live view rate, binned 2 × 2, 8 bits | ≥ 30.0 fps | 53.1 fps | met |
| Recorder, sustained to scratch: every frame of the camera's 289 MB/s kept | ≥ 289 MB/s | 289 MB/s | met |
| Autofocus at 10×, simulated, the median of 10 | ≤ 5.00 s | 3.08 s | met |

## Every measurement

Each `perf:` line the examples printed, the budgets' among them.

| Key | Measured |
|---|---|
| `autofocus.10x.median` | 3.08 s |
| `camera.cpu.jogging` | 123 ms |
| `camera.cpu.mode0.12bit` | 190 ms |
| `camera.cpu.mode0.8bit` | 214 ms |
| `camera.cpu.mode1.12bit` | 76.4 ms |
| `camera.cpu.mode1.8bit` | 68.0 ms |
| `camera.cpu.mode2.12bit` | 78.3 ms |
| `camera.cpu.mode2.8bit` | 61.4 ms |
| `camera.gpu.jogging` | 123 ms |
| `camera.gpu.mode0.12bit` | 41.6 ms |
| `camera.gpu.mode0.8bit` | 41.0 ms |
| `camera.gpu.mode1.12bit` | 9.19 ms |
| `camera.gpu.mode1.8bit` | 9.27 ms |
| `camera.gpu.mode2.12bit` | 4.34 ms |
| `camera.gpu.mode2.8bit` | 6.35 ms |
| `isp.binned.fused` | 12.8 ms |
| `isp.full.fused` | 7.97 ms |
| `jpeg.1920x1280.q80` | 4.98 ms |
| `live.cpu.mode0.12bit` | 6.03 fps |
| `live.cpu.mode0.8bit` | 5.43 fps |
| `live.cpu.mode1.12bit` | 17.0 fps |
| `live.cpu.mode1.8bit` | 17.5 fps |
| `live.cpu.mode2.12bit` | 16.4 fps |
| `live.cpu.mode2.8bit` | 17.2 fps |
| `live.gpu.mode0.12bit` | 7.24 fps |
| `live.gpu.mode0.8bit` | 14.5 fps |
| `live.gpu.mode1.12bit` | 26.6 fps |
| `live.gpu.mode1.8bit` | 53.1 fps |
| `live.gpu.mode2.12bit` | 33.9 fps |
| `live.gpu.mode2.8bit` | 67.3 fps |
| `preview.quick.median` | 62.7 ms |
| `preview.quick.p95` | 71.3 ms |
| `preview.slow.median` | 273 ms |
| `preview.slow.p95` | 286 ms |
| `recorder.average` | 286 MB/s |
| `recorder.sustained` | 289 MB/s |

## The examples

- `cargo run --release -p tetera-sim --features cuda --example virtual-camera`
- `cargo run --release -p tetera-sim --features cuda --example virtual-camera -- --cpu`
- `cargo run --release -p tetera-imaging --features cuda --example isp`
- `cargo run --release -p tetera-imaging --features cuda --example demosaic`
- `cargo run --release -p tetera-api --features cuda --example preview-stream`
- `cargo run --release -p tetera-acquire --features cuda --example recorder`
- `cargo run --release -p tetera-api --features cuda --example autofocus -- --perf`
