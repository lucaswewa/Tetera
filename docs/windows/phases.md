# Windows as a second platform: phase specifications

| | |
|---|---|
| Status | **Written on 2026-12-17,** after the owner chose that day to add Windows as a second platform, on `main` ([ADR-0048](../adr/0048-windows-as-a-second-platform.md)). Approving this pull request approves the specs |
| Covers | **Twelve W-phases, W0 to W10:** Tetera built, tested and run natively on Windows 11 x86_64, beside Ubuntu 24.04 in WSL2, which stays as it is |
| Companion | [The implementation plan](../implementation-plan.md): its [§7](../implementation-plan.md#7-how-phases-work) has the delivery rules, its [§8](../implementation-plan.md#8-local-ci-gates) the gates and its [§5.3](../implementation-plan.md#53-unsafe-code) the crates allowed unsafe code |
| Inputs | `main` at `c236c01` (P5.03a‴); a survey of the code for what only Linux has, 2026-12-17; [`hardware.md`](../hardware.md); OScope's documents, read for their ideas under ADR-0002 (its ADR-0003, two platforms; ADR-0011, `nvcc` and MSVC; ADR-0020, named shared memory; ADR-0032, power; ADR-0038, replays on both platforms); this PC's Windows tools on 2026-12-17: Rust, CUDA 13.5, uv, Node and Git, and no MSVC on the path |

## Why, and what stays

- **WSL stays.** Nothing it runs today is removed. Every W-phase keeps Linux's behaviour, and its tests, as they are.
- **Windows is added because of what M5 found WSL costs:** the clock, USB/IP, a camera readout slowed for reasons not yet known, and start-up and power through Windows' help ([ADR-0048](../adr/0048-windows-as-a-second-platform.md#context)).
- **Where the instrument runs is chosen once W0 has measured the camera natively** (Q107). Both platforms stay supported either way.

## How to read a spec

As [M5's](../m5/phases.md#how-to-read-a-spec):

- **Each phase has** a header table (crates, what it depends on, ADRs, gates and its **first estimate**), then its goal, its scope and what is out of it, how to try it, when it is done, its tests and what is broken on purpose, and the questions it assumes an answer to.
- **Names:** a phase is `W3a`. Its branch is `win/w3a-<short-name>`, and its pull request is titled `W3a: <title>`.
- **Estimates** are in five parts, in hand-written lines. Each is also given at ×1.3, and none at ×1.3 is over 2,000. Before a phase's code, its second estimate goes into the plan's change log, in a commit of its own. Over 2,000 at ×1.3, the agent splits the phase along its seams.

## What every phase does

- **As M5's phases do:**
  - tests, and examples with a README and a `--smoke` mode;
  - notes from [the template](../m1/notes/template.md), in [`notes/`](notes/README.md);
  - a manual-test entry in [`manual-tests.md`](manual-tests.md);
  - new or amended ADRs, *Accepted*;
  - the phase's status in the notes' index.
- **On both platforms, from W2:**
  - G1 runs in WSL and on Windows, and the pull request carries both summaries (Q109);
  - G1c and G1p run on each platform where their switch is set.
- **Before W2,** the Windows side is checked by hand, and the notes say what was run.
- **The notes say which platform each manual check ran on.** A behaviour that differs between the platforms is named, with why.
- **Linux's behaviour is unchanged** unless the spec says otherwise. Code for one platform sits behind a `cfg`, as ADR-0048 part 3 has it.

## Where the code stands (2026-12-17)

No code is behind a `cfg` for any platform. Every Unix call is made without one, so the workspace doesn't compile on Windows.

| Crate | Production | Tests and examples | What stops it on Windows | Phase |
|---|---|---|---|---|
| `tetera-shm` | 8 | ~10 | rustix's `shm`, `mm` and `fallocate`; `/dev/shm`, `/proc` | W1, W3a |
| `tetera-ext` | ~14 | ~75 | a Unix socket pair given to the worker as fd 3 (`pre_exec`, `dup2`); `.so` and ELF; `venv/bin/python` | W1, W3b, W4 |
| `python/tetera-ext` | 6 | ~15 | `/dev/shm`, fd 3, `select.poll` | W3a, W3b |
| `tetera-api` | ~12 | ~50 | Unix's `FileExt`; `/proc`, `df` and `wsl.exe`; WSL's power commands | W1, W6, W7 |
| `tetera-log` | 3–4 | 2 | journald's `UnixDatagram` | W1 |
| `tetera-compute` | 7 | 4 | CUDA's library names (`libcuda.so.1`, `libnvrtc.so.13`); `/usr/local/cuda` | W5 |
| `tetera-tucsen` | ~15 | ~6 | `libloading::os::unix`; the Linux kit's mangled names; `/etc/tucam`, `/sys/bus/usb` | W0, W8 |
| `tetera-kit` | 5 | 9 | `\\?\` paths pasted into TOML; `.so` | W4 |
| `tetera-server` | 0 | ~15 | `kill -TERM`; `/var/lib/tetera` | W6 |
| `tetera-store` | 0 | 1 | names Windows can't hold; renaming a folder with open files | W7 |
| `xtask` | ~45 | ~15 | `taskset`, `mold`, `/proc`, `df`, `date`, `sh`, `kill`, `exec`; `npm` is `npm.cmd`; a running `xtask.exe` can't be overwritten | W2, W10 |
| `extensions/` | 3 `build.rs`, 13 manifests | | `/usr/local/cuda/bin/nvcc`; `lib/lib*.so` | W4, W5 |
| `web/` | | ~12 | `URL.pathname` as a path; `path.sep` against Vite's ids; `#!/bin/sh` stand-ins; SIGTERM | W1, W9 |

**Already portable in code:** `tetera-core`, `tetera-hal`, `tetera-sim`, `tetera-pipeline`, `tetera-jobs`, `tetera-report`, `tetera-acquire`, `tetera-ext-sdk`, `tetera-imaging` (with CMake, NASM and MSVC for libjpeg-turbo), and the extensions' sources. teta-wot v0.2.0 handles Windows' console signals, and has a `windows-service` feature. `cudarc`, `rusqlite`, `zarrs`, `zip` and `tokio` all build for Windows.

## The owner's hands

What only the owner can do, by phase. The agent asks when it is needed, and says exactly what to run.

| Phase | What |
|---|---|
| W0 | Visual Studio's Build Tools (the C++ workload), CMake and NASM, on Windows. **The camera lent to Windows** while the spike runs: the task `Tetera attach camera` stopped, usbipd's loop in WSL ended with `sudo`, and the camera detached (ADR-0045) |
| W1 | Optionally, a Dev Drive for the Windows working copy, or a Defender exclusion for its folder (Q110) |
| W6 | The service installed and started, as administrator |
| W7 | Long paths turned on in Windows' settings, as administrator, if the doctor says they are off (Q118) |
| W8 | The camera lent to Windows for the driver's manual test, and given back to WSL afterwards |
| W10 | **Checkpoint W,** whenever the owner likes |

## The order, with Milestone 5

Assumed (Q108):

1. P5.03a‴ merges first.
2. Then **W0**, whose numbers are what the owner needs to answer Q107.
3. Then **W1 and W2,** so that every later phase, M5's included, is gated on both platforms.
4. Then the next step follows the owner's answer to Q107:
   - **The instrument stays in WSL:** M5's camera half resumes as specified (P5.03b to P5.06b), and W3a to W10 follow it.
   - **The instrument moves to Windows:** W3a to W8 come before P5.03b. The driver's frames, the real camera in the server, and the performance phases are then built and measured on the platform the instrument runs on.

## Summary

| ID | Phase | Depends on | First estimate | ×1.3 | Gates |
|---|---|---|---|---|---|
| [W0](#w0-the-spike-on-windows) | The spike on Windows | P5.03a‴ | 580 | 754 | G1 |
| [W1](#w1-the-workspace-builds-on-windows) | The workspace builds on Windows | W0 | 1,080 | 1,404 | G1, **G2** |
| [W2](#w2-the-gates-on-windows) | The gates on Windows | W1 | 1,300 | 1,690 | G1 ×2, **G2** |
| [W3a](#w3a-shared-memory-on-windows) | Shared memory on Windows | W2 | 740 | 962 | G1 ×2, G1p ×2 |
| [W3b](#w3b-python-workers-on-windows) | Python workers on Windows | W3a | 1,340 | 1,742 | G1 ×2, G1p ×2 |
| [W4](#w4-rust-extensions-as-dlls) | Rust extensions as DLLs | W3b | 1,500 | 1,950 | G1 ×2 |
| [W5](#w5-cuda-on-windows) | CUDA on Windows | W4 | 500 | 650 | G1 ×2, G1c ×2 |
| [W6](#w6-the-service-on-windows) | The service on Windows | W5 | 1,420 | 1,846 | G1 ×2, **G2** |
| [W7](#w7-files-on-ntfs) | Files on NTFS | W6 | 1,040 | 1,352 | G1 ×2 |
| [W8](#w8-the-tucsen-driver-on-windows) | The Tucsen driver on Windows | W7 | 1,100 | 1,430 | G1 ×2 |
| [W9](#w9-the-app-and-its-tests-on-windows) | The app and its tests on Windows | W8 | 800 | 1,040 | G1 ×2 |
| [W10](#w10-checkpoint-w) | **Checkpoint W** | W9 | 760 | 988 | **G2 ×2**, perf, soak |
| | **In all** | | **12,160** | **15,808** | |

"×2" means once in WSL and once on Windows.

---

## W0: The spike on Windows

| | |
|---|---|
| Crates | `tetera-tucsen` (the kit loaded on Windows; the probe); `docs/hardware.md` |
| Depends on | P5.03a‴; **the owner's:** MSVC's Build Tools, CMake and NASM on Windows, and the camera lent to Windows |
| ADRs | — (W8 amends ADR-0046 from what this finds) |
| Gates | G1 in WSL; on Windows, the probe's crate checked by hand, as the notes record |
| First estimate | code 280 (the kit on Windows: the DLL found and loaded, and its calls' names 160; the SDK's version from the DLL's version resource 60; the probe's paths on Windows 60) · tests 150 · examples 40 · docs-as-code 30 · glue 80 = **580** (754 at ×1.3) |

**Goal.** Two questions:

- What does it take to build Tetera on Windows, as measured rather than surveyed?
- Does the MIChrome 20 run better natively, on Tucsen's Windows SDK, than in WSL? The answer is what Q107 needs.

**Scope.**

- **The build, surveyed:**
  - `cargo check --workspace --all-targets` on `x86_64-pc-windows-msvc`, its errors listed by crate against the survey above;
  - libjpeg-turbo built with MSVC, CMake and NASM;
  - cold and warm builds of `tetera-imaging` and `tetera-sim` on Windows, against the same in WSL, on NTFS, and on a Dev Drive if the owner has one.
- **Tucsen's Windows SDK, found and read:**
  - where it is installed, and what it needs beside it;
  - its DLL's exports (`dumpbin /exports`): plain C names or C++'s;
  - whether it has a configuration like Linux's `tuusb.conf`;
  - where `TUCAM_Api_Init` keeps the camera's profile;
  - its version, read from the DLL's version resource.
- **`tetera-tucsen` on Windows:**
  - the kit's load goes behind a `cfg`: on Windows, the SDK's DLL from the folder `TETERA_TUCSEN_SDK` names, with the names its exports have;
  - every unsafe block keeps its `SAFETY:` comment;
  - the rest of the crate compiles on Windows; its tests stay Linux's until W8.
- **The probe on Windows:** [P5.01b's table](../hardware.md#measured-in-wsl) measured again, natively:
  - each mode at 8 and 16 bits, raw, for 30 s, and mode 0 raw at 16 bits for 10 minutes;
  - the link rate the SDK reports, and the readout it chooses;
  - in the same USB socket as WSL's last measurements, timed on Windows' clock.
- **The scratch disk on NTFS:** 16 GiB written in 64 MiB blocks, as P5.01b did in WSL.
- **`docs/hardware.md`:** a section *Measured on Windows* beside WSL's, with the figures that bear on Q107: the rates, the link, the clock and the disk.

**Out of scope.** The driver on Windows beyond the probe's calls (W8). The gates on Windows (W2). Anything else made to build.

**Try it.** On Windows, in `C:\repos\Tetera`: `cargo run --release -p tetera-tucsen --example probe -- --smoke`.

**Done when.**

- The build's errors and times are in the notes.
- The table measured natively is in `docs/hardware.md`, beside WSL's, with the link rate and the clock.
- The owner has W0's numbers for Q107.
- **If the Windows SDK can't be loaded** without a file the repository may not hold (ADR-0002), the agent stops and asks the owner.

**Tests.**

- The kit's library and its calls' names, by platform.
- The SDK's version read from a version resource.
- With `TETERA_TUCSEN=1` on Windows, the probe for 2 s in mode 2.
- **Broken on purpose:** a call's name on Windows, which must be refused by name when it is wrong.

**Open questions.** Q107.

---

## W1: The workspace builds on Windows

| | |
|---|---|
| Crates | `tetera-shm`, `tetera-ext`, `tetera-log`, `tetera-api`, `xtask` (the table of packages not yet on Windows); `web/` (two paths); the workspace's manifest |
| Depends on | W0 |
| ADRs | 0007, amended: journald on Linux alone |
| Gates | G1 in WSL; **G2** (`windows-sys` and `sysinfo` as direct dependencies, so the lock file changes); on Windows, a build and the portable packages' tests, run by hand |
| First estimate | code 520 (shared memory, the worker's channel and the Tucsen kit refusing on Windows until their phases, naming the platform and the phase, 120; journald on Linux alone, files and standard error on Windows 60; frames read at an offset on both platforms 40; the host's facts on Windows, its version, memory and disk, 140; the app's two paths in Vite 40; the table of packages not yet on Windows 120) · tests 380 · examples 0 · docs-as-code 60 · glue 120 = **1,080** (1,404 at ×1.3) |

**Goal.** Every crate builds on Windows, the portable ones pass their tests there, and the server runs on Windows with the virtual instrument on the CPU.

**Scope.**

- **What isn't there yet refuses, and says so:**
  - shared memory (W3a), the Python worker's channel (W3b) and the Tucsen kit beyond W0's probe (W8) each compile on Windows;
  - each refuses with an error that names the platform and the phase that brings it;
  - a Python extension fails in the load plan with that error, and the server goes on.
- **Logs:** journald is behind `cfg(unix)`. On Windows, the log goes to its files and to standard error, as on Linux without systemd. `journald = "on"` is refused on Windows, saying why (ADR-0007, amended).
- **Frames read at an offset** (`zoom/frames.rs`): Unix's `read_exact_at`, and on Windows `seek_read` in a loop.
- **The host's facts on Windows,** for the status and About:
  - Windows' version, the memory and the disk, through `sysinfo` (Q111);
  - "in WSL" is reported only on Linux;
  - Linux keeps its `/proc` reads.
- **The app builds on Windows:**
  - Vite's source alias through `fileURLToPath`;
  - the packages' record in `dist/.packages.json` matched with `/`, as Vite's ids have it.
- **The table of packages not yet on Windows,** in `xtask`: each package with its W-phase. W2's gate reads it.
- **Dependencies:** `windows-sys`, as a direct dependency of the crates allowed unsafe code (it is already in the lock), and `sysinfo` for Windows only. Each licence and age is checked; both come to the owner first (Q111).

**Out of scope.** The gates on Windows (W2). Anything the table names.

**Try it.** On Windows: `cargo run -p tetera-server -- --data-root .tetera`, then `http://localhost:8310/` with the app built by `npm run build` in `web/`. On Windows the server reports that Python extensions wait for W3b.

**Done when.**

- On Windows, `cargo build --workspace` and `cargo clippy --workspace -- -D warnings` pass.
- On Windows, every package outside the table passes its tests.
- The server starts on Windows, serves the app, and runs the preview, a capture and a scan on the virtual instrument, on the CPU.
- In WSL, G1 and G2 pass, with Linux's behaviour unchanged.

**Tests.**

- Each refusal's words.
- journald's setting on Windows.
- Frames read at an offset, on both platforms.
- The host's facts on Windows.
- The table's packages and phases, read by `xtask`.
- **Broken on purpose:** the offset read, by one byte.

**Open questions.** Q111.

---

## W2: The gates on Windows

| | |
|---|---|
| Crates | `xtask` |
| Depends on | W1 |
| ADRs | 0005, amended: the gates on two platforms |
| Gates | G1 in WSL and on Windows; **G2** (the gates' own code) |
| First estimate | code 640 (the doctor on Windows 220; the stress step pinned to two CPUs on Windows 80; programs by their Windows names, `npm.cmd` and `vite.cmd`, and times without `date` 60; `xtask` running beside its own build 80; the mutants' wrapper with `.exe` and without `exec` 60; `perf`'s facts about the machine 80; the summary's platform, and the table's packages skipped and named 60) · tests 560 · examples 0 · docs-as-code 40 · glue 60 = **1,300** (1,690 at ×1.3) |

**Goal.** `cargo xtask doctor` and `cargo xtask gate` run on Windows, so every later pull request is gated on both platforms.

**Scope.**

- **The doctor on Windows:**
  - MSVC's `cl.exe`, found as Visual Studio installs it, with CMake, NASM, `nvcc`, uv, Node and Git;
  - `core.autocrlf` reported, not refused, as `.gitattributes` keeps LF;
  - Playwright's browsers in `%LOCALAPPDATA%\ms-playwright`;
  - the memory and the disk (40 GB free for G2);
  - no `mold`, `clang` or `taskset` asked for on Windows.
- **The stress step on Windows:** each run of a test binary pinned to two CPUs through its process's affinity, as OScope's replays did with PowerShell.
- **Programs by their Windows names:** `npm.cmd`, `npx.cmd` and Vite's `.cmd`, and the server's `.exe`. Times from Rust, not `date`.
- **`xtask` beside its own build:** a running `xtask.exe` can't be overwritten on Windows. So the gate runs from a copy of itself, or builds into a target folder of its own; the survey picks which.
- **The mutants' wrapper** is found by its name with `.exe`, and runs its build and then the test without `exec`, waiting and passing on the exit code.
- **`perf`'s facts about the machine** (CPU, memory, OS) on Windows.
- **The summary** says which platform it ran on: `target/gates/<time>-<level>/summary.md`, with the platform in its header. The packages in W1's table are skipped and listed, each with its phase.
- **ADR-0005, amended:** the gates on two platforms, as ADR-0048 part 5 has them.

**Out of scope.** The soak on Windows (W10). The app's end-to-end specs on Windows (W9).

**Try it.** On Windows: `cargo xtask doctor`, then `cargo xtask gate quick` and `cargo xtask gate phase`.

**Done when.**

- On Windows, the doctor runs, and G0, G1 and G2 pass for every package outside the table, stress included.
- This phase's own pull request carries both platforms' G1 summaries.
- [`CLAUDE.md`](../../CLAUDE.md)'s gates section says where each gate runs.

**Tests.**

- The doctor's lines on Windows, from made-up tools.
- The pinning's command.
- The programs' names.
- The table's packages skipped and named.
- The wrapper found with `.exe`, and its exit code passed on.
- **Broken on purpose:** the table, by a package left in it that W1 made portable: the gate must name it.

**Open questions.** Q109, Q110.

---

## W3a: Shared memory on Windows

| | |
|---|---|
| Crates | `tetera-shm`; `python/tetera-ext` (`shm.py`) |
| Depends on | W2 |
| ADRs | 0028, amended: shared memory on Windows |
| Gates | G1 and G1p, in WSL and on Windows |
| First estimate | code 300 (named mappings, `Local\tetera-<pid>-<n>`: made with their memory committed, mapped, opened by name and mapped read-only 200; Python's side by the mapping's name 60; nothing left to clear after a crash 40) · tests 360 · examples 20 · docs-as-code 20 · glue 40 = **740** (962 at ×1.3) |

**Goal.** Frames cross to Python on Windows as on Linux: one copy in, one out, and an input that can't be written.

**Scope.**

- **The host's segments** are named mappings backed by the page file:
  - their memory is committed when they are made, so a machine without enough refuses then, as `fallocate` does on Linux;
  - only the server's own user, and the system's administrators, can open them, which is the default for the session's `Local\` names;
  - a segment goes when the last process that maps it lets go.
- **Python maps by name** (`mmap` with `tagname`):
  - an input read-only, an output to write;
  - its size is taken from the message, as Windows has no `fstat` for a mapping;
  - a mapping smaller than its array is refused.
- **Nothing to clear at start:** a dead process's segments are gone with it, so `clear_dead` does nothing on Windows.
- **ADR-0028, amended.**

**Out of scope.** The worker's channel and its supervision (W3b).

**Try it.** On Windows: `cargo run -p tetera-shm --example segment -- --smoke`, whose segment is then read by `segment.py`, as in WSL.

**Done when.** `tetera-shm` and Python's shared-memory tests pass on both platforms, and `tetera-shm` is out of the table.

**Tests.**

- A segment made, mapped by name, and read in Python.
- An input written from Python refused.
- A segment too small for its array refused.
- A second segment with a name already in use refused.
- The memory gone when the last mapping goes.
- **Broken on purpose:** the read-only mapping.

**Open questions.** —

---

## W3b: Python workers on Windows

| | |
|---|---|
| Crates | `tetera-ext` (the worker's channel, its environment and its supervision); `python/tetera-ext` (`protocol.py`, `worker.py`) |
| Depends on | W3a |
| ADRs | 0028, amended: the worker's channel on Windows |
| Gates | G1 and G1p, in WSL and on Windows |
| First estimate | code 520 (the channel on loopback with its token 160; workers in a job object that ends with the server 80; the environment's paths, `Scripts\python.exe` and `uv.exe` 60; Python's protocol, and the worker's watch of the socket without `select.poll` 120; supervision's kills and waits on Windows 100) · tests 700 · examples 40 · docs-as-code 20 · glue 60 = **1,340** (1,742 at ×1.3) |

**Goal.** Python extensions install, describe and run on Windows, and are supervised as on Linux.

**Scope.**

- **The channel** (Q112):
  - on Windows, a TCP socket on `127.0.0.1`, on a port the system picks;
  - the worker is given the port and a token of 128 random bits, and must send the token first, or it is dropped;
  - the messages are as they are on Linux;
  - Linux keeps its socket pair.
- **A worker ends with its server:**
  - every worker is in a job object that kills its processes when the server's handle closes, so even a server that is killed takes them with it;
  - the worker also exits when its socket closes, waiting in a thread, as `select.poll` doesn't exist on Windows.
- **Environments:** the venv's interpreter is `Scripts\python.exe`; uv is `uv.exe`, on the path or in `%USERPROFILE%\.local\bin`; a folder of wheels works as on Linux.
- **Supervision:** the limits, the kills and the restarts behave as on Linux, and so does the status's *Degraded*.
- **ADR-0028, amended.**

**Out of scope.** Rust extensions (W4).

**Try it.** On Windows: the sample `ext-py-threshold`, packed with `cargo xtask ext pack` and installed with `cargo xtask ext install`, then its node in a recipe on the virtual camera.

**Done when.**

- `tetera-ext`'s worker, environment and supervision tests, and Python's protocol and node tests, pass on both platforms.
- G1p passes on Windows.
- A worker killed by hand is replaced at the next call.
- A server killed by hand leaves no worker running.

**Tests.**

- The token: a worker without it, or with the wrong one, is refused.
- The job object: a killed server's workers are gone.
- A worker that hangs is killed at its limit.
- A worker that crashes is replaced.
- The environment's paths.
- **Broken on purpose:** the token's check, and the job object's kill on close.

**Open questions.** Q112.

---

## W4: Rust extensions as DLLs

| | |
|---|---|
| Crates | `tetera-ext` (the manifest, the package, the loader, installed versions), `tetera-kit`, `tetera-workflows` and `tetera-api` (their tests and examples); `extensions/` (13 manifests) |
| Depends on | W3b |
| ADRs | 0025 and 0026, amended: a library for each platform |
| Gates | G1, in WSL and on Windows |
| First estimate | code 560 (a manifest's library for each platform 120; a DLL checked as a PE file, x86-64, 100; names Windows can't hold refused in packages 40; an installed version's folder removed at the next start, while its DLL isn't loaded 100; the kit's paths and templates 100; the libraries' names wherever they are made 100) · tests 700 · examples 120 · docs-as-code 40 · glue 80 = **1,500** (1,950 at ×1.3) |

**Goal.** Rust extensions are built, packed, installed and loaded on Windows. A package says which platforms it holds a library for.

**Scope.**

- **The manifest** names a library for each platform it carries, for example `windows-x86_64 = "lib/ext_x.dll"` (Q113).
  - `cargo xtask ext pack` packs the library built on the platform it runs on.
  - An install refuses a package without this platform's library, naming the platform.
  - A manifest from before this phase reads as Linux's.
- **Checks:** a DLL is checked as a PE file, x86-64 and a DLL, as a `.so` is checked as ELF. Entry names with `:`, device names or a trailing dot are refused on both platforms.
- **Installed versions:** a DLL that is loaded can't be removed on Windows. So removing or upgrading an extension takes effect at the next start, as Q55 has it already, and the old version's folder is removed then, before anything is loaded.
- **The kit:**
  - paths compared without Windows' `\\?\` prefix;
  - paths written into templates as TOML's literal strings;
  - libraries found by the platform's suffix.
- **The first-party extensions' manifests,** and the tests' and examples' libraries, named through the platform's prefix and suffix.
- **ADR-0025 and ADR-0026, amended.**

**Out of scope.** CUDA in extensions on Windows (W5).

**Try it.** On Windows: `cargo xtask ext new`, `pack` and `install` for a Rust extension, then its node in a recipe.

**Done when.**

- On both platforms, `tetera-ext`, `tetera-kit` and `tetera-workflows` pass their tests, and `tetera-api`'s extension tests and examples pass.
- A package built in WSL is refused on Windows, naming the platform, and so is one built on Windows refused in WSL.

**Tests.**

- Each platform's library chosen.
- A missing one refused.
- A PE file that isn't a DLL, or isn't x86-64, refused.
- An upgrade while loaded takes effect at the next start.
- The kit's templates parse with Windows paths in them.
- **Broken on purpose:** the PE check's machine type.

**Open questions.** Q113.

---

## W5: CUDA on Windows

| | |
|---|---|
| Crates | `tetera-compute`; `extensions/rust/ext-colour`, `ext-depth` and `extensions/samples/rust/ext-invert` (their `build.rs`) |
| Depends on | W4 |
| ADRs | 0010, amended: building and loading kernels on Windows |
| Gates | G1 and G1c, in WSL and on Windows |
| First estimate | code 260 (CUDA's libraries by platform 60; the toolkit's DLL folder added to the search path 60; `build.rs` finding `nvcc` and MSVC's `cl.exe` 120; the doctor's CUDA lines 20) · tests 160 · examples 0 · docs-as-code 20 · glue 60 = **500** (650 at ×1.3) |

**Goal.** Every kernel builds and runs on Windows, and matches its CPU twin.

**Scope.**

- **Libraries by platform,** as CUDA 13.5 names them on this PC: `nvcuda.dll`, `nvrtc64_130_0.dll`, `cufft64_12.dll` and `nvjpeg64_13.dll`.
- **The search path:** the toolkit's DLLs, in `%CUDA_PATH%\bin\x64`, aren't on Windows' search path. Their folder is added before the first load, through `cudarc`'s own loading or a call in `tetera-compute`.
- **`build.rs`:**
  - `nvcc` is found where `NVCC` names it, or on the path, or in `%CUDA_PATH%\bin`;
  - MSVC's `cl.exe` is found as the `cc` crate finds it, already in the lock, and given to `nvcc` (OScope's ADR-0011, read for the idea);
  - the same in the three extensions' `build.rs`.
- **The toolkit:** whatever CUDA 13 toolkit Windows has, 13.5 here, and recorded by the doctor (Q114). ADR-0010's cubins run on any CUDA 13 driver.
- **ADR-0010, amended.**

**Out of scope.** Tuning on Windows (M5's P5.06b, if Q107 moves the instrument).

**Try it.** On Windows, with `TETERA_CUDA=1`: `cargo test -p tetera-compute`, then the server with the GPU.

**Done when.** G1c passes on Windows: every twin, and the CUDA examples of the reached packages. The server's status names the GPU on Windows.

**Tests.**

- The libraries' names by platform.
- The search path.
- `build.rs` without `cl.exe` warns and falls back to NVRTC, as without `nvcc`.
- **Broken on purpose:** the DLL folder left off the search path, which must fall back to the CPU and say why.

**Open questions.** Q114.

---

## W6: The service on Windows

| | |
|---|---|
| Crates | `tetera-server`, `tetera-api` (power), `tetera-log` (where logs go); `configs/`; `packaging/windows/` |
| Depends on | W5 |
| ADRs | 0018 and 0024, amended: the service and its power on Windows; 0007, amended: where logs go |
| Gates | G1 in WSL and on Windows; **G2** (teta-wot's `windows-service` feature changes the lock file) |
| First estimate | code 520 (the service: run, install, uninstall, and stop by the service manager 160; the configuration and data by platform, `%ProgramData%\Tetera` 60; power by platform: the service restarted through the service manager, reboot and shut down by `shutdown.exe`, *restart WSL* not offered 200; the configuration's defaults by platform 40; the logs' folder on Windows 60) · tests 620 · examples 40 · docs-as-code 40 · glue 200 = **1,420** (1,846 at ×1.3) |

**Goal.** Tetera runs as a Windows service: it starts with Windows without a login, comes back after a crash, stops cleanly, and offers the power actions that make sense on Windows.

**Scope.**

- **The service,** through teta-wot's `windows-service` feature:
  - `tetera-server service install`, `uninstall` and `run`;
  - its start is automatic, so it is up at boot without a login (Q12, on Windows);
  - restarted by the service manager 2 s after a failure, not after a clean stop;
  - a stop from the service manager takes the same path as Ctrl-C: unfinished invocations are cancelled, and the Things stopped, within 5 s;
  - it runs as `LocalSystem`, as teta-wot's `install` makes it (Q116).
- **Its places:** the configuration in `%ProgramData%\Tetera\tetera.toml`, the data root in `%ProgramData%\Tetera`, and its logs in the data root's `logs`. Development keeps `.\.tetera\`.
- **Power on Windows** (ADR-0024, amended):
  - **restart the service:** the service asks the service manager to restart it, through a process that outlives its stop;
  - **reboot and shut down:** `shutdown.exe /r` or `/s` with the delay, from `System32`;
  - **restart WSL** isn't offered on Windows. The server's list of actions says which actions there are, and the app already shows only those;
  - the two steps, the dry run and the runner that refuses are as on Linux.
- **The tests' clean stop:** Ctrl-Break to the server, started in a process group of its own; teta-wot takes it as its shutdown signal.
- **`packaging/windows/`:** a script that installs, starts and removes the service, run by the owner, and a README beside the WSL scripts.

**Out of scope.** An installer (P5.07's). The Event Log (Q115). Files whose names Windows can't hold (W7).

**Try it.** In an administrator PowerShell: `packaging\windows\register-service.ps1`. Restart Windows, log in, and find the service's start in its log, before the login's time. Open `http://localhost:8310/`, then try the Power tab's dry runs.

**Done when.**

- The service starts at boot without a login.
- Killed, it comes back within 5 s.
- Stopped, it stops cleanly and stays stopped.
- The power actions run on Windows, each dry run listing its commands.
- `tetera-server`'s and `tetera-api`'s power tests pass on both platforms.

**Tests.**

- The service's places by platform.
- The configuration's power defaults by platform.
- Each action's commands on Windows.
- A clean stop by Ctrl-Break.
- **Broken on purpose:** the restart's process, which must be shown not to outlive the service's stop when it isn't detached.

**Open questions.** Q115, Q116.

---

## W7: Files on NTFS

| | |
|---|---|
| Crates | `tetera-store`, `tetera-api` (the zoom cache, uploads), `tetera-log` (rotation), `tetera-acquire` (the scratch disk's measure) |
| Depends on | W6 |
| ADRs | 0021, amended: names both platforms can hold |
| Gates | G1, in WSL and on Windows |
| First estimate | code 420 (names Windows can't hold, refused on both platforms 80; renaming and removing folders with files open 160; long paths 80; the log's rotation with its file open 40; the scratch disk's measure 60) · tests 500 · examples 40 · docs-as-code 40 · glue 40 = **1,040** (1,352 at ×1.3) |

**Goal.** Projects, datasets, caches and logs behave on NTFS as on ext4, and a project made on either platform opens on the other.

**Scope.**

- **Names** (Q117). Refused on both platforms:
  - Windows' device names (`CON`, `NUL`, `COM1` …);
  - a trailing dot or space;
  - the characters Windows forbids;
  - a name equal to another's but for case.
  - Uploads already refuse device names; projects and datasets do too now.
- **Renames and removals with files open:**
  - renaming a project, or removing a dataset or a cache folder, while a reader holds a file in it fails on Windows;
  - each waits for its readers, or is refused with why, as the survey finds each case;
  - the log's rotation, which renames its open file, is checked under load.
- **Long paths** (Q118): a dataset's deepest chunk path is measured against 260 characters; the server declares itself long-path aware; the doctor checks Windows' setting.
- **The scratch and data disks on Windows:** the scratch rate, and a scan's dataset written, on NTFS, on a Dev Drive if there is one, and in WSL, recorded in [`docs/performance`](../performance/README.md).
- **ADR-0021, amended.**

**Out of scope.** Moving data between platforms.

**Try it.** On Windows: a project renamed while its deep zoom is open in the app; a scan written, then its folder's longest path printed.

**Done when.**

- `tetera-store`'s tests and `tetera-api`'s zoom and upload tests pass on both platforms.
- The cache's undeletable folder, made with `chmod` on Linux, has a Windows equivalent: a file held open.

**Tests.**

- Each name refused, on both platforms.
- A rename with a reader waits or is refused.
- A cache folder with an open file is removed once the file is closed.
- The rotation with the file open.
- **Broken on purpose:** the case check.

**Open questions.** Q117, Q118.

---

## W8: The Tucsen driver on Windows

| | |
|---|---|
| Crates | `tetera-tucsen`, `xtask` (the doctor's camera lines on Windows) |
| Depends on | W7, and M5's camera phases as merged by then; **the owner's:** the camera lent to Windows |
| ADRs | 0046, amended: the driver on Windows' SDK; 0045, amended: the camera on Windows, lent and not attached |
| Gates | G1, in WSL and on Windows |
| First estimate | code 480 (the kit on Windows: `TUCam_Api_Init`'s folder and its paths 100; the camera found by its USB ids through Windows' device list 140; the doctor's lines 140; the SDK's place on Windows 60; its version 40) · tests 400 · examples 60 · docs-as-code 40 · glue 120 = **1,100** (1,430 at ×1.3) |

**Goal.** The driver runs on Tucsen's Windows SDK as it does on Linux's, and its recorded sessions replay on both platforms.

**Scope.**

- **The kit on Windows:**
  - W0's loading;
  - `TUCAM_Api_Init`'s folder passed as Windows wants it;
  - no `tuusb.conf`, so its check is Linux's alone;
  - the SDK's version from the DLL.
- **The SDK's defaults on Windows** (flips on, among others): `settings::AT_OPEN` sets every one, so nothing changes, and the sessions show it.
- **Sessions recorded on Windows' SDK** are kept beside Linux's, and every session replays on both platforms, as a replay needs no SDK.
- **The camera found on Windows** by its USB ids, through Windows' device list, with its speed. **The doctor's lines:**
  - the camera present at USB 3's speed;
  - the camera not attached to WSL;
  - the SDK found, and its version.
- **Rates on Windows' clock:** the driver's rate test runs natively, and the notes compare it with WSL's.
- **ADR-0045 and ADR-0046, amended.** The manual test is run by the agent on the instrument, as M5's driver phases are.

**Out of scope.** Choosing the instrument's platform (Q107, the owner's).

**Try it.** On Windows, with the camera lent: `cargo xtask doctor`, then the server with `[camera] driver = "tucsen"`, and the live view in the app.

**Done when.**

- On Windows, the camera opens, is configured, and streams in every mode at both depths at the rows' rate.
- Windows' sessions replay on both platforms.
- The doctor says what is missing, in order.

**Tests.**

- The SDK's place and version on Windows.
- The camera found from a made-up device list: present, absent, slow.
- Windows' sessions replayed.
- **Broken on purpose:** the USB ids the doctor looks for.

**Open questions.** Q107.

---

## W9: The app and its tests on Windows

| | |
|---|---|
| Crates | `web/` (the end-to-end fixtures, `scripts/`); `xtask` (`app`, `web`, `e2e`) |
| Depends on | W8 |
| ADRs | 0036, amended: end-to-end tests on Windows |
| Gates | G1, in WSL and on Windows |
| First estimate | code 300 (the end-to-end server's fixture on Windows: its `.exe` and its clean stop 140; the power stand-ins as Windows programs 80; libraries' names 40; the scripts' server 40) · tests 400 · examples 0 · docs-as-code 20 · glue 80 = **800** (1,040 at ×1.3) |

**Goal.** The app's end-to-end specs run on Windows, against a server built there.

**Scope.**

- **The specs' server** on Windows: its `.exe`, and a clean stop that means the same as SIGTERM on Linux (W6's Ctrl-Break).
- **The stand-ins for `systemctl`, `schtasks.exe` and `shutdown.exe`:** written as Windows programs or `.cmd` files, as `#!/bin/sh` scripts can't run there.
- **Extensions' libraries** named by platform in `e2e/extension.ts`.
- **`npm run e2e`, `cargo xtask app` and `cargo xtask web`'s suites on Windows,** Chromium and Firefox included.
- **Screenshot baselines** stay Linux's (Q119). On Windows the visual specs are skipped, saying so.
- **ADR-0036, amended.**

**Out of scope.** New specs.

**Try it.** On Windows: `npm run e2e` in `web\`, then `cargo xtask web firefox`.

**Done when.** Every end-to-end spec but the visual ones passes on Windows, and `web/` is out of the table.

**Tests.** The fixture's stand-ins and stop, on both platforms. **Broken on purpose:** the stand-in for `shutdown.exe`, whose spec must fail.

**Open questions.** Q119.

---

## W10: Checkpoint W

| | |
|---|---|
| Crates | `xtask` (the soak on Windows); docs |
| Depends on | W9 |
| ADRs | 0048, amended with what the W-phases found |
| Gates | **G2 in WSL and on Windows,** each on a fresh clone; `cargo xtask perf` and a one-hour soak on Windows |
| First estimate | code 360 (the soak's facts about a process on Windows: memory, threads and handles 200; Python workers found by their parent 80; the table's emptiness checked 20; `perf` on Windows 60) · tests 260 · examples 0 · docs-as-code 80 · glue 60 = **760** (988 at ×1.3) |

**Goal.** Windows is a whole platform: every gate, the budgets and the soak pass there, and the docs say how to set it up.

**Scope.**

- **The table of packages not yet on Windows is empty,** and the gate checks that it stays so.
- **The soak on Windows:** the server's memory, threads and handles, and its Python workers, found by their parent.
- **G2 on a fresh clone on each platform. `perf`'s budgets measured on Windows,** beside WSL's, in [`docs/performance`](../performance/README.md).
- **Docs:**
  - [`setup/toolchain.md`](../setup/toolchain.md) with Windows' own section: MSVC, CMake, NASM, Rust, CUDA, uv and Node, and a Dev Drive;
  - [`setup/camera.md`](../setup/camera.md) and [`hardware.md`](../hardware.md) for the camera on Windows;
  - the user's guide for installing on Windows;
  - [`CLAUDE.md`](../../CLAUDE.md)'s platform lines;
  - a retrospective of the W-phases.
- **Checkpoint W's demo,** for the owner:
  - the service started at boot without a login;
  - the app from a browser, a capture and a scan, with a Rust and a Python extension in a recipe, on CUDA;
  - the real camera, if Q107 chose Windows.

**Out of scope.** Release packaging (P5.07's).

**Try it.** The demo, from [`manual-tests.md`](manual-tests.md).

**Done when.**

- G2 passes on both platforms, and the soak and `perf` on Windows.
- The table is empty.
- The owner has run Checkpoint W, or it is recorded as waiting for them.

**Tests.** The soak's facts on Windows from a process of its own. The table's emptiness. **Broken on purpose:** the soak's handle count, by a leak made on purpose.

**Open questions.** —

---

## Questions, and the answers assumed

These are the agent's answers, written on 2026-12-17. The owner may overturn any of them.

- **Q107. The instrument's platform.** *WSL, as now, until W0's numbers. Then the owner chooses.* Both platforms stay supported either way.
- **Q108. The order with Milestone 5.** *W0 after P5.03a‴, then W1 and W2, then M5's camera half, then W3a to W10,* unless Q107 moves the instrument to Windows. In that case W3a to W8 come before P5.03b.
- **Q109. The gates on two platforms.** *From W2: G0 where the change is made; G1 on both for every pull request, M5's included; G1c and G1p on each platform where the switch is set; G2 on both.* About 6 minutes more for a warm G1, as OScope measured.
- **Q110. Windows' disk for building.** *A Dev Drive for the working copy and its target folder, if the owner makes one; otherwise a Defender exclusion for its folder.* W0 measures both if both are there.
- **Q111. System facts without unsafe code.** *`windows-sys` in the crates allowed unsafe code; in `tetera-api` and `xtask`, `sysinfo`, for Windows only.* Linux keeps its `/proc` reads.
- **Q112. The Python worker's channel on Windows.** *Loopback TCP, on a port the system picks, with a token of 128 random bits.* Linux keeps its socket pair.
- **Q113. Extension packages and platforms.** *A manifest names a library for each platform it carries. An install refuses a package without this platform's, naming the platform.* First-party packages are built on each platform.
- **Q114. CUDA's toolkit on Windows.** *Whatever CUDA 13 toolkit Windows has (13.5 here), recorded by the doctor.* WSL keeps its 13.3. Cubins from any CUDA 13 toolkit run on any CUDA 13 driver (ADR-0010).
- **Q115. Logs on Windows.** *Files and standard error, as on Linux without systemd.* No Event Log in this range.
- **Q116. The service's account on Windows.** *`LocalSystem`, as teta-wot's `install` makes it and OScope's service ran.* A narrower account would be an upstream change to teta-wot first (ADR-0004).
- **Q117. Names Windows can't hold.** *Refused on both platforms,* so a project made on one opens on the other.
- **Q118. Long paths.** *The server declares itself long-path aware, and the doctor checks Windows' setting.* The owner turns it on if it is off.
- **Q119. Screenshot baselines.** *Linux's alone.* Windows skips the visual specs, saying so, as its fonts render differently.
