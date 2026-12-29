# Milestone 5: manual tests

How to try each phase by hand, on the instrument. The agent runs each phase's entry on the camera and records the result in the phase's notes; the owner's own runs of the driver phases, and Checkpoint H, are recorded afterwards.

Every entry runs in WSL, in `~/repos/Tetera`, on the phase's branch or on `main` after it, with the camera attached to WSL (`cargo xtask doctor` says so from P5.01c). A page is opened in a browser on Windows, at `http://localhost:8310/` from `cargo xtask app`; manual checks that need a port of their own use 8311–8319. Entries are added with their phases.

## P5.01a: The instrument from its parts

No camera needed: the fake one stands in for it. Build the app and the release server, and write a configuration with the fake camera, in a scratch folder of your own:

```bash
cargo xtask app --smoke
```

```bash
cargo build --release -p tetera-server
```

```bash
printf '[server]\nport = 8311\n[data]\nroot = "%s/data"\n[camera]\ndriver = "fake"\n[objectives]\ncatalogue = "%s/configs/objectives.toml"\n' "$HOME/rig" "$PWD" > ~/rig.toml
```

```bash
target/release/tetera-server --config ~/rig.toml --web web/dist
```

- [ ] The server's `serving` line says `devices=Devices { camera: Fake, stage: Virtual }`, and the GPU's line in the status says "the previews are made on" the GPU.
- [ ] At `http://localhost:8311/`, the Control tab's *Start* shows the fake camera's moving stripes, 640 × 480; jogging the stage doesn't move them.
- [ ] A burst captured from the Control tab opens in the viewer; its metadata says `"simulated": false` and names the devices, `fake` and `virtual`.
- [ ] Settings' Simulator section: loading a sample, or a target, is refused, saying "needs the simulator's camera, and this camera is `fake`". (The section is still shown; P5.03c hides it with a real camera.)
- [ ] Stopped by its process's id, and started again with `clock_rate = 10.0` under `[simulator]` in `~/rig.toml`, it refuses to start: "the camera (`fake`) isn't the simulator's, so the clock runs at real time".
- [ ] With `driver = "tucsen"`, it refuses to start: "the camera's driver `tucsen` isn't in this build yet".
- [ ] `cargo xtask app`, the shipped configuration: the virtual instrument as before, a sample loaded and the H&E live.
- [ ] `cargo run --release -p tetera-api --example rig` prints the refusals, a snapped frame 640 × 480 and a burst of three.

## P5.01b: The camera in WSL: the spike

The camera attached to WSL from an administrator PowerShell on Windows, `usbipd attach --wsl --busid 1-17` (it stays attached until it is unplugged, or WSL or Windows restarts), on the microscope under its brightfield light, the checkerboard on the stage. Tucsen's Linux kit unpacked outside the repository, its `install.sh` run once with sudo, and `5453  EC0B          MIchrome 20` added to `/etc/tucam/tuusb.conf`'s `<VPD>` list. Then, in WSL:

```bash
export TETERA_TUCSEN=1 TETERA_TUCSEN_SDK=~/sdk/tucam/ubuntu18.04_20240628/sdk
```

```bash
cargo run --release -p tetera-tucsen --example probe -- --smoke
```

```bash
cargo run --release -p tetera-tucsen --example probe -- --table --seconds 30
```

```bash
cargo run --release -p tetera-tucsen --example probe -- --mode 0 --bits 16 --seconds 600
```

```bash
cargo run --release -p tetera-tucsen --example probe -- --field
```

```bash
cargo run --release -p tetera-acquire --features cuda --example recorder
```

- [ ] The smoke run names the camera, `5453:ec0b` on a bus of `0x310`, and gives about 72 fps in mode 2 at 8 bits, with no gaps and no broken frames.
- [ ] The table: every mode, at 8 bits and at 16, at least 95% of Windows' rate in [`docs/hardware.md`](../hardware.md); mode 1 at 8 bits may count broken frames, and no other.
- [ ] The 10 minutes: mode 0 at 16 bits, about 7.7 fps throughout, no gaps.
- [ ] The field: modes 1 and 2 see mode 0's field, their edges within 1% of mode 0's.
- [ ] The recorder writes the virtual camera's frames to the scratch disk with none dropped, at the rate `docs/hardware.md` gives.
- [ ] Without `TETERA_TUCSEN_SDK`, the probe finds the kit under `~/sdk/tucam` (from P5.01c), and with no kit there, refuses, saying to put one there or set the variable; set to the kit's top folder instead, it says `libTUCam.so.1` isn't there.
- [ ] Without `TETERA_TUCSEN=1`, `--smoke` says it skipped.

