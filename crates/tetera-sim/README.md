# tetera-sim

Tetera's simulated world, L2 (plan §8, [ADR-0014](../../docs/adr/0014-the-simulated-clock.md), [ADR-0015](../../docs/adr/0015-simulated-samples-on-the-gpu.md)): what stands in for the instrument when there is no hardware, on a clock that tests control.

- **`SimClock`** implements `Clock`, at one of three rates: real time, N× as fast, or stepped by hand. Simulated devices wait on it with `wait_until`, which a step wakes. Its UTC is its own, so it never drifts.
- **`Profile`:** a stage's move as a straight line from rest to rest, trapezoidal, or triangular when short, with each axis kept to its own acceleration and fastest speed (`AxisLimits`) and to the speed asked for. Its position and speed at any time come from closed forms, so the same times give the same positions, bit for bit. `hold` slows it to rest from wherever it has got to, as a feed hold does.

- **`VirtualStage`** implements `Stage` the way a grblHAL stage behaves, on a `SimClock`:
  - trapezoidal moves within each axis's limits;
  - grblHAL's states (Idle, Jog, Run, Hold, Home, Alarm);
  - soft limits that refuse targets beyond the travel;
  - homing that takes time: z first, then x and y, then locating the switches;
  - feed holds and jog cancels that slow to rest.

  It reports its position at a set rate (50 times a second by default), each report arriving late (5 ms), and keeps them in a track. `wait`, `stop` and `stop_jog` wait for a report taken after the last command, as a real grblHAL driver must. Faults on demand: an alarm, a hard limit, a stall. The same commands at the same times give the same track, bit for bit.

- **`HeSample`:** a procedural section of H&E-stained tissue, from a seed. It gives each stain's density, in optical density per µm, at any position and depth:
  - a tissue mask, regions of stroma, glands and fat;
  - nuclei as noisy ellipsoids at depths, with chromatin;
  - collagen in bundles and fibrils;
  - glands with their epithelium and lumens;
  - vessels with red cells, and fat cells;
  - a section 3 to 5 µm thick, tilted or folded.

  It is built from improved noise and cellular noise on integer hashes (`noise`), so the same seed gives the same bits. `nuclei` lists its nuclei, the ground truth, and `tissue` says how much of a point's column is tissue, the mask (P3.05a′). Colour is by absorbance: Ruifrok and Johnston's stain vectors and Beer–Lambert.
- **`render`:** a region at any pixel size and range of depth, each pixel averaging points at most 0.25 µm apart and summing its depth in 0.5 µm layers; on all cores, the same bits whole or in tiles. This is the CPU twin the GPU matches.
- **On the GPU,** with the `cuda` feature: `render_gpu` and `render_on` run `tetera-compute`'s `he.cu`, the same functions, within 2e-3 OD of the CPU twin. In practice it is within 6e-4, half precision's rounding. A 512 × 512 region at 50× takes about 2 ms on the RTX 3070 Ti Laptop GPU.
- **Tiles:** 256 × 256 pixels, keyed by level of detail (0.04 × 2^ℓ µm a pixel), column, row and depth (`TileKey`). `TileCache` keeps the most recently used within a budget of bytes; `HeTiles` keeps them on the GPU in half precision, each holding a grant from a VRAM budget until it goes.
- **`optics`:** the field the sensor sees ([ADR-0016](../../docs/adr/0016-the-virtual-cameras-model.md)), each pixel's irradiance in red, green and blue.
  - `FieldOfView`: the magnification, the 2.4 µm pixels and the camera's mounting angle.
  - `depth_groups`: the section in groups as thick as the depth of field, the light through each blurred by its defocus and the Airy disc, and the groups multiplied.
  - Vignetting, and a `Light` with its intensity, its colour temperature by Planck's law, and its unevenness.

  - `Motion`: the stage's velocity during the frame, each row's exposure and the rolling shutter's line time. Each pixel averages its row's path during its exposure, one sample a pixel of travel, up to 16; row r starts r line times after the first.
  - `Sensor::binned`: the field at a binned pixel, for the binned modes.

  `field` and `field_moving` make it on the CPU from a rendered region; `HeTiles::field_with` and `field_moving_with` on the GPU, from the tile cache, within 1e-4 of the light. A full 5472 × 3648 field, still, takes 5 ms at 5×, 10 ms at 20× and 25 ms at 50× on the RTX 3070 Ti Laptop GPU, and 27 to 33 ms at 50× moving.
