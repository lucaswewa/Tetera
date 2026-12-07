# ADR-0033: Volumes on the media plane

- Status: Accepted
- Date: 2026-12-07; amended 2026-12-07
- Phase: P3.07a, volumes in levels; P3.07a′ the routes, items 9 to 12

## Context

- **A z-stack becomes a volume** (P3.07b). At 50×, 21 full frames in colour are 5,472 × 3,648 × 21 voxels, 1.3 GB in 8 bits. M4's app draws volumes with VTK.js in a browser. VTK.js takes a box of a few hundred voxels a side, x first, then y, then z, with a voxel's channels together.
- **The store's volumes (P2.07a)** were grey and kept at one size: OME-Zarr, axes `z, y, x`, in chunks of a plane, 512 × 512.
- **The host held an extension's volume whole until it was finished.** A run holds at most 2 GiB of pixels.
- **A pyramid written by regions (P3.02d)** goes to the store region by region, as it comes. Its smaller levels are made at the finish, each half the one before.
- **Stacks are anisotropic.** At 50×, a pixel is 0.048 µm across at the sample and a stack's step 0.5 µm, ten times as deep. Halving x and y alone keeps every plane at every level. Halving z at every level makes a thin stack's voxels flat within a level or two.

## Decision

1. **A volume may be in colour,** of 1 channel or 3, as an image may.
   - A grey volume is described and kept as before.
   - A colour volume has its channels as its first axis, `c, z, y, x`, in OME-NGFF's order.
   - Chunks are a plane deep and 512 × 512, with all the channels.
2. **A workflow's volume is written plane by plane.**
   - It is begun in the store when the extension begins it, as a pyramid by regions is (P3.02d).
   - Each plane is written as it is given, in any order. A run holds a plane only while it is written.
   - A volume left unfinished leaves nothing.
   - A node's volume is kept with its batch's result, as before, because a node's artifacts are kept once its run ends.
3. **Its smaller levels are made at the finish,** each from the one before.
   - x and y are halved, rounded up.
   - z is halved too once the voxels are near cubes: when a level's voxel is less than √2 times as deep as it is wide. Halving z then leaves the next level's voxel nearer a cube than not halving it.
   - A voxel whose side or depth isn't known is taken for a cube. A single plane stays one.
   - Levels go down to the first whose sides are each 256 voxels or fewer, or to 24 levels.
4. **A voxel of a smaller level is the mean** of the 2 × 2 voxels it halves, or of the 2 × 2 × 2 where z is halved, or of fewer at an odd edge. Whole numbers are rounded to the nearest. This is the pyramid's halving, extended to two planes, and the same code.
5. **A level is made a plane at a time,** each plane from one plane of the level before, or from two where z is halved. A volume larger than memory has its levels made in a few planes' memory.
6. **The levels are the store's.**
   - Each level's size and scale are in the artifact's description, under `levels`. The scale is how many of the finest level's voxels each of its voxels spans along x, y and z.
   - An extension that gives levels is refused.
   - OME-NGFF's metadata gives each level's scale in µm, or in voxels where a length isn't known.
7. **Any box of any level is read back** by the store, its voxels in VTK.js's order.
   - A box that isn't wholly in its level, or that holds no voxels, is refused.
   - A volume kept before P3.07a has one level, its own.
8. **The extension API stays 1.1.**
   - A volume's `channels` is a field of its description. It is left out for grey, so that a grey volume is described as a host of API 1.0 takes it.
   - Python's `artifacts.volume` takes colour planes. It takes each plane from its sequence only when the plane before has been given, so a sequence that reads planes as it is indexed holds one at a time.
9. **Three routes** (P3.07a′), under `/api/v1/volume/{artifact}/`, an artifact found by its ID alone, as deep zoom's are (ADR-0032):
   - **`meta`:** the volume's levels, each its size and scale; its channels and samples' type; and its voxel's side and depth, in JSON.
   - **`slice`:** a slice along `axis`, `x`, `y` or `z`, at `at`, of level `level`, `at` in that level's voxels.
   - **`brick`:** a box in the finest level's voxels, cut at the volume's edge, at the finest level that holds it in `voxels` or fewer, 256³ by default and 512³ at most. Each end is rounded out to the level's voxels. A box that holds no voxel of the volume, or that no level holds in so few, is refused.
   - A 404 for what isn't a finished volume; a 400 for a query that isn't one.
