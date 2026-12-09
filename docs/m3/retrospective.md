# Milestone 3: the retrospective

Milestone 3, Tetera's own extensions, from 2026-12-04 to 2026-12-09. This is what was built, how the estimates went, and what comes next.

**Checkpoint D and the owner's demo** are still to come. Their steps are in the manual tests: [Checkpoint D](manual-tests.md#checkpoint-d-a-histo-scan-zoomed-from-the-whole-slide-to-its-nuclei) and [Milestone 3's demo](manual-tests.md#milestone-3s-demo).

## What was built

Tetera now does a histology microscope's work, from a slide to a picture of its tissue to zoom into, as extensions of its own, which use only what any extension can.

| Extension | What it does |
|---|---|
| `ext-histo` | A slide's tissue found on an overview, a focus map over it, and only the tiles over the tissue scanned and stitched, a region at a time |
| `ext-stitch` | A scan's tiles placed by how their overlaps match, blended, and written as one large pyramid |
| `ext-deepzoom` | Any frame made into a pyramid; the service serves any pyramid in Deep Zoom's format, a tile at a time |
| `ext-zstack` | A z-stack at every tile of a grid, each about its own focus |
| `ext-depth` | Depth from focus: where each pixel is sharpest, and one picture sharp everywhere, on the CPU or the GPU |
| `ext-volume` | A z-stack made into a volume, served as slices and bricks |
| `ext-py-nuclei` | The nuclei and cells of an H&E picture, found and measured, in Python with scikit-image |
| `ext-scans` | A rectangle in rows, and a list of named places |
| `ext-colour` | Pictures to CIELAB, and colour differences, on the CPU and the GPU |

The host grew with them: workflows read datasets, calibrated through a recipe; artifacts may be pictures larger than memory; scans write their frames behind; and the simulator has a section with a surface, in pieces, and its ground truth over HTTP, which every example checks against.

| | Milestone 2 | Now |
|---|---|---|
| Phases | 29 | 30 more |
| Crates | 17 | 17 |
| Extensions of Tetera's own | — | 9, and a library, `stitching` |
| Tests in Rust | 1,381 | 1,679 |
| Tests in Python | 88 | 130 |
| Examples | 49 | 64 |
| Decision records (ADRs) | 30 | 34 |

Tests are counted as their `#[test]` attributes, and Python's as their `def test_`, in the whole repository at each milestone's last merge.

## Estimates against measurements

Each phase's second estimate, made before its code, against the lines that it added. These are the 29 phases before this one.

| | Estimated | Measured | Ratio |
|---|---|---|---|
| Code | 11,610 | 15,564 | ×1.34 |
| Tests | 11,300 | 17,603 | ×1.56 |
| Examples | 5,710 | 8,171 | ×1.43 |
| Docs-as-code | 1,130 | 1,123 | ×0.99 |
| Glue | 940 | 975 | ×1.04 |
| **Total** | **30,690** | **43,436** | **×1.42** |

- **Worse than Milestones 1 and 2,** at ×1.35 and ×1.30. The ×1.3 that estimates are read at was short.
- **3 phases came in under their estimate,** 9 up to ×1.3, 11 up to ×1.6, and 6 past that.
- **6 phases measured over 2,000 lines,** though each was estimated under it; P3.09a, the most, at 3,187. Two reasons explain most:
  - **tests,** at ×1.56, and **examples,** at ×1.43. Each example checks what it made against the simulator's truth: a tile's place, a pixel's depth, a nucleus. Those checks were each a small program, and weren't in the estimates;
  - **the simulator wasn't ready** for what the phases asked of it, and was mended within them: a section's surface (P3.05a), defocus that blurs the light and not the stains (a fix of its own, #102), and a section with an edge (P3.09b″).
- **11 phases came from splits,** made before their code: the plan's 10 phases became 30.

### Phase by phase

| Phase | Title | Estimated | Measured | Ratio | Code | Tests |
|---|---|---|---|---|---|---|
| P3.01 | Colour spaces | 1,230 | 1,838 | ×1.49 | 814 | 581 |
| P3.02a | Workflows that read datasets | 1,400 | 1,679 | ×1.20 | 484 | 737 |
| P3.02a′ | Workflows that read datasets, in Python | 490 | 574 | ×1.17 | 104 | 276 |
| P3.02b | Calibrated frames, and the camera's geometry | 1,360 | 1,951 | ×1.43 | 756 | 709 |
| P3.02c | Stitching: each pair's shift | 1,090 | 1,418 | ×1.30 | 768 | 449 |
| P3.02c′ | Stitching: the solve | 790 | 790 | ×1.00 | 274 | 298 |
| P3.02d | Large pictures as artifacts | 1,220 | 1,823 | ×1.49 | 751 | 693 |
| P3.02d′ | Large pictures as artifacts, from Python | 640 | 723 | ×1.13 | 282 | 272 |
| P3.02e | The stitch workflow | 1,510 | 2,469 | ×1.64 | 925 | 1,044 |
| P3.03a | Deep-zoom tiles | 1,255 | 2,161 | ×1.72 | 716 | 914 |
| P3.03a′ | Deep-zoom caches, and the page | 730 | 985 | ×1.35 | 366 | 264 |
| P3.03b | 2D deep zoom | 1,050 | 1,574 | ×1.50 | 508 | 833 |
| P3.04a | Frames written behind, and what a dataset records | 870 | 1,018 | ×1.17 | 427 | 485 |
| P3.04b | Raster and position scans | 1,205 | 2,115 | ×1.76 | 563 | 862 |
| P3.05a | The section's surface, seen | 1,290 | 1,794 | ×1.39 | 650 | 769 |
| P3.05a′ | The ground truth over HTTP | 460 | 690 | ×1.50 | 194 | 377 |
| P3.05b | Tiled z-stack | 1,345 | 2,054 | ×1.53 | 679 | 962 |
| P3.06a | Depth from focus | 1,380 | 2,474 | ×1.79 | 745 | 1,079 |
| P3.06b | Depth from focus on the GPU | 1,395 | 1,588 | ×1.14 | 876 | 450 |
| P3.07a | Volumes in levels | 940 | 1,583 | ×1.68 | 644 | 703 |
| P3.07a′ | Volumes over HTTP | 1,415 | 1,434 | ×1.01 | 585 | 463 |
| P3.07b | 3D volume | 1,405 | 1,654 | ×1.18 | 492 | 584 |
| P3.07b′ | The volume's page | 305 | 292 | ×0.96 | 0 | 0 |
| P3.08 | Object recognition | 1,370 | 1,419 | ×1.04 | 310 | 476 |
| P3.09a | Histo scan: the overview and the tissue | 1,340 | 3,187 | ×2.38 | 1,208 | 1,559 |
| P3.09a′ | Histo scan: the focus map | 960 | 1,454 | ×1.51 | 604 | 672 |
| P3.09b | Stitching as a library | 140 | 121 | ×0.86 | 66 | 0 |
| P3.09b′ | The histo scan | 1,495 | 1,985 | ×1.33 | 571 | 768 |
| P3.09b″ | The slide's section, and Checkpoint D | 610 | 589 | ×0.97 | 202 | 324 |

## What worked

- **The simulator's truth over HTTP** (P3.05a′). Every example checks what it made against what the simulator knows: each stitched tile within a pixel of its true place, each depth within half a step of the section's middle, each nucleus found against the truth's. A mistake shows as a number, not as a picture that looks wrong.
- **A twin on the CPU for each GPU kernel.** Depth from focus on the GPU gives the CPU's maps to the bit; the section's pieces, within a bound. A test compares them, and was broken on purpose to see it notice.
- **Extensions that use only what any extension can.** Where one needed more, the host grew for every extension: datasets to read, large pictures as artifacts, the GPU lent to a workflow. When two extensions needed the same code, it became a library both link (ADR-0034).
- **Splits made before the code,** recorded as they were made. The plan's 10 phases became 30, each small enough to review.

## What didn't

- **Estimates,** at ×1.42; see above.
- **The GPU's depth from focus is 2.2 times as fast as the CPU's,** short of the 5 its spec asked for. Reading the planes through `raw-to-colour`, and copying them through the host, take most of its time (P3.06b).
- **Three advisories against `serde_json`** are ignored until 2026-12-21, with the owner's word, when the version that fixes them, 1.0.157, is two weeks old: none touches what Tetera does with it ([#106](https://github.com/lucaswewa/Tetera/pull/106), [#114](https://github.com/lucaswewa/Tetera/pull/114)).
- **The disk filled again:** C: was down to 38 GB before a G2, on 2026-12-08. Old builds were removed.
- **The soak's memory verdict** failed two runs of the same code, an hour's and two hours', where a third had passed. Nothing leaked: glibc keeps the stitch's freed buffers in its heaps, and the server's memory rose some 250 MiB to a level it then held, at a time that varied from run to run. The soak now starts its server with glibc's mmap threshold fixed, and its memory follows what it holds; the node that leaks on purpose still fails it. Whether the server should do so as it really runs is offered to the owner.
- **Tests that fail by chance** stopped gates again and again, most under the stress runs' load: a free port taken by another process, two latency tests, a clock test, the spiral's cancel, the jobs' cancel over HTTP. P3.10 mended two of its own, and M2's wrapper test, which ran a copy of a program while it was still open; the rest are offered to the owner as tasks.
- **Mutants through another package's tests** timed out, as cargo-mutants' own limit is too short for them; `--timeout 300` is now given.
- **Checkpoint D's page has two faults a person would see:** the regions' mosaics are darker than the slide beneath them, their glass grey against its white, and black margins run along their edges where no tile reached. Each example had checked its numbers, not its look: P3.10 found them by looking at the page in a headless Chromium, which P3.09b″'s notes had wrongly said wasn't at hand. A task to mend them is offered to the owner.

## What was measured

**Speed** ([the baseline](../performance/m3-baseline.md)):

| What | Goal | Measured |
|---|---|---|
| Stitching tiles of 5,472 × 3,648 | ≥ 0.30 a second: a 10 × 10 scan in 5.6 min, lowered from 0.33 when G3 missed it at 0.32 | 0.33 a second |
| A deep-zoom tile, the median | ≤ 10 ms the first time, ≤ 1 ms kept | 1.07 ms, 0.093 ms |
| Depth from focus on 21 full frames, from reading to keeping | ≤ 15 s on the GPU, ≤ 30 s on the CPU | 12.5 s, 13.9 s |
| Nuclei in a full frame at 20×, in a batch | ≤ 20 s | 13.1 s; 19.4 s once, in G3 |
| A brick of 512³ colour voxels | ≤ 1 s | 260 ms |

Milestones 1's and 2's goals still hold: fifteen are met, and one is missed and explained, the simulated camera while the stage moves. Milestone 1's preview missed its goal once, in G3, by 1.45 s in every frame, and nothing was late: its example timed receipts on the wall clock, which WSL2 steps forward by about 2 s every half a minute on this PC, and a step fell inside its run. It now times them on a monotonic clock. That clock itself runs about 6 % slow here, so the times measured in WSL2 are about 6 % short of Windows'; ADR-0019 leaves a clock source that keeps time to M5 and the owner.

**A long run:** in an hour, 133 cycles of a capture, a batch, a scan, an extension's workflow, and a raster scan of 2 × 2 tiles stitched ran, and none failed. 15,456 pictures came through a Rust and a Python node. The Python worker was killed 29 times, and served again each time. Nothing grew, once the soak's server handed freed blocks back: with glibc's defaults, its memory rose some 250 MiB to a level it then held, and two of three runs failed on it. [P3.10's notes](notes/P3.10-milestone-3-close.md#gate) have the hours' runs.

## What later milestones inherit

- **Before Checkpoint D, or with M4's viewer:** a histo scan's mosaics as white as its slide, and nothing black where no tile reached.
- **For M4, the app:**
  - the viewers: a slide's layers, a volume in 3D with VTK.js (Q71), and slices asked for only as far as the screen shows;
  - picking places in the live view, for a list of places to scan;
  - a limit on bricks served at once;
  - the GPU's frames lent to a workflow, as a node's are, which would save depth from focus a third of its time: a change to the extension API.
- **For M5, real hardware:**
  - real slides, with their own surface and dust: the focus map's points, and the tissue's thresholds, were chosen on the simulator;
  - the renderer at 50×, where the section's surface costs the live view frames;
  - the Tucsen's modes, which may crop as well as bin.
- **On 2026-12-21:** `serde_json` to 1.0.157, and the three advisories no longer ignored.
