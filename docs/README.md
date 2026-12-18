# Documentation

| Document | What it is |
|---|---|
| [Goal](goal.md) | Tetera's build specification, in the owner's words |
| [Implementation plan](implementation-plan.md) | Architecture for all five milestones, every phase in outline, the gates, risks, and the owner's decisions |
| [Milestone 1 phase specs](m1/phases.md) | Each phase of Milestone 1: scope, examples, criteria for done, tests, estimate |
| [Milestone 1 notes](m1/notes/README.md) | One file per phase: what was built, how to try it, deviations, measured size. The index shows each phase's status |
| [Milestone 1 manual tests](m1/manual-tests.md) | How to try each phase by hand, and each checkpoint's demo |
| [Milestone 1 retrospective](m1/retrospective.md) | Milestone 1 looked back on: estimates against measurements, phase by phase, and what M2 inherits |
| [Milestone 2 phase specs](m2/phases.md) | Each phase of Milestone 2, extensions: scope, examples, criteria for done, tests, estimate. Approved on 2026-11-30 |
| [Milestone 2 notes](m2/notes/README.md) | One file per phase, as M1's. The index shows each phase's status |
| [Milestone 2 manual tests](m2/manual-tests.md) | How to try each phase by hand, and the milestone's demo |
| [Milestone 2 retrospective](m2/retrospective.md) | Milestone 2 looked back on: estimates against measurements, and what later milestones inherit |
| [Milestone 3 phase specs](m3/phases.md) | Each phase of Milestone 3, Tetera's own extensions: scope, examples, criteria for done, tests, estimate. Written on 2026-12-04, under the owner's standing approval |
| [Milestone 3 notes](m3/notes/README.md) | One file per phase, as M2's. The index shows each phase's status |
| [Milestone 3 manual tests](m3/manual-tests.md) | How to try each phase by hand, Checkpoint D, and the milestone's demo |
| [Milestone 3 retrospective](m3/retrospective.md) | Milestone 3 looked back on: estimates against measurements, what was found late, and what later milestones inherit |
| [Milestone 4 phase specs](m4/phases.md) | Milestone 4, the app: its foundations, P4.01 to P4.05, and its tabs and close, P4.06 to P4.12: scope, how to try each, criteria for done, tests, estimate. Written on 2026-12-09 and 2026-12-11, under the owner's standing approvals |
| [Milestone 4 notes](m4/notes/README.md) | One file per phase, as M3's, with screenshots in both themes. The index shows each phase's status |
| [Milestone 4 manual tests](m4/manual-tests.md) | How to try each phase by hand, in the app |
| [Milestone 5 phase specs](m5/phases.md) | Milestone 5's camera half, P5.01 to P5.06 on the Tucsen MIChrome 20 while the stage waits: scope, how to try each, criteria for done, tests, estimate. Written on 2026-12-15, under the owner's standing approval |
| [Milestone 5 notes](m5/notes/README.md) | One file per phase; a driver phase's records its run on the instrument. The index shows each phase's status |
| [Milestone 5 manual tests](m5/manual-tests.md) | How to try each phase by hand, on the instrument |
| [Windows phase specs](windows/phases.md) | Windows 11 as a second platform, beside WSL2: the W-phases, W0 to W10: scope, how to try each, criteria for done, tests, estimate. Written on 2026-12-17, after the owner's choice that day ([ADR-0048](adr/0048-windows-as-a-second-platform.md)) |
| [Windows notes](windows/notes/README.md) | One file per W-phase, saying which platform each check ran on. The index shows each phase's status |
| [Windows manual tests](windows/manual-tests.md) | How to try each W-phase by hand, on Windows and in WSL |
| [The instrument's hardware](hardware.md) | The camera, its Linux SDK, the stage and the host, as measured, with the verdict that USB/IP carries the camera (P5.01b) |
| [Performance](performance/README.md) | Each milestone's budgets, measured by `cargo xtask perf`, and the soak, `cargo xtask soak` |
| [Architecture decision records](adr/README.md) | One record per significant decision, numbered across the project |
| [Write an extension](extensions/guide.md) | The extension guide: a first extension in ten minutes, then what else one can do |
| [Toolchain set-up](setup/toolchain.md) | Installing everything on Windows and in WSL2, step by step |
| [Camera set-up](setup/camera.md) | The camera in WSL2: usbipd, the logon task, Tucsen's kit, the udev rule, step by step |
| [Working rules](../CLAUDE.md) | How phases are delivered, and the rules every change follows |