- **`sensor`:** the field as a raw frame (P1.12b). `SensorModel` is the MIChrome 20's sensor: an RGGB mosaic, each colour's quantum efficiency, Poisson shot noise and dark current, Gaussian read noise, a full well of 15,000 e⁻, a black level of 100 and 3.76 e⁻ a count at a gain of 1. `Exposure` sets the time, the gain, 12 or 8 bits, and the binning, which sums its pixels' light and charge. The noise comes from hashes of the seed, the pixel and the frame's number, so `expose` repeats a frame bit for bit. On the GPU, `HeTiles::frame` makes the field and exposes it there (`expose_on`), the same counts as the CPU's but for a handful of 20 million. A full raw frame brought back takes 25 ms at 20×, 31 ms moving.
- **Calibration's truths** (P1.18a, [ADR-0023](../../docs/adr/0023-the-calibration-model.md)), what calibration finds; each is ideal by default, so earlier images keep their bits:
  - **the sensor's fixed pattern,** `FixedPattern`: each pixel's offset and response, Gaussian, and hot pixels, from the seed and the same in every frame; a binned pixel sums its pixels' offsets and dark currents and averages their responses;
  - **its colour crosstalk,** `SensorModel::crosstalk`: each colour of the mosaic sees its row of a matrix applied to the light's red, green and blue;
  - **each objective's true magnification** against its nominal one, `VirtualCameraConfig::true_magnification`, and the camera's mounting angle.

  On the GPU, `sensor.cu` takes them in the CPU's order of operations: the same counts.
- **`targets`:** calibration targets, flat on the slide, each a transmittance in red, green and blue, blurred by the optics' blur of a point and the pixel's own width, lit as the sample is:
  - **a stage micrometer:** chrome lines 1 µm wide, 10 µm apart along x and y, over 2 × 2 mm;
  - **a 24-patch colour chart:** 6 × 4 patches of 150 µm, 180 µm apart, each a known transmittance, taken as linear sRGB, its reference;
  - the blank field is the slide unloaded.

  `target_field` makes the field on the CPU; on the GPU, `HeTiles::set_target` puts one on the stage and `tetera-compute`'s `target.cu` lights it, within 4 × 10⁻⁷ of the light. `VirtualCamera::set_target` puts one in the sample's place.
- **`VirtualStage::position_at`:** where the stage's plan puts it at any time, ahead of now or behind: where it reports it was.
- **The stage's errors** (P3.02e), `StageErrors`, none by default: backlash, and a small error on each move, in x and y. An axis that moves stops half its backlash short, the way it moved, and off by its own Gaussian draw for that move; one that doesn't move keeps its error, and homing clears both. The stage reports where it was sent, as a stepper without encoders does. **`VirtualStage::truth_at`** says where it truly is: where the camera looks. Each frame records both, where it was sent in `position`, and the simulator's truth in `truth`.
- **`VirtualIllumination`** implements `Illumination`: a transmitted channel, dimmable, from 2,700 to 6,500 K, which becomes the field's `Light`.