## P5.01c: Devices in WSL2

The camera set up as [`docs/setup/camera.md`](../setup/camera.md) has it, in order: shared once on Windows; the udev rule installed in WSL; the task `Tetera attach camera` registered from `packaging\windows`. Then, in WSL:

```bash
cargo xtask doctor
```

```bash
sudo systemd-run --wait --pipe -p DynamicUser=yes -p SupplementaryGroups=plugdev sh -c 'test -r /dev/bus/usb/002/002 && test -w /dev/bus/usb/002/002 && echo "opens"'
```

with the bus and address that the doctor names, and again without `-p SupplementaryGroups=plugdev`.

- [ ] The doctor's four camera lines are `ok`: the camera at 5000 Mb/s, its device open to this user, the SDK's folder and version `2.0.7.0`, `tuusb.conf` listing `5453:ec0b`.
- [ ] The device is `plugdev`'s, mode 0660 (`ls -l /dev/bus/usb/*/`); the service's user, in `plugdev`, may open it ("opens"); without the group, it may not.
- [ ] Detached from Windows (`usbipd detach --hardware-id 5453:ec0b`), the camera is back in WSL within 10 s, at a new address, five times; the doctor says so.
- [ ] Unplugged and plugged back into its socket, it is back in WSL within 10 s; the doctor says so.
- [ ] After `wsl --shutdown` on Windows, and WSL started again (a terminal opened), the camera is in WSL without a hand on it, and the doctor says so; the task's log (`%LOCALAPPDATA%\Tetera\attach-camera.log`) shows the loop ending, the wait, and the attach.
- [ ] After all of it, `TETERA_TUCSEN=1 cargo run --release -p tetera-tucsen --example probe -- --smoke`: no gaps, no broken frames.
- [ ] Without the camera attached, the doctor's `camera` line says to attach it, `needed on the instrument`, and the doctor still passes.


## P5.03a: The TUCam SDK behind a trait, and sessions

The camera attached, as for P5.01c. In WSL, a session recorded on the camera, then played back:

```bash
cargo run --release -p tetera-tucsen --example probe -- --frames 60 --record target/tucsen-probe/session.jsonl
```

```bash
cargo run -p tetera-tucsen --example probe -- --replay target/tucsen-probe/session.jsonl
```

```bash
TETERA_TUCSEN=1 cargo test -p tetera-tucsen
```

- [ ] The recording prints the camera, `5453:ec0b` on a bus of `0x310`; its three modes by their sizes; its region and its colours' gains; and a run of 60 frames without a gap or a broken frame. The session is a few tens of kB, each frame's line its sizes, seed and time, with no samples.
- [ ] The replay prints the same three lines, and a run of 60 frames at the recorded rate, within a few per cent; it doesn't touch the camera.
- [ ] The session with one call's value changed by hand (the exposure set, say) is refused at that call, naming the call the session holds and the one the probe made.
- [ ] The crate's tests on the camera pass: the probe; one SDK a process and one camera at a time; and a session recorded on the camera and replayed.
- [ ] Without `TETERA_TUCSEN`, `cargo run -p tetera-tucsen --example probe -- --smoke` plays back the crate's session, `tests/sessions/probe.jsonl`.

## P5.03a′: The camera opened

The camera attached, as for P5.01c. In WSL, the camera opened by Tetera's driver from a new profile, then again, then from a session:

```bash
rm -rf target/tucsen-cameras
cargo run --release -p tetera-tucsen --example cameras
```

```bash
cargo run --release -p tetera-tucsen --example cameras -- --record target/tucsen-cameras/opened.jsonl
```

```bash
cargo run -p tetera-tucsen --example cameras -- --replay target/tucsen-cameras/opened.jsonl
```

