# Milestone 3: implementation notes

One file per phase, from [M1's template](../../m1/notes/template.md): what was built, how to try it, deviations, tests and mutants, the gate, and the measured size against the estimate. This index carries each phase's status: *Not started*, *In review* when its pull request opens, *Done* when it is merged. The phases are specified in [`phases.md`](../phases.md).

| Phase | Title | Status | Notes |
|---|---|---|---|
| P3.01 | Colour spaces | Done | [P3.01](P3.01-colour-spaces.md) |
| P3.02a | Workflows that read datasets | Done | [P3.02a](P3.02a-workflows-that-read-datasets.md) |
| P3.02a′ | Workflows that read datasets, in Python | Done | [P3.02a′](P3.02a2-workflows-that-read-datasets-in-python.md) |
| P3.02b | Calibrated frames, and the camera's geometry | Done | [P3.02b](P3.02b-calibrated-frames-and-the-cameras-geometry.md) |
| P3.02c | Stitching: each pair's shift | Done | [P3.02c](P3.02c-stitching-each-pairs-shift.md) |
| P3.02c′ | Stitching: the solve | Done | [P3.02c′](P3.02c2-stitching-the-solve.md) |
| P3.02d | Large pictures as artifacts | Done | [P3.02d](P3.02d-large-pictures-as-artifacts.md) |
| P3.02d′ | Large pictures as artifacts, from Python | Done | [P3.02d′](P3.02d2-large-pictures-from-python.md) |
| P3.02e | The stitch workflow | Done | [P3.02e](P3.02e-the-stitch-workflow.md) |
| P3.03a | Deep-zoom tiles | Done | [P3.03a](P3.03a-deep-zoom-tiles.md) |
| P3.03a′ | Deep-zoom caches, and the page | Done | [P3.03a′](P3.03a2-deep-zoom-caches-and-the-page.md) |
| P3.03b | 2D deep zoom | Done | [P3.03b](P3.03b-2d-deep-zoom.md) |
| P3.04a | Frames written behind, and what a dataset records | Done | [P3.04a](P3.04a-frames-written-behind.md) |
| P3.04b | Raster and position scans | Done | [P3.04b](P3.04b-raster-and-position-scans.md) |
| P3.05a | The section's surface, seen | Done | [P3.05a](P3.05a-the-sections-surface-seen.md) |
| P3.05a′ | The ground truth over HTTP | Done | [P3.05a′](P3.05a2-the-ground-truth-over-http.md) |
| P3.05b | Tiled z-stack | Done | [P3.05b](P3.05b-tiled-z-stack.md) |
| P3.06a | Depth from focus | Done | [P3.06a](P3.06a-depth-from-focus.md) |
| P3.06b | Depth from focus on the GPU | Done | [P3.06b](P3.06b-depth-from-focus-on-the-gpu.md) |
| P3.07a | Volumes in levels | Done | [P3.07a](P3.07a-volumes-in-levels.md) |
| P3.07a′ | Volumes over HTTP | Done | [P3.07a′](P3.07a2-volumes-over-http.md) |
| P3.07b | 3D volume | Done | [P3.07b](P3.07b-3d-volume.md) |
| P3.07b′ | The volume's page | Done | [P3.07b′](P3.07b2-the-volumes-page.md) |
| P3.08 | Object recognition | Done | [P3.08](P3.08-object-recognition.md) |
| P3.09a | Histo scan: the overview and the tissue | Done | [P3.09a](P3.09a-the-overview-and-the-tissue.md) |
| P3.09a′ | Histo scan: the focus map | Done | [P3.09a′](P3.09a2-the-focus-map.md) |
| P3.09b | Stitching as a library | Done | [P3.09b](P3.09b-stitching-as-a-library.md) |
| P3.09b′ | The histo scan | Done | [P3.09b′](P3.09b2-the-histo-scan.md) |
| P3.09b″ | The slide's section, and Checkpoint D | Done | [P3.09b″](P3.09b3-the-sections-pieces.md) |
| P3.10 | Milestone 3 close | Done, Checkpoint D and the owner's demo to come | [P3.10](P3.10-milestone-3-close.md) |

Between phases:

- [defocus blurs the light](defocus-blurs-the-light.md), found in P3.05a: the simulator blurs each depth group's light, not its stains, so a frame keeps its light at any focus and autofocus in a workflow's camera mode finds the focus.
