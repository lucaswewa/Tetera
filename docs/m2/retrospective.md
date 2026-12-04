# Milestone 2: the retrospective

Milestone 2, extensions, from 2026-11-30 to 2026-12-04. This is what was built, how the estimates went, and what comes next.

**The owner's demo** is still to come. Its steps are in the [manual tests](manual-tests.md#milestone-2s-demo).

## What was built

Others can now add their own code to Tetera, without changing Tetera.

| An extension can add | In Rust | In Python |
|---|---|---|
| A node: a step for a picture, live or in a batch | Yes, on the CPU and the GPU | Yes, on the CPU |
| A workflow: a program that drives the microscope | Yes | Yes |
| Artifacts: tables, shapes, pictures and reports, kept with the result | Yes | Yes |
| A panel: a form and buttons, for the app | Yes | Yes |

| | Milestone 1 | Now |
|---|---|---|
| Phases | 49 | 29 more |
| Crates | 13 | 17 |
| Tests in Rust | 942 | 1,377 |
| Tests in Python | — | 88 |
| Examples | 32 | 49 |
| Decision records (ADRs) | 24 | 30 |

Also new: [a guide](../extensions/guide.md) for people who write extensions, a kit that makes, packs and installs one, and seven samples.

## Estimates against measurements

Each phase's second estimate, made before its code, against the lines that it added. These are the 28 phases before this one.

| | Estimated | Measured | Ratio |
|---|---|---|---|
| Code | 15,085 | 19,052 | ×1.26 |
| Tests | 14,110 | 20,362 | ×1.44 |
| Examples | 3,670 | 4,334 | ×1.18 |
| Docs-as-code | 1,230 | 1,106 | ×0.90 |
| Glue | 885 | 620 | ×0.70 |
| **Total** | **34,980** | **45,474** | **×1.30** |

