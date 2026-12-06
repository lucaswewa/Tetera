# ADR-0015: Simulated samples on the GPU

- Status: Accepted
- Date: 2026-11-27; amended 2026-12-06
- Phase: P1.11a; the GPU and the tiles, P1.11b; the section's surface, P3.05a; the ground truth over HTTP, P3.05a′

## Context

- **M1 builds against a simulated instrument** (plan D8, D9): the virtual camera images a simulated H&E section through simulated optics. It must look right at 5×, 20× and 50×, and have depth, for z-scans, autofocus and depth from focus (Q26).
- **The camera wants 20 MP frames** at its frame rate. At 50× that is a field of 260 × 175 µm sampled at 0.048 µm; at 5×, 2.6 × 1.75 mm at 0.48 µm. A stored image of a whole slide at 50× would be terabytes.
- **Tests and checkpoints need the same sample every time,** on every machine, and the GPU must be checkable against the CPU (ADR-0010).
- **Ground truth matters later:** stitching, depth from focus and object recognition (P3) compare their results with where things really are.

## Decision

1. **The sample is procedural:** a pure function of a seed, a position and a depth, giving each stain's density. Nothing is stored but the seed.
2. **Its texture is from the literature:**
   - improved noise (Perlin, 2002) and cellular noise (Worley, 1996), and fBm of them;
   - tissue built from them as fields: a mask, regions, nuclei, collagen, glands, vessels with red cells, fat;
   - a section a few µm thick, nuclei at depths in it, a tilt and folds.
3. **Integer hashes, not tables:** every random choice is a hash of integer coordinates, the seed and a salt for each use, so there is no permutation table to share, and the GPU computes the same choices. Positions are split into lattice cell and offset in double precision; everything else is single precision.
4. **Colour by absorbance:**
   - stain densities in optical density per µm, with Ruifrok and Johnston's (2001) stain vectors;
   - Beer–Lambert for transmitted light.

   So optics, defocus and the light (P1.12) act on physical quantities, not on a picture.
5. **Two passes:**
   - the discrete things (nuclei, red cells) are decided once for each grid cell, each at its own centre;
   - then each pixel is computed on its own, from its column and the cells around it, in a fixed order.

   So threads, tiles and backends can't change a result, and the nuclei can be listed as ground truth.
6. **The CPU twin is the reference;** the GPU (P1.11b) computes the same functions. The phase's behaviour spec states their tolerance.
7. **Tiles on the GPU** (P1.11b):
   - 256 × 256 pixels, keyed by level of detail, position and depth layer;
   - half precision;
   - made on demand, and kept in an LRU cache within a VRAM budget.

## Consequences

- **Gains:**
  - any part of a slide, at any magnification and depth, from a seed;
  - deterministic: the same seed, the same bits, on a backend;
  - ground truth for free: the nuclei and red cells are listed by `nuclei` and `red_cell`;
  - the CPU twin renders a 1,536 × 1,024 field at 5× in about 0.2 s on 8 cores, enough for tests and examples.
- **Costs:**
  - it is a model, not a slide: plausible, judged by eye at Checkpoint A, not histologically exact;
  - each pixel recomputes its fields; the GPU and its cache are what make it fast enough for the live view;
  - floats differ in their last bits between backends, so the twins agree within a tolerance, not exactly.
- **To watch:**
  - whether the camera's rate needs more than the cache gives at 50×;
  - whether P3's object recognition wants more kinds of cell than this model has.

## Alternatives considered

- **Scanned slides,** stored as pyramids: real, but large, fixed, without depth, and with no ground truth.
- **Synthetic images from a generative model:** realistic, but not deterministic across machines, slow, and with no physical stains to blur and illuminate.
- **Permutation-table noise,** Perlin's original: a 512-entry table to share with the GPU, and a period of 256 lattice cells, short on a 100 mm slide.
- **Single precision positions:** too coarse on a 100 mm slide for the 0.05 µm a 50× pixel needs.

## Amendment: P3.05a, the section's surface, seen

- Date: 2026-12-06

### Decision

