# Milestone 1: manual tests

How to try each phase by hand, and each checkpoint's demo. The agent runs each phase's entry and records the result in the phase's notes; the owner runs each checkpoint's (ADR-0001).

Every entry runs in WSL, in `~/repos/Tetera`, on the phase's branch.

## P1.01: Workspace and gates

- **Prerequisites:** the toolchain of [docs/setup/toolchain.md](../setup/toolchain.md); a fresh clone of the phase's branch.
- [ ] `cargo xtask doctor` — expect every line needed now to say `ok`, and the last line `Everything needed now is here.`
- [ ] `cargo xtask layering` — expect `The layer rules hold.`
- [ ] `cargo xtask gate quick` — expect five steps to pass, within 90 seconds once built, and a `summary:` line naming `target/gates/<time>-quick/summary.md`.
- [ ] `cargo xtask gate phase` — expect `fmt`, `layering`, `clippy`, `tests`, `smoke tetera-core/hello`, `docs`, `deny` and `stress` to pass, and `cuda` and `python` to be skipped with their reasons.
- [ ] Open the phase gate's `summary.md` — expect what the change reaches and why, and each step with its result, time and reason.
- [ ] Add `tetera-hal`, a crate with `[lints] workspace = true`, and make `tetera-core` depend on it; run `cargo xtask gate quick` — expect `layering` to fail with ``tetera-core` (L0) depends on `tetera-hal` (L2), a higher layer.`. Undo it.
- [ ] Remove `[lints]` and `workspace = true` from `crates/tetera-core/Cargo.toml`; run `cargo xtask layering` — expect ``tetera-core` must take the workspace's lints…`. Undo it.
- [ ] Commit, then `cargo xtask gate checkpoint` — expect one `fresh clone` step to pass, naming the clone's own summary.
- [ ] In VS Code over Remote-WSL, set a breakpoint in `crates/tetera-core/examples/hello.rs`, choose **Debug an example**, accept `tetera-core` and `hello`, and press F5 — expect it to stop at the breakpoint.
- **Result:** see the [notes](notes/P1.01-workspace-and-gates.md#manual-test).

## P1.02: Core types and logging

- **Prerequisites:** the phase's branch, built.
- [ ] `cargo run -p tetera-core --example core_tour` — expect:
  - 25,000 µm of travel as 10,417 sensor pixels;
  - pixel (5472, 3648) at about (1261.118, 2177.389) µm, and back to (5472, 3648) px;
  - the ROI clipped to 472 × 648;
  - a 5000.0 µm move;
  - the clock's UTC time, today, and its drift within the limit;
  - two IDs in order;
  - `capturing a burst: setting the exposure: the camera is streaming (kind busy)`.
- [ ] `cargo run -p tetera-log --example log_tour` — expect six coloured lines on standard error, then the ring's six records from `trace` to `critical`, and the JSON file's path. That file holds six JSON lines, the last with `"level":"critical"`.
- [ ] `cargo run -p tetera-log --example log_tour -- --journald`, then `journalctl -t tetera-log-tour -o json -n 6` — expect priorities 7, 7, 6, 4, 3 and **2** for the critical record, with `FREE_GB=0` and the other fields. Nothing on standard error, since journald has the records.
- [ ] `RUST_LOG=warn cargo run -p tetera-log --example log_tour` — expect only the warn, error and critical records in the ring (the smoke check would fail with this filter, so don't pass `--smoke`).
- **Result:** see the [notes](notes/P1.02-core-types-and-logging.md#manual-test).

## P1.03: The frame model

- **Prerequisites:** the phase's branch, built; about 1 GB of free memory.
- [ ] `cargo run -p tetera-core --example frame_pool` — expect:
  - `39.9 MB each, 639 MB in all`;
  - lines from three consumers reading frames 0, 12, 24 and 36, with row means of 0, 3084, 2056 and 1028 (the frame's level × 257);
  - `48 taken, 16 allocated`;
  - `With all 16 lent, a 17th: all 16 frames of the pool were still in use after 200 ms.`;
  - `Once they come back, a frame is lent at once.`
- [ ] Watch its memory with `/usr/bin/time -v cargo run -q -p tetera-core --example frame_pool` — expect a peak near 640 MB however many frames pass through: the pool doesn't grow.
- **Result:** see the [notes](notes/P1.03-the-frame-model.md#manual-test).

## P1.04a: Compute backends

- **Prerequisites:** the phase's branch; the CUDA toolkit 13.3 in WSL ([toolchain.md](../setup/toolchain.md#the-cuda-toolkit-from-p104a)).
- [ ] `cargo run -p tetera-compute --example compute_info --features cuda` — expect:
  - `Backend: CUDA: CUDA on NVIDIA GeForce RTX 3070 Ti Laptop GPU, device 0`;
  - compute capability 8.6, 8.0 GiB, and the driver running CUDA up to 13.5;
  - `works` for pinned memory, cuFFT, NVRTC, nvJPEG and IPC memory handles.
- [ ] `cargo run -p tetera-compute --example compute_info` — expect `Backend: CPU: this build has no `cuda` feature`, and each feature not tried.
- [ ] `TETERA_FORCE_CPU=1 cargo run -p tetera-compute --example compute_info --features cuda` — expect `Backend: CPU: TETERA_FORCE_CPU is set`.
- [ ] `TETERA_CUDA=1 cargo test -p tetera-compute --features cuda -- --nocapture` — expect every test to pass, the feature table printed, and no test saying `skipped`.
- [ ] `cargo xtask doctor` — expect `nvcc` and `nvidia-smi` to say `ok`.
- **Result:** see the [notes](notes/P1.04a-compute-backends.md#manual-test).

## P1.04b: Kernels and the twin harness

- **Prerequisites:** the phase's branch; the CUDA toolkit 13.3 in WSL ([toolchain.md](../setup/toolchain.md#the-cuda-toolkit-from-p104a)).
- [ ] `cargo run --release -p tetera-compute --example twin_scale --features cuda` — expect:
  - `Backend: CUDA: CUDA on NVIDIA GeForce RTX 3070 Ti Laptop GPU, device 0`;
  - a full frame, 19,961,856 samples, timed on the CPU and in the kernel, `from nvcc's fat binary`;
  - `Twins:   19961856 values, 0 beyond the tolerance; identical`.
- [ ] `NVCC=none cargo run --release -p tetera-compute --example twin_scale --features cuda` — expect a build warning that `nvcc wasn't found`, `from NVRTC's PTX`, and the twins still identical.
- [ ] `cuobjdump --list-elf --list-ptx $(ls -t target/release/build/tetera-compute-*/out/scale.fatbin | head -1)` — expect cubins for `sm_75`, `sm_80`, `sm_90`, `sm_100`, `sm_110` and `sm_120`, and PTX for `sm_120`.
- [ ] `cargo run -p tetera-compute --example twin_scale -- --smoke` — expect `Backend: CPU: this build has no `cuda` feature`, the CPU's time and mean, and `smoke: ok`.
- [ ] `TETERA_CUDA=1 cargo test -p tetera-compute --features cuda` — expect every test to pass, with none saying `skipped`.
- [ ] `cargo test -p tetera-compute budget` — expect the budget tests to pass, among them a request beyond a budget refused as `Busy`.
- **Result:** see the [notes](notes/P1.04b-kernels-and-the-twin-harness.md#manual-test).

## P1.05a: Bayer and demosaic

- **Prerequisites:** the phase's branch; the CUDA toolkit 13.3 in WSL ([toolchain.md](../setup/toolchain.md#the-cuda-toolkit-from-p104a)).
- [ ] `cargo run --release -p tetera-imaging --example demosaic --features cuda` — expect:
  - `Backend: CUDA: CUDA on NVIDIA GeForce RTX 3070 Ti Laptop GPU, device 0`, and a 5472 × 3648 frame;
  - a time on the CPU and on CUDA for the superpixel, bilinear and Malvar-He-Cutler;
  - Malvar-He-Cutler's PSNR above bilinear's, and `twins identical` for both.
- [ ] Open `target/demosaic/pattern.ppm`, `bilinear.ppm` and `malvar-he-cutler.ppm` in an image viewer — expect the zone plate's rings in each, bilinear's the softer.
- [ ] `cargo run -p tetera-imaging --example demosaic -- --smoke --out target/demosaic-smoke` — expect `CPU: this build has no `cuda` feature`, `-` for CUDA, the PSNRs, and `smoke: ok`. Its files hold the whole 640 × 480 frame: hue ramps, the zone plate, and colour bars.
- [ ] `TETERA_CUDA=1 cargo test -p tetera-imaging --features cuda` — expect every test to pass, with none saying `skipped`.
- **Result:** see the [notes](notes/P1.05a-bayer-and-demosaic.md#manual-test).

## P1.05b: Binning, resize, display transform and JPEG

- **Prerequisites:** the phase's branch; the CUDA toolkit 13.3, `cmake` and `nasm` in WSL ([toolchain.md](../setup/toolchain.md#in-wsl-ubuntu-2404)).
- [ ] `cargo xtask doctor` — expect `cmake` and `nasm` to say `ok`.
- [ ] `cargo run --release -p tetera-imaging --example demosaic --features cuda` — expect, after P1.05a's table, the preview's:
  - a time on the CPU and on CUDA for binning, demosaicking, resizing and the display transform;
  - JPEG at 10 ms or less;
  - `Twins:   the 8-bit previews identical`.
- [ ] Open `target/demosaic/preview.jpg` — expect 1920 × 1280: the hue ramps, the zone plate, and the colour bars, brighter than linear (sRGB). The zone plate's finest rings fade to grey, without moiré.
- [ ] `cargo run -p tetera-imaging --example demosaic -- --smoke` — expect `-` for every CUDA time, a JPEG's size, and `smoke: ok`.
- [ ] `TETERA_CUDA=1 cargo test -p tetera-imaging --features cuda` — expect every test to pass, with none saying `skipped`.
- **Result:** see the [notes](notes/P1.05b-binning-resize-display-transform-and-jpeg.md#manual-test).

## P1.06a: Dark, flat and colour

- **Prerequisites:** the phase's branch; the CUDA toolkit 13.3, `cmake` and `nasm` in WSL.
- [ ] `cargo run --release -p tetera-imaging --example isp --features cuda` — expect, for `full` (5472 × 3648) and `binned` (2736 × 1824):
  - each stage's time on the CPU and on CUDA, `-` for reducing a full frame;
  - `Twins:      the previews identical`.
- [ ] Open `target/isp/isp-full.jpg` and `isp-binned.jpg` — expect the test pattern: the white bar grey, not tinted, and the corners as bright as the centre.
- [ ] `cargo run -p tetera-imaging --example isp -- --smoke` — expect `-` for every CUDA time and `smoke: ok`.
- [ ] `TETERA_CUDA=1 cargo test -p tetera-imaging --features cuda` — expect every test to pass, with none saying `skipped`.
- **Result:** see the [notes](notes/P1.06a-dark-flat-and-colour.md#manual-test).

## P1.06b: The fused kernel

- **Prerequisites:** the phase's branch; the CUDA toolkit 13.3, `cmake` and `nasm` in WSL.
- [ ] `cargo run --release -p tetera-imaging --example isp --features cuda` — expect, for `full` and `binned`, a `Fused` row with the fused kernel's time, 10 ms or less for `full`, and `Twins:      the previews identical, fused and unfused`.
- [ ] `TETERA_CUDA=1 cargo test -p tetera-imaging --features cuda fused` — expect the fused kernel to match the chain over 60 random cases and from full frames.
- [ ] `NVCC=none TETERA_CUDA=1 cargo test -p tetera-imaging --features cuda fused` — expect the same through NVRTC, which compiles `fused.cu` with its header inlined.
- **Result:** see the [notes](notes/P1.06b-the-fused-kernel.md#manual-test).

## P1.07a: Denoise

- **Prerequisites:** the phase's branch; the CUDA toolkit 13.3, `cmake` and `nasm` in WSL.
- [ ] `cargo run --release -p tetera-imaging --example denoise --features cuda` — expect:
  - the temporal mean of 8 raising the PSNR by about 9 dB;
  - the bilateral filter raising it too;
  - a time for each on the CPU and on CUDA, with no error, since each CUDA result is checked against the CPU's.
- [ ] `cargo run -p tetera-imaging --example denoise -- --smoke` — expect `-` for CUDA and `smoke: ok`.
- [ ] `TETERA_CUDA=1 cargo test -p tetera-imaging --features cuda denoise` — expect every test to pass.
- **Result:** see the [notes](notes/P1.07a-denoise.md#manual-test).

## P1.07b: PSFs and Richardson–Lucy

- **Prerequisites:** the phase's branch; `cmake` and `nasm` in WSL. No GPU is needed.
- [ ] `cargo run --release -p tetera-imaging --example deconvolve` — expect:
  - the RMS error against the specimen falling over the first iterations, plain and with total variation, then the plain one rising again;
  - a least error below the image's, for each, and for the 3D stack;
  - `specimen.jpg`, `image.jpg` and `deconvolved.jpg` in `target/deconvolve`, the last with sharper beads and discs than the image.
- [ ] `cargo run -p tetera-imaging --example deconvolve -- --smoke` — expect `smoke: ok`.
- [ ] `cargo test -p tetera-imaging -- psf:: deconvolve::` — expect every test to pass.
- **Result:** see the [notes](notes/P1.07b-psfs-and-richardson-lucy.md#manual-test).

## P1.07c: Richardson–Lucy on the GPU

- **Prerequisites:** the phase's branch; the CUDA toolkit 13.3, with cuFFT, `cmake` and `nasm` in WSL.
- [ ] `cargo run --release -p tetera-imaging --example deconvolve --features cuda` — expect:
  - P1.07b's table on the CPU;
  - then the 2D and 3D cases on CUDA, each faster than on the CPU, with a relative RMS difference far below 1e-3, and no error, since the example checks the spec's tolerance;
  - then 20 iterations at 5,472 × 3,648 timed on CUDA.
- [ ] `cargo run -p tetera-imaging --example deconvolve -- --smoke` — expect `CUDA: not in this build` and `smoke: ok`.
- [ ] `TETERA_CUDA=1 cargo test -p tetera-imaging --features cuda deconvolve` and the same for `tetera-compute` — expect every test to pass.
- **Result:** see the [notes](notes/P1.07c-richardson-lucy-on-the-gpu.md#manual-test).

## P1.08a: The pipeline model

- **Prerequisites:** the phase's branch.
- [ ] `cargo run --release -p tetera-pipeline --example recipe` — expect:
  - the registry's two nodes, `tetera.crop` and `tetera.statistics`;
  - `broken on purpose` refused with six problems, each naming where it is: bad parameters, an unknown node, an unfed input, a cycle, a type mismatch, an output from nowhere;
  - `crop and measure` run, crop before measure, with each channel's statistics.
- [ ] `cargo run -p tetera-pipeline --example recipe -- crates/tetera-pipeline/recipes/broken.json` — expect the six problems and an error exit; with `crop-and-measure.json`, its order.
- [ ] `cargo test -p tetera-pipeline` — expect every test to pass.
- **Result:** see the [notes](notes/P1.08a-the-pipeline-model.md#manual-test).

## P1.08b: The raw path's nodes

- **Prerequisites:** the phase's branch; the CUDA toolkit 13.3, `cmake` and `nasm` in WSL.
- [ ] `cargo run --release -p tetera-pipeline --example recipe --features cuda` — expect, after P1.08a's output:
  - the live chain's nodes in order, from `less_dark` to `jpeg`;
  - a time on the CPU and on CUDA, each saying the preview is the ISP's own, exactly, with no error;
  - `target/recipe/preview.jpg`: the test pattern, its corners as bright as its centre, its colours balanced.
- [ ] `cargo run -p tetera-pipeline --example recipe -- --smoke` — expect the live chain on the CPU alone and `smoke: ok`.
- [ ] `TETERA_CUDA=1 cargo test -p tetera-pipeline --features cuda` — expect every test to pass.
- **Result:** see the [notes](notes/P1.08b-the-raw-paths-nodes.md#manual-test).

## P1.08c: GPU residency and fusion

- **Prerequisites:** the phase's branch; the CUDA toolkit 13.3, `cmake` and `nasm` in WSL.
- [ ] `cargo run --release -p tetera-pipeline --example recipe --features cuda` — expect, for the live chain:
  - the fused kernel taking the place of `less_dark`, `even`, `rgb`, `small` and `colour`;
  - three timed rows, the CPU, CUDA node by node and CUDA fused, CUDA well under the CPU and fused a little under node by node;
  - on CUDA, 1 up and 1 down a run, about 47 MB, and each preview the ISP's own, with no error.
- [ ] `cargo run -p tetera-pipeline --example recipe -- --smoke` — expect the CPU row alone and `smoke: ok`.
- [ ] `TETERA_CUDA=1 cargo test -p tetera-pipeline --features cuda` — expect every test to pass.
- **Result:** see the [notes](notes/P1.08c-gpu-residency-and-fusion.md#manual-test).

## P1.08d: Denoise and deconvolution nodes, and live runs

- **Prerequisites:** the phase's branch; the CUDA toolkit 13.3, `cmake` and `nasm` in WSL.
- [ ] `cargo run --release -p tetera-pipeline --example recipe --features cuda` — expect, last, a live run of 29 frames at 14.5 fps on each backend: on CUDA, node by node and fused, every frame run at 14.5 fps; on the CPU, about half giving way to a later one; no errors.
- [ ] `cargo run -p tetera-pipeline --example recipe -- --smoke` — expect the live run on the CPU alone and `smoke: ok`.
- [ ] `TETERA_CUDA=1 cargo test -p tetera-pipeline --features cuda` — expect every test to pass.
- **Result:** see the [notes](notes/P1.08d-denoise-and-deconvolution-nodes-and-live-runs.md#manual-test).

## P1.08e: Batch runs and tiling

- **Prerequisites:** the phase's branch; the CUDA toolkit 13.3, `cmake` and `nasm` in WSL.
- [ ] `cargo run --release -p tetera-pipeline --example recipe --features cuda` — expect, last, four frames written to `target/recipe/frames` and read back, the `denoise` recipe's reach, and a time whole and in tiles of 1,024 × 1,024, the two the same exactly, with no error.
- [ ] `cargo run -p tetera-pipeline --example recipe -- --smoke` — expect two small frames, whole and tiled the same, and `smoke: ok`.
- [ ] `TETERA_CUDA=1 cargo test -p tetera-pipeline --features cuda tile::` — expect every test to pass.
- **Result:** see the [notes](notes/P1.08e-batch-runs-and-tiling.md#manual-test).

## P1.09a: The camera

- **Prerequisites:** the phase's branch.
- [ ] `cargo run -p tetera-hal --example hal-fakes` — expect the fake camera's two modes; its configuration as JSON; a snap of 640 × 480; about 28 frames streamed in a second, with 2 dropped on purpose; 3 frames for 3 software triggers; a snap failing once disconnected; and its events in order.
- [ ] `cargo run -p tetera-hal --example hal-fakes -- --smoke` — expect `smoke: ok`.
- [ ] `cargo test -p tetera-hal` — expect 20 tests to pass.
- **Result:** see the [notes](notes/P1.09a-the-camera.md#manual-test).

## P1.09b: The stage, the objectives and the light

- **Prerequisites:** the phase's branch.
- [ ] `cargo run -p tetera-hal --example hal-fakes` — after the camera's part, expect the fake stage's axes; a move of about 0.2 s, read partway along its line; a move by −1 mm; a jog of about 250 µm; a move beyond the travel refused; a stall halfway into alarm, then homed; its events in order; the four Mitutoyo objectives from `configs/objectives.toml`, the 20× fitted and a 40× refused; and the light as set, an intensity of 1.5 refused.
- [ ] `cargo run -p tetera-hal --example hal-fakes -- --smoke` — expect `smoke: ok`.
- [ ] `cargo test -p tetera-hal` — expect 52 tests to pass.
- **Result:** see the [notes](notes/P1.09b-the-stage-the-objectives-and-the-light.md#manual-test).

## P1.10a: The simulated clock and motion profiles

- **Prerequisites:** the phase's branch.
- [ ] `cargo run -p tetera-sim --example sim-clock` — expect about 100 ms on the clock for 100 ms of the host's at 1×, and about 1,000 ms at 10×; a thread woken at 50 ms by five steps of 10 ms; a move of 2,256 µm in 300 ms, sampled every 20 ms: speeding up, cruising at 11.28 mm/s, slowing, and at (2000, 1000, 300) µm at the end; held at 100 ms, at rest at (1000, 500, 150) µm.
- [ ] `cargo run -p tetera-sim --example sim-clock -- --smoke` — expect `smoke: ok`.
- [ ] `cargo test -p tetera-sim` — expect 15 tests to pass.
- **Result:** see the [notes](notes/P1.10a-the-simulated-clock-and-motion-profiles.md#manual-test).

## P1.10b: The virtual stage

- **Prerequisites:** the phase's branch.
- [ ] `cargo run -p tetera-sim --example virtual-stage` — expect, in stepped time, a move to (5000, 2000, 500) µm every 50 ms: Run until 350 ms, then Idle, its latest report up to 25 ms behind the stage itself. Then at 1×: the same move in about 365 ms; a jog stopped after 200 ms; homing in about 1.9 s; a stall halfway to x = 8 mm, in alarm; a hard limit while jogging; a target beyond the soft limits refused; and its events in order.
- [ ] `cargo run -p tetera-sim --example virtual-stage -- --smoke` — expect the second part at 10×, and `smoke: ok`.
- [ ] `cargo test -p tetera-sim` — expect 31 tests to pass.
- **Result:** see the [notes](notes/P1.10b-the-virtual-stage.md#manual-test).

## P1.11a: The H&E sample, on the CPU

- **Prerequisites:** the phase's branch.
- [ ] `cargo run --release -p tetera-sim --example he-sample` — expect seven PNGs in `target/he-sample/`, each with its time: a 2 mm overview, fields at 5×, 20× and 50×, three depth slices through a nucleus, the middle one darkest, and a fold at 5×. Look at each: tissue with bare glass between; stroma with nuclei; glands with lumens; vessels with red cells; fat; at 50×, collagen fibrils and nuclei with chromatin.
- [ ] `cargo run --release -p tetera-sim --example he-sample -- --smoke` — expect `smoke: ok`.
- [ ] `cargo test -p tetera-sim` — expect 53 tests to pass.
- **Result:** see the [notes](notes/P1.11a-the-he-sample-on-the-cpu.md#manual-test).

## P1.11b: The H&E sample on the GPU, and its tiles

- **Prerequisites:** the phase's branch; the CUDA toolkit 13.3 in WSL, and the GPU.
- [ ] `cargo run --release -p tetera-sim --features cuda --example he-sample` — expect each view on the GPU too, about 9 to 19 times as fast as on the CPU, within about 5e-4 OD of it, each written as `-gpu.png` beside the CPU's; then a field of 3 × 3 tiles: 9 made, then 9 found, then moved a column at a time, 3 made each time and, once the cache of 12 is full, 3 let go. Compare a `-gpu.png` with its CPU twin: the same image.
- [ ] `cargo run --release -p tetera-sim --features cuda --example he-sample -- --smoke` — expect `smoke: ok`.
- [ ] `TETERA_CUDA=1 cargo test -p tetera-sim --features cuda` — expect 63 tests to pass.
- **Result:** see the [notes](notes/P1.11b-the-he-sample-on-the-gpu-and-its-tiles.md#manual-test).

## P1.12a: Optics and light: the field the sensor sees

- **Prerequisites:** the phase's branch; the CUDA toolkit 13.3 in WSL, and the GPU.
- [ ] `cargo run --release -p tetera-sim --features cuda --example virtual-optics` — expect the field at 5×, 20× and 50× with one, two and three depth groups; through focus at 50×, sharpest at 2 µm and a blur at 10; under a cool, uneven light; then the full 5472 × 3648 field on the GPU at each objective, cold, still and moving, still within 40 ms. Look at the PNGs in `target/virtual-optics/`: nuclei soft at 50×, as its NA allows; a warm cast from the uncorrected 3,200 K light.
- [ ] `cargo run --release -p tetera-sim --example virtual-optics -- --smoke` — expect `smoke: ok`.
- [ ] `TETERA_CUDA=1 cargo test -p tetera-sim --features cuda` — expect 77 tests to pass.
- **Result:** see the [notes](notes/P1.12a-optics-and-light-the-field-the-sensor-sees.md#manual-test).

## P1.12b: The sensor and motion

- **Prerequisites:** the phase's branch; the CUDA toolkit 13.3 in WSL, and the GPU.
- [ ] `cargo run --release -p tetera-sim --features cuda --example virtual-sensor` — expect raw frames at 20× still, in 8 bits, drifting, skewed by the rolling shutter (about 190 pixels top to bottom) and dim at a gain of 16; the noise on an even field within a few per cent of the model's mean and variance at each level of light; then the full 5472 × 3648 raw frame on the GPU, still and moving, within 40 ms, and the GPU's sensor differing from the CPU's in a handful of counts of 20 million. Look at the PNGs in `target/virtual-sensor/`: the moving frame smeared along x, the skewed one sheared, the dim one grainy.
- [ ] `cargo run --release -p tetera-sim --example virtual-sensor -- --smoke` — expect `smoke: ok`.
- [ ] `cargo run --release -p tetera-sim --features cuda --example virtual-optics` — expect the full field at 50× within 40 ms moving as well as still.
- [ ] `TETERA_CUDA=1 cargo test -p tetera-sim -p tetera-compute --features tetera-sim/cuda` — expect 93 tests to pass in `tetera-sim` and 91 in `tetera-compute`.
- **Result:** see the [notes](notes/P1.12b-the-sensor-and-motion.md#manual-test).

## P1.12c: The virtual camera

- **Prerequisites:** the phase's branch; the CUDA toolkit 13.3 in WSL, and the GPU.
- [ ] `cargo run --release -p tetera-sim --features cuda --example virtual-camera` — expect the virtual MIChrome 20 on the GPU, 5472 × 3648, live in mode 0 at 14.49 fps while the stage jogs at 1 mm/s, with none or few frames dropped; then jogging at 100 to 1,000 µm/s, each frame made within 40 ms up to 250 µm/s; then each mode at each bit depth at its rate (7.24 and 14.49; 26.57 and 53.14; 33.87 and 67.26 fps), none dropped, each still frame made within 40 ms. Look at the JPEGs in `target/virtual-camera/`: H&E at 20×, smeared along the jog and sheared by the rolling shutter.
- [ ] `cargo run --release -p tetera-sim --example virtual-camera -- --smoke` — expect each mode at its rate on a small sensor on the CPU, and `smoke: ok`.
- [ ] `TETERA_CUDA=1 cargo test -p tetera-sim --features cuda -- camera::` — expect the camera's tests to pass, the contract suite on the CPU and the GPU among them.
- **Result:** see the [notes](notes/P1.12c-the-virtual-camera.md#manual-test).

## Checkpoint A: the virtual instrument renders H&E live

The owner runs this at Checkpoint C, with B's and C's; the agent ran and recorded it at P1.12c, under the owner's standing approval.

- **Prerequisites:** `main` after P1.12c; the CUDA toolkit 13.3 in WSL, and the GPU.
- [ ] `cargo xtask gate checkpoint` — expect G2 to pass on a fresh clone: every suite, every example's smoke run, and the CUDA steps.
- [ ] `cargo run --release -p tetera-sim --features cuda --example he-sample` — expect the H&E sample's PNGs in `target/he-sample/`. Judge them plausible: tissue, stroma, glands, nuclei with chromatin, red cells in vessels, at 5×, 20× and 50×.
- [ ] `cargo run --release -p tetera-sim --features cuda --example virtual-optics` — expect the field through each objective and through focus, sharpest at 2 µm, with the full field on the GPU within 40 ms still and moving.
- [ ] `cargo run --release -p tetera-sim --features cuda --example virtual-sensor` — expect raw frames still, smeared, skewed and grainy, and the noise against the model.
- [ ] `cargo run --release -p tetera-sim --features cuda --example virtual-camera` — expect live H&E at the camera's rates while the stage jogs, as in P1.12c's entry. Look at the JPEG strip.
- **Result:** see the [notes](notes/P1.12c-the-virtual-camera.md#checkpoint-a).
## P1.13a: The server, configuration and systemd

- **Prerequisites:** the phase's branch; systemd in WSL (`/etc/wsl.conf`); the GPU for the full sensor.
- [ ] `cargo run --release -p tetera-server` — expect `serving url=http://127.0.0.1:8310 backend=cuda sensor=[5472, 3648]`, then teta-wot's `serving 2 Things`.
- [ ] `curl http://127.0.0.1:8310/system/platform`, then `system/compute`, `system/memory` and `system/disks` — expect the kernel, Ubuntu, WSL's version; the RTX 3070 Ti and the full sensor; the memory; the data and scratch roots' disk.
- [ ] `curl http://127.0.0.1:8310/simulation/sample`, then `POST simulation/load` with `{"seed": 8}`, `POST simulation/unload`, and `POST simulation/inject` with `{"imperfection": "stage_alarm"}` — expect seed 7, then 8, then `null`; each invocation `completed`.
- [ ] On Windows, open <http://localhost:8310/docs> — expect the interactive docs, with `system` and `simulation`.
- [ ] `cargo run -p tetera-server -- --check`, and again with a configuration that has `prot = 1` under `[server]` — expect the configuration printed, then `unknown field` and `prot`, exit code 2.
- [ ] Install the unit as a user unit, as `packaging/linux/README.md` says; `systemctl --user start tetera`; `systemctl --user kill -s KILL tetera` — expect it active again within a few seconds, with a new PID and one restart. `systemctl --user stop tetera` — expect it to stop cleanly, and stay down.
- [ ] `cargo test -p tetera-api -p tetera-server` — expect 15 and 6 tests to pass.
- **Result:** see the [notes](notes/P1.13a-the-server-configuration-and-systemd.md#manual-test).

## P1.13b: The device Things

- **Prerequisites:** the phase's branch; the GPU for the full sensor.
- [ ] `cargo run --release -p tetera-server`, then <http://localhost:8310/docs> on Windows — expect `camera`, `stage`, `objective` and `illumination` beside `system` and `simulation`.
- [ ] Follow `crates/tetera-api/README.md`'s `curl` walkthrough — expect the exposure and mode written and read back; a stream that counts frames and stops; the 50× fitted; the light dimmed and warmed.
- [ ] Its timed move: 10 mm along x at 20 mm/s, with `curl -N` watching `stage/position` — expect `completed` after about 0.6 s (`timeStarted` to `timeCompleted`), and positions streaming in as it goes.
- [ ] `POST simulation/inject` with `{"imperfection": "stage_alarm"}`, then a `stage/move_by` — expect the invocation to end `error`, led by `hardware`; `stage/home` clears it.
- [ ] `cargo test -p tetera-api -p tetera-server` — expect 25 and 10 tests to pass.
- **Result:** see the [notes](notes/P1.13b-the-device-things.md#manual-test).

## P1.14a: The frame bus and the preview pipeline

- **Prerequisites:** the phase's branch; the CUDA toolkit 13.3 in WSL, and the GPU.
- [ ] `cargo run --release -p tetera-acquire --features cuda --example preview-pipeline` — expect the camera in mode 1 at 8 bits near its 53 fps; both sessions, 1920 × 1280 and 640 × 427, at the camera's rate, 30 a second or more, each with its stages' times (the frame to a mosaic, the live recipe, the JPEG); the statistics at about 8 to 10 a second. Look at the JPEGs in `target/preview-pipeline/`: H&E at 20×, glass white, the stage moving from one to the next.
- [ ] `cargo run --release -p tetera-acquire --example preview-pipeline -- --smoke` — expect `smoke: ok`.
- [ ] `cargo test -p tetera-acquire` — expect 16 tests to pass.
- **Result:** see the [notes](notes/P1.14a-the-frame-bus-and-the-preview-pipeline.md#manual-test).

## P1.14b: The preview stream

- **Prerequisites:** the phase's branch; the CUDA toolkit 13.3 in WSL, and the GPU; port 8310 free.
- [ ] `cargo run --release -p tetera-api --features cuda --example preview-stream` — expect the camera on the GPU in its binned live mode; the quick client at the camera's rate, 30 frames a second or more, 100 ms or less from each frame's exposure to its receipt; the slow client at about five a second, its link lowered (quality 60 or 40).
- [ ] `cargo run --release -p tetera-api --example preview-stream -- --smoke` — expect `smoke: ok`.
- [ ] `cargo run --release -p tetera-server`, then from Windows: `curl.exe http://localhost:8310/preview/` — expect the Thing Description, with `defaults`, `sessions` and the `stream`'s link (`subprotocol` `websocket`); `curl.exe http://localhost:8310/preview/defaults` — the 1920 × 1280 viewport, quality 80, 60 a second.
- [ ] With the server running and the camera streaming (`POST /camera/start_streaming`), connect to `ws://localhost:8310/preview/stream` from Windows (the browser's console: `new WebSocket(...)`, `binaryType = "arraybuffer"`), send `{"width": 640, "height": 480}`, and expect two binary messages, each beginning `TPV1`, then none until an `ack`; send `{"quality": 0}` and expect `{"error": …}`.
- [ ] `cargo test -p tetera-acquire -p tetera-api` — expect 20 and 30 tests to pass.
- **Result:** see the [notes](notes/P1.14b-the-preview-stream.md#manual-test).

## P1.14c: MJPEG and the live-view page

- **Prerequisites:** the phase's branch; the CUDA toolkit 13.3 in WSL, and the GPU; port 8310 free; a browser on Windows.
- [ ] `cargo run --release -p tetera-server`, then `curl -s -o /dev/null -w '%{content_type}' 'http://127.0.0.1:8310/api/v1/preview/mjpeg?width=320&height=240' --max-time 2` — expect `multipart/x-mixed-replace; boundary=tetera-frame`.
- [ ] Open `http://localhost:8310/api/v1/preview/mjpeg?width=960&height=640` in the browser, the camera streaming (`POST /camera/start_streaming`) — expect it to play as a moving image.
- [ ] `curl http://127.0.0.1:8310/preview/statistics` while the camera streams — expect each colour's 256-bin histogram, the 48 × 32 mask, and the frame's number changing from one read to the next.
- [ ] `cargo test -p tetera-api` — expect 34 tests to pass.
- **Result:** see the [notes](notes/P1.14c-mjpeg-and-the-live-view-page.md#manual-test).

## Checkpoint B: live H&E in a browser page while jogging

The owner runs this at Checkpoint C, with A's and C's; the agent ran and recorded it at P1.14c.

- **Prerequisites:** the checkpoint's commit; the CUDA toolkit 13.3 in WSL, and the GPU; port 8310 free; a browser on Windows.
- [ ] `cargo xtask gate checkpoint` — expect G2 to pass on a fresh clone.
- [ ] `cargo run --release -p tetera-server` — expect it to serve on the GPU, the camera in its binned live mode.
- [ ] Open `http://localhost:8310/live-view` on Windows and press *Start* — expect live H&E at 20×, glass white, at the camera's rate (about 50 fps in mode 1 at 8 bits, 30 or more), and 100 ms or less from exposure to paint.
- [ ] Hold → for a few seconds, then ↓ — expect the tissue to slide left, then up, smoothly, and to stop when the button is let go; the histogram follows the field.
- [ ] Open the page's *MJPEG stream* link — expect it to play.
- [ ] Press *Stop* — expect the image to stop.
- **Result:** see [P1.14c's notes](notes/P1.14c-mjpeg-and-the-live-view-page.md#checkpoint-b).

## P1.15a: The job service

- **Prerequisites:** the phase's branch; port 8310 free.
- [ ] `cargo run --release -p tetera-jobs --example jobs` — expect the hardware jobs one after another, never overlapping; two compute jobs at a time within 512 MiB; the queued job cancelled at once, the running one within a second; after the restart, all eight in the history; then none, kept 1 ms.
- [ ] `cargo run --release -p tetera-jobs --example jobs -- --smoke` — expect `smoke: ok`.
- [ ] `cargo run --release -p tetera-server`, then `curl http://127.0.0.1:8310/jobs/` — expect the Thing Description, with `active`, the `changed` event, and `get`, `list` and `cancel`; `curl http://127.0.0.1:8310/jobs/active` — `[]`; `.tetera/tetera.db` made.
- [ ] `cargo test -p tetera-jobs -p tetera-api` — expect 11 and 36 tests to pass.
- **Result:** see the [notes](notes/P1.15a-the-job-service.md#manual-test).

## P1.15b: The dataset store

- **Prerequisites:** the phase's branch.
- [ ] `cargo run --release -p tetera-store --example datasets` — expect 20 frames of 5472 × 3648 written, frame 0 read back exactly, the dataset's tree (`image.ome.zarr/` with its `zarr.json` and array `0`, `metadata.json`, `thumbnail.jpg`), and the second dataset's folder gone.
- [ ] `cargo run --release -p tetera-store --example datasets -- --smoke` — expect `smoke: ok`.
- [ ] Write a dataset with the example's code kept (comment out its last `remove_dir_all`), and open its `image.ome.zarr` in a reader of OME-Zarr v3, such as napari with `napari-ome-zarr`, if one is at hand — expect 20 frames of one channel.
- [ ] `cargo test -p tetera-store` — expect 7 tests to pass.
- **Result:** see the [notes](notes/P1.15b-the-dataset-store.md#manual-test).

## P1.15c: The recorder and ingest

- **Prerequisites:** the phase's branch; the CUDA toolkit 13.3 in WSL, and the GPU; the repository on WSL2's own ext4 disk, not `/mnt/c`.
- [ ] `cargo run --release -p tetera-acquire --features cuda --example recorder` — expect the camera at 5472 × 3648, 12 bits, 7.24 fps, 289 MB/s; every frame recorded, none missing, the camera never held; the log ingested into a dataset; and its first frame the same as the log's, sample for sample.
- [ ] `cargo run --release -p tetera-acquire --example recorder -- --smoke` — expect `smoke: ok`.
- [ ] `cargo test -p tetera-store -p tetera-acquire` — expect 9 and 23 tests to pass.
- **Result:** see the [notes](notes/P1.15c-the-recorder-and-ingest.md#manual-test).

## P1.15d: Capture and its Things

- **Prerequisites:** the phase's branch; the CUDA toolkit 13.3 in WSL, and the GPU; the repository on WSL2's own ext4 disk, not `/mnt/c`; a quiet system, not straight after a build.
- [ ] `cargo run --release -p tetera-api --features cuda --example capture` — expect the camera on the GPU at 5472 × 3648 in its binned live mode; a burst of 20 full frames as a job, none lost, at 7.2 frames a second; the switch to full resolution and back each timed, and the live view streaming in mode 1 afterwards; the dataset at 5472 × 3648, 12 bits, 0.12 µm a pixel; its tree on disk with 20 chunks; and its frames read back in order.
- [ ] `cargo run --release -p tetera-api --example capture -- --smoke` — expect `smoke: ok`.
- [ ] `cargo test -p tetera-workflows -p tetera-api` — expect 7 and 39 tests to pass.
- **Result:** see the [notes](notes/P1.15d-capture-and-its-things.md#manual-test).

## P1.16a: Focus measures and the search

- **Prerequisites:** the phase's branch.
- [ ] `cargo run --release -p tetera-workflows --example focus-search` — expect each measure through the virtual camera's stack at 20× to peak at the section's middle, Tenengrad and Brenner rising the most, the variance of the Laplacian the least; then the search, 100 times at each of 5×, 10×, 20× and 50×, on narrow and on broad peaks, at least 99 of 100 within a quarter of the depth of field each time.
- [ ] `cargo run --release -p tetera-workflows --example focus-search -- --smoke` — expect `smoke: ok`.
- [ ] `cargo test -p tetera-imaging -p tetera-workflows` — expect 106 and 18 tests to pass.
- **Result:** see the [notes](notes/P1.16a-focus-measures-and-the-search.md#manual-test).

## P1.16b: Autofocus on the instrument

- **Prerequisites:** the phase's branch; the CUDA toolkit 13.3 in WSL, and the GPU.
- [ ] `cargo run --release -p tetera-api --features cuda --example autofocus` — expect, at 5× and at 50×, at least 95 of 100 searches within a quarter of the depth of field of the section's middle; a search at 10× in 5 s or less; and a blank field finding no focus, the stage where it started. About 8 minutes.
- [ ] The same with `-- --compare` — expect each of the other three measures within a quarter of the depth of field in at least 24 of 25 at each objective.
- [ ] `cargo run --release -p tetera-api --example autofocus -- --smoke` — expect `smoke: ok`.
- [ ] `cargo test -p tetera-workflows -p tetera-api` — expect 23 and 41 tests to pass.
- **Result:** see the [notes](notes/P1.16b-autofocus-on-the-instrument.md#manual-test).

## P1.17a: Scan planning and the stop-and-go engine

- **Prerequisites:** the phase's branch; the CUDA toolkit 13.3 in WSL, and the GPU.
- [ ] `cargo run --release -p tetera-api --features cuda --example scan` — expect a 5 × 5 snake at 10×, its plan estimated at about 12 s; the scan within 10 % of the estimate, each tile's recorded position within the stage's step of the plan and of the simulator's truth; and a dataset of 25 full frames. Run it twice: the first run after a build can wait on WSL2's disk.
- [ ] `cargo run --release -p tetera-api --example scan -- --smoke` — expect `smoke: ok`.
- [ ] `cargo test -p tetera-workflows -p tetera-hal -p tetera-sim -p tetera-store` — expect 38, 53, 99 and 10 tests to pass.
- **Result:** see the [notes](notes/P1.17a-scan-planning-and-the-stop-and-go-engine.md#manual-test).

## P1.17b: z-stacks and the `scan` Thing

- **Prerequisites:** the phase's branch; the CUDA toolkit 13.3 in WSL, and the GPU.
- [ ] `cargo run --release -p tetera-api --features cuda --example scan` — expect P1.17a's 5 × 5 snake; then a 21-plane z-scan read back as one 3D array of 21 × 3648 × 5472, its planes 1 µm apart; then a 3 × 3 snake through the `scan` Thing, paused after its fourth tile, its progress unchanged a second on, resumed to its end. Run it twice: the first run after a build can wait on WSL2's disk.
- [ ] `cargo run --release -p tetera-api --example scan -- --smoke` — expect `smoke: ok`.
- [ ] `cargo test -p tetera-store -p tetera-workflows -p tetera-api` — expect 11, 38 and 44 tests to pass.
- **Result:** see the [notes](notes/P1.17b-z-stacks-and-the-scan-thing.md#manual-test).

## P1.18a: Calibration targets and the simulator's truths

- **Prerequisites:** the phase's branch; the CUDA toolkit 13.3 in WSL, and the GPU.
- [ ] `cargo run --release -p tetera-api --features cuda --example calibration-targets` — expect, at 10× on the GPU at 5472 × 3648: the micrometer's lines giving a pixel within 0.1 % of the true 0.24291 µm and an angle within 0.02° of 0.6°; the chart's greys within 0.02 of their references, white-balanced, and its colours' spread well under the references', greyed by the crosstalk; 16 dark frames, each pixel's mean within 0.2 counts rms of its truth, and every truly hot pixel found.
- [ ] `cargo run --release -p tetera-api --example calibration-targets -- --smoke` — expect `smoke: ok`.
- [ ] `cargo test -p tetera-sim -p tetera-compute -p tetera-api` — expect 111, 44 and 48 tests to pass; with `--features tetera-sim/cuda,tetera-compute/cuda` and `TETERA_CUDA=1`, `tetera-sim`'s 124 and `tetera-compute`'s 94.
- **Result:** see the [notes](notes/P1.18a-calibration-targets-and-the-simulators-truths.md#manual-test).

## P1.18b: The calibration routines

- **Prerequisites:** the phase's branch; the CUDA toolkit 13.3 in WSL, and the GPU.
- [ ] `cargo run --release -p tetera-api --features cuda --example calibrate` — expect, at 10× on the GPU: every truly hot pixel found in both darks; the blank field within 1 % of even after the flat, over 10 % uneven before; the pixel within 0.5 % of the true 0.24291 µm and the angle within 0.1° of 0.6°; and the CCM's mean ΔE00 2 or less, under half white balance's alone. About 30 s.
- [ ] `cargo run --release -p tetera-api --example calibrate -- --smoke` — expect `smoke: ok`.
- [ ] `cargo test -p tetera-imaging -p tetera-workflows` — expect 122 and 51 tests to pass.
- **Result:** see the [notes](notes/P1.18b-the-calibration-routines.md#manual-test).

## P1.18c: Calibration sets, the ISP and the `calibration` Thing

- **Prerequisites:** the phase's branch; the CUDA toolkit 13.3 in WSL, and the GPU.
- [ ] `cargo run --release -p tetera-api --features cuda --example checkpoint-c` — expect, served on its own on the GPU: the live preview before; 10× calibrated through the `calibration` Thing to version 4, every part, the pixel within 0.5 % of the true 0.24291 µm and ΔE00 2 or less; the preview after, the blank field's corner at its middle's level and the red patch redder; then autofocus and a 5 × 5 scan, its dataset's pixel the calibrated one, naming version 4. About 40 s.
- [ ] `cargo run --release -p tetera-api --example checkpoint-c -- --smoke` — expect `smoke: ok`.
- [ ] `cargo test -p tetera-store -p tetera-acquire -p tetera-api` — expect 15, 26 and 49 tests to pass.
- **Result:** see the [notes](notes/P1.18c-calibration-sets-the-isp-and-the-calibration-thing.md#manual-test).

## Checkpoint C: calibrate, autofocus and scan, from the installed service

The owner runs this, from the installed system service, with Checkpoints A's and B's; the agent ran its demo against the user unit at P1.18c, under the owner's standing approval.

- **Prerequisites:** `main` after P1.18c; the CUDA toolkit 13.3 in WSL, and the GPU; systemd in WSL; port 8310 free; a browser on Windows.
- [ ] `cargo xtask gate checkpoint` — expect G2 to pass on a fresh clone.
- [ ] Install the system unit, as [`packaging/linux/README.md`](../../packaging/linux/README.md) says: build the server, install it, its configuration and the unit, then `sudo systemctl enable --now tetera` — expect `systemctl status tetera` active, and `curl http://127.0.0.1:8310/system/compute` the RTX 3070 Ti and the full sensor.
- [ ] [Checkpoint A](#checkpoint-a-the-virtual-instrument-renders-he-live)'s demo; then [Checkpoint B](#checkpoint-b-live-he-in-a-browser-page-while-jogging)'s, its page from the service: open `http://localhost:8310/live-view` on Windows, without `cargo run`.
- [ ] `cargo run --release -p tetera-api --example checkpoint-c -- --url 127.0.0.1:8310` — expect, through the service: the live preview before; 10× calibrated through the `calibration` Thing to a new version with every part, the pixel within 0.5 % of the true 0.24291 µm and the angle within 0.1° of 0.6°, ΔE00 2 or less; the preview after, the blank field's corner at its middle's level and the chart's red patch redder; autofocus, then a 5 × 5 scan, its dataset's pixel the calibrated one and its metadata naming the version. About 40 s.
- [ ] On the live-view page, press *Start* — expect the chart's colours vivid and the glass even. Then `curl -X PUT -H 'Content-Type: application/json' -d '"20x"' http://127.0.0.1:8310/objective/fitted` — expect the preview to take 20×'s calibration, none yet: the colours greyer, the corners darker. Fit `"10x"` again — expect them back.
- [ ] `curl http://127.0.0.1:8310/calibration/steps` — expect the four steps, each done for 10×.
- [ ] `sudo systemctl restart tetera`, fit `"10x"`, then `curl http://127.0.0.1:8310/calibration/current` — expect the same version: the sets survive a restart, their masters in `/var/lib/tetera/calibration/10x/`.
- [ ] `sudo systemctl kill -s KILL tetera` — expect it active again a few seconds later, with a new PID; `sudo systemctl stop tetera` — expect it to stop cleanly, and stay down.
- **Result:** see [P1.18c's notes](notes/P1.18c-calibration-sets-the-isp-and-the-calibration-thing.md#checkpoint-c).

## P1.19a: Results and their provenance

- **Prerequisites:** the phase's branch; the CUDA toolkit 13.3 in WSL, and the GPU.
- [ ] `cargo run --release -p tetera-api --features cuda --example batch` — expect 10× calibrated, a master dark and the colour; a 5 × 5 scan of H&E at 5472 × 3648 naming that version; then `denoise and colour` over its 25 frames as a compute job on the GPU, whole frames in about half a second a frame; its provenance, each node's version, the dataset, the calibration's version, white balance and CCM; in tiles of 1,024 the same sample for sample; then again, reused in a few milliseconds. About a minute.
- [ ] Open `target/batch/first.jpg` — expect the scan's first tile in colour: tissue pink, nuclei purple, the glass a neutral grey, its grain smoothed.
- [ ] `cargo run --release -p tetera-api --example batch -- --smoke` — expect `smoke: ok`.
- [ ] `cargo test -p tetera-core -p tetera-pipeline -p tetera-store -p tetera-workflows` — expect them to pass; and `TETERA_CUDA=1 cargo test -p tetera-workflows --features cuda batch` — expect the GPU's tiles to give what the CPU's whole frames do.
- **Result:** see the [notes](notes/P1.19a-results-and-their-provenance.md#manual-test).

## P1.19b: The `pipeline` Thing

- **Prerequisites:** the phase's branch; the CUDA toolkit 13.3 in WSL, and the GPU.
- [ ] `cargo run --release -p tetera-api --features cuda --example batch` — expect, after the calibration and the 5 × 5 scan, over HTTP through the `pipeline` Thing: a recipe saved beside Tetera's four; it run on the scan's dataset as a compute job, whole frames, its provenance printed; in tiles the same sample for sample; again, reused; and `pipeline/results` listing the result. About a minute and a half.
- [ ] `cargo run --release -p tetera-server -- --port 8311 --data-root /tmp/tetera-p119b`, then `curl http://127.0.0.1:8311/pipeline/recipes` — expect Tetera's four recipes. Save one: `curl -X POST -H 'Content-Type: application/json' -d "{\"recipe\": $(cat crates/tetera-pipeline/recipes/denoise.json | sed 's/"denoise"/"mine"/')}" http://127.0.0.1:8311/pipeline/save_recipe` — expect `201`; stop the server and start it again — expect `mine` still listed. Remove `/tmp/tetera-p119b`.
- [ ] `cargo run --release -p tetera-api --example batch -- --smoke` — expect `smoke: ok`.
- [ ] `cargo test -p tetera-api pipeline` — expect the Thing's tests to pass.
- **Result:** see the [notes](notes/P1.19b-the-pipeline-thing.md#manual-test).

## P1.19c: Exports

- **Prerequisites:** the phase's branch; the CUDA toolkit 13.3 in WSL, and the GPU; Fiji on Windows, for the owner's step.
- [ ] `cargo run --release -p tetera-api --features cuda --example batch` — expect, after P1.19b's steps, the result exported through the `datasets` Thing: an OME-TIFF of its 25 frames, about 1.5 GB, its OME-XML 5472 × 3648 × 3 channels × 25 frames at the calibrated pixel; the first frame as a TIFF and a PNG, about 60 MB each; each downloaded through the files route, its size the export's, and its first frame read back the same, into `target/batch/`.
- [ ] Open `target/batch/result.ome.tif` in Fiji on Windows (*File › Open*, through `\\wsl.localhost\Ubuntu-24.04\home\<you>\repos\Tetera\target\batch\`, Bio-Formats' importer) — expect a stack of 25 RGB frames of H&E, its scale in µm as the OME-XML says, and *Image › Show Info* listing the OME metadata: the objective, each plane's stage position. **The owner's, at M1's close.**
- [ ] `cargo run --release -p tetera-api --example batch -- --smoke` — expect `smoke: ok`.
- [ ] `cargo test -p tetera-store export` and `cargo test -p tetera-api datasets` — expect them to pass.
- **Result:** see the [notes](notes/P1.19c-exports.md#manual-test).

## P1.20a: Status

- **Prerequisites:** the phase's branch; the CUDA toolkit 13.3 in WSL, and the GPU.
- [ ] `cargo run --release -p tetera-api --features cuda --example system` — expect the health of the six subsystems, `camera`, `stage`, `gpu` (the GPU's name, its temperature and its memory in use), `disks`, `jobs` and `wsl`, and the roll-up; the camera streaming; its stream stalled, a fault about 2 to 3 s later, the roll-up a fault; cleared, giving frames again; the stage in alarm, a fault, then homed. `wsl` may say the wall clock has drifted: WSL's clock can be stepped by the host's, and the status says so.
- [ ] With the server running (`cargo run --release -p tetera-server -- --port 8311`), `curl http://127.0.0.1:8311/status/status` — expect the same health as JSON; inject a fault with `curl -X POST -H 'Content-Type: application/json' -d '{"imperfection": "stage_alarm"}' http://127.0.0.1:8311/simulation/inject` — expect `stage` a fault within a second or two.
- [ ] `cargo run --release -p tetera-api --example system -- --smoke` — expect `smoke: ok`.
- [ ] `cargo test -p tetera-api status` and `cargo test -p tetera-sim stalled` — expect them to pass.
- **Result:** see the [notes](notes/P1.20a-status.md#manual-test).

## P1.20b: Logs and settings

- **Prerequisites:** the phase's branch; the CUDA toolkit 13.3 in WSL, and the GPU.
- [ ] `cargo run --release -p tetera-api --features cuda --example system` — expect, after the health, the log filter set to `info,tetera_api=debug`; the tail's records as they came, the last the example's own at `debug`, which the new filter lets in; a search for `status`; the log's files, one downloaded; then the server started again, the filter kept in force from the start.
- [ ] With the server running on a data root of its own, its log kept in files (`printf '[log]\nfile = { dir = "logs" }\n' > /tmp/tetera-p120b.toml`, then `cargo run --release -p tetera-server -- --port 8311 --config /tmp/tetera-p120b.toml --data-root /tmp/tetera-p120b`):
  - `curl -N -H 'Accept: text/event-stream' http://127.0.0.1:8311/logs/record` in a second terminal — expect each new record as an event;
  - `curl -X POST -H 'Content-Type: application/json' -d '{"filter": "debug"}' http://127.0.0.1:8311/settings/set_log_filter` — expect debug records in the tail at once, and `curl http://127.0.0.1:8311/logs/filter` to say `"debug"`;
  - `curl -X POST -H 'Content-Type: application/json' -d '{"level": "info", "text": "settings"}' http://127.0.0.1:8311/logs/search`, then the invocation's `href` — expect the record of the settings' change;
  - `curl http://127.0.0.1:8311/logs/files`, then `curl -OJ http://127.0.0.1:8311/api/v1/logs/files/tetera.log` — expect the file, JSON lines, in `/tmp/tetera-p120b/logs`;
  - stop the server and start it again the same way: `curl http://127.0.0.1:8311/settings/settings` — expect the filter `debug` in force from the start.
- [ ] An older settings file: stop the server, write `log_filter = "info,tetera_api=debug"` alone into `/tmp/tetera-p120b/settings/settings.toml`, start it again — expect that filter in force, the file rewritten with `version = 1`, the old one kept as `settings.toml.v0`, and `the settings were migrated`, from 0 to 1, in the log's file.
- [ ] `cargo run --release -p tetera-api --example system -- --smoke` — expect `smoke: ok`.
- [ ] `cargo test -p tetera-api -- logs settings`, `cargo test -p tetera-log` and `cargo test -p tetera-server` — expect them to pass.
- **Result:** see the [notes](notes/P1.20b-logs-and-settings.md#manual-test).

## P1.20c: Power

- **Prerequisites:** the phase's branch; systemd in WSL. For the real actions, at M1's close: the service installed with this phase's unit, the polkit rule installed ([`packaging/linux`](../../packaging/linux/README.md)), and the Windows task registered ([`packaging/windows`](../../packaging/windows/README.md)).
- [ ] `cargo run --release -p tetera-api --features cuda --example system` — expect, at its end, the four power actions and their commands; a dry-run reboot requested, confirmed, and the log's record of the command it would have run; the token refused a second time; a real reboot refused by the example's server. The PC doesn't reboot.
- [ ] **The service restarting itself, on a user unit:** the user unit from [`packaging/linux`](../../packaging/linux/README.md#as-a-user-unit-without-sudo), its configuration on port 8312 with `[power] user_unit = true`; request `restart_service` and confirm it with `curl` — expect `systemctl --user show -p MainPID tetera` to give a new PID within a few seconds, the server back on 8312, and in `journalctl --user -u tetera` `power: running`, then the stop and the start, and no `power: failed`.
- [ ] **Dry runs** of `restart_wsl`, `reboot` and `shutdown` on that server — expect each confirmed with `dry_run` true and no output, and its command in the journal at priority 6; the PC and WSL stay up.
- [ ] **The expiry:** a request confirmed 31 s later — expect `not_found`, and nothing run.
- [ ] **The real actions, by the owner, at M1's close,** on the installed service (`sudo systemctl status tetera`), through `curl` on port 8310: `restart_service` (a new PID, the polkit rule allowing it); `restart_wsl` (WSL's windows close, and the service is back a few seconds later); `reboot` (Windows reboots 5 s later; the service is back after logon, with the logon task); `shutdown` (Windows shuts down 5 s later).
- [ ] `cargo run --release -p tetera-api --example system -- --smoke` — expect `smoke: ok`.
- [ ] `cargo test -p tetera-api -- power` and `cargo test -p tetera-api --test power_logs` — expect them to pass.
- **Result:** see the [notes](notes/P1.20c-power.md#manual-test).

## P1.21: Milestone 1 close

- **Prerequisites:** the phase's branch; the CUDA toolkit 13.3 in WSL, and the GPU; 40 GB free for G3 (`cargo xtask doctor`).
- [ ] `cargo xtask perf` — expect each budget example to run, then each of plan §6.15's budgets met or explained, and `docs/performance/m1-baseline.md` written with this machine's CPU, memory and GPU. A missed budget that isn't explained fails it.
- [ ] `cargo xtask soak --minutes 5 --every 5` — expect cycles of a capture, a batch and a z-scan, none failed; the preview client's frames; each series flat; `soak: pass`.
- [ ] `cargo xtask soak --minutes 5 --every 5 --leak` — expect the server's warning that it leaks on purpose, and memory **grows**, near +3,600 MiB an hour; `soak: FAIL`.
- [ ] `cargo xtask gate milestone --cuda --mutants` — expect G3 to pass: G2 on a fresh clone, the mutants on the change, the licence report, the release build, the budgets, and the hour's soak with nothing growing. About two hours.
- **Result:** see the [notes](notes/P1.21-milestone-1-close.md#manual-test).

## Milestone 1's demo

The owner runs this at M1's close, from the installed system service, with Checkpoints A's, B's and C's; then P1.21's pull request records the result and merges.

- **Prerequisites:** `m1/p1.21-milestone-close` after G3; the CUDA toolkit 13.3 in WSL, and the GPU; systemd in WSL; port 8310 free; a browser and Fiji on Windows.
- [ ] Install the system unit again, as [`packaging/linux/README.md`](../../packaging/linux/README.md) says, as P1.20c changed it (`KillMode=mixed`); install the polkit rule (*Letting the service restart itself*); and register the Windows task from [`packaging/windows`](../../packaging/windows/README.md) (*Restarting WSL from Tetera*).
- [ ] [Checkpoint C](#checkpoint-c-calibrate-autofocus-and-scan-from-the-installed-service)'s demo, with [A](#checkpoint-a-the-virtual-instrument-renders-he-live)'s and [B](#checkpoint-b-live-he-in-a-browser-page-while-jogging)'s — expect them to pass as at P1.18c.
- [ ] [P1.19c](#p119c-exports)'s Fiji step: `target/batch/result.ome.tif` opened with Bio-Formats — expect the stack of 25 RGB frames, each at its stage position.
- [ ] **The system:** `curl http://127.0.0.1:8310/status/status` — expect each subsystem's health and the roll-up; `curl http://127.0.0.1:8310/logs/files` — expect the log's files; set the log filter with `settings/set_log_filter`, then `sudo systemctl restart tetera` — expect the filter kept.
- [ ] **The power actions, for real,** each requested and confirmed within 30 s with `curl`, as `packaging/linux/README.md` shows:
  - `restart_service` — expect a new PID within seconds, and no `power: failed` in `journalctl -u tetera`;
  - `restart_wsl` — expect every WSL window to close, and the service back a few seconds later;
  - `reboot` — expect Windows to reboot 5 s later, and the service back after logon;
  - `shutdown` — expect Windows to shut down 5 s later.
- **Result:** recorded in P1.21's pull request, then in the [notes](notes/P1.21-milestone-1-close.md#the-owners-checkpoints).