- **Better than Milestone 1,** which came to ×1.35. The ×1.3 that estimates are read at was right on the whole.
- **7 phases came in under their estimate,** 8 up to ×1.3, 9 up to ×1.6, and 4 past that.
- **8 phases measured over 2,000 lines,** though each was estimated under it. Two reasons explain most of them:
  - **tests** came to more than the code, at ×1.44;
  - **the edges between programs** (the GPU's functions, the worker's messages, the workflows' calls) each needed many more checks than was thought.
- **12 phases came from splits,** made before their code.

### Phase by phase

| Phase | Title | Estimated | Measured | Ratio | Code | Tests |
|---|---|---|---|---|---|---|
| P2.00 | The status while a job holds the camera | 510 | 362 | ×0.71 | 127 | 206 |
| P2.01a | Packages: the manifest and the reader | 1,450 | 2,237 | ×1.54 | 939 | 998 |
| P2.01b | Installed extensions | 1,350 | 1,296 | ×0.96 | 592 | 522 |
| P2.01c | The `extensions` Thing | 980 | 1,114 | ×1.14 | 477 | 345 |
| P2.02a | The C ABI, the loader and the description | 1,380 | 1,953 | ×1.42 | 849 | 791 |
| P2.02b | Calls across the boundary: values and outputs | 1,520 | 2,084 | ×1.37 | 955 | 986 |
| P2.02c | The SDK's node trait, and `ext-invert` | 1,310 | 1,235 | ×0.94 | 455 | 518 |
| P2.03a | Extension nodes in the registry and in recipes | 1,440 | 1,688 | ×1.17 | 572 | 740 |
| P2.03b | The GPU through the host's table | 1,440 | 3,224 | ×2.24 | 1,290 | 1,699 |
| P2.03c | Extension nodes on the GPU | 1,410 | 1,478 | ×1.05 | 822 | 554 |
| P2.04a | Shared memory, and the gate's Python step | 1,280 | 1,303 | ×1.02 | 421 | 672 |
| P2.04b | The worker's protocol | 1,500 | 2,452 | ×1.63 | 1,093 | 1,197 |
| P2.04c | Python nodes and the worker | 1,205 | 1,621 | ×1.35 | 641 | 807 |
| P2.04d | Environments at install | 1,070 | 999 | ×0.93 | 377 | 496 |
| P2.04e | The worker's supervision | 1,295 | 1,263 | ×0.98 | 571 | 609 |
| P2.05 | Python nodes in recipes | 1,035 | 1,379 | ×1.33 | 446 | 527 |
| P2.06a | Workflow extensions in Rust | 1,510 | 2,684 | ×1.78 | 1,277 | 1,121 |
| P2.06a′ | The instrument for workflows | 1,240 | 1,853 | ×1.49 | 697 | 887 |
| P2.06a″ | The `workflows` Thing, and `ext-spiral-scan` | 1,180 | 1,142 | ×0.97 | 358 | 505 |
| P2.06b | Workflow extensions in Python | 1,460 | 2,082 | ×1.43 | 858 | 1,046 |
| P2.06b′ | Python workflows looked after | 810 | 691 | ×0.85 | 247 | 399 |
| P2.07a | Artifacts | 1,520 | 2,234 | ×1.47 | 1,243 | 763 |
| P2.07a′ | Artifacts from Rust extensions | 1,415 | 2,424 | ×1.71 | 1,130 | 1,145 |
| P2.07a″ | Artifacts from Python extensions | 1,410 | 1,628 | ×1.15 | 729 | 740 |
| P2.07b | UI panels as data | 1,150 | 1,486 | ×1.29 | 632 | 593 |
| P2.07b′ | A panel's actions | 1,080 | 1,220 | ×1.13 | 436 | 557 |
| P2.08a | The developer kit | 1,310 | 1,399 | ×1.07 | 529 | 451 |
| P2.08a′ | The developer kit's install, and the guide | 720 | 943 | ×1.31 | 289 | 488 |

## What worked

- **Samples first.** Each new ability came with a sample in both languages. They found what was awkward before anyone else would.
- **Breaking things on purpose.** Every check was broken once, to see that a test notices. Each phase's notes say what was missed, and the test that was added.
- **Running the guide.** A script ran the guide's own commands. It found two mistakes in it.
- **The Python worker is a program of its own.** It can crash or hang, and Tetera goes on. The soak kills it again and again.

## What didn't

- **The disk filled up.** Builds and the gates' copies took C: to nothing left, on 2026-12-03. The copy is now removed after each gate.
- **Mutants were tested on old builds,** because of the clock in WSL. `cargo xtask mutants` fixed it (#65).
- **Tests that fail by chance.** Three are known. Two have tasks of their own, for the owner to start.
- **A test was almost dangerous.** A draft of this phase's tests would have run `kill` on a made-up process number, which can mean every process. The permission check stopped it before it ran. The soak now refuses such numbers, and a test says so.

## What was measured

**Speed** ([the baseline](../performance/m2-baseline.md)):

| What | Goal | Measured |
|---|---|---|
| Calling a Rust node | ≤ 0.1 ms on the CPU, 0.5 ms on the GPU | 0.0008 ms, 0.033 ms |
| A Rust node on a full frame, beyond its work | ≤ 20 ms | 10.7 ms |
| A picture to Python and back, 1920 × 1280 | ≤ 3 ms | 0.79 ms |
| The same, a full frame | ≤ 20 ms | 4.9 ms |
| The live view through a Rust and a Python node | ≥ 20 fps | 38.7 fps, against 53.1 without |

Milestone 1's goals still hold: nine are met, and one is missed and explained, the simulated camera while the stage moves.

**A long run:** in 20 minutes, 159 cycles of a capture, a batch, a scan and an extension's workflow ran, and none failed. 5,383 pictures came through a Rust and a Python node. The Python worker was killed 9 times, and served again each time. Nothing grew. [P2.08b's notes](notes/P2.08b-milestone-2-close.md#gate) have the hour's run.

## What later milestones inherit

- **For M3, the first extensions of Tetera's own:**
  - an extension's node copies a picture on its way in. A full frame costs about 11 ms. Lending it instead would save that;
  - recipes with dark and flat frames don't work in a workflow yet;
  - a workflow writes frames in its own time. A long series is slower than a scan;
  - how long a light takes to change, on the real stage. It is taken as 0.1 s.
- **For M4, the app:**
  - drawing the panels, and the buttons' jobs;
  - choosing a recipe for the live view;
  - **saying why a live recipe shows no picture.** Now nothing says so for a Rust node. A task is offered to the owner.
- **For M5, real hardware and performance:**
  - Python on the GPU, if it is asked for (Q32);
  - the clock in WSL (R11).
- **For whenever it is needed:** the SDKs aren't published. A new extension points at this copy of Tetera.
