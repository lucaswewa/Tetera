# Tetera implementation plan

| | |
|---|---|
| Status | **Draft for the owner's review**, 2026-11-26. 16 questions answered the same day ([§14](#14-questions-for-the-owner)). Nothing is built until the owner approves it |
| Covers | Architecture for all five milestones, the phase overview of every milestone, the local gates, the toolchain set-up, risks, and the questions this draft needs answered |
| Inputs | [`goal.md`](goal.md) (the build specification, `tetera.md` until P1.01); `OScope` at `../OScope` (its plan, 62 ADRs, both retrospectives, `hardware.md`); `teta-wot` v0.2.0 at `../teta-wot`; this PC's toolchains, checked on 2026-11-26 |
| Next | Milestone 1 closed on 2026-11-30. Milestone 2's phase specs, in [`m2/phases.md`](m2/phases.md), approved by the owner on 2026-11-30; phase P2.00 first |

**How to review it.** Every proposal the owner hasn't confirmed yet is marked *(proposed)*. Every open question is in [§14](#14-questions-for-the-owner), with the answer this draft assumes. Answer there, and the plan changes to match, with a row in the [change log](#appendix-d-change-log).

## Contents

1. [Tetera in one page](#1-tetera-in-one-page)
2. [What Tetera takes from OScope](#2-what-tetera-takes-from-oscope)
3. [In and out of scope](#3-in-and-out-of-scope)
4. [Proposed decisions](#4-proposed-decisions)
5. [Ground rules](#5-ground-rules)
6. [Architecture](#6-architecture)
7. [How phases work](#7-how-phases-work)
8. [Local CI gates](#8-local-ci-gates)
9. [Milestones and phases](#9-milestones-and-phases)
10. [Planned ADRs](#10-planned-adrs)
11. [Documentation layout](#11-documentation-layout)
12. [Installing the toolchains](#12-installing-the-toolchains)
13. [Risks](#13-risks)
14. [Questions for the owner](#14-questions-for-the-owner)
15. [Appendices](#appendices)

---

## 1. Tetera in one page

Tetera is professional software for scientific lab instruments. Its first instrument is a motorised brightfield microscope:

- **Camera:** Tucsen MIChrome 20. Colour, 20 MP (5472 × 3648), 2.4 µm pixels, USB 3.1, 8- or 16-bit output.
  - OScope measured it in 2026 (its `hardware.md`): 14.49 fps at full resolution in 8 bits, 7.24 fps in 16 bits. That is about 289 MB/s either way.
  - Binned modes run faster: 53 fps at 2736 × 1824 and 67 fps at 1824 × 1216, both in 8 bits.
- **Stage:** XYZ motorised, driven by grblHAL over a serial port. XY moves for scanning, Z for focusing and z-scans.
- **Objectives:** a catalogue of objectives, each with its own calibration.
- **Compute module:** a Windows PC running WSL2 Ubuntu 24.04, with an NVIDIA GPU. The instrument service runs inside WSL2 under systemd. CUDA does the image processing.

**The software:**

- **Backend:** a layered Rust service. It serves the instrument over HTTP through `teta-wot` v0.2.0, as Web of Things *Things*.
- **The two streams:**
  - **Raw data** (the pristine 12-bit raw, in 16-bit words) stays in Rust memory, or goes straight to an NVMe scratch disk.
  - **The live view** gets small preview frames: binned, demosaicked and JPEG-encoded in Rust.
- **Processing:** a pipeline of nodes, on CUDA when a GPU is present and on the CPU otherwise. Stock nodes ship with Tetera. Third parties add nodes and workflows as extensions, written in Rust or Python.
- **Simulation:** when there is no real hardware, a virtual camera and a virtual stage image a simulated H&E tissue section. The section is generated on the GPU, with a CPU fallback.
- **Frontend:** a Vue 3 + TypeScript + Vite app in the browser, served by the backend. It uses reka-ui, pinia, Material Symbols and VTK.js, with OScope's themes and accent colours.

**The five milestones**

| Milestone | Delivers | Hardware |
|---|---|---|
| **M1: backend core** | Workspace and gates; core types; CPU and CUDA compute; the stock processing nodes and the pipeline engine; the HAL; the GPU simulator (H&E, optics, illumination, virtual camera and stage); the server and its Things; the live preview; jobs, capture and datasets; autofocus, snake scans, z-scans and calibration; status, logging and power | Virtual |
| **M2: extensions** | Extension packages; the Rust ABI and SDK; the Python runtime and SDK; extension points for nodes, workflows, artifacts and UI panels; the extension developer kit | Virtual |
| **M3: extension nodes and workflows** | First-party extensions, built only on the public SDK: XYZ→LAB, stitching, 2D deep zoom, depth from focus, 3D volume and object recognition as nodes; raster scan, position scan, tiled z-stack and histo scan as workflows | Virtual |
| **M4: frontend** | The Vue 3 app: every navRail tab in the spec, against the virtual instrument and the simulated samples | Virtual |
| **M5: real hardware and performance** | WSL2 device plumbing, the grblHAL and Tucsen drivers, calibration on real optics, real workflows, performance tuning, packaging, release 1.0 | Real |

## 2. What Tetera takes from OScope

OScope is the owner's previous build of the same instrument software. It ran three milestones from 2026-11-10 to 2026-11-25: about 134,000 lines in M1 and 78,000 in M2. Its M3, the real hardware, was never started. Tetera keeps what worked and changes what didn't.

**Tetera is a clean room** (D1, the owner's answer to Q1). It reuses OScope's ideas, lessons and look, described in its own words. None of OScope's code is copied or ported.

| OScope's lesson | Source | What Tetera does |
|---|---|---|
| Milestones were huge: 65 phases in M1, 52 in M2 | Plan §12, both retrospectives | **Five milestones** of 7 to 37 phases each. Extensions get their own two milestones |
| Line budgets (300/600/900) never fit. Estimates in parts, committed before the code, did fit: median 1.04 in M1 | M1 retrospective | **No budgets.** A five-part estimate, committed before the code, with a cap that triggers a question to the owner ([§7](#7-how-phases-work)) |
| The simulator on the CPU was the live view's bottleneck: about 160 ms a frame, 2 s while jogging. It moved to the GPU late | ADR-0062, performance notes | **The simulator is GPU-first from its first phase**, with the CPU path as reference and fallback |
| Full replays took about an hour per phase. Change-reach gates cut that | ADR-0038, ADR-0061 | **Tiered gates from day one:** quick, phase, checkpoint, milestone ([§8](#8-local-ci-gates)). Each phase runs only what its change reaches |
| GitHub Actions stopped for billing on 2026-11-14. The local replays carried every merge | ADR-0038 | **No GitHub Actions gate.** Every gate runs locally, in WSL |
| Two platforms, Windows and Linux, doubled every replay | ADR-0003, ADR-0038 | **One runtime platform:** Ubuntu 24.04 in WSL2. Windows only hosts WSL, the browser and, in M5, USB forwarding (Q8, confirmed) |
| Build output filled C: three times. Linking about 70 example crates at once ran out of memory | M1 retrospective | **Few example crates.** Examples live in each crate's `examples/` folder, with the `mold` linker, a capped number of build jobs, and `cargo xtask doctor` checking disk and memory |
| The `two-core.sh` stress runs found real races that 24 threads hid | M1 retrospective | **Stress repeats** of the reached suites on 2 CPUs, in the phase gate |
| Tests that waited a fixed time broke under load | Both retrospectives | Tests wait for a condition, never a fixed time. Each test gets its own data root and a port the system picks |
| Mutation checks, read against the tests first, found weak tests in nearly every phase | Both retrospectives | **A mutant list in each phase's notes** for code that detects, supervises or recovers. `cargo mutants` runs at checkpoints |
| Some plan numbers were assumptions: 580 MB/s assumed, 289 MB/s measured | M1 retrospective | **Numbers come from OScope's `hardware.md`,** and an early WSL2 hardware spike checks what WSL changes ([P1.S0](#stage-1a-groundwork)) |
| Design tokens, themes, nine accents, compact density, WCAG AA contrast tests | ADR-0041, `look.md` | **Written fresh** in M4 (P4.02) from `look.md` and ADR-0041: the same roles, values and accents |
| A Jobs tab | OScope's navRail | **Not in Tetera's navRail list.** Jobs show in the Status Indicator's panel and in each tab (Q6, confirmed) |
| The desktop app (Tauri) was dropped after W7 | ADR-0063 | **Browser only** from the start |
| OScope had no M3 | — | Tetera's M5 starts from OScope's M3 outline: H0–H7 |

## 3. In and out of scope

**In scope:** everything in [`goal.md`](goal.md), as read by the decisions in [§4](#4-proposed-decisions).

**Out of scope, or deferred** *(proposed)*

| Item | Where |
|---|---|
| Native Windows builds of the service | Not planned (Q8). The service runs in WSL2 only. Only the camera bridge, if needed, runs on Windows (R1) |
| Fluorescence, confocal and super-resolution samples | Not planned. The spec lists only H&E tissue |
| User accounts, roles, an audit trail, regulated-lab compliance | Later (Q5). v1 trusts the network it is on |
| Continuous, on-the-fly scanning with hardware triggers | Later. The MIChrome 20 has no trigger input. The frame model leaves room for it |
| Motorised or coded objective turrets | Later, if Q24 confirms. Objectives are swapped by hand |
| H.264 or WebP previews | M5, only if remote bandwidth needs them (Q18) |
| Frontend code loaded from extensions at run time | Not planned. Extensions describe panels as data, and the app renders them (Q35) |
| Languages other than English | Later. The app is i18n-ready from P4.01 |
| macOS, ARM64 | Not planned |

## 4. Proposed decisions

Each row is this draft's reading of the spec. Each becomes an ADR or a phase decision once the owner confirms it. The **Q** column links the question in §14 that can change it. Rows marked **Confirmed** are the owner's answers of 2026-11-26.

| # | Topic | Proposal | Q | Recorded in |
|---|---|---|---|---|
| D1 | Relation to OScope | **Confirmed: clean room.** All code is written fresh. OScope's ideas, designs, lessons and look may be reused, described in our own words. Nothing is copied from OScope, nor ported line by line | Q1, Q1b | ADR-0002 |
| D2 | Runtime platform | **Confirmed.** Ubuntu 24.04 in WSL2, x86_64, under systemd. No native Windows build | Q8 | ADR-0003 |
| D3 | Working copy | **Confirmed.** The repository moves into WSL's ext4 file system (`~/repos/Tetera`), and `D:\repos\Tetera` is retired. VS Code edits it over Remote-WSL. Building from `/mnt/d` is many times slower | Q10 | P1.01 |
| D4 | Raw frames | The Bayer mosaic (RGGB) in 16-bit words, with its significant bits (12) in the metadata | Q16 | ADR-0008 |
| D5 | Live preview | **Confirmed: binned live, full-resolution capture.** The live view defaults to a binned camera mode, for 30–60 fps. Captures and scans switch the camera to full resolution and back by themselves. The user can still pick any mode. JPEG over a binary WebSocket, sized to the client's viewport. Latest frame wins; never faster than the camera | Q17, Q18 | ADR-0019 |
| D6 | GPU | CUDA through `cudarc`, loaded at run time, with a CPU twin (rayon + SIMD) for every kernel. The twin is the reference in equivalence tests and the fallback without a GPU | — | ADR-0009 |
| D7 | Fused kernels | The stock live chain (dark → flat → demosaic → resize → white balance and CCM → gamma → 8-bit; resizing before colour since P1.06a) also exists as one hand-written fused CUDA kernel. The pipeline engine uses it when a recipe matches the chain, and tests it against the unfused nodes | Q19 | ADR-0011 |
| D8 | Simulator | GPU-first from P1.11. Deterministic from a seed. Tiles are made on demand and cached, in half precision on the GPU | Q26, Q27 | ADR-0015, ADR-0016 |
| D9 | Simulated clock | One clock for every simulated device. A move takes the time its distance and speed imply, and the live image moves with it. Tests can step the clock or run it faster | — | ADR-0014 |
| D10 | Rust extensions | **Confirmed.** In-process `cdylib`s behind a versioned C ABI, hidden by a safe SDK crate. Extensions are trusted code | Q29 | ADR-0026 |
| D11 | Python extensions | One worker process per extension, each with its own uv-managed virtual environment. Frames are shared as zero-copy NumPy arrays through shared memory | — | ADR-0028 |
| D12 | Extension nodes and workflows | **Confirmed.** M3's nodes and workflows are **first-party extensions** in this repository's `extensions/`, built only on the public SDK. They prove the SDK is enough | Q31 | ADR-0025 |
| D13 | Package format | A `.tetx` zip: a manifest (TOML), payloads, and the licences | Q30 | ADR-0025 |
| D14 | Datasets | **Confirmed.** OME-Zarr v3 (OME-NGFF 0.5) through `zarrs`. Every capture, multi-capture or scan is one dataset with its metadata. Datasets are grouped into projects, which the Gallery shows as cards. OME-TIFF and PNG/TIFF are export formats | Q36, Q37 | ADR-0021 |
| D15 | Jobs | Hardware jobs run one at a time from a queue. Compute jobs run in parallel on a pool that shares the GPU. Every job has progress, logs and cancel. The history is kept in SQLite | — | ADR-0020 |
| D16 | Configuration | TOML. The service's data is in `/var/lib/tetera/`; development uses `./.tetera/` | — | P1.13a |
| D17 | Default port | 8310, so Tetera and OScope can run side by side | Q48 | P1.13a |
| D18 | Units | µm as `f64`, and ms, at every API | — | ADR-0006 |
| D19 | Access | **Confirmed.** No accounts in v1. The service listens on localhost, and on the LAN only when configured to | Q5, Q11 | ADR-0017 |
| D20 | Power | **Confirmed.** Four actions: restart the service; restart WSL; reboot or shut down the Windows host, through WSL interop. Every action has a dry run for tests | Q13 | ADR-0024 |
| D21 | Gates | Local only, in WSL, tiered ([§8](#8-local-ci-gates)). No GitHub Actions workflow | Q41, Q42 | ADR-0005 |
| D22 | Toolchain | Rust pinned to 1.98.1, `teta-wot` v0.2.0's toolchain. Node 24 LTS. Python 3.12 with uv. A CUDA 13.x toolkit for WSL-Ubuntu | Q46, Q47 | P1.01 |
| D23 | `teta-wot` | Pinned to the `v0.2.0` tag. A gap is fixed upstream first, as a U-phase in `../teta-wot`, released as v0.3.0 | Q51 | ADR-0004 |

## 5. Ground rules

### 5.1 Clean room

- **All code is written fresh** (D1). Nothing is copied from OScope, `microscope` or any other codebase, nor ported line by line.
- **OScope's documents may be read and their ideas reused:** its plan, ADRs, notes, retrospectives, `look.md` and `hardware.md`. A phase's notes name the ideas it took, in our own words.
- **OScope's source code:** this draft assumes it is not opened while Tetera's code is written (Q1b).
- **Facts are not code.** The camera's measured modes and rates, and the look's colour values, may be carried over.
- **Algorithms** come from published methods, cited in the phase's notes.
- **Tucsen's sample images** are never committed. The Tucsen SDK is never redistributed unless its licence allows it.

### 5.2 Dependencies

- **Licences** must allow MIT distribution: MIT, Apache-2.0, BSD, ISC, Zlib, Unicode, or public domain. MPL-2.0 only as an unmodified development dependency. `cargo-deny` enforces this from P1.01, and an npm check from P4.01.
- **Only versions at least two weeks old.** For npm, `npm install --before=<date two weeks ago>`. For crates, check the release date.
- **A new class of dependency** goes to the owner first: a C library, a CUDA library, a model's weights, a Python package with native code.

### 5.3 Unsafe code

Forbidden through the workspace's lints, except in:

- `tetera-compute` (CUDA);
- `tetera-shm` (shared memory, M2);
- `tetera-ext` (loading native extensions, M2);
- `tetera-ext-sdk` (generated C ABI glue, M2);
- `tetera-tucsen` (the SDK's C API, M5).

Every `unsafe` block has a `SAFETY:` comment, which clippy's `undocumented_unsafe_blocks` enforces.

### 5.4 Tests

- **Wait for a condition, never a fixed time.**
- **Each test gets its own** data root, scratch space and port, chosen by the system, so suites run side by side.
- **Switches for what CI can't assume:**
  - `TETERA_CUDA=1`: CUDA tests;
  - `TETERA_PYTHON=1`: Python extension tests, which need uv;
  - `TETERA_GRBL_PORT=/dev/ttyACM0`: the real stage (M5);
  - `TETERA_TUCSEN=1`: the real camera (M5);
  - `TETERA_VISUAL=1`: the app's screenshot tests (M4).

  Without its switch, a test is skipped, and says so.
- **Every driver has a fake** at its protocol or SDK boundary.
- **Anything that supervises, recovers or detects** is broken on purpose once, to show its test fails. The notes say so.
- **Hardware tests run alone,** never side by side (OScope's M2 lesson 1).

### 5.5 Line endings and scripts

- LF everywhere, through `.gitattributes`.
- Gate tooling is Rust (`cargo xtask`), not Bash, so it is tested and can't write CRLF.

## 6. Architecture

### 6.1 Deployment

```text
┌──────────────────────────── Windows 11 host (the compute module) ─────────────────────────────┐
│  Browser (Edge/Chrome) ──▶ http://localhost:8310                                               │
│  NVIDIA Windows driver (gives WSL2 its CUDA)                                                   │
│  usbipd-win ──── forwards USB to WSL2: MIChrome 20 (USB 3.1), grblHAL (USB-serial)  (M5)       │
│  Task Scheduler: starts WSL at boot and keeps it alive  (Q12)                                  │
│                                                                                                │
│  ┌───────────────────────────── WSL2: Ubuntu 24.04 (systemd) ───────────────────────────────┐ │
│  │ tetera-server.service                                                                     │ │
│  │   HTTP/WS ─┬─ control plane: teta-wot Things (TDs, properties, actions, events)           │ │
│  │            └─ media plane: preview WebSocket, tiles, volume bricks, downloads             │ │
│  │   devices:  camera (virtual | Tucsen) · stage (virtual | grblHAL) · objective · light     │ │
│  │   compute:  CUDA (/usr/lib/wsl/lib) else CPU · Python extension workers (shared memory)   │ │
│  │   disks:    scratch (raw frame logs) · data (datasets in OME-Zarr) on ext4               │ │
│  └───────────────────────────────────────────────────────────────────────────────────────────┘ │
└────────────────────────────────────────────────────────────────────────────────────────────────┘
        ▲ LAN browsers, only with mirrored networking and the service configured to listen (Q11)
```

**What WSL2 changes, compared with OScope:**

- **USB devices** reach WSL2 only through `usbipd-win` (USB/IP). Whether a USB 3 camera keeps up at 289 MB/s that way is unknown. [P1.S0](#stage-1a-groundwork) measures it when the owner is at the instrument (deferred on 2026-11-26). If it falls short, the owner's chosen fallback is a small Windows-side camera bridge ([§13](#13-risks), R1).
- **Disks:** raw data must stay on ext4, inside the WSL virtual disk or on a disk attached with `wsl --mount`. `/mnt/c` and `/mnt/d` go through a network file system that is far too slow (Q14).
- **Memory:** WSL2 gets half of the host's RAM by default, about 7.8 GB on this PC. `.wslconfig` raises it ([§12](#12-installing-the-toolchains)).
- **Power:** `systemctl reboot` restarts only the WSL VM. Rebooting Windows goes through interop (`shutdown.exe`) (Q13).
- **Start-up:** WSL2 starts only when something on Windows starts it. An instrument that must come up without a login needs a Windows task (Q12).
- **Clock:** WSL2's wall clock can drift after the host sleeps. Tetera's own clock is monotonic, and UTC is mapped from it once at start-up, then re-checked.

### 6.2 Layers and crates

A crate depends only on crates in lower layers, plus the few edges within a layer that the table in `xtask` allows (OScope ADR-0005). A test reads `cargo metadata` and names any edge that breaks the rules.

| Layer | Crate | What it holds | From |
|---|---|---|---|
| L0 Foundation | `tetera-core` | Units, geometry (rects, 2D affines), the monotonic clock, IDs, frame and metadata types, the buffer pool's interface, errors. No I/O, no async | P1.02 |
| L1 Compute | `tetera-compute` | CPU and CUDA backends, device buffers, pinned memory, streams, the kernel build, every CUDA kernel and its launch, fused kernels *(unsafe)* | P1.04a |
| | `tetera-log` | The `tracing` set-up: the ring's layer, rolling JSON files, journald. Added by M1's specs: `tetera-core` does no I/O | P1.02 |
| | `tetera-shm` | Named shared-memory segments for frames, for Python workers *(unsafe)* | P2.04a |
| L1 Algorithms | `tetera-imaging` | The stock algorithms, each with a CPU twin here and a CUDA kernel in `tetera-compute`: Bayer, demosaic, dark, flat, CCM, denoise, deconvolution, resize, encode, focus measures, registration | P1.05a |
| L2 Devices | `tetera-hal` | Device traits (`Camera`, `Stage`, `ObjectiveMount`, `Illumination`), capabilities and fakes | P1.09a |
| | `tetera-sim` | The simulated world: the H&E sample, optics, illumination, the virtual camera and the virtual stage | P1.10a |
| | `tetera-grbl` | The grblHAL driver and its protocol fake | P5.02 |
| | `tetera-tucsen` | The TUCam SDK binding and the camera driver *(unsafe)* | P5.03 |
| L2 Data | `tetera-store` | Datasets in OME-Zarr, the scratch frame log, the SQLite index | P1.15b, P1.15c |
| L3 Engines | `tetera-jobs` | The job service | P1.15a |
| | `tetera-pipeline` | The DAG engine, the node registry, the stock node wrappers, GPU residency and fusion | P1.08a |
| | `tetera-ext` | `.tetx` packages, the native loader and the Python worker supervisor *(unsafe)* | P2.01a |
| | `tetera-ext-sdk` | What Rust extension authors build against *(unsafe in generated glue)* | P2.02a |
| L4 Services | `tetera-acquire` | The frame bus, preview, live statistics and the recorder | P1.14a |
| | `tetera-workflows` | Capture, autofocus, scans, calibration, batch processing; the workflow trait that extensions implement | P1.15d |
| L5 Interface | `tetera-api` | teta-wot Things and the media-plane routes. **The only crate that depends on `teta-wot`** | P1.13a |
| L6 Applications | `tetera-server` | The binary: configuration, systemd integration, the web app's static files | P1.13a |
| | `tetera-kit` | The extension kit: new extensions from templates, their packages, and installing them. `cargo xtask ext` runs it | P2.08a |

Beside the layers: `xtask/` (gates, the layering check, `doctor`, licences), `python/tetera-ext/` (the Python SDK, M2), `extensions/` (first-party extensions, M3) and `web/` (the app, M4).

### 6.3 Repository layout

```text
Tetera/
├─ Cargo.toml              workspace: resolver 3, edition 2024, shared lints and dependencies
├─ rust-toolchain.toml     1.98.1, as teta-wot v0.2.0
├─ .cargo/config.toml      mold as the linker; opt-level 2 for dependencies, sim, imaging and compute in dev
├─ .vscode/                launch.json (CodeLLDB), extensions.json, settings.json: shared, from P1.01
├─ crates/tetera-*/        the crates in §6.2; each crate's examples/ folder holds its examples
├─ examples/               a few workspace crates for whole-server demos; examples/vendor/ for vendored JS
├─ extensions/             M3: first-party extensions, each a Rust crate or a Python package, packed as .tetx
├─ python/tetera-ext/      M2: the Python SDK (package `tetera_ext`)
├─ web/                    M4: the Vue 3 app
├─ configs/                tetera.toml, objectives.toml, simulation.toml
├─ packaging/              M5: .deb, the systemd unit, the Windows bootstrap
├─ xtask/                  cargo xtask gate | doctor | ext | licences
└─ docs/                   §11
```

### 6.4 Control plane and media plane

**The control plane** is teta-wot Things. Their OpenAPI document becomes the app's TypeScript types in M4. An action that starts long work returns a job reference at once, and the job service runs it.

| Thing | Holds | From |
|---|---|---|
| `system` | Version, platform (WSL, kernel, distro), GPU, disks, memory, licences | P1.13a |
| `camera` | Mode, exposure, gain, pixel format, binning, ROI, white balance, streaming | P1.13b |
| `stage` | Position, moving, move, jog, stop, home, limits, speed | P1.13b |
| `objective` | The catalogue, which objective is fitted | P1.13b |
| `illumination` | On/off, intensity, colour temperature (simulated, or manual) | P1.13b |
| `simulation` | Samples (choose, load, unload), illumination model, imperfections on demand | P1.13a |
| `preview` | Preview defaults, sessions, and the binary stream | P1.14b |
| `jobs` | Queue, history, progress, cancel | P1.15a |
| `capture` | Single and multiple captures | P1.15d |
| `datasets` | The Gallery: datasets, thumbnails, metadata, delete, export | P1.15d |
| `autofocus` | Autofocus as a job | P1.16b |
| `scan` | Planners, plan preview, start, live progress | P1.17b |
| `calibration` | Per-objective calibration sets, routines, the wizard's steps | P1.18c |
| `pipeline` | The node catalogue, recipes, runs on datasets | P1.08a–e, P1.19 |
| `status` | Each subsystem's health, rolled up into one status | P1.20 |
| `logs` | Records, filters, live tail | P1.20 |
| `power` | Restart the service or WSL; reboot or shut down the host | P1.20 |
| `settings` | System, display defaults, data and scratch locations | P1.20 |
| `extensions` | Installed packages; install, enable, disable, remove | P2.01c |
| `workflows` | The workflow catalogue and runs: extension workflows in M2 (Q62) | P2.06a″ |
| `workspace` | Measurements, annotations, analysis results, reports | P4.10 |

**The media plane** is Tetera's own axum routes, mounted beside the Things through teta-wot's router composition, so they share its security and shutdown:

| Route | Carries |
|---|---|
| `GET /api/v1/preview/stream` (WebSocket) | Binary JPEG frames, and JSON from the client: viewport, ROI, quality, acknowledgements |
| `GET /api/v1/preview/mjpeg` | An MJPEG stream, for plain `<img>` pages and other tools |
| `GET /api/v1/zoom/{artifact}/image.dzi`, `…/image_files/{level}/{col}_{row}.jpg` | Deep-zoom tiles (P3.03a) |
| `GET /api/v1/volume/{artifact}/meta`, `/slice`, `/brick` | Volume metadata, slices and bricks for VTK.js (P3.07a) |
| `GET /api/v1/datasets/{dataset}/files/{path}` | Downloads (P1.19c). No Range support yet |
| `POST /api/v1/upload/{name}` | Uploads: extension packages, images to import |

### 6.5 Frames, the clock and the two streams

**The frame model:**

- `PixelFormat`: `Bayer16 { pattern, significant_bits }`, `Bayer8`, `Mono8/16`, `Rgb8/16`, `Rgba8`, planar `F32`.
- **A frame** is a pooled buffer plus its metadata:
  - its sequence number, and the host time of the exposure's start, end and midpoint;
  - the line time, for a rolling shutter;
  - exposure, gain, mode, binning, ROI and black level;
  - the objective, and the light's state;
  - the stage position at the exposure's midpoint;
  - frames dropped before it.
- **The pool:** pinned host memory when CUDA is present. One full Bayer16 frame is 39.9 MB, so 16 frames is about 640 MB. The size is configurable, since this PC's WSL has little memory.

**One clock.** Every timestamp is Tetera's monotonic clock in nanoseconds, mapped to UTC. Stage positions are kept in a timestamped track, and a frame's position is interpolated at its exposure midpoint.

**The frame bus** fans each frame out to two kinds of subscriber:

```text
camera ─▶ frame pool (Bayer16) ─▶ frame bus ─┬─▶ recorder (lossless) ─▶ scratch frame log ─▶ ingest job ─▶ OME-Zarr dataset
                                             ├─▶ preview (latest wins) ─▶ crop/bin ─▶ fused ISP (GPU) ─▶ JPEG ─▶ WS per client
                                             ├─▶ live statistics (≤ 10 Hz) ─▶ histogram, saturation, profile, focus value
                                             └─▶ workflows: "the first frame exposed after t" (autofocus, scans, calibration)
```

**The raw stream** never leaves Rust, except through an explicit download or export. During acquisition the recorder appends frames to a preallocated, uncompressed frame log on the scratch disk. An ingest job then writes them into the dataset's OME-Zarr store, compressed.

**The preview stream:**

- Each client asks for its viewport size, and an ROI when zoomed in.
- The server crops or bins the raw frame, runs the fused ISP kernel, resizes, encodes JPEG, and sends it.
- Each client has a one-frame mailbox, so a slow client always gets the newest frame.
- **The rate is the camera's, never more.** At full resolution that is 7.24 fps in 16 bits and 14.49 fps in 8 bits. The spec's 30–60 fps needs a binned mode: 53 fps at 2736 × 1824, or 67 fps at 1824 × 1216, in 8 bits.
- **So the live view runs binned, and captures run at full resolution** (D5). A capture or scan switches the camera's mode, takes its frames, and switches back. The switch's cost is measured on the virtual camera in P1.15b, and on the real one in P5.03. The user can still choose any mode by hand.

**Live statistics** come from the raw data, not from the 8-bit preview: per-channel histograms, the saturation mask, line profiles, ROI statistics, a focus value.

### 6.6 Compute

- **Two backends** in `tetera-compute`:
  - `Cpu`, with rayon, and SIMD where it pays;
  - `Cuda`, with `cudarc`. The driver, cuFFT and NVRTC are loaded at run time. Under WSL2 they come from `/usr/lib/wsl/lib`.
- **Kernels** are CUDA C, compiled by `build.rs` to a fat binary, machine code for each major GPU architecture and PTX for newer ones, when the `cuda` feature is on and `nvcc` is found; without `nvcc`, by NVRTC at run time ([ADR-0010](adr/0010-building-and-loading-cuda-kernels-under-wsl2.md)).
- **GPU first:** each node runs on CUDA when there is a GPU, and on the CPU otherwise, or when the build has no CUDA.
- **Every kernel has a CPU twin.** Equivalence tests compare them within a stated tolerance.
- **Data stays on the GPU** between consecutive CUDA nodes, and is copied back only at the boundaries.
- **Fused kernels** (D7) do the live chain in one pass. The unfused nodes stay the reference.
- **The GPU is shared** by the simulator, the preview and compute jobs. This PC's laptop GPU has 8 GB, so each user has a VRAM budget.

### 6.7 Processing pipeline and the stock nodes

- **A recipe** is a DAG of nodes with typed ports, written as JSON with a schema.
- **Two ways to run one:**
  - **per frame,** on the live stream, where a node must keep up with the camera;
  - **in batch,** on a dataset, as a compute job, tiled when the data is large.
- **The registry** holds the stock nodes in M1, then extension nodes from M2. Each node declares its ports, its parameters (as JSON Schema), its backends, and whether it can fuse.

**Stock nodes, in M1:**

| Node | Method *(proposed; spec-first phases cite the literature)* | Phase |
|---|---|---|
| Bayer split | RGGB into R, G1, G2 and B planes | P1.05a |
| Demosaic | Bilinear, and Malvar–He–Cutler | P1.05a |
| Raw → JPEG / MJPEG | SIMD JPEG encoding on the CPU; nvJPEG on the GPU if WSL2 has it (checked in P1.04a) | P1.05b |
| Dark-field subtraction | Subtract a master dark frame, matched by exposure and gain | P1.06a |
| Flat-field correction | Divide by a normalised master flat, dark-subtracted | P1.06a |
| Colour-correction matrix | White-balance gains, then a 3 × 3 matrix to linear sRGB, then gamma | P1.06a |
| Denoise | Temporal averaging of N frames; a spatial edge-preserving filter (bilateral, or non-local means) | P1.07a |
| Deconvolution with a PSF | Richardson–Lucy, FFT-based, with a theoretical widefield PSF from the objective's NA and wavelength, or a measured PSF | P1.07b, P1.07c |
| Glue | Crop, bin, resize, display transform (levels, gamma), statistics | P1.05b–P1.08a |

### 6.8 Hardware abstraction

| Trait | Real (M5) | Virtual (M1) |
|---|---|---|
| `Camera` | `tetera-tucsen`: MIChrome 20 over the TUCam Linux SDK | `VirtualCamera`: MIChrome 20's modes, rates, Bayer layout and noise, on the GPU |
| `Stage` | `tetera-grbl`: grblHAL over serial | `VirtualStage`: grblHAL-like motion, timing, limits, homing, faults on demand |
| `ObjectiveMount` | Manual: the user says which objective is fitted | The same, with the simulator's optics following it |
| `Illumination` | Manual, unless the owner names a controller (Q25) | `VirtualIllumination`: intensity, colour temperature, uneven field |

- **Capabilities are reported, not assumed:** modes, rates, triggers, binning, limits.
- **The camera trait doesn't assume the driver is in-process.** If USB forwarding into WSL2 can't keep up, a camera bridge on Windows implements it over shared memory or a socket. That is the owner's chosen fallback (R1), so P1.09 designs the trait for it from the start.

### 6.9 Simulation

GPU-first, with a bit-exact CPU reference on each backend, and the two backends agreeing within a stated tolerance (OScope ADR-0062).

- **The H&E sample** (P1.11):
  - procedural tissue: nuclei (haematoxylin) and stroma and cytoplasm (eosin), with glands, vessels and fat;
  - a section 3–5 µm thick, with optional tilt and folds, so z-scans and depth from focus have depth to find;
  - a coverslip-sized slide, made on demand as tiles, cached at several levels of detail;
  - deterministic from a seed.
- **Calibration targets** (P1.18, Q26): a blank field, for flats; a stage micrometer grid, for pixel size and rotation; a colour chart, for the CCM.
- **Optics** (P1.12a):
  - the objective's magnification and NA;
  - defocus blur from the distance to the sample's depth;
  - vignetting;
  - motion blur while the stage moves during an exposure;
  - the camera's mounting angle, which calibration then recovers.
- **Simulated illumination** (P1.12a): intensity, colour temperature, and a field that is uneven by a configurable amount, so flat-field correction has something to correct.
- **The virtual camera** (P1.12b, P1.12c):
  - the MIChrome 20's three modes and their rates;
  - RGGB Bayer;
  - shot, read and dark noise, black level, gain;
  - 12 significant bits in 16-bit words;
  - optionally, the SDK's own processing, to mimic the real raw (Q27).
- **The virtual stage** (P1.10b): grblHAL-like states (Idle, Jog, Run, Home, Alarm), acceleration, limits, report latency, and faults on demand. From P3.02e, backlash and a small random error on each move, while it reports where it was sent.
- **The section's surface** (P3.05a): its tilt and a gentle bow, seen by the camera, each pixel blurred by its own distance to focus.

### 6.10 Jobs and workflows

- **The job service** (P1.15a) queues hardware jobs one at a time, and runs compute jobs on a pool. Every job has progress, a log, cancel, and a history in SQLite.
- **Stock workflows (M1):**
  - **capture:** single and multiple;
  - **scanning:** an XY snake scan and a z-scan, stop and go;
  - **autofocus:** coarse to fine, on a focus measure;
  - **calibration:** dark, flat, pixel size and rotation, CCM, per objective.
- **The workflow trait** (P2.06a, P2.06b) lets extensions add workflows. They reach the instrument only through an API that limits what they can do: move, capture, autofocus, run a pipeline, write a dataset.
- **Extension workflows (M3):** raster scan, position scan, tiled z-stack, histo scan; and stitching, deep zoom, depth from focus and volumes, which read a saved dataset.
- **Compute workflows (P3.02a):** a workflow that doesn't move the microscope runs as a compute job, beside the hardware jobs. It can read datasets and make artifacts.

### 6.11 Data on disk

```text
/var/lib/tetera/            (development: ./.tetera/)
├─ tetera.db                SQLite: datasets index, jobs history, calibration sets
├─ datasets/<id>/           one dataset: OME-Zarr arrays, metadata.json, thumbnails, results/
├─ calibration/<objective>/ master darks and flats, CCM, pixel size
├─ extensions/              installed packages and their Python environments
└─ logs/                    rolling JSON log files
/var/lib/tetera-scratch/    raw frame logs, caches; on ext4, ideally its own disk (Q14)
```

- **A dataset** is one capture, multi-capture or scan, with its positions, settings, objective and calibration recorded.
- **Results** derived from a dataset are kept beside it, with their provenance: the recipe, its version, and its inputs.
- **The Gallery** groups datasets into projects, or shows them flat with tags (Q37).

### 6.12 Extensions

- **A package** is a `.tetx` zip (Q30): `manifest.toml` (id, version, the SDK version it needs, kind, entry points, permissions), its payload (a Linux `.so`, or a Python package with a lock file), and its licences.
- **Rust extensions** (P2.02a–P2.02c): in-process `cdylib`s behind a versioned C ABI. The SDK's macros generate the glue. A panic is caught at the boundary, and a version mismatch is refused at install.
- **GPU access for Rust extensions** (P2.03b, P2.03c): the SDK gives an extension a handle to the host's CUDA context and stream. The extension can allocate device buffers, load its own PTX, and receive frames already on the GPU.
- **Python extensions** (P2.04a–P2.04e): one worker process each, with its own uv environment. Messages go over a socket, and frames through shared memory as NumPy arrays. Workers are supervised and restarted, and calls time out.
- **Extension points:**

  | Point | What it adds | Phase |
  |---|---|---|
  | Processing node | A node in the registry, usable in any recipe, live or batch | P2.03a, P2.03b, P2.03c, P2.05 |
  | Workflow | A workflow in the catalogue, run as a job | P2.06a, P2.06a′, P2.06a″, P2.06b, P2.06b′ |
  | Artifact | An output of a known kind (image, pyramid, volume, table, annotations, report section), which the host stores and serves | P2.07a, P2.07a′, P2.07a″ |
  | UI panel | A panel described as data (JSON Schema forms, actions, results), which the app renders | P2.07b, P2.07b′ |

- **First-party extensions** (M3) live in `extensions/rust/` and `extensions/python/` (Q67). They are built and packed like a third party's, using only the public SDK.
- **The extension API 1.1** (P3.02a, Q69): new calls and new kinds of artifact are data, sent through ABI 1's own functions, so ABI 1 doesn't change. An extension that uses them asks for `^1.1`.

### 6.13 The frontend (M4)

- **Stack:** Vue 3, TypeScript, Vite, pinia, vue-router (hash routing), reka-ui, `@material-symbols/svg-300`, vue-i18n, VTK.js, OpenSeadragon for deep zoom, `openapi-typescript` and `openapi-fetch` for the typed client.
- **The look:** OScope's look, with the tokens written fresh from its descriptions (OScope's ADR-0041 and `look.md`):
  - light, dark and system themes;
  - nine accents, magenta (`#ce2283`) by default;
  - compact density;
  - the rail → control pane → view layout.
- **The navRail:** Control and Live View · Scan workflow · Gallery · Workspace, at the top. Settings · Logging · About · Power, then the Status Indicator, at the bottom.
- **The live view:** frames decoded in a worker, drawn with WebGL or a canvas. The overlays (crosshair, ROI, histogram, saturation, profile) come from the server's live statistics.
- **Tests:**
  - Vitest for units;
  - Playwright for end-to-end, each spec with its own server and a `// Covers:` line naming the features it covers;
  - axe for accessibility;
  - a small set of screenshot baselines (Q49).

### 6.14 Status, logging and power

- **Logging:** `tracing`, into three places:
  - an in-memory ring, which the `logs` Thing serves and tails;
  - rolling JSON files;
  - journald, under systemd.

  `tracing` has no *critical* level. A `critical = true` field marks a critical record, and the API reports it as `critical`.
- **Status:** each subsystem reports its health: camera, stage, GPU, disk space, scratch, jobs, extensions and WSL. The Status Indicator shows the roll-up: OK, Degraded or Fault.
- **Power** (Q13):
  - *restart the service:* `systemctl restart tetera`, allowed by a polkit rule for the service's account;
  - *restart WSL:* through the Windows task;
  - *reboot* and *shut down:* the Windows host, through interop.

  Each action is confirmed in the app, logged, and has a dry run that tests use.

### 6.15 Performance budgets *(proposed; measured in M1, the extensions' in M2, M3's paths in M3, tuned in M5)*

| What | Budget |
|---|---|
| Virtual camera, full frame, GPU | ≤ 40 ms a frame, still or jogging |
| Virtual camera, full frame, CPU fallback | ≤ 400 ms a frame; tests use a scaled-down sensor |
| Fused ISP, 20 MP to a 1920 × 1280 preview, GPU | ≤ 10 ms |
| JPEG, 1920 × 1280, quality 80 | ≤ 10 ms |
| Preview, exposure end to the browser's paint, localhost | ≤ 100 ms at the camera's rate |
| Live view rate | The camera's rate: 14.49 fps at full resolution in 8 bits, ≥ 30 fps in a binned mode |
| Recorder, sustained to scratch | ≥ 289 MB/s (the camera), aiming for 580 MB/s of headroom |
| Autofocus at 10×, simulated | ≤ 5 s |
| A Rust extension's node, its call alone | ≤ 0.1 ms on the CPU, ≤ 0.5 ms on the GPU |
| A Rust extension's node beyond its work, full frame in 8 bits, CPU | ≤ 20 ms |
| To Python and back, in 8 bits | ≤ 3 ms at 1920 × 1280, ≤ 20 ms at full frame |
| Live view through a Rust and a Python node, 1920 × 1280, binned 2 × 2 | ≥ 20 fps |
| Stitching, tiles of 5,472 × 3,648, each read through `raw-to-colour` | ≥ 0.30 tiles a second: a 10 × 10 scan in 5.6 min |
| A deep-zoom tile, as a median | ≤ 10 ms the first time, ≤ 1 ms kept |
| Depth from focus on 21 full frames, from reading to keeping | ≤ 15 s on the GPU, ≤ 30 s on the CPU |
| Nuclei found in a full frame at 20×, a batch through `raw-to-colour` | ≤ 20 s |
| A brick of 512³ colour voxels, the round trip | ≤ 1 s |

## 7. How phases work

**IDs and branches.** Phase P1.07 is milestone 1's seventh phase:

- the branch is `m1/p1.07-denoise-deconvolution`, and the PR title `P1.07: Denoise and deconvolution`;
- an upstream `teta-wot` phase is `U01` on `u/u01-short-name`, in `../teta-wot`.

**Order.** One phase at a time, in the order of [§9](#9-milestones-and-phases). Each starts from an up-to-date `main`, after the previous one is merged.

**Size: estimates, not budgets.**

- Before the code, an estimate in five parts goes into the change log, in a commit of its own: **code, tests, examples, docs-as-code (READMEs, schemas), and glue**. Doc comments and blank lines count.
- **The target is at most 1,500 hand-written lines a phase** (Q4, confirmed). An estimate over 2,000 goes to the owner first, who decides whether to split it.
- The notes report the measured size against the estimate.

**Every pull request contains:**

- the code and its tests;
- **examples**, each with a README saying how to try it, and a `--smoke` mode that the gates run;
- **implementation notes**, `docs/mN/notes/PN.NN-short-name.md`, from the template;
- **new ADRs**, marked *Accepted*, since approving the PR accepts them, with their rows in the ADR index;
- **its manual test**: a checklist entry in `docs/mN/manual-tests.md`, saying how to try the phase by hand, with what to expect. The agent runs it and records the result in the notes. The owner runs each checkpoint's demo script (Q43);
- the phase marked *In review* in §9's table. The next phase's PR marks it *Done*;
- the gate's summary, pasted into the PR's description.

**Approval.** The owner reviews and approves every PR before it is merged *(proposed, Q40)*. Nothing is pushed to `main`, and no tag is created, without the owner's word.

**Spec-first phases** open their notes with a behaviour spec and its literature before any code: P1.07a, P1.07b, P1.11, P1.16a, P1.18a, P3.02, P3.06, P3.08 and P3.09.

**Checkpoints.** Each stage that ends in a checkpoint has a demo script in its last phase's notes, and runs the checkpoint gate (G2).

**Definition of Done** (the PR template, from P1.01):

- [ ] The scope matches the phase spec; any deviation is explained in the notes.
- [ ] The phase gate (G1) passed on the commit merged. G1c and G1p passed if the change reaches CUDA or Python.
- [ ] Tests cover the new behaviour. Anything that detects or supervises was broken once on purpose.
- [ ] Each example runs from a clean checkout as its README says.
- [ ] The notes, ADRs and manual test are written, and the indexes updated.
- [ ] Clean room: nothing copied or ported from OScope or any other codebase. The ideas taken are named in the notes.
- [ ] New dependencies' licences are checked, and each version is at least two weeks old.
- [ ] The measured size is reported against the estimate.

## 8. Local CI gates

Every gate runs on the local machine, in WSL, through `cargo xtask gate <level>`. No gate runs on GitHub. Each run writes `target/gates/<time>/summary.md`: what ran, why the change reached it, and how long it took.

| Gate | When | Target time (warm) | Runs |
|---|---|---|---|
| **G0 quick** | Before each commit, by hand or by an optional pre-commit hook | ≤ 90 s | `cargo fmt --check`; `clippy -D warnings` on the changed packages; the changed packages' unit tests; the layering check. From M4, ESLint and the type check on changed web files |
| **G1 phase** | Before opening the PR, and after review fixes | ≤ 10 min | G0, plus everything the change reaches: the tests of the changed packages and those that depend on them, with doc tests; the examples' `--smoke` runs among them; `rustdoc -D warnings`; `cargo deny`. **Stress:** the reached suites 3 times, side by side, 2 CPUs each. From M4: the related Vitest tests, the end-to-end specs whose `Covers:` the change reaches, the app's build, and the npm licence and advisory checks |
| **G1c CUDA** | When the change reaches a crate with CUDA code | ≤ 5 min | `TETERA_CUDA=1`: the CPU/CUDA twin tests and the CUDA examples of the reached packages |
| **G1p Python** | When the change reaches `python/` or the Python runtime (M2 on) | ≤ 5 min | `TETERA_PYTHON=1`: the Python SDK's tests and the Python extension tests |
| **G2 checkpoint** | At a stage's checkpoint phase, and when the toolchain, lock file, `.cargo/` or the gate's own code changes | ≤ 30 min | Everything, on a **fresh clone** of the commit: every suite, every example's smoke run, CUDA and Python. `cargo mutants` on the stage's detection and supervision code. From M4, every end-to-end spec |
| **G3 milestone** | At each milestone's last phase | ≤ 60 min, plus the soak | G2, plus: the performance budgets (§6.15) measured and recorded; a one-hour soak; the licence report; a release build. From M4: the workflow tests, axe, and the screenshot baselines |

G3's budgets and soak are `cargo xtask perf`, which writes the milestone's baseline in `docs/performance/`, and `cargo xtask soak --hours 1` (P1.21, [docs/performance](performance/README.md)).

**How "reached" is computed:** the files changed since the merge base with `origin/main`, the workspace packages holding them, and every package that depends on those (from `cargo metadata`). A change to the workspace manifest, the lock file, the toolchain, `.cargo/` or `xtask/` reaches everything.

**Keeping the gates quick on this PC:**

- the `mold` linker;
- `opt-level = 2` for dependencies, the simulator, imaging and compute in dev builds;
- few example binaries;
- `CARGO_BUILD_JOBS` capped by `doctor` from the memory WSL has;
- `cargo xtask doctor` checks free disk (≥ 40 GB) and memory before G2 and G3;
- `cargo clean` between milestones, with the owner's word.

## 9. Milestones and phases

The tables give each phase's scope. The detailed specs (goal, scope, example, done when, tests, first estimate) are written per milestone: M1's right after this plan is approved, and each later milestone's as the previous one nears its end.

### Milestone 1: backend core

**At its close** (P1.21, 2026-11-30): [the performance baseline](performance/m1-baseline.md), and [the retrospective](m1/retrospective.md), with what M2 and later inherit. The owner's checkpoints passed on 2026-11-30: Checkpoints A, B and C from the installed service, P1.19c's OME-TIFF in Fiji, and P1.20c's four power actions for real ([notes](m1/notes/P1.21-milestone-1-close.md#the-owners-checkpoints)).

#### Stage 1A: Groundwork

| ID | Phase | Scope | Try it | ADRs |
|---|---|---|---|---|
| P1.S0 | WSL2 hardware spike (**deferred**) | Deferred by the owner on 2026-11-26, until the instrument and the TUCam Linux SDK are at hand; a USB 3 SSD stand-in and a Windows-to-WSL link probe can run earlier. Docs and probe programs: attach the MIChrome 20 and the grblHAL controller to WSL2 with usbipd-win; the TUCam Linux SDK under Ubuntu 24.04; sustained frame rate and MB/s; serial round trips; ext4 write rate. Writes `docs/hardware.md`, with OScope's measured facts carried over in our own words. If USB forwarding falls short, it sketches the Windows camera bridge for P1.09 to design for | The probes' READMEs | 0018 (input) |
| P1.01 | Workspace and gates | Cargo workspace, toolchain pin, lints, the layering check, `cargo xtask gate` G0/G1/G2 and `doctor`, `cargo-deny`, `.gitattributes`, the PR template, shared VS Code settings in `.vscode/` (CodeLLDB debug configurations for the server, an example and a crate's tests; the recommended extensions for Remote-WSL; rust-analyzer running clippy), docs skeleton and templates, `CLAUDE.md`, the toolchain guide (§12), `tetera.md` moved to `docs/goal.md` | `cargo xtask doctor`; `cargo xtask gate quick`; an example debugged from VS Code over Remote-WSL | 0001–0005 |
| P1.02 | Core types and logging | Units, geometry, the clock, IDs, errors; logging set-up (ring, files, journald, the critical marker) | `ex-core-tour` | 0006, 0007 |
| P1.03 | The frame model | `PixelFormat`, `FrameMeta`, the buffer pool (pinned when CUDA is present), shared frames | `ex-frame-pool` | 0008 |

#### Stage 1B: Compute and the stock nodes

| ID | Phase | Scope | Try it | ADRs |
|---|---|---|---|---|
| P1.04a | Compute backends | CPU and CUDA backends, run-time detection and the CPU fallback, device buffers and streams, pinned memory; what WSL2's CUDA offers: pinned memory, cuFFT, NVRTC, nvJPEG | `ex-compute-info` | 0009 |
| P1.04b | Kernels and the twin harness | The PTX build and module loading, the twin-test harness, a scale-and-offset kernel pair, VRAM budgets | `ex-twin-scale` | 0010 |
| P1.05a | Bayer and demosaic | Bayer split, bilinear and Malvar–He–Cutler demosaic; CPU and CUDA | `ex-demosaic`: a synthetic Bayer frame demosaicked, on each backend | — |
| P1.05b | Binning, resize, display transform and JPEG | Binning, resize, levels and gamma, raw → JPEG/MJPEG; CPU and CUDA | `ex-demosaic`, to JPEG | — |
| P1.06a | Dark, flat and colour | Dark subtraction, flat field, white balance and CCM, gamma; the unfused chain on each backend | `ex-isp`: each stage's time, CPU against GPU | — |
| P1.06b | The fused kernel | The fused ISP kernel and its equivalence with the unfused chain | `ex-isp`: fused against unfused | 0011 |
| P1.07a | Denoise *(spec-first)* | Temporal averaging, an edge-preserving spatial filter; CPU and CUDA | `ex-denoise`: PSNR before and after | — |
| P1.07b | PSFs and Richardson–Lucy *(spec-first)* | Theoretical and measured PSFs; Richardson–Lucy, 2D and 3D, on the CPU | `ex-deconvolve`, against a blurred ground truth | — |
| P1.07c | Richardson–Lucy on the GPU | Richardson–Lucy on cuFFT, matching the CPU | `ex-deconvolve` on the GPU | — |
| P1.08a | The pipeline model | DAG, typed ports, JSON recipes and their schema, validation, the registry, the CPU executor | `ex-recipe`: a recipe validated and run on a frame | 0012 |
| P1.08b | The raw path's nodes | An encoded image as a port type; the raw path's nodes, from binning to JPEG; the live chain as a recipe | `ex-recipe`: the live chain, node by node | — |
| P1.08c | GPU residency and fusion | Data kept on the GPU between CUDA nodes, copies counted; the fusion pass | `ex-recipe` on the GPU, fused | — |
| P1.08d | Denoise and deconvolution nodes, and live runs | Temporal averaging, the bilateral filter and Richardson–Lucy as nodes; live runs, the latest frame kept | `ex-recipe`, live | — |
| P1.08e | Batch runs and tiling | Runs over a list of inputs; tiles with halos | `ex-recipe` over a folder, tiled | — |

#### Stage 1C: Hardware abstraction and simulation (ends with Checkpoint A)

| ID | Phase | Scope | Try it | ADRs |
|---|---|---|---|---|
| P1.09a | The camera | `Camera`, its capabilities and configuration, the fake camera, the camera's contract suite | `ex-hal-fakes`: the fake camera | 0013 |
| P1.09b | The stage, the objectives and the light | `Stage`, `ObjectiveMount`, `Illumination`, the fake stage, the stage's contract suite; the objective catalogue | `ex-hal-fakes`: the fake stage too | — |
| P1.10a | The simulated clock and motion profiles | The simulated clock (real, stepped, faster); trapezoidal motion profiles within each axis's limits, and feed holds | `ex-sim-clock`: the clock, and a move's profile | 0014 |
| P1.10b | The virtual stage | `VirtualStage` with grblHAL-like motion, states, limits, homing, reports with latency, faults | `ex-virtual-stage`: a move's timeline | — |
| P1.11a | The H&E sample, on the CPU *(spec-first)* | Procedural, 3D, deterministic H&E: the section, its tissue and its stains; colour by absorbance; regions rendered at any sampling; the CPU twin | `ex-he-sample`: regions at several magnifications, as PNGs | 0015 |
| P1.11b | The H&E sample on the GPU, and its tiles *(spec-first)* | The model in a CUDA kernel; tiles on demand, levels of detail, half precision, the cache | `ex-he-sample` on each backend, timed | — |
| P1.12a | Optics and light: the field the sensor sees | The field of view and mounting angle; defocus by depth group, diffraction, vignetting; simulated illumination; the field from the tile cache on the GPU, and its CPU twin | `ex-virtual-optics`: the field through focus, under two lights | 0016 |
| P1.12b | The sensor and motion | RGGB, quantum efficiency, shot, read and dark noise, black level, gain, bit depths; the stage's path during the exposure, the rolling shutter; binned modes, on both backends | `ex-virtual-sensor`: raw frames still and moving | — |
| P1.12c | The virtual camera | `VirtualCamera` with MIChrome 20's modes and rates, timed on the clock; the SDK's processing as an option. **Checkpoint A:** the virtual instrument renders H&E live, on the GPU | `ex-virtual-camera`: frames while the stage moves | — |

#### Stage 1D: The live instrument over HTTP (ends with Checkpoint B)

| ID | Phase | Scope | Try it | ADRs |
|---|---|---|---|---|
| P1.13a | The server, configuration and systemd | `tetera-server` on teta-wot v0.2.0; configuration; data roots; the systemd unit in WSL; the `system` and `simulation` Things | `curl` and teta-wot's `/docs` | 0017, 0018 |
| P1.13b | The device Things | Things for the camera, stage, objective and illumination | `curl` for each Thing, a move and its timing | — |
| P1.14a | The frame bus and the preview pipeline | Frame bus (lossless and latest-wins subscribers); preview sessions: crop or bin, the fused ISP on the GPU, JPEG; live statistics; no network yet | `ex-preview-pipeline` | — |
| P1.14b | The preview stream | The binary WebSocket with acknowledgements and slow links; the `preview` Thing; the camera's stream into the frame bus | `ex-preview-stream`: a quick client and a slow one | 0019 |
| P1.14c | MJPEG and the live-view page | MJPEG; the live statistics on the `preview` Thing. **Checkpoint B:** live H&E in a browser while jogging | `ex-live-view`: one plain HTML page | — |
| P1.15a | The job service | Jobs, the hardware queue and the compute pool, cancel, the SQLite history; the `jobs` Thing | `ex-jobs` | 0020 |
| P1.15b | The dataset store | Projects and datasets in OME-Zarr with the SQLite index; metadata and thumbnails | `ex-datasets`: a dataset written, read back, and one abandoned | 0021 |
| P1.15c | The recorder and ingest | The scratch recorder, a lossless subscriber of the frame bus; ingest into a dataset as a compute job | `ex-recorder`: the camera at its full rate onto disk | — |
| P1.15d | Capture and its Things | Single and multiple capture, switching the camera from its binned live mode to full resolution and back; the `capture` and `datasets` Things | `ex-capture`: a burst, then the dataset on disk | —

#### Stage 1E: Workflows (ends with Checkpoint C)

| ID | Phase | Scope | Try it | ADRs |
|---|---|---|---|---|
| P1.16a | Focus measures and the search *(spec-first)* | Focus measures; coarse-to-fine search against backlash | `ex-focus-search` on synthetic curves | — |
| P1.16b | Autofocus on the instrument | Frames after the stage stops; a job; the `autofocus` Thing | `ex-autofocus` at 5× and 50× | — |
| P1.17a | Scan planning and the stop-and-go engine | Planners (XY snake, z-scan), the plan's time, the stop-and-go engine, positions in the metadata, a dataset of tiles | `ex-scan`: a 5 × 5 snake | 0022 |
| P1.17b | z-stacks and the `scan` Thing | z-stacks as 3D arrays; the `scan` Thing, pause and resume | `ex-scan`: a 21-plane z-scan | — |
| P1.18a | Calibration targets and the simulator's truths *(spec-first)* | A stage micrometer and a colour chart in the simulator; the sensor's fixed pattern and crosstalk, each objective's true magnification, the camera's rotation | `ex-calibration-targets` | 0023 |
| P1.18b | The calibration routines | Master dark and flat; pixel size and rotation from moves; white balance and the CCM from a colour chart | `ex-calibrate` | — |
| P1.18c | Calibration sets, the ISP and the `calibration` Thing | Per-objective sets, applied by the ISP; the `calibration` Thing. **Checkpoint C:** calibrate, autofocus, scan | `ex-calibrate` through the Thing | — |

#### Stage 1F: Running an instrument (ends with Milestone 1)

| ID | Phase | Scope | Try it | ADRs |
|---|---|---|---|---|
| P1.19a | Results and their provenance | Recipes on datasets as compute jobs, tiled on the GPU; colour images in datasets; results beside their dataset, with their provenance and its hash; reuse | `ex-batch`: denoise and CCM over a scan, tiled and whole | — |
| P1.19b | The `pipeline` Thing | Recipes saved, read, changed and deleted; the node catalogue; runs on datasets as jobs; a dataset's results | `ex-batch` over HTTP | — |
| P1.19c | Exports | OME-TIFF with its OME-XML, BigTIFF beyond 4 GB; PNG and TIFF of an image; exports from the `datasets` Thing, and their download | `ex-batch`, then an export to OME-TIFF | — |
| P1.20a | Status | Each subsystem's health with its reasons, the roll-up and its event; a camera stall the simulator injects | `ex-system`: the health, a fault and its roll-up | — |
| P1.20b | Logs and settings | `logs` (ring, search, tail, files); `settings` in TOML with a version, the log level at once | `ex-system`: a log tail, a setting kept across a restart | — |
| P1.20c | Power | `power`: four actions, two steps, a dry run; WSL semantics | `ex-system`: a dry-run reboot | 0024 |
| P1.21 | Milestone 1 close | Performance baseline against §6.15; G3; a one-hour soak; the manual-test run; the retrospective | The demo script | — |

### Milestone 2: extensions

Split along their seams before they start (Q53), each under 2,000 lines at ×1.3. The specs are in [`m2/phases.md`](m2/phases.md).

| ID | Phase | Scope | Try it | ADRs |
|---|---|---|---|---|
| P2.00 | The status while a job holds the camera | The camera's health knows when a hardware job holds it (M1's retrospective) | A soak with no camera Fault | — |
| P2.01a | Packages: the manifest and the reader | `tetera-ext`; the `.tetx` manifest, the extension API's version, a guarded reader | A hostile package refused | 0025 |
| P2.01b | Installed extensions | On disk; install, enable, disable, remove, at the next start; the load plan | Install, start again, remove | — |
| P2.01c | The `extensions` Thing | The Thing; the upload route; the status | Install a package with `curl` | — |
| P2.02a | The C ABI, the loader and the description | `tetera-ext-sdk`'s ABI 1: tables, values, ownership, panics caught; the loader; the SDK's glue | `ext-hello` loaded | 0026 |
| P2.02b | Calls across the boundary: values and outputs | Steps prepared, run and released; inputs lent, outputs the host's; panics in a step | `ext-hello`'s step run | — |
| P2.02c | The SDK's node trait, and `ext-invert` | Safe traits, `export!`, parameters, `run_in_memory`, ABI compatibility tests | `ext-invert`, a Rust node extension | — |
| P2.03a | Extension nodes in the registry and in recipes | Owned names; one registry, shared; the node adapter; the catalogue | `ext-invert` in a live recipe | — |
| P2.03b | The GPU through the host's table | The context, the stream, buffers under a budget, the extension's kernels from bytes, the `gpu` permission | A fixture's kernel on the host's GPU | 0027 |
| P2.03c | Extension nodes on the GPU | Device values across the boundary; backends; `ext-invert`'s kernel | `ext-invert` on the GPU, live | — |
| P2.04a | Shared memory, and the gate's Python step | `tetera-shm`; segments as NumPy arrays, `tetera_ext`'s first part; G1p | A frame changed by Python in place | 0028 |
| P2.04b | The worker's protocol | The messages over a socket pair; values in segments | A frame to Python and back | — |
| P2.04c | Python nodes and the worker | `@node`, its schema from type hints; the worker, its nodes checked and run | A Python function as a node | — |
| P2.04d | Environments at install | uv environments at install; its nodes kept | `ext-py-threshold`, a Python node | — |
| P2.04e | The worker's supervision | Start, ping and call time-outs; restarts; idle stops; the status | A worker that crashes mid-call | — |
| P2.05 | Python nodes in recipes | Python nodes in live and batch recipes, mixed with Rust; segments reused; transfer costs measured | A mixed recipe, live | — |
| P2.06a | Workflow extensions in Rust | The instrument's calls, as data; the SDK's workflow trait; checked, run and cancelled | A workflow on a pretend instrument | — |
| P2.06a′ | The instrument for workflows | The calls on the real instrument; a cancel heard mid-move and mid-snap; the camera put back | The test workflow on the simulator | — |
| P2.06a″ | The `workflows` Thing, and `ext-spiral-scan` | Workflows as hardware jobs; the `workflows` Thing | `ext-spiral-scan`, run and cancelled | — |
| P2.06b | Workflow extensions in Python | The worker's instrument calls; `@workflow`; cancel | `ext-py-spiral-scan`, on a pretend instrument | — |
| P2.06b′ | Python workflows looked after | Pings; a run that goes on stopped with its worker | `ext-py-spiral-scan`, over the web | — |
| P2.07a | Artifacts | Image, pyramid, volume, table, annotations, report section: checked, stored, served | Each kind beside a dataset | 0030 |
| P2.07a′ | Artifacts from Rust extensions | Written by a node or a workflow, and kept with what it made | A test extension's table and annotations | — |
| P2.07a″ | Artifacts from Python extensions | The same from Python, through messages and shared memory | The regions from a Python node | — |
| P2.07b | UI panels as data | Panels as JSON Schema forms, actions and result views, checked and served, for M4 | A sample's panel | — |
| P2.07b′ | A panel's actions | Run by the server, with the form's values; `ext-regions` | `ext-regions`'s panel | — |
| P2.08a | The developer kit | `cargo xtask ext new / pack`; Rust and Python templates | Make and pack an extension from the template | — |
| P2.08a′ | The developer kit's install, and the guide | `cargo xtask ext install`; the extension guide | Install an extension, and run its node live | — |
| P2.08b | Milestone 2 close | The extension paths' budgets; the soak with extensions; ABI 1 frozen; G3; the retrospective; the milestone's demo | The milestone's demo | — |

### Milestone 3: extension nodes and workflows

All are first-party extensions in `extensions/`, built only on the public SDK. Split along their seams before they start (Q63), each under 2,000 lines at ×1.3. The specs are in [`m3/phases.md`](m3/phases.md).

| ID | Phase | Language | Scope | ADRs |
|---|---|---|---|---|
| P3.01 | Colour spaces | Rust (CPU + CUDA) | sRGB → XYZ → CIELAB, with ΔE; the smallest extension end to end | — |
| P3.02a | Workflows that read datasets | Host | Two calls to read a dataset; compute workflows; the extension API 1.1 | — |
| P3.02a′ | Workflows that read datasets, in Python | Host | The same two calls, and compute workflows, in Python | — |
| P3.02b | Calibrated frames, and the camera's geometry | Host | Dark and flat in a workflow's recipes; `raw-to-colour`; pixel size and rotation for workflows | — |
| P3.02c | Stitching: each pair's shift *(spec-first)* | Rust | Phase correlation between neighbours, to a fraction of a pixel, and how sure each shift is | 0031 |
| P3.02c′ | Stitching: the solve *(spec-first)* | Rust | Where each tile lies, from every pair's shift, robust to a wrong one | 0031 |
| P3.02d | Large pictures as artifacts | Host | Pyramids written by regions, out of memory, with their smaller levels | — |
| P3.02e | The stitch workflow | Rust | The simulated stage's errors; blending; the mosaic as a pyramid; checked against the simulator's truth | 0031 |
| P3.03a | Deep-zoom tiles | Host | The DZI route, its caches, a viewer page | 0032 |
| P3.03b | 2D deep zoom | Rust | Any picture to a pyramid; DZI export | — |
| P3.04 | Raster and position scans | Rust | Raster (one direction) and position-list scans; frames written behind the scan | — |
| P3.05a | The section's surface, seen *(spec-first)* | Host | Tilt and bow drawn per pixel; the ground truth over HTTP | — |
| P3.05b | Tiled z-stack | Rust | Autofocus with options; a z-stack at each tile, with focus tracking | — |
| P3.06a | Depth from focus *(spec-first)* | Rust | Focus measures, a depth map, an all-in-focus image; checked against the sample's ground truth | — |
| P3.06b | Depth from focus on the GPU | Rust (CUDA) | The GPU lent to workflows; the kernels | — |
| P3.07a | Volumes for the browser | Host | Colour volumes written by planes, their levels; meta, slices and bricks | 0033 |
| P3.07b | 3D volume | Rust | A stack to a volume, in colour or absorbance | — |
| P3.08 | Object recognition *(spec-first)* | Python | Nuclei and cell detection on H&E; annotations and a table as artifacts (Q33, Q65) | — |
| P3.09a | Histo scan: the overview, the tissue and the focus map *(spec-first)* | Rust | Binning for workflows; a binned overview; tissue and regions; a focus map | — |
| P3.09b | The histo scan | Rust | Tiles over tissue at the map's focus, stitched, deep zoom. **Checkpoint D** | — |
| P3.10 | Milestone 3 close | — | The extension paths' performance; G3; the retrospective | — |

### Milestone 4: frontend

Each phase is tried in the app, against the virtual instrument. Its notes have screenshots in both themes.

| ID | Phase | Scope | ADRs |
|---|---|---|---|
| P4.01 | The app's workspace | Vite, Vue 3, TypeScript, pinia, router, vue-i18n; ESLint, Prettier, Vitest, Playwright; the npm licence and advisory checks; served by `tetera-server`; G0–G3 learn the web checks | 0035, 0036 |
| P4.02 | Tokens, themes and components | Tokens, themes and nine accents from OScope's look, written fresh; the contrast tests; the Material Symbols registry; the base components on reka-ui; the dev gallery | 0037, 0038 |
| P4.03 | The typed client and live properties | OpenAPI → TypeScript; the client; observing properties and events over WebSocket; the connection's state | 0039 |
| P4.04 | The shell | The navRail with the spec's tabs; the Status Indicator and its panel, jobs included; the rail → pane → view layout; notifications | — |
| P4.05 | The live view | Preview client in a worker; WebGL or canvas; zoom and pan as an ROI; overlays (crosshair, ROI, histogram, saturation, profile) | 0040 |
| P4.06 | Camera and stage control | Camera panel; stage panel (position, move, jog from keys and buttons, home, stop); objective and illumination. **Checkpoint E:** control and live view | 0041 |
| P4.07 | The Scan workflow tab | XY snake, z-scan and autofocus; forms from schemas for extension workflows; progress | — |
| P4.08 | The Gallery | Dataset cards; details and metadata; a viewer (deep zoom, stacks); import, export, delete. **Checkpoint F** | 0042 |
| P4.09 | Workspace I: processing | Recipes on datasets, edited as a list or a graph (Q39); runs as jobs; results with provenance | — |
| P4.10 | Workspace II: analysis and reports | Measurements and annotations; object-recognition results; 3D in VTK.js; reports, with their server part | 0042, 0044 |
| P4.11 | Settings, Logging, About, Power | Settings (system, display, camera, stage, calibration and its wizard, simulated sample settings and load/unload, extensions); Logging; About; Power. **Checkpoint G** | — |
| P4.12 | Milestone 4 close | Workflow tests of each checkpoint; axe and keyboard paths; screenshot baselines; the app's budgets; the user's guide; G3; the retrospective | — |

### Milestone 5: real hardware and performance

Each driver phase is *Done* only after the owner has run its manual test on the instrument.

| ID | Phase | Scope | ADRs |
|---|---|---|---|
| P5.01 | WSL2 device plumbing | usbipd-win auto-attach, udev rules, the service account's device permissions, the Windows boot task; `docs/hardware.md` brought up to date. If the spike failed: the Windows camera bridge | 0044 |
| P5.02 | The grblHAL driver | `tetera-grbl`: the line protocol and real-time commands, `$J=` jog, `$H` homing, alarms, settings, position reports and their latency; a protocol fake and recorded sessions | — |
| P5.03 | The Tucsen driver | `tetera-tucsen`: the TUCam Linux SDK, loaded at run time; modes and real rates; raw Bayer with the SDK's processing set explicitly; host timestamps; broken frames; reconnecting; a recorded-session fake | 0045 |
| P5.04 | Objectives and calibration on real optics | Per-objective pixel size, darks and flats, CCM from a real chart, a measured PSF | — |
| P5.05 | Workflows on the instrument | Autofocus tuning; snake and z-scans of real slides; M3's extension workflows on real hardware | — |
| P5.06 | Performance | The raw path at the camera's rate to scratch; preview latency and rate; GPU tuning; memory; several clients; H.264 only if needed | — |
| P5.07 | Packaging and release 1.0 | A `.deb` and the systemd unit for WSL; a Windows bootstrap (`.wslconfig`, the task, usbipd); a 24-hour soak; the user's guide; the release; the retrospective | 0046 |

**In all:** 148 phases, plus the spike: M1 49, as delivered; M2 29, as specified and split; M3 20, as specified and split; M4 43, as specified and split; M5 7.

**Each phase's status** is in its milestone's notes' index, [`m1/notes/README.md`](m1/notes/README.md), [`m2/notes/README.md`](m2/notes/README.md) and [`m3/notes/README.md`](m3/notes/README.md): *Not started*, *In review* or *Done*.

**Milestone 1's detailed specs** are in [`m1/phases.md`](m1/phases.md): about 34,800 lines by first estimates. P1.14 and P1.15 were over 2,000 lines, and the owner split each in two on 2026-11-26.

**Milestone 2's** are in [`m2/phases.md`](m2/phases.md), approved by the owner on 2026-11-30: about 20,900 lines by first estimates, 27,100 at ×1.3.

**Milestone 3's** are in [`m3/phases.md`](m3/phases.md), written by the agent on 2026-12-04 under the owner's standing approval: about 22,600 lines by first estimates, 29,400 at ×1.3.

**Milestone 4's** are in [`m4/phases.md`](m4/phases.md), written by the agent under the owner's standing approvals: P4.01 to P4.05 on 2026-12-09, split into eleven and then, before their code, twenty-one, about 15,500 lines by first estimates; P4.06 to P4.12 on 2026-12-11, split into twenty-one and then, before their code, P4.06a and P4.06b each in two: twenty-three, about 26,900 lines by first estimates, 34,900 at ×1.3.

## 10. Planned ADRs

Numbered across the project. Each is written in the phase named.

| ADR | Title | Phase |
|---|---|---|
| 0001 | Recording decisions, and the delivery process | P1.01 |
| 0002 | Clean room and dependency licences | P1.01 |
| 0003 | The runtime platform: Ubuntu 24.04 in WSL2 | P1.01 |
| 0004 | teta-wot v0.2.0, extended upstream first | P1.01 |
| 0005 | Layered crates, and the local gates | P1.01 |
| 0006 | Units, coordinates and the clock | P1.02 |
| 0007 | Logging | P1.02 |
| 0008 | The frame model, the buffer pool and the frame bus | P1.03 |
| 0009 | Compute backends: the CPU reference and CUDA, and what WSL2 offers | P1.04a |
| 0010 | Building and loading CUDA kernels under WSL2 | P1.04b |
| 0011 | Fused kernels | P1.06b |
| 0012 | The pipeline model | P1.08a |
| 0013 | The hardware abstraction layer | P1.09a |
| 0014 | The simulated clock | P1.10a |
| 0015 | Simulated samples on the GPU | P1.11a |
| 0016 | The virtual camera's model | P1.12a |
| 0017 | Control plane and media plane | P1.13a |
| 0018 | The service in WSL2: systemd, start-up, networking, devices | P1.13a |
| 0019 | The preview protocol | P1.14b |
| 0020 | The job service | P1.15a |
| 0021 | Datasets on disk | P1.15b |
| 0022 | Scan planning and the scan engine | P1.17a |
| 0023 | The calibration model | P1.18a |
| 0024 | Power actions under WSL2 | P1.20c |
| 0025 | Extension packages | P2.01a |
| 0026 | The Rust extension ABI | P2.02a |
| 0027 | GPU access for extensions | P2.03b |
| 0028 | The Python extension runtime | P2.04a |
| 0029 | Workflow extensions | P2.06a |
| 0030 | Artifacts and UI panels from extensions | P2.07a |
| 0031 | Stitching | P3.02 |
| 0032 | Deep-zoom serving | P3.03 |
| 0033 | Volumes on the media plane | P3.07 |
| 0034 | Code that extensions share | P3.09b |
| 0035 | The web app: its layers, state, routing and checks | P4.01a |
| 0036 | Serving the app, and testing it end to end | P4.01b |
| 0037 | Design tokens and themes | P4.02a |
| 0038 | Components on reka-ui | P4.02b |
| 0039 | The typed client and live properties | P4.03a |
| 0040 | The preview client | P4.05a |
| 0041 | Controlling the instrument from the app | P4.06a |
| 0042 | The viewers: deep zoom and 3D | P4.08b, P4.08b′, P4.08b″, P4.10c |
| 0043 | Uploads and import | P4.08c |
| 0044 | The workspace and reports | P4.10a |
| 0045 | Devices in WSL2 | P5.01 |
| 0046 | The Tucsen driver | P5.03 |
| 0047 | Packaging and release | P5.07 |

## 11. Documentation layout

```text
docs/
├─ README.md                  the index
├─ goal.md                    the spec, moved from tetera.md in P1.01
├─ implementation-plan.md     this plan; updated as phases land
├─ setup/toolchain.md         §12, kept current from P1.01
├─ hardware.md                the real instrument; written in P1.S0 from OScope's facts and the spike, updated in M5
├─ adr/                       NNNN-title.md, README.md (the index), template.md
├─ m1/ … m5/
│  ├─ phases.md               the milestone's phase specs
│  ├─ notes/                  one file per phase, from notes/template.md; README.md indexes them
│  ├─ manual-tests.md         one checklist entry per phase, and one per checkpoint
│  └─ retrospective.md        written in the milestone's last phase
├─ performance/               baselines and measurements
└─ user-guide/                M4: one page per tab
```

## 12. Installing the toolchains

A first draft. **From P1.01, [`setup/toolchain.md`](setup/toolchain.md) is the guide to follow:** each step re-run on this PC, and kept current. This section stays as the plan's record.

**Checked on 2026-11-26:**

| | This PC (Windows) | WSL2 Ubuntu-24.04 |
|---|---|---|
| CPU, RAM | i7-12700H, 20 threads; 15.7 GB | 20 threads; 7.8 GB (the default half), no `.wslconfig` |
| GPU | RTX 3070 Ti Laptop, 8 GB; driver 621.24 | Visible to `nvidia-smi` |
| Disks | C: 307 GB free; D: 823 GB free | `/` 952 GB free (a virtual disk) |
| Rust | 1.100.0 | **Not installed** |
| CUDA toolkit | 13.5 | **Not installed** |
| Node | 26.13.1 | 18.19.1 (too old) |
| Python, uv | uv 0.13.10; no Python | Python 3.12.3; **no uv** |
| systemd | — | On (`/etc/wsl.conf`) |
| usbipd-win | **Not installed** (needed from P1.S0 or M5) | — |

### 12.1 On Windows

1. **WSL2 with Ubuntu 24.04:** already installed. To install it on another PC:

   ```powershell
   wsl --install -d Ubuntu-24.04
   ```

2. **The NVIDIA Windows driver.** It gives WSL2 its CUDA. Never install a Linux NVIDIA driver inside WSL.

3. **`%UserProfile%\.wslconfig`**, to give WSL enough memory and keep it running. Each key is as [Microsoft's WSL documentation](https://learn.microsoft.com/windows/wsl/wsl-config) gives it, checked on 2026-11-26 with WSL 3.0.5. Comments go on lines of their own: WSL silently ignores a file it can't parse.

   ```ini
   [wsl2]
   # Of the host's 15.7 GB; builds and a 20 MP pipeline need it.
   memory=12GB
   swap=16GB
   processors=16
   # Lets LAN browsers reach the service, when it listens there (Q11).
   networkingMode=mirrored

   [general]
   # Never shut the distro down for being idle.
   instanceIdleTimeout=-1

   [experimental]
   autoMemoryReclaim=dropCache
   sparseVhd=true
   ```

   Then restart WSL:

   ```powershell
   wsl --shutdown
   ```

4. **Optional: move the distro to D:**, which has more free space than C: for build output:

   ```powershell
   wsl --manage Ubuntu-24.04 --move D:\WSL\Ubuntu-24.04
   ```

5. **VS Code**, with the *WSL* extension (`ms-vscode-remote.remote-wsl`). Open the repository with `code --remote wsl+Ubuntu-24.04 /home/lucas/repos/Tetera`, never as a `\\wsl.localhost` folder. Extensions are installed on the WSL side: rust-analyzer, CodeLLDB (the debugger) and Even Better TOML from P1.01; Python from M2; Vue (Official), ESLint and Prettier from M4; Nsight from P1.04. The repository's `.vscode/extensions.json` recommends them.

6. **usbipd-win** (from P1.S0, or M5):

   ```powershell
   winget install --exact dorssel.usbipd-win
   ```

   Then list the devices, bind each one once as an administrator, and attach it to WSL:

   ```powershell
   usbipd list
   usbipd bind --busid <BUSID>
   usbipd attach --wsl --busid <BUSID> --auto-attach
   ```

7. **A browser:** Edge or Chrome, to use the app.

### 12.2 In WSL2 (Ubuntu 24.04)

1. **System packages:**

   ```bash
   sudo apt update && sudo apt full-upgrade -y
   sudo apt install -y build-essential pkg-config cmake clang lld mold git curl unzip \
     ca-certificates libudev-dev jq sqlite3 python3-venv gh
   git config --global core.autocrlf input
   ```

   `libudev-dev` is for the serial port crate (M5). `clang` is for bindgen, if the Tucsen binding uses it (M5).

2. **Rust**, through rustup. The repository's `rust-toolchain.toml` picks the version on the first `cargo` command:

   ```bash
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain none
   . "$HOME/.cargo/env"
   cargo install --locked cargo-deny cargo-mutants
   ```

3. **The CUDA toolkit for WSL-Ubuntu.** Only the `cuda-toolkit-*` package: the `cuda` and `cuda-drivers` packages would install a Linux driver. P1.04 pins the version:

   ```bash
   wget https://developer.download.nvidia.com/compute/cuda/repos/wsl-ubuntu/x86_64/cuda-keyring_1.1-1_all.deb
   sudo dpkg -i cuda-keyring_1.1-1_all.deb
   sudo apt update
   sudo apt install -y cuda-toolkit-13-0
   echo 'export PATH=/usr/local/cuda/bin:$PATH' >> ~/.bashrc
   echo 'export LD_LIBRARY_PATH=/usr/lib/wsl/lib:/usr/local/cuda/lib64:$LD_LIBRARY_PATH' >> ~/.bashrc
   . ~/.bashrc
   nvidia-smi && nvcc --version
   ```

4. **Node.js 24 LTS**, through nvm (from M4, or earlier for the example pages' tooling):

   ```bash
   curl -o- https://raw.githubusercontent.com/nvm-sh/nvm/v0.40.3/install.sh | bash
   . ~/.nvm/nvm.sh
   nvm install 24
   ```

   At P4.01, Playwright's Chromium: `npx playwright install --with-deps chromium`.

5. **uv**, for Python extensions and the gate's Python step (from P2.04a):

   ```bash
   curl -LsSf https://astral.sh/uv/install.sh | sh
   ```

6. **The repositories**, on WSL's ext4 file system (D3), with OScope and teta-wot beside Tetera for reference:

   ```bash
   mkdir -p ~/repos && cd ~/repos
   git clone https://github.com/lucaswewa/Tetera.git
   git clone https://github.com/lucaswewa/teta-wot.git
   git clone https://github.com/lucaswewa/OScope.git
   cd Tetera && code .
   ```

7. **Check it all** (from P1.01):

   ```bash
   cargo xtask doctor
   ```

   It reports the toolchains, CUDA, Node, uv, free disk and WSL's memory, and says what is missing.

## 13. Risks

| # | Risk | Impact | Mitigation |
|---|---|---|---|
| R1 | **The USB 3 camera through usbipd into WSL2** may not sustain 289 MB/s, or may drop frames | The real camera can't feed the service at full rate | P1.S0 measures it when the owner is at the instrument; until then, M1 assumes forwarding works. A USB 3 SSD stand-in gives an early reading. **The owner's chosen fallback:** a small Windows camera bridge using the Windows TUCam SDK, sending frames into WSL over shared memory or a socket. The `Camera` trait allows a remote driver from P1.09 (§6.8). The service itself stays in WSL |
| R2 | **The TUCam Linux SDK** may not support Ubuntu 24.04, or USB/IP devices | No camera in WSL | P1.S0 checks it; the same fallback as R1 |
| R3 | **The development PC has 16 GB of RAM** (WSL gets 7.8 GB by default) and an 8 GB GPU, against OScope's 32–64 GB target. The instrument PC is a different machine (Q9), not yet specified | Builds run out of memory; the simulator, preview and jobs fight over VRAM during development | `.wslconfig` at 12 GB plus swap; `mold`; capped build jobs; few example binaries; VRAM budgets per user; a configurable frame pool. The budgets in §6.15 are set on this PC in M1 and re-measured on the instrument PC in M5 |
| R4 | **The camera's raw isn't the ADC's 12 bits.** OScope found that the SDK applies gamma and white balance, and rescales to about 58,000 levels with a black offset near 2,000 | Dark, flat and CCM nodes built for linear 12-bit data misbehave on real frames | Bayer16 with `significant_bits` and the black level in the metadata; the SDK set to its linear settings (gamma 128, contrast 32); the virtual camera can mimic the SDK (Q16, Q27) |
| R5 | **CUDA under WSL2 has limits** that native Linux doesn't. NVIDIA's WSL guide lists them | A feature Tetera plans to use may not work, such as pinned memory at size, or IPC to Python workers | P1.04 checks each feature Tetera uses. Python workers get frames through host shared memory, not CUDA IPC |
| R6 | **Disk:** OScope's phases built 60–70 GB each. WSL's virtual disk grows and doesn't shrink by itself | Full disks break WSL | `doctor` checks before G2 and G3; `sparseVhd`; the distro on D: (§12.1); cleaning between milestones |
| R7 | **WSL doesn't start without a login,** and stops when idle | The instrument isn't there after a reboot | `instanceIdleTimeout=-1` in `.wslconfig`; a Windows task at boot (P1.13a for development, P5.07 hardened) (Q12) |
| R8 | **Scope:** 75 phases | A long project | Checkpoints give usable increments. Estimates before the code. Cut lines: P3.08 (object recognition), P3.05 (tiled z-stack) and P4.10's reports can move to a later release |
| R9 | **The extension ABI** must stay stable across SDK versions | Old extensions break, or crash the server | A versioned C ABI checked at install; panics caught; tests against the previous SDK version; Python in separate processes |
| R10 | **Extensions as the only home** of stitching, deep zoom, depth from focus and volumes | The SDK must be rich enough for heavy, GPU-bound nodes | P2.03b gives Rust extensions the GPU; P3.01 is a small extension that proves the path before P3.02 |
| R11 | **The host's sleep, and WSL's clock drift** | Wrong wall-clock times in metadata; a later job or dataset listed as older; a mutated file older than its last build, so cargo-mutants tests a stale binary (P2.02b) | A monotonic clock; UTC mapped at start-up and re-checked; a status warning on drift; lists newest first by UUID v7 id, not by time; `cargo xtask mutants` builds each mutant's package from clean |
| R12 | **The browser at 30–60 fps** at high resolution | Jank in the live view | Viewport-sized frames, decoding in a worker, WebGL |
| R13 | **Upstream teta-wot gaps** | A phase waits on an upstream release | Small U-phases; or a local route, recorded in an ADR, until the release (Q51) |

## 14. Questions for the owner

Each question has this draft's assumption in **bold**. Answer any of them, and the plan changes to match. The ones that change the plan most come first in each group.

**Answered on 2026-11-26:**

| Q | Answer | Effect on the plan |
|---|---|---|
| Q1 | **Clean room, ideas only** (not this draft's assumption, which was to port) | D1, §2, §5.1, the DoD, the notes template; Q1b added |
| Q4 | ≤ 1,500 lines a phase | §7 |
| Q5 | No accounts; trust the network | D19 |
| Q6 | Jobs in the Status Indicator's panel | §2, P4.04 |
| Q8 | Linux (WSL2) only | D2, §8 |
| Q9 | This laptop is a development machine only | R3; the instrument PC's spec is still open (Q9b) |
| Q10 | Move the working copy into WSL's ext4 | D3 |
| Q13 | Restart the service; restart WSL; reboot and shut down Windows | D20 |
| Q15 | The WSL2 hardware spike early in M1; a Windows camera bridge as the fallback | P1.S0, §6.1, §6.8, R1 |
| Q17 | Binned live view; captures and scans switch to full resolution | D5, §6.5, P1.15b (not quite this draft's assumption) |
| Q29 | In-process `cdylib`s behind a C ABI | D10 |
| Q31 | M3's extensions in this repository's `extensions/` | D12 |
| Q33 | Classical first; an ONNX model optional | P3.08 |
| Q36, Q37 | OME-Zarr, grouped into projects | D14 |
| Q43 | The agent runs each phase's manual test; the owner runs each checkpoint's | §7 |

### A. Scope and the relation to OScope

- **Q1. Reusing OScope's code.** ~~Port and adapt, clean room, or fork?~~ **Answered: clean room, ideas only (D1).**
- **Q1b. Reading OScope's source.** In a clean room, may a phase read OScope's source code for reference, without copying it? Or only its documents (plan, ADRs, notes, retrospectives, `look.md`, `hardware.md`), as OScope took `microscope`'s look from the running app and never its source? **Documents only; the source isn't opened while Tetera's code is written.**
- **Q2. OScope from now on.** Is OScope frozen, with Tetera superseding it? Should Tetera's milestone-close phases compare against OScope's numbers? **Frozen; compared where it helps.**
- **Q3. `microscope`** (the sibling folder `../microscope`). Is it relevant to Tetera at all? **No: not read, not used.**
- **Q4. Phase size.** OScope's median phase was about 2,250 lines in M1 and 1,380 in M2. Your spec asks for smaller phases. **Target ≤ 1,500 hand-written lines; ask the owner over 2,000.** *Answered: see the table above.*
- **Q5. Accounts, login and a control lease** (OScope had all three; the spec doesn't mention them). **None in v1; the service trusts its network.** *Answered: see the table above.*
- **Q6. Jobs.** The spec's navRail has no Jobs tab, unlike OScope's. **Jobs show in the Status Indicator's panel and in each tab that starts them.** *Answered: see the table above.*
- **Q7. The navRail's order.** **Exactly as the spec lists it,** with Settings, Logging, About and Power at the bottom, above the Status Indicator.

### B. Platform and deployment

- **Q8. Platforms.** Build and test on Linux (WSL2) only, or also natively on Windows, as OScope did? **Linux only (D2).** It halves every gate. *Answered: see the table above.*
- **Q9. The compute module.** **Answered: this laptop is a development machine only.**
- **Q9b. The instrument PC.** What will it have: CPU, RAM, GPU and its VRAM, and a separate NVMe for scratch? Is it at hand during M1–M4? **At least this laptop's CPU and GPU, 32 GB of RAM or more, and a separate NVMe; at hand from M5.**
- **Q10. Where the working copy lives.** Move it into WSL's ext4 (`~/repos/Tetera`) and edit through VS Code's Remote-WSL, or keep it on `D:`? **Move it (D3).** *Answered: see the table above.*
- **Q11. Who opens the app.** Only a browser on the same PC, or also browsers on the lab's network (WSL's mirrored networking, firewall rules)? **Same PC in M1–M4; the LAN from M5, configured.**
- **Q12. Start-up.** Must the instrument come up at Windows boot, without anyone logging in? **Yes, from M5; development starts it by hand.**
- **Q13. Power actions.** What should *reboot* and *shut down* act on: the Windows PC, the WSL VM, or both as separate actions? **Restart the service; restart WSL; reboot and shut down the Windows PC.** *Answered: see the table above.*
- **Q14. The scratch and data disks.** Inside WSL's virtual disk, on a separate physical disk attached with `wsl --mount`, or somewhere else? Does the instrument PC have a separate NVMe for scratch? **The virtual disk in M1–M4; decided for the instrument PC in M5.**
- **Q15. The WSL2 hardware spike (P1.S0).** Is the instrument at hand to run it early in M1, or does it wait until M5? If USB forwarding falls short, do you prefer a Windows camera bridge, or the service native on Windows? **Early, whenever you are at the instrument; the bridge if needed.** *Answered: see the table above.*

### C. Imaging

- **Q16. Raw bit depth.** The spec says 12-bit raw; the camera delivers 16-bit words that its SDK has already processed (gamma, white balance, rescaling). Store `Bayer16` with `significant_bits = 12`, and set the SDK to its linear settings? **Yes (D4).**
- **Q17. Live view rate.** The camera gives 7.24 fps (16-bit) or 14.49 fps (8-bit) at full resolution, and 27–67 fps binned. Should the live view switch the camera to a binned mode automatically, and capture at full resolution? Or follow whatever mode the user sets? **Follow the user's mode, with a binned mode as the live view's default; captures switch to full resolution.** *Answered: see the table above.*
- **Q18. Preview codec.** **JPEG first; WebP never (too slow to encode at these rates); H.264 in M5 only if remote bandwidth needs it.** Is any other format needed, such as for recording?
- **Q19. Fused CUDA kernels.** One hand-written fused kernel for the standard live chain, or fusion generated at run time (NVRTC) for any chain of fusable nodes? **Hand-written, for the standard chain (D7).**
- **Q20. Denoise.** Which methods should be stock? **Temporal averaging, plus one edge-preserving spatial filter (bilateral, or non-local means).** BM3D or a learned denoiser could be extensions.
- **Q21. Deconvolution.** 2D on single frames, or 3D on z-stacks too? A theoretical PSF, or one measured from beads? **2D and 3D Richardson–Lucy; a theoretical PSF in M1, a measured one in M5.**
- **Q22. Demosaicing.** **Bilinear for speed, Malvar–He–Cutler for quality.** Anything else?
- **Q23. MJPEG.** Is it an HTTP stream for other tools, a recording format (MJPEG in AVI or MKV), or both? **An HTTP stream in M1; recording later, if wanted.**

### D. Hardware and simulation

- **Q24. Objectives.** The same four Mitutoyo Plan Apo long-working-distance objectives as OScope (5×, 10×, 20×, 50×), swapped by hand? Any plan for a turret? **Yes, swapped by hand.**
- **Q25. Illumination.** Is there a real light controller, or is the light manual on the real instrument? What should "simulation illumination" cover? **Manual on the real instrument; the simulator models intensity, colour temperature and an uneven field.**
- **Q26. Simulated samples.** H&E only, plus calibration targets (a blank field, a stage micrometer, a colour chart)? Should H&E be 3D (section thickness, tilt, folds) for z-scans and depth from focus? **Yes to both.**
- **Q27. Virtual camera fidelity.** An ideal linear sensor, or one that also mimics the SDK's processing (gamma, white balance, rescaling)? Rolling shutter? **Linear by default, with the SDK's processing as an option; rolling shutter modelled.**
- **Q28. The stage.** Do OScope's findings still hold: homing switches, linear encoders (how they are read is unknown), travel ranges? **Yes, as in OScope's `hardware.md`.**

### E. Extensions

- **Q29. How Rust extensions load.** In-process `cdylib`s behind a C ABI (fast, GPU-friendly, a crash takes the server down), out-of-process workers like Python's (isolated, slower for large frames), or WebAssembly (sandboxed, no CUDA)? **In-process `cdylib`s (D10).** *Answered: see the table above.*
- **Q30. The package's file extension.** **`.tetx`.**
- **Q31. Where M3's extensions live.** In this repository's `extensions/`, built only on the public SDK? Or in separate repositories, as a third party's would be? **In `extensions/` (D12).** *Answered: see the table above.*
- **Q32. The GPU from extensions.** Must Rust extensions have the GPU in M2? Must Python extensions (with CuPy or PyTorch)? **Rust: yes, in P2.03. Python: CPU only through M3, since CUDA IPC under WSL2 is uncertain.**
- **Q33. Object recognition.** Classical image processing (scikit-image, for example), a model run with ONNX Runtime, or PyTorch? Where would a model's weights come from, under which licence? **Classical first; an ONNX model optional, if its weights' licence allows.** *Answered: see the table above.*
- **Q34. Trust.** Are extensions trusted code, or should packages be signed and checked? **Trusted, and unsigned, in v1.**
- **Q35. UI from extensions.** Panels described as data only, or real frontend code loaded at run time? **Data only.**

Asked with Milestone 2's specs on 2026-11-30, each explained in [`m2/phases.md`](m2/phases.md#questions-for-the-owner). *Answered: the owner approved every answer below on 2026-11-30.*

- **Q53. Splitting M2.** The plan's eight phases split into 16 along their seams now, rather than at their second estimates? **Yes: 17 with P2.00, none over 2,000 at ×1.3.**
- **Q54. The status's false faults.** In a phase of their own, first, or with P2.01b's change to the status? **Their own, P2.00, first.**
- **Q55. When changes to extensions take effect.** At the next start, through `power`'s restart, or at once? **At the next start; native libraries are never unloaded.**
- **Q56. The ABI's version during M2.** ABI 1 grows in place until M2's close, then is frozen? **Yes.**
- **Q57. Reading `.tetx` zips.** The `zip` crate, deflate only, or a reader of our own? **The `zip` crate, deflate only.**
- **Q58. The Python SDK's dependencies.** NumPy (native code, a new class) and pytest, locked by uv? **Yes.**
- **Q59. The worker's channel.** A socket pair on the worker's descriptor 3, or JSON on stdin and stdout? **A socket pair.**
- **Q60. Permissions.** `gpu` and `instrument` declared in the manifest, and lent only as declared? **Yes; extensions stay trusted (Q34).**
- **Q61. Where M2's samples live.** `extensions/samples/rust/` and `extensions/samples/python/`? **Yes.**
- **Q62. The `workflows` Thing.** Extension workflows only, or the stock ones too? **Extension workflows only in M2.**

Asked with Milestone 3's specs on 2026-12-04, each explained in [`m3/phases.md`](m3/phases.md#questions-for-the-owner). *The owner answered Q63–Q66 on 2026-12-04; the agent answered Q67–Q73 under the owner's standing approval.*

- **Q63. Splitting M3.** The plan's ten phases split into 19 along their seams now? **Yes,** none over 2,000 at ×1.3.
- **Q64. The specs, and where to stop.** *Answered:* the agent writes and merges the specs and every phase, P3.10 included; Checkpoint D and the demo wait for the owner.
- **Q65. Libraries for object recognition.** *Answered:* scikit-image and SciPy; no trained model in M3.
- **Q66. M2's gaps.** *Answered:* fix those M3 needs, in the phases that need them.
- **Q67. Where Tetera's own extensions live.** **`extensions/rust/` and `extensions/python/`, IDs `org.tetera.<name>`.**
- **Q68. Work on a whole dataset.** A port for a stack of frames (ABI 2), or workflows that read datasets? **Workflows that read datasets,** as compute jobs when they don't move the microscope.
- **Q69. New calls inside ABI 1.** **The extension API becomes 1.1; ABI 1 doesn't change.**
- **Q70. A more realistic simulator.** The stage's errors and the section's tilt and bow: **on in the service by default, with small values; off where tests need exactness.**
- **Q71. JavaScript libraries for the examples' pages.** **None in M3;** M4's app brings OpenSeadragon and VTK.js.
- **Q72. The mosaic's samples.** **8-bit sRGB colour;** the raw tiles stay in the scan's dataset.
- **Q73. Objectives in a histo scan.** **One objective; the overview is binned instead.**

Asked with Milestone 4's specs on 2026-12-09, each explained in [`m4/phases.md`](m4/phases.md#questions-this-spec-answers). *The agent answered Q74–Q81 under the owner's standing approval of 2026-12-09 for P4.01–P4.05.*

- **Q74. Where the app lives.** **`web/`,** its own npm package beside the cargo workspace.
- **Q75. Vite's server and the API.** **Called directly at 8310, through the server's CORS,** not through a proxy.
- **Q76. The servers in end-to-end tests.** **The debug `tetera-server`, one for each test,** the simulator on the CPU with the small sensor, its own configuration, data and scratch, port 0, power as dry runs.
- **Q77. Which components P4.02 builds.** **Those P4.03 to P4.07 need;** others in the phase that first needs each.
- **Q78. Screenshots in the notes.** **From a script, light and dark, not baselines;** the baselines are P4.12's (Q49).
- **Q79. The connection's state.** **From the `status` Thing's socket,** which brings its status each second; no health route.
- **Q80. Licences in the app.** **Two tiers:** what ships follows deny.toml's list, 0BSD and MIT-0 read as public domain; the tools may also be MPL-2.0; anything else goes to the owner.
- **Q81. ADR numbers.** **Moved up by one,** ADR-0034 having gone to M3's shared code, and one more for serving and testing the app.

Asked with P4.06 to P4.12's specs on 2026-12-11, each explained in [`m4/phases.md`](m4/phases.md#questions-this-spec-answers). *The agent answered Q82–Q94 under the owner's standing approval of 2026-12-11 for P4.06–P4.12.*

- **Q82. A change to the camera while it streams.** **The server stops, configures and starts again,** as a scan's `restore` does; refused while a job holds the camera.
- **Q83. How the instrument's settings reach the pages.** **As read-only data properties kept from the HAL's events,** beside the functional ones; not read each second.
- **Q84. A jog's safety.** **A watchdog in the stage Thing:** a jog not renewed within 500 ms stops.
- **Q85. The instrument during a hardware job.** **Held by the job,** halt never refused.
- **Q86. µm without a calibration.** **Nominal, from the sensor's pitch, the binning and the objective, and marked so.**
- **Q87. Forms from schemas.** **Tetera's own renderer** for the subset the extensions use, JSON text for the rest.
- **Q88. Viewing a dataset's frames.** **Developed and tiled on the server when first asked,** under a budget in scratch.
- **Q89. Uploads.** **The file as the body,** staged in scratch by id, with a size limit and a reserve.
- **Q90. Deleting.** **At once, after a dialog listing what goes;** no trash yet.
- **Q91. Annotations and measurements.** **On the server, in a `workspace` Thing,** annotations as artifacts.
- **Q92. A report's PDF.** **Printed from its HTML by the browser;** a PDF made on the server (Typst) is a new class of dependency, for the owner.
- **Q93. Firefox.** **Playwright's build 1555,** for Checkpoints E and F's workflows.
- **Q94. The app's budgets.** **OScope's figures,** measured by `cargo xtask perf`, outside the end-to-end tests.

### F. Data and the Workspace

- **Q36. Dataset format.** OME-Zarr v3, OME-TIFF, or both (one stored, the other exported)? **OME-Zarr stored; OME-TIFF and PNG/TIFF exported.** *Answered: see the table above.*
- **Q37. The Gallery's organisation.** Projects holding datasets, or a flat list of datasets with tags and search? **Projects holding datasets.** *Answered: see the table above.*
- **Q38. Reports.** PDF (Typst, in process), HTML, or both? What goes in one? **Both, from templates: images, measurements, tables, metadata.**
- **Q39. The Workspace.** Which measurements (distance, area, intensity, counts)? Is a node-graph editor for recipes wanted, as OScope had, or is a list editor enough? **Distance, area, intensity and counts; a list editor first, a graph editor later.**

### G. Process and gates

- **Q40. Pull requests.** One branch and one PR per phase, each approved by you before it is merged? Who merges? **Yes; you merge.**
- **Q41. GitHub Actions.** No workflow files at all, or one that runs only when started by hand? **None.**
- **Q42. The gates.** Are the target times and contents in §8 right? Should the phase gate repeat the reached suites three times on two CPUs? **Yes, as written.**
- **Q43. Manual tests.** Run by you from each phase's checklist, or run by the agent and recorded, with you running each checkpoint's? **The agent runs and records each phase's; you run each checkpoint's.** *Answered: see the table above.*
- **Q44. Examples in M1.** `cargo run` examples, some serving one plain HTML page (no Vue before M4), as OScope did? **Yes.**
- **Q45. Dependencies.** OScope's rules: permissive licences only, each version at least two weeks old, `cargo-deny`, and new classes of dependency to you? **Yes.**
- **Q46. The Rust toolchain.** Pin 1.98.1 (teta-wot's), or something newer, such as 1.100 (installed on Windows)? **1.98.1.**
- **Q47. Node.** 24 LTS (as OScope), or 26 (installed on Windows)? **24 LTS.**
- **Q48. Default port.** **8310,** so Tetera and OScope (8210) can run side by side.
- **Q49. Browsers and screenshots.** Test in Chromium only, or Firefox and WebKit too? Screenshot baselines, which cost OScope much upkeep, or none? **Chromium for every test; Firefox for the main paths at milestone close; a small set of baselines, one per tab in each theme.**
- **Q50. Languages.** **English, i18n-ready.**
- **Q51. teta-wot.** If Tetera needs something teta-wot v0.2.0 lacks, upstream first as U-phases, released as v0.3.0, or a local workaround first? **Upstream first (D23).**
- **Q52. The detailed phase specs.** Write all of M1's before P1.01 starts, and each later milestone's as the previous one nears its end? **Yes.**

---

## Appendices

### Appendix A: ADR template

```markdown
# ADR-NNNN: <Title>

- Status: Proposed | Accepted | Superseded by ADR-NNNN
- Date: YYYY-MM-DD
- Phase: PN.NN

## Context
## Decision
## Consequences
## Alternatives considered
```

### Appendix B: implementation notes template

```markdown
# PN.NN: <Title>

- Status: In review | Done
- Branch / PR:
- Estimate (code / tests / examples / docs-as-code / glue) → measured:

## Summary
## Behaviour spec (spec-first phases only, with literature sources)
## What was built
## Ideas taken from OScope (in our own words; no code)
## How to try it (the examples)
## Manual test (the entry in manual-tests.md)
## Performance (against §6.15, where relevant)
## Design notes and deviations from the plan
## Tests, and the mutants checked
## Gate summary (G1, plus G1c / G1p where reached)
## Follow-ups and known gaps
```

### Appendix C: manual test entry template

```markdown
### PN.NN: <Title>

- Prerequisites: (build, configuration, sample loaded, …)
- [ ] Step 1 — expect: …
- [ ] Step 2 — expect: …
- Result: pass / fail, by whom, on what (commit, date)
```

### Appendix D: change log

| Date | Change |
|---|---|
| 2026-11-26 | First draft, for the owner's review |
| 2026-11-26 | The owner's answers to 16 questions (§14). Clean room instead of porting (D1); binned live view with full-resolution captures (D5); Q1b and Q9b added |
| 2026-11-26 | §12.1 and R7: `instanceIdleTimeout=-1` under `[general]` replaces `vmIdleTimeout=-1`, which the WSL documentation doesn't give as a way to stop idle shutdown; no comments after values |
| 2026-11-26 | P1.01 also ships shared VS Code settings in `.vscode/`: debug configurations, recommended extensions, rust-analyzer's check. §6.3 and §12.1 to match |
| 2026-11-26 | P1.S0 deferred by the owner until the instrument and the TUCam Linux SDK are at hand (§6.1, §9, R1) |
| 2026-11-26 | Milestone 1's phase specs drafted in `m1/phases.md`. `tetera-log` added to §6.2 for P1.02's log writers |
| 2026-11-26 | The owner split P1.14 (frame bus and preview pipeline; preview protocol) and P1.15 (job service; datasets and capture): 60 phases, M1 23. ADR-0008 also records the frame bus's design |
| 2026-11-26 | **P1.01's second estimate,** before its code: code 1,200 (xtask: layering 230, reach 170, the gate's steps and runner 330, stress 120, fresh clone 70, summary 90, doctor 190; `tetera-core` 30) · tests 420 · examples 20 · docs-as-code 230 (manifests, `deny.toml`, `.cargo/`, `.vscode/`, the PR template, READMEs) · glue 40 = **1,910**, against a first estimate of 1,750. Under 2,000, so the phase stays whole |
| 2026-11-26 | P1.01 in review. `examples/*` left out of the workspace's members until its first crate (Cargo refuses a pattern with no folder); dependency optimisation set in `Cargo.toml`'s profile rather than `.cargo/config.toml` |
| 2026-11-26 | **P1.01 measured 3,867 lines against its estimate of 1,910 (×2.02):** code 2,099, tests 1,476. The tests grew with the end-to-end checks that the checkpoint's mutants called for; the code with rustfmt's line breaks and doc comments. Later estimates count both ([notes](m1/notes/P1.01-workspace-and-gates.md#size)) |
| 2026-11-26 | **P1.02's second estimate,** before its code, counting doc comments, rustfmt's line breaks, and tests at least the size of what decides or detects: code 1,575 (`tetera-core`: units 110, geometry 230, time and the clock 280, IDs 90, errors 120, log records and the ring 170; `tetera-log`: configuration 80, the layer 130, the rotating file 125, journald 130, set-up 110) · tests 1,250 · examples 170 · docs-as-code 145 · glue 40 = **3,180**, against a first estimate of 1,570. Over 2,000: **the owner kept it whole.** **The owner also chose in-house log writers:** a size-based rotating file, and journald over its native protocol, since `tracing-appender` rotates only by time and `tracing-journald` maps priority by level only, so it can't send a critical record as CRIT (2) |
| 2026-11-26 | **P1.02 measured 3,674 lines against its second estimate of 3,180 (×1.16):** code 2,050, tests 1,349. Ten transitive crates pinned back to releases at least two weeks old ([notes](m1/notes/P1.02-core-types-and-logging.md#size)) |
| 2026-11-26 | **P1.03's second estimate,** before its code: code 860 (formats and layout 220, binning 40, metadata 120, durations as ms in serde 30, the pool and frames 260, views and bit scaling 130, the allocator 60) · tests 800 · examples 110 · docs-as-code 25 · glue 20 = **1,815**, against a first estimate of 1,220. Under 2,000, so the phase stays whole |
| 2026-11-27 | **P1.03 measured 1,741 lines against its second estimate of 1,815 (×0.96):** code 988, tests 630 ([notes](m1/notes/P1.03-the-frame-model.md#size)) |
| 2026-11-27 | **P1.04's second estimate,** before its code: about 2,670 (code 1,355 · tests 1,000 · examples 190 · docs-as-code 85 · glue 40). Over 2,000: **the owner split it** into P1.04a (backends, detection, buffers, pinned memory, the WSL2 feature check) and P1.04b (the kernel build, the twin harness, VRAM budgets). 61 phases, M1 24 |
| 2026-11-27 | **P1.04a's second estimate:** code 760 (backends and selection 180, detection 150, buffers and streams 200, pinned memory 110, the WSL2 feature check 120) · tests 400 · examples 100 · docs-as-code 60 · glue 20 = **1,340**. CUDA toolkit 13.3.1 (2026-06-23), the newest in NVIDIA's WSL-Ubuntu repository; `cudarc` 0.19.10 (2026-09-24); `rayon` 1.12.0 (2026-04-14) |
| 2026-11-27 | **P1.04a measured 1,349 lines against its second estimate of 1,340 (×1.01).** All five WSL2 CUDA features work on this PC; the gate's G1c now lints, tests and smokes CUDA code with its feature on ([notes](m1/notes/P1.04a-compute-backends.md)) |
| 2026-11-27 | **P1.04b's second estimate,** before its code: code 625 (`build.rs` 90, loading and launching kernels 150, the scale pair 90, the twin harness 120, VRAM budgets 160, the kernel 15) · tests 650 · examples 100 · docs-as-code 25 · glue 20 = **1,420**, against 1,310 from P1.04's split. Under 2,000, so the phase stays whole |
| 2026-11-27 | **P1.04b measured 1,405 lines against its second estimate of 1,420 (×0.99).** Kernels are built as fat binaries (`-arch=all-major`), not PTX, which a driver older than the toolkit refuses (§6.6 updated, ADR-0010); copies with pinned memory now wait until they are done, a fix to P1.04a ([notes](m1/notes/P1.04b-kernels-and-the-twin-harness.md)) |
| 2026-11-27 | **P1.05's second estimate,** before its code: about 3,140 (code 1,790 · tests 1,100 · examples 150 · docs-as-code 50 · glue 50). Over 2,000: **the owner split it** into P1.05a (the Bayer split and both demosaics) and P1.05b (binning, resize, the display transform and JPEG). Binning moved from the ready split's first half to its second, so that both fit. 62 phases, M1 25 |
| 2026-11-27 | **P1.05a's second estimate:** code 1,020 (the crate and its images 150, the Bayer split and superpixel 170, bilinear 260, Malvar–He–Cutler 350, dispatch and the Bayer phase 90) · tests 650 · examples 120 · docs-as-code 30 · glue 40 = **1,860** |
| 2026-11-27 | **P1.05a measured 2,552 lines against its second estimate of 1,860 (×1.37),** over the 2,000 cap: code 1,270, tests 1,043. The tests grew with the CUDA twins and the mutants' findings; estimates for phases with twins now count tests at about the code's size. The imaging kernels live in `tetera-compute`, since launching one is unsafe (§6.2 updated) ([notes](m1/notes/P1.05a-bayer-and-demosaic.md#size)) |
| 2026-11-27 | **The owner's standing approval to the end of P1.18:** each phase is merged once its gate passes; estimates over 2,000 are split by the agent; Checkpoints A and B are run and recorded by the agent, and the owner runs all three demos at C; teta-wot gaps go upstream as U-phases under the same approval; P1.13's systemd unit is tested as a user service, and the owner installs the system one at C |
| 2026-11-27 | **P1.05b's second estimate,** before its code, counting tests at about the code's size (P1.05a's lesson): code 845 (binning 200, resize and its weight tables 285, the display transform 180, JPEG 70, device images of any element and dispatch 110) · tests 850 · examples 110 · docs-as-code 45 · glue 30 = **1,880**, against 1,370 from P1.05's split. Under 2,000, so the phase stays whole. **JPEG through libjpeg-turbo** (`turbojpeg` 1.5.1), the owner's choice: the pure-Rust `jpeg-encoder` 0.7.1 took 13.5 ms for 1920 × 1280 at quality 80, against the 10 ms budget. It needs `nasm`, which the owner installs |
| 2026-11-27 | **P1.05b measured 2,238 lines against its second estimate of 1,880 (×1.19),** over the 2,000 cap: code 1,022, tests 1,002. The kernels' safe launches, each checking what its `SAFETY` comment relies on, took about 80 lines each; later estimates count them. JPEG at 1920 × 1280, quality 80: 4.8 ms ([notes](m1/notes/P1.05b-binning-resize-display-transform-and-jpeg.md#size)) |
| 2026-11-27 | **P1.06's second estimate,** before its code, counting tests at the code's size and about 80 lines a safe launch: about 2,490 (code 1,160 · tests 1,100 · examples 160 · docs-as-code 40 · glue 30). Over 2,000: **split by the agent** under the owner's standing approval, along its ready split, into P1.06a (dark, flat, white balance and CCM, `IspParams`, the unfused chain) and P1.06b (the fused kernel, its equivalence, ADR-0011). 63 phases, M1 26 |
| 2026-11-27 | **P1.06a's second estimate:** code 790 (dark subtraction and its matching 205, the flat field and its gains 215, white balance, CCM and the sRGB curve 220, `IspParams` and the unfused chain 150) · tests 790 · examples 100 · docs-as-code 25 · glue 25 = **1,730** |
| 2026-11-27 | **P1.06a measured 2,315 lines against its second estimate of 1,730 (×1.34),** over the 2,000 cap: code 1,038, tests 974, examples 280. GPU phases keep landing at 1.2–1.4 times their estimates; later estimates multiply by 1.3 before comparing with the cap. **The chain resizes before colour,** in linear light: plan D7 and P1.06b's spec give the new order ([notes](m1/notes/P1.06a-dark-flat-and-colour.md#size)) |
| 2026-11-27 | **P1.06b's second estimate,** before its code: code 660 (the demosaic's device code shared through a header, which `build.rs` inlines for NVRTC, 40; the fused kernel, 350, tiled through shared memory if a direct one misses 10 ms; its launch and parameters 150; the fused path and the equivalence check in `tetera-imaging` 120) · tests 500 · examples 80 · docs-as-code 20 · glue 10 = **1,270**, about 1,650 at P1.06a's ×1.3. Under 2,000, so the phase stays whole |
| 2026-11-27 | **P1.06b measured 1,113 lines against its second estimate of 1,270 (×0.88):** the direct fused kernel met the 10 ms budget (4–5 ms for 20 MP to 1920 × 1280), so no tiling. It matches the unfused chain exactly (ADR-0011; [notes](m1/notes/P1.06b-the-fused-kernel.md#size)) |
| 2026-11-27 | **P1.07's second estimate,** before its code: about 2,850 (code 1,290 · tests 1,200 · examples 270 · docs-as-code 50 · glue 40). Over 2,000, and its ready split's second half still 2,380 at ×1.3: **split by the agent** under the owner's standing approval into P1.07a (denoise), P1.07b (PSFs and Richardson–Lucy on the CPU) and P1.07c (Richardson–Lucy on the GPU). 65 phases, M1 28 |
| 2026-11-27 | **P1.07a's second estimate:** code 450 (temporal averaging 160, the bilateral filter and its weight tables 290) · tests 420 · examples 120 · docs-as-code 20 · glue 10 = **1,020**, 1,330 at ×1.3. Its behaviour spec, committed with this estimate, chooses the bilateral filter over non-local means |
| 2026-11-27 | **P1.07a measured 1,430 lines against its second estimate of 1,020 (×1.40):** code 683, tests 584. Averaging 8 frames gains 9.0 dB, √8's; the bilateral filter keeps edges and smooths flat regions. Both are exact twins on CUDA ([notes](m1/notes/P1.07a-denoise.md#size)) |
| 2026-11-27 | **P1.07b's second estimate,** before its code: code 610 (PSFs 310: Bessel functions, Airy, scalar diffraction through focus, an NPY loader; Richardson–Lucy 300: N-dimensional FFTs over `rustfft`, padding, the iteration, total variation) · tests 610 · examples 130 · docs-as-code 25 · glue 20 = **1,395**, 1,810 at ×1.3. Under 2,000, so the phase stays whole. Its behaviour spec, committed with this estimate, states the tolerance P1.07c's GPU twin must meet. `rustfft` 6.4.1 (MIT or Apache-2.0) |
| 2026-11-27 | **P1.07b measured 1,835 lines against its second estimate of 1,395 (×1.32):** code 923, tests 674. Richardson–Lucy lowers the error against the truth: from 63.2 to 59.0 on the example's specimen, 57.9 with total variation. It is invariant to the PSF's scale, so the flux was broken on purpose by dropping the correlation step instead ([notes](m1/notes/P1.07b-psfs-and-richardson-lucy.md#size)) |
| 2026-11-27 | **P1.07c's second estimate,** before its code: code 655 (in `tetera-compute`: seven element-wise kernels, about 110 lines of CUDA, their safe launches about 45 lines each, and a cuFFT plan 60; in `tetera-imaging`, `DeviceDeconvolution` and the dispatch 170; the padding's geometry moves to `tetera-compute` for both backends to share) · tests 655 · examples 90 · docs-as-code 15 · glue 15 = **1,430**, 1,860 at ×1.3. Under 2,000, so the phase stays whole, against 650 from P1.07's split: each kernel is a launch of its own, so each can be twinned with its CPU step |
| 2026-11-27 | **P1.07c measured 1,404 lines against its second estimate of 1,430 (×0.98):** code 715, tests 576. Each element-wise step matches its CPU twin bit for bit; the whole iteration agrees with the CPU to about 1e-6 relative, against the spec's 1e-3. 20 iterations at 20 MP take about 350 ms on the GPU ([notes](m1/notes/P1.07c-richardson-lucy-on-the-gpu.md#size)) |
| 2026-11-27 | **P1.08's second estimate,** before its code, counting tests at the code's size: about 5,070 (code 2,330 · tests 2,330 · examples 280 · docs-as-code 85 · glue 45), against 1,880 at first. The stock nodes need a wrapper each, and GPU residency a device path for each. Over 2,000, and its ready split's halves still about 3,950 and 2,640 at ×1.3: **split by the agent** under the owner's standing approval into P1.08a (the model, recipes, validation and the CPU executor), P1.08b (the stock nodes and live runs), P1.08c (GPU residency and fusion) and P1.08d (batch runs and tiling). P1.14a now depends on P1.08c, and P1.19 on P1.08d. 68 phases, M1 31 |
| 2026-11-27 | **P1.08a's second estimate:** code 700 (ports, values, descriptors and the `Node` trait 180; recipes and their schema 110; validation and the order 230; the registry and two glue nodes 80; the CPU executor 100) · tests 700 · examples 60 · docs-as-code 30 · glue 20 = **1,510**, 1,960 at ×1.3 |
| 2026-11-27 | **P1.08a measured 2,447 lines against its second estimate of 1,510 (×1.62),** over the 2,000 cap: code 1,245, tests 945. Validation that says every problem once, precisely, took 459 lines alone. P1.08b–d's second estimates count messages and checks at this rate ([notes](m1/notes/P1.08a-the-pipeline-model.md#size)) |
| 2026-11-27 | **P1.08b's second estimate,** before its code, at P1.08a's rate: every stock node and live runs came to about 1,760 (code 785 · tests 785 · examples 150 · docs-as-code 25 · glue 15), 2,290 at ×1.3. Over 2,000: **re-split by the agent** under the owner's standing approval. P1.08b keeps the raw path's ten nodes, with an encoded image as a port type: code 620 · tests 620 · examples 120 · docs-as-code 20 · glue 10 = **1,390**, 1,810 at ×1.3. The denoise and deconvolution nodes join live runs in a new P1.08d (900), after P1.08c; batch runs and tiling become P1.08e. P1.14a now depends on P1.08d, and P1.19 on P1.08e. 69 phases, M1 32 |
| 2026-11-27 | **P1.08b measured 1,346 lines against its second estimate of 1,390 (×0.97):** code 577, tests 591. The live chain's recipe gives exactly the preview `Isp::run` gives, on either backend; on CUDA it is slower than the CPU until P1.08c keeps data on the GPU ([notes](m1/notes/P1.08b-the-raw-paths-nodes.md#size)) |
| 2026-11-27 | **P1.08c's second estimate,** before its code: code 670 (values on the device, and the copies counted, 150; eight device paths, short since `tetera-imaging` has each `_device` function, 120; the executor's residency 180; the fusion pass 220) · tests 670 · examples 70 · docs-as-code 20 · glue 10 = **1,440**, 1,870 at ×1.3. Under 2,000, so the phase stays whole |
| 2026-11-27 | **P1.08c measured 1,528 lines against its second estimate of 1,440 (×1.06):** code 738, tests 744. On the GPU the live chain copies only the frame up and the preview down; the fused kernel replaces it and gives the same preview. Held inputs, added to the scope, make constant masters cost nothing after the first run ([notes](m1/notes/P1.08c-gpu-residency-and-fusion.md#size)) |
| 2026-11-27 | **P1.08d's second estimate,** before its code: code 400 (three nodes 210; live runs 190) · tests 400 · examples 80 · docs-as-code 15 · glue 5 = **900**, 1,170 at ×1.3, as P1.08b's re-split estimated |
| 2026-11-27 | **P1.08d measured 1,054 lines against its second estimate of 900 (×1.17):** code 394, tests 550. Every stock node is in the registry. Live runs keep one frame waiting at most, the latest; the live chain runs live at 14.5 fps on CUDA, every frame ([notes](m1/notes/P1.08d-denoise-and-deconvolution-nodes-and-live-runs.md#size)) |
| 2026-11-27 | **P1.08e's second estimate,** before its code: code 340 (batch runs 40; each step's reach 60; the halo 40; tiles cut and stitched 120; the tiled run 80) · tests 340 · examples 80 · docs-as-code 15 · glue 5 = **780**, 1,014 at ×1.3 |
| 2026-11-27 | **P1.08e measured 861 lines against its second estimate of 780 (×1.10):** code 326, tests 379. Tiled runs give exactly the whole frame's outputs. P1.08's five phases came to 7,236 lines, against 5,070 at its second estimate and 1,880 at its first: the model's validation and the GPU's residency were most of the difference ([notes](m1/notes/P1.08e-batch-runs-and-tiling.md#size)) |
| 2026-11-27 | **P1.09's second estimate,** before its code, counting tests at the code's size: about 2,190 (code 1,120 · tests 900 · examples 100 · docs-as-code 40 · glue 30), 2,850 at ×1.3. Over 2,000: **split by the agent** under the owner's standing approval into P1.09a (the camera, its fake and contract suite, ADR-0013) and P1.09b (the stage, the objectives and the light, the fake stage and its suite). P1.10 now depends on P1.09b. 70 phases, M1 33 |
| 2026-11-27 | **P1.09a's second estimate:** code 550 (events and errors 100; the `Camera` trait, capabilities and configuration 250; the fake camera 200) · tests 500 · examples 60 · docs-as-code 20 · glue 20 = **1,150**, 1,495 at ×1.3 |
| 2026-11-27 | **P1.09a measured 1,775 lines against its second estimate of 1,150 (×1.54):** code 670, tests 938. The contract suite counts as tests, and has tests of its own, written for the mutants: a camera flawed on purpose fails each check ([notes](m1/notes/P1.09a-the-camera.md#size)) |
| 2026-11-27 | **P1.09b's second estimate:** code 600 (the `Stage` trait, its capabilities, readings and events 180; the fake stage 250; the objective catalogue and mount 100; illumination 70) · tests 750 (the contract suite 250, a flawed stage for each check 200, unit tests 300) · examples 80 · docs-as-code 20 · glue 40 = **1,490**, 1,937 at ×1.3, up from 1,170 at the split: P1.09a's suite needed tests of its own. New dependency: `toml` 1.2.1, for the objective catalogue |
| 2026-11-27 | **P1.09b measured 2,311 lines against its second estimate of 1,490 (×1.55):** code 969, tests 1,115. The fake stage's timed motions and faults, and the catalogue's and the light's checks, were most of the difference. P1.09's two phases came to 4,086 lines, against about 2,190 at its second estimate ([notes](m1/notes/P1.09b-the-stage-the-objectives-and-the-light.md#size)) |
| 2026-11-27 | **P1.10's second estimate,** before its code: about 2,510 (code 1,100 · tests 1,150 · examples 180 · docs-as-code 40 · glue 40), 3,263 at ×1.3. Over 2,000: **split by the agent** under the owner's standing approval into P1.10a (the simulated clock and motion profiles, ADR-0014) and P1.10b (the virtual stage). P1.12 now depends on P1.10b. 71 phases, M1 34 |
| 2026-11-27 | **P1.10a's second estimate:** code 450 (the clock 200; motion profiles 250) · tests 500 · examples 80 · docs-as-code 20 · glue 30 = **1,080**, 1,404 at ×1.3 |
| 2026-11-27 | **P1.10a measured 1,077 lines against its second estimate of 1,080 (×1.00):** code 431, tests 490. The property tests found two rounding faults before the code was committed ([notes](m1/notes/P1.10a-the-simulated-clock-and-motion-profiles.md#size)) |
| 2026-11-27 | **P1.10b's second estimate:** code 670 (configuration 80; the plan and grblHAL's states 150; moves, jogs, holds, homing and faults 200; reports, the track and events 120; its thread 40; the `Stage` trait 80) · tests 650 · examples 120 · docs-as-code 20 · glue 20 = **1,480**, 1,924 at ×1.3 |
| 2026-11-27 | **P1.10b measured 1,500 lines against its second estimate of 1,480 (×1.01):** code 738, tests 577. P1.10's two phases came to 2,577 lines, against about 2,510 at its second estimate ([notes](m1/notes/P1.10b-the-virtual-stage.md#size)) |
| 2026-11-27 | **P1.11's second estimate,** before its code: about 2,830 (code 1,570 · tests 850 · examples 280 · docs-as-code 80 · glue 50), 3,679 at ×1.3. Over 2,000: **split by the agent** under the owner's standing approval as its ready split proposed, into P1.11a (the model on the CPU, the behaviour spec, ADR-0015) and P1.11b (the GPU kernel and the tile cache). P1.12 now depends on P1.11b. 72 phases, M1 35 |
| 2026-11-27 | **P1.11a's second estimate:** code 820 (hashing and noise 150; the section and its tissue 450; colour 60; rendering 160) · tests 450 · examples 160 · docs-as-code 40 · glue 20 = **1,490**, 1,937 at ×1.3 |
| 2026-11-27 | **P1.11a measured 1,728 lines against its second estimate of 1,490 (×1.16):** code 776, tests 697. A golden test pins the procedural model, which property tests alone couldn't: the first mutants run missed 339 of its constants ([notes](m1/notes/P1.11a-the-he-sample-on-the-cpu.md#size)) |
| 2026-11-27 | **P1.11b's second estimate:** code 800 (the CUDA kernels 450; launching them and half precision 100; tiles and the cache 250) · tests 400 · examples 80 · docs-as-code 30 · glue 30 = **1,340**, 1,742 at ×1.3, as at the split |
| 2026-11-27 | **P1.11b measured 1,524 lines against its second estimate of 1,340 (×1.14):** code 977, tests 389. The GPU twin agrees with the CPU within 6e-4 OD, and renders a 512 × 512 region at 50× in 1.87 ms. P1.11's two phases came to 3,252 lines, against about 2,830 at its second estimate ([notes](m1/notes/P1.11b-the-he-sample-on-the-gpu-and-its-tiles.md#size)) |
| 2026-11-27 | **P1.12's second estimate,** before its code: about 2,960 (code 1,650 · tests 900 · examples 250 · docs-as-code 100 · glue 60), 3,848 at ×1.3. Over 2,000: **split by the agent** under the owner's standing approval as its ready split proposed, into P1.12a (optics and light, the field the sensor sees, ADR-0016) and P1.12b (the virtual camera, Checkpoint A). Later phases that depended on P1.12 now depend on P1.12b. 73 phases, M1 36 |
| 2026-11-27 | **P1.12a's second estimate:** code 850 (the field of view and depth groups 120; blur, vignetting and illumination 150; the CPU field 150; the GPU's kernels 250 and their launch 100; `VirtualIllumination` 80) · tests 450 · examples 100 · docs-as-code 40 · glue 30 = **1,470**, 1,911 at ×1.3 |
| 2026-11-27 | **P1.12a measured 2,290 lines against its second estimate of 1,470 (×1.56):** code 1,149, tests 833. A full field still takes 9, 19 and 39 ms at 5×, 20× and 50× on the GPU, within the 40 ms budget; moving, 50× runs 1 to 6 ms over ([notes](m1/notes/P1.12a-optics-and-light-the-field-the-sensor-sees.md#size)) |
| 2026-11-27 | **P1.12b's second estimate,** before its code: about 1,660 (code 920 · tests 500 · examples 150 · docs-as-code 60 · glue 30), 2,158 at ×1.3. Over 2,000: **split by the agent** under the owner's standing approval into P1.12b (the sensor and motion) and P1.12c (the virtual camera, Checkpoint A). P1.13 now depends on P1.12c. 74 phases, M1 37 |
| 2026-11-27 | **P1.12b's second estimate, as split:** code 600 (the sensor 200; its kernel 120 and launch 60; motion and the rolling shutter 120; binned fields 40; the stage's path 60) · tests 400 · examples 100 · docs-as-code 30 · glue 20 = **1,150**, 1,495 at ×1.3 |
| 2026-11-27 | **P1.12b measured 1,822 lines against its second estimate of 1,150 (×1.58):** code 698, tests 777, examples 317. The resampling kernel no longer divides in double precision, so a full field takes half its time: 5, 10 and 25 ms at 5×, 20× and 50× still, and 50× now within the 40 ms budget moving, closing P1.12a's gap. A raw frame at 20×, field and sensor, takes 27 ms still and 33 ms jogging ([notes](m1/notes/P1.12b-the-sensor-and-motion.md#size)) |
| 2026-11-27 | **P1.12c's second estimate,** before its code: code 700 (modes, rates and capabilities 100; the frame loop on the clock 250; the scene and its motion 120; rendering on either backend into the pool 120; the SDK's processing 60; configuration 50) · tests 450 · examples 200 · docs-as-code 60 · glue 30 = **1,440**, 1,872 at ×1.3, against 1,190 from P1.12b's split. P1.13's section now names P1.12c as its dependency, as the index did |
| 2026-11-28 | **P1.12c measured 2,009 lines against its second estimate of 1,440 (×1.40):** code 865, tests 781, examples 346. **Checkpoint A passed:** G2 on a fresh clone, and the virtual MIChrome 20 live on the GPU at every mode's rate. A still full frame takes 17 to 29 ms; jogging at 20×, within 40 ms up to 250 µm/s, about 50 ms at 500 µm/s and 75 ms at 1 mm/s, still at the full rate ([notes](m1/notes/P1.12c-the-virtual-camera.md#size)) |
| 2026-11-28 | **P1.13's first estimate** is 1,980 lines, 2,574 at ×1.3. Over 2,000: **split by the agent** under the owner's standing approval, as its ready split proposed, into P1.13a (the server, configuration, systemd, and the `system` and `simulation` Things) and P1.13b (the camera, stage, objective and illumination Things). P1.14a and P1.15a now depend on P1.13b. 75 phases, M1 38 |
| 2026-11-28 | **P1.13a's second estimate,** before its code: code 730 (the command line, configuration, data roots and shutdown 250; the instrument from configuration 150; error mapping 60; `system` 150; `simulation` 120) · tests 350 · docs-as-code 200 · glue 40 = **1,320**, 1,716 at ×1.3 |
| 2026-11-28 | **P1.13a measured 2,527 lines against its second estimate of 1,320 (×1.91),** over the 2,000 cap: code 1,235, tests 976. The instrument's assembly from configuration took twice its estimate, and the tests each Thing over HTTP, each bad configuration, and the binary as a subprocess. The server serves `system` and `simulation` on teta-wot v0.2.0; under systemd it restarts after it is killed; Windows reaches it at `localhost:8310` ([notes](m1/notes/P1.13a-the-server-configuration-and-systemd.md#size)) |
| 2026-11-28 | **P1.13b's second estimate,** before its code: code 700 (`camera` 230, `stage` 230, `objective` 60, `illumination` 90, a stepped clock and the registration 90) · tests 550 · docs-as-code 80 · glue 20 = **1,350**, 1,755 at ×1.3, against 1,100 from P1.13's split |
| 2026-11-28 | **P1.13b measured 1,332 lines against its second estimate of 1,350 (×0.99):** code 698, tests 594. The camera, stage, objective and illumination are Things; a move through HTTP takes the stage's own time, and its position is watched as it goes ([notes](m1/notes/P1.13b-the-device-things.md#size)) |
| 2026-11-28 | **P1.14a's second estimate,** before its code: code 710 (the frame bus 200, the preview session 280, the live statistics 220, the binned live mode 10) · tests 450 · examples 200 · docs-as-code 40 · glue 30 = **1,430**, 1,859 at ×1.3, against 1,050 first |
| 2026-11-28 | **P1.14a measured 2,346 lines against its second estimate of 1,430 (×1.64):** code 1,092, tests 934. The preview session and the live statistics are threads with their own state and timing, and their tests drive them through time. The frame bus, preview sessions and live statistics, before any network ([notes](m1/notes/P1.14a-the-frame-bus-and-the-preview-pipeline.md#size)) |
| 2026-11-28 | **P1.14b's second estimate,** before its code, counting tests at the code's size: code 760 · tests 760 · examples 450 · docs-as-code 80 · glue 30 = 2,080, 2,704 at ×1.3, against 1,150 first. Over 2,000: **split by the agent** under the owner's standing approval. P1.14b, the preview stream: code 560 (the protocol 230, the `preview` Thing 280, the camera's stream into the bus 50) · tests 560 · examples 150 · docs-as-code 40 · glue 20 = **1,330**, 1,729 at ×1.3. P1.14c, MJPEG and the live-view page, with Checkpoint B: **750**. 76 phases, M1 39 |
| 2026-11-28 | **P1.14b measured 1,399 lines against its second estimate of 1,330 (×1.05):** code 565, tests 623. The `preview` Thing streams the camera over a WebSocket, paced by acknowledgements and lowered on a slow link: 51 frames a second, 34 ms from exposure to receipt, on localhost ([notes](m1/notes/P1.14b-the-preview-stream.md#size)) |
| 2026-11-28 | **P1.14c's second estimate,** before its code, counting tests at the code's size: code 230 (MJPEG 120, the live statistics on the `preview` Thing 50, the page's route and the server's wiring 60) · tests 230 · examples 300 (the page) · docs-as-code 40 · glue 10 = **810**, 1,053 at ×1.3, against 750 first. The page also takes the clocks' disagreement out of its latency (ADR-0019) |
| 2026-11-28 | **P1.14c measured 709 lines against its second estimate of 810 (×0.88):** code 232, tests 263, the page 202. **Checkpoint B holds:** live H&E in a browser page while jogging, from the server, at 48 to 49 fps by Windows' clock and 32 to 49 ms from exposure to paint. WSL2's monotonic clock runs at 0.90 of Windows' on this PC, so the header now carries the server's own latency (ADR-0019) ([notes](m1/notes/P1.14c-mjpeg-and-the-live-view-page.md#checkpoint-b)) |
| 2026-11-28 | **P1.15a's second estimate,** before its code, counting tests at the code's size: code 620 (the job model 90; the service, its hardware queue, its compute pool on a VRAM budget, and cancel 260; the history in SQLite and its pruning 140; the `jobs` Thing 130) · tests 620 · examples 100 · docs-as-code 40 · glue 30 = **1,410**, 1,833 at ×1.3, against 800 first. `rusqlite` 0.42.0 (bundled), released 2026-11-11, is its new dependency |
| 2026-11-28 | **P1.15a measured 1,900 lines against its second estimate of 1,410 (×1.35):** code 994, tests 709. Hardware jobs one at a time, compute jobs on a pool within a VRAM budget, cancel within a second, and a history in SQLite that survives a restart; the `jobs` Thing ([notes](m1/notes/P1.15a-the-job-service.md#size)) |
| 2026-11-28 | **P1.15b's second estimate,** before its code, counting tests at the code's size: code 1,320 · tests 1,320 · examples 220 · docs-as-code 110 · glue 60 = 3,030, 3,939 at ×1.3, against 1,550 first; its ready split's first half alone was still 2,015 at ×1.3. Over 2,000: **split by the agent** under the owner's standing approval into three. P1.15b, the dataset store: code 520 (the index 150, folders, metadata and thumbnails 120, OME-Zarr through `zarrs` 200, the store 50) · tests 520 · examples 80 · docs-as-code 40 · glue 30 = **1,190**, 1,547 at ×1.3. P1.15c, the recorder and ingest: **880**. P1.15d, capture and its Things: **960**. P1.16 now depends on P1.15d. 78 phases, M1 41 |
| 2026-11-28 | **P1.15b measured 1,775 lines against its second estimate of 1,190 (×1.49):** code 948, tests 656. Projects of datasets in OME-Zarr v3 with OME-NGFF 0.5's metadata, read back exactly, their index in `tetera.db`; nothing half written is ever listed ([notes](m1/notes/P1.15b-the-dataset-store.md#size)) |
| 2026-11-28 | **P1.15c's second estimate,** before its code, counting tests at the code's size: code 420 (the frame log 200, the recorder 120, ingest 100) · tests 420 · examples 100 · docs-as-code 30 · glue 10 = **980**, 1,274 at ×1.3, against 880 first |
| 2026-11-28 | **P1.15c measured 1,265 lines against its second estimate of 980 (×1.29):** code 648, tests 400. The recorder takes every frame of the camera's 289 MB/s onto WSL2's ext4 disk, buffering 16 to ride out the disk's stalls; ingest writes the log into a dataset as a compute job ([notes](m1/notes/P1.15c-the-recorder-and-ingest.md#size)) |
| 2026-11-28 | **P1.15d's second estimate,** before its code, counting tests at the code's size: code 480 (capture 200, the Things and the thumbnail's route 220, the server's wiring 60) · tests 480 · examples 80 · docs-as-code 40 · glue 20 = **1,100**, 1,430 at ×1.3, against 960 first |
| 2026-11-28 | **P1.15d measured 1,877 lines against its second estimate of 1,100 (×1.71):** code 715, tests 827. A frame, a series or a burst into a dataset as a hardware job, the camera switched to full resolution in about 0.6 s and back; the `capture` and `datasets` Things and the thumbnail's route. Most of the overrun is tests on the fake camera, for what the mutants showed the virtual camera couldn't ([notes](m1/notes/P1.15d-capture-and-its-things.md#size)) |
| 2026-11-28 | **P1.16's second estimate,** before its code, counting tests at the code's size: code 840 (the green channel and the four measures 180; the search, its take-up against backlash, its fit and its failures 220; the probe it drives and its result 80; the instrument's probe, frames after the stage stops, 150; the job 50; the `autofocus` Thing 120; the depth of field 40) · tests 840 · examples 200 · docs-as-code 70 · glue 20 = 1,970, 2,561 at ×1.3, against 1,300 first. Over 2,000: **split by the agent** under the owner's standing approval. P1.16a, the focus measures and the search on synthetic curves, spec-first: **1,090**, 1,417 at ×1.3. P1.16b, autofocus on the instrument: **880**, 1,144 at ×1.3. P1.17 now depends on P1.16b. 79 phases, M1 42 |
| 2026-11-28 | **P1.16a measured 1,930 lines against its second estimate of 1,090 (×1.77):** code 756, tests 923. Four focus measures on the green channel, all peaking at the virtual section's middle, and a search through z against backlash, within a quarter of the depth of field in 100 of 100 trials at each objective. Its spec's fine sweep and fit were widened after the first runs, for broad peaks ([notes](m1/notes/P1.16a-focus-measures-and-the-search.md#size)) |
| 2026-11-28 | **P1.16b measured 985 lines against its estimate of 880 (×1.12):** code 315, tests 446. Autofocus on the virtual instrument as a job and the `autofocus` Thing: 100 of 100 within a quarter of the depth of field at 5× and at 50×, 3.0 s a search at 10×, and a blank field failing cleanly ([notes](m1/notes/P1.16b-autofocus-on-the-instrument.md#size)) |
| 2026-11-28 | **P1.17's second estimate,** before its code, counting tests at the code's size: code 960 (the planners 160; the plan's time 100; the stage's acceleration 20; the engine, pause, resume and cancel, and a dataset of tiles 320; a dataset's z axis 120; the z-scan 60; the `scan` Thing 180) · tests 960 · examples 220 · docs-as-code 70 · glue 20 = 2,230, 2,899 at ×1.3, against 1,530 first. Over 2,000: **split by the agent** under the owner's standing approval. P1.17a, scan planning and the stop-and-go engine, with ADR-0022: **1,370**, 1,781 at ×1.3. P1.17b, z-stacks and the `scan` Thing: **860**, 1,118 at ×1.3. P1.18 now depends on P1.17b. 80 phases, M1 43 |
| 2026-11-28 | **P1.17a measured 1,731 lines against its estimate of 1,370 (×1.26):** code 753, tests 832. Scans planned and run stop and go: an XY snake and z-scans, each with its estimated time; each tile the first full-resolution frame exposed a settle after the stage stopped, its position from the stage. A 5 × 5 snake at 10× within 1.5 % of its estimate, its positions at the simulator's truth; a cancel keeps the tiles taken. A camera mode now states its rate in 16-bit words ([notes](m1/notes/P1.17a-scan-planning-and-the-stop-and-go-engine.md#size)) |
| 2026-11-28 | **P1.17b measured 948 lines against its estimate of 860 (×1.10):** code 368, tests 358. A z-scan's dataset is a z-stack, one 3D array of c, z, y and x, its planes' step in its scale, read back whole; the `scan` Thing previews a plan, runs a scan as a job, pauses and resumes it, and says how far it has got. A 21-plane z-scan at 10× read back as 21 × 3648 × 5472 ([notes](m1/notes/P1.17b-z-stacks-and-the-scan-thing.md#size)) |
| 2026-11-28 | **P1.18's second estimate,** before its code, counting tests at the code's size: code 1,820 (the targets, a stage micrometer and a colour chart, on both backends 280; the simulator's truths, the sensor's fixed pattern and crosstalk, each objective's true magnification and the camera's rotation 120; the `simulation` Thing's targets and truths 160; the master dark and flat 140; phase correlation and the camera-to-stage affine 270; white balance, the CCM and ΔE00 230; calibration sets 180; the ISP's use of them 160; the `calibration` Thing 280) · tests 1,820 · examples 370 · docs-as-code 160 · glue 50 = 4,220, 5,486 at ×1.3, against 1,900 first. The first estimate had no truths in the simulator for the routines to find: its fixed pattern, crosstalk, magnification error and rotation. Over 2,000: **split by the agent** under the owner's standing approval, in three, as the ready split's two halves were each over 2,000 at ×1.3. P1.18a, calibration targets and the simulator's truths, spec-first, with ADR-0023: **1,320**, 1,716 at ×1.3. P1.18b, the calibration routines: **1,480**, 1,924 at ×1.3. P1.18c, calibration sets, the ISP and the `calibration` Thing, with Checkpoint C: **1,420**, 1,846 at ×1.3. 82 phases, M1 45 |
| 2026-11-28 | **P1.18a measured 2,190 lines against its estimate of 1,320 (×1.66):** code 957, tests 884. The simulator has calibration's truths: the sensor's fixed pattern and crosstalk, each objective's true magnification and the camera's rotation, ideal by default in `tetera-sim` and a fresh instrument's in `[simulator.truths]`; a stage micrometer and a 24-patch colour chart render on both backends, the GPU's within 4 × 10⁻⁷; the `simulation` Thing loads them and says the truths. The micrometer gives the pixel at 10× within 0.033 % and the angle within 0.003° ([notes](m1/notes/P1.18a-calibration-targets-and-the-simulators-truths.md#size)) |
| 2026-11-28 | **P1.18b measured 3,150 lines against its estimate of 1,480 (×2.13):** code 1,465, tests 1,425. The calibration routines find what the simulator set, from frames alone: at 10× on the GPU, every hot pixel; the blank field even to 0.36 % after the flat, 14.5 % before; the pixel within 0.005 % and the rotation within 0.003° from four stage moves, registered by phase correlation, weighted towards the low frequencies and refined over the overlap; and ΔE00 0.15 with the CCM, 4.31 with white balance alone ([notes](m1/notes/P1.18b-the-calibration-routines.md#size)) |
| 2026-11-28 | **P1.18c measured 2,316 lines against its estimate of 1,420 (×1.63):** code 1,179, tests 710. Each objective's calibration sets, in versions, in `tetera.db` and files; the live preview takes the fitted objective's current set, its dark, flat and colour, and captures and scans its pixel and version; the `calibration` Thing runs the routines as jobs, chooses a version and says a wizard's steps. Changing the objective changes the calibration the preview uses. Checkpoint C's demo, 10× calibrated, autofocus and a 5 × 5 scan, runs in 35 s on the GPU, and against the user unit; a scan's pixel and a GPU error left by a server's thread fixed on the way. **Checkpoint C is the owner's to run** ([notes](m1/notes/P1.18c-calibration-sets-the-isp-and-the-calibration-thing.md#size)) |
| 2026-11-28 | **Checkpoint C passed,** run by the owner at `eb0b3ab` from the installed system service, with A's and B's: G2 on a fresh clone; calibrating 10× through the `calibration` Thing, autofocus and a 5 × 5 scan; the live view's calibration following the fitted objective; the sets surviving a restart; the unit restarted after a kill, and stopped cleanly. Stage 1E is done ([notes](m1/notes/P1.18c-calibration-sets-the-isp-and-the-calibration-thing.md#checkpoint-c)) |
| 2026-11-28 | **The owner's standing approval to the end of Milestone 1, P1.19 to P1.21:** each phase is merged once its gate passes; estimates over 2,000 are split by the agent; teta-wot gaps go upstream as U-phases under the same approval. P1.20's power actions run only as dry runs, the service's restart on the user unit, and the owner installs the polkit rule and the Windows task and runs the four real actions at M1's close; status reads free space through `rustix`, already in the lock file through `tempfile`, and the GPU through `nvidia-smi`. P1.21's pull request waits for the owner's run of Checkpoints A, B and C, the milestone's demo and the power actions, recorded in it before it merges; no release tag |
| 2026-11-28 | **P1.19's second estimate,** before its code, counting tests at the code's size: code 1,650 (colour images in datasets 150; results, their provenance and reuse in the index 100; SHA-256 90; the provenance and its hash 70; the batch over a dataset as a compute job 240; recipes saved, read, changed and deleted 100; the `pipeline` Thing 250; TIFF and BigTIFF, written and read 330; OME-XML 110; PNG and TIFF of an image 60; exports as jobs, and their download 150) · tests 1,600 · examples 450 · docs-as-code 110 · glue 40 = 3,850, 5,005 at ×1.3, against 1,400 first. The first estimate had datasets holding only raw and grey frames, and nothing to hash or to write TIFF with; **no new dependencies**, with the owner's approval: SHA-256, TIFF, BigTIFF and OME-TIFF are written from their specifications, uncompressed, and PNG from the examples' writer. No new ADR: plan §6.11 decides results' place and provenance. Over 2,000: **split** in three, with the owner's approval. P1.19a, results and their provenance: **1,500**, 1,950 at ×1.3. P1.19b, the `pipeline` Thing: **880**, 1,144 at ×1.3. P1.19c, exports: **1,470**, 1,911 at ×1.3. 84 phases, M1 47 |
| 2026-11-29 | **P1.19a measured 3,558 lines against its estimate of 1,500 (×2.37):** code 1,438, tests 1,709. A recipe runs over a dataset as a compute job, given its calibration set's dark, flat and colour, in tiles on the GPU or whole; its results are datasets beside it, in colour if need be, with their provenance: the recipe as it ran, each node's version, the dataset and the set's version, named by SHA-256 over their canonical JSON. The same recipe and inputs reuse them. Over a 5 × 5 scan at full resolution on the RTX A2000, 0.46 s a frame whole and 0.49 s in tiles, the two the same sample for sample, and 5 ms reused ([notes](m1/notes/P1.19a-results-and-their-provenance.md#size)) |
| 2026-11-29 | **P1.19b measured 1,321 lines against its estimate of 880 (×1.50):** code 595, tests 556. The `pipeline` Thing: the node catalogue; Tetera's own recipes and those saved in `tetera.db`, each checked before it is saved, changed and deleted by name; a recipe run on a dataset as a compute job, checked first so what the batch refuses is refused before a job is queued, or the results there reused; and a dataset's results with their provenance. Over a 5 × 5 scan at full resolution through the Thing on the RTX A2000, 0.42 s a frame whole, the same in tiles, 4 ms reused ([notes](m1/notes/P1.19b-the-pipeline-thing.md#size)) |
| 2026-11-29 | **P1.19c measured 2,298 lines against its estimate of 1,470 (×1.56):** code 1,265, tests 923. Exports, written without a dependency: an OME-TIFF of a dataset or a result, its OME-XML naming the objective, the pixel and each plane's position, BigTIFF past 4 GB; a frame as TIFF or PNG; through the `datasets` Thing as compute jobs, and downloaded through a route. A 5 × 5 scan's result, 1.5 GB, exported, downloaded and read back in 5.0 s; Python's `tifffile` reads it as OME. **P1.19 came to 7,177 lines** over its three phases, against 3,850 at its second estimate. Fiji is the owner's, at M1's close ([notes](m1/notes/P1.19c-exports.md#size)) |
| 2026-11-29 | **P1.20's second estimate,** before its code, counting tests at the code's size: code 1,730 (status 640: the health model and roll-up, the camera's health with a stall the simulator injects, the stage, the GPU's VRAM and temperature, the disks, the jobs and WSL's clock and memory, and the `status` Thing; logs 360: queries, the tail, the files and the `logs` Thing; settings 390: TOML with a version for migrations, applied, and the `settings` Thing; power 340: two steps, the commands and the dry run, the four actions and the `power` Thing) · tests 1,730 · examples 260 · docs-as-code 140 · glue 90 = 3,950, 5,135 at ×1.3, against 1,780 first. The disks' free space is read as P1.13a's `system` Thing already reads it, through `df`, so `rustix`, which the owner approved for it, isn't needed. Over 2,000: **split by the agent** under the owner's standing approval, in three, as the ready split's first half, status and logs, was over 2,000 itself. P1.20a, status: **1,430**, 1,859 at ×1.3. P1.20b, logs and settings: **1,620**, 2,106 at ×1.3. P1.20c, power, with ADR-0024: **900**, 1,170 at ×1.3. 86 phases, M1 49 |
| 2026-11-29 | **P1.20a measured 1,374 lines against its estimate of 1,430 (×0.96):** code 629, tests 525. The `status` Thing reads six subsystems each second, the camera, the stage, the GPU through `nvidia-smi`, the disks, the jobs and WSL, each with its reasons, rolls them up into OK, Degraded or Fault, and sends an event on each change; the simulator stalls the camera on demand. A stall is a fault within 3 s. On this PC, WSL's wall clock is stepped forward about 1.65 s every 32 s, R11, and `wsl` says so ([notes](m1/notes/P1.20a-status.md#size)) |
| 2026-11-29 | **P1.20b measured 1,729 lines against its estimate of 1,620 (×1.07):** code 882, tests 661. The `logs` Thing searches the ring by level, target, time and text, tails each new record as an event, and lists the log's files, which a route downloads; the `settings` Thing keeps `settings.toml`, version 1, version 0 migrated: the log filter in force at once through a reloadable filter, the roots at the next start. The display defaults stay the preview's teta-wot setting, in the same folder. The manual test found `--data-root` left the log's files behind since P1.13a, now fixed ([notes](m1/notes/P1.20b-logs-and-settings.md#size)) |
| 2026-11-29 | **P1.20c measured 1,331 lines against its estimate of 900 (×1.48):** code 597, tests 504; docs-as-code 106 and glue 53 counted with ADR-0024, the install steps, the polkit rule and the Windows task's script. The `power` Thing restarts the service, restarts WSL through a Windows task, and reboots or shuts down Windows through `shutdown.exe`, each confirmed in two steps within 30 s, logged, with a dry run that runs nothing; only the server binary acts. The service restarted itself on a user unit, once the unit's `KillMode=mixed` kept its `systemctl` from being killed by the stop it asked for; the other three were dry runs, the owner's to run for real at M1's close ([notes](m1/notes/P1.20c-power.md#size)) |
| 2026-11-30 | **P1.21's second estimate,** before its code: code 820 (`cargo xtask perf` 260: the budgets of §6.15, six examples run in release and their `perf:` lines read, the baseline written with the machine it ran on; `cargo xtask soak` 500: the release server on a data root of its own, a preview client and a loop of captures, batches and scans over HTTP, the server's memory, VRAM, handles and disk sampled, a trend found by the Theil–Sen slope, and the report; the gate's G3 steps and the command line 40; a leak a feature injects, for the soak to catch, 20) · tests 320 · examples 80 · docs-as-code 40 · glue 20 = 1,280, 1,664 at ×1.3, against 950 first. Under 2,000: one phase |
| 2026-11-30 | **P1.21 measured 2,499 lines against its estimate of 1,280 (×1.95):** code 1,346, tests 1,035, the tests doubled by a fake server that G3's mutants asked for, to drive the soak's orchestration. `cargo xtask perf` judges §6.15's budgets from six examples' `perf:` lines: on the RTX A2000, eight met, and the virtual camera's full frame still (41 ms) and jogging at 1 mm/s (123 ms) missed and explained, as P1.12c measured them on the RTX 3070 Ti. `cargo xtask soak` finds growth by the Theil–Sen slope and its confidence interval; a leak injected on purpose was caught in five minutes. **Milestone 1:** P1.01 to P1.20c measured 88,186 lines against 65,500 estimated (×1.35); the [retrospective](m1/retrospective.md) has each phase, and what M2 inherits ([notes](m1/notes/P1.21-milestone-1-close.md#size)) |
| 2026-11-30 | **Milestone 1 closed:** the owner ran the milestone's demo on P1.21's branch after G3, and every step passed: Checkpoints A, B and C from the installed system service, P1.19c's OME-TIFF in Fiji with Bio-Formats, the status and the logs, and P1.20c's four power actions for real, the service and WSL restarted and Windows rebooted and shut down. P1.21 merged without a release tag; M2 starts with its own approval ([notes](m1/notes/P1.21-milestone-1-close.md#the-owners-checkpoints)) |
| 2026-11-30 | **Milestone 2's phase specs drafted** in [`m2/phases.md`](m2/phases.md) for the owner's review: the plan's eight phases split along their seams into 16, and P2.00 added for the status's false faults that M1's retrospective found; 17 phases, about 20,900 lines by first estimates, none over 2,000 at ×1.3. Questions Q53–Q62 asked with them, each with the answer the specs assume. 95 phases in all |
| 2026-11-30 | **The owner approved Milestone 2's specs,** with every answer they assumed: M2 split into 17 phases (Q53), P2.00 first (Q54); changes to extensions at the next start (Q55); ABI 1 growing until M2's close, then frozen (Q56); the `zip` crate, deflate only (Q57); NumPy and pytest for the Python SDK (Q58); a socket pair to each worker (Q59); `gpu` and `instrument` permissions (Q60); samples in `extensions/samples/` (Q61); extension workflows alone in the `workflows` Thing (Q62) |
| 2026-11-30 | **P2.00's second estimate,** before its code: code 180 (the hold: the hardware jobs running, the camera's rule told, its watch begun again when a hold ends, 80; the soak's watch of the status, a Fault failing it, 100) · tests 260 · examples 40 · docs-as-code 20 · glue 10 = **510** (660 at ×1.3), against 420 first. The soak watches the status, so that a Fault fails it and P2.00 can be shown done. A stall under a job is the job's to find, by its snap's time-out, not the status's: a paused scan holds the camera without a frame as long as its user likes |
| 2026-11-30 | **P2.00 measured 362 lines against its second estimate of 510 (×0.71):** code 127, tests 206. A hardware job running holds the camera: the status reads it OK, held by the job, however long the job waits, a paused scan included, and times its silence afresh when the job ends. The soak reads the status each second and fails on a Fault: broken on purpose, a 3-minute soak failed on 9 camera Faults; an hour's soak read 3,525 statuses, none at Fault ([notes](m2/notes/P2.00-the-status-while-a-job-holds-the-camera.md#size)) |
| 2026-12-01 | **The owner's standing approval for P2.01a–P2.03b,** the six phases of Rust extensions: each merged when its gate passes, a second estimate over 2,000 split along its seams, and a change to teta-wot, if one is needed, made as a U-phase and tagged |
| 2026-12-01 | **P2.01a's second estimate,** before its code: code 680 (the manifest and its checks 270; the reader, guarded, 230; the platform, from the library's ELF header, 50; the SHA-256 and the versions 50; a writer 80) · tests 580 · examples 110 · docs-as-code 40 · glue 40 = **1,450** (1,890 at ×1.3), against 1,250 first. The manifest is read in two steps, its `extension-api` first, so that a newer API's fields are refused by its range, not as unknown; every entry is unpacked through a limit, to nowhere, before anything is written; the hostile packages of the tests are written by hand, byte by byte, as no zip writer writes them |
| 2026-12-01 | **P2.01a measured 2,237 lines against its second estimate of 1,450 (×1.54):** code 939, tests 998. `tetera-ext` reads a `.tetx` and refuses a hostile one before anything is written, each refusal naming its guard: the directory's names, kinds, sizes and methods, the manifest read for its API first, every entry unpacked through a limit, and a Rust library's ELF header. `zip` 9.6.1 added, deflate only, with four of its dependencies held to versions two weeks old. ADR-0025 ([notes](m2/notes/P2.01a-packages-the-manifest-and-the-reader.md#size)) |
| 2026-12-01 | **P2.01b's second estimate, and its split:** P2.01b whole came to 2,260 (2,940 at ×1.3), against 1,480 first. The agent split it, under the owner's standing approval: **P2.01b, installed extensions:** code 580 (the folder and each extension's state 150; installing, unpacked into a fresh folder and renamed, the conflict, nothing half-done 200; enable, disable, remove and the list 80; the load plan, and what waits for a restart 150) · tests 600 · examples 130 · docs-as-code 30 · glue 10 = **1,350** (1,760 at ×1.3); **P2.01c, the `extensions` Thing,** the upload route and the status, **910** (1,180). P2.01a's ×1.54 is in these figures. 96 phases |
| 2026-12-01 | **P2.01b measured 1,296 lines against its second estimate of 1,350 (×0.96):** code 592, tests 522. Installed extensions in the data root, each change at the next start: a package unpacked into a fresh folder and renamed into place, its state written beside itself and renamed; a start carries out the removals, clears what a failure or a crash left, reads each manifest again and makes the load plan. A fault at each step leaves nothing, and a torn state is refused ([notes](m2/notes/P2.01b-installed-extensions.md#size)) |
| 2026-12-01 | **P2.01c's second estimate,** before its code: code 340 (the Thing and its views 170; the upload route, streamed under a limit, 110; the status's subsystem 30; the wiring 30) · tests 420 · examples 170 · docs-as-code 30 · glue 20 = **980** (1,270 at ×1.3), against 910 from P2.01b's split |
| 2026-12-01 | **P2.01c measured 1,114 lines against its second estimate of 980 (×1.14):** code 477, tests 345. The `extensions` Thing (installed, plan, pending; enable, disable, remove), `POST /extensions/packages`, streamed into the incoming folder under a 2 GiB limit, and the status's seventh subsystem, `extensions`. A package uploaded with `curl` loaded at the next start and was gone after a removal ([notes](m2/notes/P2.01c-the-extensions-thing.md#size)) |
| 2026-12-01 | **P2.02a's second estimate, and its split:** P2.02a whole came to 1,890 (2,460 at ×1.3), against 1,420 first. Every crate outside the five allowed unsafe code takes the workspace's lints, so a sample extension needs the SDK's glue from the start. The agent split it, under the owner's standing approval: **P2.02a, the C ABI, the loader and the description:** code 670 (ABI 1 whole 230; the host's table 100; the loader 180; the SDK's glue, `Extension` and `export!`, 160) · tests 480 · examples 130 · docs-as-code 50 · glue 50 = **1,380** (1,790 at ×1.3); **P2.02b, calls across the boundary: values and outputs, 1,070** (1,390); **P2.02c,** the SDK's node trait and `ext-invert`, P2.02b as specified, 1,360. 97 phases |
| 2026-12-01 | **P2.02a measured 1,953 lines against its second estimate of 1,380 (×1.42):** code 849, tests 791. ABI 1 laid out whole in `tetera-ext-sdk` and its layouts pinned; the loader checks a library, its symbol, its version before the rest of its table, and a description naming exactly its manifest's `provides`, failing the plan with why and never unloading; panics guarded on both sides; `export!`, so that `ext-hello` and the fixtures need no unsafe code. ADR-0026 ([notes](m2/notes/P2.02a-the-c-abi-the-loader-and-the-description.md#size)) |
| 2026-12-01 | **P2.02b's second estimate,** before its code: code 650 (the host's calls 170; its `output`, checked, 110; its owned values 50; the SDK's `Step` and glue 90; its checked input views 120; its output writers 110) · tests 700 · examples 100 · docs-as-code 40 · glue 30 = **1,520** (1,980 at ×1.3), against 1,070 from P2.02a's split: the views of each kind of value, both ways, came to more than the split guessed |
| 2026-12-01 | **P2.02b measured 2,084 lines against its second estimate of 1,520 (×1.37):** code 955, tests 986. An extension's node prepared into a step and run on the host's values: inputs lent read only, read through the SDK's checked views; outputs made by the host, each once, its size checked, gathered in order without a gap; a step released once; its failure or panic, and a panic in the host's `output`, the call's error. `ext-hello` runs `hello.greet`. Its mutants found cargo-mutants testing stale builds under WSL's clock steps (R11): the last run built each mutant from clean ([notes](m2/notes/P2.02b-calls-across-the-boundary-values-and-outputs.md#size)) |
| 2026-12-01 | **P2.02c's second estimate,** before its code: code 520 (`Node`, its descriptor and ports 160; the nodes as an extension and `export!(nodes: […])` 110; parameters and their schema 50; an in-memory host and `run_in_memory` 160; the host's version checked 20) · tests 550 · examples 150 · docs-as-code 50 · glue 40 = **1,310** (1,700 at ×1.3), against 1,360 first. `Data` moves to the SDK, about 280 lines moved, not counted |
| 2026-12-01 | **P2.02c measured 1,235 lines written against its second estimate of 1,310 (×0.94),** and 258 of `Data` moved: code 455, tests 518. `Node` in safe Rust, its descriptor in the pipeline's JSON, its parameters through serde and their schema; `export!(nodes: […])`; `run_in_memory` on an in-memory host with Tetera's rules; the SDK checks the host's version. `ext-invert` builds under `forbid(unsafe_code)` and inverts a frame through the loader. Two old tests made robust against load and WSL's clock ([notes](m2/notes/P2.02c-the-sdks-node-trait-and-ext-invert.md#size)) |
| 2026-12-02 | **P2.03a's second estimate,** before its code: code 620 (owned names 100; a node's extension in its descriptor 30; the node adapter 260; the nodes registered and checked 100; one registry shared 130) · tests 550 · examples 200 · docs-as-code 40 · glue 30 = **1,440** (1,870 at ×1.3), against 1,350 first |
| 2026-12-02 | **P2.03a measured 1,688 lines against its second estimate of 1,440 (×1.17):** code 572, tests 740. Owned names in the pipeline; an extension's node as a pipeline node, checked and registered at a start, an extension refused whole on a clash or a node it can't be; one registry for the `pipeline` Thing, its batches and the previews; the catalogue says each node's extension; a preview's own recipe, run on its image before it is encoded, so an extension's node reaches the live view. ADR-0012 amended ([notes](m2/notes/P2.03a-extension-nodes-in-the-registry-and-in-recipes.md#size)) |
| 2026-12-02 | **P2.03b's second estimate, and its split:** P2.03b whole came to 1,810 (2,350 at ×1.3), against 1,500 first. The agent split it, under the owner's standing approval, which covers both halves: **P2.03b, the GPU through the host's table:** code 690 (ABI 1's GPU functions 60; modules from bytes 40; the host's GPU functions under an extensions budget and the `gpu` permission 300; each extension's GPU state 70; the SDK's wrappers 220) · tests 560 · examples 120 · docs-as-code 40 · glue 30 = **1,440** (1,870 at ×1.3); **P2.03c, extension nodes on the GPU,** device values, backends and `ext-invert`'s kernel, **740** (960). 98 phases |
| 2026-12-02 | **P2.03b measured 3,224 lines against its second estimate of 1,440 (×2.24):** code 1,290, tests 1,699. ABI 1's host table grown in place by seven GPU functions; buffers the call's, under the extensions' one budget; modules from an extension's bytes, their headers checked against their lengths; kernels found by name with their parameters' sizes; launches counted and sized; the `gpu` permission; the SDK's safe wrappers; the extensions' budget kept on the instrument. Tests are over half the overrun, and `tetera-compute`'s part came to 260 lines against 40. The gate's stress runs found a race in `tetera-jobs`: a job's end could prune the job itself when its save outlasted the keep. ADR-0027 ([notes](m2/notes/P2.03b-the-gpu-through-the-hosts-table.md#size)) |
| 2026-12-02 | **P2.03c's second estimate,** before its code: code 650 (device kinds in ABI 1's values 30; the SDK's device inputs and outputs, their format, pitch and address, and an argument of one 150; a node's backends in the SDK 25; the host lending device inputs and making device outputs 160; a step's values on the host or the GPU 40; a GPU-only node unavailable without a GPU, in the catalogue, the plan and the run 70; the server saying why there is none 15; `ext-invert`'s kernel, its `build.rs` with nvcc, and its GPU path 160) · tests 600 · examples 90 · docs-as-code 45 · glue 25 = **1,410** (1,830 at ×1.3), against 740 first. P2.03b came to ×2.24, its tests three times their estimate, so this one's tests are counted at about the code's size. Under 2,000 at ×1.3: not split |
| 2026-12-02 | **P2.03c measured 1,478 lines against its second estimate of 1,410 (×1.05):** code 822, tests 554. ABI 1's device kinds, a frame or an image on the GPU by its address and pitch, in the same layout; a node on the CPU, the GPU or both, run on the GPU with the `gpu` permission, its inputs lent where they are and its outputs made there as the pipeline's own; without a GPU, a node on the GPU alone unavailable, the catalogue saying why; `ext-invert`'s kernel, compiled by its `build.rs` with nvcc, equal to its CPU path and copied only at a recipe's ends. ADR-0027 amended ([notes](m2/notes/P2.03c-extension-nodes-on-the-gpu.md#size)) |
| 2026-12-02 | **Flakes found by the gate, 114 lines: code 14, tests 100.** The virtual camera, let go after a stall, read the clock for its next frame after saying it was no longer stalled, so a test stepping the clock in between waited forever: it reads the clock first. The jobs' history and the datasets' index listed the newest first by `created`, which WSL's clock steps (R11) moved back in a G1 run: they list by id, a UUID v7, made in order by one process. The jobs tests aged jobs past their keep with fixed sleeps, which a clock stepped back outlasts: they wait for the wall clock. A job pruned by its own end, found too, was fixed in P2.03b. Each broken on purpose. Notes: [flakes found by the gate](m2/notes/flakes-found-by-the-gate.md) |
| 2026-12-02 | **Mutants built from clean, found in P2.02b (R11), 815 lines: code 317, tests 498.** WSL's clock steps can leave a mutated file older than its package's last build, and cargo-mutants then tests a stale binary: 9 of P2.02b's first 10 "missed" mutants were caught when built from clean. `cargo xtask mutants <its options>`, and G2's and G3's `--mutants`, run cargo-mutants through a wrapper in xtask that cleans each build's packages first, on the pinned toolchain. Broken on purpose with files dated 2001 before each build: plain, 2 of 2 mutants missed; through xtask, 2 of 2 caught. On P2.02b's `values.rs`, 0 missed of 109. G2 found the wrapper copied from a binary the gate's builds had replaced; it's copied from `/proc/self/exe` ([notes](m2/notes/mutants-built-from-clean.md)) |
| 2026-12-02 | **Simulator tests that hung, 18 lines, all tests.** A mutant that made the virtual camera's stream end at once hung its stall test, which waited with no limit, and cargo-mutants' timeout failed G2's mutants step. Its waits now fail after 5 s, and the stage tests' `stepping` ends when its thread does. Each broken on purpose: all hung before, all fail within seconds now. Notes: [simulator tests that hung](m2/notes/simulator-tests-that-hung.md) |
| 2026-12-02 | **Gates measured from `origin/main`, 114 lines: code 44, tests 70.** A gate measured its change from the local `main`, which git won't update from a worktree while the main checkout has it open, so a G2 ran mutants on a pull request already merged. The default is now `origin/main`, with no fetch, or `main` in a repository without it. Broken on purpose three ways, each caught. Notes: [gates measured from origin/main](m2/notes/gates-measured-from-origin-main.md) |
| 2026-12-02 | **P2.04a's second estimate, and its split:** P2.04a whole came to 2,730 (3,550 at ×1.3), against 1,260 first: the first counted neither the gate's steps and what reaches them, nor the checks on each side of the protocol, and its tests at less than the code's size. The agent split it, under the owner's standing approval, which covers both halves: **P2.04a, shared memory and the gate's Python step:** code 500 (segments and their mapping 230; a segment as a NumPy array 110; G1p's steps, what reaches them, and a step that runs uv 160) · tests 460 · examples 170 · docs-as-code 80 · glue 70 = **1,280** (1,660 at ×1.3); **P2.04b, the worker's protocol,** **1,450** (1,890). What were P2.04b and P2.04c are P2.04c and P2.04d. 99 phases |
| 2026-12-02 | **P2.04a measured 1,303 lines against its second estimate of 1,280 (×1.02):** code 421, tests 672. Shared-memory segments the host makes and owns, mapped in Python as NumPy arrays, an input read-only to the system; a 20 MP frame to Python and back unchanged, 11 ms in and 12 ms out; the gate's Python step; ADR-0028. cargo-mutants leaves out what git ignores, as it was copying other sessions' worktrees ([notes](m2/notes/P2.04a-shared-memory-and-the-gates-python-step.md#size)) |
| 2026-12-02 | **P2.04b's second estimate,** before its code: code 710 (the messages and their values 150; a step's values into segments and out of them 120; the framing, the channel and its calls 190; the worker's descriptor 50; the Python side's channel 120 and values 80) · tests 620 (Rust 400, pytest 220) · examples 120 · docs-as-code 40 · glue 10 = **1,500** (1,950 at ×1.3), against 1,450 first, from P2.04a's split. Under 2,000 at ×1.3: not split |
| 2026-12-02 | **P2.04b measured 2,452 lines against its second estimate of 1,500 (×1.63),** over the 2,000 cap: code 1,093, tests 1,197. Messages to and from a Python worker over a socket, its frames in shared memory; either side asking; a Python exception failing one request; a 20 MP frame there and back in about 56 ms. Tests are over half of it, as each refusal is checked in both languages; later estimates for a protocol count its tests at the code's size, and its message types in full. ADR-0028 amended ([notes](m2/notes/P2.04b-the-workers-protocol.md#size)) |
| 2026-12-02 | **P2.04c's second estimate, and its split:** P2.04c whole came to 2,315 (3,010 at ×1.3), against 1,280 first: the first counted neither the checks of what a package's author writes, nor the tests in both languages at the code's size. The agent split it, under the owner's standing approval, which covers both halves: **P2.04c, Python nodes and the worker:** code 510 (a worker's process, its description checked, and a call 170; `@node` and its ports 150; the parameters' schema 110; the worker's loop 80) · tests 520 · examples 110 · docs-as-code 50 · glue 15 = **1,205** (1,570 at ×1.3); **P2.04d, environments at install,** **1,110** (1,440). What was P2.04d is P2.04e. 100 phases |
| 2026-12-02 | **P2.04c measured 1,621 lines against its second estimate of 1,205 (×1.35):** code 641, tests 807. A Python function as a node, its ports and parameters from its type hints; one worker process for each extension, run with the SDK the server carries, its nodes checked against its manifest; an error with the last lines Python printed. ADR-0028 amended ([notes](m2/notes/P2.04c-python-nodes-and-the-worker.md#size)) |
| 2026-12-03 | **P2.04d's second estimate,** before its code: code 400 (finding uv 50; an environment made, online or from a wheelhouse, within a limit 150; an install's steps, its nodes kept, and read at a start 170; the options 30) · tests 400 · examples 160 (with `ext-py-threshold`) · docs-as-code 50 · glue 60 (the sample's project and manifest) = **1,070** (1,390 at ×1.3), against 1,110 first, from P2.04c's split. Not split |
| 2026-12-03 | **P2.04d measured 999 lines against its second estimate of 1,070 (×0.93):** code 377, tests 496. A Python extension installed with its own Python and libraries, made by uv from its lock file, online or from a folder of wheels; its nodes described once and kept, so that a start runs no Python; an install that fails leaving nothing. `ext-py-threshold`, the first Python sample. ADR-0028 amended ([notes](m2/notes/P2.04d-environments-at-install.md#size)) |
| 2026-12-03 | **P2.04e's second estimate,** before its code: code 510 (a worker supervised: started, kept warm, timed, stopped and started again 260; the process and the channel 40; the Python side, ending with its server and a node's own limit 40; shared memory left by dead processes cleared 35; the `[python]` settings 60; the status 45; the server's wiring 30) · tests 620 · examples 90 · docs-as-code 50 · glue 25 = **1,295** (1,680 at ×1.3), against 1,040 first. Not split |
| 2026-12-03 | **P2.04e measured 1,263 lines against its second estimate of 1,295 (×0.98):** code 571, tests 609. A worker started when it is needed, kept, stopped when unused, and started again after it crashes, hangs or sends nonsense, each costing one call; a call's limit, kept by killing the process; a worker that ends with its server; shared memory of ended processes cleared at a start; the status and the `[python]` settings. ADR-0028 amended ([notes](m2/notes/P2.04e-the-workers-supervision.md#size)) |
| 2026-12-03 | **P2.05's second estimate,** before its code: code 355 (the Python node adapter and its registration 110; parameters checked when a recipe is made 45; segments used again, on both sides 145; the crossing timed 45; wiring 10) · tests 430 · examples 200 · docs-as-code 35 · glue 15 = **1,035** (1,345 at ×1.3), against 1,150 first. Not split |
| 2026-12-03 | **P2.05 measured 1,379 lines against its second estimate of 1,035 (×1.33):** code 446, tests 527, examples 385, of which 165 moved out of another example. Python nodes in recipes, live and in a batch, beside Rust's; a recipe's bad parameters refused when it is saved; shared memory kept from frame to frame, and freed when its worker stops; a full frame to Python and back in about 5 ms. ADR-0028 amended ([notes](m2/notes/P2.05-python-nodes-in-recipes.md#size)) |
| 2026-12-03 | **P2.06a's second estimate, and its split:** P2.06a whole came to 2,910 (3,780 at ×1.3), against 1,530 first: the first counted neither the SDK's side of the calls, nor the frames lent across the boundary, nor the workflows' parameters checked before a run. The agent split it, under the owner's standing approval, which covers both halves, along another seam than the ready split's, so that each half is under the cap: **P2.06a, workflow extensions in Rust,** the calls across the boundary: code 840 (the calls and their answers, as data, 130; the SDK's instrument and its frames 170; the workflow trait and `export!` 120; the ABI and its glue 110; the host's function, its frames and the permission 110; checked, run, cancelled and timed 130; workflows registered 70) · tests 480 · examples 110 · docs-as-code 40 · glue 40 = **1,510** (1,960 at ×1.3); **P2.06a′, the instrument for workflows, and the `workflows` Thing,** **1,400** (1,820). 101 phases |
| 2026-12-03 | **P2.06a measured 2,684 lines against its second estimate of 1,510 (×1.78), over the 2,000-line cap:** code 1,277, tests 1,121, examples 197, docs-as-code 68, glue 21. A Rust extension's workflow drives a pretend instrument: eleven calls, the permission, parameters checked before a run, frames lent, and a cancel heard at the next call. The estimate left out the test extension and a pretend instrument on each side; the tests took it past the cap after the code was done, and it was kept whole. ADR-0029 ([notes](m2/notes/P2.06a-workflow-extensions-in-rust.md#size)) |
| 2026-12-03 | **P2.06a′'s second estimate, and its split:** P2.06a′ whole came to 2,240 (2,910 at ×1.3), against 1,400 first: the first left out the web tests and the sample's own README and packing, and its tests were too few for P2.06a's ×1.78. The agent split it, under the owner's standing approval, which covers both halves: **P2.06a′, the instrument for workflows:** code 510 (the calls 330; the camera switched and put back 60; the dataset 60; the run 60) · tests 520 · examples 170 · docs-as-code 35 · glue 5 = **1,240** (1,610 at ×1.3); **P2.06a″, the `workflows` Thing and `ext-spiral-scan`:** **1,000** (1,300). 102 phases |
| 2026-12-03 | **P2.06a′ measured 1,853 lines against its second estimate of 1,240 (×1.49):** code 697, tests 887, examples 243, docs-as-code 24, glue 2. A workflow's calls drive the instrument's real code; a cancel is looked for every 0.05 s, in the middle of a move, a snap or an autofocus; held frames are copies; the camera is put back as it was. ADR-0029 amended ([notes](m2/notes/P2.06a2-the-instrument-for-workflows.md#size)) |
| 2026-12-03 | **P2.06a″'s second estimate,** before its code: code 430 (the Thing 130; running as a job 90; wiring 30; the sample `ext-spiral-scan` 180) · tests 440 (over HTTP 340; the sample's 100) · examples 200 · docs-as-code 60 · glue 50 = **1,180** (1,530 at ×1.3), against 1,000 first: the sample is counted as code, and has tests of its own. Under the cap, so it isn't split. P2.06a′ is done |
| 2026-12-03 | **P2.06a″ measured 1,142 lines against its second estimate of 1,180 (×0.97):** code 358, tests 505, examples 203, docs-as-code 40, glue 36. The `workflows` Thing lists the extensions' workflows and runs one as a hardware job; parameters are refused before the job; a run that goes on after a cancel is reported in its job's log. `ext-spiral-scan` takes frames along a spiral ([notes](m2/notes/P2.06a3-the-workflows-thing.md#size)) |
| 2026-12-03 | **P2.06b's second estimate, and its split:** P2.06b whole came to 2,130 (2,770 at ×1.3), against 1,120 first: the first counted neither the frames and answers in Python, nor the sample as code, nor the tests in both languages. The agent split it, under the owner's standing approval, which covers both halves: **P2.06b, workflow extensions in Python:** code 710 (the messages and the run in the host 240; its calls shared with Rust's 50; `@workflow` 100; the instrument in Python 210; the worker's loop 30; the sample 80) · tests 560 · examples 110 · docs-as-code 50 · glue 30 = **1,460** (1,900 at ×1.3); **P2.06b′, Python workflows looked after:** **670** (870). A run gets a worker of its own: with one worker for both, a run's frame that goes through a recipe of the same extension's nodes would wait for itself for ever. P2.06a″ is done. 103 phases |
| 2026-12-03 | **P2.06b measured 2,082 lines against its second estimate of 1,460 (×1.43), 82 over the 2,000-line cap:** code 858, tests 1,046, examples 77, docs-as-code 72, glue 29. A Python function is a workflow: it runs in a worker of its own, its calls are checked by the same code as Rust's, and `Cancelled` is raised at the next call after a cancel. The tests, in both languages, took it past the cap after the code was done. ADR-0029 and ADR-0028 amended ([notes](m2/notes/P2.06b-workflow-extensions-in-python.md#size)) |
| 2026-12-03 | **P2.06b′'s second estimate,** before its code: code 260 (pings in the host 70, in Python 50; a run stopped after the grace 60, and with the server 40; what its job's log says 40) · tests 430 · examples 80 · docs-as-code 25 · glue 15 = **810** (1,050 at ×1.3), against 670 first: the tests are at P2.06b's rate, and a job's log must say that a run was stopped, not that it goes on. Under the cap, so it isn't split. P2.06b is done |
| 2026-12-03 | **P2.06b′ measured 691 lines against its second estimate of 810 (×0.85):** code 247, tests 399, examples 41, docs-as-code 2, glue 2. A Python workflow that goes on after a cancel is stopped with its process after ten seconds; a process that answers no ping is stopped too; and the server's stop stops the runs. ADR-0029 amended ([notes](m2/notes/P2.06b2-python-workflows-looked-after.md#size)) |
| 2026-12-03 | **P2.07a's second estimate, and its split:** P2.07a whole came to 3,550 (4,620 at ×1.3), against 1,450 first: the first counted neither the index's and the writer's care for what is left unfinished, nor the sample as code, nor the tests in both languages. The agent split it in three, under the owner's standing approval: P2.07a (checked, stored, served), code 800 (the kinds and their checks 340; stored 260; indexed 110; served 90) · tests 560 · examples 120 · docs-as-code 20 · glue 20 = **1,520** (1,980 at ×1.3); P2.07a′ (from Rust extensions), first estimate 1,260 (1,640); P2.07a″ (from Python), first estimate 770 (1,000). P2.06b′ is done |
| 2026-12-03 | **P2.07a measured 2,234 lines against its second estimate of 1,520 (×1.47), 234 over the 2,000-line cap:** code 1,243, tests 763, examples 218, docs-as-code 10, glue 0. Six kinds of artifact are checked, kept with a dataset or a result, listed when they are finished, and downloaded; a file inside an OME-Zarr folder can be downloaded too. The kinds' checks and their tests took it over the cap. ADR-0030, new ([notes](m2/notes/P2.07a-artifacts.md#size)) |
| 2026-12-03 | **P2.07a′'s second estimate,** before its code: it came to 1,680 (2,180 at ×1.3) with the sample `ext-regions`, against 1,260 first: the SDK has its own types for the six kinds, so that an extension needs nothing else of Tetera's. Under the owner's standing approval the agent moved `ext-regions` to P2.07b, whose spec lists it as new (1,180, 1,530 at ×1.3). Left: code 730 (the SDK 330; the host's function and its checks 230; what a plan's steps made 40; batches, workflows and the store 130) · tests 560 · examples 60 · docs-as-code 40 · glue 25 = **1,415** (1,840 at ×1.3). P2.07a is done |
| 2026-12-03 | **P2.07a′ measured 2,424 lines against its second estimate of 1,415 (×1.71), 424 over the 2,000-line cap:** code 1,130, tests 1,145, examples 90, docs-as-code 35, glue 24. A Rust node or workflow makes artifacts, and Tetera keeps them with the batch's result or the workflow's dataset. The test extension (204 lines) wasn't counted, and the tests, in five crates, came to twice their estimate; P2.07a″'s second estimate counts both. ADR-0030 amended ([notes](m2/notes/P2.07a2-artifacts-from-rust-extensions.md#size)) |
| 2026-12-03 | **P2.07a″'s second estimate,** before its code: code 590 (the Python SDK 260; the messages and the memory for pixels 120; the host's side for nodes and workflows 120; the sample `ext-py-regions` 90) · tests 640 · examples 70 · docs-as-code 60 · glue 50 = **1,410** (1,830 at ×1.3), against 770 first. The first counted neither the sample that its example runs, nor the tests in both languages at P2.07a′'s rate. Under the cap, so it isn't split. P2.07a′ is done |
| 2026-12-03 | **P2.07a″ measured 1,628 lines against its second estimate of 1,410 (×1.15):** code 729, tests 740, examples 71, docs-as-code 60, glue 28. A Python node or workflow makes all six kinds of artifact, through two new messages and memory that the server makes. The same code checks them as checks Rust's. The sample `ext-py-regions` finds an image's bright regions. ADR-0030 and ADR-0028 amended ([notes](m2/notes/P2.07a3-artifacts-from-python-extensions.md#size)) |
| 2026-12-03 | **P2.07b's second estimate, and its split:** P2.07b whole came to 2,080 (2,700 at ×1.3), against 1,180 first: the first counted neither the panels' pictures, nor an action run by the server, nor `ext-regions` at a sample's real size. The agent split it in two, under the owner's standing approval: P2.07b (checked and served), code 470 (a panel's description and its checks 270; at install and at start 60; served, with its files, 140) · tests 480 · examples 120 · docs-as-code 60 · glue 20 = **1,150** (1,500 at ×1.3); P2.07b′ (a panel's actions, and `ext-regions`), first estimate 1,010 (1,310). A panel is a file of the package, so that nothing is run to read it. P2.07a″ is done |
| 2026-12-03 | **P2.07b measured 1,486 lines against its second estimate of 1,150 (×1.29):** code 632, tests 593, examples 175, docs-as-code 51, glue 35. An extension describes a panel in a file of its package: a form, buttons, and the artifacts to show. It is checked at install and at each start, and served with its picture. ADR-0030 amended ([notes](m2/notes/P2.07b-ui-panels-as-data.md#size)) |
| 2026-12-03 | **P2.07b′'s second estimate,** before its code: code 420 (a button pressed 130; its node's recipe 110; `ext-regions` 180) · tests 430 · examples 110 · docs-as-code 60 · glue 60 = **1,080** (1,400 at ×1.3), against 1,010 first. The camera's frames are raw, so a button that runs a node on an image puts the stock demosaic before it. Under the cap, so it isn't split. P2.07b is done |
| 2026-12-03 | **P2.07b′ measured 1,220 lines against its second estimate of 1,080 (×1.13):** code 436, tests 557, examples 108, docs-as-code 48, glue 71. A panel's buttons work: the server runs the node, as a batch on the dataset in view, or the workflow, and answers with the job. ADR-0030 amended ([notes](m2/notes/P2.07b2-a-panels-actions.md#size)) |
| 2026-12-03 | **P2.08a's second estimate, and its split:** P2.08a whole came to 1,780 (2,300 at ×1.3), against 1,450 first: the first counted neither the kit as a program of its own, nor the restart waited for, nor the run from a template to a live recipe. The agent split it in two, under the owner's standing approval: P2.08a (`ext new` and `ext pack`), code 520 (`ext new` 120; `ext pack`, building and checking 290; the command line 60; the gate's step 50) · tests 400 · examples 260 · docs-as-code 60 · glue 70 = **1,310** (1,700 at ×1.3); P2.08a′ (`ext install`, and the guide), first estimate 700 (910). A new crate, `tetera-kit` (L6), does the work, so that `xtask` doesn't depend on the code that its gates check. P2.07b′ is done |
| 2026-12-03 | **P2.08a measured 1,399 lines against its second estimate of 1,310 (×1.07):** code 529, tests 451, examples 348, docs-as-code 50, glue 21. `cargo xtask ext new` makes an extension of either language from a template, and `ext pack` builds, checks and packs one. A package that wouldn't install isn't made ([notes](m2/notes/P2.08a-the-developer-kit.md#size)) |
| 2026-12-03 | **P2.08a′'s second estimate,** before its code: code 240 (HTTP 90; an upload, and what it says 50; a restart, waited for 70; the command line 30) · tests 260 · examples 170 · docs-as-code 30 · glue 20 = **720** (940 at ×1.3), against 700 first. Its example runs a server, so `tetera-kit` gets `tetera-api` for its examples, and the lock file changes: G2 is due. Under the cap, so it isn't split. P2.08a is done |
| 2026-12-03 | **P2.08a′ measured 943 lines against its second estimate of 720 (×1.31):** code 289, tests 488, examples 131, docs-as-code 26, glue 9. `cargo xtask ext install` sends a package to a server, restarts it if asked, and says whether its start loaded the extension. [The extension guide](extensions/guide.md) goes from nothing to a live recipe, and its commands were run as they are written ([notes](m2/notes/P2.08a2-install-and-the-guide.md#size)) |
| 2026-12-04 | **P2.08b's second estimate,** before its code: code 380 (the extension paths' budgets, and M2's baseline 40; the soak's extensions packed, installed and started with 110; its live recipe, its workflow and its killed workers 130; two more series, the workers' memory and the shared memory 60; a leaking node asked for 40) · tests 330 · examples 190 (what a Rust node costs, on the CPU and the GPU 150; a mixed recipe's live rate 40) · docs-as-code 40 · glue 60 (a fixture extension that leaks) = **1,000** (1,300 at ×1.3), against 900 first. Under the cap, so it isn't split. Its G3 holds G2. P2.08a′ is done |
| 2026-12-04 | **P2.08b measured 1,313 lines against its second estimate of 1,000 (×1.31):** code 632, tests 506, examples 132, docs-as-code 5, glue 38. The extensions' six budgets are met; the soak runs a Rust and a Python node, a workflow, and kills the Python worker; ABI 1 is frozen; the retrospective is written. The service's unit gives uv its folders, as the installed service couldn't install a Python extension. The owner's demo closes the milestone |
| 2026-12-04 | **Milestone 3's phase specs,** in `m3/phases.md`, written by the agent under the owner's standing approval of 2026-12-04: the plan's ten phases split into 19 along their seams, about 22,600 lines by first estimates (29,400 at ×1.3), none over 2,000 at ×1.3. Surveys of M2's code found what the extensions lack: reading a saved dataset, calibrated frames, pictures larger than memory, tiles and volumes over HTTP, a stage with errors and a section whose tilt shows. Each is closed in the phase that first needs it, as data inside ABI 1, the extension API becoming 1.1. Q63–Q73 added (§14); §6.4's routes, §6.9, §6.10 and §6.12 follow |
| 2026-12-04 | **P3.01's second estimate,** before its code: code 470 (the maths: the sRGB curve, XYZ, CIELAB, ΔE\*ab and CIEDE2000 170; the two nodes, their parameters and checks 150; the kernels 90; the GPU path 60) · tests 460 (the extension's own 260; the host's oracle and the GPU's twin 200) · examples 200 (the chart walked, before and after the colour matrix) · docs-as-code 40 · glue 60 (`build.rs`, the workspace's members) = **1,230** (1,600 at ×1.3), against 1,100 first. The example walks the stage to each patch, as the colour calibration does, so that vignetting doesn't count against the colours. Under the cap, so it isn't split. M3's specs are merged (#86) |
| 2026-12-04 | **P3.01 measured 1,838 lines against its second estimate of 1,230 (×1.49):** code 814, tests 581, examples 277, docs-as-code 64, glue 102. Most of the difference is the GPU path: its kernels and the code that launches them came to 329 lines, against 150. `ext-colour` is Tetera's first extension of its own; on the simulator's colour chart, its mean ΔE00 falls from 4.68 to 1.21 with the colour matrix ([notes](m3/notes/P3.01-colour-spaces.md#size)) |
| 2026-12-04 | **P3.02a's second estimate, and its split:** P3.02a whole came to 1,880 (2,440 at ×1.3), against 1,400 first. The first counted 100 lines for Python's side, which with its tests and its fixture is nearer 480, and left out reading a stored frame back as the camera took it. The agent split it in two, under the owner's standing approval: P3.02a (Rust's side), code 540 (the two calls in the SDK, with their answers 120; the host's checks made call by call, not run by run, and a frame read lent as a snapped one is 90; reading a dataset for a workflow, and a run without the instrument 220; the compute job 50; the extension API 1.1, and an artifact kept with the dataset it names 60) · tests 600 · examples 180 (`dataset-reads`) · docs-as-code 40 · glue 40 (a fixture's workflow that reads) = **1,400** (1,820 at ×1.3); P3.02a′ (Python's side), first estimate 480 (620). P3.01 is done (#87) |
| 2026-12-04 | **P3.02a measured 1,679 lines against its second estimate of 1,400 (×1.20):** code 484, tests 737, examples 256, docs-as-code 41, glue 161. The test extension that reads (140 lines) is counted as glue, as the estimate did; it came to more than the 40 estimated, as it serves the host's tests and the store's. The mutants asked for two more tests. A workflow without the `instrument` permission now runs as a compute job, beside the microscope's jobs, and reads saved datasets ([notes](m3/notes/P3.02a-workflows-that-read-datasets.md#size)) |
| 2026-12-04 | **P3.02a′'s second estimate:** code 120 (the two calls on Python's `Instrument`, with what they answer, and a frame whose position isn't recorded 85; an artifact that names its dataset 25; the host 10) · tests 240 (Python's own 90; the host's, with a Python workflow 80; over HTTP, a Python and a Rust reader at once beside a hardware job 70) · examples 95 (a Python reader 45; `dataset-reads` runs it too 50) · docs-as-code 25 · glue 10 = **490** (640 at ×1.3), against 480 first. P3.02a showed the host needs almost nothing more: a Python workflow goes through the same checks as a Rust one, and runs as a compute job already. P3.02a is done (#88) |
| 2026-12-04 | **P3.02a′ measured 574 lines against its second estimate of 490 (×1.17):** code 104, tests 276, examples 167, docs-as-code 11, glue 16. The server needed no change. Most of the difference is the example, whose checks moved into two functions that both readers share. A Python workflow without the `instrument` permission now reads saved datasets as a compute job, as a Rust one does ([notes](m3/notes/P3.02a2-workflows-that-read-datasets-in-python.md#size)) |
| 2026-12-04 | **P3.02b's second estimate:** code 560 (the batch's choice of masters and colour, moved where workflows share it 90; recipes with `dark` and `flat` for a snap and a read, in both kinds of run, with their plans and masters kept per calibration set 170; the stock recipe `raw-to-colour` 40; the geometry, from the calibration or else nominal, given by `state()` and `dataset_info`, and recorded with each new dataset 130; the SDK's geometry and a read's recipe 50; Python 80) · tests 500 · examples 220 (`calibrated-frames` 170; a fixture's workflow that measures how even a frame is 50) · docs-as-code 50 · glue 30 = **1,360** (1,770 at ×1.3), against 1,240 first. P3.02a′ is done (#89) |
| 2026-12-04 | **P3.02b measured 1,951 lines against its second estimate of 1,360 (×1.43):** code 756, tests 709, examples 386, docs-as-code 57, glue 43. About 200 lines of code moved into new files and count again there. The flat, measured binned, had to be spread over full-size frames, which the plan didn't foresee. A workflow's recipe now takes the calibration's dark and flat, and a workflow knows how the camera lies on the stage ([notes](m3/notes/P3.02b-calibrated-frames-and-the-cameras-geometry.md#size)) |
| 2026-12-04 | **P3.02c's second estimate, and its split:** P3.02c whole came to 1,720 (2,240 at ×1.3), against 1,420 first. The first counted neither the synthetic tiles, which the tests and both examples need (120), nor a 2D Fourier transform of the crate's own (70): an extension can't use `tetera-imaging`'s. The agent split it in two, under the owner's standing approval: P3.02c (each pair's shift), code 560 (the pairs 60; the overlaps cut, binned and windowed 80; the 2D Fourier transform 70; phase correlation, searched within a radius, and its peak to a fraction of a pixel 160; the confidence 50; the synthetic tiles: a scene drawn at any point, with noise and stage errors 120; the API 20) · tests 360 · examples 110 (`shifts`) · docs-as-code 30 · glue 30 (the new crate) = **1,090** (1,420 at ×1.3); P3.02c′ (the solve), first estimate 630 (820). P3.02b is done (#90) |
| 2026-12-04 | **P3.02c measured 1,418 lines against its second estimate of 1,090 (×1.30):** code 768, tests 449, examples 138, docs-as-code 48, glue 15. The synthetic slide came to 273 against 120: its spots are filed by squares, so it can be drawn at any point. Two parts changed from the spec once measured: the fraction of a pixel comes from a Gaussian weight and fit (Takita et al., 2003; Willert and Gharib, 1991), not Foroosh's formula, and the confidence is the correlation peak's height, not cross-correlation. ADR-0031 records both. P3.02c is done (#91) |
| 2026-12-04 | **P3.02c′'s second estimate:** code 300 (the weighted least squares, without a matrix, by conjugate gradients with the diagonal as preconditioner 90; Huber's weights for a few rounds, then the worst pair dropped while one misses by over 3 pixels 80; the weak pull toward the stage, and tiles with no pair 30; the API: its options, the places, and which pairs were used 60; from tiles to places in one call 40) · tests 320 · examples 130 (`solve`) · docs-as-code 35 · glue 5 = **790** (1,027 at ×1.3), against 630 first: the tests and the example, as P3.02c's ran over |
| 2026-12-04 | **P3.02c′ measured 790 lines against its second estimate of 790 (×1.00):** code 274, tests 298, examples 193, docs-as-code 25, glue 0. Three parts changed from the spec once measured: the limits for a wrong shift were halved, to 0.5 and 1.5 pixels, so that one wrong pair can't move tiles past the aim of 0.5 pixel; each group of tiles is placed where the stage puts it on average, instead of a weak pull toward the stage; and the conjugate gradients have no preconditioner. ADR-0031 records them ([notes](m3/notes/P3.02c2-stitching-the-solve.md#size)). P3.02c′ is done (#92) |
| 2026-12-04 | **P3.02d's second estimate, and its split:** P3.02d whole came to 1,600 (2,080 at ×1.3), against 1,250 first. The first counted neither the host's part, which must hand a pyramid's regions to the store as they come instead of holding its parts until the finish (150), nor the test extension's regions (50). The agent split it in two, under the owner's standing approval: P3.02d (the store, the host and Rust), code 530 (the store: a pyramid described by its size, its regions written as they come, and what was written kept track of 200; its smaller levels made by halving, a chunk at a time 110; chunks of 512 with every channel, and annotations on a picture of any size 20; the host: a pyramid by regions is a workflow's, begun with the store's writer, its regions handed on 110; the instrument and a compute run begin one with its dataset 40; the Rust SDK's call 50) · tests 420 · examples 170 (`large-pyramid`) · docs-as-code 30 · glue 70 (the test extension's regions 50) = **1,220** (1,590 at ×1.3); P3.02d′ (from Python), first estimate 380 (490) |
| 2026-12-04 | **P3.02d measured 1,823 lines against its second estimate of 1,220 (×1.49):** code 751, tests 693, examples 340, docs-as-code 37, glue 2. The estimate put the test extension's regions in glue, and they count as code; the SDK's `NewPyramid` took 113 against 50, as `Contents` was kept as it was; the tests check every pixel of every level, and the example watches the server's memory and checks every level. Over ×1.3, but under 2,000 lines. Only a workflow may write a pyramid by regions, and every image's and pyramid's chunks are now 512 a side with all its channels. ADR-0030 amended ([notes](m3/notes/P3.02d-large-pictures-as-artifacts.md#size)). P3.02d is done (#93) |
| 2026-12-04 | **P3.02d′'s second estimate:** code 225 (Python's `pyramid_by_regions`: its writer, with its regions, its finish, its drop and `with`, and in a test 120; the host: memory for a region, checked by the store's writer before it is made, and matched when the region is given 105) · tests 220 (the SDK's writer in a test 70; through a worker into a real store, memory for one region given for another, and a worker that dies half-way 150) · examples 160 (`large-pyramid -- --python`: a Python workflow's package, and the worker's memory watched) · docs-as-code 30 · glue 5 = **640** (830 at ×1.3), against 380 first. The first counted neither the example's Python package and the worker's memory, nor the tests' Python workflow |
| 2026-12-04 | **P3.02d′ measured 723 lines against its second estimate of 640 (×1.13):** code 282, tests 272, examples 132, docs-as-code 21, glue 16. Python's writer checks a region's type and place before it asks, and a test keeps the whole picture; the store's checks of a region moved into `ArtifactWriter::takes`, so that the host checks a region before its memory is made; the host's test also gives a part through memory, for the mutants. ADR-0030 and ADR-0028 amended ([notes](m3/notes/P3.02d2-large-pictures-from-python.md#size)). P3.02d′ is done (#94) |
| 2026-12-04 | **P3.02e's second estimate:** code 560 (the simulated stage's backlash and each move's error, as an offset each plan carries, and the true place a camera renders at 90; each frame's truth, kept by a scan 20; the truths' errors, on by default and off under `ideal`, and the pixel's size calibrated from one side, so that backlash doesn't reach it 45; the workflow: where the stage puts each tile, from the geometry 25; each tile read once through `raw-to-colour`, its edges kept for its pairs only while a pair still needs them 120; the bands, each from the tiles over it, feathered and resampled to their places 130; the mosaic by regions, and the tables of tiles and pairs 90; its parameters, result and progress 40) · tests 600 (the stage's errors and truth, none under `ideal` 130; the calibration with backlash 40; the workflow's pieces: feathering, a band's tiles, the stage's places, edges against whole tiles 180; through the host on synthetic tiles: placed within a pixel, bands against one, one tile, a cancel half-way 250) · examples 260 (`stitch`: calibrated, a 5 × 5 snake at 10×, stitched, each tile against its truth) · docs-as-code 50 · glue 40 (the extension's manifest and library) = **1,510** (1,960 at ×1.3), against 1,230 first. The first counted neither the calibration, which backlash would throw off, nor the edges kept for the pairs, without which every tile would be held at once |
| 2026-12-04 | **P3.02e measured 2,469 lines against its second estimate of 1,510 (×1.64), past 2,000:** code 925, tests 1,044, examples 407, docs-as-code 54, glue 39. The workflow and the mosaic took 696 against 405: reading a tile through the recipe and checking it, the windows' corners, the tiles kept across bands, and the regions cut by columns. The host's test makes its own slide and scan and checks every overlap's pixels, and 195 lines of tests were written for the mutants missed. The estimate at ×1.3 was 1,960, so it wasn't split before the code. ADR-0031 finished, ADR-0023 amended ([notes](m3/notes/P3.02e-the-stitch-workflow.md#size)). P3.02e is done (#95) |
| 2026-12-04 | **P3.03a's second estimate, and its split:** P3.03a whole came to 1,835 (2,390 at ×1.3), against 1,380 first. The first counted neither reading a pyramid's chunks and halving them in the store, for the levels below the coarsest (90), nor the example's stitched scan, which it shares with `stitch` (170). The agent split it in two, under the owner's standing approval: P3.03a (the routes, the tiles and the look), code 520 (the routes, the tail of the path read, and the DZI file 150; Deep Zoom's levels against the pyramid's, and those it lacks made by averaging, a chunk at a time 130; tiles cut and encoded 50; the look 60; the store: an artifact found by its ID alone, a pyramid's level read by regions, and the halving shared with the writer 130) · tests 430 (the DZI file 40; a tile at each level and at the edges, against the pyramid's pixels 120; levels made, below the coarsest and between uneven ones 60; paths, tiles past the edge, other kinds and looks refused 80; the look on 16-bit and float samples 60; the store's reads and halving 70) · examples 260 (`deep-zoom`: the stitched scan, moved with `stitch` into a module they share 170; a tile of each level fetched, checked and timed 90) · docs-as-code 30 · glue 15 = **1,255** (1,630 at ×1.3); P3.03a′ (the caches and the page), first estimate 580 (750) |
| 2026-12-05 | **P3.03a measured 2,161 lines against its second estimate of 1,255 (×1.72), past 2,000:** code 716, tests 914, examples 514, docs-as-code 17, glue 0. The tests check every tile of every level exactly, against a reference of their own, and 41 lines were written for the mutants missed; the example checks every tile it fetches against the mosaic. At ×1.3 the estimate was 1,630, so it wasn't split again. A cold tile of the stitched mosaic takes 0.89 ms on the server. ADR-0032 accepted ([notes](m3/notes/P3.03a-deep-zoom-tiles.md#size)). P3.03a is done (#96) |
| 2026-12-05 | **P3.03a′'s second estimate:** code 225 (a cache of the least lately used, by bytes 60; decoded blocks in memory, those made among them 30; tiles on the scratch disk, written whole and dropped with their files 60; the levels reading through the blocks kept, and each answer saying in `Server-Timing` whether it was kept 50; the limits in the server's options, and the scratch folder cleared at its start 25) · tests 240 (the cache's order and limit 60; the tiles on disk 60; over HTTP: a tile read, then kept, a neighbour from its block, another look, an artifact deleted, and both limits 120) · examples 230 (the page 130; its server 40; tile times, the first time and again 50; held open for a look 10) · docs-as-code 25 · glue 10 = **730** (950 at ×1.3), against 580 first. The first counted neither the cache's tests through HTTP, nor the page's server and its hold |
| 2026-12-05 | **P3.03a′ measured 985 lines against its second estimate of 730 (×1.35):** code 366, tests 264, examples 348 (the page 197, which the measure counts as glue), docs-as-code 7, glue 0. The caches' types are public, each call said; the page pans, zooms and draws a coarser level beneath. A tile the first time takes 1.05 ms on the server, kept 0.070 ms. ADR-0032 amended ([notes](m3/notes/P3.03a2-deep-zoom-caches-and-the-page.md#size)). P3.03a′ is done (#97) |
| 2026-12-05 | **P3.03b's second estimate:** code 430 (`zoom.pyramid`: its parameters and refusals, a frame read raw or through a recipe in any sample type, written a band of rows at a time as regions, and its result with a look for a raw frame's bits 170; the export: written whole by another and then named, shared with the store's own, a zip of the DZI file and every tile made as the route makes them, a block at a time, with progress and a cancel, `dzi` among the formats and the artifact in the action 190; the extension's library and the job's wiring 70) · tests 360 (the workflow on a raw frame and on a colour one through a recipe, against the frame, kept in a store, and its refusals 160; the export's files, its tiles byte for byte the route's, and its refusals 140; the store's export written by another 60) · examples 170 (`deep-zoom --export`: a frame captured, the workflow run, the zip downloaded and every tile in it compared with the served 140; the extensions' package shared 30) · docs-as-code 30 · glue 60 (the crate, its manifest and README, the libraries built for the tests, `zip` in `tetera-api`) = **1,050** (1,365 at ×1.3), against 990 first. The first counted neither the store's share of the export nor a raw frame's look |
| 2026-12-05 | **P3.03b measured 1,574 lines against its second estimate of 1,050 (×1.50):** code 508, tests 833, examples 147, docs-as-code 50, glue 36. The host's test of the workflow checks the frame in every sample type a recipe gives, each read back from its levels, where the estimate counted a raw frame and one in colour. ADR-0032 amended ([notes](m3/notes/P3.03b-2d-deep-zoom.md#size)). P3.03b is done (#98) |
| 2026-12-05 | **P3.04's second estimate, and its split:** P3.04 whole came to 2,075 (2,700 at ×1.3), against 1,190 first. The first counted the two scans and frames written behind, but not what a workflow needs to say what it took, in Rust and in Python: each frame's name, the dataset's plan, and the stage's travel to check its places against; nor the example's scans beside the stock snake's, and their stitches. The agent split it in two, under the owner's standing approval: P3.04a (frames written behind, and what a dataset records), code 330 (frames written behind 110; the driver: each frame queued and named, the plan kept, the travel 70; the SDK's calls 60; the store's names, and `dataset_info`'s 50; Python's 40) · tests 390 · examples 100 · docs-as-code 40 · glue 10 = **870** (1,130 at ×1.3); P3.04b (raster and position scans), code 360 (the raster: its grid, its order and each row's return 160; the positions: the list checked, each place in the travel, autofocus at each 120; the crate, a tile taken and named, and the result 80) · tests 420 · examples 320 · docs-as-code 65 · glue 40 = **1,205** (1,570 at ×1.3) |
| 2026-12-06 | **P3.04a measured 1,018 lines against its second estimate of 870 (×1.17):** code 427, tests 485, examples 68, docs-as-code 34, glue 4. The writer behind is generic over its sink, so that a test can hold a write and fail it when told, and its tests wait for each step; the spiral samples, which name their frames and time each `add`, count as code. An `add` of a full frame takes 13.9 ms, against 228 ms for its write. ADR-0029 amended ([notes](m3/notes/P3.04a-frames-written-behind.md#size)). P3.04a is done (#99) |
| 2026-12-06 | **P3.04b's second estimate:** as at P3.04's split, made before its code: code 360 (the raster: its grid, its order and each row's return 160; the positions: the list checked, each place in the travel, autofocus at each 120; the crate, a tile taken and named, and the result 80) · tests 420 · examples 320 · docs-as-code 65 · glue 40 = **1,205** (1,570 at ×1.3). Its code was drafted while P3.04a was in review, on P3.04a's draft; it comes onto main after P3.04a, and is measured against this estimate |
| 2026-12-06 | **P3.04b measured 2,115 lines against its second estimate of 1,205 (×1.76), past 2,000:** code 563, tests 862, examples 575, docs-as-code 79, glue 36. The raster's grid, its tiles' order and names, and its parameters each checked took 280 against 160; the host's tests run on a pretend instrument that records every call, and check every move, focus, frame and name in order; the example compares the snake with the raster tile by tile and stitches both, and its shared module moved out of `stitch`. At ×1.3 the estimate was 1,570, so it wasn't split before the code. On the GPU, the raster's x error spread by σ 0.21 µm against the snake's 0.98 ([notes](m3/notes/P3.04b-raster-and-position-scans.md#size)). P3.04b is done (#100) |
| 2026-12-06 | **P3.05a's second estimate, and its split:** P3.05a whole came to 1,640 (2,130 at ×1.3), against 1,310 first. The first counted neither a weighted blur of the GPU's own beside today's, and the heights it weighs by (190 against 160), nor the examples and tests that assume a flat section, now that the surface is on by default (60). The agent split it in two, under the owner's standing approval: P3.05a (the section's surface, seen), code 560 (the surface, its height and its range over a frame, and the section's settings 110; each pixel's own focus on the CPU, each depth group drawn once and blurred at each level 150; on the GPU, each pixel's height and a weighted blur 190; the camera's levels 30; the service's settings, on by default 80) · tests 460 (the surface and its range 60; a flat section bit for bit, on the CPU and the GPU 60; the blend at a level and between two, against the field drawn at that height 100; the GPU against the CPU, tilted, at 5×, 20× and 50× 80; a frame across a tilt sharp where it is in focus 60; the settings refused 60; the camera's levels 40) · examples 180 (`surface`: autofocus at two places 2 mm apart at 20×, and a frame sharp on its left half and blurred on its right, with a smoke run) · docs-as-code 30 · glue 60 = **1,290** (1,680 at ×1.3); P3.05a′ (the ground truth over HTTP), code 140 · tests 120 · examples 70 · docs-as-code 10 · glue 10 = **350** (460 at ×1.3) |
| 2026-12-06 | **Defocus blurs the light, found in P3.05a, 426 lines: code 124, tests 185, glue 115, docs-as-code 2.** Autofocus in a workflow's camera mode, the whole sensor at 12 bits, could land up to a depth of field off: its measure dipped at focus there. The simulator blurred each depth group's stains and then lit them, so a frame lost light as it left focus, 1.9 % at 12 µm at 10×, and gained coarse contrast. Each group's light is now blurred, on the CPU and the GPU, and averaged along a moving pixel's path, so a frame keeps its light at any focus. A full field on the GPU takes 1.2 to 1.4 times as long: 43 ms at 20× on the default surface, over §6.15's 40. The `scans` example's ten places on P3.05a's surface, 0.66 of the depth of field off at worst, are within 0.02. P3.04b's places off by 0.42 and 0.92 were the same fault. ADR-0016 amended. Notes: [defocus blurs the light](m3/notes/defocus-blurs-the-light.md) |
| 2026-12-06 | **P3.05a measured 1,794 lines against its second estimate of 1,290 (×1.39):** code 650, tests 769, examples 301, docs-as-code 14, glue 60. The service's surface, among the truths and checked with them, a sample's own and the pivot reported, took 155 against 80; the surface's tests check its range over four boxes against a grid of heights, and exact for a bow alone, as the mutants asked; the example chooses its places on tissue and compares each eighth of a frame across a tilt. At 20× on a tilt of 5 µm a mm, autofocus at two places 2 mm apart found foci 9.99 µm apart against 10.00; its manual test found the fault fixed in #102 ([notes](m3/notes/P3.05a-the-sections-surface-seen.md#size)). P3.05a is done (#101) |
| 2026-12-06 | **P3.05a′'s second estimate,** before its code: code 180 (the sample's tissue at a point, 0 over glass and 1 over tissue 15; the ground truth's types, a grid of the surface's focus and the tissue, and the nuclei with their z 70; the instrument's ground truth over a region, checked and limited 70; `simulation.ground_truth` 25) · tests 180 (the mask over glass, tissue and their edge 30; the surface on a grid against the sample's, the nuclei against its own list with their z, a region, a step or a grid too large refused 110; over HTTP 40) · examples 80 (`surface` reads the surface over HTTP from a server of its own 50; `scans` checks each place against it 30) · docs-as-code 15 · glue 5 = **460** (600 at ×1.3), against 350 first: the first counted neither the sample's tissue at a point, which it hasn't yet, nor a server for `surface`, which today has none |
| 2026-12-06 | **P3.05a′ measured 690 lines against its second estimate of 460 (×1.50):** code 194, tests 377, examples 113, docs-as-code 6, glue 0. The tests took twice their estimate: each limit at its edge and just past it, away from the origin too, as the mutants' list asked, and the surface checked point by point on a tilted and bowed section. `surface` and `scans` read the truth over HTTP; on the GPU, `scans`' ten places were each within 0.02 of the depth of field of it ([notes](m3/notes/P3.05a2-the-ground-truth-over-http.md#size)). P3.05a′ is done (#103) |
| 2026-12-06 | **P3.05b's second estimate,** before its code: code 510 (autofocus with options, around a z, over a range, by a step, with a measure, and how sharp its focus was: the SDK's call 50, the host's 50, Python's 25; `ext-zstack`'s `zstack.tiled`: its parameters checked 70, its grid and order 50, focus tracking, the nearest tile's focus or a plane fitted, and a check every N tiles or after a miss 110, the stacks 40, the dataset's plan and names 30, the run 60; a dataset's plan read back, as `dataset_info` gives it 25) · tests 565 (the SDK's call 30; the host's autofocus with options, and options refused 80; Python's 40; `zstack.tiled`'s parameters, grid, prediction with one, two and many tiles, a check that misses forcing the next, the stack's planes, and its plan and names 245; on a pretend instrument, its moves, focuses and frames, and a cancel 150; the plan read back 20) · examples 170 (`tiled-stack`: a 4 × 4 grid of 11-plane stacks on a tilted section at 20×, each tile's true focus against its stack, and the autofocus runs counted) · docs-as-code 60 · glue 40 = **1,345** (1,750 at ×1.3), against 1,190 first: the first counted neither the pretend instrument's run of the new workflow in `tetera-ext`'s tests, as `ext-scans`' runs are, nor a dataset's plan read back by a workflow |
| 2026-12-07 | **P3.05b measured 2,054 lines against its second estimate of 1,345 (×1.53):** code 679, tests 962, examples 291, docs-as-code 86, glue 36. The tests took most: a pretend instrument on a tilted section that records every call, so that each run checks its focuses, planes and names in order, and the prediction for every count and shape of foci, as the mutants' list asked. Its first full run put 3 of 16 stacks outside their middle third, short checks at 20× finding the focus curve flat; each of the first three tiles now has the stock search, and a short check that finds nothing is followed by it. 16 of 16 then, with 10 autofocus runs ([notes](m3/notes/P3.05b-tiled-z-stack.md#size)). P3.05b is done (#104) |
| 2026-12-07 | **P3.06a's second estimate,** before its code: code 540 (the sum-modified-Laplacian on each plane's brightness, over a window 110; the peak, the Gaussian through it and its neighbours, and a peak at the stack's edge 90; the confidence, and glass marked 60; all in focus, each pixel blended from the planes about its peak 90; `ext-depth`'s `depth.map`: its parameters, the stack's frames and each one's z from the dataset, one tile of a tiled stack by its plan, the frames through `raw-to-colour`, the three artifacts and the result 190) · tests 560 (the measure on known patterns 80; the fit on known curves, and at the stack's edges 80; the confidence on a flat curve, and glass 50; all in focus on two half-sharp planes 60; the parameters refused 60; on a pretend host, a stock z-stack and a tiled stack's tile, the artifacts' contents, a dataset that isn't a stack refused, and a cancel 230) · examples 200 (`depth`: a 21-plane stack on a tilted section at 20×, its depth map read back against the true surface over tissue, and the all-in-focus picture's sharpness against each plane's) · docs-as-code 40 · glue 40 = **1,380** (1,790 at ×1.3), against 1,210 first: the first counted neither the workflow's runs on a pretend host in `tetera-ext`'s tests, as `ext-stitch`'s are, nor a tiled stack's tile picked by its plan |
| 2026-12-07 | **Two serde_json advisories ignored until 2026-12-21,** with the owner's word: RUSTSEC-2026-0649, a `RawValue` deserialized from a `Map` can hold what isn't one JSON value, which Tetera never does; and RUSTSEC-2026-0650, a crafted body overflows the stack as a `Value` is parsed with `raw_value` on, as axum has it: a denial of service, but the service listens on 127.0.0.1 by default. Both are fixed in 1.0.157, released that day, which ADR-0002's two weeks bar until 2026-12-21: serde_json is bumped then, and both ignores dropped (`deny.toml`) |
| 2026-12-07 | **P3.06a measured 2,474 lines against its second estimate of 1,380 (×1.79):** code 745, tests 1,079, examples 553, docs-as-code 61, glue 36. The spec-first draft's defaults, second differences a pixel apart over a 9 × 9 window, found only noise at 20×, where the optics blur over 6 pixels: the spacing became λ / NA, the window twice it, and the floor the curve's least, each chosen on the simulator against the ground truth, with their own tests and an example that scores every pixel. On a 21-plane stack at 20×, the depth map's median error over tissue was 0.17 µm, a tenth of the step, and the picture all in focus 1.11 times as sharp as the sharpest plane ([notes](m3/notes/P3.06a-depth-from-focus.md#size)). At ×1.3 its estimate was 1,790, so it wasn't split. P3.06a is done (#105) |
| 2026-12-07 | **P3.06b's second estimate,** before its code: code 680 (the GPU lent to a workflow's run, the SDK's `Instrument::gpu`, and the extensions' budget raised for a full frame 40, less than the first's 160, as P2.03b's lending is there to reuse; the kernels: the modified Laplacian, the window's sum across and down, the peaks, the fit and the blend 220; the GPU path in `ext-depth`: the kernels loaded, its buffers sized and asked for, each plane uploaded and the two passes launched, the maps downloaded 300; `depth.map` on either, by a parameter, falling back to the CPU when it must, and its time split into reading, computing and keeping 120) · tests 450 (the GPU lent to a workflow that asks for it, and refused to one that doesn't; the buffers freed at the run's end and at a cancel; the twins on a pretend stack, the GPU's depths within a hundredth of a step of the CPU's; the fall back, and the GPU asked for without one; the parameter) · examples 150 (`depth --gpu`: the same stack on each, the maps compared and timed) · docs-as-code 40 · glue 75 (`build.rs`, as `ext-colour`'s) = **1,395** (1,814 at ×1.3), against 1,070 first. The kernels count as code and `build.rs` as glue, as P3.01's did |
| 2026-12-07 | **P3.06b measured 1,588 lines against its second estimate of 1,395 (×1.14):** code 876, tests 450, examples 165, docs-as-code 21, glue 76. Not in the estimate: one pass, not two, each pixel's colours either side of its peak kept so that the stack is read once, which halved the whole run; and the window's sums in 64-bit fixed point, exact in any order, so that the GPU's maps are the CPU's to the bit. **The spec's 5 times wasn't met:** on a 21-plane full-frame stack the GPU computed in 0.72 s against the CPU's 1.56, 2.2 times, the copies through the host a third of its time and the simulator's camera sharing the GPU; the example checks only that the GPU is faster, and frames lent to a workflow on the device are left for later. ADR-0027 amended ([notes](m3/notes/P3.06b-depth-from-focus-on-the-gpu.md#size)). P3.06b is done (#107) |
| 2026-12-07 | **P3.07a's second estimate, and its split:** P3.07a whole came to 1,735 (2,260 at ×1.3), against 1,340 first. The first held a volume in memory until its finish, as today; written plane by plane to disk, a workflow's volume goes to the store as it is begun, as a pyramid by regions does (40), and a box of it is read back by the store in VTK.js's order (100). Its tests came to 680 against 520, as M3's have run at 1.5 times their estimates. The agent split it in two, under the owner's standing approval: P3.07a (volumes in levels), code 410 (the store: colour volumes, their arrays and OME-NGFF's axes 60; the levels' rule, x and y halved and z once the voxels are near cubes 50; the levels made at the finish, a plane or two at a time 70; a box of any level read back 100; a workflow's volume written to the store as each plane comes 40; the SDKs: Rust's channels 15, Python's colour planes given one at a time 35; the fixture's volume 40) · tests 380 (the levels and their z-halving, with the voxel's size known and not 80; colour planes written and read back 50; each level against halving, voxel by voxel 70; boxes against the voxels written, and refused outside 70; a workflow's volume in the store plane by plane, and nothing left of one dropped 60; Python's volumes 50) · examples 120 (`large-pyramid -- --volume`: a 2.5 GB colour volume, the server's memory watched, each level checked) · docs-as-code 20 · glue 10 = **940** (1,220 at ×1.3); P3.07a′ (volumes over HTTP), code 300 (the three routes, and a 404 for what isn't a finished volume 60; `meta` 30; the header 40; `slice` 50; `brick`, cut at the edge, at the finest level that holds the voxels asked for 60; 8 bits through a look, or the volume's own samples 40; the routes registered 20) · tests 300 · examples 260 (`volume-routes` 150; the page 110) · docs-as-code 20 · glue 15 = **895** (1,160 at ×1.3) |
| 2026-12-07 | **P3.07a measured 1,583 lines against its second estimate of 940 (×1.68):** code 644, tests 703, examples 205, docs-as-code 31, glue 0. Not in the estimate: the store's arrays and their OME-NGFF metadata made general in their axes, so that a volume's may have four (118 in `write`); the reader, 150, and the levels made at the finish, 80, were as estimated. The tests came to nearly twice theirs: a reference that halves a volume voxel by voxel, each sample's type, and the host's plane-by-plane path with each refusal. The mutants missed 5 of 147 in the store: a voxel exactly √2 deep, now tested; three equivalent, gone with the code they mutated; and one equivalent, explained. `large-pyramid -- --volume` wrote 2.52 GB plane by plane in 12.3 s and made its levels in 6.0 s, the server's memory growing by at most 78 MiB. ADR-0033 accepted ([notes](m3/notes/P3.07a-volumes-in-levels.md#size)). P3.07a is done (#108) |
| 2026-12-07 | **P3.07a′'s second estimate, and a second split:** drafted before the estimate, the whole came to 1,630 (2,120 at ×1.3), against 785 first without the page: code 580 (the three routes, found by ID, with their 404s and 400s 120; `meta` 30; the header, written and read, and its table 110; a slice along any axis 40; a brick cut at the edge, at the finest level within its budget, each end rounded out 70; 8 bits through deep zoom's look, or the samples as they are 80; the queries 70; the planes read in parallel, each into its place in the answer 40; the store's reader keeping its levels' arrays open, and the routes registered 20) · tests 445 (the header's every field; boxes cut and levels chosen; every slice and brick against the voxels written; the look and each sample's type; each refusal) · examples 565 (`volume-routes` 335; the page 160; the page's server, shared with `deep-zoom`, and an answer's head 70) · docs-as-code 30 · glue 10. The first had no reader for the header, no queries, and no answer made in parallel; and its example and tests checked less. Over 2,000 at ×1.3, it is split under the owner's standing approval: **the page goes to P3.07b,** whose example is the first to show a stack's slices on it, and Q71 with it. P3.07a′ keeps the routes and `volume-routes`: code 580 · tests 445 · examples 355 · docs-as-code 25 · glue 10 = **1,415** (1,840 at ×1.3). P3.07b's first estimate gains the page, 110: 900 (1,170 at ×1.3) |
| 2026-12-07 | **P3.07a′ measured 1,434 lines against its second estimate of 1,415 (×1.01):** code 585, tests 463, examples 368, docs-as-code 17, glue 1. Drafted before its estimate, so the estimate held; 16 test lines were written for the mutants missed, which found a budget of exactly 512³ and `Server-Timing`'s time untested. A brick of 512³ colour voxels, 403 MB, came back in 227 ms, 65 ms on the server, under the spec's second, though the fixture's pattern compresses far better than a stack. rayon became `tetera-api`'s, changing the lock file, so G2 ran too. ADR-0033 amended ([notes](m3/notes/P3.07a2-volumes-over-http.md#size)). P3.07a′ is done (#109) |
| 2026-12-07 | **P3.07b's second estimate, and a split:** the whole came to 1,625 (2,110 at ×1.3), against 900 first with the page: code 500 (finding a stack's planes moved from `ext-depth` into the SDK, for both to use, 100; `ext-volume`: absorbance through linear light 45, the workflow's parameters and checks 100, the crop in µm to voxels and planes 50, the volume written a plane at a time as each is read 110, the library and the reader 95) · tests 500 (`ext-volume`'s own: absorbance on known values, the crop's edges, uneven steps, the voxel 180; the host's, on a pretend stack through the library, each kind of volume read back from the store, a tile, and each refusal 320) · examples 510 (`volume` 300, which needs 50× calibrated, a field of tissue, a stack and the ground truth's nuclei; the page 160; its server shared with `deep-zoom` 50) · docs-as-code 70 · glue 45. The first had no host tests, no SDK move, and an example of 120. Over 2,000 at ×1.3, it is split under the owner's standing approval: **the page goes to P3.07b′,** after it, with Q71. P3.07b keeps `volume.make`, checked through P3.07a′'s routes: code 500 · tests 500 · examples 300 · docs-as-code 60 · glue 45 = **1,405** (1,830 at ×1.3). P3.07b′ is the page, its server and `--page`: examples 240 · docs-as-code 15 = 255 (330 at ×1.3) |
| 2026-12-07 | **P3.07b measured 1,654 lines against its second estimate of 1,405 (×1.18):** code 492, tests 584, examples 489, docs-as-code 54, glue 35. The code held; the host's tests, a pretend stack in a real store, and the example `volume`, which finds a field all tissue, places the simulator's nuclei on the frame and measures their edges, grew. Its first measure of a nucleus, how much denser than a ring about it, found 16 of 40 at their depth, as defocus keeps the light; the edge's sharpness found all 40 sharper at their depth than 4 planes either side. A volume of 21 full frames took about 20 s. The new crate changed the lock file, so G2 ran too ([notes](m3/notes/P3.07b-3d-volume.md#size)). P3.07b is done (#110) |
| 2026-12-07 | **P3.07b′'s second estimate:** examples 285 (the page, from the draft written for P3.07a′, with a control to stretch the slices in z, as a 50× stack is some 26 times wider than deep, and its look 190; its server, moved from `deep-zoom` into the examples' helpers for both 50; `volume -- --page`, the page and a slice checked through its server on every run 45) · docs-as-code 20 = **305** (400 at ×1.3), against 255 at the split: the stretch, and the check through the server |
| 2026-12-07 | **P3.07b′ measured 292 lines against its second estimate of 305 (×0.96):** examples 281, docs-as-code 11. The page, 178, which the size tool counts as glue, came in under its 190; its server moved into the examples' helpers, and `volume`'s `--page` with its checks through it, as estimated. In a headless Chromium, the finest level's three slices, 5,472 × 3,648 × 21, came in 0.4 s and each coarser level's in about 60 ms; a person's look in a browser on Windows is the owner's, in the manual tests ([notes](m3/notes/P3.07b2-the-volumes-page.md#size)). P3.07b′ is done (#111) |
| 2026-12-07 | **P3.08's second estimate,** before its code: code 380 (`ext-py-nuclei`: the stains, each sample made linear through sRGB's curve, its optical density, and the amounts of haematoxylin and eosin through the inverse of Ruifrok and Johnston's matrix 50; the nuclei, Otsu's level on the haematoxylin, holes filled and specks removed, the distance transform's h-maxima as markers and the watershed, each size in µm through the pixel 110; the cells, each nucleus grown without overlapping 25; the measures in µm and the outlines as polygons 85; the node, its parameters and ranges, and its labels, polygons, table and report 110) · tests 400 (pytest: the stains on colours made from known amounts 60; each step on pictures made by hand, two touching discs split, a speck removed, a hole filled 110; the cells 40; the measures and their units on discs and ellipses 60; the node's parameters out of range, its table's columns and its artifacts 70; a field drawn from known nuclei, found against its own truth 60) · examples 420 (`nuclei`: 20× and 50× calibrated, a field of tissue at each, `raw-to-colour` and the node in a batch, its table and labels read back, the truth's nuclei placed on the frame, those in focus matched within 4 µm, F1 and the median area) · docs-as-code 75 · glue 95 (the manifest, `pyproject.toml`, the gate running a first-party Python extension's own tests in G1p and its test, and `tetera-api`'s Python examples). The first put the check against the truth in a Rust test; the example `nuclei` makes it, as `volume` does, and the pytest field checks the method on its own truth. **1,370** (1,780 at ×1.3): no split. Its libraries, locked by uv at least two weeks old: scikit-image 0.26.0 and SciPy 1.18.1 (Q65), and what scikit-image needs, among them Pillow, MIT-CMU, whose licence isn't in `deny.toml`'s list: the owner's word before the merge |
| 2026-12-07 | **P3.08 measured 1,419 lines against its second estimate of 1,370 (×1.04):** code 310, tests 476, examples 520, docs-as-code 69, glue 44. scikit-image's steps were a line each, so the code came in under; the example, which places the truth's nuclei on the frame and judges which are in focus, came in over. Of the nuclei in focus it found 642 of 644 at 20× and 64 of 64 at 50×, F1 0.998 and 1.000, their areas about a fifth under πab, as the simulator's nuclei fade toward their rims. Pillow (MIT-CMU), which scikit-image needs, was approved by the owner. A lock file was new, so G2 ran too ([notes](m3/notes/P3.08-object-recognition.md#size)). P3.08 is done (#112) |
| 2026-12-07 | **P3.09a's second estimate, and a split:** the whole came to 1,840 (2,390 at ×1.3), against 1,290 first: code 685 (binning for workflows: the camera call's binning, the mode chosen by it, the state's pixel, field, geometry and depth of field from the binned frame, and a dark chosen by its bits too, as the live view's 8-bit dark has the mode a binned 12-bit frame would take 105; `ext-histo`'s overview: its parameters, its grid, each tile's density averaged into coarser pixels and placed by its position 180; the tissue: Otsu's level with a floor, holes and specks by labelled parts, the regions as boxes merged 150; its artifacts 50; the focus map 200) · tests 700 · examples 330 · docs-as-code 85 · glue 40. The first had no dark by bits, no artifacts' code and an example of 140. Over 2,000 at ×1.3, it is split under the owner's standing approval: **the focus map goes to P3.09a′,** after it. P3.09a keeps binning, the overview and the tissue: code 485 · tests 490 (the host's binning, its refusals, the state under it, the camera put back after a run and a fault 170; the dark by bits 25; the SDKs' calls, Rust's and Python's 75; the level, the holes and specks, the regions merged, the tiles' places and the parameters 220) · examples 260 (`histo-overview`: 10× calibrated with a binned dark, the workflow over 10 × 8 mm, its artifacts read back, the truth's tissue over the rectangle, the agreement) · docs-as-code 70 · glue 35 = **1,340** (1,740 at ×1.3). P3.09a′ is the focus map: code 200 · tests 230 · examples 120 · docs-as-code 25 · glue 5 = **580** (755 at ×1.3) |
| 2026-12-07 | **P3.09a measured 3,187 lines against its second estimate of 1,340 (×2.38), past 2,000:** code 1,208, tests 1,559, examples 292, docs-as-code 92, glue 36. The tests came to three times their estimate: references done the long way for the distances, the closing, Otsu's level and the parts, a test for each gap the mutants found, and the host's pretend instrument, which draws a slide. The closing, by a disc through exact distance transforms, wasn't in the estimate: the spec's method agreed with the simulator's truth at 91.18 %, under the bar of 95 %, and with the closing at 96.52 %. It isn't split after the fact: `ext-histo` alone is some 2,700, and its overview and its tissue are one workflow. The new crate changed the lock file, so G2 ran too ([notes](m3/notes/P3.09a-the-overview-and-the-tissue.md#size)). P3.09a is done (#113) |
| 2026-12-07 | **P3.09a′'s second estimate,** before its code: code 330 (the points: tissue at least an inset from the glass, by the distance transform, spread by farthest-point sampling from the deepest 45; autofocus at each about the fit so far, those that find nothing skipped 45; the fit by least squares on centred coordinates, by how many points there are flat, a plane or a quadratic, a singular fit falling back to the simpler 90; the worst point dropped while it misses by more than half the depth of field 25; the parameters and their checks 30; the points' table, the map's image and the result's surface 95) · tests 450 (`ext-histo`'s own: the fit, exact on planes and quadratics, its model by count, a singular fit, outliers dropped and no more 140; the points, over tissue only, past the inset, spread, a thin tissue 90; the parameters 30; the host's: the pretend's autofocus over a surface it draws, nothing on its glass and a wrong z at a point, the map against its surface, the points skipped and dropped, the artifacts 190) · examples 140 (`histo-overview`: the section loaded again with a stronger surface, the map read back and judged against the truth's focus over tissue on a grid, and what one z would miss by) · docs-as-code 35 · glue 5 = **960** (1,250 at ×1.3), against 580 first: P3.09a's tests came to three times theirs, and the host's pretend now focuses. No split |
| 2026-12-08 | **A third serde_json advisory ignored until 2026-12-21,** with the owner's word: RUSTSEC-2026-0659, published that day, JSON text deserialized straight into a map with `bool` keys, a key beginning with a character beyond ASCII, makes an error message that isn't UTF-8, undefined behaviour. No map in Tetera's own code has `bool` keys. It is fixed in 1.0.156, released on 2026-12-06; ADR-0002's two weeks bar it until 2026-12-20, and 1.0.157, which fixes the other two, until 2026-12-21: serde_json is bumped then, and the three ignores dropped (`deny.toml`) |
| 2026-12-08 | **P3.09a′ measured 1,454 lines against its second estimate of 960 (×1.51):** code 604, tests 672, examples 142, docs-as-code 34, glue 2. The code came to nearly twice its estimate: the map as a type of its own, its table's described columns, and each point's miss from the surface fitted to the others, which 300 trials in Python chose over the spec's plain residual. The map was within 0.26 µm of the simulator's truth over tissue, 0.03 of the depth of field, where the overview's one z missed by 15 µm. A third serde_json advisory, RUSTSEC-2026-0659, was ignored until 2026-12-21 in a pull request of its own (#114) ([notes](m3/notes/P3.09a2-the-focus-map.md#size)). P3.09a′ is done (#115) |
| 2026-12-08 | **P3.09b's second estimate, and a split:** the whole came to 1,585 (2,060 at ×1.3), against 1,160 first. The scan stitches each region with `stitch.mosaic`'s own code, but `ext-histo` can't link `ext-stitch`: each extension's library exports `tetera_extension`, and two in one library don't link, as a test of two crates showed; a Cargo feature can't leave the entry out for one dependent, as one build of the workspace builds `ext-stitch` once. So `ext-stitch`'s code moves to a library beside the extensions, `stitching`, which both link (ADR-0034). Over 2,000 at ×1.3, the phase is split under the owner's standing approval. **P3.09b is the library:** code 45 (the library's root, without an extension's entry; `ext-stitch`, the extension alone; the mosaic's run saying its progress through its caller 25) · tests 30 (the progress within the span a caller gives) · examples 5 (the library's two, their imports) · docs-as-code 30 (the library's README, `ext-stitch`'s) · glue 30 (the library's manifest, `ext-stitch`'s) = **140** (180 at ×1.3); the 3,100 lines moved aren't counted, as none of them is written: only the lines changed are. **P3.09b′ is the histo scan, with Checkpoint D:** code 470 (the overview's run made the scan's first stage, its progress given a span 40; the parameters, the overview's nested with the tiles' overlap and the stitch's radius, and their checks 60; each region's tiles, its grid at the overlap, those whose field holds tissue in the mask, in the snake's order 60; each tile's z, the map's at its middle within the stage's travel, or the overview's z without a map 20; each region scanned unbinned into a dataset of its own, its tiles named 80; each stitched by the library's mosaic, within a span of the progress 40; the overview as a pyramid, the slide beneath the regions on the page 30; the result, each region's tiles, dataset, mosaic and place on the slide, and the report 90; the workflow, its descriptor and its stages 50) · tests 540 (`ext-histo`'s own: the tiles over masks drawn by hand, a disc, two parts, a strip and none; each tile's z from a surface and within travel; the parameters; the spans 200; the host's: the pretend made to keep its frames, read them back and write pyramids 120; a scan end to end, only the tiles over tissue, each at the map's z, the stages in order and the progress rising 100; a cancel in each stage keeping what is done 90; a slide with no tissue 30) · examples 400 (`histo-scan`: 10× calibrated, the section with the stronger surface, the scan over 10 × 8 mm; its tiles against the whole grid's, each tile's z against the truth's focus at its middle, each region's tiles against their truth, and the page 300; `deep-zoom.html` given layers, each a pyramid placed on the slide 100) · docs-as-code 60 · glue 25 (the manifest, the library as `ext-histo`'s, the descriptions) = **1,495** (1,945 at ×1.3) |
| 2026-12-08 | **P3.09b measured 121 lines against its second estimate of 140 (×0.86):** code 66, tests 0, examples 6, docs-as-code 24, glue 25; the 3,220 lines moved aren't counted. No test was written: the host's test of the stitch's progress covers the run through its caller, and the share a caller gives waits for P3.09b′'s scan, the first caller ([notes](m3/notes/P3.09b-stitching-as-a-library.md#size)). P3.09b is done (#116) |
| 2026-12-08 | **P3.09b′'s estimate stands at 1,495, and Checkpoint D is split from it as P3.09b″:** drafted before this row, as P3.09b's gates ran, the histo scan came to 1,865 lines without its notes, a fix in `stitching` with it. Its example, run on the simulator, showed the simulator's tissue reaching every field of 10× over the whole slide: of 1,540 fields 1 mm apart over 70 × 22 mm, none is wholly glass, its glass in patches smaller than a field. So a scan of 10 × 8 mm takes every tile, and "fewer than the whole grid" can't be shown on it. The simulator needs a section with an edge, as a slide's: in pieces, each an ellipse with a rough edge, on the CPU and in the GPU's kernels alike, and in `simulation/load` (code 150 · tests 120 · examples 40 · docs-as-code 30 · glue 10 = **350**, 455 at ×1.3), which would take P3.09b′ past 2,000 at ×1.3. Under the owner's standing approval: **P3.09b′ is the histo scan,** shown on the pretend and on a smoke run's window two fifths tissue, which takes 4 of its 6 tiles; **P3.09b″ is the slide's section and Checkpoint D,** with G2. |
| 2026-12-08 | **P3.09b′ measured 1,985 lines against its second estimate of 1,495 (×1.33):** code 571, tests 768, examples 476, docs-as-code 51, glue 119. The overview's run made the scan's first stage, its progress through its caller and its finds kept as soon as found, moved much of `histo.overview`'s code; the pretend learned to keep its datasets and artifacts in a real store; and the mutants asked for tests of the slide's bands, a region's extent and a refusal through the host. A fix in `stitching`, for a tile placed a hair under a whole pixel, came with it. On the GPU, 10 × 8 mm in 8.7 min, its 90 tiles within 0.05 pixel of their truths and 0.53 µm of their focus. Its `Cargo.lock` changed, so G2 ran beside G1 ([notes](m3/notes/P3.09b2-the-histo-scan.md#size)). P3.09b′ is done (#117) |
| 2026-12-08 | **P3.09b″'s second estimate, 610 (793 at ×1.3), against 350 first:** drafted while P3.09b′'s gates ran, before this row, the section's pieces came to 519 lines without the example. Code 210 (the pieces on the CPU and their checks 105; their launch and parameters 50; `Sample`'s pieces, no longer `Copy`, and `simulation/load`'s 50; the GPU's twin's fill 5) · tests 290 (the CPU's, the pieces against their ellipses and refused, 100; the GPU's twin across the edges 70; the kernel's flat pieces 20; the instrument's, the HTTP route's and the ground truth's 100) · examples 40 (`histo-scan` on two pieces, its full run checking fewer) · docs-as-code 30 · glue 40 (the kernel's twin, `.cu`, 35, which the first estimate counted as code). The first estimate left out the tests through the instrument and HTTP, and the GPU twin's own test |
| 2026-12-09 | **P3.09b″ measured 589 lines against its second estimate of 610 (×0.97):** code 202, tests 324, examples 21, docs-as-code 7, glue 35. On the GPU, the section in two pieces, the histo scan took 61 tiles of its grid's 90, within 0.04 pixel of their truths and 0.99 µm of their focus. G2, Checkpoint D's gate, passed; Checkpoint D's run is the owner's ([notes](m3/notes/P3.09b3-the-sections-pieces.md#checkpoint-d)). P3.09b″ is done (#118) |
| 2026-12-09 | **P3.10's second estimate, 520 (676 at ×1.3), against 930 first:** each of M3's paths already has an example that times itself, and G3 already measures the budgets and soaks for an hour, so the first estimate's G3 steps aren't needed. Code 230 (M3's seven budgets and their five examples in `perf`, the baseline's milestone 70; the soak's master flat, the sample put back after it, 30; a raster scan and its stitch in each cycle, counted, 70; a job past its limit cancelled 20; the summary's stitches and the rest 40) · tests 190 (the budgets and their keys 30; the fake server's calibration, preview and stitch 60; a cycle's raster and stitch, and their datasets deleted 40; a stitch that never ends, caught and cancelled 40; the soak's flat 20) · examples 50 (`perf:` lines in `stitch`, `deep-zoom`, `depth`, `nuclei` and `volume-routes`) · docs-as-code 30 (the page on performance, the baseline) · glue 20 |
| 2026-12-09 | **P3.10: the stitch's budget is 0.30 tiles a second, not 0.33.** G3's `perf` measured 0.32 and missed it. The stitch's own spread over six runs, P3.02e's, two of `perf`'s and three alone, was 0.32 to 0.37, its median 0.345: 0.33 sat within it. 0.30, a 10 × 10 scan in 5.6 min, is 6 % below the slowest run and 13 % below the median, outside the spread and still near enough to catch a slower stitch. Making the reads through `raw-to-colour` quicker, most of the stitch's time, is a task offered to the owner |
| 2026-12-09 | **P3.10 measured 473 lines against its second estimate of 520 (×0.91):** code 203, tests 237, examples 33. Milestone 3's seven budgets are met, the stitch's after it was lowered to 0.30; the soak stitches in each cycle, and starts its server with glibc's mmap threshold fixed, after two soaks failed on memory that glibc kept and nothing leaked. Checkpoint D's page has two faults, offered to the owner as a task |
| 2026-12-09 | **The preview example times its receipts on a monotonic clock, found after P3.10, 9 lines: examples 9.** G3's third `perf` read Milestone 1's preview 1.44 s high, both of its clients at once, and nothing was late. The example timed each receipt on the wall clock, which `systemd-timesyncd` steps forward by about 2 s every 32 s on this PC, as WSL2's monotonic clock runs about 6 % slow (R11); a step inside its 4 s run was added to every frame after it. Run 25 times, it read high in each of the 4 runs a step fell in, and in no other. Its receipts are now on a monotonic clock mapped to UTC once, as ADR-0019 intends: 25 runs, three across a step, all within 62 to 66 ms median. Notes: [P3.10's performance](m3/notes/P3.10-milestone-3-close.md#performance) |
| 2026-12-09 | **Milestone 4's first five phase specs,** in `m4/phases.md`, written by the agent under the owner's standing approval of 2026-12-09 for P4.01–P4.05: the five split into eleven along their seams, about 13,330 lines by first estimates (17,330 at ×1.3), none over 2,000 at ×1.3. Surveys of the server found what a browser app lacks: serving files, a port a test can read, the OpenAPI document without a server, the connection's state, and the live statistics' region; each is closed in the phase that first needs it. ADRs from 0034 on move up by one, and ADR-0036 is added for serving and testing the app. Q74–Q81 added (§14) |
| 2026-12-09 | **P4.01a's second estimate, and a split:** the whole came to 1,560 (2,030 at ×1.3), against 1,140 first: code 660 (the web steps, their reach, `npm ci` when the lock changes, and the summary 230; licences with SPDX expressions 130; advisories 90; the bundle's record 45; the app's first page, its router, strings and layers' folders 125; `doctor` 15; commands 25), tests 535, docs-as-code 60, glue 305 (ESLint's layer rules alone some 110). Split before its code, under the owner's standing approval: **P4.01a, the workspace and its static checks, 920** (code 340 · tests 235 · docs-as-code 60 · glue 285; 1,200 at ×1.3); **P4.01a′, the licences and advisories, 640** (code 320 · tests 300 · glue 20; 830). TypeScript 6.0.3, as typescript-eslint asks for below 6.1, and Playwright 1.64.1 for the Chromium on this PC; the rest the newest at least two weeks old |
| 2026-12-10 | **P4.01a measured 1,087 lines against its second estimate of 920 (×1.18):** code 276, tests 373, docs-as-code 56, glue 382. ESLint's layer rules and their tests, linted as if in the app, came to 200 of it; the gates' web steps, their reach and the summary to most of the rest. Its first G1 found the gate's own test running the app's steps in a scratch workspace with no app. Recorded here late, with P4.01b's estimate ([notes](m4/notes/P4.01a-the-apps-workspace.md)) |
| 2026-12-10 | **P4.01a′ measured 1,125 lines against its second estimate of 640 (×1.76):** code 669, tests 391, glue 65. The SPDX parser by precedence and reading the installed manifests' old forms took the licences to 284 against 130; the advisories to 202 against 90, with `until` and a list refused when wanting; and the first mutants, 7 missed of 84, had each command tested whole. The owner allowed BlueOak-1.0.0 for the tools, and let eight of their advisories wait until 2026-12-21. Recorded here late, with P4.01b's estimate ([notes](m4/notes/P4.01a2-the-apps-licences-and-advisories.md)) |
| 2026-12-10 | **P4.01b's second estimate, 1,430 (1,859 at ×1.3), against 960 first:** code 600 (serving the app, its paths' check, types and cache headers, and the folder refused without `index.html` 200; `[web] root`, `--web` and the listening line 70; `cargo xtask app`, `--dev` stopping Vite's whole process group and `--smoke` reading the page and each file it names 230; the specs' step, by `Covers:` and the server's reach, 80, which the first estimate left out; `doctor`'s Chromium 20) · tests 700 (serving 210; the configuration and the listening line 70; `app` 70; the fixture and its server 140; the first specs 70; the specs' step 80; the screenshots' script, under `web/e2e/`, 60) · docs-as-code 50 · glue 80 (Playwright's configuration, the scripts, TypeScript's and ESLint's for the specs). Under 2,000 at ×1.3: not split. Playwright 1.64.1, for the Chromium on this PC, build 1248 |
| 2026-12-10 | **P4.01b measured 2,025 lines against its second estimate of 1,430 (×1.42):** code 909, tests 1,035, docs-as-code 30, glue 51. `cargo xtask app` came to 426 against 230, reading the page's files and stopping its children with the standard library alone; the specs' step to 207 against 80; and the server run whole as a process, with its listening line and SIGTERM, to 169 of the tests. Serving itself came in under, 159 against 200. Over ×1.3 at the end, not at the estimate ([notes](m4/notes/P4.01b-the-app-served.md)) |
| 2026-12-10 | **P4.02a's second estimate, and a split:** the whole came to 1,940 (2,520 at ×1.3), against 1,030 first. The first left out the base styles and put the stylesheet's reader among the tests, where the gallery reads it too; and a spec now sets Chromium's own values against the reader's, and holds the app's script back to see the first frame. OScope's W0.2 measured 1,600 for the same ground. Split before its code, under the owner's standing approval: **P4.02a, the tokens and their contrast, 1,050** (code 580 · tests 450 · glue 20; 1,370 at ×1.3); **P4.02a′, themes, icons and the gallery, 890** (code 480 · tests 400 · glue 10; 1,160) |
| 2026-12-10 | **P4.02a measured 1,414 lines against its second estimate of 1,050 (×1.35):** code 752, tests 637, docs-as-code 11, glue 14. The stylesheet's reader came to 355 against 170, reading each form CSS gives a colour and refusing the rest by name; the colour scan to 120 against 60. Its run found mantis held down at 4.40, and the build rewriting `light-dark()` for older browsers. Recorded here late, with P4.02a′'s estimate ([notes](m4/notes/P4.02a-tokens-and-their-contrast.md)) |
| 2026-12-10 | **P4.02a′'s second estimate, 1,060 (1,380 at ×1.3), against 890 first:** code 560 (the theme's store 80; `host/`'s storage and the computer's scheme 50; the lines in `index.html` 20; the themes' names, a kept look read and applied 40; the chooser 60; the icons' registry and their files read 50; `Icon` 30; the gallery 180; its route, the app's start and strings 50) · tests 480 (the store 120; the lines in `index.html`, against the store's reading 50; the look read and applied 40; icons 60; the gallery 50; a spec 160) · glue 20 (`Icon`'s one-word name allowed in `ui/`; the package). Under 2,000 at ×1.3: not split. `@material-symbols/svg-300` 0.49.0, of 2026-11-12 |
| 2026-12-10 | **P4.02a′ measured 1,143 lines against its second estimate of 1,060 (×1.08):** code 557, tests 561, docs-as-code 3, glue 22. The store came to 44 against 80, the chooser to 83 against 60; `host/`'s tests, 72, weren't in the estimate. Its run found Playwright's whole-page picture cutting the gallery, as headless Chromium laid the page out again mid-picture ([notes](m4/notes/P4.02a2-themes-icons-and-the-gallery.md)) |
| 2026-12-10 | **P4.02b's second estimate, and a split:** the whole came to 1,850 (2,410 at ×1.3), against 1,420 first. The first left out the five props' table, axe's helper, the console rule and the README; `NumberField` came to 190 against 150, and the controls page to 140 against 70, each control in four states. Over 2,000 at ×1.3, it is split, under the owner's standing approval: **P4.02b, the fields, 1,130** (code 520 · tests 590 · docs-as-code 10 · glue 10; 1,470): the five props, `Field`, `TextField`, `NumberField`, the controls page, axe and the console rule. **P4.02b′, buttons, checkboxes and switches, 720** (code 365 · tests 340 · docs-as-code 5 · glue 10; 940): `Button`, `IconButton`, and `Checkbox` and `Switch` on reka-ui. axe-core comes in P4.02b, reka-ui in P4.02b′ |
| 2026-12-10 | **P4.02b measured 1,170 lines against its second estimate of 1,130 (×1.04):** code 525, tests 634, docs-as-code 10, glue 1. `NumberField` and its reading came to 173 against 190; the controls page with its route, link and strings to 169 against 130; the console rule's own tests, 35, weren't in the estimate ([notes](m4/notes/P4.02b-the-fields.md)) |
| 2026-12-10 | **P4.02b′'s second estimate, 790 (1,030 at ×1.3), against 720 first:** code 400 (`Button` and its four kinds 100; `IconButton` 45; `Checkbox` 80 and `Switch` 80 on reka-ui, each read-only by our own hand, as reka-ui's have no such state; their icons 5; the controls page's buttons, checkboxes and switches in each state 90) · tests 380 (`Button` 60; `IconButton` 40; `Checkbox` 60; `Switch` 60; the five props' table for them 30; the page's test 30; in Chromium, each by keyboard, the Tab order again 100) · docs-as-code 5 · glue 5. Under 2,000 at ×1.3: not split. reka-ui 2.11.0, of 2026-10-05, MIT, with 16 packages it needs, each MIT or Apache-2.0, installed as of 2026-11-26; 2.12.0, of 2026-11-27, is too new |
| 2026-12-10 | **P4.02b′ measured 814 lines against its second estimate of 790 (×1.03):** code 441, tests 370, docs-as-code 2, glue 1. The checkbox and the switch each carry their own look, 174 with what they share against 160; the buttons' look and the two buttons 151 against 145. The look spec's count of the gallery's icons, 5, wasn't in the estimate ([notes](m4/notes/P4.02b2-buttons-checkboxes-and-switches.md)) |
| 2026-12-10 | **P4.02c's second estimate, and a split:** the whole came to 1,720 (2,240 at ×1.3), against 1,340 first. The first left out the five props' rows for the choosers, `IconButton`'s label in a tooltip, the page's route and strings, a test for each workaround, and axe with each component open; the notices' store and their region came to 160 against 130. Over 2,000 at ×1.3, it is split, under the owner's standing approval: **P4.02c, choosers and the tooltip, 900** (code 480 · tests 410 · docs-as-code 5 · glue 5; 1,170): `Select`, `ToggleGroup`, `Tooltip`, the stylesheet for what is drawn at the page's root, and the choosers' page. **P4.02c′, dialogs and notices, 820** (code 415 · tests 400 · docs-as-code 5; 1,070): `Dialog`, `AlertDialog`, and the notices with their store. No new package: reka-ui is P4.02b′'s |
| 2026-12-10 | **P4.02c measured 1,197 lines against its second estimate of 900 (×1.33):** code 590, tests 603, docs-as-code 4, glue 0. The choosers page, with every state of both in a field and alone, came to 197 against 70; the five props' table for the choosers 73 against 20; the spec, with forced colours, which the manual run found wanting, 236 against 210 ([notes](m4/notes/P4.02c-choosers-and-the-tooltip.md)) |
| 2026-12-10 | **P4.02c′'s second estimate, 1,255 (1,630 at ×1.3), against 820 at the split:** code 660 (`Dialog` 90 and `AlertDialog` 70, each giving the focus back to what opened it, as reka-ui gives it only to its own trigger; the notices' store 100, three shown and the rest waiting, with their time; their region 120, with F8 and Escape for the one with the focus; the dialogs' and the notices' looks in the root stylesheet 90; the warning's colour and its pairs 5; the states' icons 5; a page of what floats, its route, strings and link 180, as the choosers' came to 197) · tests 590 (the dialogs 90; the store 110, on a hand-turned clock; the region 90; the page 40; in Chromium, each dialog's focus taken in, kept and given back, Escape and a press beside it, the notices by keyboard and on Playwright's clock, and axe in both themes with each open 260) · docs-as-code 5 · glue 0. The first left out the focus given back by our own hand, the notices' time and F8, the warning's colour, which P4.04b's *Degraded* needs, and a page of their own. Under 2,000 at ×1.3: not split. No new package |
| 2026-12-10 | **P4.02c′ measured 1,372 lines against its second estimate of 1,255 (×1.09):** code 642, tests 727, docs-as-code 3, glue 0. The dialogs' unit tests, with a page around each, came to 159 against 90, and the region's 157 against 90; the code came under, the dialogs and the opener 121 against 160, and their looks 50 against 90 ([notes](m4/notes/P4.02c2-dialogs-and-notices.md)) |
| 2026-12-10 | **P4.03a's second estimate, and a split:** the whole came to 1,890 (2,460 at ×1.3), against 1,140 first. The first left out the developer's page at its true size, 230 against 60, as P4.02's pages came to 124–197; the errors read from each of the server's four shapes, `{detail}`, a 422's list, problem details and the media routes' plain text; the recorded answers kept honest by a spec against a real server; `--openapi`'s own data root; and the media routes' tests against a dataset and a volume the test makes. Over 2,000 at ×1.3, it is split, under the owner's standing approval: **P4.03a, the typed client, 1,265** (code 450: `--openapi` 70, the document without serving, on the CPU with the small sensor and a data root of its own; the errors 100; the client 130, its time limit merged with the caller's abort, and properties by their paths; actions 120, followed with growing waits and cancelled on an abort; the freshness step and its reach 30 · tests 690: the client and its errors against recorded answers 220; actions on a hand-turned clock 170; freshness 70; against a real server 160; `--openapi` 45; the gate's steps 25 · docs-as-code 5 · glue 120: the types' script 100, its `package.json` lines and the generated files left out of lint 20; 1,645 at ×1.3). **P4.03a′, the media routes and the page of Things, 625** (code 320 · tests 300 · docs-as-code 5; 815 at ×1.3). Two packages, as the plan names: openapi-fetch (MIT), in what ships, and openapi-typescript (MIT), a tool, its TypeScript peer overridden to the app's 6.0. The lock file and the gate's code change: G2 is due |
| 2026-12-10 | **The race in cancelling a running job, 68 lines: code 24, tests 44.** `cancel` set a running job's flag under the jobs' lock and marked it `cancel_requested` after letting the lock go, so a job that saw the flag in between ended, and was kept in the history, without the mark; `tetera-api`'s jobs test saw it once in G0. The mark now goes in with the flag under one lock, and the change is told under it. A test hook holds `cancel` until the job has ended, so the test failed every time before the fix ([notes](m4/notes/the-cancel-race.md)) |
| 2026-12-11 | **P4.03a measured 1,727 lines against its second estimate of 1,265 (×1.37):** code 619, tests 1,053, docs-as-code 13, glue 42. 298 of the tests' lines are the server's answers, recorded; without them, ×1.13. The tests came to 1,053 against 690: the contract spec, 179 against 160, and the scripts' tests, 10 of them, spawning the check with a stand-in server; the glue came under, 42 against 120, as the types' script is code. Its first G1 failed on argparse's licence, Python-2.0, which the owner allowed for the tools on 2026-12-10 ([notes](m4/notes/P4.03a-the-typed-client.md)). P4.03a is done (#130) |
| 2026-12-11 | **P4.03a′'s second estimate, 1,440 (1,870 at ×1.3), against 625 at the split:** code 670 (the media routes 330: their addresses, their answers read through the client's time limit and errors, the DZI file read, and a volume's 64-byte header and voxels, typed; the Thing Descriptions typed by hand 80; the page of Things 260, its route, strings and the client given to the features) · tests 750 (the media routes' unit tests 200; against a real server 220, the fixture extension packed and installed, a frame captured, a pyramid and a volume made, and each route and its refusals; the Things 70; the page 130; in Chromium, an action run and a write refused by keyboard, every Thing's properties read, and axe in both themes 110; the spec's server restarted on its folder, and the screenshots 20) · docs-as-code 10 · glue 10 (the gate's `web server` step builds the fixture extension). The first left out the Thing Description, which the document leaves untyped; the client given to the features; a pyramid and a volume, which only an extension makes, so the spec installs one and the gate builds it; the log's files, kept only when its configuration says so; and actions cancelled from the page. Under 2,000 at ×1.3: not split. No new package. The gate's code changes: G2 is due |
| 2026-12-11 | **P4.03a′ measured 2,304 lines against its second estimate of 1,440 (×1.60):** code 873, tests 1,424, docs-as-code 7, glue 0. 228 of the tests' lines are the server's answers and descriptions, recorded; without them, ×1.44. The page came to 389 lines against 260, with its table, an action's four states and Cancel, the words for each failure, and its style; the media spec, with the package made and uploaded, to 371 against 220; the media routes' unit tests to 341 against 200, each field of the header and each refusal. The gate's lines are counted as code. Over 2,000 measured, though its estimate at ×1.3 was under the cap ([notes](m4/notes/P4.03a2-the-media-routes-and-the-page-of-things.md)). P4.03a′ is done (#132) |
| 2026-12-11 | **P4.03b's second estimate, and a split:** the whole came to 2,095 (2,725 at ×1.3), against 1,220 first. The first counted the tests as P4.03a′'s pages and specs were counted before they ran over: a fake socket on a hand-turned clock, for the waits; the connection's four states, each by its cause; a spec whose server is stopped and started again on its port, which the specs' fixture can't do yet; and the store's rules, each on the clock. Over 2,000 at ×1.3, it is split, under the owner's standing approval: **P4.03b, the sockets and the connection, 1,090** (code 370: the sockets 200, shared, kept open with their waits, and subscribing again each time they open; the connection 120, from the `status` Thing's socket, its 3 s of silence, and the API's version read once; the page's state and its strings 40; `app/` giving it 10 · tests 710: the sockets against a fake on a hand-turned clock 300; the connection 160; against a real server 220, stopped and started on its port, an observed value after the restart, and the version; the page 30 · docs-as-code 10; 1,420 at ×1.3). **P4.03b′, live properties, 1,005** (code 440: a Thing's store 300, its composables 60, the page live 80 · tests 560: the store on a hand-turned clock 360, the page 60, against a real server 140 · docs-as-code 5; 1,310 at ×1.3). No new package, nor change to the gates |
| 2026-12-11 | **P4.03b measured 1,288 lines against its second estimate of 1,090 (×1.18):** code 429, tests 855, docs-as-code 4, glue 0. The sockets came to 240 against 200, their handlers taken off a dropped socket and their messages read by kind; the tests to 855 against 710, the fake sockets 77 and the screenshots 31 uncounted. Each name is asked for in a message of its own, as the server skips the rest of a message after a name it refuses ([notes](m4/notes/P4.03b-the-sockets-and-the-connection.md)). P4.03b is done (#133) |
| 2026-12-11 | **P4.03b′'s second estimate, 1,145 (1,490 at ×1.3), against 1,005 at the split:** code 480 (a Thing's store 320: its observed properties kept by the socket, the others read at the quickest interval asked, read again after an event at most every 250 ms with a last read after a burst, every property read again when the socket opens, a write shown at once and rolled back with the server's reason, events to their listeners, and a value stale once unconfirmed for 5 s; its composables 60; the page live 90; the sockets given by `app/` 10) · tests 660 (the store on a hand-turned clock against fake sockets and a fake server 420; the page 60; against a real server 160, a value set by another client, observed and read, a refused write gone back, and the values back after a restart; the screenshots 20) · docs-as-code 5. P4.03b's tests ran ×1.20 over; the store's are counted at that. Under 2,000 at ×1.3: not split. No new package, nor change to the gates |
| 2026-12-11 | **P4.03b′ measured 1,639 lines against its second estimate of 1,145 (×1.43):** code 613, tests 1,022, docs-as-code 4, glue 0. The store came to 496 against 380, for what the estimate didn't hold: nothing read while the connection is Lost, a read after a burst of told values, as the broker drops the newest and keeps the socket, and writes counted as changes; its tests to 748 against 420, for the mutants' 19 misses ([notes](m4/notes/P4.03b2-live-properties.md)). P4.03b′ is done (#134) |
| 2026-12-11 | **P4.04a's second estimate, 1,470 (1,910 at ×1.3), against 1,240:** code 710 (the rail and its items, a toolbar of links 170; the layout and the shell 90; the routes, each tab a chunk, and their placeholders 100; the keyboard: the rail's roving focus, the digits, the focus to the heading, the skip button 110; the page without a server, after 2 s, over the tab kept mounted 90; each tab's boundary 60; the connection's word 50; the icons and strings 40) · tests 750 (units 330; specs in Chromium 400: the keyboard's paths, the server stopped and started with a tab's state kept, a chunk loaded again, axe on each tab in both themes, no flash at the start; the screenshots 20) · docs-as-code 10. The first page's spec, and the specs that open `/`, follow Control. Under 2,000 at ×1.3: not split. No new package; eight icons from the approved set |
| 2026-12-11 | **P4.04a measured 1,837 lines against its second estimate of 1,470 (×1.25):** code 814, tests 1,010, docs-as-code 13, glue 0. The shell came to 174 against 90, for its two kinds of failure and where the focus goes; the eight tabs' chunks and their two layouts to 251 against 100; the shell's unit tests to 298 ([notes](m4/notes/P4.04a-the-shell.md)). P4.04a is done (#135) |
| 2026-12-11 | **P4.04b's second estimate, and a split:** the whole came to 1,835 (2,385 at ×1.3), against 1,160 first: the jobs' store and their place in the panel, with a Cancel, the last ten and a job's log, came to 370 code alone, and P4.04a's tests ran ×1.25 over. Over 2,000 at ×1.3, it is split, under the owner's standing approval: **P4.04b, the status and notices, 1,030** (code 500: the indicator, its icon, word and unread count 100; the panel beside the rail, opened and closed, and its focus 110; the subsystems 70; the status's store and its notices 80; the history and its unread count 80; a refusal raised in one call 20; strings, icons and the levels' pairs on the rail 40 · tests 520: units 280; specs against a server 220, the roll-up followed within a second, a stage alarm injected and cleared, a refusal raised, and axe on the panel in both themes; the screenshots 20 · docs-as-code 10; 1,340 at ×1.3). **P4.04b′, the jobs, 805** (code 370: the jobs' store 170, read again after each event, the last ten from `jobs.list`; the jobs in the panel, their progress, Cancel and a log on asking 160; their ends as notices 40 · tests 430 · docs-as-code 5; 1,050 at ×1.3). No new package, nor change to the gates |
| 2026-12-11 | **P4.04b measured 1,300 lines against its second estimate of 1,030 (×1.26):** code 565, tests 725, docs-as-code 10, glue 0. The indicator's unit tests came to 241 against a share of 280 for every unit, as they run on the clock, through a lost server and a remounting; the history 93 against 50 ([notes](m4/notes/P4.04b-status-and-notices.md)). P4.04b is done (#136) |
| 2026-12-11 | **P4.04b′'s second estimate, 1,120 (1,460 at ×1.3), against 805 at the split:** code 430 (the jobs' shape and sums 60; their store 120, `jobs.active` followed once Online, the last ten ended read again from `jobs.list` when a job ends or leaves the active list, one read at a time with one more after; their ends as notices 45, against a first reading, each once; the jobs in the panel 180, their progress, Cancel, how each ended and a log on asking; strings and the panel 25) · tests 680 (units 470: the store against a fake server and socket, an event dropped; the ends; the section; the sums · specs 180, against a server with the fixture extension installed, its workflow succeeding and failing and a scan cancelled from the panel, axe in both themes · the screenshots 30) · docs-as-code 10. P4.04b ran ×1.26; under 2,000 at ×1.3, not split. No new package, nor change to the gates |
| 2026-12-11 | **P4.04b′ measured 1,500 lines against its second estimate of 1,120 (×1.34):** code 475, tests 1,022, docs-as-code 3, glue 0. Over 1,460 at ×1.3 by 40, in the tests: those the mutants asked for, the jobs server by hand (119), and the `jobs` description recorded (112) ([notes](m4/notes/P4.04b2-the-jobs.md)). P4.04b′ is done (#137) |
| 2026-12-11 | **P4.05a's second estimate, and a split:** the whole came to 2,095 (2,725 at ×1.3), against 1,280 first: the page's side, its numbers, staleness and rest came to 180 code alone, and P4.04b′'s tests ran ×1.5 over. Over 2,000 at ×1.3, it is split, under the owner's standing approval: **P4.05a, the preview client, 1,375** (code 575: the header 60; the worker's stream, its socket, the whole state and decoding 150; the page's side, one frame waiting, acknowledged after drawing, the rate, the latencies and staleness 180; the page's visibility 20; the 2D canvas 40; the live view, sized in device pixels, with its numbers 110; strings 15 · tests 790: the header 110; the stream against a socket by hand 180; the page's side 230; the view 90; specs 180, frames drawn and acknowledged, a hidden page's session closed, stale after the stream stops · docs-as-code 10; 1,790 at ×1.3). **P4.05a′, WebGL2 and Start and Stop, 720** (code 315: the WebGL2 renderer 150; the 2D canvas as its fallback and a lost context made again 50; Start and Stop as the camera's `streaming` says 100; strings 15 · tests 400: units 180; specs 190, a lost context, Start and Stop, axe in both themes; the screenshots 30 · docs-as-code 5; 935 at ×1.3). No new package, nor change to the gates |
| 2026-12-11 | **P4.05a measured 1,908 lines against its second estimate of 1,375 (×1.39):** code 866, tests 1,032, docs-as-code 10, glue 0. Over 1,790 at ×1.3 by 118, in the code: the page's side, estimated at 120, came to 290, its numbers, staleness, rest and the stop's wait for the socket's close each more than they looked; the tab's move to `app/` counts whole. The manual run found the view asking for 16 × 16 frames while the shell hid its tab, and a view with no area now rests ([notes](m4/notes/P4.05a-the-preview-client.md)). P4.05a is done (#138) |
| 2026-12-11 | **P4.05a′'s second estimate, 976 (1,269 at ×1.3), against 720 at the split:** code 330 (the WebGL2 renderer 150, one textured quad fitted by its viewport; the renderer chosen, the 2D canvas its fallback, and a lost context made again 50; Start and Stop as the camera's `streaming` says, read again after each, and the view saying the camera is stopped 110; strings and icons 20) · tests 640 (units 290: the renderer chosen and drawing against a WebGL2 by hand, a lost context, Start and Stop against a camera by hand · specs 210: WebGL2 and the 2D canvas each drawing, read from the screen, a lost context made again, Start and Stop, axe in both themes · the latency's measure 110, exposure end to paint on a release server, outside the specs · the screenshots 30) · docs-as-code 5 · glue 1, its `npm run` line. P4.05a ran ×1.39; under 2,000 at ×1.3, not split. No new package, nor change to the gates |
| 2026-12-11 | **P4.05a′ measured 1,161 lines against its second estimate of 976 (×1.19):** code 269, tests 882, docs-as-code 9, glue 1. The code came in under, at 269 against 330: the renderer at 127 against 150, without a vertex array of its own. The tests came in over, at 882 against 640: a WebGL2 context and a camera by hand, 141, which the estimate left out, and two specs it didn't hold, WebGL2's picture set against the 2D canvas's and the browser's read-back warning. Done, #139 |
| 2026-12-11 | **P4.05b's second estimate, and a split:** the whole came to 2,493 (3,240 at ×1.3), against 1,400 first. The frames' header doesn't say which region each shows, so a frame made before a zoom took effect can't be placed: the header gains the region and the whole frame's size (ADR-0019, amended), a part the first estimate didn't hold. The ROI, drawn and moved by pointer and by keys and written to the server, came to 170 code alone, and P4.05a′'s tests ran ×1.4 over. Over 2,000 at ×1.3, it is split, under the owner's standing approval: **P4.05b, zoom and pan, 1,118** (code 385: the header's region and frame size, written and read, 60; the transform 110; zoom and pan by wheel, drag and keys, and the zoom shown 125; the region asked for 30; frames placed by their region, nearest past one to one 50; strings 10 · tests 725: the server's part 70; the header 35; the transform 170; the view's zoom and pan 150; the region in the client's state 40; the renderers' placing 60; the test frames' headers 20; specs 150, zoom and pan by wheel, drag and keys, the frames' resolution zoomed, nearest past one to one; the screenshots 30 · docs-as-code 8; 1,453 at ×1.3). **P4.05b′, the overlays, 1,375** (code 635: `statistics_region` on the server, checked and applied 60; the toolbar and the statistics read 60; the layer over the canvas 40; the crosshair 25; the ROI 170; the histogram 100; saturation 50; the profiles 100; strings 30 · tests 710: the server's part 90; the overlays' maths 150; the ROI 130; the toolbar and overlays 100; specs 200, an ROI by keyboard and its statistics, each overlay, axe on the toolbar in both themes; the screenshots 40 · docs-as-code 8 · glue 22, the API's types; 1,790 at ×1.3). No new package, nor change to the gates |
| 2026-12-11 | **P4.05b measured 1,395 lines against its second estimate of 1,118 (×1.25):** code 490, tests 900, docs-as-code 5, glue 0. Under 1,453 at ×1.3 by 58. The transform and the live view came in over, at 490 against 385, and so did the tests: eleven the mutants asked for, and three specs the estimate didn't hold, the squares refused on a blank buffer, a drag past the canvas's edge, and WebGL2's picture set against the 2D canvas's zoomed. The live specs now run one at a time, as the debug simulator's streaming servers starved each other side by side ([notes](m4/notes/P4.05b-zoom-and-pan.md)). Done, #140 |
| 2026-12-11 | **P4.05b′'s second estimate, and a split:** the whole came to 2,035 (2,646 at ×1.3), against 1,375 at P4.05b's split. The ROI's handles, by pointer and by keys, and the layer the overlays share came to more than they looked; the statistics must say the region they were worked out for, a correction to the spec; and P4.05b's tests ran ×1.24 over. Over 2,000 at ×1.3, it is split, under the owner's standing approval: **P4.05b′, the crosshair and the ROI, 1,235** (code 570: `statistics_region` on the server, checked and applied, and the statistics saying their region, clipped to a smaller frame, 85; the transform's points both ways 20; the ROI's maths, drawn, moved, resized and held in the frame, 80; the live view's toolbar, the statistics followed and the region written 110; the layer, the crosshair, and the ROI with its handles 170; the ROI's statistics 70; strings and tokens 35 · tests 660: the server's part 130; the ROI's and the points' maths 110; the layer, the toolbar and the ROI 200; the statistics by hand 30; specs 160, an ROI by keyboard and its statistics the server's, the crosshair and the ROI following a zoom and a pan, axe on the toolbar and the handles in both themes; the screenshots 30 · docs-as-code 5; 1,606 at ×1.3). **P4.05b″, the histogram, saturation and the profiles, 800** (code 365: their maths 110; the histogram's panel, linear or logarithmic, 90; saturation and the profiles over the frame 70; the profiles' point picked, and its handle, 60; the toolbar's switches and strings 35 · tests 430: the maths 140; the panel and the overlays 130; specs 130, each overlay following a zoom and a pan, the profiles' point the server's, axe; the screenshots 30 · docs-as-code 5; 1,040 at ×1.3). The API's types are made by a tool and not counted, so the split's 22 of glue is 0. No new package, nor change to the gates |
| 2026-12-12 | **P4.05b′ measured 1,845 lines against its second estimate of 1,235 (×1.49):** code 715, tests 1,127, docs-as-code 2, glue 1. Over 1,606 at ×1.3 by 239. The code came in ×1.25 over, the layer's styles and pointer handling, and the throttle P4.05b's state now shares; the tests ×1.71: the fakes for a new Thing, the writes in turn and the throttle's cancel the mutants asked for, and two fixes after the manual run, a drag with Shift begun on the ROI, and the statistics' table resizing the view as they went and came ([notes](m4/notes/P4.05b2-the-crosshair-and-the-roi.md)). Done, #141 |
| 2026-12-12 | **P4.05b″'s second estimate:** 1,320 (1,716 at ×1.3), against 800 at P4.05b′'s split, its tests taken at P4.05b′'s measure. Under 2,000 at ×1.3, it isn't split. Code 500: their maths, the histogram's scales, the mask's cells in the frame's pixels and the profiles' points, 120; the histogram's panel over the view's corner, linear or logarithmic, 100; saturation over the frame 45; the profiles along the view's edges, and their lines over the frame, 85; the point picked by a click or its handle's arrows, and written with the ROI, 90; the toolbar's switches and the statistics shared 30; strings and tokens 30 · tests 815: the maths 170; the histogram's panel 90; saturation, the profiles and the point in the layer 180; the view's switches, and the point picked and written 130; the statistics by hand 40; specs 170, each overlay following a zoom and a pan, the profiles' point and values the server's, axe on the toolbar and the panel in both themes; the screenshots 35 · docs-as-code 5. The server is unchanged: its statistics hold the histogram, the mask and the profiles, and `statistics_region` already takes the row and column. No new package, nor change to the gates |
| 2026-12-11 | **Scans without a frame on a debug server, 115 lines: tests 109, glue 6.** In the debug build, the simulator took 6 to 17 s for a full frame of the small sensor on the CPU far from focus, past the 10 s a scan waits for one, so every scan on a debug server failed with "no frame exposed after … within 10s"; a release build takes 0.3 s. `tetera-sim` is now built optimised in dev and test builds, as the dependencies are (ADR-0005's amendment), and takes 0.4 s. A test in `tetera-server`'s `serve.rs` scans one plane far below focus on the binary, as a debug server runs it; it failed every time before the fix ([notes](m4/notes/the-scans-on-a-debug-server.md)) |
| 2026-12-11 | **Milestone 4's last seven phase specs,** P4.06 to P4.12, in `m4/phases.md`, written by the agent under the owner's standing approval of 2026-12-11: the seven split into twenty-one along their seams, about 25,240 lines by first estimates (32,810 at ×1.3), none over 2,000 at ×1.3. Surveys of the server found what the tabs lack: the instrument's settings observable and changed while streaming, a jog's watchdog, the stage held by a job, a scan's progress typed, the Gallery's events, any frame in deep zoom, uploads and import, a typed node catalogue, kept annotations, reports, and fixes to settings, the log's tail and power; each is closed in the phase that first needs it. Three ADRs for M4 (0041–0043), the plan's 0041 for reports becoming part of 0043, so M5's move up by two. OpenSeadragon, VTK.js and Playwright's Firefox approved by the owner. Q82–Q94 added (§14) |
| 2026-12-11 | **P4.06a's second estimate, and a split:** the whole came to 1,680 (2,185 at ×1.3), against 1,260 first: code 740, tests 940. The first estimate took the tests at 1.08 times the code; P4.05b′'s measured 1.58, so these are taken at 1.27. Surveys for the code found the virtual camera takes no ROI (`roi_step` is `None`), so *Crop to ROI* needs the simulator to render a region first. Split before its code, under the owner's standing approval: **P4.06a, the camera panel, 1,110** (code 540: the configuration observable as a read-only `configured` kept from the HAL's `Configured` event 50, a write while streaming made around a stop and a start 50, refused during a hardware job, naming it, 40; the panel and its fields from the capabilities 400 · tests 570: the server's 200, units 220, specs 150; 1,445 at ×1.3); **P4.06a′, the camera's ROI, 570** (code 200 · tests 370; 740 at ×1.3) |
| 2026-12-11 | **P4.06a′'s second estimate:** 690 (897 at ×1.3), against 570 at P4.06a's split, its fixtures counted, as P4.06a's measure taught: its units came to 2.35 times their estimate, a recorded description and a camera by hand among them. Under 2,000 at ×1.3, it isn't split. Code 190: a mode's pixel size in the HAL's capabilities 10; the virtual camera's ROI in steps of 2, the region cut from the whole sensor's render, its frames' readout shortened with their rows, 70; the frame's region made the sensor's, offset by the ROI already set and widened outward to the step, 45; *Crop to ROI* and *Whole sensor* in the live view's toolbar, hidden for a camera that takes no ROI, and the view's ROI moved with the camera's, 65 · tests 500: the simulator's and the HAL's 130; units 230 (the conversion's properties 90, the view's 100, their fixtures 40); specs and pictures 140 · examples 0 · docs-as-code 0 · glue 0. Surveys for the code found the view already fits a frame of a new size; and that a region cut from the whole render is the whole frame's own, noise and all, where a render of the region alone would move its vignetting and its noise. The cut is taken; a crop's render costs the whole frame's. |
| 2026-12-12 | **P4.06b's second estimate, and a split:** the whole came to 2,550 (3,315 at ×1.3), against 1,350 first: code 810, tests 1,740. Its tests are taken at about twice the code, as P4.06a's (1.74) and P4.06a′'s (4.1) came to, with the tests the mutants ask for counted, about 80 and 60 lines. Surveys for the code found the stage Thing's `jog` refuses a second jog as busy (the driver's own check), the camera's check of a running hardware job to share, and no workflow that moves the stage through the Thing during a job: extensions move it through the instrument, and the examples between jobs. Split before its code, under the owner's standing approval: **P4.06b, the stage panel, 1,490** (code 490: a jog held by its page, renewed, its watchdog the Thing's, 70; moves, jogs and homing refused during a hardware job, the camera's check shared, 50; the panel, its position, state, alarm and Home, *Move to* checked against the travel, the speed and Halt pinned, 370 · tests 1,000: the server's 260; units 460, a stage by hand 130 of them; specs and pictures 195; the mutants' 80; 1,935 at ×1.3); **P4.06b′, stepping and jogging by buttons and keys, 1,060** (code 320: a press and a hold told apart 90, the step pad 130, the keys 70, strings and icons 30 · tests 740: units 470, specs and pictures 210, the mutants' 60; 1,380 at ×1.3) |
| 2026-12-12 | **P4.06b′'s second estimate:** 1,130 (1,469 at ×1.3), against 1,060 at P4.06b's split, its tests at about twice its code as P4.06b's came to (1.98), its fixtures and the mutants' tests counted. Under 2,000 at ×1.3, it isn't split. Code 340: a press and a hold told apart, the hold's jog renewed every 200 ms and ended on release, on the page's going or its losing the focus, 90; the step pad, its buttons by axis and way, its steps for x and y and for z, the jog's speed the stage's held to the axis's fastest, 150; the keys, the arrows, Page Up and Page Down, and Escape, outside a field, a list, a menu, a dialog or a key already taken, 60; the tab, the strings and the icons 40 · tests 790: units 480 (the press and the hold on a clock by hand 160, the keys 60, the pad over the stage by hand 260); their fixtures 65 (the recorded `move_by`, `jog` and `stop_jog`, and the stage by hand answering them); specs and pictures 185; the mutants' 60 · examples 0 · docs-as-code 0 · glue 0. Surveys for the code found the live view's canvas takes + − 0 1 and its overlays' handles the arrows, each marking the key handled; the rail takes the arrows as a list of tabs; the shell's digits skip fields, lists, menus and dialogs, as the stage's keys will; and the notices close on Escape without marking it handled, which they will, so a halt isn't asked for by closing a notice. P4.06b's jog renews only the same jog, so the pad keeps the speed it started with until release |
| 2026-12-12 | **P4.06c's second estimate, and a split:** the whole came to 2,800 (3,640 at ×1.3), against 1,100 first: code 940, tests 1,860, its tests at about twice its code as P4.06b's (1.98) and P4.06b′'s came to, the mutants' counted. Surveys for the code found the objective and the light computed properties, read each second, though their mounts already tell each change (`Fitted`, `Changed`), so each is followed on a thread of its own as the camera's `configured` is; the jobs' check of a running hardware job to share; nothing that writes the objective or the light through its Thing during a job, the examples fitting an objective before theirs; the features unable to import the jobs' store (ADR-0035), so the Control tab gives each panel the hardware job running; no pixel size in a frame's metadata, so the app works it out: the calibration's pixel is a sensor pixel unbinned, a binned mode's frame pixel the mode's pitch over the first mode's, and the virtual camera's modes bin 1, 2 and 3 with no binning of their own; and the calibration's `camera_to_stage` taking a pixel's offset, columns and rows, to the stage's as `M · p`, as the SDK's `to_stage` and the histology scan use it, where its doc comments say `p · R(θ)`. Split before its code, under the owner's standing approval: **P4.06c, the objective and the light, 1,410** (code 470: `objective.current` and `illumination.state` observable, kept from the mounts' events, and their writes refused during a hardware job, naming it, 100; the objective's panel, the catalogue with each magnification and NA and *None fitted*, and the light's, on and off, the intensity and the colour temperature within the channel's range, 270; the controls greyed while a hardware job runs, naming it, 60; strings 40 · tests 940: the server's 200; units 480; specs and pictures 200; the mutants' 60; 1,833 at ×1.3); **P4.06c′, µm in the live view, centring, and Checkpoint E, 1,390** (code 470: a frame pixel's size, the calibration's or nominal and said so, 80; the scale bar, 1, 2 or 5 × 10ⁿ µm, 110; the cursor's place in frame pixels and µm 80; centring by double-click through `camera_to_stage`, or a notice without it, 100; the arrows as the image shows them, with a calibration, 70; strings 30 · tests 920: units 600; specs and pictures 260, the pixel's size calibrated on the simulator first; the mutants' 60; 1,807 at ×1.3). Checkpoint E's entry goes with P4.06c′, as it needs the live view in µm |
| 2026-12-12 | **P4.06c′'s second estimate, and a split:** the whole came to 1,690 (2,197 at ×1.3), against 1,390 at P4.06c's split: code 550, tests 1,140, its tests at about twice its code as P4.06c's came to (2.44, its recorded descriptions among them). The survey found: `calibration.current` is read, not observed, so a page reads it again when the objective changes and when a hardware job ends; a frame pixel is the calibration's sensor pixel, unbinned, times the first mode's width over the mode's and times the binning, as the workflows take it, or nominally the first mode's pitch over the objective's magnification; the stage jogs along one axis only, so with a calibration a step follows the image and a jog the stage's axis nearest it; and the simulator's truths, its pixel at the sample and its camera's angle, against which the centring spec checks a move. Split before its code, under the owner's standing approval: **P4.06c′, µm in the live view, 1,035** (code 335: a frame pixel's size, the calibration's or nominal and said so, read again as the objective changes, 120; the scale bar, 1, 2 or 5 × 10ⁿ µm, 110; the cursor's place in frame pixels and µm, 80; strings 25 · tests 700: units 330; the camera's world with the objective and the calibration, and the calibration's description recorded, 180; specs and pictures 150; the mutants' 40; 1,346 at ×1.3); **P4.06c″, centring, the arrows by the image, and Checkpoint E, 655** (code 215: centring by double-click through `camera_to_stage`, the mode and the binning in it, or a notice without it, 100; the arrows and keys as the image shows them, a jog along the nearest axis, 100; strings 15 · tests 440: units 290; specs and pictures 130, the pixel's size calibrated on the simulator first; the mutants' 20; 852 at ×1.3). Checkpoint E's entry goes with P4.06c″, the Control tab's last |
| 2026-12-12 | **P4.06c″'s second estimate:** 690 (897 at ×1.3), against 655 at P4.06c′'s split, its tests at about twice its code as P4.06c′'s came to (2.07). The survey found: the pad's four ways and the arrow keys share one `Way` each, so with a calibration each of x's and y's is taken to the image's right, left, up and down, up being the rows' least, and through `camera_to_stage` to the stage's; the stage feature reads `calibration.current` and the objective itself, the live view's reads again being the same property's in the tab; and the move a double-click asks for is checked against the simulator's truths, its pixel and its camera's angle, as P4.06c′'s spec checked the pixel's size. Under 2,000 at ×1.3, it isn't split. Code 200 (centring by double-click, the offset taken to the sensor's unbinned pixels by the mode and the binning and through the matrix, or a notice without a calibration, 90; the arrows and keys as the image shows them, a step along the image's way and a jog along the nearest axis, with their labels, 95; strings 15) · tests 490 (units 300: centring's offsets 40, the double-click 80, the image's ways 40, the pad calibrated 100, the stage's world with the objective and the calibration 40; specs and pictures 170, the pixel's size calibrated on the simulator first; the mutants' 20) |
| 2026-12-12 | **P4.07a's second estimate, and a split:** the whole came to 3,270 (4,251 at ×1.3), against 1,300 first: code 1,100, tests 2,170, its tests at about twice its code as P4.06's phases came to (1.74 to 2.44, and 4.1 for P4.06a′), where the first had them equal. The survey found: a tab is taken down as it is left, so the form and its plan are kept in a store, for the plan to follow a change made after coming back; `scan.preview` needs an objective fitted, and refuses a position outside the travel, and an autofocus for a z pattern, in its own words, which the form shows; a plan gives its positions, grid, field and time, but not its bytes, which the app works out from the first mode's pixels, 2 bytes each, uncompressed; a scan's step is told as a share and a sentence through 21 callers' closures, so a tile's place is better kept by `ScanControl`, which the engine and the `scan` Thing already share; and a project is made by `datasets.create_project`, which checks its name. Split before its code, under the owner's standing approval: **P4.07a, the scan's form, 1,480** (code 500: the form's patterns, defaults and what is wrong with them, and the request they make, 130; its store, the plan asked 300 ms after the last change and as the stage moves, only the latest's answer kept, 120; the fields and *Here* 200; the estimate's line 15; strings 35 · tests 980: units 620; the scan's world by hand, with the Thing's description recorded, 140; specs and pictures 180; the mutants' 40; 1,924 at ×1.3). **P4.07a′, the plan's map, 1,060** (code 360: a tile's place in the scan's progress 50; the map's scale 70; the map, its travel, tiles, path, and the stage and its field, 160; the z pattern's ruler 60; strings 20 · tests 700: the server's 60; units 400; specs and pictures 200; the mutants' 40; 1,378 at ×1.3). **P4.07a″, the project, and the plan's warnings, 730** (code 240: the project, chosen or made in a dialog, 100; the dataset's name 20; the bytes, and the disk's free 50; the warnings 50; strings 20 · tests 490: units 320; specs and pictures 140; the mutants' 30; 949 at ×1.3) |
| 2026-12-12 | **P4.07a′'s second estimate:** 1,250 (1,625 at ×1.3), against 1,060 at P4.07a's split, its tests at 1.9 times its code (P4.07a's came to 1.41, with much of its code in fields). The survey found: a plan may hold 100,000 positions, so its tiles are drawn as a few paths, not an element each; a plan of some hundred µm can't be seen at the scale of a travel of 100 mm, so the map is fitted to the plan, the travel in an inset of its own with the plan and the stage in it; the live view's rows run along the stage's +y, so the map has +y down, as the live view and a stitched mosaic do; and the scan's step tells a message only, through 21 callers' closures, so the tile's place is kept by `ScanControl`. Code 430: a tile's place in the scan's progress 50; the map's geometry 85; the map and its inset 170; the z pattern's ruler 90; the tab and the strings 35 · tests 820: the server's 60; units 490; specs and pictures 230; the mutants' 40. Under 2,000, so not split |
| 2026-12-12 | **P4.07a″'s second estimate:** 860 (1,120 at ×1.3), against 730 at P4.07a's split, its tests at 1.4 times its code. The survey found: a scan takes the whole sensor at 16 bits a pixel whatever the live view's mode, so its bytes are the camera's first mode's, times the plan's positions; the pixel size read as nominal before the calibration is known would flash its warning as the tab opens, so `useCalibration` says when it knows; and a dataset's name left empty is given by the scan's start, so the date and time are put to it in P4.07b, which starts it, and are the field's hint here. Code 360: the project, chosen or made in a dialog, 130; the name 15; the bytes and how they are written 40; the warnings 105; the tab, its line and the strings 70 · tests 500: the scan's world 40; units 280; specs and pictures 150; the mutants' 30. Under 2,000, so not split |
| 2026-12-12 | **P4.07b's second estimate, and a split:** the whole came to 1,930 (2,510 at ×1.3), against 1,100 first: code 755, tests 1,175, its tests at 1.5 times its code as P4.07a's phases came to (1.41, 0.85 and 2.1). The survey found: the scan and autofocus share nothing but being hardware jobs, one in the Scan tab and one in the Control tab; `scan.running` says which tile a scan is at but not its plan, so a page loaded again in the middle of one, hours long as it may be, couldn't draw it, and the server is to give the running scan's plan; a scan cancelled or failed has no result, so its job doesn't name the dataset of the tiles it kept, whose count the tile it was at gives; the jobs' store is another feature's, so the tab follows its own job by `jobs.active`, whose socket it shares; and the route `#/gallery/…` isn't there until P4.08a, so the Gallery's takes a dataset now. Split before its code, under the standing approval, along the two tabs: **P4.07b** a scan run, 1,260 (1,640); **P4.07b′** autofocus and its curve, 670 (870) |
| 2026-12-12 | **P4.07b′'s second estimate:** 1,150 (1,495 at ×1.3), against 670 at P4.07b's split, its tests at 1.6 times its code as P4.07b's came to (1.64). The survey found: `autofocus.last` is observed and holds the curve, found or not, so the panel follows it and the active jobs, whoever started the search, and polls nothing; the search's range and steps are in depths of field, which the objective and the sensor's pitch set and the server works out, so the panel says the range in µm once a search has told it; the job's two sweeps are one measure, so one axis from 0, or a flat curve would look like a peak; the curve's points are to be read without the drawing too, in a table; and the focus kept as a button waits, which P4.07b did for the Scan tab, to share. Under 2,000 at ×1.3, it isn't split. Code 450 (the curve's scales, ticks and marks 75; its drawing, legend and table 130; the panel, its job run, followed and cancelled 170; its settings kept 15; the focus kept, shared 20; strings 40) · tests 700 (the world by hand 85 and the Thing's recorded description 70; units 350; specs 125; pictures 40; the mutants' 30) |
| 2026-12-12 | **P4.07b″, a phase added, and its estimate:** P4.07b′'s manual run found that a halt stops the move in progress, and the hardware job running then moves the stage on; the Control tab says otherwise. P4.07b″, before P4.07c, has a halt cancel the hardware jobs, the one running and those waiting, whose moves would come next; ADR-0041 gains the decision. Code 90 (the jobs' cancel 25; the halt and its watch 45; the scan's look 10; the words 10) · tests 270 (the jobs' 45; the stage Thing's 130; the scan's 30; the spec 35; the mutants' 30), 360 in all (470 at ×1.3) |
| 2026-12-12 | **P4.07c's second estimate, and a split:** the whole came to 2,310 (3,010 at ×1.3), against 1,250 first: code 960, tests 1,350, its tests at 1.4 times its code. The survey read the schemas of all eleven workflows and two panels in the repository's extensions, from a server with them installed, and its refusals of fifteen wrong values. It found: schemars sorts an object's properties by name, but `required` keeps the order declared; a `$ref` has a description and a default beside it; a value may be left out without a default, or be null by `type` or by `anyOf`; an enum with descriptions is a `oneOf` of constants; and a refusal names its field in backticks, or in words, *its overlap is 0 to 0.5*. It is split: **P4.07c,** the form from a schema, in `ui/`, drawn on the developers' page: code 500, tests 690, 1,190 (1,550 at ×1.3). **P4.07c′,** the extensions' workflows and panels run from the Scan tab: code 460, tests 660, 1,120 (1,460 at ×1.3) |
| 2026-12-12 | **P4.07c′'s second estimate,** made again after P4.07c, whose size came to ×1.78 of its own: code 530 (what is offered, read from the catalogue and the panels 60; what is chosen, typed, refused and run 130; the form and its choice 90; the run, its buttons, its end and its result 170; the tab, which holds either the scan or one of these 45; strings 35), tests 770 (the Things' descriptions and a world by hand 130; units 340; the fixture with a panel, and its specs 210; pictures 40; the mutants' 50), glue 20 (the gate and the README, which build a second fixture), 1,320 (1,716 at ×1.3), against 1,120 at its split. Not split. The survey found: a workflow's datasets are in its job's result, beside the workflow's own; a panel's button that runs a node needs a dataset, and the Scan tab has none, so its ID is typed there; and no extension of the repository's has a panel for the Scan tab, so the specs give the fixture one. The gate's code changes, so this phase takes a G2 |
| 2026-12-12 | **P4.08a's second estimate, and a split:** the whole came to 3,250 (4,225 at ×1.3), against 1,400 first: code 1,480, tests 1,740, examples 30; the first left out the tests of a page as M4's phases have come to have them, at 1 to 1.5 times their code. The survey found: a project's name is also its folder's, and is in every dataset's path, so renaming it moves a folder that a job may be reading by its path, and a crash in the middle would lose its datasets from view; a dataset's name is in its index, its `metadata.json` and its OME-NGFF metadata; `datasets.list` leaves results out, which `pipeline.results` gives with their source, so the Gallery's cards are of datasets and a result is found on its source's page; and six of the examples read a dataset's frames from `get`. Split before its code, under the standing approval: **P4.08a** the server's part, 830 (1,080); **P4.08a′** the projects and their cards, 1,170 (1,520); **P4.08a″** a dataset's details, renaming and deleting, 1,250 (1,625). Its details are at `#/gallery/<dataset>`, where the scan's and the workflows' links already point, rather than under the project, whose name may change |
| 2026-12-12 | **P4.08a′'s second estimate:** 1,430 (1,860 at ×1.3), against 1,170 at its split: code 660 (what is read, sorted and searched, and the grid's moves 90; the store, its reads after each event 100; the projects' pane 100; the cards and their grid 210; the tab 60; a name asked for in a dialog 60; strings 40), tests 770 (a server by hand 100; units 400; specs and pictures 200; the mutants' 70). The survey found: `datasets.projects` isn't told by a socket, but a property followed is read again after each of its Thing's events already (P4.03b′), so the projects and their counts need nothing new, and only the chosen project's list does; the Scan tab's dialog for a new project is what the Gallery needs too, and renaming after it (P4.08a″), so it moves to `ui/` as a dialog that asks for a name; and a link to a dataset, the Scan tab's, names no project, so the Gallery asks `datasets.get` for it and chooses the dataset's own |
| 2026-12-12 | **P4.08a″'s second estimate:** 1,760, against 1,250 at its split, written with its code, units and specs drafted, 1,725 measured, while P4.08a's and P4.08a′'s gates ran: code 880 (the spec, the instrument and a result's provenance as facts 165; the frames by the page 165; the files and the artifacts 90; the details read and kept current, with the results 220; renaming 60; deleting 90; strings 70; the rest 20), tests 880 (units 440; the `datasets` Thing by hand 110; specs and pictures 300; 30 left for what the manual run asks). With ×1.3 on the 35 lines not yet written, 1,770: under 2,000, so it isn't split. The survey found: `datasets.list` leaves results out, so a dataset's are read from `pipeline.results`; the cards' reading, kept current by `datasets/changed`, is what the details need too, of three actions and for its own changes, its results' and its project's, so it moves to a `useReading` of its own; and the frames come 100 at a time from `datasets.frames` (P4.08a) |
| 2026-12-12 | **P4.08b's second estimate, and a split:** the whole came to 2,770, against 1,360 first. The survey found: deep zoom already makes the levels a pyramid lacks, so an image artifact is one of a single level, and needs nothing kept; but a frame needs its own place on the scratch disk, its own budget, and a turn, as a browser asks for a dozen of its tiles at once; a batch refuses a frame whose calibration has no dark for it, which most captures haven't, so a frame to look at is developed with as much of it as there is; and a label image averaged is another label's, so labels are halved and sent apart, in PNG with nothing where there is none. Split under the standing approval: **P4.08b** the server's part, 1,710 (code 910, tests 800), estimated with the code and its units drafted while P4.08a's gate ran; **P4.08b′** the viewer, 1,060 (1,380 at ×1.3): code 500, tests 550, glue 10. |
| 2026-12-12 | **P4.08b′'s second estimate, and a split:** the whole came to 2,045, against 1,060 at its split from P4.08b: 1,442 drafted and measured, code 1,080, tests 349, glue 13, while P4.08a″'s and P4.08b's gates and mutants ran, and about 600 to write, the units of the page and the wrapper above all, which the draft hadn't. The survey found: OpenSeadragon aborts only the tiles it hasn't started, so the tiles are fetched through the app's client, which stops a frame's as it is left; a frame's next is loaded beside it at no opacity and shown once whole, as OScope's ADR-0050 has it; the live view's scale bar and its arithmetic are wanted here too, and move to `ui/`; and what lies over a frame, its results' frames and its pictures, labels among them, stands apart from the frame itself. Split under the standing approval: **P4.08b′** the viewer, 1,490 (1,940 at ×1.3): code 915, tests 560, glue 15; **P4.08b″** what lies over a frame, and a picture by itself, 555 (720 at ×1.3): code 170, tests 385. |
| 2026-12-13 | **P4.08b″'s second estimate:** 645, against 555 at its split from P4.08b′: code 190 · tests 455 · examples 0 · docs-as-code 0 · glue 0. Its draft, brought from P4.08b′'s, is 413 measured: code 182, the page reading a frame's artifacts and results, the layers, their checkboxes and strengths, and a picture by itself 106, what can lie over a frame 65, *View it* and strings 11; tests 231, the specs with the fixture's labels 147, the layers' units 58, the artifacts by hand 24, and a way in 2. To write: the page's units for the layers and for a picture by itself 160, the pictures 40, the mutants' 24, and 8 of code. With ×1.3 on those 232, 715: under 2,000, so it isn't split. |
| 2026-12-13 | **P4.08c's second estimate, and a split:** the whole came to 2,325 (3,020 at ×1.3), against 1,305 first. The survey found: export is the server's already, OME-TIFF, TIFF, PNG and DZI as a job since P1.19c and P3.03b, so only its place on the page is to write; but the store's TIFF and PNG readers read only what Tetera writes, uncompressed, little-endian and unfiltered, so a file from another program needs Deflate, PNG's filters, either byte order and TIFF's predictor; JPEG is read only as colour; the extensions' upload is the one to copy, though it leaves its file when a client goes; nothing checks scratch's free space before writing; and nothing on the page uploads. Split under the standing approval: **P4.08c** uploads and import, the server's part, 1,420 (1,850 at ×1.3): code 590, tests 720, examples 90, docs-as-code 10, glue 10; **P4.08c′** import and export on the page, and Checkpoint F, 905 (1,180 at ×1.3): code 355, tests 550. |
| 2026-12-13 | **ADR numbers:** P4.08c's uploads and import take ADR-0043, where the plan had none for them; the workspace and reports move to 0044, and M5's three to 0045, 0046 and 0047. |
| 2026-12-13 | **P4.08c′'s second estimate:** 1,225, against 905 at its split from P4.08c: code 520 (an upload by `XMLHttpRequest` in `api/`, its progress, its cancelling and the server's refusal read, 75; the imports, each file's upload, then its job, followed as the active jobs change, cancelled and put away, 130; their list 80; files dropped on a project or chosen 45; export from a dataset's details, its format, its frame, a pyramid and its look for DZI, its job and its download, 140; strings 45; the rest 5) · tests 700 (the upload's units 110; the imports', the list's and the drop's 220; export's 130; the server by hand, its uploads, imports, exports and jobs, 50; the specs 140; the pictures 50) · examples 0 · docs-as-code 5 · glue 0. With ×1.3, 1,590: under 2,000, so it isn't split. The survey found: the upload's route isn't in the server's document, so it is wrapped by hand, as `media.ts`' routes are; its refusal is `{kind, error}`, which `errors.ts` reads too; a feature can't import another, so the Gallery follows its jobs through `jobs.active` as the workflows do; an export is listed among the dataset's files when its job ends. |