10. **Slices and bricks are binary:** a header of 64 bytes, little-endian, then the voxels, x first, then y, then z, a voxel's channels together.
    - The header: `TVOL`; its version, 1; the samples' type, 0 for 8 bits, 1 for 16 and 2 for floats; the channels; the level; the voxels' size, and where they are in the level; the level's scale; a voxel's width, height and depth at the level in µm, 0 where it isn't known; and 4 bytes of 0.
    - `tetera_api::volume::Header` writes it and reads it, for the routes, their tests and the example.
11. **8 bits by default,** through a look, `black`, `white` and `gamma`, deep zoom's own with its defaults (ADR-0032). With `raw=true`, the volume's own samples, little-endian.
12. **A slice or a brick is read a plane at a time,** the planes in parallel on rayon's threads, each into its place in the answer. A brick holds its answer and a plane a thread: a brick of 512³ colour voxels, 403 MB.

## Consequences

- **Gains:**
  - A volume may be larger than memory, as a mosaic may. `large-pyramid -- --volume` writes 2.5 GB of colour voxels plane by plane. The server's memory grew by at most 78 MiB.
  - The 50× stack's levels halve x and y three times, keeping all 21 planes, and then halve z with them: 5,472 × 3,648 × 21 down to 171 × 114 × 6.
  - Other OME-Zarr tools see each level with its scale.
  - VTK.js asks for a box and a budget, and is given the finest level that holds it: it needs to know nothing of how the levels were made (P3.07a′).
  - A brick of 512³ colour voxels, 403 MB, took 65 ms on the server and 227 ms for the round trip, though its test pattern compresses far better than a stack would.
- **Costs:**
  - The finish reads the volume back once, to make the levels. For the 2.5 GB volume this took 6.0 s, against 12.3 s for writing its planes.
  - A box across planes reads a chunk per plane. A slice along x or y reads a column of chunks in every plane.
  - Bricks aren't kept: each is read again. Two bricks of 512³ in colour at once hold 806 MB.
  - An extension that builds the Rust SDK's `Contents::Volume` field by field gains a field, `channels`. Its source changes; what crosses the boundary doesn't.
- **To watch:**
  - Voxels flatter than cubes stay as flat at every level, as z is halved with x and y and never more often. No stack in M3 has them.

## Alternatives considered

- **Chunks of 64 × 64 × 64,** as volume viewers often use. A box would read fewer chunks. But a volume is written a plane at a time, so such a chunk would be written 64 times over, or 64 planes held.
- **Levels made as the planes come,** without reading them back. Planes may come in any order, and a volume left unfinished would have had its levels made for nothing.
- **z halved once its depth is less than the next level's side,** as OScope's documents have it. Voxels then end between 1 and 2 times as deep as they are wide. Halving at √2 times leaves them between 1/√2 and √2: nearer cubes.
- **Never halving z.** A deep stack's coarse levels keep every plane, and a box's budget goes on depth.
- **Halving z at every level.** That is right for cubes, but a thin stack loses its depth within a level or two.
- **Every volume written to the store at once, a node's too.** A node's artifacts are kept with its batch's result, which isn't made until its run ends.
- **The chunks themselves, to a viewer that reads OME-Zarr in the browser** (P3.07a′). It needs zstd in the browser, a new class of JavaScript dependency (Q71), and the look in the browser; and VTK.js would still want a voxel's channels together. M4 may revisit it.
- **The header in HTTP's headers, or in JSON before the voxels.** A page would read two places, and a page of another origin may read only the headers it is allowed. Fixed binary fields take a few lines in any language.
- **A brick's box in a level's voxels,** the level the client's choice, from `meta`. A budget leaves the choice to the server, which knows the levels, and keeps VTK.js's side to one number.
- **The coarsest level when none holds the box in the voxels asked for.** A client given more than it asked for may not have room for it; the refusal says what the coarsest needs.
