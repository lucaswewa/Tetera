# tetera-tucsen

Tetera's driver for Tucsen's cameras: the MIChrome 20, through Tucsen's Linux SDK, in WSL over USB/IP ([`docs/hardware.md`](../../docs/hardware.md)). It begins in P5.01b with the SDK's first calls and a probe; P5.01c finds the camera in WSL for `cargo xtask doctor` ([ADR-0045](../../docs/adr/0045-devices-in-wsl2.md)); P5.03a puts the SDK behind a trait, which a session recorded on the camera can stand in for ([ADR-0046](../../docs/adr/0046-the-tucsen-driver.md)); the `Camera` driver comes in P5.03a′ and P5.03b.

```rust
let dir = tetera_tucsen::sdk::locate_from_env()?;   // `TETERA_TUCSEN_SDK`, or the kit in ~/sdk/tucam
let kit = tetera_tucsen::kit::Kit::shared(&dir, &scratch)?;   // the process's one SDK
let camera = kit.open(0)?;   // a second open is refused while this one is
let report = tetera_tucsen::probe::run(kit.as_ref(), camera, &Settings::default())?;
println!("{report}");   // frames, fps, MB/s, the intervals, gaps, broken frames

// The same calls, answered by a session recorded on the camera: no camera needed.
let replay = tetera_tucsen::session::Replay::load(Path::new("tests/sessions/probe.jsonl"))?;
```

