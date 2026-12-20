# ADR-0023: The calibration model

- Status: Accepted
- Date: 2026-11-28
- Phase: P1.18a

## Context

The instrument's images need correcting before they are trusted:

- **for the sensor's own signal,** its dark;
- **for the shading,** the light's and the optics';
- **for the colours,** the light's and the sensor's;
- **for the geometry,** a pixel's size at the sample and the camera's rotation against the stage, for measurements and for tiles placed side by side.

Each depends on the objective fitted, and each changes as the instrument ages or is serviced, so it is measured again from time to time. The ISP already applies a master dark, a flat field and a colour matrix (P1.06a), and the pipeline has their nodes (P1.08b). Nothing yet measures them, keeps them, or chooses which to use.

The facts that shape it:

- **a master dark matches one camera configuration:** its mode, binning, exposure and gain. P1.06a's `DarkLibrary` already selects one by them, exposure within 2 %;
- **the flat, the geometry and, in a microscope, the colour depend on the objective:** its vignetting and its magnification, and the light through it;
- **people need to know which calibration made an image,** and to go back to an earlier one if a new one is bad;
- **the plan keeps one SQLite file,** `tetera.db`, for the datasets' index, the jobs' history and the calibration sets (plan §6.9).

## Decision

1. **A calibration set belongs to an objective,** by its name in the catalogue. It holds up to four parts, each with how and when it was measured:
   - **darks:** master darks, any number, each for its mode, binning, exposure and gain;
   - **the flat:** a master flat, less its dark, for one mode and binning;
   - **the geometry:** the camera-to-stage affine, a similarity: the pixel's size at the sample and the camera's rotation;
   - **the colour:** white balance gains and a 3 × 3 colour matrix, with the chart's error, ΔE00.
2. **Versions:** each routine's result makes the objective's next version, numbered from 1, its other parts copied from the version before. A version never changes once written, so an image's metadata can name it. **The current version** is the newest, unless another is chosen; choosing one doesn't remove the others.
3. **Storage:** the sets in `tetera.db`, a row each, its parts as JSON; the masters as files under the data root, `calibration/<objective>/<version>/`, their names in the JSON. Masters are raw 16-bit samples with their layout in the JSON: they are read whole, by the ISP, and never by other tools.
4. **Use without being asked:**
   - **the ISP** takes the fitted objective's current set: the dark the `DarkLibrary` selects for the camera's configuration, the flat if its layout matches, and the colour in place of the camera's own white balance. A part that is missing or doesn't match is left out, as now;
   - **the geometry** gives datasets their pixel size, and in M3, stitching its tiles' places;
   - **datasets name the version** they were taken with.
5. **The routines are jobs** of the hardware queue, run by the `calibration` Thing, each writing a version; the steps a wizard follows come from the Thing.
6. **The simulator has truths** for each part: a fixed pattern and crosstalk in its sensor, each objective's true magnification, the camera's rotation, and targets to calibrate on: a blank field, a stage micrometer and a colour chart. Each routine is tested by what it recovers of them.

## Consequences

- **Gains:**
  - each image's corrections are known, by the version its metadata names;
  - a bad calibration is undone by choosing the version before;
  - the ISP needs no setting by hand when the objective changes;
  - each routine is measured against a truth before real optics.
- **Costs:**
  - a set grows with each version, its masters with it: about 40 MB for a full-resolution dark or flat; old versions are kept until deleted;
  - a dark is needed for each configuration the user takes images at; one that doesn't match leaves the dark uncorrected.
- **To watch:**
  - whether the colour should belong to the objective or to the light and camera alone, on real optics (P5.04);
  - whether darks age faster than the rest, and want refreshing on their own;
  - a flat for each mode and binning, if the live view's binned one isn't enough for captures.

## Alternatives considered

- **One set for the instrument,** not each objective: simpler, but the flat and the geometry change with the objective.
- **Sets that are edited in place:** smaller, but an image's calibration couldn't be named or restored.
- **Masters as OME-Zarr datasets:** readable by other tools, but they are read whole by the ISP alone, and a dataset's index, thumbnail and project don't fit them.
- **Calibrating from the images themselves,** as BaSiC (Peng and others, 2017) does for the flat and dark: no blank field needed, but less exact where one can be had. A follow-up for whole-slide scans in M3, where shading varies across a slide.

## Amendment: P3.02e, the stage's errors

- Date: 2026-12-04

### Decision

1. **The simulator's stage errs** as a stepper without encoders does, in x and y; z is exact.
   - An axis that moves stops half its backlash short, the way it moved, and off by an error of its own, drawn from a normal distribution.
   - An axis that doesn't move keeps its error, and homing clears it.
   - The stage reports where it was sent. Each simulated frame records where the stage truly was, as `truth` in its metadata, kept with the dataset.
