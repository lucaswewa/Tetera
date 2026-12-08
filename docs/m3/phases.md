# Milestone 3 phase specifications

| | |
|---|---|
| Status | **Written under the owner's standing approval** of 2026-12-04, with the owner's answers to Q63–Q66 and the agent's to Q67–Q73 |
| Covers | Every phase of Milestone 3, extension nodes and workflows: P3.01 to P3.10, the plan's ten phases split into 19, and P3.02a′, P3.02c′, P3.02d′, P3.03a′, P3.04b, P3.05a′, P3.07a′, P3.07b′, P3.09a′, P3.09b′ and P3.09b″ from splits before their code: 30 |
| Companion | [The implementation plan](../implementation-plan.md): its [§6.12](../implementation-plan.md#612-extensions) gives the design, its [§9](../implementation-plan.md#milestone-3-extension-nodes-and-workflows) the overview, its [§7](../implementation-plan.md#7-how-phases-work) the delivery rules, its [§8](../implementation-plan.md#8-local-ci-gates) the gates |
| Inputs | M2 as merged (`b8fd2bb`); [M2's retrospective](../m2/retrospective.md), what M3 inherits and how estimates went; OScope's documents on stitching, deep zoom and volumes (its ADRs 0027–0029), read for their ideas under ADR-0002 |

## How to read a spec

As [M2's](../m2/phases.md#how-to-read-a-spec). Each phase has a header table (crates, what it depends on, ADRs, gates, its **first estimate**), then its goal, scope and what is out of it, how to try it, when it is done, its tests and what is broken on purpose, and the questions it assumes an answer to.

**Estimates.**

- A first estimate is in five parts, in hand-written lines: code, tests, examples, docs-as-code and glue. Doc comments and blank lines count. Markdown docs don't. Python counts as Rust does.
- **M2's lessons are in these figures:** tests at about 1.1 times the code, as M2's came to ×1.44 of their estimate; an extension's own lines counted, as a sample's were not at first in M2. Each figure is also given at ×1.3, and **none at ×1.3 is over 2,000.**
- Before a phase's code, its second estimate goes into the plan's change log, in a commit of its own. Over 2,000 at ×1.3, the agent splits it along its seams (the owner's standing approval).

**What every phase does,** as in M2: tests; examples with a README and a `--smoke` mode; notes from [the template](../m1/notes/template.md), in `docs/m3/notes/`; a manual-test entry in `docs/m3/manual-tests.md`; new ADRs, *Accepted*; the phase's status in [the notes' index](notes/README.md); G1 before the pull request, G1c when the change reaches CUDA code, G1p when it reaches Python, and G2 when the lock file or the gate's own code changes, and at Checkpoint D.

## What M3 builds on

M3's extensions use only the public SDKs, as a stranger's would (D12). The surveys of M2's code found what they lack. **Each gap is closed in the phase that first needs it,** by the host and both SDKs:

| What is missing today | Why M3 needs it | Closed in |
|---|---|---|
| A workflow can't read a saved dataset, and a node sees one frame at a time with no stage position | Stitching, depth from focus and volumes work on a whole scan | P3.02a |
| A workflow's recipe can't use dark and flat frames (M2's gap), and a workflow doesn't know the pixel size or the camera's rotation | Tiles must be even and in colour, and placed in the stage's frame | P3.02b |
| An artifact is held whole in memory, at most 2^30 samples a level | A mosaic can be 50,000 × 40,000 pixels; a volume of full frames, 21 planes in colour, is 1.3 GB | P3.02d, P3.07a |
| The simulated stage always lands exactly where it was sent | Stitching needs real errors to correct, and a truth to check against | P3.02e |
| No route serves tiles, slices or bricks | Deep zoom and 3D in a browser | P3.03a, P3.07a′ |
| A workflow writes each frame before its next move (M2's gap) | Long scans | P3.04a |
| The section's tilt is modelled but never drawn, so focus never changes across a slide | Focus tracking, focus maps and depth from focus need something to find | P3.05a, P3.05a′ |
| Autofocus has no options | Tracking needs a short search around a guess | P3.05b |
| The GPU is lent only to nodes | Depth from focus on the GPU is a workflow | P3.06b |
| A workflow can't bin the camera | A fast overview | P3.09a |

**Two rules keep M2's promise** that ABI 1 is frozen:

- **New calls and new kinds of artifact are data,** sent through the C functions ABI 1 already has, as ADR-0029 and ADR-0030 planned. The ABI's layouts don't change.
- **The extension API becomes version 1.1** (P3.02a). An extension that uses a new call asks for `^1.1` in its manifest. A host of version 1.0 refuses it at install and says why, rather than failing half-way through a run.

**Where Tetera's own extensions live (Q67):** `extensions/rust/<name>/` and `extensions/python/<name>/`, beside M2's samples. The Rust ones are members of the workspace, so the gates lint and test them. Their IDs are `org.tetera.<name>`. Their nodes' and workflows' names are short, such as `colour.lab`.

**Their tests:** each extension tests its own maths, and its nodes with `run_in_memory`. Runs on the simulator, over HTTP, are tested in `tetera-api`, as M2's samples were. Most examples live there too, as they need a server.

**Python's GPU** stays out of M3 (Q32).

## Summary

| ID | Phase | Depends on | First estimate | ×1.3 | Gates |
|---|---|---|---|---|---|
| [P3.01](#p301-colour-spaces) | Colour spaces | P2.08b | 1,100 | 1,430 | G1, G1c, G2 |
| [P3.02a](#p302a-workflows-that-read-datasets) | Workflows that read datasets | P3.01 | 1,400 | 1,820 | G1, G1p |
| [P3.02a′](#p302a-workflows-that-read-datasets-in-python) | Workflows that read datasets, in Python | P3.02a | 480 | 620 | G1, G1p |
| [P3.02b](#p302b-calibrated-frames-and-the-cameras-geometry) | Calibrated frames, and the camera's geometry | P3.02a′ | 1,240 | 1,610 | G1, G1p |
| [P3.02c](#p302c-stitching-each-pairs-shift) | Stitching: each pair's shift *(spec-first)* | P3.02b | 1,090 | 1,420 | G1, G2 |
| [P3.02c′](#p302c-stitching-the-solve) | Stitching: the solve *(spec-first)* | P3.02c | 630 | 820 | G1 |
| [P3.02d](#p302d-large-pictures-as-artifacts) | Large pictures as artifacts | P3.02c′ | 1,220 | 1,590 | G1, G1p |
| [P3.02d′](#p302d-large-pictures-as-artifacts-from-python) | Large pictures as artifacts, from Python | P3.02d | 380 | 490 | G1, G1p |
| [P3.02e](#p302e-the-stitch-workflow) | The stitch workflow | P3.02d′ | 1,230 | 1,600 | G1, G1c |
| [P3.03a](#p303a-deep-zoom-tiles) | Deep-zoom tiles | P3.02e | 1,255 | 1,630 | G1 |
| [P3.03a′](#p303a-deep-zoom-caches-and-the-page) | Deep-zoom caches, and the page | P3.03a | 580 | 750 | G1 |
| [P3.03b](#p303b-2d-deep-zoom) | 2D deep zoom | P3.03a′ | 990 | 1,290 | G1, G2 |
| [P3.04a](#p304a-frames-written-behind-and-what-a-dataset-records) | Frames written behind, and what a dataset records | P3.03b | 870 | 1,130 | G1 |
| [P3.04b](#p304b-raster-and-position-scans) | Raster and position scans | P3.04a | 1,205 | 1,570 | G1, G2 |
| [P3.05a](#p305a-the-sections-surface-seen) | The section's surface, seen *(spec-first)* | P3.04b | 1,290 | 1,680 | G1, G1c |
| [P3.05a′](#p305a-the-ground-truth-over-http) | The ground truth over HTTP | P3.05a | 350 | 460 | G1 |
| [P3.05b](#p305b-tiled-z-stack) | Tiled z-stack | P3.05a′ | 1,190 | 1,550 | G1, G1p, G2 |
| [P3.06a](#p306a-depth-from-focus) | Depth from focus *(spec-first)* | P3.05b | 1,210 | 1,570 | G1, G2 |
| [P3.06b](#p306b-depth-from-focus-on-the-gpu) | Depth from focus on the GPU | P3.06a | 1,070 | 1,390 | G1, G1c |
| [P3.07a](#p307a-volumes-in-levels) | Volumes in levels | P3.06b | 940 | 1,220 | G1, G1p |
| [P3.07a′](#p307a-volumes-over-http) | Volumes over HTTP | P3.07a | 785 | 1,020 | G1 |
| [P3.07b](#p307b-3d-volume) | 3D volume | P3.07a′ | 790 | 1,030 | G1, G2 |
| [P3.07b′](#p307b-the-volumes-page) | The volume's page | P3.07b | 110 | 140 | G1 |
| [P3.08](#p308-object-recognition) | Object recognition *(spec-first)* | P3.07b | 1,120 | 1,460 | G1, G1p |
| [P3.09a](#p309a-histo-scan-the-overview-and-the-tissue) | Histo scan: the overview and the tissue *(spec-first)* | P3.08 | 1,340 | 1,740 | G1, G1p, G2 |
| [P3.09a′](#p309a-histo-scan-the-focus-map) | Histo scan: the focus map *(spec-first)* | P3.09a | 580 | 755 | G1 |
| [P3.09b](#p309b-stitching-as-a-library) | Stitching as a library | P3.09a′ | 140 | 180 | G1, G2 |
| [P3.09b′](#p309b-the-histo-scan) | The histo scan | P3.09b | 1,495 | 1,945 | G1 |
| [P3.09b″](#p309b-the-slides-section-and-checkpoint-d) | The slide's section. **Checkpoint D** | P3.09b′ | 350 | 455 | G1, **G2** |
| [P3.10](#p310-milestone-3-close) | Milestone 3 close | All of M3 | 930 | 1,210 | **G3** |
| | **In all** | | **23,740** | **30,870** | |

**G2 for the lock file:** every new extension crate adds itself to `Cargo.lock`, and P3.08 adds scikit-image and SciPy to its own `uv.lock`.

---

## P3.01: Colour spaces

| | |
|---|---|
| Crates | `extensions/rust/ext-colour` (new); `tetera-api` (examples and tests) |
| Depends on | P2.08b |
| ADRs | — |
| Gates | G1, G1c, G2 (the lock file) |
| First estimate | code 430 (the maths 150; two nodes 130; the kernels 90; the GPU path 60) · tests 420 · examples 150 · docs-as-code 40 · glue 60 = **1,100** (1,430 at ×1.3) |

**Goal.** Tetera's first extension of its own, end to end: colour pictures to CIELAB, and the colour difference between two, on the CPU and the GPU.

**Scope.**

- **Where Tetera's own extensions live** (Q67): `extensions/rust/` and `extensions/python/`, in the workspace, packed and installed by the kit like anyone's.
- **`colour.lab`:** an RGB picture (8-bit, 16-bit or float) to CIELAB, three float channels, under the D65 white. A parameter says whether the picture is sRGB-encoded (the stock colour node's output) or linear.
- **`colour.delta_e`:** two Lab pictures, or one and a reference colour, to a grey float picture of their difference, by ΔE\*ab (1976) or CIEDE2000.
- **On the GPU:** the extension's own kernels, built by `nvcc` when it is there, as `ext-invert`'s are. Without it, or without a GPU, the nodes run on the CPU.

**Literature.** IEC 61966-2-1:1999, the sRGB curve; CIE 15:2018, *Colorimetry*: XYZ, CIELAB and ΔE\*ab; Sharma, Wu and Dalal (2005), *The CIEDE2000 colour-difference formula*, with its 34 test pairs.

**Out of scope.** Other colour spaces. Lab back to sRGB. Stain spaces, which are P3.08's.

**Try it.** `colour-chart` (`tetera-api`): the simulator's colour chart captured, run through the stock colour node and `colour.lab` in a batch, and each patch's ΔE00 to its true colour printed, before and after the colour matrix.

**Done when.** Sharma's 34 pairs match to 10⁻⁴. The CPU and the GPU agree within 10⁻³ ΔE. The chart's mean ΔE00 is lower after the colour matrix than before.

**Tests.** The sRGB curve at its ends and at its join; the white point's Lab is (100, 0, 0); Sharma's pairs; both formulas against the host's own `colorimetry` as an oracle; wrong inputs refused in `prepare`; the CPU against the GPU. **Broken on purpose:** the sRGB curve's straight part, and CIEDE2000's hue rotation term.

**Open questions.** Q67.

---

## P3.02a: Workflows that read datasets

| | |
|---|---|
| Crates | `tetera-ext-sdk`, `tetera-ext`, `tetera-workflows`, `tetera-api` |
| Depends on | P3.01 |
| ADRs | 0029 and 0025, amended |
| Gates | G1, G1p |
| First estimate | code 600 (two calls, host and SDKs 300; compute workflows 140; the extension API 1.1 60; Python 100) · tests 600 · examples 120 · docs-as-code 40 · glue 40 = **1,400** (1,820 at ×1.3) |

**Goal.** An extension's workflow can read a saved dataset. One that doesn't move the microscope runs beside the others.

**Scope.**

- **Two new calls** (Q68):
  - `dataset_info(id)`: the dataset's frames, size, Bayer layout and bits, objective, and each frame's stage position and time.
  - `read_frame(id, index)`: that frame, raw, lent as a snapped frame is (at most 8 at once).
- **Compute workflows:** a workflow whose extension doesn't ask for `instrument` runs as a compute job, in parallel with hardware jobs. It can read datasets and make artifacts. Its artifacts belong to the dataset it names, which removes M2's rule that a workflow must first make a dataset.
- **The extension API becomes 1.1** (Q69). ABI 1 doesn't change. An extension that uses a new call asks for `^1.1`; a 1.0 host refuses it at install and says why.
- **Python:** the same calls, on its `Instrument`. **Moved to P3.02a′** when the phase was split before its code.

**Out of scope.** Python's side (P3.02a′). Frames through a recipe (P3.02b). The GPU for workflows (P3.06b).

**Try it.** `dataset-reads` (`tetera-api`): a test extension's compute workflow reads a 5 × 5 snake scan and makes a table of its frames' positions, while a capture runs.

**Done when.** A compute workflow reads every frame of a scan and its positions, in Rust, while a hardware job runs.

**Tests.** Each call; a dataset that isn't there, and a frame past the end; a compute workflow that tries to move the stage, refused; two compute workflows at once beside a hardware job; a `^1.1` manifest against a 1.0 host. **Broken on purpose:** the choice of a compute job, and the frame index check.

**Open questions.** Q68, Q69.

---

## P3.02a′: Workflows that read datasets, in Python

| | |
|---|---|
| Crates | `python/tetera-ext`, `tetera-ext` |
| Depends on | P3.02a |
| ADRs | 0029, amended |
| Gates | G1, G1p |
| First estimate | code 130 (the two calls in Python's SDK 90; a Python workflow's run without the instrument 40) · tests 250 · examples 60 · docs-as-code 20 · glue 20 = **480** (620 at ×1.3). From P3.02a's split, before its code |

**Goal.** A Python workflow can do what P3.02a lets a Rust one do: read a saved dataset, and run beside the hardware jobs when its extension doesn't ask for the instrument.

**Scope.** `dataset_info` and `read_frame` on Python's `Instrument`, a frame read lent as a snapped one is; a Python workflow without the `instrument` permission run as a compute job; an artifact kept with the dataset it names.

**Out of scope.** Frames through a recipe (P3.02b).

**Try it.** `dataset-reads` (`tetera-api`) gains a Python workflow beside the Rust one.

**Done when.** A Python compute workflow reads every frame of a scan and its positions, while a hardware job runs.

**Tests.** Each call; a dataset that isn't there, and a frame past the end; a Python compute workflow that tries to move the stage, refused; a Python and a Rust compute workflow at once beside a hardware job. **Broken on purpose:** the frame index check, on Python's side.

**Open questions.** None new.

---

## P3.02b: Calibrated frames, and the camera's geometry

| | |
|---|---|
| Crates | `tetera-workflows`, `tetera-store`, `tetera-api`, `tetera-ext-sdk`, `python/tetera-ext` |
| Depends on | P3.02a′ |
| ADRs | 0029, amended |
| Gates | G1, G1p |
| First estimate | code 520 (masters for recipes 180; the stock recipe 40; the geometry, stored and given 200; Python 100) · tests 520 · examples 120 · docs-as-code 40 · glue 40 = **1,240** (1,610 at ×1.3) |

**Goal.** A workflow gets frames as calibrated colour pictures, and knows how the camera's pixels lie on the stage.

**Scope.**

- **Recipes with dark and flat frames** (M2's gap): `snap` and `read_frame` may name a recipe whose inputs include `dark` and `flat`. The host fills them from the calibration set, matched by exposure and gain, as a batch does: the current set for a snap, the dataset's own for a read.
- **A stock recipe, `raw-to-colour`:** dark, flat, demosaic, white balance and the colour matrix, to 8-bit sRGB.
- **The geometry:** the pixel size, the frame's size in pixels, and the matrix from the camera's pixels to the stage's µm, which holds the camera's rotation. It is given by `state()` and `dataset_info`, and recorded in each new dataset. An older dataset takes it from the calibration version it names, or else from the objective's nominal values.

**Out of scope.** Binning (P3.09a).

**Try it.** `calibrated-frames` (`tetera-api`): after the simulator is calibrated, a snap raw and through `raw-to-colour`, and the geometry printed beside the simulator's truths.

**Done when.** The geometry's rotation and pixel size match the simulator's truths as closely as calibration finds them. A flat-corrected frame of the blank slide is even within 2 %.

**Tests.** The masters chosen by exposure and gain, and none found said; a recipe with an input the host can't fill, refused; the geometry of a new dataset and of an old one; Python's calls. **Broken on purpose:** the dark chosen for another exposure, and the rotation's sign.

**Open questions.** None.

---

## P3.02c: Stitching: each pair's shift

| | |
|---|---|
| Crates | `extensions/rust/ext-stitch` (new: a library, and later the extension) |
| Depends on | P3.02b |
| ADRs | 0031 (stitching), begun |
| Gates | G1, G2 (the lock file) |
| First estimate | code 650 (pairs 80; phase correlation and its sub-pixel peak 220; the confidence 60; the solve 230; the API 60) · tests 600 · examples 100 · docs-as-code 30 · glue 40 = **1,420** (1,850 at ×1.3), for the whole. Split before its code: the solve moved to P3.02c′ |

*Spec-first: the notes open with the method and its literature.*

**Goal.** For each pair of neighbouring tiles in a scan, find how far apart they truly are, and how sure that is.

**Scope.**

- **Pairs:** tiles whose expected frames overlap along one side. Corner neighbours are left out.
- **Each pair's shift:** phase correlation of the two overlaps (Kuglin and Hines, 1975), binned to at most 1,024 pixels a side, searched within a radius of the stage's own shift. The peak is refined to a fraction of a pixel (Foroosh, Zerubia and Berthod, 2002).
- **The confidence:** the normalised cross-correlation of the overlaps once shifted (Lewis, 1995). A pair under a set confidence is dropped: glass gives none.
- **A library first,** tested on synthetic tiles: tiles cut from one large rendered picture at known offsets, with noise and stage errors added.
- **The solve: moved to P3.02c′,** when the phase was split before its code.

**Literature.** As above; and Szeliski (2006), *Image alignment and stitching: a tutorial*. FFTs by `rustfft`, already in the workspace.

**Out of scope.** The solve (P3.02c′). Blending and the mosaic (P3.02e). Rotation and scale between tiles: the geometry (P3.02b) takes them in.

**Try it.** `shifts` (`ext-stitch`'s example): 5 × 5 synthetic tiles with 10 % overlap and random stage errors. Each pair's shift and confidence is printed beside its truth.

**Done when.** With stage errors of σ = 10 pixels, each pair over tissue is within 0.25 pixel of its true shift. Each pair over bare glass is dropped.

**Tests.** Phase correlation on known whole and fractional shifts, with noise; a shift past the radius not found; the pairs chosen; glass dropped. **Broken on purpose:** the sub-pixel refinement.

**Open questions.** None.

---

## P3.02c′: Stitching: the solve

| | |
|---|---|
| Crates | `extensions/rust/ext-stitch` |
| Depends on | P3.02c |
| ADRs | 0031, amended |
| Gates | G1 |
| First estimate | code 260 (the weighted least squares, by conjugate gradients 100; Huber's weights, and the worst pair dropped 80; from tiles to their places, all together 80) · tests 260 · examples 90 · docs-as-code 15 · glue 5 = **630** (820 at ×1.3). From P3.02c's split, before its code |

*Spec-first: the notes open with the method and its literature.*

**Goal.** Find where each tile of a scan truly lies, from every pair's shift.

**Scope.**

- **The solve:** the tiles' offsets that best fit every kept pair's shift, weighted by confidence, plus a weak pull toward the stage's positions. So a tile with no kept pair stays where the stage put it.
- **Robust:** Huber's weights (Huber, 1964) for a few rounds. Then, while a pair misses by more than 3 pixels, the worst is dropped and the solve repeats (as Preibisch, Saalfeld and Tomancak, 2009; and MIST, Chalfoun et al., 2017).

**Literature.** As above.

**Out of scope.** Blending and the mosaic (P3.02e).

**Try it.** `solve` (`ext-stitch`'s example): 5 × 5 synthetic tiles with 10 % overlap and random stage errors, solved, each tile's error printed.

**Done when.** With stage errors of σ = 10 pixels, every tile on tissue is within 0.5 pixel of its truth, once the whole mosaic's common shift is taken out. (No picture can say where the whole mosaic sits on the stage.) A tile over bare glass is placed by the stage.

**Tests.** The solve exact on consistent shifts; an outlier dropped; tiles with no pair. **Broken on purpose:** the outlier's rejection.

**Open questions.** None.

---

## P3.02d: Large pictures as artifacts

| | |
|---|---|
| Crates | `tetera-store`, `tetera-ext`, `tetera-ext-sdk`, `tetera-workflows` |
| Depends on | P3.02c′ |
| ADRs | 0030, amended |
| Gates | G1, G1p |
| First estimate | code 560 (a pyramid written by regions 260; its smaller levels 120; the SDKs 180) · tests 520 · examples 100 · docs-as-code 40 · glue 30 = **1,250** (1,630 at ×1.3), for the whole. Split before its code: Python's part moved to P3.02d′ |

**Goal.** An extension writes a picture much larger than memory, piece by piece, as a pyramid.

**Scope.**

- **A pyramid written by regions:** the extension begins it with the full size, then writes regions in any order. The host writes each to disk as it comes. At the finish, it makes each smaller level by halving, rounded up, until the picture fits one 256-pixel tile: the levels deep zoom needs.
- **Chunks of 512 × 512 pixels, all channels together,** so that a 256-pixel tile reads one chunk.
- **Limits:** a side up to 2^20 pixels, as now; any number of samples the disk can hold; at most 256 MiB held in memory at once.
- **Annotations on a large picture:** the 2^30 limit on their picture's size is lifted, since shapes take no pixels.
- **The Rust SDK.** Whole pyramids, as M2 made them, still work.
- **Python: moved to P3.02d′,** when the phase was split before its code.

**Out of scope.** Python (P3.02d′). Serving tiles (P3.03a). Volumes written by planes (P3.07a).

**Try it.** `large-pyramid` (`tetera-api`): a test extension writes a 40,000 × 30,000 colour pyramid in 2,048-pixel regions, and the server's memory is printed as it goes.

**Done when.** That pyramid is written with the server's memory growing by less than 512 MiB, and its levels are right.

**Tests.** Regions in any order; overlapping regions, the later wins; a region outside the picture, refused; a part of the picture never written, refused at the finish; the levels' sizes. **Broken on purpose:** the check that every region was written, and the levels' rounding.

**Open questions.** None.

---

## P3.02d′: Large pictures as artifacts, from Python

| | |
|---|---|
| Crates | `python/tetera-ext`, `tetera-ext` |
| Depends on | P3.02d |
| ADRs | 0030, amended |
| Gates | G1, G1p |
| First estimate | code 140 (Python's pyramid by regions, with its regions, its finish and its drop 90; the worker's memory for a region 50) · tests 160 · examples 60 · docs-as-code 10 · glue 10 = **380** (490 at ×1.3). From P3.02d's split, before its code |

**Goal.** A Python workflow writes a pyramid larger than memory, region by region, as a Rust one does.

**Scope.**

- **`artifacts.pyramid_by_regions`,** which gives a writer: its regions in any order, then its finish. Used with `with`, it is dropped if the code in it fails.
- **Each region's pixels through shared memory,** which the host makes as large as the region it checked, as for a part (P2.07a″).

**Out of scope.** As P3.02d's.

**Try it.** `large-pyramid -- --python`: the same pyramid, written by a Python workflow.

**Done when.** As P3.02d's: the server's memory grows by less than 512 MiB, and so does the worker's, and the levels are right.

**Tests.** Python's regions through shared memory; memory made for one region, given for another, refused; a worker that dies half-way leaves nothing; the writer in a test, without a host. **Broken on purpose:** the check that a region's pixels are in the memory made for it.

**Open questions.** None.

---

## P3.02e: The stitch workflow

| | |
|---|---|
| Crates | `extensions/rust/ext-stitch`, `tetera-sim`, `tetera-core`, `tetera-api` |
| Depends on | P3.02d′ |
| ADRs | 0031 (stitching), finished |
| Gates | G1, G1c (the simulator's stage) |
| First estimate | code 520 (the stage's errors and the frames' truth 150; reading and blending by bands 250; the workflow 120) · tests 480 · examples 150 · docs-as-code 40 · glue 40 = **1,230** (1,600 at ×1.3) |

**Goal.** A scan becomes one seamless picture. The simulator checks where every tile went.

**Scope.**

- **The simulated stage's errors** (Q70): backlash, and a small random error on each move. The stage reports where it was sent, as a stepper without encoders does. Each simulated frame records where it truly was, marked as the simulator's truth. `Truths::ideal()` turns the errors off.
- **The workflow `stitch.mosaic`,** a compute workflow: it reads a scan dataset, takes each tile through `raw-to-colour`, finds where each lies (P3.02c and P3.02c′), and blends them. Each mosaic pixel is the mean of the tiles over it, weighted by each one's distance to its own edge (feathering).
- **Its results:** the mosaic as a large pyramid (P3.02d), in 8-bit sRGB (Q72), and a table of each tile's offset and each pair's shift and confidence.
- **Memory stays bounded:** the mosaic is made in bands, each from only the tiles over it.

**Out of scope.** Evening out the brightness of tiles (the flat field does most of it). Stacks of tiles (P3.05b's tiles are stitched plane by plane in P3.09b′ only if needed).

**Try it.** `stitch` (`tetera-api`): a 5 × 5 snake at 10× on the simulator, with the stage's errors, stitched; each tile's error against its truth printed.

**Done when.** Every tile on tissue is within one pixel of its true place. Where tiles overlap, the mosaic differs from each tile by no more than the camera's noise.

**Tests.** The stage's errors and the frames' truth, and none under `ideal`; a band's tiles; feathering's weights at a tile's edge and middle; the workflow on a dataset with one tile; a cancel half-way leaves no artifact. **Broken on purpose:** the backlash, and the band's choice of tiles.

**Open questions.** Q70, Q72.

---

## P3.03a: Deep-zoom tiles

| | |
|---|---|
| Crates | `tetera-store`, `tetera-api` |
| Depends on | P3.02e |
| ADRs | 0032 (deep-zoom serving) |
| Gates | G1 |
| First estimate | code 600 (the routes and the DZI file 180; tiles cut and encoded 160; the caches 160; the look 60; an artifact found by its ID 40) · tests 520 · examples 200 (with the page) · docs-as-code 30 · glue 30 = **1,380** (1,790 at ×1.3), for the whole. Split before its code: the caches and the page moved to P3.03a′ |

**Goal.** A pyramid opens in a browser at any zoom, a tile at a time.

**Scope.**

- **Routes,** in Deep Zoom's format: `/api/v1/zoom/{artifact}/image.dzi`, and its tiles at `…/image_files/{level}/{col}_{row}.jpg`. Tiles are 256 pixels square, with no overlap, in JPEG at quality 85. axum can't match a path's suffix, so the handler reads the tail of the path itself.
- **Any pyramid:** levels below the coarsest are made by averaging. A 16-bit or float pyramid is shown through a look in the query: black, white and gamma.
- **An artifact found by its ID alone,** without its dataset.
- **The caches and the page: moved to P3.03a′,** when the phase was split before its code.

**Out of scope.** The caches and the page (P3.03a′). Exporting a pyramid as files (P3.03b). OpenSeadragon, which M4's app brings.

**Try it.** `deep-zoom` (`tetera-api`): the stitched 5 × 5 scan served; its DZI file printed, and a tile of each level fetched, checked against the mosaic and timed.

**Done when.** A cold tile takes 10 ms or less, as a median on this PC. Each level's tiles match the pyramid's pixels.

**Tests.** The DZI file's sizes and levels; a tile at each level, and at the edges, against the pyramid's pixels; levels below the coarsest, and a pyramid whose levels don't halve; paths that aren't tiles, and tiles past the edge, refused; the look on 16-bit and float samples. **Broken on purpose:** the tile's place in its level, and the levels made by averaging.

**Open questions.** None.

---

## P3.03a′: Deep-zoom caches, and the page

| | |
|---|---|
| Crates | `tetera-api` |
| Depends on | P3.03a |
| ADRs | 0032, amended |
| Gates | G1 |
| First estimate | code 180 (the caches 140; `Server-Timing`, the scratch folder and the limits 40) · tests 160 · examples 200 (the page 120; its server 40; tile times, the first time and again 40) · docs-as-code 20 · glue 20 = **580** (750 at ×1.3). From P3.03a's split, before its code |

**Goal.** A tile comes back at once the second time, and a page shows the mosaic at any zoom.

**Scope.**

- **What is kept:** decoded chunks in memory (256 MiB) and tiles on the scratch disk (2 GiB), those used least lately dropped first. Each tile says in `Server-Timing` whether it was kept.
- **A page,** written for the example without a library: it pans and zooms by loading the right level's tiles (Q71).

**Out of scope.** As P3.03a's.

**Try it.** `deep-zoom`: its page opened; tile times printed, the first time and again.

**Done when.** A cold tile takes 10 ms or less, and a kept one 1 ms or less, both as medians on this PC. The page shows the mosaic at every level.

**Tests.** The caches' limits; a tile kept, and said to be; the tiles of an artifact deleted, not served. **Broken on purpose:** the cache's limit.

**Open questions.** Q71.

---

## P3.03b: 2D deep zoom

| | |
|---|---|
| Crates | `extensions/rust/ext-deepzoom` (new), `tetera-store`, `tetera-api` |
| Depends on | P3.03a′ |
| ADRs | 0032, amended |
| Gates | G1, G2 (the lock file) |
| First estimate | code 420 (the workflow 180; the export 200; wiring 40) · tests 380 · examples 120 · docs-as-code 30 · glue 40 = **990** (1,290 at ×1.3) |

**Goal.** Any picture becomes a deep-zoom pyramid, to look at or to share.

**Scope.**

- **`zoom.pyramid`,** a compute workflow: a dataset's frame, through a recipe, or a result's picture, to a large pyramid that the tile route serves.
- **Exported as files:** `datasets/export` takes the format `dzi` for a pyramid artifact, and writes a zip of `image.dzi` and its tiles, which any Deep Zoom viewer opens.

**Out of scope.** A viewer of our own beyond the example's page.

**Try it.** `deep-zoom --export` (`tetera-api`): one frame of a capture made into a pyramid, served, then exported, and the zip's tiles compared with the served ones.

**Done when.** The exported tiles are byte for byte the served ones.

**Tests.** The workflow on a raw frame and on a colour result; the export's file list; an export of an artifact that isn't a pyramid, refused. **Broken on purpose:** the export's level numbers.

**Open questions.** None.

---

## P3.04a: Frames written behind, and what a dataset records

| | |
|---|---|
| Crates | `tetera-workflows`, `tetera-store`, `tetera-ext-sdk`, `python/tetera-ext` |
| Depends on | P3.03b |
| ADRs | 0029, amended |
| Gates | G1 |
| First estimate | code 330 (frames written behind 110; the driver: each frame queued and named, the plan kept, the travel 70; the SDK's calls 60; the store's names, and `dataset_info`'s 50; Python's 40) · tests 390 · examples 100 · docs-as-code 40 · glue 10 = **870** (1,130 at ×1.3). From P3.04's split, before its code |

**Goal.** A workflow's frames are written while the stage moves on, and a dataset says what each frame was, and what the workflow planned.

**Scope.**

- **Frames written behind the scan** (M2's gap): `add` returns at once, and a writer writes the frame while the stage moves. A write that fails is said at the next `add`, or at the finish.
- **A frame's name:** `add` may name its frame, such as a place's. The dataset keeps each frame's name, and `dataset_info` gives them.
- **The dataset's plan:** `dataset` may take the workflow's plan, kept in the dataset's metadata as it was given.
- **The stage's travel** in `state`, so that a workflow can check its places before it moves.
- **Python** has the same calls.

**Out of scope.** The scans themselves (P3.04b).

**Try it.** `workflows` (`tetera-api`): the spiral sample names its frames and gives its plan; an `add`'s time against a frame's write.

**Done when.** An `add` takes less than half of a frame's write. A write that fails is said, and leaves no dataset.

**Tests.** Frames written behind, in order, with their names; a write that fails, said at the next `add`, at the finish and at the run's end; the names and the plan in the dataset; the travel in `state`. **Broken on purpose:** the report of a failed write.

**Open questions.** None.

---

## P3.04b: Raster and position scans

| | |
|---|---|
| Crates | `extensions/rust/ext-scans` (new) |
| Depends on | P3.04a |
| ADRs | — |
| Gates | G1, G2 (the lock file) |
| First estimate | code 360 (the raster: its grid, its order and each row's return 160; the positions: the list checked, each place in the travel, autofocus at each 120; the crate, a tile taken and named, and the result 80) · tests 420 · examples 320 · docs-as-code 65 · glue 40 = **1,205** (1,570 at ×1.3). From P3.04's split, before its code |

**Goal.** Two more ways to scan, as extensions: a raster in one direction, and a list of places.

**Scope.**

- **`scans.raster`:** a rectangle in rows. Every row is taken in the same direction, the stage going back to each row's start, so that backlash is the same for every tile. Overlap is set. Autofocus at the first tile, and every N tiles if asked.
- **`scans.positions`:** a list of places, each with x, y, an optional z and a name, given in the parameters. The example reads them from a CSV file. Autofocus at each place, if asked.
- **The dataset records** each frame's place and name, and the scan's plan, through P3.04a's calls.

**Out of scope.** Picking places in the live view (M4). Python versions of these workflows.

**Try it.** `scans` (`tetera-api`): a 5 × 5 raster at 10×, then the stitch (P3.02e); and ten places read from a CSV file, each autofocused.

**Done when.** A tile of the raster takes no longer than a tile of the stock snake, not counting the returns. Each of the ten places is in focus. The raster stitches as the snake did.

**Tests.** The raster's order and its returns; the positions' list checked before the run (empty, too long, outside the stage); the plan in the dataset. **Broken on purpose:** the row's direction.

**Open questions.** None.

---

## P3.05a: The section's surface, seen

| | |
|---|---|
| Crates | `tetera-sim`, `tetera-compute`, `tetera-api` |
| Depends on | P3.04b |
| ADRs | 0015, amended |
| Gates | G1, G1c |
| First estimate | code 560 (the surface, its height and its range over a frame, and the section's settings 110; each pixel's own focus on the CPU, each depth group drawn once and blurred at each level 150; on the GPU, each pixel's height and a weighted blur 190; the camera's levels 30; the service's settings, on by default 80) · tests 460 · examples 180 · docs-as-code 30 · glue 60 = **1,290** (1,680 at ×1.3). From P3.05a's split, before its code |

*Spec-first: the notes open with the model of the surface and of focus that varies across a frame.*

**Goal.** The simulated section tilts and bows, and the camera sees it, so that focus changes across a slide.

**Scope.**

- **A surface:** the section's lower face lies on a plane, with a tilt, plus a gentle bow, a smooth bump many millimetres wide. Folds stay as they are.
- **Seen by the camera:** each pixel's blur comes from its own distance to focus. The field is drawn at a few distances that cover the frame's range, and each pixel blends the two nearest. On the CPU and on the GPU, within a stated tolerance.
- **Set by the service:** the tilt and the bow, in `simulation.load` and the configuration. On in the service by default, with small values; off in the tests that need a flat section (Q70).
- **The examples and tests that assume a flat section** ask for one, or check against the surface.

**Literature.** As ADR-0015's; and for the blend between blurs, Hasinoff and Kutulakos (2009), *Confocal stereo*, on focal stacks.

**Out of scope.** Folds seen by the camera. The ground truth over HTTP (P3.05a′).

**Try it.** `surface` (`tetera-api`): autofocus at two places 2 mm apart on a tilted section, against the true surface; and a frame whose left half is sharp and right half blurred.

**Done when.** At 20×, with a tilt of 5 µm a millimetre, the two autofocus results differ by the tilt, within a quarter of the depth of field. A frame across a tilt is sharp where its surface is in focus. The CPU and the GPU agree.

**Tests.** The surface's height and its range over a frame; a flat section drawn as before, bit for bit; the blend at a level and between two; the settings refused out of range. **Broken on purpose:** the blend's weights, and the tilt's direction.

**Open questions.** Q70.

---

## P3.05a′: The ground truth over HTTP

| | |
|---|---|
| Crates | `tetera-sim`, `tetera-api` |
| Depends on | P3.05a |
| ADRs | 0015, amended |
| Gates | G1 |
| First estimate | code 140 (`simulation.ground_truth`: the surface and the tissue on a grid, and the nuclei in a region with their z, each limited 140) · tests 120 · examples 70 · docs-as-code 10 · glue 10 = **350** (460 at ×1.3). From P3.05a's split, before its code |

**Goal.** What later phases check against, over HTTP: where the section is in focus, where its tissue is, and its nuclei.

**Scope.**

- **`simulation.ground_truth(region, step)`:** on a grid over the region, the stage's z at which the section's lower face and its middle are in focus, and the share of each point's column that is tissue; and the nuclei in the region, each one's centre, z, depth in the section, size and angle. A grid or a list too large is refused.

**Out of scope.** A calibration target's ground truth: `simulation.truths` gives its layout.

**Try it.** `surface` (`tetera-api`) reads the surface over HTTP; `scans` checks each place against it.

**Done when.** The ground truth's surface is the one the camera sees, its nuclei are the sample's own, and its mask is 0 over glass and 1 over tissue.

**Tests.** The surface on a grid against the sample's; the mask over glass, tissue and their edge; the nuclei against the sample's own list, with their z; a region or grid too large refused. **Broken on purpose:** a nucleus's z without the surface under it.

**Open questions.** None.

---

## P3.05b: Tiled z-stack

| | |
|---|---|
| Crates | `extensions/rust/ext-zstack` (new), `tetera-workflows`, `tetera-ext-sdk`, `python/tetera-ext` |
| Depends on | P3.05a′ |
| ADRs | 0029, amended |
| Gates | G1, G1p, G2 (the lock file) |
| First estimate | code 500 (autofocus with options 140; focus tracking 160; the stacks 120; the dataset's layout 80) · tests 480 · examples 140 · docs-as-code 40 · glue 30 = **1,190** (1,550 at ×1.3) |

**Goal.** A z-stack at every tile of a grid, each centred on that tile's own focus.

**Scope.**

- **Autofocus with options:** around a z, over a range, with a step and a focus measure. It gives the z and how sharp it was.
- **Focus tracking:** autofocus at the first tile. At each next tile, the focus is predicted from the tiles done: a plane fitted to them, or the nearest one's z while there are fewer than three. A short autofocus around the prediction runs every N tiles, and whenever the last check missed by more than a quarter of the depth of field.
- **The stacks:** planes from below the focus to above it, by a step, with their place and their tile.
- **The dataset** records the step, and each frame's tile and plane.

**Out of scope.** Stitching the stacks (only the tiles' best planes are stitched, in P3.09b′'s way, if needed).

**Try it.** `tiled-stack` (`tetera-api`): a 4 × 4 grid of 11-plane stacks on a tilted section at 20×, and how many autofocus runs it took.

**Done when.** Every tile's true focus (from the ground truth) lies in the middle third of its stack. Tracking takes fewer autofocus runs than one a tile.

**Tests.** Autofocus's options, and options out of range; the prediction with one, two and many tiles; a check that misses and forces the next; the stack's planes; the dataset's layout, in Rust and Python. **Broken on purpose:** the plane's fit, and the forced check.

**Open questions.** None.

---

## P3.06a: Depth from focus

| | |
|---|---|
| Crates | `extensions/rust/ext-depth` (new) |
| Depends on | P3.05b |
| ADRs | — |
| Gates | G1, G2 (the lock file) |
| First estimate | code 520 (the focus measure 120; the peak and its fit 120; the confidence 60; all in focus 100; the workflow 120) · tests 480 · examples 140 · docs-as-code 30 · glue 40 = **1,210** (1,570 at ×1.3) |

*Spec-first: the notes open with the method and its literature.*

**Goal.** From a z-stack, a map of where each pixel is sharpest, and one picture sharp everywhere.

**Scope.**

- **The focus measure,** for each pixel of each plane: the sum-modified-Laplacian over a small window, on the plane's brightness (Nayar and Nakagawa, 1994).
- **The depth:** the plane where the measure peaks, refined by a Gaussian fitted through the peak and its two neighbours (Nayar and Nakagawa, 1994). Its confidence is the peak's height over the curve's floor. Pixels without a clear peak, such as glass, are marked.
- **All in focus:** each pixel taken from its sharpest planes, blended across the planes next to it.
- **`depth.map`,** a compute workflow: a z-stack dataset (the stock z-scan, or one tile of a tiled z-stack), its frames through `raw-to-colour`. Its artifacts: the depth map in µm, the confidence, and the all-in-focus picture.
- **On the CPU** here.

**Literature.** Nayar and Nakagawa (1994), *Shape from focus*; Pertuz, Puig and Garcia (2013), *Analysis of focus measure operators for shape-from-focus*.

**Out of scope.** The GPU (P3.06b). A depth map of a whole tiled scan.

**Try it.** `depth` (`tetera-api`): a 21-plane stack on a tilted section at 20×, its depth map against the true surface.

**Done when.** Over tissue, the depth map's median error against the true surface is within half a plane's step. The all-in-focus picture is sharper, by the normalised variance, than any one plane.

**Tests.** The measure on a known pattern; the Gaussian fit on known curves, and on a peak at the stack's edge; the confidence on a flat curve; all in focus on two half-sharp planes. **Broken on purpose:** the fit's peak, and the marking of glass.

**Open questions.** None.

---

## P3.06b: Depth from focus on the GPU

| | |
|---|---|
| Crates | `extensions/rust/ext-depth`, `tetera-ext`, `tetera-workflows` |
| Depends on | P3.06a |
| ADRs | 0027, amended |
| Gates | G1, G1c |
| First estimate | code 480 (the GPU lent to workflows 160; three kernels 200; the GPU path 120) · tests 420 · examples 100 · docs-as-code 30 · glue 40 = **1,070** (1,390 at ×1.3) |

**Goal.** Depth from focus on the GPU.

**Scope.**

- **The GPU for workflows** whose extension asks for `gpu`: lent for the whole run, its buffers living until the run ends, within the extensions' shared budget.
- **Three kernels:** the focus measure, the peak and its fit, and the all-in-focus blend. The CPU code is their twin.

**Out of scope.** Other workflows on the GPU.

**Try it.** `depth --gpu` (`tetera-api`): the same stack on each, timed.

**Done when.** The GPU's depth map matches the CPU's within 0.01 of a step. It is at least 5 times faster on a 21-plane full-frame stack.

**Tests.** The GPU lent, and refused to a workflow that didn't ask; buffers freed at the run's end, and at a cancel; the twins. **Broken on purpose:** the buffers' release.

**Open questions.** None.

---

## P3.07a: Volumes in levels

| | |
|---|---|
| Crates | `tetera-store`, `tetera-ext`, `tetera-ext-sdk`, `python/tetera-ext`, `tetera-api` (the example) |
| Depends on | P3.06b |
| ADRs | 0033 (volumes on the media plane) |
| Gates | G1, G1p |
| First estimate | code 410 (the store: colour volumes, their arrays and OME-NGFF's axes 60; the levels' rule, x and y halved and z once the voxels are near cubes 50; the levels made at the finish, a plane or two at a time 70; a box of any level read back, its voxels in VTK.js's order 100; a workflow's volume written to the store as each plane comes 40; the SDKs: Rust's channels 15, Python's colour planes given one at a time 35; the fixture's volume 40) · tests 380 · examples 120 · docs-as-code 20 · glue 10 = **940** (1,220 at ×1.3). From P3.07a's split, before its code |

**Goal.** A volume is kept at several sizes, any box of any of them read back, in colour, and written plane by plane to disk, so that it may be larger than memory.

**Scope.**

- **Volume artifacts** may be in colour, 3 channels as an image's.
- **A workflow's volume is written plane by plane to disk,** each plane as it is given, as a pyramid by regions is (P3.02d). A node's is kept with its batch's result, as before.
- **Smaller levels,** made at the finish: x and y halved at each level, and z halved too once the voxels are near cubes (an idea of OScope's), down to a level whose sides are each 256 or fewer.
- **A box of voxels** of any level, read back by the store, its voxels x first, then y, then z, a voxel's channels together, as VTK.js takes them.
- **Python's volumes** in colour, given a plane at a time.

**Out of scope.** The routes and the page (P3.07a′).

**Try it.** `large-pyramid -- --volume` (`tetera-api`): a workflow writes a 2,048 × 2,048 × 200 colour volume, 2.5 GB, plane by plane; the server's memory is watched; each level's size, scale and voxels are checked against halving.

**Done when.** The server's memory grows by less than 512 MiB while the volume is written. Each level is as halving makes it, z halved only once the voxels are near cubes.

**Tests.** Levels and their z-halving, with the voxel's size known and not; colour planes written and read back; each level against halving, voxel by voxel; boxes against the voxels written, and refused outside; a workflow's volume written plane by plane, and nothing left of one dropped or failed; Python's volumes. **Broken on purpose:** the z-halving rule.

**Open questions.** None.

---

## P3.07a′: Volumes over HTTP

| | |
|---|---|
| Crates | `tetera-api` |
| Depends on | P3.07a |
| ADRs | 0033, amended |
| Gates | G1 |
| First estimate | code 300 (the three routes, found by ID, a 404 for what isn't a finished volume 60; `meta` 30; the header 40; `slice` along x, y or z at a level 50; `brick`: the box cut at the edge, the finest level that holds the voxels asked for 60; 8 bits through a look, or the volume's own samples 40; the routes registered 20) · tests 300 · examples 150 (`volume-routes`) · docs-as-code 20 · glue 15 = **785** (1,020 at ×1.3). From P3.07a's split, before its code; the page, 110, moved to P3.07b at its second estimate, and on to P3.07b′ at P3.07b's |

**Goal.** A volume served as slices and boxes of voxels that VTK.js can draw.

**Scope.**

- **Three routes,** under `/api/v1/volume/{artifact}/`: `meta`; `slice`, along x, y or z, at a level; `brick`, a box of voxels, at the finest level that holds a set number of voxels. Binary: a 64-byte header, then the voxels, 8-bit by default.
**Out of scope.** Drawing in 3D (M4). The page (P3.07b′).

**Try it.** `volume-routes` (`tetera-api`): a test extension's volume, its slices along each axis checked, and a brick's header, size and time printed.

**Done when.** A brick of up to 512³ voxels comes back in under a second. Slices along each axis match the planes written.

**Tests.** Slices and bricks against the voxels written; a box past the edge, cut; the header's fields; the look and the volume's own samples. **Broken on purpose:** the brick's level choice.

**Open questions.** None.

---

## P3.07b: 3D volume

| | |
|---|---|
| Crates | `extensions/rust/ext-volume` (new), `tetera-api` |
| Depends on | P3.07a′ |
| ADRs | — |
| Gates | G1, G2 (the lock file) |
| First estimate | code 300 · tests 300 · examples 120 (`volume`) · docs-as-code 30 · glue 40 = **790** (1,030 at ×1.3); the page, 110, from P3.07a′, moved to P3.07b′ at its second estimate |

**Goal.** A z-stack becomes a 3D volume, with its true voxel size.

**Scope.**

- **`volume.make`,** a compute workflow: a z-stack dataset, or one tile of a tiled z-stack, to a volume. Its voxel is the pixel size across and the stack's step deep.
- **In colour,** or as **absorbance** (optical density, −log₁₀ of the light let through), which shows stained tissue brightest in 3D.
- **A crop,** to a box given in µm.

**Out of scope.** Deconvolving the stack first. Volumes of a whole tiled scan. The page (P3.07b′).

**Try it.** `volume` (`tetera-api`): a 21-plane stack at 50× made into a volume, its voxel and its slices read through P3.07a′'s routes.

**Done when.** The volume's voxel size matches the stack's geometry, and its slice along z at a nucleus's true depth shows that nucleus.

**Tests.** The voxel size; absorbance on known values; the crop's edges. **Broken on purpose:** the voxel's depth.

**Open questions.** None.

---

## P3.07b′: The volume's page

| | |
|---|---|
| Crates | `tetera-api` (the example `volume` and its page) |
| Depends on | P3.07b |
| ADRs | — |
| Gates | G1 |
| First estimate | examples 110 (the page) = **110** (140 at ×1.3). From P3.07b's split, before its code |

**Goal.** A volume's slices seen in a browser.

**Scope.**

- **A page,** written for the example without a library: a volume's three slices through a point, on canvases, each at its voxels' true shape, from P3.07a′'s routes (Q71). VTK.js comes with M4.
- **`volume -- --page`** holds it open on the 50× stack's volume, its routes behind it on the same origin.

**Out of scope.** Drawing in 3D (M4).

**Try it.** `volume -- --page` (`tetera-api`): the 50× stack's volume, its slices through a point on the page.

**Done when.** The page shows a slice along each axis through a point, and a click on one moves the other two.

**Tests.** The page served whole, and the routes through its server. **Broken on purpose:** the page's server's passing on.

**Open questions.** Q71.

---

## P3.08: Object recognition

| | |
|---|---|
| Crates | `extensions/python/ext-py-nuclei` (new), `tetera-api` (the check against the truth) |
| Depends on | P3.07b |
| ADRs | — |
| Gates | G1, G1p, G2 (a lock file) |
| First estimate | code 380 (stains 60; nuclei 140; cells 50; measures 80; the node 50) · tests 500 (pytest 300; against the truth 200) · examples 140 · docs-as-code 40 · glue 60 = **1,120** (1,460 at ×1.3) |

*Spec-first: the notes open with the method and its literature.*

**Goal.** Find each nucleus and cell in an H&E picture, and measure them.

**Scope.**

- **Stains:** the picture split into haematoxylin and eosin by colour deconvolution (Ruifrok and Johnston, 2001).
- **Nuclei:** the haematoxylin channel thresholded (Otsu, 1979), small holes filled and specks removed. Touching nuclei are split by a watershed on the distance transform, from its h-maxima as markers (Vincent and Soille, 1991; Beucher and Meyer, 1993).
- **Cells:** each nucleus grown by up to a set distance, without overlapping its neighbours.
- **Measures:** each nucleus's area in µm² (the pixel size is a parameter), perimeter, eccentricity, mean haematoxylin, and centre.
- **Its outputs:** a picture of labels, the nuclei as polygons (annotations), and a table, a row for each nucleus.
- **Libraries:** scikit-image and SciPy (Q65), locked by uv, each version at least two weeks old.

**Literature.** As above.

**Out of scope.** A trained model (Q65). Cell types.

**Try it.** `nuclei` (`tetera-api`): frames at 20× and 50× on the simulator, the node in a batch, its nuclei against the ground truth (P3.05a).

**Done when.** For nuclei in focus, detection reaches an F1 score of 0.8 or more, a match being within 4 µm. The median area is within 25 % of the truth.

**Tests.** Each step on small pictures made by hand: two touching discs split, a speck removed, a hole filled; the stains' split on known colours; the table's columns and units; parameters out of range. **Broken on purpose:** the watershed's markers, and the area's units.

**Open questions.** Q65.

---

## P3.09a: Histo scan: the overview and the tissue

| | |
|---|---|
| Crates | `extensions/rust/ext-histo` (new), `tetera-workflows`, `tetera-imaging`, `tetera-ext-sdk`, `python/tetera-ext` |
| Depends on | P3.08 |
| ADRs | 0029, amended |
| Gates | G1, G1p, G2 (the lock file) |
| First estimate | code 485 (binning for workflows, and a dark chosen by its bits too 105; the overview 180; the tissue and its regions 150; its artifacts 50) · tests 490 · examples 260 · docs-as-code 70 · glue 35 = **1,340** (1,740 at ×1.3), after the focus map's split into P3.09a′ |

*Spec-first: the notes open with the method and its literature.*

**Goal.** Find the tissue on a slide quickly.

**Scope.**

- **Binning for workflows:** the camera call takes one of the camera's binned modes. Frames come smaller and faster, and are put back at the end.
- **The overview:** a fast, binned pass over the slide's rectangle at the fitted objective (Q73), with a small overlap, at one z. Its tiles are placed by the stage's positions and the geometry, which is close enough at this scale.
- **The tissue:** the overview's optical density, thresholded (Otsu, 1979), its holes filled and specks removed. Its regions are its connected parts, each as a box with a margin; boxes close together are merged.
- **Its artifacts:** the overview, the tissue mask and the regions.

**Literature.** Otsu (1979).

**Out of scope.** The focus map (P3.09a′). The scan of the tissue (P3.09b′). Changing objectives in a run (Q73).

**Try it.** `histo-overview` (`tetera-api`): a 10 × 8 mm rectangle on the simulator, its tissue against the ground truth.

**Done when.** The tissue mask agrees with the ground truth on 95 % of the overview.

**Tests.** Binning, and its return at a run's end and at a fault; a dark chosen by its bits; the threshold on made-up pictures; holes and specks at their sizes' edges; regions merged; tiles placed by their positions. **Broken on purpose:** the camera's return after binning, and the tissue's level.

**Open questions.** Q73.

---

## P3.09a′: Histo scan: the focus map

| | |
|---|---|
| Crates | `extensions/rust/ext-histo` |
| Depends on | P3.09a |
| ADRs | — |
| Gates | G1 |
| First estimate | code 200 (points spread over the tissue 50; autofocus at each, those on glass skipped 40; a plane or a quadratic by least squares 60; the worst point dropped 20; its artifacts 30) · tests 230 · examples 120 · docs-as-code 25 · glue 5 = **580** (755 at ×1.3), split from P3.09a |

*Spec-first: the notes open with the method and its literature.*

**Goal.** Know where the tissue's surface lies before its tiles are taken.

**Scope.**

- **The focus map:** autofocus at points spread over the tissue, then a smooth surface fitted to them by least squares (a plane while there are few points, then a quadratic), the worst-fitting point dropped while it misses by more than half the depth of field.
- **Its artifacts:** the focus points, and the surface.

**Literature.** Montalto et al. (2011), *Autofocus methods of whole slide imaging systems*.

**Out of scope.** The scan of the tissue (P3.09b′). Changing objectives in a run (Q73).

**Try it.** `histo-overview` (`tetera-api`) gains the focus map, against the true surface over tissue.

**Done when.** The focus map is within a quarter of the depth of field of the true surface over tissue.

**Tests.** The surface's fit with outliers; a plane while there are few points; points over tissue only; points on glass skipped. **Broken on purpose:** the outlier's rejection.

**Open questions.** Q73.

---

## P3.09b: Stitching as a library

| | |
|---|---|
| Crates | `extensions/rust/stitching` (new, from `ext-stitch`), `extensions/rust/ext-stitch` |
| Depends on | P3.09a′ |
| ADRs | 0034 |
| Gates | G1, G2 (the lock file) |
| First estimate | code 45 (the library's root, without an extension's entry; `ext-stitch`, the extension alone; the mosaic's run saying its progress through its caller 25) · tests 30 · examples 5 · docs-as-code 30 · glue 30 = **140** (180 at ×1.3), split from P3.09b; the code moved isn't counted |

**Goal.** The histo scan stitches each region with `stitch.mosaic`'s own code.

**Scope.**

- **`stitching`,** a library beside the extensions, holds what `ext-stitch` held: the pairs and their shifts, the solve, the blend, and the mosaic's run. `ext-stitch` is the extension alone: its manifest, and the workflow from the library. Each extension's library is still whole: the library is linked into it.
- **The mosaic's run says its progress through its caller,** so that a workflow that stitches within its own run gives it a share of its progress.
- **ADR-0034:** code that first-party extensions share is a library beside them, without an extension's entry. One extension's library can't link another's: each exports `tetera_extension`, and two don't link.

**Out of scope.** The histo scan (P3.09b′). A run that calls another extension's workflow.

**Try it.** `stitch` (`tetera-api`), as before.

**Done when.** `stitch.mosaic` stitches as it did: `stitch`'s tiles within a pixel of their truth. The library's tests pass where they are now. G2 passes, as the lock file changes.

**Tests.** The library's own, moved with it. `stitch.mosaic`'s through the host, as before, its progress now said through its caller's; the share a caller gives is P3.09b′'s to test, with the first caller. **Broken on purpose:** the run's progress not passed on.

---

## P3.09b′: The histo scan

| | |
|---|---|
| Crates | `extensions/rust/ext-histo`, `extensions/rust/stitching`, `tetera-ext` (its tests), `tetera-api` (the example and the page) |
| Depends on | P3.09b |
| ADRs | — |
| Gates | G1 |
| First estimate | code 480 (the tiles over tissue 140; the stitch in the run 160; the stages, progress and cancel 120; wiring 60) · tests 440 · examples 160 · docs-as-code 40 · glue 40 = **1,160** (1,510 at ×1.3), before P3.09b was split from it; Checkpoint D split from it as P3.09b″ |

**Goal.** One workflow, from a slide to a stitched deep-zoom picture of its tissue.

**Scope.**

- **`histo.scan`:** the overview and the tissue (P3.09a) and the focus map (P3.09a′); then tiles over the tissue only, each at the focus map's z; then each region stitched (P3.02c to P3.02e, through P3.09b's library) into a large pyramid, which the tile route serves (P3.03a).
- **Its progress, by stages.** A cancel at any time keeps what is done.
- **The deep-zoom page given layers:** each region's mosaic over the slide, placed where the stage put its tiles.

**Out of scope.** Several slides in a run. Changing objectives in a run (Q73). A slide whose section has an edge, and Checkpoint D (P3.09b″).

**Try it.** `histo-scan` (`tetera-api`): a 10 × 8 mm rectangle at 10×, from start to its page.

**Done when.** Only tiles over tissue are taken: fewer than the whole grid, on the pretend and in the smoke run's window. Every tile is in focus, within a quarter of the depth of field. Every tile is within one pixel of its truth. The page shows every region.

**Tests.** Tiles chosen from the mask; z from the map; the stages' order and progress; a cancel in each stage; a slide with no tissue. **Broken on purpose:** the choice of tiles over tissue, and a cancel's keeping what is done.

**Open questions.** Q73.

---

## P3.09b″: The slide's section, and Checkpoint D

| | |
|---|---|
| Crates | `tetera-sim`, `tetera-compute` (the H&E kernels), `tetera-api` |
| Depends on | P3.09b′ |
| ADRs | — |
| Gates | G1 with `--cuda`, **G2** (Checkpoint D) |
| First estimate | code 150 (the section's pieces on the CPU 40; in the GPU's kernels, and their launch, 60; `simulation/load`'s pieces and their checks 50) · tests 120 · examples 40 · docs-as-code 30 · glue 10 = **350** (455 at ×1.3), split from P3.09b′ |

**Goal.** A slide whose section has an edge, as a real one's: a scan of it skips the glass about it, and Checkpoint D shows it.

**Scope.**

- **The simulator's section in pieces,** each an ellipse whose edge is roughened by noise: tissue only within them, on the CPU and the GPU alike, and in the ground truth. With none, the tissue is everywhere, as now.
- **`simulation/load`'s pieces,** checked before the sample is made.
- **`histo-scan` on a section of two pieces** within its rectangle.
- **Checkpoint D,** which the owner runs: a histo scan on the simulator, opened in a browser and zoomed from the whole slide to single nuclei.

**Out of scope.** Sections of other shapes. Several slides.

**Try it.** `histo-scan` (`tetera-api`), as P3.09b′'s, its section in two pieces.

**Done when.** The CPU and the GPU draw the same section. The scan of 10 × 8 mm takes fewer tiles than the whole grid, each in focus within a quarter of the depth of field and within a pixel of its truth. The page shows every region. G2 passes.

**Tests.** The pieces' tissue against their ellipses, their edge within its width; the CPU against the GPU (`TETERA_CUDA=1`); the pieces refused out of range. **Broken on purpose:** the GPU's kernels without the pieces.

---

## P3.10: Milestone 3 close

| | |
|---|---|
| Crates | `xtask` |
| Depends on | All of M3 |
| ADRs | — |
| Gates | **G3** |
| First estimate | code 360 (M3's budgets in `perf` 120; the soak's M3 load 160; G3's steps 80) · tests 280 · examples 200 · docs-as-code 40 · glue 50 = **930** (1,210 at ×1.3) |

**Goal.** Measure M3's extensions, soak them, and look back.

**Scope.**

- **`cargo xtask perf`:** M3's paths beside the earlier budgets: tiles stitched a second; a cold and a kept deep-zoom tile; depth from focus on a 21-plane stack, on the CPU and the GPU; nuclei found in a frame; a brick of 512³ voxels. Budgets proposed for §6.15, then judged, in `docs/performance/m3-baseline.md`.
- **The soak:** M2's load, with a raster scan and its stitch in the loop.
- **G3,** the retrospective (`docs/m3/retrospective.md`), and **the milestone's demo**, which the owner runs: the histo scan of Checkpoint D, a tiled z-stack with its depth map and volume, and nuclei found in a batch.

**Try it.** `cargo xtask gate milestone --cuda --python --mutants`.

**Done when.** G3 passes, each missed budget explained; the soak grows nothing. The owner runs the demo afterwards (Q64).

**Tests.** The new budgets' parsing and judging; the soak's M3 load against a fake server. **Broken on purpose:** a stitch that never ends, which the soak must catch.

**Open questions.** Q64.

---

## Questions for the owner

Each is also in [plan §14](../implementation-plan.md#e-extensions). The owner answered Q63–Q66 on 2026-12-04. The agent answered Q67–Q73 under the owner's standing approval; any of them can still be changed.

- **Q63. Splitting M3.** The plan's ten phases, split into 19 along their seams now, as M2's were? **Yes,** none over 2,000 lines at ×1.3.
- **Q64. Approving the specs, and where to stop.** *The owner's answer:* the agent writes the specs and merges them, then delivers every phase and merges it, P3.10 included. Checkpoint D and the milestone's demo wait for the owner, and their results are recorded afterwards.
- **Q65. Libraries for object recognition.** *The owner's answer:* scikit-image and SciPy, both BSD-licensed, with native code. No trained model in M3.
- **Q66. M2's gaps.** *The owner's answer:* fix those M3 needs, in the phases that need them. Dark and flat frames in a workflow's recipes (P3.02b); frames written behind a scan (P3.04). The copy of a picture into a node only if a budget is missed. The real light's change time in M5.
- **Q67. Where Tetera's own extensions live.** **`extensions/rust/` and `extensions/python/`,** beside the samples, IDs `org.tetera.<name>`. They are packed and installed like anyone's; the service doesn't come with them until M5's package.
- **Q68. Work on a whole dataset.** A new kind of port that carries a stack of frames needs ABI 2. **Workflows that read datasets instead,** running as compute jobs when they don't move the microscope.
- **Q69. New calls inside ABI 1.** **The extension API becomes 1.1;** ABI 1 doesn't change. An extension asks for `^1.1` when it uses a new call.
- **Q70. A more realistic simulator.** The stage's errors (P3.02e) and the section's tilt and bow (P3.05a): **on in the service by default, with small values;** off in the tests that need exactness, and under `Truths::ideal()`.
- **Q71. JavaScript libraries.** OpenSeadragon and VTK.js would be a new class of dependency. **None in M3:** the examples' pages are small, written for them; M4's app brings its viewers through npm.
- **Q72. The mosaic's samples.** **8-bit sRGB colour,** after dark, flat, demosaic and the colour matrix. The raw tiles stay in the scan's dataset for anything else.
- **Q73. Objectives in a histo scan.** They are changed by hand (Q24). **One objective for the overview and the tiles:** the overview is binned instead. A run that pauses for a change of objective can come later.
