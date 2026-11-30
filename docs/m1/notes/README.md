# Milestone 1: implementation notes

One file per phase, from the [template](template.md): what was built, how to try it, deviations, tests and mutants, the gate, and the measured size against the estimate. This index carries each phase's status: *Not started*, *In review* when its pull request opens, *Done* when it is merged.

| Phase | Title | Status | Notes |
|---|---|---|---|
| P1.S0 | WSL2 hardware spike | Deferred (2026-11-26) | — |
| P1.01 | Workspace and gates | Done | [P1.01](P1.01-workspace-and-gates.md) |
| P1.02 | Core types and logging | Done | [P1.02](P1.02-core-types-and-logging.md) |
| P1.03 | The frame model | Done | [P1.03](P1.03-the-frame-model.md) |
| P1.04a | Compute backends | Done | [P1.04a](P1.04a-compute-backends.md) |
| P1.04b | Kernels and the twin harness | Done | [P1.04b](P1.04b-kernels-and-the-twin-harness.md) |
| P1.05a | Bayer and demosaic | Done | [P1.05a](P1.05a-bayer-and-demosaic.md) |
| P1.05b | Binning, resize, display transform and JPEG | Done | [P1.05b](P1.05b-binning-resize-display-transform-and-jpeg.md) |
| P1.06a | Dark, flat and colour | Done | [P1.06a](P1.06a-dark-flat-and-colour.md) |
| P1.06b | The fused kernel | Done | [P1.06b](P1.06b-the-fused-kernel.md) |
| P1.07a | Denoise | Done | [P1.07a](P1.07a-denoise.md) |
| P1.07b | PSFs and Richardson–Lucy | Done | [P1.07b](P1.07b-psfs-and-richardson-lucy.md) |
| P1.07c | Richardson–Lucy on the GPU | Done | [P1.07c](P1.07c-richardson-lucy-on-the-gpu.md) |
| P1.08a | The pipeline model | Done | [P1.08a](P1.08a-the-pipeline-model.md) |
| P1.08b | The raw path's nodes | Done | [P1.08b](P1.08b-the-raw-paths-nodes.md) |
| P1.08c | GPU residency and fusion | Done | [P1.08c](P1.08c-gpu-residency-and-fusion.md) |
| P1.08d | Denoise and deconvolution nodes, and live runs | Done | [P1.08d](P1.08d-denoise-and-deconvolution-nodes-and-live-runs.md) |
| P1.08e | Batch runs and tiling | Done | [P1.08e](P1.08e-batch-runs-and-tiling.md) |
| P1.09a | The camera | Done | [P1.09a](P1.09a-the-camera.md) |
| P1.09b | The stage, the objectives and the light | Done | [P1.09b](P1.09b-the-stage-the-objectives-and-the-light.md) |
| P1.10a | The simulated clock and motion profiles | Done | [P1.10a](P1.10a-the-simulated-clock-and-motion-profiles.md) |
| P1.10b | The virtual stage | Done | [P1.10b](P1.10b-the-virtual-stage.md) |
| P1.11a | The H&E sample, on the CPU | Done | [P1.11a](P1.11a-the-he-sample-on-the-cpu.md) |
| P1.11b | The H&E sample on the GPU, and its tiles | Done | [P1.11b](P1.11b-the-he-sample-on-the-gpu-and-its-tiles.md) |
| P1.12a | Optics and light: the field the sensor sees | Done | [P1.12a](P1.12a-optics-and-light-the-field-the-sensor-sees.md) |
| P1.12b | The sensor and motion | Done | [P1.12b](P1.12b-the-sensor-and-motion.md) |
| P1.12c | The virtual camera | Done | [P1.12c](P1.12c-the-virtual-camera.md) |
| P1.13a | The server, configuration and systemd | Done | [P1.13a](P1.13a-the-server-configuration-and-systemd.md) |
| P1.13b | The device Things | Done | [P1.13b](P1.13b-the-device-things.md) |
| P1.14a | The frame bus and the preview pipeline | Done | [P1.14a](P1.14a-the-frame-bus-and-the-preview-pipeline.md) |
| P1.14b | The preview stream | Done | [P1.14b](P1.14b-the-preview-stream.md) |
| P1.14c | MJPEG and the live-view page | Done | [P1.14c](P1.14c-mjpeg-and-the-live-view-page.md) |
| P1.15a | The job service | Done | [P1.15a](P1.15a-the-job-service.md) |
| P1.15b | The dataset store | Done | [P1.15b](P1.15b-the-dataset-store.md) |
| P1.15c | The recorder and ingest | Done | [P1.15c](P1.15c-the-recorder-and-ingest.md) |
| P1.15d | Capture and its Things | Done | [P1.15d](P1.15d-capture-and-its-things.md) |
| P1.16a | Focus measures and the search | Done | [P1.16a](P1.16a-focus-measures-and-the-search.md) |
| P1.16b | Autofocus on the instrument | Done | [P1.16b](P1.16b-autofocus-on-the-instrument.md) |
| P1.17a | Scan planning and the stop-and-go engine | Done | [P1.17a](P1.17a-scan-planning-and-the-stop-and-go-engine.md) |
| P1.17b | z-stacks and the `scan` Thing | Done | [P1.17b](P1.17b-z-stacks-and-the-scan-thing.md) |
| P1.18a | Calibration targets and the simulator's truths | Done | [P1.18a](P1.18a-calibration-targets-and-the-simulators-truths.md) |
| P1.18b | The calibration routines | Done | [P1.18b](P1.18b-the-calibration-routines.md) |
| P1.18c | Calibration sets, the ISP and the `calibration` Thing | Done | [P1.18c](P1.18c-calibration-sets-the-isp-and-the-calibration-thing.md) |
| P1.19a | Results and their provenance | Done | [P1.19a](P1.19a-results-and-their-provenance.md) |
| P1.19b | The `pipeline` Thing | Done | [P1.19b](P1.19b-the-pipeline-thing.md) |
| P1.19c | Exports | Done | [P1.19c](P1.19c-exports.md) |
| P1.20a | Status | Done | [P1.20a](P1.20a-status.md) |
| P1.20b | Logs and settings | Done | [P1.20b](P1.20b-logs-and-settings.md) |
| P1.20c | Power | Done | [P1.20c](P1.20c-power.md) |
| P1.21 | Milestone 1 close | In review | [P1.21](P1.21-milestone-1-close.md) |
