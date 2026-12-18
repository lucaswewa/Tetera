# ADR-0048: Windows as a second platform

- Status: Accepted
- Date: 2026-12-17
- Phase: the W-phases' specs ([`windows/phases.md`](../windows/phases.md))

## Context

- **ADR-0003 made Linux in WSL2 the only platform** (plan D2, Q8). OScope had built for Windows and Linux, and every gate ran twice.
- **Milestone 5 found what WSL costs on the instrument:**
  - **The clock (R11).** WSL's clock runs from 7% slow to 9% fast, and is stepped to Windows' every 32 s. Every rate timed in WSL moves with it ([`hardware.md`](../hardware.md#measured-in-wsl)), and the mutation runs need `cargo xtask mutants` to build from clean.
  - **USB/IP.** The camera reaches WSL only through usbipd-win, a logon task, a udev rule and the SDK's `/etc/tucam/tuusb.conf` (ADR-0045). While WSL has the camera, Windows' programs can't use it.
  - **The slowed readout.** Since 2026-12-17 the SDK has read the camera out at 45% to 49% of its full rate in mode 0, for a link rate it measures itself, and what lowered that rate isn't known (ADR-0046).
  - **Start-up and power.** WSL doesn't start without a login (R7, Q12), and its power actions need interop and a Windows task (ADR-0024).
- **Tucsen's Windows SDK, 2.0.8.0, is on the PC,** and OScope measured the camera with it on Windows. Tetera has never run there.
- **The owner chose on 2026-12-17:** Windows as a second platform, on `main`. Not a long-lived branch beside it, and not yet instead of WSL.
- **A survey of the code that day:**
  - No code is behind a `cfg` for any platform.
  - Five crates don't compile on Windows, and through them neither do `tetera-api`, `tetera-server`, `tetera-kit`, `tetera-workflows` and `xtask`:
    - `tetera-shm`: rustix's `shm` and `mm`;
    - `tetera-ext`: a Unix socket pair given to the worker as fd 3;
    - `tetera-log`: journald's Unix socket;
    - `tetera-api`: Unix's `FileExt`;
    - `tetera-tucsen`: `libloading::os::unix`.
  - About 120 places in production code and 300 in tests and examples assume Linux. The other crates are portable.
  - teta-wot v0.2.0 already takes Windows' console signals as its shutdown, and offers a Windows service behind its `windows-service` feature.
- **OScope's documents,** read for their ideas under ADR-0002:
  - its ADR-0003: small `cfg` blocks, each with the other platform's equivalent or a clear error, and a target folder for each platform;
  - its ADR-0020: named shared memory on both platforms;
  - its ADR-0011: `nvcc` needs MSVC's `cl.exe` on Windows;
  - its ADR-0038: a warm Windows replay took about 6 minutes.

## Decision

1. **Two platforms, both x86_64:** Ubuntu 24.04 in WSL2, as ADR-0003 has it, and Windows 11, natively (`x86_64-pc-windows-msvc`). macOS and ARM64 stay out of scope. ADR-0003's parts 1 and 5 are superseded; its other parts stand for WSL.
2. **One `main`.** Windows arrives through the W-phases ([`windows/phases.md`](../windows/phases.md)). Each phase has a branch of its own (`win/w<id>-<short-name>`) and a pull request, as every phase does. No branch lives beside `main`.
3. **Platform code goes in small `cfg` blocks:**
   - `cfg(unix)` or `cfg(target_os = "linux")`, and `cfg(windows)`;
   - each block has the other platform's equivalent, or an error that names the platform, what isn't there and, while a W-phase is still to come, which one;
   - a module with more than a few such blocks keeps each platform's code in a file of its own (`unix.rs`, `windows.rs`) behind one interface.
4. **Unsafe code stays in plan §5.3's five crates.** Windows' system calls are made there through `windows-sys`, which is already in the lock file. Crates without unsafe code use the standard library or a safe crate.
5. **The gates run on both platforms** (`cargo xtask gate`, from W2):
   - **Until W10,** a table in `xtask` names the packages not yet on Windows, each with the W-phase that brings it. The Windows gate skips them, and says so. A W-phase takes its packages out of the table, and W10 finds it empty.
   - **G0** runs on the platform where the change is made.
   - **G1** runs on both, and a pull request carries both summaries.
   - **G1c and G1p** run on each platform where their switch is set.
   - **G2** runs on both, each on a fresh clone.
6. **Working copies:**
   - **Windows':** a folder of its own on a Windows disk (`C:\repos\Tetera` on this PC), with its own target folder, never opened through `\\wsl.localhost`.
   - **WSL's:** `~/repos/Tetera`, never built from `/mnt/`.
   - **Line endings:** LF in both, as `.gitattributes` says, whatever `core.autocrlf` is.
7. **Where the instrument runs is chosen later,** once W0 has measured the camera natively (Q107). Until then, Milestone 5 continues in WSL, as specified. Both platforms stay supported either way.
8. **Each W-phase amends the ADRs whose decisions it changes for Windows:**

   | W-phase | ADRs amended |
   |---|---|
   | W2 | 0005, the gates |
   | W3a, W3b | 0028, the Python runtime |
   | W4 | 0025 and 0026, the packages and the ABI |
   | W5 | 0010, the CUDA kernels |
   | W6 | 0007, 0018 and 0024: logging, the service and power |
   | W7 | 0021, the datasets' names |
   | W8 | 0045 and 0046, the devices and the Tucsen driver |
   | W9 | 0036, the app's end-to-end tests |

## Consequences

- **Gains:**
  - the camera without USB/IP, on Tucsen's own Windows SDK, timed on Windows' clock;
  - a service that Windows' service manager starts at boot, without a login;
  - shared memory that goes when its last process does, so nothing is left to clear after a crash;
  - the instrument's platform chosen from measurements.
- **Costs:**
  - from W2, every pull request runs G1 twice;
  - two sets of platform code to keep;
  - tests that lean on Unix's shell, signals, `/proc` and `/dev/shm` must be rewritten or doubled;
  - about 12,000 lines of W-phases;
  - the camera's recorded sessions kept for each platform's SDK.
- **To watch:**
  - NTFS and Defender's speed for builds and for a dataset's many chunk files;
  - a DLL in use can't be replaced, and its folder can't be removed;
  - paths over 260 characters, and names Windows reserves;
  - CUDA's DLLs aren't on Windows' search path;
  - the platforms drifting apart where their tests differ.

## Alternatives considered

- **A long-lived `windows` branch:** every phase would be merged twice, the gates measure a change from `origin/main`, and `tetera-tucsen` changes every day.
- **Windows instead of WSL, now:** better decided from W0's numbers than before them (Q107).
- **The Windows camera bridge alone (R1):** it would solve the camera's path, but not the clock, the start-up or power. Its rate was measured as not needed (ADR-0045).
- **Cross-compiling for Windows from WSL:** it builds, but tests nothing on Windows.
- **Windows' gates only at checkpoints:** a platform's fault would be found a stage late, the risk OScope's ADR-0003 named.
