# Milestone 2: implementation notes

One file per phase, from [M1's template](../../m1/notes/template.md): what was built, how to try it, deviations, tests and mutants, the gate, and the measured size against the estimate. This index carries each phase's status: *Not started*, *In review* when its pull request opens, *Done* when it is merged. The phases are specified in [`phases.md`](../phases.md).

| Phase | Title | Status | Notes |
|---|---|---|---|
| P2.00 | The status while a job holds the camera | Done | [P2.00](P2.00-the-status-while-a-job-holds-the-camera.md) |
| P2.01a | Packages: the manifest and the reader | Done | [P2.01a](P2.01a-packages-the-manifest-and-the-reader.md) |
| P2.01b | Installed extensions | Done | [P2.01b](P2.01b-installed-extensions.md) |
| P2.01c | The `extensions` Thing | Done | [P2.01c](P2.01c-the-extensions-thing.md) |
| P2.02a | The C ABI, the loader and the description | Done | [P2.02a](P2.02a-the-c-abi-the-loader-and-the-description.md) |
| P2.02b | Calls across the boundary: values and outputs | Done | [P2.02b](P2.02b-calls-across-the-boundary-values-and-outputs.md) |
| P2.02c | The SDK's node trait, and `ext-invert` | Done | [P2.02c](P2.02c-the-sdks-node-trait-and-ext-invert.md) |
| P2.03a | Extension nodes in the registry and in recipes | Done | [P2.03a](P2.03a-extension-nodes-in-the-registry-and-in-recipes.md) |
| P2.03b | The GPU through the host's table | Done | [P2.03b](P2.03b-the-gpu-through-the-hosts-table.md) |
| P2.03c | Extension nodes on the GPU | Done | [P2.03c](P2.03c-extension-nodes-on-the-gpu.md) |
| P2.04a | Shared memory, and the gate's Python step | Done | [P2.04a](P2.04a-shared-memory-and-the-gates-python-step.md) |
| P2.04b | The worker's protocol | Done | [P2.04b](P2.04b-the-workers-protocol.md) |
| P2.04c | Python nodes and the worker | Done | [P2.04c](P2.04c-python-nodes-and-the-worker.md) |
| P2.04d | Environments at install | Done | [P2.04d](P2.04d-environments-at-install.md) |
| P2.04e | The worker's supervision | Done | [P2.04e](P2.04e-the-workers-supervision.md) |
| P2.05 | Python nodes in recipes | Done | [P2.05](P2.05-python-nodes-in-recipes.md) |
| P2.06a | Workflow extensions in Rust | Done | [P2.06a](P2.06a-workflow-extensions-in-rust.md) |
| P2.06a′ | The instrument for workflows | Done | [P2.06a′](P2.06a2-the-instrument-for-workflows.md) |
| P2.06a″ | The `workflows` Thing, and `ext-spiral-scan` | Done | [P2.06a″](P2.06a3-the-workflows-thing.md) |
| P2.06b | Workflow extensions in Python | Done | [P2.06b](P2.06b-workflow-extensions-in-python.md) |
| P2.06b′ | Python workflows looked after | Done | [P2.06b′](P2.06b2-python-workflows-looked-after.md) |
| P2.07a | Artifacts | Done | [P2.07a](P2.07a-artifacts.md) |
| P2.07a′ | Artifacts from Rust extensions | Done | [P2.07a′](P2.07a2-artifacts-from-rust-extensions.md) |
| P2.07a″ | Artifacts from Python extensions | Done | [P2.07a″](P2.07a3-artifacts-from-python-extensions.md) |
| P2.07b | UI panels as data | Done | [P2.07b](P2.07b-ui-panels-as-data.md) |
| P2.07b′ | A panel's actions | Done | [P2.07b′](P2.07b2-a-panels-actions.md) |
| P2.08a | The developer kit | Done | [P2.08a](P2.08a-the-developer-kit.md) |
| P2.08a′ | The developer kit's install, and the guide | Done | [P2.08a′](P2.08a2-install-and-the-guide.md) |
| P2.08b | Milestone 2 close | Done, the owner's demo to come | [P2.08b](P2.08b-milestone-2-close.md) |

Between phases:

- [flakes found by the gate](flakes-found-by-the-gate.md): the virtual camera's resume after a stall reads the clock before it says so; the jobs' and datasets' lists go newest first by id, as WSL's clock steps (R11) can move `created` back; and the jobs tests wait for the wall clock to pass a job's keep.
- [mutants built from clean](mutants-built-from-clean.md), found in P2.02b: `cargo xtask mutants` and the gate's `--mutants` build each mutant's package from clean, as WSL's clock steps (R11).
- [simulator tests that hung](simulator-tests-that-hung.md): the virtual camera's stall test and the stage tests' `stepping` fail, not hang, when the simulator is broken.
- [gates measured from origin/main](gates-measured-from-origin-main.md): a gate run in a worktree no longer counts pull requests already merged as part of its change.
