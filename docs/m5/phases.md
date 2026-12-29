# Milestone 5 phase specifications

| | |
|---|---|
| Status | **Written under the owner's standing approval** of 2026-12-15, with the owner's answers on the camera's path, the scope while the stage isn't connected, the driver phases' manual tests and the approval's range, and the agent's to Q95–Q106 |
| Covers | **Milestone 5's camera half:** the plan's P5.01, P5.03, P5.04 and P5.06 for the Tucsen MIChrome 20, split into ten, with the WSL2 hardware spike deferred from M1 (P1.S0) brought in as P5.01b. **What waits for the stage** (P5.02, P5.04's moves, P5.05) and **what the owner keeps** (P5.07) are named below, and specified when they start |
| Companion | [The implementation plan](../implementation-plan.md): its [§6.8](../implementation-plan.md#68-hardware-abstraction) gives the design, its [§9](../implementation-plan.md#milestone-5-real-hardware-and-performance) the overview, its [§7](../implementation-plan.md#7-how-phases-work) the delivery rules, its [§8](../implementation-plan.md#8-local-ci-gates) the gates |
| Inputs | M4 as merged (`e8b81bf`); [M4's retrospective](../m4/retrospective.md#what-later-milestones-inherit), and M1's, M2's and M3's hand-offs to M5; [ADR-0013](../adr/0013-the-hardware-abstraction-layer.md) and [ADR-0018](../adr/0018-the-service-in-wsl2-systemd-start-up-networking-and-devices.md); OScope's `hardware.md`, a document, read for the camera's measured facts under ADR-0002; a survey of the PC on 2026-12-15 |

## How to read a spec

As [M3's](../m3/phases.md#how-to-read-a-spec). Each phase has a header table (crates, what it depends on, ADRs, gates, its **first estimate**), then its goal, scope and what is out of it, how to try it, when it is done, its tests and what is broken on purpose, and the questions it assumes an answer to.

**Estimates.**

- A first estimate is in five parts, in hand-written lines: code, tests, examples, docs-as-code and glue. Doc comments and blank lines count. Markdown docs don't.
- **M4's lessons are in these figures:** its phases came to ×1.37 of their estimates, tests to ×1.43. Tests are estimated here at 1.1 to 1.3 times the code, and a driver's tests include its recorded sessions' replay. Each figure is also given at ×1.3, and **none at ×1.3 is over 2,000.**
- Before a phase's code, its second estimate goes into the plan's change log, in a commit of its own. Over 2,000 at ×1.3, the agent splits it along its seams (the owner's standing approval).

**What every phase does,** as in M4: tests; examples with a README and a `--smoke` mode; notes from [the template](../m1/notes/template.md), in [`notes/`](notes/README.md); a manual-test entry in [`manual-tests.md`](manual-tests.md); new ADRs, *Accepted*; the phase's status in the notes' index; G1 before the pull request, G1c when the change reaches CUDA code, and G2 when the lock file or the gates' own code changes.

**The driver phases' manual tests** (the owner's answer): the plan says a driver phase is *Done* only after the owner has run its manual test on the instrument. In this range **the agent runs each one on the camera, records it, and merges**; the owner's own runs are recorded afterwards in the phase's notes, as the checkpoints are.

## What M5's camera half builds on

| What is missing today | Why M5 needs it | Closed in |
|---|---|---|
| The instrument holds the virtual camera and stage as their own types, not as `dyn Camera` and `dyn Stage`; the simulator's parts (the sample, the targets, the truths, the faults) hang off them | A real camera beside the virtual stage | P5.01a |
| Nothing in the configuration chooses a device: the server always builds the simulator | The same | P5.01a |
| The camera isn't in WSL: it is on Windows' own driver, on USB bus 1-17 (`5453:ec0b`), not shared | Everything after | P5.01b, the owner's `usbipd bind` |
| Only Tucsen's **Windows** SDK is on the PC (TUCam 2.0.8.0) | A driver in WSL loads the Linux kit | P5.01b, the owner's kit |
| What USB/IP carries is unmeasured; M1's spike (P1.S0) was deferred to here | Whether the plan's path holds, or the Windows bridge is needed (R1) | P5.01b |
| No `docs/hardware.md` | The instrument's facts, measured, in one place | P5.01b, P5.01c |
| Attaching the camera is by hand, and the service's user may not open it | The camera after a restart, without a hand on it | P5.01c |
| No camera driver | The real camera | P5.03a–c |
| Calibration's pixel size needs the stage's moves | No stage yet, but a checkerboard of known pitch | P5.04b |
| The budgets are the virtual camera's | The real camera's rates, latency and memory | P5.06a, P5.06b |

**The camera's facts so far,** from OScope's `hardware.md` (measured on Windows on this PC, 2026-11-12), in Tetera's words; P5.01b measures them again in WSL:

- **Modes,** at 1 ms exposure, 8 bits then 16: 0, 5472 × 3648 at 14.49 fps then 7.24; 1, 2736 × 1824 at 53.14 then 26.57; 2, 1824 × 1216 at 67.26 then 33.87. About 289 MB/s of sensor data at full resolution, whatever the format.
- **Raw is processed by the SDK:** gamma, contrast and white balance applied, and 16 bits rescaled to about 58,000 levels over a black offset of about 2,000. A driver sets each processing setting itself: the SDK remembers the last ones per camera, and auto exposure and auto white balance are on by default.
- **No timestamps,** and the SDK's frame index stays 0, so dropped frames are found by their intervals.
- **A fault:** in mode 1 at 8 bits, some frames come with the green sites missing, about one in five over 30 s.
- **No trigger, no I/O:** free-running only.

## The owner's hands

What only the owner can do, by phase. The agent asks when it is needed, and says exactly what to run:

| Phase | What |
|---|---|
| P5.01b | Tucsen's Linux kit, unpacked outside the repository (`~/sdk/tucam`); `usbipd bind --busid 1-17` once, in an administrator PowerShell; anything the kit installs with `sudo` |
| P5.01c | The udev rule installed with `sudo`; the Windows task that attaches the camera, registered as administrator |
| P5.04a | The light switched off, or the lens capped, for the darks; a blank slide for the flats |
| P5.04b | The checkerboard on the stage, in focus, and its pitch, from its label |
| P5.03c″ | **Checkpoint H**, whenever the owner likes |

## What waits

- **For the stage:** P5.02, the grblHAL driver; P5.04's measures that move it, the camera's rotation against the stage, `camera_to_stage` and the measured PSF (P1.07b); P5.05, the workflows on the instrument; the stage's settle and repeatability. Their specs are written when the stage is connected.
- **For a colour chart:** the colour matrix on real optics (P5.04's), when one is at hand.
- **The owner's:** P5.07, packaging, the 24-hour soak, the user's guide brought up to date, release 1.0 and its tag, and the milestone's retrospective.

## Summary

| ID | Phase | Depends on | First estimate | ×1.3 | Gates |
|---|---|---|---|---|---|
| [P5.01a](#p501a-the-instrument-from-its-parts) | The instrument from its parts | P4.12b | 1,240 | 1,610 | G1 |
| [P5.01b](#p501b-the-camera-in-wsl-the-spike) | The camera in WSL: the spike | P5.01a | 900 | 1,170 | G1, G2 |
| [P5.01c](#p501c-devices-in-wsl2) | Devices in WSL2 | P5.01b | 700 | 910 | G1 |
| [P5.03a](#p503a-the-tucam-sdk-behind-a-trait-and-sessions) | The TUCam SDK behind a trait, and sessions | P5.01c | 1,350 | 1,755 | G1 |
| [P5.03a′](#p503a-the-camera-opened) | The camera opened | P5.03a | with P5.03a | | G1 |
| [P5.03a″](#p503a-the-cameras-capabilities) | The camera's capabilities | P5.03a′ | with P5.03a | | G1 |
| [P5.03a‴](#p503a-the-camera-configured) | The camera configured | P5.03a″ | with P5.03a | | G1 |
| [P5.03b](#p503b-frames-from-the-michrome-20) | Frames from the MIChrome 20 | P5.03a‴ | 1,400 | 1,820 | G1 |
| [P5.03b′](#p503b-frames-checked) | Frames checked | P5.03b | with P5.03b | | G1 |
| [P5.03c](#p503c-the-camera-unplugged-as-the-sdk-sees-it) | The camera unplugged, as the SDK sees it | P5.03b′ | 1,250 | 1,625 | G1 |
| [P5.03c′](#p503c-reconnecting) | Reconnecting | P5.03c | with P5.03c | | G1 |
| [P5.03c″](#p503c-the-real-camera-in-the-server-and-checkpoint-h) | The real camera in the server. **Checkpoint H** | P5.03c′ | with P5.03c | | G1, **G2** |
| [P5.04a](#p504a-darks-and-flats-on-the-real-camera) | Darks and flats on the real camera | P5.03c″ | 900 | 1,170 | G1 |
| [P5.04b](#p504b-the-pixel-size-from-a-checkerboard) | The pixel size from a checkerboard *(spec-first)* | P5.04a | 1,150 | 1,495 | G1 |
| [P5.06a](#p506a-the-raw-path-and-the-preview-at-the-cameras-rate) | The raw path and the preview at the camera's rate | P5.04b | 1,150 | 1,495 | G1 |
| [P5.06b](#p506b-the-gpu-memory-and-several-clients) | The GPU, memory and several clients | P5.06a | 1,050 | 1,365 | G1, **G2** |
| [P5.06c](#p506c-the-live-view-steadied) | The live view steadied *(spec-first)* | P5.06b | 1,340 | 1,742 | G1 |
| [P5.06d](#p506d-captures-straightened) | Captures straightened | P5.06c | 800 | 1,040 | G1 |
| | **In all** | | **13,230** | **17,197** | |

---

## P5.01a: The instrument from its parts

| | |
|---|---|
| Crates | `tetera-api`, `tetera-server`, `tetera-hal` (the contracts), `tetera-sim` |
| Depends on | P4.12b |
| ADRs | 0013, amended |
| Gates | G1 |
| First estimate | code 520 (the instrument's devices as traits, the simulator's parts apart 260; the configuration's choice 120; the simulation Thing with only some devices virtual 80; the clock's rule 60) · tests 600 · examples 40 · docs-as-code 40 · glue 40 = **1,240** (1,610 at ×1.3) |

**Goal.** The server builds its instrument from parts, each chosen in the configuration, so a real camera can sit beside the virtual stage. Nothing changes for a configuration that names none.

**Scope.**

- **The devices as their traits:** the instrument holds `Arc<dyn Camera>` and `Arc<dyn Stage>`. What only the simulator has, the sample, the calibration targets, the truths and the faults on demand, moves into a part of its own, present only when the device it acts on is virtual.
- **The configuration's choice:** `[camera] driver = "virtual"` or `"tucsen"`, and `[stage] driver = "virtual"`; `"virtual"` when not given. A driver not built in, or not found, refuses the start and says which, and why.
- **The simulation Thing** (Q95): served while any device is virtual, offering only what acts on those. With a real camera there is no sample and no target; the stage's faults stay.
- **The clock's rule:** with any real device, the simulated clock runs at real time; a `speed` other than 1 is refused at the start, naming the real device.
- **A camera that isn't the simulator's** in the server's tests: `tetera-hal`'s `FakeCamera` stands in for a real one, so the server and the app are tested on a camera whose pictures don't follow the stage.

**Out of scope.** The Tucsen driver (P5.03). The grblHAL driver (P5.02, waiting).

**Try it.** `cargo xtask app` as before. `rig` (`tetera-api`): a server with the fake camera and the virtual stage, printing its Things, the simulation Thing's actions, and a snapped frame's size.

**Done when.** Every existing test passes on the virtual instrument. A server starts with the fake camera and the virtual stage; its preview, captures and scans run; the simulation Thing offers only the stage's faults; a sample or a target can't be loaded, and says why.

**Tests.** The configuration's choice, each refusal and its words; the clock's rule; the simulation Thing's actions by what is virtual; the camera and stage contract suites on the virtual devices, as before; a capture, a scan and the preview with the fake camera. **Broken on purpose:** the choice of driver, and the clock's rule.

**Open questions.** Q95.

---

## P5.01b: The camera in WSL: the spike

| | |
|---|---|
| Crates | `tetera-tucsen` (new: the SDK's first calls and a probe); `docs/hardware.md` (new) |
| Depends on | P5.01a; **the owner's:** the Linux kit at hand, and `usbipd bind --busid 1-17` |
| ADRs | — (P5.01c writes ADR-0045 from what this finds) |
| Gates | G1, G2 (a new crate in the lock) |
| First estimate | code 360 (the SDK found and loaded 80; the calls a probe needs 160; the probe's measures 120) · tests 200 · examples 180 · docs-as-code 60 · glue 100 = **900** (1,170 at ×1.3) |

**Goal.** M1's deferred spike, for the camera: is the MIChrome 20 in WSL, through USB/IP and Tucsen's Linux SDK, as fast and as whole as on Windows? The answer decides the rest of M5 (R1).

**Scope.**

- **The camera attached:** `usbipd attach --wsl --busid 1-17`, by hand; the kernel's `vhci_hcd` and `usbip` modules are there (`CONFIG_USBIP_VHCI_HCD=m`).
- **The SDK found:** the kit outside the repository, at the path `TETERA_TUCSEN_SDK` names, loaded at run time with `libloading` (ISC, already in the lock); its version read and recorded. What the kit itself needs (libusb, rules) recorded as found.
- **`tetera-tucsen`** begins: the SDK's calls a probe needs, declared by hand from the kit's header and API guide, each `unsafe` block with its `SAFETY:` comment (ADR-0002: no file of the kit in the repository).
- **The probe** (`cargo run --release -p tetera-tucsen --example probe`): a mode, a bit depth, raw or colour, and a time; each frame copied out of the SDK's buffer as a driver would; printed and logged: frames, rate, MB/s, the intervals' median, 99th percentile and most, gaps (an interval over 1.5 frames), and broken frames (the green sites' mean far below red's and blue's).
- **Measured:** each mode at 8 and 16 bits, raw, for 30 s; mode 0 raw 16-bit for 10 minutes; each mode's field of view against mode 0's, on the checkerboard, so a mode that crops as well as bins is known (M3's hand-off); the scratch disk's sustained write rate, by `tetera-acquire`'s `recorder` example.
- **`docs/hardware.md`:** the camera and its SDK, what WSL changes, and the stage's part marked as waiting; OScope's facts carried over in Tetera's words, each with its source.

**Out of scope.** A camera driver (P5.03). Attaching at boot, udev rules and permissions (P5.01c). The stage's serial line (waiting).

**Try it.** The probe, as above, `--smoke` for 5 s in mode 2.

**Done when.** The table is measured and in `docs/hardware.md`, and the verdict says whether USB/IP carries the camera (Q103). **If it doesn't, the agent stops and asks the owner** whether to build the Windows bridge, which changes ADR-0003.

**Tests.** The SDK's path refused when missing, with what to do; the probe's measures on made-up intervals (gaps, percentiles, rates) and on made-up frames (a green-less frame found, a whole one not). With `TETERA_TUCSEN=1`, the probe for 2 s in mode 2. **Broken on purpose:** the gap measure, and the broken-frame check.

**Open questions.** Q96, Q103.

---

## P5.01c: Devices in WSL2

| | |
|---|---|
| Crates | `xtask` (the doctor), `tetera-tucsen` (the device found); `packaging/` |
| Depends on | P5.01b; **the owner's:** the rule installed with `sudo`, the Windows task registered as administrator |
| ADRs | **0045, Devices in WSL2** (new) |
| Gates | G1 |
| First estimate | code 260 (the camera found by its USB ids 80; the doctor's checks 140; the SDK's place 40) · tests 220 · examples 0 · docs-as-code 40 · glue 180 = **700** (910 at ×1.3) |

**Goal.** The camera is in WSL whenever WSL runs, without a hand on it, and the service's user may open it.

**Scope.**

- **Attached by itself:** a Windows task, at logon, that runs `usbipd attach --wsl --busid 1-17 --auto-attach`, so the camera comes back after it is unplugged or WSL restarts. Its script and its definition in `packaging/windows/`, registered by the owner.
- **A udev rule** in `packaging/wsl/` that gives the group `plugdev` the camera's device, by its ids; installed by the owner.
- **`cargo xtask doctor`:** the camera attached (read from `/sys/bus/usb/devices`), the device open to the user, the SDK found and its version, each with what to do when not.
- **ADR-0045:** usbipd-win and its auto-attach; the rule and the group; what happens when the camera goes and comes back; why not the bridge (from P5.01b's numbers).
- **Docs:** `docs/hardware.md` and `docs/setup/` brought up to date, the steps in order.

**Out of scope.** The service at boot without a logon (P5.07, the owner's). The stage's serial line (waiting).

**Try it.** `cargo xtask doctor`; the camera unplugged and plugged in, then the doctor again.

**Done when.** After WSL is restarted (`wsl --shutdown`), the camera is in WSL and the doctor says so, without a hand on it; unplugged and plugged in, the same within 10 s.

**Tests.** The device found from a made-up `/sys` tree, present, absent, and present but not the user's; the SDK's version read. **Broken on purpose:** the ids the doctor looks for.

**Open questions.** —

---

## P5.03a: The TUCam SDK behind a trait, and sessions

| | |
|---|---|
| Crates | `tetera-tucsen` |
| Depends on | P5.01c |
| ADRs | **0046, The Tucsen driver** (new) |
| Gates | G1 |
| First estimate | code 600 (the SDK's calls behind a trait 200; opening, closing and the one SDK per process 120; the capabilities read 120; every processing setting set 100; configuring 60) · tests 620 · examples 80 · docs-as-code 30 · glue 20 = **1,350** (1,755 at ×1.3), with P5.03a′ |

**Goal.** Everything the driver asks of Tucsen's SDK goes through one trait, which a recorded session can stand in for, so the driver is tested without the camera.

**Scope.**

- **The SDK behind a trait,** `Sdk`: its calls by a camera's handle, as the driver needs them, and the kit, loaded at run time, behind it. The calls P5.01b's probe lacked are added: the ROI, a value's text, and a property on a channel.
- **A recorded session played back** (Q102): a session records each call and its answer in order, frames as their sizes and a seed, never their pixels; the replay answers the same calls the same way, refuses a call out of its order, naming both, and draws a test pattern for each frame. Sessions are recorded on the camera by an example, `record-session`, and kept in the crate's tests.
- **One SDK a process:** initialised once, shared, and closed when the last user goes; a second camera refused (one is connected); a kit older than P5.01b's refused.
- **The probe on the trait,** so it runs on a session too.
- **ADR-0046:** the SDK loaded at run time, the trait, the sessions, and the one SDK.

**Out of scope.** The camera opened, its capabilities and its settings (P5.03a′ to P5.03a‴). Frames for the HAL (P5.03b).

**Try it.** `record-session` (`tetera-tucsen`): records the probe's calls on the camera to a file; `probe --replay <session>` runs the probe on it.

**Done when.** A session recorded on the camera replays the same calls with the same answers, and the probe runs on it; a call out of order is refused, naming both; a second camera is refused, and the SDK is initialised once a process.

**Tests.** Sessions recorded from a made-up SDK and played back; a call out of order; frames' sizes; one SDK and one camera; the kit too old or without a camera. With `TETERA_TUCSEN=1`, a session recorded on the camera and played back. **Broken on purpose:** the replay's check of each call, and the one-SDK rule.

**Open questions.** Q102.

---

## P5.03a′: The camera opened

| | |
|---|---|
| Crates | `tetera-tucsen` |
| Depends on | P5.03a |
| ADRs | 0046, amended |
| Gates | G1 |
| First estimate | with P5.03a |

**Goal.** The camera opened by Tetera's own driver, and set as Tetera says, nothing left to what the SDK remembers.

**Scope.**

- **The driver, `Tucsen`:** opens the one camera through the `Sdk` trait, and closes it when it drops.
- **Every processing setting set at open** (Q97): auto exposure and auto white balance off; gamma and contrast at their linear values; the colour gains neutral; the flips off; the SDK's flat-field and defect correction off, and its enhancement and denoising where offered; and, as the SDK remembers them too, the ROI off and the first mode. Each read back: one that doesn't hold refuses the open, naming it, what was set and what was read, and the camera is closed. A setting the camera doesn't offer is passed over, and said.
- **ADR-0046, amended:** the settings set at open, and why.

**Out of scope.** The capabilities (P5.03a″). `configure` (P5.03a‴). Frames (P5.03b).

**Try it.** `cameras` (`tetera-tucsen`): opens the camera and prints each setting read back; `--record <session>`, and `--replay <session>` from a session.

**Done when.** On the camera, and on a session recorded from it, every setting reads back as set, whatever the camera was left in; a setting that doesn't read back refuses the open, naming it.

**Tests.** On a made-up SDK: each setting set and read back; each one that doesn't hold, refused by name and the camera closed; one not offered, passed over. A session recorded on the camera, replayed. With `TETERA_TUCSEN=1`: the camera left with auto exposure on, flipped and in mode 2, then opened as Tetera sets it. **Broken on purpose:** the read-back check.

**Open questions.** Q97.

---

## P5.03a″: The camera's capabilities

| | |
|---|---|
| Crates | `tetera-tucsen` |
| Depends on | P5.03a′ |
| ADRs | 0046, amended |
| Gates | G1 |
| First estimate | with P5.03a |

**Goal.** What the camera can do, as the HAL says it, read from the camera.

**Scope.**

- **The modes** from the SDK's list, their sizes from its texts, with their measured rates (the SDK gives none), at the pace the camera keeps after a detach, the slower of the two P5.01b and P5.03a saw.
- **Bit depths** 8 and 16; **the exposure and gain ranges by mode,** read in each mode with the mode put back, and the HAL's one span, the part every mode takes; **the ROI's step,** the mosaic's 2; **the pixel size,** 2.4 µm, a binned mode's sites together; RGGB; free-running only; no binning but the modes' (Q101).
- **ADR-0046, amended:** the rates, and the span.

**Out of scope.** `configure` (P5.03a‴). Binning in the SDK, which sums on the CPU (Q101).

**Try it.** `cameras` prints the capabilities too.

**Done when.** On the camera, and on a session recorded from it, the capabilities are the camera's: its modes' sizes, its ranges by mode, and each mode's rate at 8 and 16 bits within a tenth of the capability's.

**Tests.** On a made-up SDK: the modes and their sizes, a text that isn't a size refused; the ranges by mode, and the mode put back; the span. On a session. With `TETERA_TUCSEN=1`: the capabilities, and each mode's rate. **Broken on purpose:** the mode put back.

**Open questions.** Q101.

---

## P5.03a‴: The camera configured

| | |
|---|---|
| Crates | `tetera-tucsen` |
| Depends on | P5.03a″ |
| ADRs | 0046, amended |
| Gates | G1 |
| First estimate | with P5.03a |

**Goal.** `configure` as the HAL promises it: checked, set exactly as asked, and read back.

**Scope.**

- **`configure`:** mode, bit depth, ROI, exposure and gain, checked against the capabilities and the mode's own ranges, so a configuration out of range is refused before the SDK is called; then set, the mode before what it bounds, and each read back. A value that doesn't hold refuses it, naming it, and the camera is set back as it was. `config` gives what was set.
- **ADR-0046, amended:** what the driver refuses.

**Out of scope.** Frames (P5.03b). Reconnecting (P5.03c).

**Try it.** `cameras --mode 2 --bits 8 --exposure 5 --gain 10 --roi 0,0,912,608`: configures the camera, and prints each setting read back.

**Done when.** On the camera, and on a session recorded from it, every setting reads back as configured, and a configuration out of range is refused before the SDK is called.

**Tests.** On a made-up SDK: each setting, in its order; each refusal; a setting that doesn't read back, and the camera set back. On a session, the refusals calling nothing. With `TETERA_TUCSEN=1`: each mode and depth configured and read back. **Broken on purpose:** the read-back check, and the check before the SDK.

---

## P5.03b: Frames from the MIChrome 20

| | |
|---|---|
| Crates | `tetera-tucsen` |
| Depends on | P5.03a‴ |
| ADRs | 0046, amended |
| Gates | G1 |
| First estimate | code 620 (the stream's thread and its stop 180; frames copied into the pool and laid out 140; their times 80; gaps and broken frames 120; snap 60; events 40) · tests 640 · examples 80 · docs-as-code 30 · glue 30 = **1,400** (1,820 at ×1.3), with P5.03b′ |

**Goal.** The driver is `tetera-hal`'s `Camera`: it streams and snaps as the HAL promises, and passes `contract::camera::all` on the camera and on a session recorded from it.

**Scope.**

- **The stream:** a thread of its own waits on the SDK for each frame and copies it into a frame from the camera's pool, as the HAL says (ADR-0013): a sink that keeps frames makes the camera drop, and say so. **The kit's waits don't keep their timeout** (P5.03b's survey): a wait holds until a frame comes, however long. So `stop` aborts the wait in progress (`TUCAM_Buf_AbortWait`, added to the SDK's trait), until the stream's thread has ended, and its promise holds: once it returns, no frame reaches the sink. A session replays an abort as the camera answered it.
- **Raw frames:** RGGB Bayer, as the HAL lays them out, in 16-bit words: 8 bits widened, 16 as the SDK gives them; each checked against the configuration's size and depth.
- **Times** (Q99): each frame stamped on Tetera's clock as it arrives; its exposure's end taken as the arrival less the readout, 3,743 rows' time at the row the open read, and its start as the end less the exposure; the row's time is the frame's line time. Marking them estimated in the frame's metadata reaches the API's schema, and waits for P5.06a, which changes it.
- **Snap:** a frame taken alone, by a stream of one frame, `Busy` while streaming; its timeout kept by the driver, as the SDK's isn't.
- **Events:** configured, started, dropped and stopped; `configure` and `snap` are `Busy` while streaming; the camera free-runs, so `trigger` is refused.
- **ADR-0046, amended:** the stream, and the abort.

**Out of scope.** Gaps, a camera gone silent, and broken frames (P5.03b′). Reconnecting (P5.03c). The server (P5.03c).

**Try it.** `cameras --frames N` (`tetera-tucsen`): N frames streamed, each's number, size and times printed; `--smoke` from a session.

**Done when.** `contract::camera::all` passes on the camera and on a session recorded from it, and a stop ends a stream whose wait holds through a long exposure.

**Tests.** On the made-up SDK: stream, stop, snap, each event; a slow sink; a stop while a wait holds; a capture that won't start; a wait that fails; frames laid out at 8 and 16 bits and with an ROI. On a session: the contract, and an abort replayed. With `TETERA_TUCSEN=1`: the contract, and a stop during a long exposure. **Broken on purpose:** `stop`'s promise, and the abort.

**Open questions.** Q99.

---

## P5.03b′: Frames checked

| | |
|---|---|
| Crates | `tetera-tucsen`, `tetera-hal` (a drop's reason), `tetera-sim` (its drops' reasons) |
| Depends on | P5.03b |
| ADRs | 0046, amended |
| Gates | G1 |
| First estimate | with P5.03b; again, **1,185** (1,541 at ×1.3): code 300 · tests 350 · examples 260 · docs-as-code 15 · glue 260 |

**Goal.** The stream says what it lost, and why: gaps, a camera gone silent, and broken frames; and runs a minute in each mode at the rate the link gives.

**Scope.**

- **Gaps:** an interval over 1.5 frames counts the frames missed, said as a drop.
- **A camera gone silent:** no frame in twice a frame's time and 2 s, as the SDK's wait would hold forever: said as an error, the wait aborted and the stream ended, for P5.03c's recovery.
- **Broken frames** (Q98): the green sites checked on a few rows; a frame without them is dropped and said, as a drop with its reason. On by default, in every mode. The HAL's drop gains its reason, and the virtual camera's drops theirs.
- **The black level** in the frame, as the camera is set (Q97): the open sets the black level's offset to 0, and P5.03b′'s survey found no rescale, 16 bits saturating at 65,517 to 65,535, so the frame's black level is 0, and P5.04a's darks measure it.
- **ADR-0046, amended:** the checks.

**Out of scope.** Reconnecting (P5.03c, P5.03c′), and the server (P5.03c″).

**Try it.** `stream` (`tetera-tucsen`): N frames, or a time, in a mode: their rate, gaps, broken frames and times printed; `--replay` from a session.

**Done when.** In each mode, a minute at the rate the link gives, the capability's from the rows' time the open read (on a full link, P5.01b's), within 10% and without a gap; mode 1 at 8 bits drops its broken frames and says so. The owner's link decides the rate (2026-12-17); P5.01b's on a full link is the owner's run later.

**Tests.** On the made-up SDK: a gap; a silence; a broken frame, and a dark one that isn't. With `TETERA_TUCSEN=1`: a minute in each mode, at each depth. **Broken on purpose:** the gap count, the silence's watchdog, and the broken-frame check.

**Open questions.** Q97, Q98.

---

## P5.03c: The camera unplugged, as the SDK sees it

| | |
|---|---|
| Crates | `tetera-tucsen` |
| Depends on | P5.03b′ |
| ADRs | 0046, amended |
| Gates | G1 |
| First estimate | code 480 (reconnecting and its settings put back 200; the status's camera line 60; `driver = "tucsen"` 80; what the app shows of a real camera 140) · tests 560 · examples 60 · docs-as-code 40 · glue 110 = **1,250** (1,625 at ×1.3), with P5.03c′ and P5.03c″; again, **1,185** (1,541 at ×1.3): code 330 · tests 260 · examples 120 · docs-as-code 15 · glue 460 |

**Goal.** The driver can tell the camera has gone, and has it found again, on the camera and on a session.

**Scope.** P5.03c's survey: a camera detached while streaming sends nothing, and the SDK says nothing, its wait holding until aborted; every call on the old handle answers as if it were there, even once the camera is back at a new address; and the SDK can't open it again until it is restarted, uninitialised and initialised, when it finds the camera and opens it in about a second.

- **`Sdk::device`:** the camera's USB device, by its bus and address, if one is plugged in: the kit's from `/sys` (P5.01c's `device`). A signal, as the abort is: polled, not a call, so a session records it only when it changes, after the calls it came after and the time since the last, and a replay answers as the recording saw it; a session without one answers a device that never changes.
- **`Sdk::restart`:** the SDK uninitialised and initialised again, finding its cameras anew; refused while a camera is open. A call, recorded and replayed.
- **The made-up camera** unplugged and plugged in: its frames stop and its waits hold, its old handle answers, it can't be opened again until restarted, and a restart finds none while unplugged.
- **`cameras --unplug`:** streams, detaches the camera with `usbipd detach`, and says when the device went and came back, and how long a restart and an open took; `--record`, a session of it, `tests/sessions/unplugged.jsonl`.

**Out of scope.** The driver reconnecting (P5.03c′). The server (P5.03c″).

**Try it.** `cargo run -p tetera-tucsen --example cameras -- --unplug`.

**Done when.** On the camera, a detach is seen as the device gone within half a second and back at another address, and a restart and an open stream again; the session of it replays.

**Tests.** The kit's device from a made-up `/sys`; the session's signals recorded when they change and replayed by their place and time; a session without one; `restart` recorded and replayed, and refused while a camera is open; the made-up camera unplugged and plugged in. With `TETERA_TUCSEN=1`, the detach on the camera. **Broken on purpose:** the signal recorded on every call, and the replay answering a device that never changes.

**Open questions.** —

---

## P5.03c′: Reconnecting

| | |
|---|---|
| Crates | `tetera-tucsen`, `tetera-hal` (the events) |
| Depends on | P5.03c |
| ADRs | 0046, amended |
| Gates | G1 |
| First estimate | with P5.03c; **805** (1,047 at ×1.3): code 300 · tests 420 · examples 60 · docs-as-code 15 · glue 10 |

**Goal.** The driver survives the camera going and coming back.

**Scope.**

- **The camera gone:** its device gone or at another address, or its stream gone silent, a watch's thread finds within 250 ms; the stream is aborted and ended, and the camera *disconnected*, said as an event of `tetera-hal`'s, `Disconnected`, and since when. Configured, started or snapped while disconnected, it is refused, saying so.
- **Reconnecting:** every 2 s the driver restarts the SDK and opens the camera; when it is back, it sets it as Tetera does, configures it as it was, and streams again into the same sink if it was streaming, said as `Reconnected`. A stop while disconnected leaves it stopped.
- **`stream --unplug`:** a stream that detaches the camera and says when it was disconnected and when it streamed again.

**Out of scope.** The server (P5.03c″).

**Try it.** `cargo run -p tetera-tucsen --example stream -- --unplug`.

**Done when.** On the camera, detached while streaming, it says so within 2 s and streams again within 10 s of being back, as it was set.

**Tests.** On the made-up camera: unplugged while streaming, while idle and while snapping; back with the settings put back, streaming again into the same sink; a stop while disconnected; refusals while disconnected; plugged back in quickly, the device at another address with no silence. On P5.03c's session. With `TETERA_TUCSEN=1`, the same on the camera, by `usbipd detach`. **Broken on purpose:** the settings put back, and the retry.

**Open questions.** —

---

## P5.03c″: The real camera in the server, and Checkpoint H

| | |
|---|---|
| Crates | `tetera-api`, `tetera-server`; `web` where the real camera's capabilities show what the virtual one hid |
| Depends on | P5.03c′ |
| ADRs | 0046, amended |
| Gates | G1, **G2** |
| First estimate | with P5.03c; **770** (1,001 at ×1.3): code 300 · tests 300 · examples 40 · docs-as-code 40 · glue 90 |

**Goal.** Tetera runs on the real camera and the virtual stage, in the app, and survives the camera going and coming back.

**Scope.**

- **The status:** the camera's line says *disconnected* and since when, then *Ok*.
- **`[camera] driver = "tucsen"`,** with `sdk`, its path; `configs/instrument.toml`, a configuration for this instrument, beside the shipped one.
- **The app on the real camera:** the camera panel's modes, bit depths, ROI step and ranges, as the driver gives them; nothing of the simulator shown. What a real camera shows that the virtual one hid is mended.
- **The manual test** on the instrument: the live view of the checkerboard; a capture; a burst; the camera unplugged and plugged in while streaming.
- **Checkpoint H,** the owner's: the app on the real camera, from opening the Control tab to a burst seen in the viewer.

**Out of scope.** Calibration on the real camera (P5.04). The budgets (P5.06).

**Try it.** `cargo xtask app --config configs/instrument.toml`.

**Done when.** The manual test passes on the instrument; the camera unplugged while streaming says so in the status within 2 s, and streams again within 10 s of being plugged in, as it was set.

**Tests.** The status's camera line, disconnected and since when, then *Ok*. The server with `driver = "tucsen"` on a session, and the configuration's errors. The camera panel from a real camera's capabilities. With `TETERA_TUCSEN=1`, the server on the camera, unplugged by `usbipd detach`. **Broken on purpose:** the status's line.

**Open questions.** —

---

## P5.04a: Darks and flats on the real camera

| | |
|---|---|
| Crates | `tetera-workflows`, `tetera-api`, `web` (the wizard's words) |
| Depends on | P5.03c″; **the owner's:** the light off or the lens capped; a blank slide |
| ADRs | 0023, amended |
| Gates | G1 |
| First estimate | code 340 (the wizard asks for the dark and checks it 120; the darks by mode, bits, exposure and gain 100; the flat's checks on a real slide 120) · tests 420 · examples 60 · docs-as-code 20 · glue 60 = **900** (1,170 at ×1.3) |

**Goal.** Calibration's darks and flats on the real camera, in the wizard, with the checks a real one needs.

**Scope.**

- **The dark:** the light here is set by hand (Q104), so the wizard asks to switch it off or cap the lens, and checks the frames' mean is near the black level before keeping them.
- **Darks by setting:** a master for each mode, bit depth, exposure and gain asked for, as the dark library keeps them; the SDK's black offset measured, not assumed.
- **The flat:** on a blank slide, out of focus or not, its mean between 40% and 80% of full scale, refused with what to change otherwise; checked for dust that moves when the slide does, by asking for a second place.
- **The calibrated frame** in the live view: the dark taken away and the flat divided, on the real camera.

**Out of scope.** The colour matrix (waits for a chart). The pixel size (P5.04b).

**Try it.** The wizard in Settings, on the instrument.

**Done when.** On the instrument, a master dark and a master flat are made in the wizard, kept, and the calibrated live view is even across the field within 3%.

**Tests.** On the virtual camera and the fake: the dark's check (light left on, refused), darks by setting, the flat's checks. **Broken on purpose:** the dark's check, and the flat's range.

**Open questions.** Q104.

---

## P5.04b: The pixel size from a checkerboard

| | |
|---|---|
| Crates | `tetera-imaging`, `tetera-workflows`, `tetera-api`, `tetera-sim` (a checkerboard target), `web` (the wizard) |
| Depends on | P5.04a; **the owner's:** the checkerboard on the stage, and its pitch |
| ADRs | 0023, amended |
| Gates | G1 |
| First estimate | code 470 (the grid's two periods and their angle 200; the pixel size and its checks 100; the simulator's checkerboard 90; the wizard's step 80) · tests 500 · examples 80 · docs-as-code 30 · glue 70 = **1,150** (1,495 at ×1.3) |

**Goal.** The pixel's size on the slide, for each objective, from one frame of a checkerboard of known pitch: no stage needed.

**Scope.**

- **Spec-first:** the behaviour and its literature in the notes before the code.
- **The grid's periods:** a frame's power spectrum, its two strongest peaks off the centre refined to a fraction of a bin, give the grid's two periods in pixels and its angle; the pitch given in µm, so the pixel's size is the pitch over the period, along each axis.
- **Checks:** the two periods agree within 1% (square pixels), and are at right angles within 0.5°; otherwise refused, with what went wrong (out of focus, too few squares, not a grid).
- **The result** goes into the calibration set as the objective's pixel size, beside the nominal one from the sensor and the magnification, and their ratio is shown.
- **The simulator's checkerboard,** a calibration target of a set pitch, so the routine is tested end to end.

**Out of scope.** The camera's rotation against the stage, and `camera_to_stage`, which need moves (waiting).

**Literature.** The power spectrum's peaks as a periodic pattern's frequencies (Bracewell, *The Fourier Transform and Its Applications*, 3rd ed., 2000); a peak refined to a fraction of a bin by a parabola through it and its neighbours (Jain, Collins and Davis, 1979, as in M3's phase correlation).

**Try it.** `checkerboard` (`tetera-api`): the simulator's checkerboard, its pixel size found against its truth; on the instrument, the wizard's step.

**Done when.** On the simulator, within 0.2% of the truth at each objective and at angles to 45°. On the instrument, the pixel size found at each objective at hand is within 3% of the nominal.

**Tests.** The periods of made-up grids, at angles, with noise and blur; each refusal; the simulator's target. **Broken on purpose:** the sub-bin refinement, and the right-angle check.

**Open questions.** Q105.

---

## P5.06a: The raw path and the preview at the camera's rate

| | |
|---|---|
| Crates | `tetera-acquire`, `tetera-api`, `xtask` (perf) |
| Depends on | P5.04b |
| ADRs | — |
| Gates | G1 |
| First estimate | code 400 (the recorder from the real camera 120; the preview's latency on real frames 100; perf's camera part 180) · tests 460 · examples 140 · docs-as-code 40 · glue 110 = **1,150** (1,495 at ×1.3) |

**Goal.** The real camera's frames reach scratch and the page as fast as the camera makes them, measured by `cargo xtask perf` with the camera.

**Scope.**

- **The recorder** keeps every frame of mode 0's 289 MB/s to scratch, for 10 minutes, none dropped.
- **The preview** of the real camera: its latency from the frame's arrival (its estimated exposure end) to the page's paint, and its rate, in modes 0 and 1.
- **`cargo xtask perf --camera`:** the budgets measured on the real camera, `camera.tucsen.*`, written into a baseline of their own; without `TETERA_TUCSEN=1` they say *not measured*, and only `--camera` asks for them.
- **What's slow** is found and mended where it can be in the range; what can't is explained, with its cause.

**Out of scope.** The GPU's own tuning and several clients (P5.06b).

**Try it.** `cargo xtask perf --camera`.

**Done when.** The recorder keeps every frame at 289 MB/s for 10 minutes; the preview's latency is within §6.15's 100 ms at the 95th percentile, and its rate the camera's; each measured or explained.

**Tests.** The perf part's units (its budgets, the camera's absence). **Broken on purpose:** a budget's limit.

**Open questions.** —

---

## P5.06b: The GPU, memory and several clients

| | |
|---|---|
| Crates | `tetera-acquire`, `tetera-api`, `xtask` (soak) |
| Depends on | P5.06a |
| ADRs | 0019, amended if the preview's step-down changes |
| Gates | G1, **G2** |
| First estimate | code 380 (the soak with the real camera 140; several clients 120; the GPU's preview path tuned 120) · tests 420 · examples 100 · docs-as-code 30 · glue 120 = **1,050** (1,365 at ×1.3) |

**Goal.** An hour on the real camera with nothing growing, several pages at once, and the GPU's part of the preview as short as it can be on this PC.

**Scope.**

- **The soak with the real camera:** `cargo xtask soak --camera`, an hour of the live view, captures and bursts on the real camera and the virtual stage, every series flat.
- **Several clients:** three pages' previews at once, each at its rate, none starving another; the step-down (ADR-0019) as the network asks.
- **The GPU:** the preview's kernels timed on real frames; the GPU's clock under load, found at 780 of 2,100 MHz at M4's close, said by the doctor, as a Windows setting is the owner's.
- **H.264** only if a page on the lab's network needs it, which isn't this range's.
- **The camera half's close:** G2, and the notes' summary of what M5's camera half measured, for the owner and the stage's half.

**Out of scope.** The 24-hour soak and packaging (P5.07, the owner's).

**Try it.** `cargo xtask soak --camera --minutes 60`.

**Done when.** The hour's soak passes on the camera; three pages keep their rates; G2 passes.

**Tests.** The soak's camera part on a session; the clients' fair share. **Broken on purpose:** the soak's VRAM limit, and the clients' share.

**Open questions.** Q106.

---

## P5.06c: The live view steadied

| | |
|---|---|
| Crates | `tetera-imaging` (the steadier, and a correlator that keeps its plans), `tetera-acquire` (the preview's stage), `tetera-sim` (a vibration), `tetera-tucsen` (a frame row's time), `tetera-api`, `web` |
| Depends on | P5.06b |
| ADRs | 0019, amended: the preview's steadying stage, and its measurement in the frame's header |
| Gates | G1 |
| First estimate | code 580 (the steadier: its bands, the fit, the frequency, the circle and the warp 300; the correlator 60; the preview's stage and its parameter 80; the virtual camera's vibration 80; the page's switch and line 60) · tests 510 · examples 150 · docs-as-code 40 · glue 60 = **1,340** (1,742 at ×1.3) |

**Why.** On 2026-12-21 the owner saw the live view shake. Measured on the camera's raw frames, the image vibrates at the mains' frequency, 49.9 Hz on the sensor's own row clock. It moves about ±5 sensor pixels along the rows and ±3 along the columns, about ±0.6 and ±0.35 µm at the sample at 20×. Tetera's software moves nothing: the shift is in the camera's pixels. The IMX183 reads its rows one after another (a rolling shutter), so mode 0's frame, read in 141 ms, holds 7 cycles of the vibration, and mode 1's holds 1.7. A frame isn't moved but rippled, its ripple different each frame, and that is the shaking. A whole frame's own shift varies by only 0.3 pixels in mode 0, so a stabiliser that moves whole frames does almost nothing. The source isn't found yet: the stage's supply, the lamp's brightness and the PC are ruled out, and the table carries it.

**Goal.** A live view that stands still on the vibrating microscope. The shaking stops at once, and the ripple is straightened within seconds. It is on by default, with a switch to see the raw view.

**Scope.**

- **The steadier** (`tetera-imaging`), on each preview's image:
  - *bands:* its bands, up to 32 down the image and at least 24 rows each, each registered against a reference by phase correlation (P1.18b's, its plans kept, each band on one thread and the bands across the cores), their shifts divided by their gain, measured once against the reference itself moved half a pixel;
  - *the fit:* a sine and an offset fitted to the bands' shifts, along x and along y, at the vibration's frequency, in cycles a frame row, which the steadier finds and then follows;
  - *steady:* each row moved back by the fit, so the frame matches the reference;
  - *straight:* each frame's sine against the reference is the difference of two of the same size, so as the vibration's phase moves from frame to frame, the frames' sines trace a circle around the reference's own; once they span enough of it, the circle's centre is the reference's ripple, and it is taken away too.
- **Passing through:** a frame goes out unchanged, and the reference is made again, on any of these:
  - a blank field, its bands too few to register;
  - a frame unlike the reference: the stage moved, or the focus;
  - a vibration under a tenth of a pixel, so a still image isn't blurred.
- **The preview's stage:**
  - it runs after the ISP and the after-recipe, before the JPEG;
  - `steady` in a client's parameters, on by default;
  - its time is a stage of its own;
  - what it measured goes in the frame's header: the vibration's amplitude along x and y in the frame's pixels, its frequency, and its state, one of off, learning, steady, straight or passed through.
- **The page:** a switch in the live view's bar, kept per browser, and a line saying what was measured, such as "steadied: 5.1 × 2.7 px at 49.9 Hz".
- **A frame row's time from the Tucsen driver:** `FrameMeta.line_time` is the time from one of the frame's rows to the next. The driver gives the SDK's row, a sensor row's, which in the binned modes is a half or a third of a frame row's: mode 1 says 9.4 µs where its rows come 18.9 µs apart (found here).
- **The virtual camera's vibration:** `[simulator.vibration]` gives an amplitude along the rows and the columns, in µm at the sample, a frequency, and the columns' lag. Each row of the mosaic is moved to where the vibration had it when the row was read, its colour sites kept. So the tests, the example and the app show it without the real camera.

**Out of scope.**
- Captures, bursts and scans: P5.06d.
- The GPU: the CPU's few milliseconds a frame suffice at the camera's rates, measured here.
- The search for the source: the owner's hands.

**Try it.** `cargo run --release -p tetera-api --example steady -- --smoke` on the simulator's vibrating camera; the app on the camera, the switch flicked.

**Done when.**
- On the vibrating simulator and on the camera, in modes 0 and 1, the steadied view's motion from frame to frame and its ripple are each under a fifth of the raw view's: within 2 s of a still view in mode 1, and within 5 s in mode 0.
- A blank field and a moved stage pass through, and the steadier recovers after them.
- The stage adds under 10 ms a frame at 1600 × 1100.

**Tests.**
- The steadier on synthetic frames bent by a known sine: steady and straight within 0.15 pixels; the frequency found; passing through and recovering.
- The correlator against `phase_correlate`.
- The virtual camera's rows moved as configured.
- The preview's stage on and off; the header's measurement read by the page.
- **Broken on purpose:** the circle's centre unused, which fails straight; the frequency fixed wrong, which fails steady; a moved stage not passed through.

**Open questions.** Q107–Q111.

---

## P5.06d: Captures straightened

| | |
|---|---|
| Crates | `tetera-imaging` (a mosaic's rows moved back, its colour sites kept), `tetera-acquire` and `tetera-api` (the captures' option), `tetera-store` (the record of what was done) |
| Depends on | P5.06c |
| ADRs | [ADR-0047](../adr/0047-captures-straightened.md): captures straightened |
| Gates | G1 |
| First estimate | code 330 (the mosaic's rows moved back 120; the fit for captured frames 120; the record 50; the option 40) · tests 300 · examples 80 · docs-as-code 30 · glue 60 = **800** (1,040 at ×1.3). Second, 2026-12-29: **2,480** (3,224 at ×1.3), kept as one phase at the owner's word |

**Goal.** Captures, bursts and scans free of the ripple when asked, and what was done recorded in the dataset.

**Scope.**
- **The option:** `straighten` on a capture, a burst and a scan, off by default.
- **The mosaic's rows moved back:** on the raw mosaic, each colour's sites from their own, so the pattern is kept.
- **The fit for captured frames:** a burst's frames against each other, by P5.06c's circle; a frame alone against a second frame of the same field taken at once. *As measured before the code, a second frame alone doesn't tell it: a run of them does, and once the vibration is learnt, two or three (the plan's change log, 2026-12-29).*
- **The record:** each frame's fit (its offset, its sines along x and y, the frequency) kept in its metadata, and the dataset said to be straightened.

**Out of scope.** The live view, which is P5.06c's.

**Done when.** A burst and a scan's tiles on the vibrating simulator, straightened, are within a fifth of the raw's ripple, and their record says how. On the camera, the same for a burst.

**Tests.** The mosaic's rows moved back exactly by a known sine, its colours kept; a burst straightened; the record written and read back. **Broken on purpose:** a pattern's colours swapped by an odd shift.

**Open questions.** Q112.

---

## Questions, and the answers assumed

The owner answered the questions of 2026-12-15 (above). These are the agent's, under the standing approval; the owner may overturn any.

- **Q95. The simulation Thing with real devices.** *Served while any device is virtual, offering only what acts on those.* With the real camera, its sample and targets go; the stage's faults stay.
- **Q96. Where the SDK is found.** *`[camera] sdk` in the configuration; `TETERA_TUCSEN_SDK` for tests and the probe.* The kit stays outside the repository.
- **Q97. The SDK's processing.** *Every setting set at open and read back; raw output; 16 bits as the SDK gives them,* the rescale and black offset measured by darks, not undone.
- **Q98. Broken frames.** *Found by the green sites, dropped and said, in every mode.* Cheap: a few rows a frame.
- **Q99. Frames' times.** *On Tetera's clock at arrival, less the mode's readout,* marked as estimated. The camera has none of its own.
- **Q100. The clock source (R11).** *Tetera's monotonic clock, as before.* A frame's time is the host's either way.
- **Q101. The SDK's binning.** *Not used:* it sums on the CPU and changes the range. The sensor's own modes 1 and 2 are the fast ones.
- **Q102. Recorded sessions.** *Calls and answers only; no pixels.* No Tucsen image enters the repository (ADR-0002).
- **Q103. When USB/IP falls short.** *If mode 0 at 16 bits, or any mode at 8 bits, runs below 95% of Windows' rate, or mode 0 at 16 bits drops a frame in 10 minutes,* the agent stops and asks the owner about the bridge.
- **Q104. The dark, with a light set by hand.** *The wizard asks, and checks the frames' mean* before keeping them.
- **Q105. The checkerboard's pitch.** *Asked for in the wizard,* from the slide's label; the routine refuses a grid whose two periods disagree.
- **Q106. The GPU's clock.** *Reported, not changed:* Windows' power settings are the owner's.
- **Q107. Steadying by default.** *On, with a switch in the live view* (the owner, 2026-12-21). The raw view is a click away.
- **Q108. How far.** *Steady, then straight* (the owner, 2026-12-21): the shaking stopped at once, the reference's own ripple taken away once the vibration's phase is learnt.
- **Q109. Where.** *The live view, and captures when asked, in two phases* (the owner, 2026-12-21): P5.06c and P5.06d.
- **Q110. Where the steadier runs.** *On the CPU, after the ISP, on the preview's image:* a few milliseconds a frame, measured; the GPU only if not.
- **Q111. What a client is told.** *The measurement in the frame's header,* grown to 112 bytes, which readers of the shorter headers ignore.
- **Q112. A straightened capture's raw.** *Kept beside it* (the owner, 2026-12-29), a dataset of its own: moving rows interpolates, so it can't be undone exactly. Its disk is about twice a plain capture's.