2. **Two more truths:** `stage_backlash_um`, 2 µm by default, and `stage_move_um`, σ 0.2 µm. They are on in the service by default (Q70); `Truths::ideal()` turns them off.
3. **The pixel-size routine reaches each of its places from the same side,** from 20 µm below in x and in y. The backlash is then the same at each place, and cancels out. Each move's own error isn't taken out; it averages over the routine's places.

### Consequences

- **Gains:** stitching is tested against errors it has to correct, and against a truth.
- **Costs:** the geometry found on the simulator is off by the moves' errors: in one smoke run, the pixel by 0.5 % and the angle by 0.14°. Tests and examples that check the geometry against its truths turn the moves' errors off.
- **To watch:** whether 20 µm is more than a real stage's backlash.

### Alternatives considered

- **The routine as it was,** each place reached from wherever the stage was. With a backlash of 2 µm, the pixel came out 4.6 % off.
- **A stage that reports where it truly is,** as one with encoders does. Then stitching would have nothing to correct, and the simulator would test nothing.

## Amendment: P5.04a, darks and flats on the real camera

- Date: 2026-12-18

### Context

Beside the real camera, the light is set by hand (Q104), so the routine's "light off" is only a word to a light that doesn't hear it. The real camera's frames are 16 bits deep in every mode, and its black level is 0, set by the open (P5.03b′). The virtual stage moves nothing the real camera sees. A blank slide carries dust of its own, which a flat must not keep.

On the MIChrome 20 beside the instrument's lamp, green is 4.4 times red and 5.7 times blue. With green at 65 % of full scale, a frame's noise at each site is 1.25 % in green, 3.5 % in red and 4.9 % in blue. After 16 frames, two places' red and blue sites differ by 1.2 to 1.7 % from noise alone (P5.04a's manual test).

### Decision

