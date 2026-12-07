# Defocus blurs the light

- **Status:** Done
- **Branch / pull request:** `m3/fix-defocus-blurs-the-light`, [#102](https://github.com/lucaswewa/Tetera/pull/102)
- **Found in:** P3.05a's manual test, the `scans` example's full run, 2026-12-06
- **Size:** no estimate (not a phase) → **measured 426** (code 124 · tests 185 · docs-as-code 2 · glue 115) ([by part](#size))

## Summary

Autofocus in a workflow could land up to a depth of field from the focus. The workflows take frames in the camera's mode 0, the whole sensor at 12 bits. There, autofocus's default measure, the normalised variance of the green channel binned to 512 across, dipped at focus, with a peak about a depth of field either side. So autofocus found whichever side its search started nearer. In the live view's mode it peaked at focus, as it should.

The cause was the simulator. It blurred each depth group's stains, and only then turned them into light. A lens spreads the light a section lets through, and neither makes nor takes any; blurring the stains instead made a frame lose light as it left focus, 1.9 % at 12 µm at 10× on a field all tissue, and gain coarse contrast. In a 12-bit frame, whose glass isn't clipped, the coarse contrast is most of the measure, and it turned the peak into a dip. The live view's 8-bit frames clip the glass, and hid it.

Now each group's light is blurred, on the CPU and the GPU, and a frame's mean light is the same at any focus. In mode 0 the measure peaks at focus, and the `scans` example's full run passes: its ten places autofocused within 0.02 of the depth of field, against 0.66 at worst before. [ADR-0016](../../adr/0016-the-virtual-cameras-model.md#amendment-defocus-blurs-the-light) is amended.

## Behaviour spec

### Before

- Each depth group's stains were resampled into the sensor's pixels, averaged along each pixel's path during its exposure, blurred for the group's distance from focus, and summed over the groups as optical density; then lit by Beer–Lambert (ADR-0016's decision 4, "the thin-specimen approximation").
- Beer–Lambert's light, `10^(−OD)`, is convex in the density. So the light through the blurred stains is less than the light blurred, wherever the stains vary within the blur: a frame grew darker as it left focus.

### Now

- **Each group's light is blurred.** Each pixel's stains are turned into the share of the light they let through, in red, green and blue, by Beer–Lambert; averaged along the pixel's path during its exposure, as a sensor adds up the light it is given; and blurred in each colour for the group's distance from focus. Each group's blurred light is turned back into optical density, the densities are summed over the groups, and the sum is lit. So the groups multiply the light, each blurred on its own.
- **P3.05a's levels** weigh the density of each level's blurred light, so the blend between two levels is still one of optical density, lit once.
- **What it keeps:** a frame's mean light, at any focus; and its contrast, at any scale, falls away from focus.

### Literature

- **Incoherent imaging is linear in intensity:** the image is the object's intensity transmittance convolved with the lens's intensity impulse response (J. W. Goodman, *Introduction to Fourier Optics*, 3rd ed., 2005, chapter 6). The impulse response sums to one, so the mean light is kept, and a wider one lowers the contrast at every spatial frequency.
- **Brightfield is partially coherent,** and with the condenser's aperture matched to the objective's it is near the incoherent limit (H. H. Hopkins, "On the diffraction theory of optical images", *Proc. R. Soc. Lond. A* 217, 408–432, 1953). The simulator's Gaussian defocus was already incoherent; only the quantity it blurred was wrong.
- **The normalised variance,** the variance over the mean (Groen, Young and Ligthart, 1985), is the measure P1.16a chose. With the mean kept, it falls with the variance.

## What changed

- **`tetera-sim`'s field, on the CPU** (`optics.rs`): `field_moving` resamples each group into light in red, green and blue, blurs it, and sums its density; `blur` takes light; `lit` takes the summed density.
- **On the GPU** (`tetera-compute`, `field.cu` and `field.rs`): `field_resample` writes the light in three planes; each blur takes the three colours at once, and the column blur puts the density of each colour's light into its sum; `field_light` lights the three densities. `FieldPlanes` keeps three planes each of light, of its blur along rows, and of density, against two of stains. A blur's block may take 48 KiB of shared memory, the most a block has without asking for more, against 40 KiB.
- **The tests:** a new one, that defocus keeps the light and the contrast is highest in focus; the motion test, now that a moving frame is the still ones' mean; the GPU's kernels' tests for light; and the flat fields' fingerprints, taken again.
- **[ADR-0016](../../adr/0016-the-virtual-cameras-model.md#amendment-defocus-blurs-the-light)** amended; [ADR-0015](../../adr/0015-simulated-samples-on-the-gpu.md)'s P3.05a amendment notes it.
- **P3.04b's notes** corrected: its places off by 0.42 and 0.92 were this, not their little tissue.

## Measured

The focus measure through z at one of the `scans` example's places, (5,736.7, 7,684.0) µm, at 10× on a flat section, a full 5,472 × 3,648 frame on the GPU, from 16 µm below the section's middle to 16 above, every 4 µm:

| | Before | After |
|---|---|---|
| Live, mode 1, 8 bits, 10 ms | 4.30 4.61 4.89 5.04 **5.05** 5.04 4.89 4.61 4.30 | 2.96 3.31 3.81 4.41 **4.74** 4.41 3.81 3.31 2.96 |
| Mode 0, 12 bits, 5 ms, as the workflows take it | 54.73 55.30 55.62 55.45 **55.06** 55.45 55.62 55.31 54.72 | 49.33 50.44 51.78 53.18 **53.87** 53.18 51.79 50.44 49.32 |
| Mode 0, 12 bits, 10 ms | 118.12 119.34 119.99 119.59 **118.73** 119.60 119.99 119.33 118.12 | 106.33 108.73 111.64 114.66 **116.12** 114.67 111.64 108.73 106.33 |

In mode 0 the curve was within 1.6 % from end to end, with a dip at focus; now it falls 8 % from focus to 16 µm out, and peaks at focus. A trial of the CPU field alone, on the 912 × 608 sensor, kept the mean light to 0.02 % through z, where the stains' blur had lost 0.26 %.

The `scans` example's full run, on the GPU at 10×, its ten places on P3.05a's default surface, eight from the last focus and two from a z two depths of field out:

| | Before | After |
|---|---|---|
| The worst place from the true focus | 0.66 of the depth of field, spot 9, 5.21 µm above: failed | 0.02, spot 3, 0.13 µm above: passed |

Before P3.05a, on a flat section, where the places' search started at the focus, the same run had passed within 0.39. With `--places`, four places of my own about (8,000, 6,000) µm, where P3.04b's two had landed 0.42 and 0.92 off: each within 0.01 of the depth of field, 0.12 µm at most. Its stitching is as it was: the snake's tiles within 0.04 pixel of their truths and the raster's within 0.03, against P3.04b's 0.02 and 0.04.

A full 5,472 × 3,648 field on the GPU, still, the best of three after the first, on the RTX A2000 (`a_full_field_on_a_tilted_section_on_the_gpu_takes_its_time`), against §6.15's budget of 40 ms. Before is P3.05a's code, timed on the same machine the same hour:

| Objective | Flat, before → after | The service's default surface | Tilted 5 µm a mm |
|---|---|---|---|
| 10× | 10.0 → 12.4 ms | 13.5 → 17.1 ms | 29.4 → 39.6 ms |
| 20× | 19.5 → 24.9 ms | 32.0 → 42.6 ms | 75.2 → 102.2 ms |
| 50× | 48.6 → 65.3 ms | 88.7 → 125.1 ms | 168.6 → 241.9 ms |

Moving 200 pixels a frame (`a_full_field_on_the_gpu_takes_its_time`): at 5×, 52.6 → 59.8 ms; at 50×, 59.0 → 75.4 ms.

- **Three colours, not two stains,** is half as much again to resample, blur and keep, and each pixel's light is worked out at each sample along its path: 1.2 to 1.4 times the time.
- **At 20× the default surface is now over the budget,** 42.6 ms against 40; flat, 24.9 ms is within it. 50× was over it already. See the follow-ups.

## Design notes

- **Light, not a correction.** The mean could have been put right after the stains' blur, by scaling each frame to the light of the stains unblurred. That would keep the mean but not the contrast's fall at every scale; blurring the light is what a lens does.
- **Each group blurred on its own, and the groups multiplied.** Light through several layers is the product of each layer's share. Blurring each group's share on its own and multiplying them is exact for one group, as at 5× and 10×; with more, it stands for the layers each imaged through the others, which a section 3 to 5 µm thick allows.
- **Averaged along the path as light.** A sensor adds up the light over its exposure, so a moving pixel's share is averaged, not its stains. For one group, a moving frame is then the mean of the still frames along its path; the motion test checks that at 10×. Each group's average is taken on its own, as each group's blur is.
- **The density is held above 0's logarithm.** A share of light below the smallest normal float is taken as that; no real stain comes near it.
- **The three colours in one launch,** as the two stains were. A launch for each colour came first: its halo in shared memory was a third the size, but each launch read the weights, and P3.05a's heights, again, and a full field took 1.5 to 1.9 times as long as before, 52.9 ms at 20× on the default surface. With the three in one launch, 1.2 to 1.4 times. A column blur's halo for three colours fits in 48 KiB to a radius of 60 pixels, against 76 for two stains in 40 KiB; beyond, it reads global memory, summing in the same order. Marking the kernels' pointers `__restrict__` changed nothing measurable.
- **Every field changed.** Where the stains vary within the blur, the light is now a little brighter out of focus. The flat fields' fingerprints, on the CPU and the GPU, were taken again; P3.05a's checks that its levels left a flat section as it was had passed before this.

## Tests

- **`optics`:** `defocus_keeps_the_light_and_the_contrast_is_highest_in_focus`, a 480 × 320 field all tissue at 10×: its mean light within 2 × 10⁻⁴ of the light in focus at ±2, ±4, ±8 and ±12 µm, measured within 3.2 × 10⁻⁵; and the normalised variance of its green, binned 8 × 8, highest in focus: 30.7 in focus, 30.1 at 2 µm, 21.6 at 12. `motion_averages_the_light_along_its_path`: at 10×, one group, a moving frame within 10⁻⁴ of the mean of the twelve still frames along its path.
- **The GPU's kernels:** the resampled light against Beer–Lambert of the bilinear stains; each colour's blur, in shared memory and not, against the host's, its density added; and a field lit through its density.
- **The GPU's twins,** flat and across P3.05a's levels, at 5×, 20× and 50×, unchanged and passing.
- **Broken on purpose:** the new test, run against the code before the fix, failed on the mean: 451.4 at 12 µm out against 460.3 in focus, 1.9 % darker. With the fix's density blurred in place of its light, the same figures to four places, and the motion test failed too.
- **Mutants:** the fix detects and supervises nothing, so there is no list of its own. Run on the lines it changed in `optics.rs` (`cargo xtask mutants -p tetera-sim -f crates/tetera-sim/src/optics.rs --in-diff <the fix's diff> -- --lib -- optics:: levels::`): 44 mutants, **42 caught, 2 unviable, none missed**. cargo-mutants doesn't mutate the GPU's kernels; the GPU's twins check them against the CPU.

## Gate

- **G0** (`cargo xtask gate quick`) at `2e7340a`: **pass**.
- **G1 with CUDA** (`cargo xtask gate phase --cuda`) **passed** at `2e7340a`, on `main` at `cd8b66b` (20261206-211839, 41 min 3 s): 119 steps over the twelve packages the change reaches. The stress run, 17 test binaries 3 times side by side, 0 failed; with CUDA (G1c), the tests and every smoke run; and Python's (G1p). The `surface` example's smoke run, on the CPU in a debug build, took 1 min 14 s, against 51 s in P3.05a's G1: three colours to blur, and each pixel's light worked out along its path. The gate gives a smoke run 120 s.
- **G2 isn't due:** the lock file, the toolchain, `.cargo/` and `xtask/` are unchanged.

## Size

| Part | Measured | What |
|---|---|---|
| Code | 124 | the GPU's planes in three colours, and its launches, 82; the CPU's field, its blur and its light, 42 |
| Tests | 185 | the GPU's kernels' tests for light, 88; the light kept through focus, the motion averaged as light, and a pixel lit through its density, 86; the fingerprints, 11 |
| Docs-as-code | 2 | the two crates' READMEs |
| Glue | 115 | the kernels: the resample to light, the blurs of three colours, their density, and the light |
| **Total** | **426** | |

`size.py` counted `field.rs`'s tests as code: its test module has two attributes, `#[cfg(test)]` then `#[cfg(feature = "cuda")]`, and the script looks for a `mod` right after the first. They were split by hand.

## Follow-ups and known gaps

- **A tile's pixel still averages stains.** The tiles a frame is resampled from are rendered at the level just finer than its pixel, each pixel the mean of the stains at points at most 0.25 µm apart within it, not of their light. That changes nothing with focus, so it doesn't touch autofocus; it darkens a coarse level a little where the stains vary within its pixel.
- **The renderer's cost:** at 20× on the default surface a full field is 42.6 ms, over §6.15's 40. A blur of a tile with its halo in one pass, rows then columns in shared memory, would save the plane between them, three of the sixteen planes a level's blur reads or writes; and a blur at a lower resolution where it is wide, which ADR-0016 already lists to watch. M5 tunes the renderer, as P3.05a's follow-ups say.
- **No autofocus test in mode 0 in the tests themselves:** the CPU's autofocus in a debug build is too slow for them. The CPU test checks the physics, and the `scans` example's full run the autofocus.