```bash
TETERA_TUCSEN=1 cargo test -p tetera-tucsen
```

- [ ] From a new profile, the camera opens as the `Tucsen MIChrome 20`, with 48 settings read back as Tetera set them and 7 not offered; automatic exposure and white balance were on, gamma 210, contrast 33, sharpness 25, the red and blue gains 516 and 465, and each line says what it was.
- [ ] Opened again, nothing is changed: the SDK's profile now holds Tetera's settings.
- [ ] The session played back prints the same lines, without the camera.
- [ ] The session with gamma's reading after it was set changed by hand, to 129, is refused, naming gamma, the 128 set and the 129 read.
- [ ] The probe, given the profile Tetera's open left, streams mode 2 at 8 bits at the camera's rate, without a gap or a broken frame.
- [ ] The crate's tests on the camera pass: the camera left as another program might leave it, opened as Tetera sets it; an open recorded and replayed.
- [ ] Without `TETERA_TUCSEN`, `cargo run -p tetera-tucsen --example cameras -- --smoke` plays back the crate's session, `tests/sessions/opened.jsonl`.

## P5.03a″: The camera's capabilities

The camera attached, as for P5.01c. In WSL, the camera opened, its capabilities printed, then from a session:

```bash
cargo run --release -p tetera-tucsen --example cameras
```

```bash
cargo run --release -p tetera-tucsen --example cameras -- --record target/tucsen-cameras/opened.jsonl
```

```bash
cargo run -p tetera-tucsen --example cameras -- --replay target/tucsen-cameras/opened.jsonl
```

```bash
TETERA_TUCSEN=1 cargo test -p tetera-tucsen --test driver -- --nocapture
```

- [ ] The camera's three modes, 5472 × 3648 full, 2736 × 1824 binned 2 × 2 and 1824 × 1216 binned 3 × 3, at 2.4, 4.8 and 7.2 µm a pixel, with their rates; at 8 bits and at 16 in each, the exposure's range, and the gain 0 to 240. Read out in full, the rates are Windows' within 1% and the ranges as `docs/hardware.md` has them; on a link the SDK reads out more slowly, each mode says its share of its full rate, and a line says the readout is slowed.
- [ ] Every mode takes 0.0369 to 4,136 ms, read out in full, and a gain of 0 to 240; RGGB; an ROI in steps of 2 × 2; free-running.
- [ ] Opened again, the settings are as Tetera left them: the capabilities' read put the mode and depth back.
- [ ] The session played back prints the same capabilities, without the camera.
- [ ] The session with mode 1's text changed by hand to `2736 by 1824` is refused, naming mode 1 and its text.
- [ ] The tests on the camera pass, each mode's rate at both depths printed, each within 15% of its capability, the band WSL's clock needs (R11).
- [ ] Without `TETERA_TUCSEN`, `cargo run -p tetera-tucsen --example cameras -- --smoke` plays back the crate's session.

## P5.03a‴: The camera configured

The camera attached, as for P5.01c. In WSL, the camera configured as Try it says, then otherwise, then from a session:

```bash
cargo run --release -p tetera-tucsen --example cameras -- --mode 2 --bits 8 --exposure 5 --gain 10 --roi 0,0,912,608
```

```bash
cargo run --release -p tetera-tucsen --example cameras -- --mode 0 --bits 16 --exposure 30
```

```bash
cargo run --release -p tetera-tucsen --example cameras -- --gain 10.5
```

```bash
cargo run --release -p tetera-tucsen --example cameras -- --mode 1 --roi 1,0,912,608
```

```bash
cargo run --release -p tetera-tucsen --example cameras -- --mode 2 --bits 8 --exposure 5 --gain 10 --roi 0,0,912,608 --record target/tucsen-cameras/configured.jsonl
```

```bash
cargo run -p tetera-tucsen --example cameras -- --mode 2 --bits 8 --exposure 5 --gain 10 --roi 0,0,912,608 --replay target/tucsen-cameras/configured.jsonl
```

```bash
TETERA_TUCSEN=1 cargo test -p tetera-tucsen --test driver each_mode_and_depth_configures
```