1. **A dark must be dark.** Each configuration's first frame is checked before its frames are taken: its mean, less the frame's black level, over full scale, is at most 1 %. Otherwise the dark is refused: "switch the light off, or cap the lens, and take it again". The report keeps that share, the black level, and the offset measured, the master's median less the black level (the spec's "measured, not assumed").
2. **Darks by setting.** The `dark` action takes the configurations asked for, each a mode, depth, binning, exposure and gain. Without them, it takes the live view's, then each mode at its deepest bits, which on the real camera is 16, not 12.
3. **The flat's level.** The first frame at each place, less its dark, has its brightest colour's mean between 40 % and 80 % of full scale (the spec's), and at most 0.1 % of its sites are at 99.5 % of full scale or more. Otherwise it is refused, naming the colour and saying to raise or lower the exposure or the light. The brightest colour, not the mean of all: on the camera the mean was 52 % with green at 89 %.
4. **The flat at two places.** Dust in the optics stays put when the slide moves, and dust on the slide moves with it. So each site's value at two places is divided by its colour's mean there, and each site's neighbourhood is compared: the 5 × 5 sites of its own place in the mosaic around it, fewer at the edges. That divides a site's noise by 5, while dust many sites across still shows. Where the neighbourhoods agree within 3 % of the colour's mean, the master takes the two sites' mean. Where they don't, it takes the site at the place whose neighbourhood is brighter, since dust only darkens. The flat is refused:
   - if more than 5 % of the sites differ ("clean the slide, or take another");
   - if a colour's mean changed by more than 5 % between the places ("the light changed");
   - if the camera was set otherwise between them.
5. **Who moves the slide.** The stage moves it 1 mm in x, and back, where moving the stage moves the slide the camera sees: the simulator's camera, or a real stage. Otherwise the person does. The `flat` action's first place is then kept by the `calibration` Thing, for the fitted objective, and makes no version. The step says its second place is next. The second makes the master, and the version. `places` chooses: `stage`, `first` or `second`.
6. **The wizard asks** by the devices (`simulation.devices`): beside a camera that isn't the simulator's, for the light off or the lens capped before the dark; and, with the stage virtual, for a blank slide, then for it moved by hand.

### Consequences

- **Gains:** a dark taken with the lamp on, easy to do by hand, is never kept. The flat leaves out the slide's dust, and keeps the optics'. The flat is taken where the sensor is linear, well above its noise and below saturation.
- **Costs:** a flat takes twice the frames. By hand, it is two jobs, the first kept in memory only: a server restarted between them forgets it, and the first is taken again. The examples and the soak calibrate at 5 ms, inside the new range at 10×, 20× and 50×.
- **Seen on the camera:** compared site by site, noise alone moved 15 % of two halves of one place's frames, and the slide 19.9 % between two places. By neighbourhood, two places on that slide still differed over 12.1 %, its specks, about 30 µm across, moving with it; cleaned, it kept as many, and the flat was refused, rightly. A flat that passes at two places by hand is still to be seen on the camera.
- **To watch:** a flat of 16 frames carries about 1 % noise at each red or blue site, which corrected frames inherit. More frames, or a brighter lamp in red and blue, would lower it.

### Alternatives considered

- **The light trusted to be off,** as on the simulator: the real one isn't told.
- **The median of three or more places:** it rejects dust as well, but asks the person to move the slide twice.
- **One place, defocused further:** dust on the slide blurs but doesn't go, and the optics' dust blurs with it.
- **Sites compared one by one, the limit raised to clear the noise:** at five times a site's noise, 6 to 9 % for red and blue, faint dust would pass. A neighbourhood keeps 3 % and sees it.
- **The mean of all colours for the level:** the brightest colour can then pass 80 %, out of the sensor's linear range.

## Amendment: P5.04b, the pixel from a checkerboard

- Date: 2026-12-18

### Context

Beside the real camera the stage is virtual, and moves nothing the camera sees, so the pixel can't be found by the stage's moves (decision 1's similarity). A checkerboard slide is at hand (Q105): its squares' side is on its label. Datasets, stitching and the page's stage moves read the geometry's angle and camera-to-stage affine as the camera against the stage.

### Decision

1. **The pixel from one frame of a checkerboard.** A checkerboard's power spectrum has its strongest peaks on its diagonals, at right angles, each √2 sides apart (Bracewell 2000). The frame's green image is levelled by the polynomial of degree 4 that fits it, over it or over a tenth of the mean where it is less, Hann-windowed and transformed. The two diagonals are its strongest bin beyond 3 cycles across the shorter side, and the strongest at least 45° from it, each refined to a fraction of a bin (Grandke 1983). The frame's pixel is the side's √2 over their periods, averaged, and the sensor's at the sample that times the nominal sensor pixel over the nominal frame pixel, as for a binned mode.
2. **It is refused, saying what to change:** an even field (under 0.1 % over its shading); a diagonal under 100 times the median of its ring of the spectrum; a period under 4 pixels of the green image; fewer than 8 periods across its shorter side; the two periods more than 1 % apart; or the two more than 0.5° from right angles.
3. **Kept beside the nominal.** The geometry part keeps its checkerboard, optional and absent in sets before: the side, both periods and the board's angle against the sensor. The report has the nominal pixel and the ratio. The part's angle is 0, and its affine the pixel times the identity, as without a geometry: the board's angle is against the sensor, not the stage, and isn't taken for the camera's rotation.
4. **Which routine.** The `pixel_size` action with `pitch_um` takes the checkerboard; without it, the stage's moves, refused at once where the stage doesn't move the slide the camera sees. The wizard asks for the side beside such a camera, and on the simulator loads its own board for the step when one is given.
5. **The simulator's checkerboard,** a fourth target (decision 6): chrome squares of 10 µm, at 0.05 transmittance, over 6 × 6 mm, blurred by the product of each axis's blurred square wave, the Gaussian being separable, on the CPU and in CUDA alike.

### Consequences

- **Gains:** the pixel can be found beside the real camera with the stage virtual, in a second, from a slide whose side is known and suits the objective. On the simulator it is within 0.03 % of the truth at every objective, the camera turned to 30°, and the grid alone finds a board's periods to a thousandth turned to 45°.
- **Costs:** the camera's rotation against the stage waits for a real stage's moves; until then, stitching and the page's moves take no rotation. A board's side must suit the objective: 8 periods across the field and 4 pixels a period bound it. The 10 µm board needs the whole sensor at 50×.
- **To watch:** a board's printing error is the pixel's: the label's side is taken as true. A board out of focus or tilted shows as its diagonals' periods apart, or not at right angles.

### Alternatives considered

- **The stage micrometer's lines,** along two rows (P1.18a's example): the lines are thin, and a row's profile needs the lines nearly square to the sensor.
- **Corners found and fitted, as in camera calibration:** each corner's place needs a model of the blur; the spectrum takes every square at once, and its peaks' places are what the pitch needs.
- **The board's angle stored as the camera's rotation:** it is against the sensor, and the stage's axes aren't seen; stitching would turn tiles by the board's misplacement on the slide.
- **A parabola through the logarithm of the power** to refine each peak: it was off by a hundredth of a bin, a tenth of a percent at ten bins out; Grandke's interpolation is exact for a Hann-windowed tone.
