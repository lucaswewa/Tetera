# stitching

Tetera's stitching (P3.02c, P3.02c′, P3.02e). A scan takes tiles on a grid, and the stage says where each one was taken. But the stage is off by a few µm each time, so a mosaic laid out by the stage shows seams. Where two tiles overlap, they show the same piece of the slide. This crate matches the two overlaps to find how far apart the tiles truly are: each pair's **shift**, and how sure it is. Then it puts all the shifts together to find where each tile lies: its **place**. Then it blends the tiles into one picture: the **mosaic**.

It is a library, which first-party extensions link (P3.09b, [ADR-0034](../../../docs/adr/0034-code-that-extensions-share.md)). [`ext-stitch`](../ext-stitch/README.md) is its workflow, `stitch.mosaic`, as an extension, `org.tetera.stitch`; and a workflow that stitches within its own run, as the histo scan does, calls `Mosaic::run_with`, which says its progress through the caller. It uses only the public SDK.

## The workflow `stitch.mosaic`

A compute workflow: it needs no permission, and runs beside the microscope's jobs.

| Parameter | Default | What it is |
|---|---|---|
| `dataset` | | The scan's dataset ID |
| `name` | the scan's, `, stitched` | The mosaic's name |
| `recipe` | `raw-to-colour` | The recipe each tile is read through: one that gives 8-bit colour |
| `radius_px` | 64 | How far off the stage may be, in pixels along each axis |
| `band_rows` | as many as 256 MiB holds | The rows of the mosaic blended at once |

1. **Where the stage put each tile:** its µm, from the dataset, turned into pixels on the camera's axes by the dataset's geometry (P3.02b), which takes out the camera's angle.
2. **Each pair's shift.** Each tile is read once, through the recipe, in 8-bit colour. Of it, only the windows its pairs need are kept, in grey: the overlap the stage expects, and around it as far as the search can reach. Each pair is matched once both its windows are read, and they are let go.
3. **The places,** by the solve.
4. **The blend, a band of rows at a time,** each from only the tiles over it. Each tile is resampled to its place, between its four nearest pixels. Each pixel is the mean of the tiles over it, each weighted by its distance to its own edge: from 0.5 at an edge pixel to half the tile's shorter side in the middle (feathering). A tile is kept for the next band while it reaches it, as long as all those kept fit in 1 GiB; else it is read again. Where no tile reaches, the mosaic is black.
5. **What it keeps with the scan:**
   - **The mosaic,** a pyramid of 8-bit sRGB (P3.02d), written a band at a time, its pixel the geometry's;
   - **`tiles`,** a table: each tile's place in the mosaic, its top-left pixel, where the stage was, and how far the place is from where the stage put it, the mosaic's own shift taken out;
   - **`pairs`,** a table: each pair's shift, its confidence, and what became of it: `used`, `unsure` or `missed`, with how far the places miss its shift.

**Its result:** the three artifacts' IDs, the mosaic's size and pixel, the radius searched, each tile's place, how many pairs were used, unsure and missed, and how many bands it took.

**Memory stays bounded,** whatever the scan's length: the windows of the tiles whose pairs aren't matched yet, about a row of tiles' edges; a band's sums, at most 256 MiB; and the tiles kept, at most 1 GiB.

## What it gives

| Item | What it does |
|---|---|
| `pairs(&frames)` | The neighbours: tiles whose frames overlap along a side, by at least half the tile. Tiles that touch only at a corner aren't neighbours |
| `shift(&first, &second, &options)` | One pair's shift, to a fraction of a pixel, and how sure it is. `None` if the overlap is under 16 pixels on a side |
| `shifts(&tiles, &options)` | Every pair's shift |
| `solve(&frames, &shifts, &options)` | Each tile's place, from every pair's shift, and what became of each pair |
| `place(&tiles, &options)` | `shifts`, then `solve`, in one call |
| `synthetic` | Synthetic scans to try it on: a slide of glass and tissue, tiles taken with stage errors and noise, and where each truly lies |

**Everything is in pixels, on the mosaic's axes.** A tile's `expected` place is where the stage says its top-left pixel lies. Turn the stage's µm into pixels with the camera's geometry (P3.02b), which also takes out the camera's angle.