- **The SDK is the owner's,** never in the repository ([ADR-0002](../../docs/adr/0002-clean-room-and-dependency-licences.md)): Tucsen's Linux kit, unpacked under `~/sdk/tucam` (the last kit by name whose `sdk` folder holds both libraries), or anywhere with `TETERA_TUCSEN_SDK` naming its `sdk` folder. Its version is read from its library, `2.0.7.0` in the kit of 2024-06-28, as the SDK reports none. Its library is loaded at run time, after the CameraLink grabber's library beside it, and stays loaded until the process ends.
- **Its configuration** is `/etc/tucam/tuusb.conf`, which the kit's `install.sh` writes. The SDK sees only the cameras its `<VPD>` list names, and the kit's list lacks the MIChrome 20: add `5453  EC0B          MIchrome 20` to it, with sudo. Loading checks both, and says what to do.
- **Its calls are C++'s,** by their mangled names, declared by hand from Tucsen's header, all in `kit`; each `unsafe` block says why it is sound.
- **Its calls are on a trait,** `sdk::Sdk`, by a camera's number, never the SDK's pointer: the loaded kit, `kit::Kit`, answers them, or a session played back, `session::Replay`. The kit is one a process, `Kit::shared`: the SDK initialised by its first user and closed by its last; one camera open at a time; a kit older than `2.0.7.0` refused before it loads.
- **Sessions** (`session`): a `Recorder` passes each call on and records it with its answer, as JSON lines; frames as their sizes, a seed and when they came, never their samples. A `Replay` answers only the session's calls in its order, refusing any other by naming both, and lends each frame no sooner than it came, as a checkerboard of its size. The probe's session, recorded on the camera, is in `tests/sessions/probe.jsonl`.
- **The camera opened by Tetera's driver,** `driver::Tucsen::open` (P5.03a′): each setting the camera offers set as Tetera says and read back, its processing off and linear and the rest at the camera's own defaults, so nothing is left to the profile the SDK keeps of the camera's last settings; one that doesn't hold refuses the open, by name, and one the camera doesn't offer is passed over (`settings`, [ADR-0046](../../docs/adr/0046-the-tucsen-driver.md)). The camera is named by its USB ids: the Linux SDK gives no text for its model.
- **What the camera can do,** read at open, before the settings (P5.03a″, `capabilities`): its modes by the SDK's texts of their sizes; the exposure's and the gain's ranges in each mode at each depth, the mode and depth put back; and each mode's rate at each depth from its rows' time, the exposure's step, as the SDK gives none and slows the readout for a slower USB link. As `tetera-hal`'s `CameraCapabilities`, whose span of each is the part every mode takes, with each mode's own ranges beside it. A mode of a size Tetera doesn't know is refused.
- **The camera configured** (P5.03a‴, `configure`): its mode, depth, ROI, exposure and gain, checked against the capabilities and the gain's step before the SDK is called; set in that order, the mode before what it bounds, each read back; one that doesn't hold refuses the configuration by its name, and the camera is set back. `Tucsen::config` gives the configuration as asked.
- **Frames** (P5.03b, `stream`): `Tucsen` is `tetera-hal`'s `Camera`. A stream's thread waits for each frame, copies it into a frame of the configuration's pool, from the host's memory or, given `with_allocator`, the GPU's pinned memory, as the instrument gives it when the previews are on the GPU (P5.06b), laid out as the HAL says, 8 bits widened to 16-bit words, numbers it and times it on Tetera's clock, its exposure ended a readout before it came. The SDK's wait holds until a frame comes, whatever its timeout, so `stop` aborts it until the thread has ended; once `stop` returns, no frame reaches the sink. A snap is a stream of one frame. The HAL's contract holds on the camera and on `tests/sessions/contract.jsonl`.
- **Frames checked** (P5.03b′, `stream`): each drop said with its reason, as `tetera-hal`'s `DropReason`. A gap is a frame past the next slot of the frames' pace, the slots between it the frames missed, numbered; a frame up to three quarters of its time late is in its own slot, as the link's can be. A camera gone silent, no frame in twice a frame's time and 2 s, has its wait aborted by a watchdog and its stream ended, said. A frame whose green sites are missing is dropped as broken (Q98); the black level is 0, as the open sets the camera (Q97). `measure::Tally` sums what a stream gave.
- **The camera unplugged, as the SDK sees it** (P5.03c, `unplug`): the SDK says nothing when the camera goes, and its old handle answers as if it were there, so where it is plugged in, `Sdk::device`, by its USB address in `/sys`, tells it; a session records it as a signal when it changes. The SDK opens it again only once restarted, `Sdk::restart`. `unplug::run` streams, unplugs, watches the device go and come back, restarts the SDK and opens the camera again; `device::detach` is `usbipd detach`.
- **Reconnecting** (P5.03c′, `driver::watch`): each camera's watch, a thread of its own, looks every 50 ms at where it is plugged in and at its stream: gone or elsewhere, or silent, the camera is said disconnected (`CameraEvent::Disconnected`), its stream stopped and its sink kept, a snap ended, and it is closed; configured, started or snapped, it is refused. Its device back, the SDK is restarted and the camera opened, its settings set and configured as it was, every 2 s until it opens; then said back (`CameraEvent::Reconnected`), and streaming again into the same sink if it was. A stop meanwhile leaves it stopped. `Tucsen::with_reconnecting(false)` turns it off, as `unplug::run`'s steps by hand do.
- **The camera in WSL,** in `device`: found in `/sys/bus/usb/devices` by its ids, `5453:ec0b`, with its bus, address and speed; its node in `/dev/bus/usb`, and whether it opens for this user. `cargo xtask doctor` reports both, the SDK and its configuration, each with what to do.
- **The probe's measures** are apart from the SDK, in `measure`: the intervals' median, 99th percentile and most; gaps, an interval over 1.5 medians, and the frames they stand for; broken frames, their green sites under a quarter of their red and blue sites'; and the checkerboard's edges, for each mode's field.

## How to try it