1. **The section's lower face is a surface:** a plane tilted about a pivot, and a gentle bow, a Gaussian bump many millimetres wide. Its height is 0 at the pivot, bow and all; the service's pivot is the simulator's start. Folds stay as they were, a doubled thickness on the surface, and a nucleus's depth stays relative to the lower face.
2. **Each pixel's blur comes from its own distance to focus,** as a blend of blurs that don't vary, after Nagy and O'Leary (1998):
   - the field is drawn as if the section were flat at a few heights, its levels, a quarter of the depth of field apart, that cover the surface under the frame and the stage's travel during it;
   - each depth group is resampled once, and blurred once for each level;
   - each pixel takes the two levels either side of its height, linearly: hat functions on the levels, which sum to one;
   - the blend is of optical density, before Beer–Lambert, which stays a single pass. Since [ADR-0016's amendment](0016-the-virtual-cameras-model.md#amendment-defocus-blurs-the-light), it is the density of each level's light, blurred.
3. **A flat section is one level, drawn as before, bit for bit,** on the CPU and the GPU.
4. **The camera holds its focus within reach of the section where the frame looks,** at the surface under the frame's middle, not at the slide's plane: a section far from its pivot can still be in focus.
5. **The surface is one of the simulator's truths:** on in the service by default, with small values (Q70), flat under `Truths::ideal()`. A sample loaded may bring its own. Tilts beyond 20 µm a mm, bows beyond 20 µm, and widths outside 1 to 100 mm are refused.

### Consequences

- **Gains:** focus changes across a slide, and across a frame, as on a real one, for focus tracking, focus maps and depth from focus to find.
- **Costs:**
  - each level is a blur of every depth group: two levels for a frame at the defaults, and up to about 40 at 20× at the steepest tilt and bow. On the GPU at the defaults, a full field takes 15 ms at 10× against 11 ms flat, and 88 ms at 50× against 48 ms;
  - between two levels, the blend is within 1.3 % of the light of the field drawn at the pixel's own height in focus, 0.1 % out of focus; at a level, within 10⁻⁴;
  - the GPU keeps one more plane, each pixel's height: 80 MB at full size. It works the heights out in float, the frame's centre from the pivot and from the bow's centre taken in double on the host: within 2 × 10⁻⁴ µm, and some fifty times as fast as in double.
- **To watch:** whether a quarter of the depth of field is close enough for depth from focus (P3.06a), or wants an eighth.

### Alternatives considered

- **A blur for each pixel,** its own Gaussian: exact, but a separable blur can no longer be used, and its cost grows with the blur's area.
- **The frame cut into strips,** each drawn at its own focus: seams where the strips meet, and as many strips as levels anyway.
- **Blending the lit images:** a Beer–Lambert pass for each level, where blending optical density needs one.

### References

- J. G. Nagy and D. P. O'Leary, "Restoring images degraded by spatially variant blur", *SIAM J. Sci. Comput.* 19(4), 1063–1082 (1998).
- S. W. Hasinoff and K. N. Kutulakos, "Confocal stereo", *Int. J. Comput. Vis.* 81(1), 82–104 (2009).

## Amendment: P3.05a′, the ground truth over HTTP

- Date: 2026-12-06

### Decision

1. **The service gives the sample's ground truth:** `simulation.ground_truth(region, step, nuclei)`, from the sample the camera sees. It is for later phases to check against: focus maps, depth from focus, tissue masks and object recognition.
   - **On a grid** `step` µm apart over the region, row by row from its least x and y: the stage's z at which the section's lower face is in focus, `section_z` plus the surface's height; the z at which its middle is, half the thickness higher, which a fold doubles; and how much of the point's column is tissue.
   - **The nuclei** whose centres lie in the region, the sample's own list: each one's centre, its depth above the lower face, its semi-axes and its angle, and the stage's z at which it is in focus, `section_z` plus the surface's height under its centre plus its depth.
2. **The tissue mask is the sample's own:** `HeSample::tissue`, the smoothstep that already decides which columns are tissue, so the mask and the drawing can't disagree. It is 0 over glass, 1 over tissue, and between over the few micrometres of its edge; a vessel's lumen is tissue.
3. **Limits:** at most 250,000 points in a grid, and the nuclei of at most 100,000 of their 10 µm cells, about 10 mm². Larger is refused, not cut short. The nuclei can be left out, for a grid over a whole section.

### Consequences

- **Gains:** a check against the truth needs only HTTP, so an extension or a script can make it as the examples do.
- **Costs:** a full grid's answer is about 12 MB of JSON; the action keeps it a minute, not teta-wot's five.
- **To watch:** whether object recognition (P3.08) wants each nucleus's darkness, or the red cells, listed too.