**A shift** is the second tile's place minus the first's. Its **confidence** runs from 0 to 1: how much of the two overlaps' detail agrees on the shift. Glass scores under 0.2. A shift under `options.confidence` (0.25) is marked as not kept.

**What became of a pair** (`Fate`): `Used`, with how far the places found miss its shift; `Unsure`, left out because it has no shift or one not kept; or `Missed`, dropped because the places missed its shift by too much.

**Options:**

| Field | Default | What it is |
|---|---|---|
| `radius` | 64 | How far off the stage can be, in pixels, along each axis. The shift is looked for only this far from the stage's |
| `confidence` | 0.25 | The least confidence a shift is kept with |
| `longest` | 1,024 | An overlap longer than this on a side is binned for the first search |
| `huber` | 0.5 | In the solve, a pair that misses by more than this many pixels has its weight cut |
| `huber_rounds` | 5 | How many times the solve cuts the weights and solves again |
| `drop_over` | 1.5 | While a pair misses by more than this many pixels, the one that misses most is dropped |

## How it works

1. **The first search:** the overlap the stage expects is cut from each tile, binned if it is large, and matched by phase correlation (Kuglin and Hines, 1975), within the radius.
2. **At full size:** the overlap is cut again where that says, and matched again.
3. **What is left:** the second overlap is moved back by the shift found, and matched once more. This is done twice.

The phase spectrum is weighted by a Gaussian, so the peak is a Gaussian too (Takita et al., 2003). Its middle, through the peak and its two neighbours, gives the fraction of a pixel (Willert and Gharib, 1991). The peak's height is the confidence.

**The solve:**

1. **The fit.** Each kept pair asks that the second tile's place, minus the first's, be its shift, weighted by its confidence. The places that miss least, squared and weighted, are found by conjugate gradients (Hestenes and Stiefel, 1952).
2. **Groups.** Tiles tied together by kept pairs form a group, placed so that on average it lies where the stage says. A tile with no kept pair, such as one over glass, stays where the stage put it.
3. **A wrong shift.** For 5 rounds, a pair that misses by more than 0.5 pixel has its weight cut (Huber, 1964). Then, while a pair misses by more than 1.5 pixels, the one that misses most is dropped, and the solve starts again.

A wrong shift can only be found where tiles are tied together by more than one path, as around a loop. [ADR-0031](../../../docs/adr/0031-stitching.md) says why it works this way.

## How to try it

```bash
cargo test -p stitching
```

Whole and fractional shifts with noise; a shift past the radius, not found; the pairs; glass dropped; the solve, with a wrong shift dropped and tiles with no pair; scans of 4 × 4 tiles. A pair's windows give the same shift as its whole tiles; the stage's places by the geometry; feathering's weights; a band's tiles; a band's blend.

The workflow, through the host, on synthetic colour tiles (`cargo test -p tetera-ext --lib stitch`): each tile within half a pixel of its truth, the mosaic the same in bands as in one, and where tiles overlap, no further from each than one tile's noise from another's; a scan of one tile; a cancel half-way, which leaves nothing; and the refusals.

```bash
cargo run --release -p tetera-api --features cuda --example stitch
```

The whole thing on the simulator: 10× calibrated, a 5 × 5 snake scanned with the stage's errors, stitched, and each tile's place printed against its truth. See [`tetera-api`'s README](../../../crates/tetera-api/README.md#the-stitch-workflow).

```bash
cargo run --release -p stitching --example shifts
```

5 × 5 synthetic tiles of 1,600 × 1,200 pixels, overlapping by 10 %, with stage errors of σ = 10 pixels. It prints each pair's shift beside its truth, and its confidence. Then it checks that each pair over tissue is within 0.25 pixel, and each over glass is dropped. `-- --seed N` makes another scan. `-- --smoke` takes smaller tiles, overlapping by 25 %, with stage errors of 5 pixels.

```bash
cargo run --release -p stitching --example solve
```

The same scan, with one pair over tissue made 15 pixels wrong on purpose, then solved. It prints each tile's error by the stage and after the solve. Then it checks that each tile on tissue is within 0.5 pixel of its truth, once the mosaic's common shift is taken out; each tile over glass is where the stage put it; and the wrong pair was dropped. It takes `--seed N` and `--smoke` too.