- [ ] Try it's configuration reads back: the mode 2, the bit depth 8, the levels read again at 8 bits' 0 and 255, the exposure 5 ms to the nearest row's time, the gain 10, and the ROI 912 × 608 at (0, 0).
- [ ] Mode 0 at 16 bits and 30 ms reads back, the ROI off for the whole 5472 × 3648, the gain as before.
- [ ] A gain of 10.5 is refused, saying the gain comes in steps of 1, and nothing is set; an ROI at an odd column is refused, saying its steps.
- [ ] The session played back configures the same, without the camera.
- [ ] The test on the camera passes: each mode at each depth configured and read back, and three refusals that call nothing.
- [ ] Without `TETERA_TUCSEN`, `cargo run -p tetera-tucsen --example cameras -- --smoke` plays back the crate's session of Try it's configuration.

## P5.03b: Frames from the MIChrome 20

The camera attached to WSL, the kit under `~/sdk/tucam`. Frames streamed from it, the HAL's contract checked on it and recorded, the session played back, and the camera's tests, a long exposure's stop among them:

```bash
cargo run --release -p tetera-tucsen --example cameras -- --mode 2 --bits 8 --exposure 5 --roi 0,0,912,608 --frames 10
```

```bash
cargo run --release -p tetera-tucsen --example cameras -- --mode 0 --bits 16 --exposure 30 --frames 5
```

```bash
cargo run --release -p tetera-tucsen --example cameras -- --contract --record target/tucsen-cameras/contract.jsonl
```

```bash
cargo run -p tetera-tucsen --example cameras -- --contract --replay target/tucsen-cameras/contract.jsonl
```

```bash
TETERA_TUCSEN=1 cargo test --release -p tetera-tucsen --test frames
```

- [ ] Ten frames of 912 × 608 in mode 2 come numbered in order, a frame's time apart, each exposed 5 ms, none dropped; the camera says it started and stopped.
- [ ] Five frames of 5472 × 3648 at 16 bits come in mode 0, as fast as the link allows.
- [ ] Each of the contract's checks holds on the camera, and the session played back holds them again, without it.
- [ ] The camera's tests pass: the contract, a camera opened for each check; a stop during a 3 s exposure returning in under a second, before a frame and after one; and the contract's checks recorded and played back.
- [ ] Without `TETERA_TUCSEN`, `cargo test -p tetera-tucsen --test frames` plays back the crate's session of the contract.

## P5.03b′: Frames checked

The camera attached to WSL, the kit under `~/sdk/tucam`. A minute in each mode at each depth, streamed and checked; a short run recorded and played back; and the camera's test of the same minute:

```bash
cargo run --release -p tetera-tucsen --example stream -- --each --seconds 60
```

```bash
cargo run --release -p tetera-tucsen --example stream -- --mode 2 --bits 8 --exposure 5 --roi 0,0,912,608 --frames 300 --record target/tucsen-stream/stream.jsonl
```

```bash
cargo run -p tetera-tucsen --example stream -- --replay target/tucsen-stream/stream.jsonl
```

```bash
TETERA_TUCSEN=1 cargo test --release -p tetera-tucsen --test frames a_minute -- --nocapture
```

- [ ] Each of the six runs streams a minute within 10% of the rate its rows give, without a gap, a drop or an error; mode 1 at 8 bits says each broken frame it dropped, if any came.
- [ ] The recorded run's 300 frames come without a gap; played back, its 300 frames again, without the camera.
- [ ] The camera's test passes, a line for each mode at each depth.
- [ ] Without `TETERA_TUCSEN`, `cargo run -p tetera-tucsen --example stream -- --smoke` plays back the crate's session of 30 frames.

## P5.03c: The camera unplugged, as the SDK sees it

The camera attached to WSL, the kit under `~/sdk/tucam`, and the Windows task that attaches it running (P5.01c). The camera unplugged while it streams, by `usbipd detach`; the crate's session of it played back; and the camera's test of it:

```bash
cargo run --release -p tetera-tucsen --example cameras -- --mode 2 --bits 8 --exposure 5 --roi 0,0,912,608 --unplug
```

```bash
cargo run --release -p tetera-tucsen --example cameras -- --mode 2 --bits 8 --exposure 5 --roi 0,0,912,608 --unplug --replay crates/tetera-tucsen/tests/sessions/unplugged.jsonl
```

