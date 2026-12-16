# tetera-tucsen

Tetera's driver for Tucsen's cameras: the MIChrome 20, through Tucsen's Linux SDK, in WSL over USB/IP ([`docs/hardware.md`](../../docs/hardware.md)). It begins in P5.01b with the SDK's first calls and a probe; the `Camera` driver comes in P5.03.

```rust
let dir = tetera_tucsen::sdk::sdk_dir(std::env::var_os("TETERA_TUCSEN_SDK"))?;
let sdk = tetera_tucsen::sdk::Sdk::load(&dir, &scratch)?;   // `/etc/tucam/tuusb.conf` checked first
let mut device = sdk.open(0)?;
let report = tetera_tucsen::probe::run(&mut device, &Settings::default())?;
println!("{report}");   // frames, fps, MB/s, the intervals, gaps, broken frames
```

- **The SDK is the owner's,** never in the repository ([ADR-0002](../../docs/adr/0002-clean-room-and-dependency-licences.md)): Tucsen's Linux kit, unpacked anywhere, with `TETERA_TUCSEN_SDK` naming its `sdk` folder. Its library is loaded at run time, after the CameraLink grabber's library beside it, and stays loaded until the process ends.
- **Its configuration** is `/etc/tucam/tuusb.conf`, which the kit's `install.sh` writes. The SDK sees only the cameras its `<VPD>` list names, and the kit's list lacks the MIChrome 20: add `5453  EC0B          MIchrome 20` to it, with sudo. Loading checks both, and says what to do.
- **Its calls are C++'s,** by their mangled names, declared by hand from Tucsen's header; each `unsafe` block says why it is sound.
- **The probe's measures** are apart from the SDK, in `measure`: the intervals' median, 99th percentile and most; gaps, an interval over 1.5 medians, and the frames they stand for; broken frames, their green sites under a quarter of their red and blue sites'; and the checkerboard's edges, for each mode's field.

## How to try it

The camera attached to WSL (`usbipd attach --wsl --busid 1-17`, from Windows), and the kit's folder named:

```bash
export TETERA_TUCSEN_SDK=~/sdk/tucam/ubuntu18.04_20240628/sdk
```

```bash
cargo run --release -p tetera-tucsen --example probe -- --mode 0 --bits 16 --seconds 30
```

It prints the camera, then one line for the run, also appended to `target/tucsen-probe/probe.log`. `--rgb` asks for the SDK's colour instead of raw; `--exposure MS` changes the 1 ms exposure; `--table` runs each mode at 8 and 16 bits; `--field` finds a checkerboard's edges in each mode, to see whether a mode crops. `-- --smoke` runs 5 s in mode 2, and only with `TETERA_TUCSEN=1`; without it, it says it skipped.

```bash
TETERA_TUCSEN=1 cargo test -p tetera-tucsen
```

Without the switch, the test that runs the probe on the camera is skipped, and says so.
