# Milestone 2 phase specifications

| | |
|---|---|
| Status | **Approved by the owner**, 2026-11-30, with every answer it assumed to Q53–Q62 |
| Covers | Every phase of Milestone 2, extensions: P2.00 and P2.01a–P2.08b; P2.01c, P2.02b, P2.03c, P2.04b, P2.04d, P2.06a′, P2.06a″, P2.06b′, P2.07a′, P2.07a″, P2.07b′ and P2.08a′ from the splits of P2.01b, P2.02a, P2.03b, P2.04a, P2.04c, P2.06a, P2.06a′, P2.06b, P2.07a, P2.07b and P2.08a, 2026-12-01 to 03 |
| Companion | [The implementation plan](../implementation-plan.md): its [§6.12](../implementation-plan.md#612-extensions) gives the design, its [§9](../implementation-plan.md#milestone-2-extensions) the overview, its [§7](../implementation-plan.md#7-how-phases-work) the delivery rules, its [§8](../implementation-plan.md#8-local-ci-gates) the gates |
| Inputs | M1 as merged (`d2f28f3`); [M1's retrospective](../m1/retrospective.md), what M2 inherits and how estimates went; OScope's documents on its packages, Rust ABI and Python runtime (its ADRs 0018–0020 and the notes of its P24–P27), read for their ideas under ADR-0002 |

## How to read a spec

As [M1's](../m1/phases.md#how-to-read-a-spec). Each phase has a header table (crates, what it depends on, ADRs, gates, its **first estimate**), then its goal, scope and what is out of it, how to try it, when it is done, its tests and what is broken on purpose, and the questions it assumes an answer to.

**Estimates.**

- A first estimate is in five parts, in hand-written lines: code, tests, examples, docs-as-code and glue. Doc comments and blank lines count. Markdown docs don't. Python counts as code, tests or examples, as Rust does.
- **M1's lessons are in these figures:** tests at about the code's size, more where a phase detects or supervises; about 80 lines for each unsafe boundary with its checks; and the ×1.3 that M1's second estimates needed (M1 came to ×1.35 in all). Each spec gives its figure at ×1.3, and **no figure at ×1.3 is over 2,000.**
- Before a phase's code, its second estimate goes into the plan's change log, in a commit of its own. Over 2,000 goes to the owner.

**What every phase does,** as in M1 (plan §7): tests; examples with a README and a `--smoke` mode; notes from [the template](../m1/notes/template.md), in `docs/m2/notes/`; a manual-test entry in `docs/m2/manual-tests.md`; new ADRs, *Accepted*; the phase's status in [the notes' index](notes/README.md); G1 before the pull request, G1c when the change reaches CUDA code, **G1p when it reaches Python** (plan §8), and G2 when the lock file or the gate's own code changes.

**What M2 builds on.** No extension hooks exist in M1's code; the layer table in `xtask/src/layering.rs` already places the three new crates (`tetera-shm` at L1, `tetera-ext` and `tetera-ext-sdk` at L3) and allows them unsafe code. M2 has to change these parts of M1:

- **the pipeline's descriptors and registry** hold `&'static str` (`Descriptor`, `PortSpec`, the registry's keys), and two places each build their own stock registry (the `pipeline` Thing and the preview pipeline). Nodes loaded at run time need owned names and one registry, shared (P2.03a);
- **kernels** load only from `'static` sources (`KernelSource`); an extension's come as bytes (P2.03b);
- **workflows** are free functions, each wrapped by its own Thing; there is no workflow trait (P2.06a);
- **results** are OME-Zarr datasets with per-frame values; there is no artifact apart from them (P2.07a);
- **the status** has no extensions subsystem (P2.01c), and reads a camera fault while a job holds the camera (P2.00).

**Python's GPU** stays out of M2 (Q32): Python nodes run on the CPU, so the CUDA IPC handle P1.04a probed isn't needed until a later milestone asks for it.

## Summary

| ID | Phase | Depends on | First estimate | ×1.3 | Gates |
|---|---|---|---|---|---|
| [P2.00](#p200-the-status-while-a-job-holds-the-camera) | The status while a job holds the camera | P1.21 | 420 | 550 | G1 |
| [P2.01a](#p201a-packages-the-manifest-and-the-reader) | Packages: the manifest and the reader | P2.00 | 1,250 | 1,630 | G1, G2 |
| [P2.01b](#p201b-installed-extensions) | Installed extensions | P2.01a | 1,350 | 1,760 | G1 |
| [P2.01c](#p201c-the-extensions-thing) | The `extensions` Thing | P2.01b | 910 | 1,180 | G1 |
| [P2.02a](#p202a-the-c-abi-the-loader-and-the-description) | The C ABI, the loader and the description | P2.01c | 1,380 | 1,790 | G1 |
| [P2.02b](#p202b-calls-across-the-boundary-values-and-outputs) | Calls across the boundary: values and outputs | P2.02a | 1,070 | 1,390 | G1 |
| [P2.02c](#p202c-the-sdks-node-trait-and-ext-invert) | The SDK's node trait, and `ext-invert` | P2.02b | 1,360 | 1,770 | G1 |
| [P2.03a](#p203a-extension-nodes-in-the-registry-and-in-recipes) | Extension nodes in the registry and in recipes | P2.02c | 1,350 | 1,760 | G1 |
| [P2.03b](#p203b-the-gpu-through-the-hosts-table) | The GPU through the host's table | P2.03a | 1,440 | 1,870 | G1, G1c |
| [P2.03c](#p203c-extension-nodes-on-the-gpu) | Extension nodes on the GPU | P2.03b | 740 | 960 | G1, G1c |
| [P2.04a](#p204a-shared-memory-and-the-gates-python-step) | Shared memory, and the gate's Python step | P2.03c | 1,280 | 1,660 | G1, G1p, G2 |
| [P2.04b](#p204b-the-workers-protocol) | The worker's protocol | P2.04a | 1,450 | 1,890 | G1, G1p |
| [P2.04c](#p204c-python-nodes-and-the-worker) | Python nodes and the worker | P2.04b | 1,205 | 1,570 | G1, G1p |
| [P2.04d](#p204d-environments-at-install) | Environments at install | P2.04c | 1,110 | 1,440 | G1, G1p |
| [P2.04e](#p204e-the-workers-supervision) | The worker's supervision | P2.04d | 1,040 | 1,350 | G1, G1p |
| [P2.05](#p205-python-nodes-in-recipes) | Python nodes in recipes | P2.04e | 1,150 | 1,500 | G1, G1p |
| [P2.06a](#p206a-workflow-extensions-in-rust) | Workflow extensions in Rust | P2.05 | 1,510 | 1,960 | G1 |
| [P2.06a′](#p206a-the-instrument-for-workflows) | The instrument for workflows | P2.06a | 1,240 | 1,610 | G1, G2 |
| [P2.06a″](#p206a-the-workflows-thing-and-ext-spiral-scan) | The `workflows` Thing, and `ext-spiral-scan` | P2.06a′ | 1,180 | 1,530 | G1, G2 |
| [P2.06b](#p206b-workflow-extensions-in-python) | Workflow extensions in Python | P2.06a″ | 1,460 | 1,900 | G1, G1p |
| [P2.06b′](#p206b-python-workflows-looked-after) | Python workflows looked after | P2.06b | 810 | 1,050 | G1, G1p |
| [P2.07a](#p207a-artifacts) | Artifacts | P2.06b′ | 1,520 | 1,980 | G1 |
| [P2.07a′](#p207a-artifacts-from-rust-extensions) | Artifacts from Rust extensions | P2.07a | 1,415 | 1,840 | G1, G2 |
| [P2.07a″](#p207a-artifacts-from-python-extensions) | Artifacts from Python extensions | P2.07a′ | 1,410 | 1,830 | G1, G1p |
| [P2.07b](#p207b-ui-panels-as-data) | UI panels as data | P2.07a″ | 1,150 | 1,500 | G1, G1p |
| [P2.07b′](#p207b-a-panels-actions) | A panel's actions, and `ext-regions` | P2.07b | 1,080 | 1,400 | G1, G1p, G2 |
| [P2.08a](#p208a-the-developer-kit) | The developer kit: new and pack | P2.07b′ | 1,310 | 1,700 | G1, G1p, G2 |
| [P2.08a′](#p208a-the-developer-kits-install-and-the-guide) | The developer kit: install, and the guide | P2.08a | 720 | 940 | G1, G1p, G2 |
| [P2.08b](#p208b-milestone-2-close) | Milestone 2 close | all | 900 | 1,170 | G3 |

**In all:** 29 phases, about **30,700 lines** by first estimates, P2.01c, P2.02b, P2.03c, P2.04b, P2.04d, P2.06a′, P2.06a″, P2.06b′, P2.07a′, P2.07a″, P2.07b′ and P2.08a′ from the splits of P2.01b, P2.02a, P2.03b, P2.04a, P2.04c, P2.06a, P2.06a′, P2.06b, P2.07a, P2.07b and P2.08a, about 39,900 at ×1.3. The plan's eight are split along their seams before they start (Q53): M1's 21 phases became 49, most split when their second estimates passed the cap. P2.00 is new: M1's retrospective found the status's false faults (Q54).

- **Over 2,000 at ×1.3:** none.
- **Over the 1,500 target, first estimate:** P2.06a, split before its code, 2026-12-03.
- **ADRs:** 0025 (P2.01a), 0026 (P2.02a), 0027 (P2.03b), 0028 (P2.04a), 0029 (P2.06a), 0030 (P2.07a).
- **No checkpoint** is planned in M2. Its close has the milestone's demo, which the owner runs (P2.08b).

**The questions this draft asked,** Q53–Q62, are in [plan §14](../implementation-plan.md#e-extensions) and gathered at the [end](#questions-for-the-owner). The owner approved every answer it assumed on 2026-11-30.

---

## P2.00: The status while a job holds the camera

| | |
|---|---|
| Crates | `tetera-api` |
| Depends on | P1.21 |
| ADRs | — |
| Gates | G1 |
| First estimate | code 140 (what holds the camera, read from the jobs 60; the camera's rule told 50; the reason given 30) · tests 200 · examples 30 · docs-as-code 20 · glue 30 = **420** (550 at ×1.3) |
| Second estimate | code 180 (the hold: the hardware jobs running, the camera's rule told, its watch begun again when a hold ends, 80; the soak's watch of the status, a Fault failing it, 100) · tests 260 · examples 40 · docs-as-code 20 · glue 10 = **510** (660 at ×1.3), on 2026-11-30. The crates add `xtask`, for the soak |

**Goal.** No Fault while a job holds the camera between frames.

**Scope.**

- **The camera's health** (P1.20a's rule: "streaming, but no frame for 2 s") knows when a hardware job holds the camera: a capture, a batch's acquisition, a scan, autofocus. While one does, a gap between frames is the job's, and the camera reads OK with the reason "held by job <name>".
- **A real stall still shows:** a job that holds the camera and gets no frame for longer than its own longest wait (the snap's time-out) reads a Fault, as before. *At the second estimate:* the job finds it, not the status. A paused scan holds the camera without a frame as long as its user likes, so no wait is safe for the status; and a job's frames go to its own sink, which the camera Thing doesn't count. A job whose snap times out fails, which the jobs subsystem shows, and the live view started again after it reads the camera's Fault, as before.

**Out of scope.** The other subsystems' rules; WSL's clock drift (R11, M5).

**Try it.** `system`'s status part, with a scan running: no Fault.

**Done when.** A one-hour soak (`cargo xtask soak --hours 1`) reads no camera Fault under its captures, batches and z-scans. P1.21 read 59 in its first 9 minutes.

**Tests.** The rule with a hardware job running, and without; a stall under a job past the snap's time-out. **Broken on purpose:** the rule told nothing of the jobs; the soak's count of Faults must catch it.

**Open questions.** Q54 (answered: its own phase, first).

---

## P2.01a: Packages: the manifest and the reader

| | |
|---|---|
| Crates | **`tetera-ext`** (new, L3) |
| Depends on | P2.00 |
| ADRs | 0025 extension packages |
| Gates | G1; G2 (the lock file) |
| First estimate | code 560 (the manifest and its checks 230; the reader, guarded 200; the package's SHA-256 and its versions 60; a writer for tests and `pack` 70) · tests 520 · examples 100 · docs-as-code 40 · glue 30 = **1,250** (1,630 at ×1.3) |
| Second estimate | code 680 (the manifest and its checks 270, read in two steps so that a newer API's fields are its range's to refuse; the reader, guarded, each entry unpacked through a limit before anything is written, 230; the platform, from the library's ELF header, 50; the package's SHA-256 and its versions 50; a writer 80) · tests 580 (the hostile packages written by hand, byte by byte, 120) · examples 110 · docs-as-code 40 · glue 40 = **1,450** (1,890 at ×1.3), on 2026-12-01 |

**Goal.** Read a `.tetx` and know whether this Tetera can take it, before anything is written.

**Scope.**

- **The manifest,** `manifest.toml` at the package's root:
  - `id` (reverse DNS, lower case, at most 100 characters), `name`, `publisher`, `version` (semver 2.0), `license` (an SPDX expression, shown, not checked: an extension's licence is its author's), `description`;
  - `extension-api`: a semver range of **the extension API**, versioned apart from Tetera, 1.0.0 from M2;
  - `kind`: `rust` or `python`;
  - `[provides]`: `nodes`, `workflows` and `panels`, dotted names, each once, at least one in all;
  - `permissions`: `gpu` and `instrument`, which the host lends only to an extension that names them (Q60);
  - `[rust] library`: the path of its Linux x86_64 `.so` (WSL only, ADR-0003);
  - `[python]`: `requires-python`, `entry` (a module's dotted name), and its `uv.lock`;
  - unknown fields refused, so a typo is caught; every path it names must be in the package.
- **The reader,** guarded: at most 10,000 entries and 4 GiB unpacked; relative `/`-separated names, without `..`, empty parts, control characters, or two names that differ only in case; no symbolic links or encrypted entries; an entry that unpacks to more than it says, or fails its checksum, refused. Through the `zip` crate, deflate only (Q57).
- **Compatibility:** the extension API's range checked first, since a manifest from a newer API may have fields this one lacks; then the platform for a Rust package.
- **The package's SHA-256,** through `tetera-core`'s digest, so that the same package installed twice is the same.
- **A writer** of packages, for the tests, the examples and `cargo xtask ext pack` (P2.08a).

**Out of scope.** Installing (P2.01b); loading code (P2.02a, P2.04c); signatures (Q34: trusted and unsigned in v1).

**Try it.** `tetx` (`tetera-ext`): writes a package in memory, reads its manifest, and shows a hostile package refused, with why.

**Done when.** Every hostile package of the tests is refused before a byte is written, each with its reason.

**Tests.** A manifest's every field, and the unknown one; the API's range against this one, and a newer manifest; each guard on its own hostile package (traversal, absolute path, a link, a bomb that says less than it unpacks, a bad checksum, duplicate names, too many entries); the same package's SHA-256 twice. **Broken on purpose:** the traversal guard and the size guard, each removed in turn.

**Open questions.** Q34 (answered: trusted, unsigned), Q57 (answered: the `zip` crate, deflate only), Q60 (answered: permissions declared, and lent only as declared).

---

## P2.01b: Installed extensions

| | |
|---|---|
| Crates | `tetera-ext` |
| Depends on | P2.01a |
| ADRs | 0025 (its lifecycle) |
| Gates | G1 |
| First estimate | as P2.01b with the Thing: code 660 (the folder and each extension's state 170; install, enable, disable and remove 170; the plan of what loads at a start 110; the `extensions` Thing and the upload route 170; the status's extensions subsystem 40) · tests 600 · examples 140 · docs-as-code 40 · glue 40 = **1,480** (1,920 at ×1.3) |
| Second estimate | code 580 (the folder, each extension's state and its writes 150; installing, a package unpacked into a fresh folder and renamed, the conflict, nothing half-done 200; enable, disable, remove and the list 80; the load plan at a start, removals and leftovers cleared, each manifest read again, and what waits for a restart 150) · tests 600 · examples 130 · docs-as-code 30 · glue 10 = **1,350** (1,760 at ×1.3), on 2026-12-01. The agent split P2.01b (second estimate 2,260, 2,940 at ×1.3) under the owner's standing approval: the Thing, the upload route and the status went to P2.01c. P2.01a came to ×1.54 its second estimate |

**Goal.** Install, enable, disable and remove packages in the data root, and know what a start will load.

**Scope.**

- **On disk,** in the data root: `extensions/.incoming/` (packages arriving, emptied at each start), and `extensions/<id>/state.json` (the version installed, its SHA-256, enabled or not, removal asked) beside `extensions/<id>/<version>/`, the package unpacked. State is written beside its file, then renamed over it.
- **The lifecycle,** each change applied **at the next start** (Q55), since teta-wot fixes its Things when the server is built and a native library can't be unloaded safely:
  - installing checks the package (P2.01a) and unpacks it into a fresh folder of its version; a new extension is enabled; the same package again changes nothing; the same ID and version from another package is refused;
  - enabling, disabling and removing change the state; a start acts on it;
  - nothing half-done survives a failure, nor a crash: a start clears what one left.
- **The load plan,** at each start: which version of each extension loads, and why any doesn't; and what waits for the next start.

**Out of scope.** The Thing, the upload route and the status (P2.01c); loading code (P2.02a on); upgrading a running extension without a restart.

**Try it.** `installed` (`tetera-ext`): packages installed in a scratch data root, a start, a newer version, one disabled, one removed, and the load plan after each start.

**Done when.** A package installs, is planned to load at the next start, and is gone after a removal and a start; a failure part-way leaves nothing.

**Tests.** Each change, and each across a start; the same package twice; a conflict; a failure part-way, leaving nothing; a crash's leftovers cleared; the incoming folder emptied. **Broken on purpose:** the rename of `state.json` (a test must find a torn state refused, not half-read), and the load plan's check of a removal asked.

**Open questions.** Q55 (answered: at the next start).

---

## P2.01c: The `extensions` Thing

| | |
|---|---|
| Crates | `tetera-api`, `tetera-server` |
| Depends on | P2.01b |
| ADRs | — |
| Gates | G1 |
| First estimate | from P2.01b's split: code 330 (the `extensions` Thing 150; the upload route, streamed into the incoming folder under a limit, 90; the status's extensions subsystem 40; the server's wiring 50) · tests 380 · examples 150 · docs-as-code 30 · glue 20 = **910** (1,180 at ×1.3); its own second estimate comes before its code |
| Second estimate | code 340 (the `extensions` Thing and its views, with JSON schemas, 170; the upload route, streamed into the incoming folder under a limit, each failure its HTTP status, 110; the status's extensions subsystem 30; the server's wiring 30) · tests 420 · examples 170 · docs-as-code 30 · glue 20 = **980** (1,270 at ×1.3), on 2026-12-01 |

**Goal.** Install, enable, disable and remove packages over HTTP.

**Scope.**

- **The `extensions` Thing:** the installed extensions and their state, the load plan, and what waits for a restart; `enable`, `disable` and `remove` actions. The restart is `power`'s (P1.20c).
- **`POST /extensions/packages`** takes a package's bytes, streamed into the incoming folder under a limit, and installs it; a refusal is the client's error, with its guard and why.
- **The status's extensions subsystem:** OK, or Degraded with each extension that failed to load, and why.

**Out of scope.** Loading code (P2.02a on).

**Try it.** `extensions` (`tetera-api`): a package installed with `curl`, the server started again, and the extension listed as planned to load.

**Done when.** A package installs over HTTP, is planned to load at the next start, and is gone after a removal and a start.

**Tests.** The Thing over HTTP; an upload, a hostile one refused with its reason, one past the limit; the status Degraded by an extension that can't load. **Broken on purpose:** the upload's limit.

**Open questions.** None.

---

## P2.02a: The C ABI, the loader and the description

| | |
|---|---|
| Crates | **`tetera-ext-sdk`** (new, L3), `tetera-ext`, `extensions/samples/rust/ext-hello` (new) |
| Depends on | P2.01c |
| ADRs | 0026 the Rust extension ABI |
| Gates | G1 |
| First estimate | as P2.02a whole: code 660 (the ABI's tables, values and statuses 230; the host's table 150; the loader and its checks 180; panics caught both ways 100) · tests 500 · examples 160 · docs-as-code 50 · glue 50 = **1,420** (1,850 at ×1.3) |
| Second estimate | code 670 (ABI 1's tables, values and statuses, whole, 230; the host's table and its context: `describe`, `log`, `fail`, each guarded against a panic, 100; the loader: the library, its symbol, its version, its description against its manifest, the load plan told, 180; the SDK's glue, so that an extension builds without unsafe code: an `Extension` trait, `export!`, panics caught, the host's table wrapped, 160) · tests 480 (the layouts pinned; fixture libraries built by cargo once a run) · examples 130 · docs-as-code 50 · glue 50 = **1,380** (1,790 at ×1.3), on 2026-12-01. The agent split P2.02a (second estimate 1,890 whole, 2,460 at ×1.3) under the owner's standing approval: calls, values and outputs went to P2.02b, and the SDK's node trait, P2.02b as specified, became P2.02c. Every crate outside the five allowed unsafe code takes the workspace's lints, so a sample extension needs the SDK's glue from the start |

**Goal.** Load a Rust extension's library, check it, and read its description, safely across a C boundary.

**Scope.**

- **The boundary is C,** in `tetera-ext-sdk`'s `abi` module, **ABI 1,** laid out whole now, its layouts pinned:
  - one exported function, `tetera_extension`, gives the extension's table, which lives as long as the library;
  - **the extension's table:** its ABI version first, then `describe`, `prepare` (a node's parameters into a step, which may keep state, as the pipeline's steps do), `run` (a step on its inputs) and `release`;
  - **the host's table,** lent to every call: its version, then `describe` (takes the description, as JSON), `output` (makes an output's buffer), `fail` (takes why a call failed) and `log` (into the server's log, with the extension's ID);
  - **values,** the pipeline's on the CPU: raw mosaics with their Bayer phase, images of `u8`, `u16` and `f32` with 1, 3 or 4 channels and a row stride, scalars and tables; text as a pointer and a length;
  - **statuses:** OK, FAILED, PANICKED.
- **Ownership:** the host owns every buffer; text is borrowed both ways; nothing is freed across the boundary.
- **Panics** are caught on both sides of every call; a panic becomes the call's error. Extensions must build with `panic = "unwind"`.
- **The ABI's version:** every table starts with it, and the host loads only its own. ABI 1 grows in place until M2's close, then is frozen (Q56). A test pins every layout: sizes, alignments, offsets.
- **The loader** (`tetera-ext`, with `libloading`): at each start, each Rust extension the load plan loads: its version first, then its description, whose names must be exactly its manifest's `provides`. A library that fails says why, in the load plan and the status, until another version is installed. **Libraries are never unloaded.**
- **The SDK's glue,** so that an extension's crate builds without unsafe code, as every crate outside the five allowed it must: an `Extension` trait (its description), and `export!`, which expands into the table and `tetera_extension`, every call guarded against a panic. Its safe node trait is P2.02c's.

**Out of scope.** Calls with values and outputs (P2.02b); the SDK's node trait (P2.02c); nodes in the registry (P2.03a); the GPU (P2.03b).

**Try it.** `ext-hello`, a sample whose library only describes itself, loaded by `loader` (`tetera-ext`), which prints its description.

**Done when.** A sample library loads and describes itself; a wrong version, a missing symbol, a description its manifest doesn't name and a panic each give their error, and the server goes on.

**Tests.** The layouts pinned; a library of another version, one without the symbol, one whose description names what its manifest doesn't; a panic in the extension's `describe` and in the host's. The tests build the sample and fixture libraries with cargo once a run. **Broken on purpose:** the version check (a test loads a library of another version and must see it refused), and the panic guard on the host's side.

**Open questions.** Q29 (answered: in-process `cdylib`s), Q56 (answered: ABI 1 grows until M2's close), Q61 (answered: samples in `extensions/samples/`).

---

## P2.02b: Calls across the boundary: values and outputs

| | |
|---|---|
| Crates | `tetera-ext`, `tetera-ext-sdk` |
| Depends on | P2.02a |
| ADRs | 0026 (calls) |
| Gates | G1 |
| First estimate | from P2.02a's split: code 450 (the host's calls: `prepare`, `run` and `release`, a step's handle, inputs lent, 150; `output`, each made once, of the size it says, kept by the host, 80; panics in a run caught both sides 40; the SDK's steps, its inputs read as slices and its outputs written, 180) · tests 450 · examples 120 · docs-as-code 30 · glue 20 = **1,070** (1,390 at ×1.3); its own second estimate comes before its code |
| Second estimate | code 650 (the host's calls: a step's handle, `prepare`, `run` and `release` once, inputs lent, outputs gathered in order, 170; the host's `output`, each made once, its size checked, its buffer the host's, 110; the host's owned values 50; the SDK's `Step` and its glue 90; its inputs read through checked views, rows and stride, 120; its outputs written the same way 110) · tests 700 (a fixture whose nodes copy each kind of value, make an output twice, or of the wrong size, leave one out, fail and panic, 120) · examples 100 · docs-as-code 40 · glue 30 = **1,520** (1,980 at ×1.3), on 2026-12-01. P2.02a came to ×1.42 its second estimate; this one keeps under the cap by a fixture of several nodes rather than one a case |

**Goal.** Run an extension's step on values, across the boundary, its outputs the host's.

**Scope.**

- **The host's calls:** `prepare` gives a step, `run` runs it on inputs lent for the call, `release` drops it, once.
- **Outputs:** made by the host through `output`, each index once and of the size its value says, filled by the extension, and kept by the host. Inputs are lent for a call and never written.
- **Panics in a step,** caught on both sides; a step's error is its call's, not the server's.
- **The SDK's steps:** inputs read as typed slices, with their rows and stride; outputs written the same way; `fail` with why.
- **`ext-hello`** gains a node that counts what it is given, so a call runs end to end.

**Out of scope.** The SDK's node trait, parameters' schemas and `run_in_memory` (P2.02c).

**Try it.** `loader` (`tetera-ext`): `ext-hello`'s step run on an image, its output read back.

**Done when.** A step runs on each kind of value, its outputs read back exactly; an output made twice, one of the wrong size, and a panic in a step each give their error, and the server goes on.

**Tests.** Each kind of value both ways; an output made twice, or of the wrong size, or not made; a panic in the extension's `run` and in the host's `output`; a step released once. **Broken on purpose:** the check of an output made twice.

**Open questions.** None beyond P2.02a's.

---

## P2.02c: The SDK's node trait, and `ext-invert`

| | |
|---|---|
| Crates | `tetera-ext-sdk`, `extensions/samples/rust/ext-invert` (new) |
| Depends on | P2.02b |
| ADRs | 0026 (the SDK) |
| Gates | G1 |
| First estimate | code 600 (the node trait and its values 220; `export!` and its glue 200; parameters and their schema 120; running a node without Tetera 60) · tests 500 · examples 180 · docs-as-code 40 · glue 40 = **1,360** (1,770 at ×1.3), as P2.02b before P2.02a's split; its own second estimate comes before its code |
| Second estimate | code 520 (`Node`, its descriptor and ports, in the pipeline's JSON, 160; the nodes as an extension, and `export!(nodes: […])`, 110; parameters through serde and their schema 50; an in-memory host and `run_in_memory` 160; the SDK's check of the host's version 20) · tests 550 · examples 150 · docs-as-code 50 · glue 40 = **1,310** (1,700 at ×1.3), on 2026-12-01. The host's values, `Data`, move from `tetera-ext` to the SDK, so that `run_in_memory` needs no Tetera: about 280 lines moved, not written, and not counted here. The fix of `tetera-sim`'s stage-test helper, whose race failed P2.02b's G1, comes with it |

**Goal.** Write a node extension in safe Rust.

**Scope.**

- **`Node`,** in safe Rust: its descriptor (an ID, ports, a parameter type that derives `JsonSchema`, as the pipeline's stock nodes do) and `prepare`, giving a step with `run(inputs, outputs)`.
- **`export!(nodes…)`** expands into the table and `tetera_extension`, on P2.02a's glue. The glue's unsafe code is in the SDK, and the attribute an export needs comes from a macro of the SDK's, so that an extension's crate builds under `#![forbid(unsafe_code)]`.
- **Parameters** are the extension's to read, from JSON, through serde: the host passes them as the recipe gives them. The schema describes them to the catalogue and, in M4, to forms.
- **`run_in_memory`:** a node run without Tetera, for its author's tests.
- **The SDK checks the host's version** too, and refuses to run under another.
- **`ext-invert`:** an image's samples inverted, `u8`, `u16` or `f32`, the first sample extension, packed as a `.tetx`.

**Out of scope.** Workflows (P2.06a); the GPU (P2.03b).

**Try it.** `ext-invert`'s README: its tests through `run_in_memory`, then its package loaded by `loader`, a frame inverted through the host's table.

**Done when.** `ext-invert` builds under `forbid(unsafe_code)`, passes its own tests without Tetera, and inverts a frame through the loader.

**Tests.** The trait through `run_in_memory`; `export!`'s table loaded by the host; parameters that don't parse, as the step's error; a node that panics; ABI compatibility: a library built against the SDK's ABI 1 tables, read by the host's. **Broken on purpose:** the SDK's version check of the host.

**Open questions.** None beyond P2.02a's.

---

## P2.03a: Extension nodes in the registry and in recipes

| | |
|---|---|
| Crates | `tetera-pipeline`, `tetera-ext`, `tetera-acquire`, `tetera-api`, `tetera-server` |
| Depends on | P2.02c |
| ADRs | — (ADR-0012 amended: names owned, one registry) |
| Gates | G1 |
| First estimate | code 600 (descriptors and the registry with owned names 150; one registry, built at the start and shared 100; the node adapter 200; the catalogue's extension and the checks 80; the server's wiring 70) · tests 500 · examples 170 · docs-as-code 40 · glue 40 = **1,350** (1,760 at ×1.3) |
| Second estimate | code 620 (owned names in descriptors, ports and the registry, read back from JSON, 100; the extension and version that give a node, in its descriptor and the catalogue, 30; the node adapter: its descriptor read from the extension's description, the pipeline's values to and from the host's, its steps, 260; the nodes registered at the start, each checked, an extension refused whole, 100; one registry built by the server and given to the `pipeline` Thing, its batches and the preview, 130) · tests 550 · examples 200 · docs-as-code 40 · glue 30 = **1,440** (1,870 at ×1.3), on 2026-12-02. The pipeline already moves a value to the host, and counts the copy, for a step whose node runs on the CPU alone, so the adapter converts host values only |

**Goal.** An extension's nodes in any recipe, live or batch, beside the stock nodes.

**Scope.**

- **Owned names:** `Descriptor`, `PortSpec` and the registry's keys take names made at run time; stock nodes keep their `static` ones.
- **One registry,** built at the start from the stock nodes and the loaded extensions', given to the `pipeline` Thing and the preview pipeline, which today each build their own.
- **The node adapter:** an extension's node as a pipeline node, its steps calling the ABI. CPU only: a value on the GPU is copied to the host at its input, as the plan counts copies today.
- **The checks at the start:** each node's descriptor as the registry checks stock nodes; no stock node's ID; exactly the manifest's `provides.nodes`. An extension that fails isn't loaded at all.
- **The catalogue** says which extension, and which version, gives each node. A recipe naming a node no extension gives is refused when it is checked, naming the node.
- **A step's error** fails its recipe's frame or job, not the server.

**Out of scope.** GPU nodes (P2.03b); Python nodes (P2.05).

**Try it.** `ext-nodes` (`tetera-api`): `ext-invert` installed, the server started again, and a live recipe with it: the preview inverted in the browser; then a batch run on a dataset.

**Done when.** `ext-invert` runs in a live recipe and a batch, and the catalogue shows it with its extension.

**Tests.** The registry with extension nodes; a clash with a stock ID; a node the manifest doesn't name; a recipe with an extension node, live and batch; the copies at a CPU node after GPU ones; a node failing mid-run. **Broken on purpose:** the clash check, and the step's error kept from the server.

**Open questions.** None.

---

## P2.03b: The GPU through the host's table

| | |
|---|---|
| Crates | `tetera-compute`, `tetera-ext-sdk`, `tetera-ext`, `tetera-api`, `extensions/fixtures/ext-fixture-gpu` (new) |
| Depends on | P2.03a |
| ADRs | 0027 GPU access for extensions |
| Gates | G1, G1c |
| First estimate | as P2.03b whole: code 650 (the host's GPU functions: the context, the stream, buffers under a budget, modules from bytes, launches, 280; the SDK's safe wrappers 220; the adapter's device values 100; modules loaded from bytes in `tetera-compute` 50) · tests 560 · examples 210 · docs-as-code 40 · glue 40 = **1,500** (1,950 at ×1.3) |
| Second estimate | code 690 (ABI 1's GPU functions and a device buffer's handle, grown in place, 60; modules loaded from bytes in `tetera-compute` 40; the host's GPU functions: its context current on the calling thread, its stream, buffers allocated, copied and freed under an extensions budget, modules from bytes, launches with their arguments counted against the kernel's, the `gpu` permission, 300; each extension's GPU state, and the budget from the server, 70; the SDK's safe wrappers: a module, a function, a device buffer that frees itself, a launch, 220) · tests 560 (a fixture extension that runs its own kernel, written in PTX, on its own buffers) · examples 120 · docs-as-code 40 · glue 30 = **1,440** (1,870 at ×1.3), on 2026-12-02. The agent split P2.03b (second estimate 1,810 whole, 2,350 at ×1.3) under the owner's standing approval, which covers both halves: device values in the pipeline and `ext-invert` on the GPU went to P2.03c |

**Goal.** An extension uses the host's GPU, through the host's table, without linking CUDA.

**Scope.**

- **Through the host's table,** for an extension with the `gpu` permission (ABI 1, grown in place):
  - the host's CUDA context current on the calling thread, and the step's stream;
  - device buffers allocated, copied to and from, and freed, through an **extensions budget** beside the jobs' (`VramBudgets`, P1.04b);
  - its own kernels, loaded from its bytes (a fat binary, as ADR-0010 has Tetera's, or PTX), found by name, and launched on the step's stream, their arguments counted against the kernel's own.
- **No CUDA in the extension:** it calls the host's functions, and doesn't link the driver itself.
- **The SDK's safe wrappers:** a module, a function, a device buffer that frees itself, a launch with its grid and its arguments checked for count.
- **Without a GPU, or without the permission,** each GPU function refuses, with why.

**Out of scope.** Device values in the pipeline and `ext-invert` on the GPU (P2.03c); fusion with stock kernels; Python on the GPU (Q32).

**Try it.** `gpu` (`tetera-ext`): a fixture extension runs its own kernel on its own buffers through the host's table, and a buffer past its budget is refused.

**Done when.** An extension's kernel runs on the host's GPU through the SDK, and a budget overrun, a module that won't load, a launch with the wrong arguments and a call without the permission are each refused as an error.

**Tests** (`TETERA_CUDA=1`)**.** A kernel of the fixture's run, and its result read back; a buffer past the budget; a module that won't load; a launch with the wrong arguments; a step run from another thread; a GPU call from an extension without the permission. **Broken on purpose:** the budget check, and the permission check.

**Open questions.** Q32 (answered: Rust has the GPU in M2), Q60.

---

## P2.03c: Extension nodes on the GPU

| | |
|---|---|
| Crates | `tetera-ext-sdk`, `tetera-ext`, `tetera-pipeline`, `ext-invert` |
| Depends on | P2.03b |
| ADRs | 0027 (device values) |
| Gates | G1, G1c |
| First estimate | from P2.03b's split: code 290 (device values across the boundary: a frame on the device, its pointer, its pitch and its format, 90; the adapter's device values, and a node on the GPU in the registry, 100; backends: a node on the CPU, the GPU or both, and a GPU-only node unavailable without a GPU, saying why in the catalogue, 60; `ext-invert`'s kernel, built by its `build.rs` with nvcc, 40) · tests 280 · examples 120 · docs-as-code 30 · glue 20 = **740** (960 at ×1.3); its own second estimate comes before its code |

**Goal.** An extension's node runs on the host's GPU, its frames staying there.

**Scope.**

- **Its frames on the device,** each a device pointer, its pitch and its format, lent and made as the host's values are.
- **Backends:** a node says whether it runs on the CPU, the GPU or both. Without a GPU, a GPU-only node is unavailable, and says why in the catalogue.
- **`ext-invert` on the GPU:** its kernel built by its `build.rs` with nvcc, as `tetera-compute`'s are.

**Out of scope.** Fusion with stock kernels (P1.08c's fusion stays the stock nodes'); Python on the GPU (Q32).

**Try it.** `ext-nodes --gpu`: `ext-invert` in a live recipe on the GPU, with no copies to the host.

**Done when.** `ext-invert` on the GPU equals it on the CPU, in a live recipe without copies.

**Tests** (`TETERA_CUDA=1`)**.** The twin: `ext-invert` on the GPU against the CPU, exactly; the copies counted; a GPU-only node without a GPU. **Broken on purpose:** the pitch's check of a device value.

**Open questions.** None beyond P2.03b's.

---

## P2.04a: Shared memory, and the gate's Python step

| | |
|---|---|
| Crates | **`tetera-shm`** (new, L1), `python/tetera-ext` (new), `xtask` |
| Depends on | P2.03c |
| ADRs | 0028 the Python extension runtime (shared memory) |
| Gates | G1, G1p; G2 (the gate's Python step) |
| First estimate | as P2.04a whole, with P2.04b: code 560 (segments and their mapping 220; the messages and their framing 200; the Python side's reading of both 140) · tests 500 (Rust 350, pytest 150) · examples 100 · docs-as-code 40 · glue 60 (`pyproject.toml`, `uv.lock`, G1p's step) = **1,260** (1,640 at ×1.3) |
| Second estimate | code 500 (segments and their mapping 230; a segment as a NumPy array 110; G1p's steps, what reaches them, and a step that runs uv 160) · tests 460 (Rust 200, pytest 130, the gate 130) · examples 170 · docs-as-code 80 · glue 70 = **1,280** (1,660 at ×1.3) |

**Goal.** A frame shared between the server and a Python process, in memory both map.

**Scope.**

- **`tetera-shm`:** shared-memory segments the host makes and owns, named `tetera-<pid>-<n>`, mapped by both sides, the name unlinked when the host drops one; through `rustix`, already in the lock file. A segment holds a frame's samples; its shape and format travel in the message (P2.04b).
- **`python/tetera-ext`'s first part:** segments mapped as NumPy arrays sharing their memory, inputs read-only, through `mmap` (not `multiprocessing.shared_memory`, whose tracker unlinks segments it didn't make before Python 3.13). Its dependencies: NumPy, and pytest for its tests, locked by uv (Q58).
- **G1p:** `cargo xtask gate` runs the SDK's pytest suite and the Rust tests that need Python, with `TETERA_PYTHON=1`, in place of M1's placeholder. `cargo xtask doctor` needs uv.

**Out of scope.** The messages (P2.04b); starting and supervising workers, and environments (P2.04c, P2.04e).

**Try it.** `segment` (`tetera-shm`): a frame written to a segment, changed by a Python script, read back, and the time each copy takes.

**Done when.** A 20 MP frame goes to Python and back through segments unchanged, and its time is in the notes.

**Tests.** Segments made, mapped and dropped, the name gone; a copy past a segment's end; the frame across languages (`TETERA_PYTHON=1`); the Python side's own tests; the gate's steps, and what reaches them. **Broken on purpose:** a segment left mapped read-write as an input.

**Open questions.** Q58 (answered: NumPy and pytest).

---

## P2.04b: The worker's protocol

| | |
|---|---|
| Crates | `tetera-ext`, `python/tetera-ext` |
| Depends on | P2.04a |
| ADRs | 0028 (the protocol) |
| Gates | G1, G1p |
| First estimate | from P2.04a's split: code 640 (the messages and their values 240; their framing, the channel and its calls, the worker's descriptor 250; the Python side's 150) · tests 600 (Rust 400, pytest 200) · examples 150 · docs-as-code 40 · glue 20 = **1,450** (1,890 at ×1.3); its own second estimate comes before its code |
| Second estimate | code 710 · tests 620 · examples 120 · docs-as-code 40 · glue 10 = **1,500** (1,950 at ×1.3) |

**Goal.** Frames and messages between the server and a Python process, fast and safe.

**Scope.**

- **The protocol:** a socket pair, the worker's end as its file descriptor 3, its stdout and stderr kept for its log (Q59). Each message is a little-endian `u32` length, then UTF-8 JSON. Messages carry IDs, so that either side can ask (P2.06b's host calls): `hello` with the protocol's version, `ping`, `describe`, `run`, `output` (the worker asking for an output's segment), `done`, `error`.
- **Its values:** a step's inputs and outputs, each frame's shape and format with its segment's name, numbers and tables in the message.
- **`python/tetera-ext`:** the protocol's framing, its messages, and its values as NumPy arrays.

**Out of scope.** Starting and supervising workers (P2.04c, P2.04e); environments (P2.04c).

**Try it.** `shm` (`tetera-ext`): a frame sent to a Python script through the protocol, its output read back, and the time a round trip takes.

**Done when.** A 20 MP frame goes to Python and back through the protocol unchanged, and its time is in the notes.

**Tests.** A message's framing, and a truncated or oversized one; either side asking; a segment named that isn't one, or too small for its shape; the round trip across languages (`TETERA_PYTHON=1`); the Python side's own tests. **Broken on purpose:** the length check on a message (a test sends one past the limit).

**Open questions.** Q59 (answered: a socket pair).

---

## P2.04c: Python nodes and the worker

| | |
|---|---|
| Crates | `tetera-ext`, `python/tetera-ext` |
| Depends on | P2.04b |
| ADRs | 0028 (the worker) |
| Gates | G1, G1p |
| First estimate | as P2.04c whole, with P2.04d: code 540 (finding uv and making an environment at install 160; starting a worker and one call 170; `@node`, its schema from type hints, and the worker's loop 210) · tests 480 (Rust 300, pytest 180) · examples 180 · docs-as-code 40 · glue 40 = **1,280** (1,660 at ×1.3) |
| Second estimate | code 510 (a worker's process, its description checked, and a call 170; `@node` and its ports 150; the parameters' schema from type hints 110; the worker's loop 80) · tests 520 (Rust 250, pytest 270) · examples 110 · docs-as-code 50 · glue 15 = **1,205** (1,570 at ×1.3) |

**Goal.** A Python extension's node runs in its own worker.

**Scope.**

- **`tetera_ext`:** `@node(id, …)` declares a function as a node: its positional parameters are its inputs, as NumPy arrays; its keyword-only ones its parameters, their schema from type hints and defaults; it returns its outputs.
- **The worker:** `python -m tetera_ext.worker <entry>`, in the package's folder, one per extension, serving one call at a time.
- **In `tetera-ext`:** a worker started with a given Python, its nodes described, checked as a Rust extension's are, and run; its standard error kept in a file, its last lines in the error when it can't start.
- **The host's own `tetera_ext`** goes with the server, so the two sides always agree.

**Out of scope.** Environments and installing (P2.04d); restarts, time-outs and idle stops (P2.04e); nodes in recipes (P2.05).

**Try it.** `python-node` (`tetera-ext`): a Python node described, and a frame thresholded through its worker.

**Done when.** A function with `@node` describes itself to the server, and thresholds a frame.

**Tests** (`TETERA_PYTHON=1`)**.** A worker that starts, describes itself and runs; one whose module is missing or broken, as the error with its last lines; nodes other than its manifest provides; a node that raises, as the call's error with its traceback in the log; the decorator's schemas, and what it refuses (pytest). **Broken on purpose:** the check of its nodes against its manifest.

**Open questions.** None.

---

## P2.04d: Environments at install

| | |
|---|---|
| Crates | `tetera-ext`, `extensions/samples/python/ext-py-threshold` (new) |
| Depends on | P2.04c |
| ADRs | 0028 (environments) |
| Gates | G1, G1p |
| First estimate | from P2.04c's split: code 410 (finding uv 60; an environment made, online or from a wheelhouse, within a limit 190; its nodes kept, and read at a start 160) · tests 420 · examples 200 (with the sample) · docs-as-code 40 · glue 40 = **1,110** (1,440 at ×1.3); its own second estimate comes before its code |
| Second estimate | code 400 · tests 400 · examples 160 · docs-as-code 50 · glue 60 = **1,070** (1,390 at ×1.3) |

**Goal.** A Python extension installs with its own libraries.

**Scope.**

- **Environments, made at install:** in `<version>/.tetera/venv`, by uv, with the package's Python (`requires-python`), its `uv.lock` installed exactly (`uv sync --frozen`), online or from a wheelhouse. If a step fails, the install fails and leaves nothing.
- **Finding uv:** the configured path, `TETERA_UV`, `PATH`, then `~/.local/bin`. Without uv, installing a Python extension fails, saying so; Rust extensions are unaffected.
- **Its nodes, kept at install:** the worker started once to describe them, checked as a Rust extension's are, and kept in `.tetera/nodes.json`, so that a start doesn't run Python.
- **`ext-py-threshold`:** a grey image thresholded, the first Python sample, packed with its lock file.

**Out of scope.** Restarts, time-outs and idle stops (P2.04e); nodes in recipes (P2.05).

**Try it.** `python-node` (`tetera-ext`): `ext-py-threshold` installed into a data root, its environment made, and a frame thresholded through its worker.

**Done when.** `ext-py-threshold` installs, describes itself without Python at the next start, and thresholds a frame.

**Tests** (`TETERA_PYTHON=1`, uv's cache)**.** An environment made, and a failed one leaving nothing; uv not found; the nodes kept and read back; a call through the worker. **Broken on purpose:** the install's clean-up after a failed environment.

**Open questions.** Q58.

---

## P2.04e: The worker's supervision

| | |
|---|---|
| Crates | `tetera-ext`, `tetera-api`, `tetera-server`, `python/tetera-ext` |
| Depends on | P2.04d |
| ADRs | 0028 (supervision) |
| Gates | G1, G1p |
| First estimate | code 420 (start and ping time-outs, warm workers, idle stops 150; call time-outs and kills 100; restarts and a death mid-call 100; stderr into errors and the log, and the status 70) · tests 480 · examples 60 · docs-as-code 30 · glue 50 (the server's `[python]` settings) = **1,040** (1,350 at ×1.3) |
| Second estimate | code 510 · tests 620 · examples 90 · docs-as-code 50 · glue 25 = **1,295** (1,680 at ×1.3) |

**Goal.** A worker that crashes, hangs or misbehaves costs a call, never the server.

**Scope.**

- **Started on first use,** answering a ping within the start time-out (two minutes by default, as uv may be slow the first time); **kept warm** between calls; **stopped** after an idle time (five minutes).
- **A call's time-out** (two minutes by default, per node if its descriptor says): past it, the worker is killed, the call fails, and the next call starts another.
- **A worker found dead** before a call is started again; one that dies during a call fails that call, with the last lines of its stderr.
- **A protocol break** (a message that doesn't parse, an unknown reply) stops the worker.
- **The server's `[python]` settings:** uv's path, a wheelhouse, the time-outs.
- **The status:** each worker's state in the extensions subsystem; Degraded while one restarts too often (three times in a minute).
- **At the server's stop,** every worker is killed and its segments dropped.

- **A worker ends with its server,** even one killed while a node runs (found in P2.04c).

**Out of scope.** Pools of workers per extension.

**Try it.** `python-node --crash`: a sample that exits mid-call, the call's error, and the next call served by a new worker.

**Done when.** Each failure above costs only its call, and the status shows it.

**Tests** (`TETERA_PYTHON=1`)**.** A worker that hangs, crashes, exits mid-call, breaks the protocol, writes to stdout, and goes idle; the time-outs as options, so tests cross each in a second; the server's stop. **Broken on purpose:** the call's time-out, and the restart of a dead worker.

**Open questions.** None.

---

## P2.05: Python nodes in recipes

| | |
|---|---|
| Crates | `tetera-ext`, `tetera-pipeline`, `tetera-api` |
| Depends on | P2.04e |
| ADRs | — |
| Gates | G1, G1p |
| First estimate | code 460 (the Python node adapter 180; a worker's segments, reused 120; the registry and catalogue at the start 60; the costs measured 50; wiring 50) · tests 420 · examples 200 · docs-as-code 30 · glue 40 = **1,150** (1,500 at ×1.3) |
| Second estimate | code 355 · tests 430 · examples 200 · docs-as-code 35 · glue 15 = **1,035** (1,345 at ×1.3) |

**Goal.** Python and Rust nodes in one recipe, live and batch, with the cost of crossing known.

**Scope.**

- **The Python node adapter:** a Python extension's node as a pipeline node, its steps calling its worker. Its inputs come to the CPU first, as for CPU nodes.
- **Segments reused:** each worker keeps its segments between calls, grown when a frame needs more, so that a live recipe doesn't make one a frame.
- **The registry** takes Python nodes at the start, from the nodes kept at install, and the catalogue says so.
- **The cost measured:** the time a frame takes to cross to Python and back, apart from the node's own work, in the step's timings and a `perf:` line.
- **Live:** a Python node in a live recipe runs at the rate it can; the preview drops frames rather than queue them, as for any slow node.

**Out of scope.** Python on the GPU (Q32); several workers per extension.

**Try it.** `mixed-recipe` (`tetera-api`): a live recipe of stock nodes, `ext-invert` and `ext-py-threshold`, viewed in the browser, then the same in a batch, with the crossing's cost printed.

**Done when.** A mixed recipe runs live and in a batch, and the cost of a crossing is measured at 1920 × 1280 and at full frame.

**Tests** (`TETERA_PYTHON=1`)**.** A recipe of Rust and Python nodes, live and batch; segments reused across frames, and grown; a worker that dies under a live recipe, the frame's error and the next frame served. **Broken on purpose:** the reuse of segments (a test counts the segments a live run makes).

**Open questions.** Q32.

---

## P2.06a: Workflow extensions in Rust

| | |
|---|---|
| Crates | `tetera-ext-sdk`, `tetera-ext` |
| Depends on | P2.05 |
| ADRs | 0029 workflow extensions |
| Gates | G1 |
| First estimate | as P2.06a whole, with P2.06a′: code 720 (the instrument API, a trait in `tetera-ext` implemented in `tetera-workflows` over the HAL, the bus and the store, 260; its functions on the host's table 180; the SDK's workflow trait and `export!` 130; running as a job and cancelling 60; the `workflows` Thing 90) · tests 550 · examples 180 · docs-as-code 40 · glue 40 = **1,530** (1,990 at ×1.3) |
| Second estimate | code 840 (the calls and their answers, as data, 130; the SDK's instrument and its frames 170; the workflow trait and `export!` 120; the ABI and its glue 110; the host's function, its frames and the permission 110; checked, run, cancelled and timed 130; workflows registered 70) · tests 480 · examples 110 · docs-as-code 40 · glue 40 = **1,510** (1,960 at ×1.3) |

**Goal.** A Rust extension adds a workflow, and Tetera runs it, with the instrument lent to it by calls.

**Scope.**

- **The instrument's calls,** as data, the same for Rust and Python: the stage's position, a move and its wait; the objective and the light; the camera's settings and a frame snapped (raw, or through a recipe); autofocus, the stock one; a dataset made, frames added with their positions, and finished; progress; and whether the run is cancelled. In this phase they go to a trait that the tests implement.
- **Only for an extension with the `instrument` permission.**
- **The SDK's `Workflow`:** a descriptor (an ID, a summary, a parameter type with its schema) and `run(instrument, parameters)`, exported with the nodes. Parameters are checked before a run.
- **Cancelling** makes every instrument call return *cancelled*, and the workflow must return. One that doesn't within ten seconds is reported.

**Out of scope.** The real instrument (P2.06a′); the job and the `workflows` Thing (P2.06a″); Python workflows (P2.06b); extension workflows that add Things.

**Try it.** `workflow` (`tetera-ext`): a workflow described, its bad parameters refused, run on a pretend instrument, and cancelled.

**Done when.** A Rust extension's workflow runs, moves a pretend stage, reads a frame, and is cancelled.

**Tests.** Each instrument call through the ABI; a workflow without the permission; bad parameters; a workflow that ignores a cancel; a panic in a workflow, as its run's error; frames freed. **Broken on purpose:** the cancel's reach into the instrument calls, and the permission check.

**Open questions.** Q60, Q62 (answered: extension workflows only).

---

## P2.06a′: The instrument for workflows

| | |
|---|---|
| Crates | `tetera-workflows` |
| Depends on | P2.06a |
| ADRs | 0029 (the instrument) |
| Gates | G1, G2 (the lock file) |
| First estimate | with P2.06a″, from P2.06a's split: code 570 · tests 480 · examples 270 · docs-as-code 40 · glue 40 = **1,400** (1,820 at ×1.3) |
| Second estimate | code 510 (the calls 330; the camera switched and put back 60; the dataset 60; the run 60) · tests 520 · examples 170 · docs-as-code 35 · glue 5 = **1,240** (1,610 at ×1.3) |

**Goal.** A workflow's calls drive the real instrument.

**Scope.**

- **The instrument's calls,** over the HAL, the frame bus, the store and the recipes. The camera is switched for the first frame, and put back at the end.
- **A cancel** is heard in the middle of a move, a snap or an autofocus, and stops the stage.
- **A dataset that a run leaves open** is finished with the frames it has.

**Out of scope.** The job and the `workflows` Thing (P2.06a″); Python workflows (P2.06b).

**Try it.** `instrument` (`tetera-workflows`): the test extension's workflow, run and cancelled on the simulated instrument.

**Done when.** Each call works on the simulator, and a cancel stops a move and a snap within a second.

**Tests.** Each call on the simulator; a cancel mid-move and mid-snap; the camera put back after a run that fails. **Broken on purpose:** the cancel of a move, and the camera put back.

**Open questions.** None.

---

## P2.06a″: The `workflows` Thing, and `ext-spiral-scan`

| | |
|---|---|
| Crates | `tetera-api`, `extensions/samples/rust/ext-spiral-scan` (new) |
| Depends on | P2.06a′ |
| ADRs | — |
| Gates | G1, G2 (the lock file) |
| First estimate | code 240 (the Thing 140; running as a job 70; wiring 30) · tests 300 · examples 380 (with the sample) · docs-as-code 45 · glue 35 = **1,000** (1,300 at ×1.3) |
| Second estimate | code 430 (the Thing 130; running as a job 90; wiring 30; the sample 180) · tests 440 (over HTTP 340; the sample's 100) · examples 200 · docs-as-code 60 · glue 50 = **1,180** (1,530 at ×1.3) |

**Goal.** An extension's workflow is started over the web, and runs as a job.

**Scope.**

- **As a job:** a hardware job (P1.15a), one at a time with the other instrument jobs. A run that doesn't stop within ten seconds after a cancel is reported in the job's log.
- **The `workflows` Thing:** the extension workflows loaded, with their schemas, and `run(workflow, parameters)`, giving the job's ID. The stock workflows keep their own Things (Q62).
- **`ext-spiral-scan`:** frames captured along an Archimedean spiral from the stage's position, into a dataset.

**Out of scope.** Python workflows (P2.06b); a stock workflow's catalogue entry.

**Try it.** `workflows` (`tetera-api`): `ext-spiral-scan` run with `curl`, its progress followed, a dataset made; then a run cancelled half-way.

**Done when.** `ext-spiral-scan` makes its dataset, queued with the other hardware jobs, and a cancel stops it within a second.

**Tests.** The Thing over HTTP; a run queued after another job; bad parameters refused before the job; a run that ignores a cancel, in the job's log. **Broken on purpose:** the report of a run that ignores a cancel.

**Open questions.** None.

---

## P2.06b: Workflow extensions in Python

| | |
|---|---|
| Crates | `tetera-ext`, `python/tetera-ext`, `extensions/samples/python/ext-py-spiral-scan` (new) |
| Depends on | P2.06a″ |
| ADRs | 0029 (Python) |
| Gates | G1, G1p |
| First estimate | code 470 (the host answering a worker's instrument calls 200; `@workflow` and the instrument in Python 200; cancelling across 70) · tests 440 · examples 150 · docs-as-code 30 · glue 30 = **1,120** (1,460 at ×1.3), with P2.06b′'s |
| Second estimate | code 710 (the messages and the run in the host 240; its calls shared with Rust's 50; `@workflow` 100; the instrument in Python 210; the worker's loop 30; the sample 80) · tests 560 · examples 110 · docs-as-code 50 · glue 30 = **1,460** (1,900 at ×1.3) |

**Goal.** The same workflows, written in Python.

**Scope.**

- **A worker of its own for each run,** ended with the run. The nodes' worker stays free, so a run's frame can go through a recipe of the same extension's nodes.
- **The worker asks, the host answers:** a running workflow's instrument calls go to the host as messages with their IDs, frames coming back in segments.
- **`@workflow(id, …)`** in `tetera_ext`, its parameters as `@node`'s; `instrument` as an object of the same calls as Rust's.
- **Cancelling:** the next instrument call raises `Cancelled`.
- **`ext-py-spiral-scan`:** `ext-spiral-scan` in Python, making the same positions.

**Out of scope.** Pings, and stopping a run that goes on after a cancel (P2.06b′); Python workflows that use the GPU (Q32).

**Try it.** `workflow --python` (`tetera-ext`): `ext-py-spiral-scan` installed, run on a pretend instrument, and cancelled.

**Done when.** The Python spiral scan makes the same positions as the Rust one, and a cancel ends it.

**Tests** (`TETERA_PYTHON=1`)**.** Each instrument call from Python; frames lent and freed; the permission; a cancel; a worker that dies mid-run; the two spirals' positions equal. **Broken on purpose:** `Cancelled` raised on the next call.

**Open questions.** None.

---

## P2.06b′: Python workflows looked after

| | |
|---|---|
| Crates | `tetera-ext`, `python/tetera-ext`, `tetera-api` |
| Depends on | P2.06b |
| ADRs | 0029 (Python) |
| Gates | G1, G1p |
| First estimate | code 200 (pings 90; a run stopped after the grace, and with the server, 110) · tests 330 · examples 90 · docs-as-code 30 · glue 20 = **670** (870 at ×1.3) |
| Second estimate | code 260 (pings in the host 70, in Python 50; a run stopped after the grace 60, and with the server 40; what its job's log says 40) · tests 430 · examples 80 · docs-as-code 25 · glue 15 = **810** (1,050 at ×1.3) |

**Goal.** A Python workflow that hangs, or won't stop, costs its own run and nothing else.

**Scope.**

- **Cancelling:** a workflow that goes on is stopped with its worker after the grace.
- **Time-outs:** a workflow's run has no call time-out, but its worker must answer pings.
- **The server's stop** stops a run's worker too.
- **`workflows --python`:** the web example, with `ext-py-spiral-scan`.

**Out of scope.** Python workflows that use the GPU (Q32).

**Try it.** `workflows --python` (`tetera-api`): `ext-py-spiral-scan` run and cancelled, as in P2.06a″.

**Done when.** A cancel stops any Python workflow within the grace, and a hung worker fails its run.

**Tests** (`TETERA_PYTHON=1`)**.** A workflow that ignores a cancel; a worker that answers no pings; one that computes for long and does; the server's stop mid-run; the web. **Broken on purpose:** the stop after the grace, and the ping.

**Open questions.** None.

---

## P2.07a: Artifacts

| | |
|---|---|
| Crates | `tetera-store`, `tetera-api` |
| Depends on | P2.06b′ |
| ADRs | 0030 artifacts and UI panels from extensions |
| Gates | G1 |
| First estimate | code 660 (the kinds and their checks 200; stored with a result or a dataset, indexed, 180; written from the SDKs, Rust and Python, 180; served, 100) · tests 540 · examples 160 · docs-as-code 50 · glue 40 = **1,450** (1,890 at ×1.3), with P2.07a′'s and P2.07a″'s |
| Second estimate | code 800 (the kinds and their checks 340; stored 260; indexed 110; served 90) · tests 560 · examples 120 · docs-as-code 20 · glue 20 = **1,520** (1,980 at ×1.3) |

**Goal.** Outputs of known kinds, which the host checks, stores with a dataset and serves.

**Scope.**

- **The kinds:**
  - **image:** an OME-Zarr image, as a dataset's;
  - **pyramid:** levels of an image for deep zoom, kept as files (M3's stitching and deep zoom fill them, P3.03);
  - **volume:** an OME-Zarr volume;
  - **table:** columns with names, units and types, kept as CSV with a JSON description;
  - **annotations:** shapes (points, lines, polygons, boxes) with labels and properties, in image coordinates, as JSON;
  - **report section:** Markdown with the artifacts it shows, for M4's reports.
- **Stored** with the result or dataset that made it, in `artifacts/<id>/`, indexed with its kind, its maker (the extension, its version, the node or workflow, the parameters) and its provenance key (P1.19a). Checked when it is finished; one left unfinished leaves nothing.
- **Served:** listed by a dataset's or a result's artifacts in the `datasets` Thing, and their files through the files route, as P1.19c serves exports.

**Out of scope.** Written by extensions (P2.07a′, P2.07a″); viewers (M4); making pyramids (P3.03); volumes' bricks for VTK.js (P3.07); reports themselves (P4.10).

**Try it.** `artifacts` (`tetera-api`): an artifact of each kind written beside a dataset, listed, and the table downloaded.

**Done when.** Each kind is checked, stored with its maker, and served.

**Tests.** Each kind, valid and not; one left unfinished; a crash while one is written; listing and serving; a path that leads out of the folder refused; provenance kept. **Broken on purpose:** the table's check of its columns against its description.

**Open questions.** None.

---

## P2.07a′: Artifacts from Rust extensions

| | |
|---|---|
| Crates | `tetera-ext-sdk`, `tetera-ext`, `tetera-pipeline`, `tetera-store`, `tetera-workflows`, `tetera-api`, a test extension (new) |
| Depends on | P2.07a |
| ADRs | 0030 |
| Gates | G1, G2 |
| First estimate | code 520 (the SDK 220; the host's function and its checks 140; batches and workflows that keep them 160) · tests 480 · examples 200 · docs-as-code 40 · glue 20 = **1,260** (1,640 at ×1.3), with `ext-regions` |
| Second estimate | code 730 (the SDK 330; the host's function and its checks 230; what a plan's steps made 40; batches, workflows and the store 130) · tests 560 · examples 60 · docs-as-code 40 · glue 25 = **1,415** (1,840 at ×1.3) |

**Goal.** A Rust node or workflow makes artifacts, and the host keeps them with what it made.

**Scope.**

- **Written through the host's table:** begun with its description, its pixels given plane by plane, and finished.
- **A node's** are kept with its batch's result; where there is no result to keep them with, as in the live view, they are checked and dropped.
- **A workflow's** are kept with the dataset it made.

**Out of scope.** Python (P2.07a″); panels (P2.07b) and `ext-regions` (P2.07b′); a node's artifacts in a workflow's snap, which are checked and dropped.

**Try it.** `artifacts` (`tetera-api`): a test extension's node run over a dataset; its artifacts listed, and the table downloaded.

**Done when.** Each kind can be written from a Rust node and a Rust workflow.

**Tests.** Each kind from Rust; a wrong one refused; one left unfinished by a failing node; with no result to keep it with; a batch run again reuses them. **Broken on purpose:** the check when it is finished.

**Open questions.** None.

---

## P2.07a″: Artifacts from Python extensions

| | |
|---|---|
| Crates | `tetera-ext`, `python/tetera-ext`, `tetera-api` |
| Depends on | P2.07a′ |
| ADRs | 0030, 0028 |
| Gates | G1, G1p |
| First estimate | code 330 (the SDK 210; the messages 120) · tests 360 · examples 40 · docs-as-code 30 · glue 10 = **770** (1,000 at ×1.3) |
| Second estimate | code 590 (the Python SDK 260; the messages and the memory for pixels 120; the host's side for nodes and workflows 120; the sample `ext-py-regions` 90) · tests 640 · examples 70 · docs-as-code 60 · glue 50 = **1,410** (1,830 at ×1.3) |

**Goal.** The same from Python, through messages and shared memory.

**Scope.**

- **From Python:** the same kinds, from a node or a workflow, pixels in shared memory.
- **The same checks** as Rust's, by the same code.

**Out of scope.** Panels (P2.07b).

**Try it.** `artifacts --python` (`tetera-api`): the regions measured by a Python node.

**Done when.** Each kind can be written from Python, and is checked as Rust's is.

**Tests** (`TETERA_PYTHON=1`)**.** Each kind from Python; a wrong one; one left unfinished; a worker that dies while it writes one. **Broken on purpose:** an unfinished one dropped when its worker dies.

**Open questions.** None.

---

## P2.07b: UI panels as data

| | |
|---|---|
| Crates | `tetera-ext`, `tetera-api`, `extensions/samples/python/ext-py-regions` |
| Depends on | P2.07a″ |
| ADRs | 0030 (panels) |
| Gates | G1, G1p |
| First estimate | code 360 (a panel's description and its checks 180; served by the `extensions` Thing 80; declared from the SDKs 100) · tests 340 · examples 160 · docs-as-code 40 · glue 20 = **920** (1,200 at ×1.3); with `ext-regions`, from P2.07a′, **1,180** (1,530), with P2.07b′'s |
| Second estimate | code 470 (a panel's description and its checks 270; at install and at start 60; served, with its files, 140) · tests 480 · examples 120 · docs-as-code 60 · glue 20 = **1,150** (1,500 at ×1.3) |

**Goal.** An extension describes a panel, as data, for M4 to render.

**Scope.**

- **A panel:** a title, where it goes (a tab of the app, M4), a form from its JSON Schema, actions (run a node on the frame in view, run a workflow, both with the form's values), and result views that show artifacts by kind.
- **A file in the package,** `panels/<id>.json`. So both languages have the same panels, and nothing is run to read one.
- **Checked at install,** against the manifest's `provides.panels` and the nodes and workflows it names; and again at each start. Panels never ship code (Q35).
- **Served** by the `extensions` Thing, with their pictures.

**Out of scope.** Running an action (P2.07b′); rendering panels (M4).

**Try it.** `panels` (`tetera-api`): an extension with a panel installed, and its panel and picture served.

**Done when.** A panel is checked at install, and served.

**Tests.** A panel valid and not (an action naming a node its extension lacks, a result view of an unknown kind); served over HTTP. **Broken on purpose:** the check that an action names a node or workflow of its own extension.

**Open questions.** Q35 (answered: data only).

---

## P2.07b′: A panel's actions

| | |
|---|---|
| Crates | `tetera-api`, `extensions/samples/rust/ext-regions` (new) |
| Depends on | P2.07b |
| ADRs | 0030 (panels) |
| Gates | G1, G1p, G2 (the lock file has `ext-regions`) |
| First estimate | code 400 (actions run 190; `ext-regions` 210) · tests 380 · examples 120 · docs-as-code 50 · glue 60 = **1,010** (1,310 at ×1.3) |
| Second estimate | code 420 (a button pressed 130; its node's recipe 110; `ext-regions` 180) · tests 430 · examples 110 · docs-as-code 60 · glue 60 = **1,080** (1,400 at ×1.3) |

**Goal.** What a panel's button does, done by the server; and a sample that shows it all.

**Scope.**

- **An action is run by the server:** a node over the dataset in view, as a batch; or a workflow. Both with the form's values. It answers with the job.
- **`ext-regions`:** a sample node that measures a frame's regions and writes a table and annotations, packed with a panel that runs it and shows its table and annotations.

**Out of scope.** Rendering panels (M4).

**Try it.** `panels` (`tetera-api`): `ext-regions` installed, its panel served, and its action run with `curl` as M4 would.

**Done when.** A panel's action runs what it names.

**Tests.** The action run, for a node and a workflow; with wrong values, a panel or an action that isn't there, and a node that can't take the frame. **Broken on purpose:** the check that an action is its panel's.

**Open questions.** None.

---

## P2.08a: The developer kit

| | |
|---|---|
| Crates | `tetera-kit` (new, L6), with its templates; `xtask` |
| Depends on | P2.07b′ |
| ADRs | 0005 (the layer table) |
| Gates | G1, G1p; G2 (the gate's own code, and the lock file) |
| First estimate | code 620 (`ext new` 150; `ext pack`, building and checking 280; `ext install`, over HTTP 110; the command line 80) · tests 440 · examples 230 (the Rust and Python templates) · docs-as-code 100 · glue 60 = **1,450** (1,890 at ×1.3), with P2.08a′'s |
| Second estimate | code 520 (`ext new` 120; `ext pack`, building and checking 290; the command line 60; the gate's step 50) · tests 400 · examples 260 (the Rust and Python templates) · docs-as-code 60 · glue 70 = **1,310** (1,700 at ×1.3) |

**Goal.** Make an extension from a template, and pack it.

**Scope.**

- **`cargo xtask ext new <rust|python> <id>`:** a new extension from a template: a node, its tests, its manifest and README. It needs no network: the libraries' versions are Tetera's own.
- **`cargo xtask ext pack <folder>`:** builds it (a Rust extension in release, with `panic = "unwind"` checked; a Python one's lock file checked), writes its `.tetx`, and reads it back through P2.01a's reader, so that a package that wouldn't install isn't made.
- **`tetera-kit`,** a program of its own, does the work, and `cargo xtask ext` starts it. So `xtask`, which runs the gates, doesn't depend on the code that they check.
- **The samples** built and packed by the gate, so that the kit stays working.

**Out of scope.** Installing over HTTP, and the guide (P2.08a′); publishing extensions anywhere; signing (Q34).

**Try it.** `cargo xtask ext new rust org.example.mine`, its tests, and `cargo xtask ext pack mine`; the same for Python.

**Done when.** A new extension of each language is made, tested and packed, and its package is taken.

**Tests.** Each command on a scratch folder; a template's own tests pass as made; a package that `pack` must refuse. **Broken on purpose:** `pack`'s read-back.

**Open questions.** None.

---

## P2.08a′: The developer kit's install, and the guide

| | |
|---|---|
| Crates | `tetera-kit` |
| Depends on | P2.08a |
| ADRs | — |
| Gates | G1, G1p; G2 (the lock file) |
| First estimate | code 200 (an upload 90; a restart, waited for 110) · tests 230 · examples 190 (from a template to a live recipe) · docs-as-code 50 · glue 30 = **700** (910 at ×1.3) |
| Second estimate | code 240 (HTTP 90; an upload, and what it says 50; a restart, waited for 70; the command line 30) · tests 260 · examples 170 (from a template to a live recipe) · docs-as-code 30 · glue 20 = **720** (940 at ×1.3) |

**Goal.** Install a package on a server, and be told how to do all of it.

**Scope.**

- **`cargo xtask ext install <package> [--server <url>] [--restart]`:** uploads it to a server, and asks `power` to restart the service if told to. It says whether the server loaded it.
- **The extension guide,** `docs/extensions/guide.md`: the package, the ABI's promises, the SDKs, nodes, the GPU, workflows, artifacts and panels, with the samples as its examples.

**Out of scope.** Publishing extensions anywhere; signing (Q34).

**Try it.** The guide's first page: `ext new`, `ext pack` and `ext install`, then the new node in a live recipe.

**Done when.** A new extension of each language goes from `ext new` to a live recipe on a fresh server, by the guide alone.

**Tests.** `install` against a test server: taken, refused, and not there; a restart asked for, refused, and one that the server doesn't come back from. **Broken on purpose:** the wait for the server's return.

**Open questions.** None.

---

## P2.08b: Milestone 2 close

| | |
|---|---|
| Crates | `xtask` |
| Depends on | All of M2 |
| ADRs | — |
| Gates | **G3** |
| First estimate | code 420 (the extension paths' budgets in `perf` 150; the soak's extension load 200; G3's steps 70) · tests 300 · examples 80 · docs-as-code 50 · glue 50 = **900** (1,170 at ×1.3) |
| Second estimate | code 380 · tests 330 · examples 190 · docs-as-code 40 · glue 60 = **1,000** (1,300 at ×1.3); the [plan's change log](../implementation-plan.md) has its parts |

**Goal.** Measure the extension paths, soak them, freeze ABI 1, and look back.

**Scope.**

- **`cargo xtask perf`:** the extension paths beside M1's budgets: a Rust node's cost beyond its work, on the CPU and the GPU; a Python crossing at 1920 × 1280 and at full frame; a mixed recipe's live rate. Budgets proposed for §6.15, then judged, in `docs/performance/m2-baseline.md`.
- **The soak:** M1's load, with a live recipe holding a Rust node and a Python node, and an extension workflow in the loop; a Python worker killed now and then, and served again.
- **ABI 1 frozen:** its layouts' test pinned as the version extensions build against from now on (Q56).
- **G3**, the retrospective (`docs/m2/retrospective.md`), and **the milestone's demo**, which the owner runs: a Rust and a Python extension made from the templates, installed on the installed service, run live and in a batch; `ext-spiral-scan`; `ext-regions`'s panel and artifacts.

**Try it.** `cargo xtask gate milestone --cuda --python --mutants`.

**Done when.** G3 passes, each missed budget explained; the soak grows nothing and loses no call it shouldn't; the owner has run the demo.

**Tests.** The new budgets' parsing and judging; the soak's extension load against a fake server. **Broken on purpose:** a leaking extension node, which the soak must catch.

**Open questions.** Q56.

---

## Questions for the owner

Each is also in [plan §14](../implementation-plan.md#e-extensions). The answer in bold is what this draft assumed; **the owner approved them all on 2026-11-30.**

- **Q53. Splitting M2.** The plan's eight phases, split into 16 along their seams now, rather than at their second estimates, as M1's 21 became 49? **Yes: 17 phases with P2.00, none over 2,000 at ×1.3.**
- **Q54. The status's false faults.** M1's retrospective found the camera read a Fault while a job held it. Fix it in a phase of its own, first, or with P2.01b's change to the status? **Its own phase, P2.00, first, so M2's soaks start clean.**
- **Q55. When changes take effect.** Installing, enabling, disabling and removing an extension at the next start, through `power`'s restart, or at once? **At the next start.** teta-wot fixes its Things when the server is built, and a native library can't be unloaded safely. Libraries are never unloaded.
- **Q56. The ABI's version during M2.** ABI 1 grows in place as M2's phases need it, its layouts' test updated in the pull request that changes it, and is frozen at M2's close? Or a new version for each change? **Grows until M2's close, then frozen.** No extension is outside the repository until then.
- **Q57. Reading `.tetx` zips.** The `zip` crate (MIT), deflate only, pure Rust; or a reader of our own, which would need an inflater too? **The `zip` crate, deflate only:** a new crate, not a new class (no C, no CUDA). Its version at least two weeks old when P2.01a starts.
- **Q58. The Python SDK's dependencies.** NumPy (native code: a new class of dependency, plan §5.2) and pytest for its tests, locked by uv with `exclude-newer` two weeks back? **Yes.** D11 already shares frames as NumPy arrays. An extension's own dependencies are its author's, installed from its lock file.
- **Q59. The worker's channel.** A socket pair, the worker's end as its descriptor 3, keeping its stdout and stderr for its log; or length-prefixed JSON on stdin and stdout, as OScope did? **A socket pair,** as plan §6.12 has it: a stray `print` can't break the protocol.
- **Q60. Permissions.** An extension declares `gpu` and `instrument` in its manifest, and the host lends only those? **Yes.** Extensions stay trusted code (Q34); this keeps a node from moving the stage by mistake, and shows the owner what an extension asks for.
- **Q61. Where M2's samples live.** `extensions/samples/rust/` (workspace members, linted and tested by the gates) and `extensions/samples/python/`, beside M3's first-party extensions in `extensions/`? **Yes.**
- **Q62. The `workflows` Thing.** Extension workflows only, the stock ones keeping their own Things; or the stock ones listed too, through a workflow trait they'd all implement? **Extension workflows only in M2.** M4's Scan tab knows the stock ones, and draws forms from schemas for the rest.