```bash
TETERA_TUCSEN=1 cargo test --release -p tetera-tucsen --test unplugged -- --nocapture
```

- [ ] The camera's device goes within half a second of its last frame, and comes back at another address; no more than the frames in flight come after; the SDK restarts, the camera opens again, and 20 frames stream again.
- [ ] Played back without the camera, the same, the device's times within a few ms of the recording's.
- [ ] The camera's test passes, a restart refused while the camera is open.

## P5.03c′: Reconnecting

The camera attached to WSL, the kit under `~/sdk/tucam`, and the Windows task that attaches it running (P5.01c). A stream the driver reconnects, the camera unplugged by `usbipd detach`; and the camera's tests of it:

```bash
cargo run --release -p tetera-tucsen --example stream -- --mode 2 --bits 8 --exposure 5 --roi 0,0,912,608 --unplug
```

```bash
TETERA_TUCSEN=1 cargo test --release -p tetera-tucsen --test unplugged -- --nocapture --test-threads 1
```

- [ ] The driver says the camera gone within 2 s of its last frame; its device comes back at another address; the driver says it back, and its frames come again into the same sink, within 10 s of its device's return.
- [ ] The camera's tests pass, the driver's among them, the camera set as it was once back.

## P5.03c″: The real camera in the server, and Checkpoint H

The camera attached to WSL, the kit under `~/sdk/tucam`, and the Windows task that attaches it running (P5.01c); a checkerboard on the stage, lit. The instrument's configuration, the MIChrome 20 beside the virtual stage, its data in `.tetera-instrument`:

```bash
cargo xtask app --config configs/instrument.toml --port 8311
```

Open `http://localhost:8311` in a browser on Windows:

- [ ] The camera panel shows the MIChrome 20's modes, 8 or 16 bits, no binning, free-running, and its ranges to four figures; the white balance 1, 1, 1. Settings → Simulator offers the virtual stage's faults alone, and says why.
- [ ] *Start* in Control shows the checkerboard live, unsaturated at a short exposure and gain 0, at the mode's rate on this link.
- [ ] A single frame and a burst are captured into a project, as the Capture section or `capture.capture` asks, the camera streaming again after each as it was set; the burst opens in the Gallery, its frames in full.
- [ ] Unplugged while streaming, by `usbipd detach --hardware-id 5453:ec0b` or by hand, the status bar and the live view say so within 2 s, the status's line "disconnected since …"; plugged in again, it streams within 10 s, set as it was.

And on the camera, without the app:

```bash
TETERA_TUCSEN=1 cargo test --release -p tetera-server --test serve -- the_camera_unplugged --nocapture
```

```bash
cargo run --release -p tetera-api --example rig -- --tucsen
```

- [ ] The server's test passes: said gone within 2 s, streaming again within 10 s of the device's return, set as it was.
- [ ] The rig prints the MIChrome 20's frame, a burst of three, and the camera unplugged and back, each change with its time.

**Checkpoint H is the owner's:** the same, with the camera unplugged and plugged in again by hand, and a look at the live view, a capture and a burst in the app.

## P5.04a: Darks and flats on the real camera

The camera attached to WSL and the kit under `~/sdk/tucam` (P5.01c); a way to darken it, the lamp off or the lens capped; and a clean blank slide. The instrument's configuration, the MIChrome 20 beside the virtual stage:

```bash
cargo xtask app --config configs/instrument.toml --port 8311
```

Open `http://localhost:8311`, fit an objective in Control, set the live view's exposure so a blank slide's brightest colour, green on the MIChrome 20, is about two thirds of full scale, and open Settings → Calibration:

