# ext-stitch

Tetera's stitching (P3.02c). A scan takes tiles on a grid, and the stage says where each one was taken. But the stage is off by a few µm each time, so a mosaic laid out by the stage shows seams. Where two tiles overlap, they show the same piece of the slide. This crate matches the two overlaps to find how far apart the tiles truly are: each pair's **shift**, and how sure it is.

For now it is a library. P3.02c′ adds the solve, which places every tile from all the shifts. P3.02e makes it a workflow.

## What it gives

| Item | What it does |
|---|---|
| `pairs(&frames)` | The neighbours: tiles whose frames overlap along a side, by at least half the tile. Tiles that touch only at a corner aren't neighbours |
| `shift(&first, &second, &options)` | One pair's shift, to a fraction of a pixel, and how sure it is. `None` if the overlap is under 16 pixels on a side |
| `shifts(&tiles, &options)` | Every pair's shift |
| `synthetic` | Synthetic scans to try it on: a slide of glass and tissue, tiles taken with stage errors and noise, and where each truly lies |

**Everything is in pixels, on the mosaic's axes.** A tile's `expected` place is where the stage says its top-left pixel lies. Turn the stage's µm into pixels with the camera's geometry (P3.02b), which also takes out the camera's angle.

**A shift** is the second tile's place minus the first's. Its **confidence** runs from 0 to 1: how much of the two overlaps' detail agrees on the shift. Glass scores under 0.2. A shift under `options.confidence` (0.25) is marked as not kept.

**Options:**

| Field | Default | What it is |
|---|---|---|
| `radius` | 64 | How far off the stage can be, in pixels, along each axis. The shift is looked for only this far from the stage's |
| `confidence` | 0.25 | The least confidence a shift is kept with |
| `longest` | 1,024 | An overlap longer than this on a side is binned for the first search |

## How it works

1. **The first search:** the overlap the stage expects is cut from each tile, binned if it is large, and matched by phase correlation (Kuglin and Hines, 1975), within the radius.
2. **At full size:** the overlap is cut again where that says, and matched again.
3. **What is left:** the second overlap is moved back by the shift found, and matched once more. This is done twice.

The phase spectrum is weighted by a Gaussian, so the peak is a Gaussian too (Takita et al., 2003). Its middle, through the peak and its two neighbours, gives the fraction of a pixel (Willert and Gharib, 1991). The peak's height is the confidence. [ADR-0031](../../../docs/adr/0031-stitching.md) says why.

## How to try it

```bash
cargo test -p ext-stitch
```

Whole and fractional shifts with noise; a shift past the radius, not found; the pairs; glass dropped; a scan of 4 × 4 tiles.

```bash
cargo run --release -p ext-stitch --example shifts
```

5 × 5 synthetic tiles of 1,600 × 1,200 pixels, overlapping by 10 %, with stage errors of σ = 10 pixels. It prints each pair's shift beside its truth, and its confidence. Then it checks that each pair over tissue is within 0.25 pixel, and each over glass is dropped. `-- --seed N` makes another scan. `-- --smoke` takes smaller tiles, overlapping by 25 %, with stage errors of 5 pixels.
