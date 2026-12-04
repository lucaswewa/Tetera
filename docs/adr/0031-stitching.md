# ADR-0031: Stitching

- Status: Accepted
- Date: 2026-12-04
- Phase: P3.02c (P3.02c′ adds the solve, P3.02e the workflow)

## Context

- **A scan takes tiles on a grid.** Neighbours overlap a little, 10 % by default. The stage says where each tile was taken, but it is off by a few µm each time. A mosaic laid out by the stage alone shows seams.
- **The tiles can say where they truly are.** Where two overlap, they show the same piece of the slide. Matching the two gives the pair's true shift.
- **Some overlaps show only glass.** Glass has no detail to match, so a shift found there is a guess. It must be known as one, and left out.
- **A wrong shift that is trusted is worse than none.** The solve (P3.02c′) puts all the shifts together, and a trusted wrong one pulls tiles out of place.
- **Stitching is an extension** (R10). It may use only the public SDK, so it can't use `tetera-imaging`.

## Decision

1. **Stitching lives in `extensions/rust/ext-stitch`.** It starts as a library; P3.02e makes it the extension's workflow.
2. **It works in pixels, on the mosaic's axes.** The caller turns the stage's µm into pixels with the camera's geometry (P3.02b), which also takes out the camera's angle. So two tiles differ only by a shift.
3. **Pairs:** two tiles are a pair when the frames the stage expects overlap, and along one axis by at least half of the smaller tile. Tiles that touch only at a corner aren't a pair.
4. **Each pair's shift is found by phase correlation** (Kuglin and Hines, 1975), in three steps:
   1. The overlap the stage expects, binned to at most 1,024 pixels a side, is searched within a radius of the stage's shift: 64 pixels by default.
   2. The overlap is cut again where that says, and correlated at full size.
   3. The second overlap is moved back by the shift found, and correlated again, for what is left. This is done twice.
5. **To a fraction of a pixel:** the phase spectrum is weighted by a Gaussian, which makes the peak a Gaussian 1.5 pixels wide (Takita et al., 2003). The middle of the Gaussian through the peak and its two neighbours gives the fraction (Willert and Gharib, 1991).
6. **The confidence is the peak's height:** how much of the two overlaps' detail agrees on the shift, from 0 to 1. A shift under 0.25 is given, but marked as not to be trusted. Glass scores under 0.2.
7. **An overlap under 16 pixels on a side has no shift.**
8. **The FFT is `rustfft`'s,** already in the workspace.

## Consequences

- **Gains:**
  - On synthetic scans of 1,600 × 1,200 tiles with stage errors of 10 pixels, every pair over tissue is kept and within 0.12 pixel; every pair over glass is dropped.
  - A kept shift is rarely wrong. On 20 scans of the simulator's 912 × 608 frames, none of the 480 pairs was kept more than 0.5 pixel off.
- **Costs:**
  - Each pair takes four correlations: about 57 ms a pair for tiles of 1,600 × 1,200.
  - The second correlation is at full size. For the camera's full 5,472 × 3,648 frames, it is about 2 million pixels.
- **To watch:**
  - **Small overlaps:** with overlaps of 64 pixels, a few pairs were kept up to 0.5 pixel off. The solve weighs each pair by its confidence, and drops a pair that disagrees with the rest (P3.02c′).
  - **Glass with fixed patterns:** dust on the sensor is in the same place in every tile. It isn't in the synthetic tiles. The flat field takes most of it out.

## Alternatives considered

- **Foroosh, Zerubia and Berthod's fraction (2002),** planned first. It assumes the peak is a sinc. On real overlaps, with noise and a window, the high frequencies make the peak a spike: a quarter of a pixel was read as 0.03. The Gaussian weight fixes this.
- **Normalised cross-correlation as the confidence** (Lewis, 1995), planned first. Soft spots a pixel or two out of place still match at over 0.9. So it can't tell a pair a few pixels off from a good one. On 20 scans of the simulator's frames, 29 pairs were kept more than a pixel off. The peak's height kept none of them.
- **No rounds: one correlation at full size.** The window fades each overlap at its own edges, which pulls the fraction toward none. Moving the second overlap back leaves almost no shift, and the pull goes with it.
- **Only the middle of the overlap at full size,** to keep the work small. Tissue at one end of an overlap was cut off. With the middle alone and no rounds, the example's worst pair was 0.69 pixel off; with the whole overlap and the rounds, 0.11.
- **Cross-correlation by hill climbing,** as MIST does (Chalfoun et al., 2017). It needs many correlations at each step. Phase correlation gives the fraction at once.
