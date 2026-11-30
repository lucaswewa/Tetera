# Milestone 1: the retrospective

Milestone 1, the backend core, from the plan's approval on 2026-11-26 to P1.21 on 2026-11-30. The owner's checkpoints at its close passed on 2026-11-30 ([notes](notes/P1.21-milestone-1-close.md#the-owners-checkpoints)).

## What was built

- **49 phases,** P1.01 to P1.21, each its own pull request, gated and merged; P1.21's after the owner's checkpoints. P1.S0, the WSL2 hardware spike, was deferred on 2026-11-26 until the owner is at the instrument.
- **13 crates and `xtask`,** in the layers of ADR-0005: the core types and logging; CPU and CUDA compute; imaging and the stock nodes; the pipeline engine; the HAL; the GPU simulator; acquisition and its frame bus; the dataset store and the job service; the workflows; the API on teta-wot; and the server.
- **24 ADRs,** all *Accepted*.
- **942 tests,** and 32 examples, each with a `--smoke` run that the gates take.
- **Checkpoints A, B and C passed,** the owner running all three at Checkpoint C, from the installed service: the virtual camera live (P1.12c), live H&E in a browser while jogging (P1.14c), and the workflows (P1.18c).
- **The budgets of plan §6.15:** eight met, two missed and explained, on the RTX A2000 this milestone ended on ([the baseline](../performance/m1-baseline.md)).

## Estimates against measurements

Each phase's second estimate, made before its code and counting doc comments and blank lines, against the lines it added: code, tests, examples, docs-as-code and glue.

| | Estimated | Measured | Ratio |
|---|---|---|---|
| Code | 30,790 | 41,727 | ×1.36 |
| Tests | 26,405 | 36,073 | ×1.37 |
| Examples | 5,150 | 8,015 | ×1.56 |
| Docs-as-code | 2,145 | 1,430 | ×0.67 |
| Glue | 1,010 | 941 | ×0.93 |
| **P1.01 to P1.20c** | **65,500** | **88,186** | **×1.35** |

- **The median phase came to ×1.32** of its estimate; the range, ×0.88 (P1.06b, P1.14c) to ×2.37 (P1.19a).
- **8 phases came in under their estimate,** 16 within ×1.3, 14 from ×1.3 to ×1.6, and 10 past ×1.6.
- **16 phases measured over 2,000 lines,** though none was estimated over 2,000 once split.
- **The ×1.3 the estimates were read at** was about right on the whole, and short for a third of the phases.

### Where the estimates fell short

- **Tests at the code's size** were the rule from P1.14b on, and the tests came to about the code's size, at ×1.37, as the code did. Before that, tests were often estimated below the code, and came out near it.
- **Examples ran over most, ×1.56:** each example that works over HTTP has its own small client, an SSE reader or a socket loop, rather than a shared one. A shared example client would have saved perhaps a third of their lines.
- **The phases past ×1.6** each had a model or a format to build that the estimate counted as one item:
  - provenance's canonical JSON and its digest (P1.19a, ×2.37);
  - the calibration routines, five of them, each with its fit and its errors (P1.18b, ×2.13);
  - the gates themselves (P1.01, ×2.02);
  - the server and its configuration (P1.13a, ×1.91);
  - focus measures and the search (P1.16a, ×1.77);
  - capture's Things (P1.15d, ×1.71);
  - the calibration targets (P1.18a, ×1.66);
  - the frame bus and the preview pipeline (P1.14a, ×1.64);
  - calibration sets and the ISP (P1.18c, ×1.63);
  - the pipeline model (P1.08a, ×1.62).
- **Docs-as-code came in under,** at ×0.67: READMEs stayed short, as the notes carry the detail.

### Phase by phase

| Phase | Title | Estimated | Measured | Ratio | Code | Tests |
|---|---|---|---|---|---|---|
| P1.01 | Workspace and gates | 1,910 | 3,867 | ×2.02 | 2,099 | 1,476 |
| P1.02 | Core types and logging | 3,180 | 3,674 | ×1.16 | 2,050 | 1,349 |
| P1.03 | The frame model | 1,815 | 1,741 | ×0.96 | 988 | 630 |
| P1.04a | Compute backends | 1,340 | 1,349 | ×1.01 | 785 | 448 |
| P1.04b | Kernels and the twin harness | 1,420 | 1,405 | ×0.99 | 780 | 507 |
| P1.05a | Bayer and demosaic | 1,860 | 2,552 | ×1.37 | 1,270 | 1,043 |
| P1.05b | Binning, resize, display transform and JPEG | 1,880 | 2,238 | ×1.19 | 1,022 | 1,002 |
| P1.06a | Dark, flat and colour | 1,730 | 2,315 | ×1.34 | 1,038 | 974 |
| P1.06b | The fused kernel | 1,270 | 1,113 | ×0.88 | 495 | 566 |
| P1.07a | Denoise | 1,020 | 1,430 | ×1.40 | 683 | 584 |
| P1.07b | PSFs and Richardson–Lucy | 1,395 | 1,835 | ×1.32 | 923 | 674 |
| P1.07c | Richardson–Lucy on the GPU | 1,430 | 1,404 | ×0.98 | 715 | 576 |
| P1.08a | The pipeline model | 1,510 | 2,447 | ×1.62 | 1,245 | 945 |
| P1.08b | The raw path's nodes | 1,390 | 1,346 | ×0.97 | 577 | 591 |
| P1.08c | GPU residency and fusion | 1,440 | 1,528 | ×1.06 | 738 | 744 |
| P1.08d | Denoise and deconvolution nodes, and live runs | 900 | 1,054 | ×1.17 | 394 | 550 |
| P1.08e | Batch runs and tiling | 780 | 861 | ×1.10 | 326 | 379 |
| P1.09a | The camera | 1,150 | 1,775 | ×1.54 | 670 | 938 |
| P1.09b | The stage, the objectives and the light | 1,490 | 2,311 | ×1.55 | 969 | 1,115 |
| P1.10a | The simulated clock and motion profiles | 1,080 | 1,077 | ×1.00 | 431 | 490 |
| P1.10b | The virtual stage | 1,480 | 1,500 | ×1.01 | 738 | 577 |
| P1.11a | The H&E sample, on the CPU | 1,490 | 1,728 | ×1.16 | 776 | 697 |
| P1.11b | The H&E sample on the GPU, and its tiles | 1,340 | 1,524 | ×1.14 | 977 | 389 |
| P1.12a | Optics and light: the field the sensor sees | 1,470 | 2,290 | ×1.56 | 1,149 | 833 |
| P1.12b | The sensor and motion | 1,150 | 1,822 | ×1.58 | 698 | 777 |
| P1.12c | The virtual camera (Checkpoint A) | 1,440 | 2,009 | ×1.40 | 865 | 781 |
| P1.13a | The server, configuration and systemd | 1,320 | 2,527 | ×1.91 | 1,235 | 976 |
| P1.13b | The device Things | 1,350 | 1,332 | ×0.99 | 698 | 594 |
| P1.14a | The frame bus and the preview pipeline | 1,430 | 2,346 | ×1.64 | 1,092 | 934 |
| P1.14b | The preview stream | 1,330 | 1,399 | ×1.05 | 565 | 623 |
| P1.14c | MJPEG and the live-view page (Checkpoint B) | 810 | 709 | ×0.88 | 232 | 263 |
| P1.15a | The job service | 1,410 | 1,900 | ×1.35 | 994 | 709 |
| P1.15b | The dataset store | 1,190 | 1,775 | ×1.49 | 948 | 656 |
| P1.15c | The recorder and ingest | 980 | 1,265 | ×1.29 | 648 | 400 |
| P1.15d | Capture and its Things | 1,100 | 1,877 | ×1.71 | 715 | 827 |
| P1.16a | Focus measures and the search | 1,090 | 1,930 | ×1.77 | 756 | 923 |
| P1.16b | Autofocus on the instrument | 880 | 985 | ×1.12 | 315 | 446 |
| P1.17a | Scan planning and the stop-and-go engine | 1,370 | 1,731 | ×1.26 | 753 | 832 |
| P1.17b | z-stacks and the `scan` Thing | 860 | 948 | ×1.10 | 368 | 358 |
| P1.18a | Calibration targets and the simulator's truths | 1,320 | 2,190 | ×1.66 | 957 | 884 |
| P1.18b | The calibration routines | 1,480 | 3,150 | ×2.13 | 1,465 | 1,425 |
| P1.18c | Calibration sets, the ISP and the `calibration` Thing | 1,420 | 2,316 | ×1.63 | 1,179 | 710 |
| P1.19a | Results and their provenance | 1,500 | 3,558 | ×2.37 | 1,438 | 1,709 |
| P1.19b | The `pipeline` Thing | 880 | 1,321 | ×1.50 | 595 | 556 |
| P1.19c | Exports | 1,470 | 2,298 | ×1.56 | 1,265 | 923 |
| P1.20a | Status | 1,430 | 1,374 | ×0.96 | 629 | 525 |
| P1.20b | Logs and settings | 1,620 | 1,729 | ×1.07 | 882 | 661 |
| P1.20c | Power | 900 | 1,331 | ×1.48 | 597 | 504 |
| P1.21 | Milestone 1 close | 1,280 | 2,499 | ×1.95 | 1,346 | 1,035 |

## What worked

- **Gates on this PC alone.** G0 before each commit, G1 before each pull request, with stress runs; G2 at each checkpoint on a fresh clone; G3 now. The stress runs, each suite three times side by side, found races that one run didn't: P1.20b's tail and the tests' `invoke`, among others.
- **Breaking what detects on purpose.** It found faults in the detectors themselves. This phase's injected leak was first removed by the compiler, an allocation nothing read, and the soak rightly passed. P1.20b's migration tests failed four ways when the version was read as the newest.
- **Mutants on each phase's change,** whose misses became tests, more than once finding what no test checked: P1.20c's server never shown to take its jobs options.
- **Splitting by estimate:** each phase estimated over 2,000 was split before its code. The splits held: no phase was re-split in its code.
- **The simulator first:** every workflow, from autofocus to batches, ran against the virtual instrument, with truths to measure against, before any hardware.

## What didn't

- **WSL2's clocks.** The wall clock is stepped forward about 1.65 s every 32 s on this PC (R11, P1.20a), and on the first PC WSL's clock ran at 0.90 of Windows' (P1.14c). Tetera's records are stamped from its monotonic clock, so they drift from the wall clock. M5's hardware work decides the clock source.
- **The move between PCs.** The milestone began on an RTX 3070 Ti and ended on an RTX A2000 12 GB, which is slower. The virtual camera's still frame went from within 40 ms to 41 ms, and jogging at 1 mm/s from 74 ms to 123 ms, where it drops frames. Both are explained in the baseline, for M5 to tune.
- **Examples over HTTP each wrote their own client:** see above.
- **A G0 failure committed:** once, in P1.21, a command chain tested the last command's status rather than the gate's. The fix followed in a commit of its own.

## What M2 and later inherit

- **For M2, extensions:**
  - an IPC handle opened from another process, for Python workers (P1.04a);
  - extension nodes in the catalogue and in recipes (P1.19b);
  - extensions' health in the status (P1.20a);
  - **the status's false faults:** under the soak's back-to-back captures and scans, the camera's health read a fault, "streaming, but no frame for 2 s", while a job held the camera between frames; 59 times in 9 min. The status should know when a job holds the camera (P1.21);
  - non-local means, BM3D and learned denoisers, as extensions (P1.07a).
- **For M3:** tiled z-stacks and the histo scan (P1.17b).
- **For M4, the frontend:**
  - the Status Indicator (P1.20a);
  - the Logging, Settings and Power tabs (P1.20b, P1.20c). The Power tab warns of jobs running, and waits for the service to come back after a restart;
  - the calibration wizard's page, from `steps` (P1.18c);
  - importing datasets, and exporting a result's tables as CSV (P1.19c);
  - a recipe given inline to `run`, if the Workspace needs one (P1.19b).
- **For M5, real hardware and performance:**
  - the grblHAL and Tucsen drivers (P1.09b, P1.10b);
  - P1.S0's USB measurement, and the camera bridge if USB/IP falls short (R1);
  - the clock source (R11);
  - measured PSFs (P1.07b);
  - the stage's settle and repeatability (P1.17a, P1.17b);
  - autofocus's default measure on real optics (P1.16b, P1.18b);
  - starting at boot without a logon (Q12), and the lab's network (Q11);
  - the virtual camera's two missed budgets on this GPU, and making tiles ahead of a jog (the baseline);
  - the recorder's headroom, which the baseline measures only to the camera's 289 MB/s, against §6.15's aim of 580 MB/s.
- **At M1's close, the owner's:** the real power actions of P1.20c, on the installed service, with the polkit rule and the Windows task.
