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

## Amendment: P3.02c′, the solve

- Date: 2026-12-04

### Decision

1. **Each tile's place is found by weighted least squares** over the kept pairs: each pair asks that the second tile's place, minus the first's, be its shift, weighted by its confidence. Across and down are solved apart.
2. **By conjugate gradients** (Hestenes and Stiefel, 1952). No matrix is stored, so it scales to thousands of tiles.
3. **Groups are placed by the stage.** Tiles tied together by kept pairs form a group. The shifts can't say where a whole group sits, so each group's tiles lie, on average, where the stage says. A tile with no kept pair, such as one over glass, stays where the stage put it.
4. **A wrong shift:** Huber's weights (Huber, 1964) for 5 rounds, cutting the weight of a pair that misses by more than 0.5 pixel. Then, while a pair misses by more than 1.5 pixels, the one that misses most is dropped and the solve starts again (as Preibisch, Saalfeld and Tomancak, 2009).
5. **What it gives:** each tile's place, and what became of each pair: used, with its miss; unsure, left out by P3.02c; or dropped because it missed.

### Consequences

- **Gains:**
  - On 8 synthetic scans of 5 × 5 tiles of 1,600 × 1,200, with stage errors of 10 pixels and one pair made 15 pixels wrong, every tile on tissue was within 0.09 pixel of its truth, once the common shift was taken out. The wrong pair was dropped each time, and no other. The pairs used missed by at most 0.06 pixel.
  - One wrong pair, from 0.05 to 6 pixels wrong in steps of 0.05, moved tiles by at most 0.44 pixel on a 3 × 3 scan, and 0.30 on a 5 × 5. It was dropped from 2.25 pixels wrong on the 3 × 3, and from 2.1 on the 5 × 5.
- **Costs:** none of note; a 5 × 5 scan solves in under a millisecond.
- **To watch:**
  - **A small wrong shift is softened, not dropped.** A pair under about 2 pixels wrong stays, and its neighbours take some of it: up to the 0.44 pixel above. P3.02c's confidence makes such pairs rare: on 480 pairs of the simulator's frame size, none was kept more than 0.5 pixel off.
  - **A pair that truly misses by over 1.5 pixels is dropped,** even if it is right: for instance, if the tiles were bent. Good pairs missed by at most 0.06 pixel.
  - **A wrong shift that is a group's only tie** can't be found: it always fits.

### Alternatives considered

- **A weak pull of each tile toward the stage,** as the plan first said. It also pulls tiles a little out of place within a group. At a thousandth of a pair's weight, with stage errors of 10 pixels, it moved tiles by up to 0.02 pixel on a 5 × 5 scan, 0.06 on 10 × 10 and 0.09 on 20 × 20. That is small, but it grows with the scan, and the pull's strength is one more number to choose. Placing each group by its average does what the pull was for, with no error and nothing to choose.
- **A dense solve** (Cholesky). Simple, but its work grows as the cube of the number of tiles.
- **Dropping the worst pair alone, without Huber's weights.** Least squares spreads a wrong shift over its neighbours: a pair 3 pixels wrong was seen to miss by only 1.25 pixels, and was kept. Huber's weights keep the error on the wrong pair, and it is dropped.
- **The plan's limits, 1 pixel for Huber and 3 for the drop.** A wrong pair was dropped only from about 4.5 pixels, and one 3 or 4 pixels wrong moved tiles by up to 0.87 pixel on a 3 × 3 scan, and 0.60 on a 5 × 5: past the phase's aim of 0.5. Halving both keeps every tile within it.

## Amendment: P3.02e, the workflow and the mosaic

- Date: 2026-12-04

### Decision

