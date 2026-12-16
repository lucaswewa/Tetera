# tetera-tucsen

Tetera's driver for Tucsen's cameras: the MIChrome 20, through Tucsen's Linux SDK, in WSL over USB/IP ([`docs/hardware.md`](../../docs/hardware.md)). It begins in P5.01b with the SDK's first calls and a probe; P5.01c finds the camera in WSL for `cargo xtask doctor` ([ADR-0045](../../docs/adr/0045-devices-in-wsl2.md)); the `Camera` driver comes in P5.03.

```rust
let dir = tetera_tucsen::sdk::locate_from_env()?;   // `TETERA_TUCSEN_SDK`, or the kit in ~/sdk/tucam
let sdk = tetera_tucsen::sdk::Sdk::load(&dir, &scratch)?;   // `/etc/tucam/tuusb.conf` checked first
let mut device = sdk.open(0)?;
let report = tetera_tucsen::probe::run(&mut device, &Settings::default())?;
println!("{report}");   // frames, fps, MB/s, the intervals, gaps, broken frames
```

- **The SDK is the owner's,** never in the repository ([ADR-0002](../../docs/adr/0002-clean-room-and-dependency-licences.md)): Tucsen's Linux kit, unpacked under `~/sdk/tucam` (the last kit by name whose `sdk` folder holds both libraries), or anywhere with `TETERA_TUCSEN_SDK` naming its `sdk` folder. Its version is read from its library, `2.0.7.0` in the kit of 2024-06-28, as the SDK reports none. Its library is loaded at run time, after the CameraLink grabber's library beside it, and stays loaded until the process ends.
- **Its configuration** is `/etc/tucam/tuusb.conf`, which the kit's `install.sh` writes. The SDK sees only the cameras its `<VPD>` list names, and the kit's list lacks the MIChrome 20: add `5453  EC0B          MIchrome 20` to it, with sudo. Loading checks both, and says what to do.
- **Its calls are C++'s,** by their mangled names, declared by hand from Tucsen's header; each `unsafe` block says why it is sound.
- **The camera in WSL,** in `device`: found in `/sys/bus/usb/devices` by its ids, `5453:ec0b`, with its bus, address and speed; its node in `/dev/bus/usb`, and whether it opens for this user. `cargo xtask doctor` reports both, the SDK and its configuration, each with what to do.
- **The probe's measures** are apart from the SDK, in `measure`: the intervals' median, 99th percentile and most; gaps, an interval over 1.5 medians, and the frames they stand for; broken frames, their green sites under a quarter of their red and blue sites'; and the checkerboard's edges, for each mode's field.

## How to try it

The camera attached to WSL, by the logon task in [`packaging/windows`](../../packaging/windows/README.md#attaching-the-camera) or by hand (`usbipd attach --wsl --hardware-id 5453:ec0b`, from Windows), its device given to `plugdev` by [the rule in `packaging/wsl`](../../packaging/wsl/README.md), and the kit under `~/sdk/tucam`. `cargo xtask doctor` checks all four.

```bash
cargo run --release -p tetera-tucsen --example probe -- --mode 0 --bits 16 --seconds 30
```

It prints the camera, then one line for the run, also appended to `target/tucsen-probe/probe.log`. `--rgb` asks for the SDK's colour instead of raw; `--exposure MS` changes the 1 ms exposure; `--table` runs each mode at 8 and 16 bits; `--field` finds a checkerboard's edges in each mode, to see whether a mode crops. `-- --smoke` runs 5 s in mode 2, and only with `TETERA_TUCSEN=1`; without it, it says it skipped.

```bash
TETERA_TUCSEN=1 cargo test -p tetera-tucsen
```

Without the switch, the test that runs the probe on the camera is skipped, and says so.
