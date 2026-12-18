# Architecture decision records

One record per significant decision, numbered across the project, from the [template](template.md). A phase's ADRs are marked *Accepted* in its pull request: approving the pull request accepts them. A later ADR that changes one marks it *Superseded*.

The [plan's §10](../implementation-plan.md#10-planned-adrs) lists the ADRs still to come, and the phase that writes each.

| ADR | Title | Status | Phase |
|---|---|---|---|
| [0001](0001-recording-decisions-and-the-delivery-process.md) | Recording decisions, and the delivery process | Accepted | P1.01 |
| [0002](0002-clean-room-and-dependency-licences.md) | Clean room and dependency licences | Accepted | P1.01 |
| [0003](0003-the-runtime-platform-ubuntu-24-04-in-wsl2.md) | The runtime platform: Ubuntu 24.04 in WSL2 | Accepted; parts 1 and 5 superseded by 0048 | P1.01 |
| [0004](0004-teta-wot-v0-2-0-extended-upstream-first.md) | teta-wot v0.2.0, extended upstream first | Accepted | P1.01 |
| [0005](0005-layered-crates-and-the-local-gates.md) | Layered crates, and the local gates | Accepted | P1.01; amended after P4.05b″, the simulator optimised in debug builds |
| [0006](0006-units-coordinates-and-the-clock.md) | Units, coordinates and the clock | Accepted | P1.02 |
| [0007](0007-logging.md) | Logging | Accepted | P1.02 |
| [0008](0008-the-frame-model-the-buffer-pool-and-the-frame-bus.md) | The frame model, the buffer pool and the frame bus | Accepted | P1.03 |
| [0009](0009-compute-backends-the-cpu-reference-and-cuda.md) | Compute backends: the CPU reference and CUDA, and what WSL2 offers | Accepted | P1.04a |
| [0010](0010-building-and-loading-cuda-kernels-under-wsl2.md) | Building and loading CUDA kernels under WSL2 | Accepted | P1.04b |
| [0011](0011-fused-kernels.md) | Fused kernels | Accepted | P1.06b |
| [0012](0012-the-pipeline-model.md) | The pipeline model | Accepted | P1.08a |
| [0013](0013-the-hardware-abstraction-layer.md) | The hardware abstraction layer | Accepted | P1.09a; amended in P5.01a |
| [0014](0014-the-simulated-clock.md) | The simulated clock | Accepted | P1.10a |
| [0015](0015-simulated-samples-on-the-gpu.md) | Simulated samples on the GPU | Accepted | P1.11a; amended in P3.05a and P3.05a′ |
| [0016](0016-the-virtual-cameras-model.md) | The virtual camera's model | Accepted | P1.12a; amended after P3.05a, defocus blurs the light |
| [0017](0017-control-plane-and-media-plane.md) | Control plane and media plane | Accepted | P1.13a |
| [0018](0018-the-service-in-wsl2-systemd-start-up-networking-and-devices.md) | The service in WSL2: systemd, start-up, networking and devices | Accepted | P1.13a |
| [0019](0019-the-preview-protocol.md) | The preview protocol | Accepted | P1.14b; amended in P4.05b |
| [0020](0020-the-job-service.md) | The job service | Accepted | P1.15a |
| [0021](0021-datasets-on-disk.md) | Datasets on disk | Accepted | P1.15b; amended in P4.08a |
| [0022](0022-scan-planning-and-the-scan-engine.md) | Scan planning and the scan engine | Accepted | P1.17a |
| [0023](0023-the-calibration-model.md) | The calibration model | Accepted | P1.18a |
| [0024](0024-power-actions-under-wsl2.md) | Power actions under WSL2 | Accepted | P1.20c |
| [0025](0025-extension-packages.md) | Extension packages | Accepted | P2.01a |
| [0026](0026-the-rust-extension-abi.md) | The Rust extension ABI | Accepted | P2.02a |
| [0027](0027-gpu-access-for-extensions.md) | GPU access for extensions | Accepted | P2.03b; amended in P2.03c and P3.06b |
| [0028](0028-the-python-extension-runtime.md) | The Python extension runtime | Accepted | P2.04a |
| [0029](0029-workflow-extensions.md) | Workflow extensions | Accepted | P2.06a; amended in P3.02a, P3.02a′, P3.02b, P3.04a, P3.05b and P3.09a |
| [0030](0030-artifacts-and-ui-panels-from-extensions.md) | Artifacts and UI panels from extensions | Accepted | P2.07a |
| [0031](0031-stitching.md) | Stitching | Accepted | P3.02c; amended in P3.02c′, P3.02e and P3.09b |
| [0032](0032-deep-zoom-serving.md) | Deep-zoom serving | Accepted | P3.03a; amended in P3.03a′ and P3.03b |
| [0033](0033-volumes-on-the-media-plane.md) | Volumes on the media plane | Accepted | P3.07a; amended in P3.07a′ |
| [0034](0034-code-that-extensions-share.md) | Code that extensions share | Accepted | P3.09b |
| [0035](0035-the-web-app.md) | The web app: its layers, state, routing and checks | Accepted | P4.01a; amended in P4.01a′ |
| [0036](0036-serving-the-app-and-testing-it-end-to-end.md) | Serving the app, and testing it end to end | Accepted | P4.01b; amended in P4.12a, the checkpoints' workflows; P4.12a′, Firefox and axe everywhere; and P4.12b, baselines and the app's budgets |
| [0037](0037-design-tokens-and-themes.md) | Design tokens and themes | Accepted | P4.02a, amended in P4.02a′ |
| [0038](0038-components-on-reka-ui.md) | Components on reka-ui | Accepted | P4.02b, amended in P4.02b′, P4.02c, P4.02c′ and P4.07c |
| [0039](0039-the-typed-client-and-live-properties.md) | The typed client and live properties | Accepted | P4.03a, amended in P4.03a′, P4.03b and P4.03b′ |
| [0040](0040-the-preview-client.md) | The preview client | Accepted | P4.05a; amended in P4.05a′, P4.05b, P4.05b′ and P4.05b″ |
| [0041](0041-controlling-the-instrument-from-the-app.md) | Controlling the instrument from the app | Accepted | P4.06a, amended in P4.06a′, P4.06b, P4.06b′, P4.06c, P4.06c′, P4.06c″ and P4.07b″ |
| [0042](0042-the-viewers.md) | The viewers | Accepted | P4.08b, amended in P4.08b′, P4.08b″, P4.10c, P4.10c′, P4.10c″ and P4.10c‴ |
| [0043](0043-uploads-and-import.md) | Uploads and import | Accepted | P4.08c |
| [0044](0044-the-workspace-and-reports.md) | The workspace and reports | Accepted | P4.10a, amended in P4.10d, P4.10d′, P4.10d″, P4.10d‴ and P4.10d⁗ |
| [0045](0045-devices-in-wsl2.md) | Devices in WSL2 | Accepted | P5.01c |
| [0046](0046-the-tucsen-driver.md) | The Tucsen driver | Accepted | P5.03a |
| [0048](0048-windows-as-a-second-platform.md) | Windows as a second platform | Accepted | The W-phases' specs |