1. **The workflow `stitch.mosaic`,** of the extension `org.tetera.stitch`, is a compute workflow. It reads a scan's dataset, each tile through a recipe that gives 8-bit colour (`raw-to-colour` by default, so with the dataset's calibration). It places the tiles (P3.02c and P3.02c′) and blends them into one picture.
2. **Where the stage put each tile:** its µm, less the first tile's, turned into pixels by the inverse of the geometry's camera-to-stage (P3.02b). The mosaic is on the camera's axes.
3. **Matching reads each tile once.** Of each, only the windows its pairs need are kept, in grey: green twice, red and blue once, over four. A window is the overlap the stage expects, widened by how far the search may reach (the radius, the binning and the rounds), and cut to the tile. A pair is matched as soon as both its windows are read, and let go. The shift between the windows is turned into one between the tiles by their corners.
4. **The layout:** the solve's places, moved by whole pixels so that the mosaic starts at (0, 0), and as large as the last pixel any tile covers. Each tile keeps its fraction of a pixel: it is resampled at its place, between its four nearest pixels.
5. **Feathering** (Szeliski, 2006): each mosaic pixel is the mean of the tiles over it, each weighted by its distance to its own nearest edge, 0.5 at an edge pixel. A pixel no tile covers is black.
6. **Bands:** the mosaic is made a band of rows at a time, each from only the tiles over it.
   - A band's sums take 16 bytes a pixel, at most 256 MiB, in whole chunks of 512 rows.
   - A tile that reaches the next band is kept for it, as many as fit in 1 GiB. One that doesn't fit is read again.
   - Each band is written to the pyramid by regions (P3.02d) as soon as it is made, as many columns at a time as a region holds.
7. **Its results:**
   - the mosaic, a pyramid in 8-bit sRGB (Q72), kept with the scan's dataset;
   - two tables: `tiles`, each tile's place and how far that is from the stage's; and `pairs`, each pair's shift, its confidence, what became of it and its miss.

### Consequences

- **Gains:**
  - **The example's full run:** 25 tiles of 5,472 × 3,648, from a stage with a backlash of 2 µm and an error of σ 0.2 µm a move, stitched in 67.7 s into a mosaic of 25,325 × 16,997, in 34 bands. Every tile was within 0.03 pixel of its truth; the stage had put them up to 6.2 pixels off. The server's memory grew by at most 1.1 GiB.
  - **Synthetic scans,** in the host's tests: every tile within 0.5 pixel of its truth. Where tiles overlap, the mosaic differs from each tile by less than the noise of two tiles.
  - **Bands of any height make the same mosaic,** to the last bit, as one band.
- **Costs:**
  - Each tile is read through the recipe twice: once to place it, once to blend it.
  - Memory: up to 1 GiB of tiles kept across bands, and 256 MiB of band, besides a region's copies (P3.02d).
- **To watch:**
  - **Tiles of different brightness** aren't evened out. Feathering hides a difference of a few percent, not more.
  - **A tile with no kept pair,** such as one over glass, stays where the stage put it: off by the stage's error. Glass shows no seam.

### Alternatives considered

- **Whole tiles held while matching.** 25 full tiles in colour are 1.5 GB; the windows of them that the pairs need are a tenth of that.
- **Blending by bands of frequency** (Burt and Adelson, 1983). It keeps fine detail sharp across a seam that feathering would blur, where tiles are a little out of place. But it needs a pyramid of each tile's band, with margins, and the tiles are placed within a tenth of a pixel. A follow-up, if seams show on real tiles.
- **Each tile at its nearest whole pixel,** with no resampling. Up to half a pixel off: details in the overlaps would double.
- **Seams cut between tiles,** each pixel from its nearest tile alone (Voronoi). No blur, but any difference in brightness shows as an edge.
- **One table of tiles and pairs,** as the spec said. Their rows are different things; two tables are simpler to read and to plot.

## Amendment: P3.09b, a library

- Date: 2026-12-08

### Decision

1. **Stitching lives in `extensions/rust/stitching`,** a library, no longer in `ext-stitch`: the histo scan (P3.09b′) stitches within its own run, and one extension's library can't link another's ([ADR-0034](0034-code-that-extensions-share.md)). `ext-stitch` is the extension alone, its workflow the library's.
2. **The mosaic's run says its progress through its caller** (`Mosaic::run_with`). As an extension's workflow, its progress is the run's, as before.
