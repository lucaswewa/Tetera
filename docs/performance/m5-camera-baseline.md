# The real camera's performance baseline

Plan §6.15's budgets on the MIChrome 20, beside the virtual stage, over this PC's USB link, measured by `TETERA_TUCSEN=1 cargo xtask perf --camera` (P5.06a): its example in release, with CUDA, and the page's latency in modes 0 and 1 against the release server on `configs/instrument.toml`, in Chromium. Written by the task; run it again to measure again.

| Measured on | |
|---|---|
| Commit | 91d8fc2 |
| Day | 2026-12-20 |
| CPU | 12th Gen Intel(R) Core(TM) i9-12900, 24 CPUs in WSL |
| Memory | 31.2 GiB |
| GPU | NVIDIA RTX A2000 12GB, driver 621.40, 12282 MiB |
| Kernel | 6.18.58.1-microsoft-standard-WSL2 |

## The budgets

| What | Budget | Measured | |
|---|---|---|---|
| The MIChrome 20's recorder: every frame of mode 0 at 8 bits kept, for 10 minutes | ≥ 100 % | 100 % | met |
| The MIChrome 20's recorder, sustained to scratch: mode 0's 289 MB/s, every frame kept | ≥ 289 MB/s | 143 MB/s | missed: this link carries about 140 MB/s of mode 0's data, not the camera's 289, the SDK lengthening each row for it (P5.03a″; the owner accepted the slow link): the recorder's rate is the link's, and the full rate waits for a link that carries it |
| The MIChrome 20's preview, mode 0: exposure end to a client's receipt, the 95th percentile | ≤ 100 ms | 200 ms | missed: a frame of mode 0 arrives a readout after its exposure ends, 141 ms on this link, which carries about 140 MB/s (P5.03a″), more than the budget alone; from its arrival the preview takes about 60 ms at the 95th percentile, `after_readout`, about 32 of them the ISP, the GPU's clock held low between the camera's frames by Windows' power settings, the owner's (P5.06b, Q106) |
| The MIChrome 20's preview, mode 1: exposure end to a client's receipt, the 95th percentile | ≤ 100 ms | 56.0 ms | met |
| The MIChrome 20's preview, mode 0: the share of the camera's frames a client that keeps up gets | ≥ 98.0 % | 100 % | met |
| The MIChrome 20's preview, mode 1: the share of the camera's frames a client that keeps up gets | ≥ 98.0 % | 100 % | met |
| The app on the MIChrome 20, mode 0: exposure end to the page's paint, the 95th percentile | ≤ 100 ms | 205 ms | missed: a frame of mode 0 arrives a readout after its exposure ends, 141 ms on this link, which carries about 140 MB/s (P5.03a″), more than the budget alone; from its arrival the preview takes about 60 ms at the 95th percentile, `after_readout`, about 32 of them the ISP, the GPU's clock held low between the camera's frames by Windows' power settings, the owner's (P5.06b, Q106) |
| The app on the MIChrome 20, mode 1: exposure end to the page's paint, the 95th percentile | ≤ 100 ms | 74.5 ms | met |
| The app on the MIChrome 20, mode 0: the share of the camera's frames the page paints | ≥ 95.0 % | 100 % | met |
| The app on the MIChrome 20, mode 1: the share of the camera's frames the page paints | ≥ 95.0 % | 99.5 % | met |

## Every measurement

Each `perf:` line the examples printed, the budgets' among them.

| Key | Measured |
|---|---|
| `camera.tucsen.paint.mode0.p95` | 205 ms |
| `camera.tucsen.paint.mode0.share` | 100 % |
| `camera.tucsen.paint.mode1.p95` | 74.5 ms |
| `camera.tucsen.paint.mode1.share` | 99.5 % |
| `camera.tucsen.preview.mode0.after_readout.p95` | 59.2 ms |
| `camera.tucsen.preview.mode0.median` | 193 ms |
| `camera.tucsen.preview.mode0.p95` | 200 ms |
| `camera.tucsen.preview.mode0.share` | 100 % |
| `camera.tucsen.preview.mode0.stage.convert` | 10.2 ms |
| `camera.tucsen.preview.mode0.stage.isp` | 31.8 ms |
| `camera.tucsen.preview.mode0.stage.jpeg` | 1.47 ms |
| `camera.tucsen.preview.mode0.stage.total` | 43.5 ms |
| `camera.tucsen.preview.mode1.after_readout.p95` | 20.7 ms |
| `camera.tucsen.preview.mode1.median` | 53.0 ms |
| `camera.tucsen.preview.mode1.p95` | 56.0 ms |
| `camera.tucsen.preview.mode1.share` | 100 % |
| `camera.tucsen.preview.mode1.stage.convert` | 3.40 ms |
| `camera.tucsen.preview.mode1.stage.isp` | 12.4 ms |
| `camera.tucsen.preview.mode1.stage.jpeg` | 1.47 ms |
| `camera.tucsen.preview.mode1.stage.total` | 17.3 ms |
| `camera.tucsen.preview.pages.share.1` | 101 % |
| `camera.tucsen.preview.pages.share.3` | 100 % |
| `camera.tucsen.preview.pages.share.all` | 100 % |
| `camera.tucsen.rate.mode0.8bit` | 7.20 fps |
| `camera.tucsen.rate.mode1.8bit` | 28.8 fps |
| `camera.tucsen.recorder.dropped.broken` | 0.00 frames |
| `camera.tucsen.recorder.dropped.malformed` | 0.00 frames |
| `camera.tucsen.recorder.dropped.missed` | 0.00 frames |
| `camera.tucsen.recorder.dropped.nobuffer` | 0.00 frames |
| `camera.tucsen.recorder.kept` | 100 % |
| `camera.tucsen.recorder.rate` | 7.18 fps |
| `camera.tucsen.recorder.sustained` | 143 MB/s |
| `camera.tucsen.recorder.written` | 143 MB/s |

## The examples

- `cargo run --release -p tetera-api --features cuda --example camera-budgets`