- **`VirtualCamera`** implements `Camera` (P1.12c): a MIChrome 20 looking at a `Scene`, the virtual stage, the objective mount, the virtual light and the sample.
  - **Its modes:** the whole sensor at 7.24 frames a second in 16-bit words and 14.49 in 8 bits; binned 2 × 2 at 26.57 and 53.14; binned 3 × 3 at 33.87 and 67.26, as OScope measured the real camera.
  - **Its frames are timed on the stage's clock:** rows a line time apart, the stage moving meanwhile, each frame made once its last row has read out; free-running or on a software trigger; frames it falls behind on are dropped, and said to be. On a stepped clock, a seed gives the same frames, bit for bit.
  - **It renders on the GPU** (`Backend::Gpu`), straight into pinned frames, or **on the CPU** (`Backend::Cpu`) on its own threads, with a small sensor for tests. Changing the objective changes the field and the blur; far from focus, the blur is held at 48 pixels.
  - **`SdkProcessing`** mimics the real SDK's raw, as an option: white balance, gamma, and 58,000 levels above an offset of 2,000, in 16 bits.
  - **`stall`** (P1.20a) hangs its stream, as a camera whose link has hung: it streams and gives no frame, and none is counted lost; let go, it takes up again from then. `is_stalled` says when the stream has seen it.

  On the RTX 3070 Ti Laptop GPU, a full frame still takes 17 to 27 ms, and every mode reaches its rate; jogging at 20×, a frame is made within 40 ms at up to 250 µm/s.

## How to try it

```bash
cargo run -p tetera-sim --example sim-clock
cargo run -p tetera-sim --example virtual-stage
cargo run --release -p tetera-sim --example he-sample
cargo run --release -p tetera-sim --example virtual-optics
cargo run --release -p tetera-sim --example virtual-sensor
cargo run --release -p tetera-sim --features cuda --example virtual-camera
```

`sim-clock` runs the clock for 100 ms of the host's time at 1× and 10×, wakes a waiting thread with five steps of 10 ms, then samples a move from the origin to (2000, 1000, 300) µm every 20 ms of stepped time, and holds it at 100 ms. `-- --smoke` waits 25 ms instead.

`virtual-stage` moves the virtual stage in stepped time, printing every 50 ms where the stage is and its latest report, which lags. Then, at 1× (10× with `-- --smoke`), through the `Stage` trait: a move, a jog, homing, a stall, a hard limit and a target beyond its soft limits, and every event.

`he-sample` renders the sample from seed 7 (or the seed given) as PNGs in `target/he-sample/`: a 2 mm overview at 2 µm; fields at the sampling of the camera's 2.4 µm pixels through 5×, 20× and 50×; three depth slices through a nucleus at 50×; and a fold at 5×. Each with its time. `-- --smoke` renders them small. With `--features cuda` and a GPU, it renders each view on the GPU too, timed and compared with the CPU's, and writes it as `-gpu.png`. It then moves a field of 3 × 3 tiles across the slide through a cache of 12, saying what it made, found and let go.

`virtual-optics` writes the field the sensor sees as PNGs in `target/virtual-optics/`. On a 912 × 608 sensor on the CPU: at 5×, 20× and 50×; through focus at 50×; and under a cool, uneven light at 20×. With `--features cuda` and a GPU, it also times the full 5472 × 3648 field at each objective, cold, still and moving 100 pixels a frame, against the 40 ms budget. `-- --smoke` makes fewer and smaller fields.

`virtual-sensor` writes raw frames at 20× as PNGs in `target/virtual-sensor/`, each 2 × 2 of the mosaic one pixel: still, in 8 bits, drifting 200 µm/s during the exposure, skewed by the rolling shutter at 2 mm/s, and dim at a gain of 16. It then measures the noise of an even field against the model at six levels of light. With `--features cuda` and a GPU, it times the full raw frame, still and moving, and compares the GPU's sensor with the CPU's. `-- --smoke` makes them small.

`virtual-camera` runs the virtual MIChrome 20 in real time over the sample at 20×: live in mode 0 while the stage jogs at 1 mm/s, written as a strip of JPEGs in `target/virtual-camera/`; jogging at four speeds, each frame's time against the budget; then each mode at each bit depth, its rate against the camera's. With `--features cuda` and a GPU it is the full sensor on the GPU; otherwise, or with `--cpu`, a 912 × 608 sensor on the CPU. `-- --smoke` runs a small sensor on the CPU, briefly.

The examples share one PNG writer, `examples/common/png.rs`.
