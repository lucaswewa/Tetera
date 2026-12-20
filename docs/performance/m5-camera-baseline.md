# The real camera's performance baseline

Plan §6.15's budgets on the MIChrome 20, beside the virtual stage, over this PC's USB link, measured by `TETERA_TUCSEN=1 cargo xtask perf --camera` (P5.06a): its example in release, with CUDA, and the page's latency in modes 0 and 1 against the release server on `configs/instrument.toml`, in Chromium. Written by the task; run it again to measure again.

| Measured on | |
|---|---|
| Commit | 204a138 |
| Day | 2026-12-20 |
| CPU | 12th Gen Intel(R) Core(TM) i9-12900, 24 CPUs in WSL |
| Memory | 31.2 GiB |
| GPU | NVIDIA RTX A2000 12GB, driver 621.40, 12282 MiB |
| Kernel | 6.18.58.1-microsoft-standard-WSL2 |

## The budgets

| What | Budget | Measured | |
|---|---|---|---|
| The MIChrome 20's recorder: every frame of mode 0 at 8 bits kept, for 10 minutes | ≥ 100 % | 100 % | met |
| The MIChrome 20's recorder, sustained to scratch: mode 0's 289 MB/s, every frame kept | ≥ 289 MB/s | 141 MB/s | missed: this link carries about 140 MB/s of mode 0's data, not the camera's 289, the SDK lengthening each row for it (P5.03a″; the owner accepted the slow link): the recorder's rate is the link's, and the full rate waits for a link that carries it |
| The MIChrome 20's preview, mode 0: exposure end to a client's receipt, the 95th percentile | ≤ 100 ms | 214 ms | missed: a frame of mode 0 arrives a readout after its exposure ends, 141 ms on this link, which carries about 140 MB/s (P5.03a″), more than the budget alone; from its arrival the preview takes about 70 ms at the 95th percentile, `after_readout`, 48 of them the ISP on 20 MP from host memory, the GPU's part, P5.06b's |
| The MIChrome 20's preview, mode 1: exposure end to a client's receipt, the 95th percentile | ≤ 100 ms | 56.6 ms | met |
| The MIChrome 20's preview, mode 0: the share of the camera's frames a client that keeps up gets | ≥ 98.0 % | 100 % | met |
| The MIChrome 20's preview, mode 1: the share of the camera's frames a client that keeps up gets | ≥ 98.0 % | 100 % | met |
| The app on the MIChrome 20, mode 0: exposure end to the page's paint, the 95th percentile | ≤ 100 ms | 217 ms | missed: a frame of mode 0 arrives a readout after its exposure ends, 141 ms on this link, which carries about 140 MB/s (P5.03a″), more than the budget alone; from its arrival the preview takes about 70 ms at the 95th percentile, `after_readout`, 48 of them the ISP on 20 MP from host memory, the GPU's part, P5.06b's |
| The app on the MIChrome 20, mode 1: exposure end to the page's paint, the 95th percentile | ≤ 100 ms | 71.7 ms | met |
| The app on the MIChrome 20, mode 0: the share of the camera's frames the page paints | ≥ 95.0 % | 100 % | met |
| The app on the MIChrome 20, mode 1: the share of the camera's frames the page paints | ≥ 95.0 % | 100 % | met |

## Every measurement

Each `perf:` line the examples printed, the budgets' among them.

| Key | Measured |
|---|---|
| `camera.tucsen.paint.mode0.p95` | 217 ms |
| `camera.tucsen.paint.mode0.share` | 100 % |
| `camera.tucsen.paint.mode1.p95` | 71.7 ms |
| `camera.tucsen.paint.mode1.share` | 100 % |
| `camera.tucsen.preview.mode0.after_readout.p95` | 73.1 ms |
| `camera.tucsen.preview.mode0.median` | 206 ms |
| `camera.tucsen.preview.mode0.p95` | 214 ms |
| `camera.tucsen.preview.mode0.share` | 100 % |
| `camera.tucsen.preview.mode0.stage.convert` | 12.7 ms |
| `camera.tucsen.preview.mode0.stage.isp` | 48.2 ms |
| `camera.tucsen.preview.mode0.stage.jpeg` | 1.54 ms |
| `camera.tucsen.preview.mode0.stage.total` | 62.4 ms |
| `camera.tucsen.preview.mode1.after_readout.p95` | 21.3 ms |
| `camera.tucsen.preview.mode1.median` | 53.6 ms |
| `camera.tucsen.preview.mode1.p95` | 56.6 ms |
| `camera.tucsen.preview.mode1.share` | 100 % |
| `camera.tucsen.preview.mode1.stage.convert` | 1.00 ms |
| `camera.tucsen.preview.mode1.stage.isp` | 15.1 ms |
| `camera.tucsen.preview.mode1.stage.jpeg` | 1.52 ms |
| `camera.tucsen.preview.mode1.stage.total` | 17.7 ms |
| `camera.tucsen.rate.mode0.8bit` | 7.08 fps |
| `camera.tucsen.rate.mode1.8bit` | 28.3 fps |
| `camera.tucsen.recorder.dropped.broken` | 0.00 frames |
| `camera.tucsen.recorder.dropped.malformed` | 0.00 frames |
| `camera.tucsen.recorder.dropped.missed` | 0.00 frames |
| `camera.tucsen.recorder.dropped.nobuffer` | 0.00 frames |
| `camera.tucsen.recorder.kept` | 100 % |
| `camera.tucsen.recorder.rate` | 7.06 fps |
| `camera.tucsen.recorder.sustained` | 141 MB/s |
| `camera.tucsen.recorder.written` | 141 MB/s |

## The examples

- `cargo run --release -p tetera-api --features cuda --example camera-budgets`
