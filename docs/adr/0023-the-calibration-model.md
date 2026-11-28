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