- [ ] The dark's step asks for the light off or the lens capped. Run with the lamp still on: refused, saying the dark's share of full scale above the black level, and to switch the light off or cap the lens. Nothing kept.
- [ ] The lamp off or the lens capped, *Run*: kept, a version made; its report gives the black level, 0 on the MIChrome 20, the offset measured, and each mode's dark at 16 bits.
- [ ] The light on again, the blank slide: the flat's step asks for a first place, then the slide moved by hand. At an exposure that puts the field's brightest colour under 40 %, or over 80 %, of full scale, or saturates it, refused, saying which colour and which way to change it.
- [ ] At about two thirds of full scale, the first place is kept without a version, and the step asks for the second; the slide moved a few millimetres, *Take the second place* makes the flat and its version, or, if more than 5 % of the field moved with the slide, refuses it and asks for the slide cleaned; its report gives both places' levels, the share of sites that moved, and the field's worst 32 × 32 cell with it and without.
- [ ] The live view calibrated with that version is even across the field within 3 %: the flat report's `uniformity.corrected`, each colour's worst cell against its mean.

And on the virtual instrument, without the camera:

```bash
cargo run --release -p tetera-api --example calibrate -- --smoke
```

- [ ] It prints each mode's dark at its deepest bits with its offset from the black level, a dark with a light set by hand left on refused, and the flat at two places, the share of sites that moved under 1 %.

## P5.04b: The pixel size from a checkerboard

The camera attached to WSL and the kit under `~/sdk/tucam` (P5.01c), and the checkerboard slide, the side of one of its squares from its label. The instrument's configuration, the MIChrome 20 beside the virtual stage:

```bash
cargo xtask app --config configs/instrument.toml --port 8311
```

Open `http://localhost:8311`, fit an objective in Control, put the checkerboard under it, filling the field and in focus, its clear squares well below saturation, and open Settings → Calibration, the pixel's step:

- [ ] The step asks for a checkerboard and the side of one of its squares; *Run* waits for the side.
- [ ] The side given, *Run*: a version made, its pixel within 3 % of the nominal, the sensor's 2.4 µm over the objective's magnification; the step says the pixel, the nominal and their ratio, and the side.
- [ ] The current set's geometry has the checkerboard, its side, the two periods and the board's angle, its angle 0 and its affine the pixel's; the report's two periods within 1 % and the diagonals within 0.5° of right angles.
- [ ] The board well out of focus, or the slide taken away: refused, saying no grid stands out, or the field is even; no version made.
- [ ] Each objective at hand, the same: within 3 % of its nominal.

And on the virtual instrument, without the camera:

```bash
cargo run --release -p tetera-api --example checkerboard -- --smoke
```

- [ ] It prints the pixel at 5× and 10×, the camera mounted at 0.6° and at 30°, each within 0.2 % of the truth, the board's angle the mounting's less; at 20× and 50× the small sensor's field refused, too few squares or no grid; the blank field refused as even, and the board 300 µm out of focus as no grid standing out.

## P5.06a: The raw path and the preview at the camera's rate

The camera attached to WSL and the kit under `~/sdk/tucam` (P5.01c); nothing else holding the camera, the app's server stopped. About 20 minutes, 10 of them the recorder:

```bash
TETERA_TUCSEN=1 cargo xtask perf --camera
```

- [ ] The recorder: every frame of mode 0 at 8 bits kept for 10 minutes, none missing, the driver's drops none, the camera never held; written at the sensor's rate, a byte a sample; the disk never holding more than two segments of its log.
- [ ] The preview's stream in modes 0 and 1: the client gets at least 98 % of the camera's frames; exposure end to receipt within 100 ms at the 95th percentile, or explained by the readout; each frame's `times_estimated` true.
- [ ] The page in modes 0 and 1: exposure end to paint within 100 ms at the 95th percentile, or explained; at least 95 % of the camera's frames painted.
- [ ] `docs/performance/m5-camera-baseline.md` written, each budget met or explained.
- [ ] Without the camera asked for, `cargo xtask perf --camera` runs nothing, says each budget not measured, leaves the baseline as it was, and fails.

And the example alone, its smoke:

```bash
TETERA_TUCSEN=1 cargo run --release -p tetera-api --features cuda --example camera-budgets -- --smoke
```

- [ ] 20 s of the recorder and 5 s of each mode's preview, as above; without `TETERA_TUCSEN=1`, no camera opened, and said so.

## P5.06b: The GPU, memory and several clients

The camera attached to WSL and the kit under `~/sdk/tucam` (P5.01c); nothing else holding the camera, the app's server stopped. About 70 minutes, 60 of them the soak:

```bash
cargo xtask soak --camera --minutes 60
```

