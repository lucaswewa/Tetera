# Milestone 5: implementation notes

One file per phase, from [M1's template](../../m1/notes/template.md): what was built, how to try it, deviations, tests and mutants, the gate, and the measured size against the estimate. A driver phase's notes record the manual test the agent ran on the instrument, and later the owner's. This index carries each phase's status: *Not started*, *In review* when its pull request opens, *Done* when it is merged. The phases are specified in [`phases.md`](../phases.md).

| Phase | Title | Status | Notes |
|---|---|---|---|
| P5.01a | The instrument from its parts | Done | [P5.01a](P5.01a-the-instrument-from-its-parts.md) |
| P5.01b | The camera in WSL: the spike | Done | [P5.01b](P5.01b-the-camera-in-wsl.md) |
| P5.01c | Devices in WSL2 | Done | [P5.01c](P5.01c-devices-in-wsl2.md) |
| P5.03a | The TUCam SDK behind a trait, and sessions | Done | [P5.03a](P5.03a-the-tucam-sdk.md) |
| P5.03a′ | The camera opened | Done | [P5.03a′](P5.03a2-the-camera-opened.md) |
| P5.03a″ | The camera's capabilities | Done | [P5.03a″](P5.03a3-the-cameras-capabilities.md) |
| P5.03a‴ | The camera configured | Done | [P5.03a‴](P5.03a4-the-camera-configured.md) |
| P5.03b | Frames from the MIChrome 20 | Done | [P5.03b](P5.03b-frames-from-the-michrome-20.md) |
| P5.03b′ | Frames checked | Done | [P5.03b′](P5.03b2-frames-checked.md) |
| P5.03c | The camera unplugged, as the SDK sees it | Done | [P5.03c](P5.03c-the-camera-unplugged.md) |
| P5.03c′ | Reconnecting | Done | [P5.03c′](P5.03c2-reconnecting.md) |
| P5.03c″ | The real camera in the server, and Checkpoint H | Done | [P5.03c″](P5.03c3-the-real-camera-in-the-server.md) |
| P5.04a | Darks and flats on the real camera | Done | [P5.04a](P5.04a-darks-and-flats.md) |
| P5.04b | The pixel size from a checkerboard | Done | [P5.04b](P5.04b-pixel-size-from-a-checkerboard.md) |
| P5.06a | The raw path and the preview at the camera's rate | Done | [P5.06a](P5.06a-raw-path-and-preview-at-the-cameras-rate.md) |
| P5.06b | The GPU, memory and several clients | Done | [P5.06b](P5.06b-the-gpu-memory-and-several-clients.md) |
| P5.06c | The live view steadied | In review | [P5.06c](P5.06c-the-live-view-steadied.md) |
| P5.06d | Captures straightened | In progress | [P5.06d](P5.06d-captures-straightened.md) |

**The camera half** closes with P5.06b: [its notes sum up what it measured](P5.06b-the-gpu-memory-and-several-clients.md#m5s-camera-half-summed-up), for the owner and the stage's half.

**Waiting for the stage:** P5.02, the grblHAL driver; P5.04's measures that move it; P5.05, the workflows on the instrument. **The owner's:** P5.07, packaging and release 1.0.
