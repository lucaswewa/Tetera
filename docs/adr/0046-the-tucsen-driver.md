# ADR-0046: The Tucsen driver

- Status: Accepted
- Date: 2026-12-16
- Phase: P5.03a

## Context

- **Tucsen's SDK is the owner's,** never in the repository (ADR-0002): the Linux kit of 2024-06-28, `libTUCam.so.1`, its calls C++'s by their mangled names, loaded at run time (P5.01b, [`hardware.md`](../hardware.md#camera-sdk-tucam-for-linux)). It can't be unloaded safely: it runs threads of its own.
- **The SDK is a process's, not a camera's:** `TUCAM_Api_Init` and `TUCAM_Api_Uninit` start and end it for the whole process, and a camera is opened through it by index. One camera is connected.
- **The camera is often elsewhere:** on the instrument only, and lent to Windows at times. The gates run on PCs and in worktrees without it, and CI runs nothing (ADR-0005). A driver tested only with `TETERA_TUCSEN=1` is tested rarely.
- **No Tucsen image may enter the repository** (ADR-0002, Q102), so a fake can't be fed the camera's frames.
- **The driver needs calls P5.01b's probe didn't:** the ROI, a value's text (a mode's size), and a property on one colour channel.

## Decision

1. **Every call the driver makes is on a trait,** `sdk::Sdk`, by a camera's `Handle`, a number the trait gives at open; the SDK's own pointer never leaves the kit. Its calls are the SDK's as the driver needs them: `open`, `close`, `info`, the capabilities' range, value, setting and text, the properties' range, value and setting on a channel, the ROI read and set, and a capture's `start`, `wait` and `stop`. A frame is lent to a closure while it is in the SDK's buffer, with its sizes, `FrameInfo`.
2. **The loaded kit is one implementation,** `kit::Kit`: all the crate's `unsafe` FFI is in it, each block with its `SAFETY:` comment. A handle that isn't an open camera is refused before the SDK sees it.
3. **One SDK a process:** `Kit::shared` gives every caller the same kit while one lives; the SDK is initialised when its first user comes and closed when its last goes, and initialised again by the next. The kit's libraries are loaded once a process, from one folder, and another folder is refused while they are. A kit older than P5.01b's, `2.0.7.0`, or one whose version can't be read, is refused before it is loaded.
4. **One camera at a time:** a second open, while one is, is refused as busy.
5. **Sessions:** `session::Recorder` passes each call to another `Sdk` and records it with its answer, as JSON lines after a header (the format, the kit's version, the cameras found, what it is, and the recording program's options). Cameras are numbered from 1. A frame is recorded as its sizes, its number in the session (its seed) and when it came, in µs from its capture's start, **never its samples**. `session::Replay` plays a session back: it answers only the session's calls, in its order, and refuses any other, naming the call it expected and the one it got, and any call past the end. An error is replayed as its kind and message. A frame is lent no sooner than it came, as a checkerboard of its sizes and depth, its squares swapping with its seed's parity. A capture stopped early skips the frames recorded after the stop.
6. **Sessions are recorded on the camera by the program whose calls they are,** with `--record`; the probe's is kept in `crates/tetera-tucsen/tests/sessions/`, and replayed by the crate's tests and the probe's smoke run without the camera.

## Consequences

- **Gains:** the driver runs, and is tested, without the camera, on what the camera answered, call for call; the gates replay it on every PC. A change that calls the SDK differently is caught as a call out of order, naming it. The SDK can't be initialised twice, nor a camera opened twice. The repository holds the camera's answers, never its images.
- **Costs:** a session holds one program's calls in one order, so a change to that order means recording again on the camera. A replay's frames are a pattern, so what depends on the image (focus, the field's edges) is tested on the camera or on the virtual camera. Each frame lent by the kit is held under its camera's lock while the closure runs, so a slow closure delays the next wait.
- **To watch:** sessions recorded with an older driver, as the trait grows (P5.03a′, P5.03b). A newer kit's answers, against the sessions kept. The timing of replays under load: a frame comes no sooner than recorded, but may come later.

## Alternatives considered

- **A fake SDK written by hand,** answering by rules, as the tests' made-up one: it tests what its author believed of the camera. A session holds what the camera said.
- **Sessions with frames' samples:** forbidden (ADR-0002, Q102), and large; a pattern of the right size is enough for the driver's paths.
- **A replay that matches calls loosely,** by kind and not by value, or in any order: a change in what the driver asks would pass unseen.
- **Mocking the SDK's C functions,** a library with the same mangled names: it would need building, would test the FFI only, and the `unsafe` code would run on made-up pointers.
- **A recording example of its own,** `record-session`, as P5.03a's spec had it: a session is of one program's calls, so the program that makes them records them; the probe's `--record` replaces it.
- **The SDK per camera,** initialised at each open: `TUCAM_Api_Init` is the process's, and a second would undo the first.