The camera attached to WSL, by the logon task in [`packaging/windows`](../../packaging/windows/README.md#attaching-the-camera) or by hand (`usbipd attach --wsl --hardware-id 5453:ec0b`, from Windows), its device given to `plugdev` by [the rule in `packaging/wsl`](../../packaging/wsl/README.md), and the kit under `~/sdk/tucam`. `cargo xtask doctor` checks all four.

```bash
cargo run --release -p tetera-tucsen --example probe -- --mode 0 --bits 16 --seconds 30
```

It prints the camera, its modes, region and colours' gains, then one line for the run, also appended to `target/tucsen-probe/probe.log`. `--rgb` asks for the SDK's colour instead of raw; `--exposure MS` changes the 1 ms exposure; `--frames N` counts frames instead of time; `--table` runs each mode at 8 and 16 bits; `--field` finds a checkerboard's edges in each mode, to see whether a mode crops. `-- --smoke` runs 5 s in mode 2 with `TETERA_TUCSEN=1`; without it, the crate's session played back.

Sessions: `--record PATH` writes the run's calls and answers to `PATH` (with `--frames`, as a replay waits for as many frames as were recorded); `--replay PATH` plays one back, with the options it was recorded with, and needs no camera:

```bash
cargo run --release -p tetera-tucsen --example probe -- --frames 60 --record crates/tetera-tucsen/tests/sessions/probe.jsonl
cargo run -p tetera-tucsen --example probe -- --replay crates/tetera-tucsen/tests/sessions/probe.jsonl
```

The camera opened by Tetera's driver, its capabilities, then each setting printed as the open found and left it (the SDK's profile kept in `target/tucsen-cameras`); `--mode N`, `--bits N`, `--exposure MS`, `--gain G` and `--roi X,Y,WIDTH,HEIGHT` configure it, and print each setting read back; `--frames N` streams N frames, printing each's number, size and times; `--contract` checks `tetera-hal`'s contract on it; `--record PATH` and `--replay PATH` as the probe's; and `--smoke` configures it as below, or without the camera replays the crate's `tests/sessions/configured.jsonl`:

```bash
cargo run --release -p tetera-tucsen --example cameras
```

```bash
cargo run --release -p tetera-tucsen --example cameras -- --mode 2 --bits 8 --exposure 5 --gain 10 --roi 0,0,912,608
```

```bash
cargo run --release -p tetera-tucsen --example cameras -- --mode 2 --bits 8 --exposure 5 --roi 0,0,912,608 --frames 10
```

```bash
cargo run --release -p tetera-tucsen --example cameras -- --contract --record crates/tetera-tucsen/tests/sessions/contract.jsonl
```

The camera unplugged while it streams, `cameras --unplug`, by `usbipd detach`, as the camera's configured: 20 frames, or `--frames N`, then when its device went and came back, how long its stream took to stop, and the SDK's restart and the open again, and 20 frames more; recorded, the crate's `tests/sessions/unplugged.jsonl`, played back with the same options:

```bash
cargo run --release -p tetera-tucsen --example cameras -- --mode 2 --bits 8 --exposure 5 --roi 0,0,912,608 --unplug
```

Frames streamed and checked, `stream`: the camera's rate against the rate its rows give, the intervals, the gaps, broken frames and other drops by their reasons, and when the first frame came; `--mode N`, `--bits N`, `--exposure MS`, `--gain G` and `--roi X,Y,WIDTH,HEIGHT` as `cameras`'s, the exposure 1 ms and the gain 0 unless said; `--frames N` or `--seconds S`, 10 s unless said; `--each`, every mode at each depth; `--record PATH` and `--replay PATH`, the replay with the options it was recorded with; `--smoke`, 30 frames in mode 2 at 8 bits, or without the camera the crate's `tests/sessions/stream.jsonl`:

```bash
cargo run --release -p tetera-tucsen --example stream -- --each --seconds 60
```

A stream the driver reconnects, `stream --unplug`: the camera unplugged by `usbipd detach` while it streams, `--frames N` before and after, 20 unless said; when the driver said it gone, when its device came back, when the driver said it back, and when its first frame came again, into the same sink:

```bash
cargo run --release -p tetera-tucsen --example stream -- --mode 2 --bits 8 --exposure 5 --roi 0,0,912,608 --unplug
```

```bash
TETERA_TUCSEN=1 cargo test -p tetera-tucsen
```

Without the switch, the tests that need the camera are skipped, and say so; the crate's sessions are replayed either way.