- [ ] The camera in mode 0 at 8 bits beside the virtual stage; three pages on the MJPEG stream throughout, asking every frame, three a second and one.
- [ ] Cycles of a capture, a burst of 20 and a z-scan, none failed, each followed by a minute of the live view alone.
- [ ] In those minutes each page at least four fifths of what it asked, or of the camera's rate if less.
- [ ] Every series flat: memory, VRAM, handles, threads, disk, and the workers' and shared memory, both nothing; the status never at Fault.
- [ ] The GPU's clocks said, their medians against their most and each power state's share.

Then the three pages in the example, and the doctor:

```bash
TETERA_TUCSEN=1 cargo run --release -p tetera-api --features cuda --example camera-budgets -- --smoke
cargo xtask doctor
```

- [ ] After the recorder and each mode's preview, three pages at once in mode 0, each at least 80 % of what it asked; each frame copied to the GPU once, and taken again by the others.
- [ ] Mode 0's stages shorter than P5.06a's 62 ms: the copy from pinned memory, the ISP, the JPEG.
- [ ] The doctor's `gpu clock`: the clock now, and the camera's soak's under load, warned of if its median was under half its most.

And the VRAM limit, broken on purpose, on the simulator:

```bash
cargo xtask soak --minutes 5 --leak-vram
```

- [ ] The VRAM grows, past its 64 MiB an hour, and the soak fails.


## P5.06c: The live view steadied

The camera attached to WSL and the kit under `~/sdk/tucam` (P5.01c); nothing else holding the camera, the app's server stopped; a slide of tissue in focus at 20×, the lamp on. About 10 minutes.

```bash
TETERA_TUCSEN=1 cargo run --release -p tetera-api --features cuda --example steady -- --camera
```

- [ ] In the live mode and in mode 0, at 1 ms, two pages at once, one steadied and one not, both at 1600 × 1100.
- [ ] The steadied page straight within 2 s in the live mode and 5 s in mode 0, its frames moving under a fifth of the raw page's from frame to frame.
- [ ] What the steadier measured near the hunt's: 49.9 Hz, about 5 × 3 frame pixels in mode 0 and half that in the live mode, binned 2 × 2.
- [ ] Its time under 10 ms a frame in each mode.

Then the app on the camera, by hand:

```bash
cargo xtask app --config configs/instrument.toml
```

- [ ] The live view still, its reading "Steadied: … px at … Hz, and straightened" within a few seconds of starting it, in mode 1 and in mode 0.
- [ ] The **Steady** switch off: the view shakes as before, the reading says off; on again, still again. Reloading the page keeps the switch as it was left.
- [ ] Moving the slide by hand, the stage being virtual, or the focus: the reading says passed through while it moves, and the view is still again soon after it stops.
- [ ] A change of mode with the page open: still again in the other mode, without the switch flicked.
- [ ] The glass beyond the tissue: passed through, not smeared.


## P5.06d: Captures straightened

As P5.06c's: the camera attached to WSL, nothing else holding it, the app's server stopped; a slide of tissue in focus at 20×, the lamp on. About 10 minutes.

```bash
TETERA_TUCSEN=1 cargo run --release -p tetera-api --features cuda --example straighten -- --camera
```

- [ ] A burst of 24 frames and a scan of 9 planes, at 1 ms in mode 0, each into two datasets, the second named "(raw)".
- [ ] Every frame straightened, none left as it came.
- [ ] The vibration near 50 Hz, its amplitude about the same in every frame.
- [ ] At the vibration's frequency, the strips of the straightened move under a fifth of the raw's. What is left in all is more, as another vibration, near 29.5 Hz, stays.

Then the app on the camera, by hand:

```bash
cargo xtask app --config configs/instrument.toml
```

- [ ] In the Scan tab, **Straighten against the vibration** is off at first. On, the plan's time grows by about half a second a tile.
- [ ] A small scan with it on: the job's log says how many tiles were straightened, and the raw's dataset; the Gallery lists both.
- [ ] The two opened one after the other at 100 %, at a straight edge or a sharp nucleus: the raw's is wavy down the frame, the straightened's isn't, and its colours are the same.
- [ ] A scan over bare glass with it on: it ends as usual, its tiles left as they came.
