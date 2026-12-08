# ext-histo

Tetera's histo scan: a slide's tissue, found quickly (P3.09a), and where its surface lies (P3.09a′); then the tissue alone scanned, each tile in focus, and stitched into a picture of each region to zoom into (P3.09b′).

It is an extension, `org.tetera.histo`, with two workflows, `histo.overview` and `histo.scan`. Each needs the `instrument` permission, and so runs as the microscope's job. It links the library [`stitching`](../stitching/README.md), whose stitch is `stitch.mosaic`'s ([ADR-0034](../../../docs/adr/0034-code-that-extensions-share.md)).

## The workflow `histo.overview`

A slide's rectangle in one pass at one z, the camera binned, each tile through `raw-to-colour`. The tiles go into a dataset; the tissue is found in the overview they make, then its focus map, and both are kept with it as artifacts. One objective for the whole run: the one in place.

| Parameter | Default | What it is |
|---|---|---|
| `project`, `name` | | The dataset's project and name |
| `x0`, `y0`, `x1`, `y1` | | Two opposite corners of the slide's rectangle, µm |
| `binning` | 2 | The camera's binning, 1 to 8: a mode the camera has |
| `overlap` | 0.05 | The least share of a tile's field that overlaps its neighbour's, 0 to 0.5 |
| `z` | where the stage is | The overview's one z, µm |
| `exposure_ms` | the camera's | The frames' exposure |
| `pixel_um` | 10 | The overview's pixel, 1 to 100 µm, and at least a binned frame's |
| `least` | 0.05 | The least optical density tissue has, 0 to 3: the level is never below it |
| `close_um` | 50 | The radius of the disc the tissue is closed by, 0 to 500 µm |
| `holes_um2` | 100,000 | Holes in the tissue up to this are filled, µm² |
| `smallest_um2` | 10,000 | Parts of the tissue smaller are removed, µm² |
| `margin_um` | 100 | How far each region's box reaches beyond its tissue, 0 to 5,000 µm |
| `settle_ms` | 50 | How long the stage has been still when a frame's exposure starts |
| `focus_points` | 16 | How many points the focus map focuses at, at most, 0 to 100: 0 for no map |
| `focus_inset_um` | 100 | How far into the tissue each focus point lies from its glass, at least, 0 to 5,000 µm |
| `focus_range` | the stock 8 | How far each point's search reaches either side of the surface so far, in depths of field, more than 0 to 20 |

1. **The tiles:** as few as cover the rectangle with at least the overlap, spread evenly so that the outer tiles' edges meet the rectangle's; row by row, every other row backwards. More than 2,500 are refused, as is a corner off the stage's travel, before the first move.
2. **Each tile is placed by the stage:** where the stage was, plus the camera's geometry (`camera_to_stage`) times each pixel's offset from the frame's middle. Its light, sRGB's curve undone, is averaged into the overview's pixels. Nothing is registered: the stage's error is under a pixel of 10 µm.
3. **The glass** is each channel's 99th percentile, and each pixel's **optical density** the mean of its channels' −log₁₀ of their light over the glass's. The rectangle needs some glass.
4. **The level** is Otsu's, never below `least`. The pixels denser are tissue.
5. **The tissue is closed** by a disc of `close_um`: gaps and bays narrower than it are filled, and nothing of it is lost. Beyond the rectangle counts as glass. Then **holes** up to `holes_um2` are filled, and **parts** smaller than `smallest_um2` removed.
6. **The regions:** each part's box, grown by `margin_um` and kept within the rectangle; boxes that meet are merged.

Then **the focus map** (P3.09a′), which needs an objective fitted for its depth of field:

7. **The points:** the tissue's pixels at least `focus_inset_um` from its glass, the rectangle's edge counted as glass, or all of them if none is that deep; the deepest first, then each the farthest from those taken (Gonzalez, 1985).
8. **Focused,** each in turn: the stage moved there at the surface's z so far, then the stock autofocus, over `focus_range` if given. A point where it finds no focus is skipped.
9. **The surface,** by least squares: flat for fewer than 3 points, a plane for 3 to 9, a quadratic for 10 or more, a simpler one where the points can't fix it, such as points along a line.
10. **The worst point dropped,** while more than 3 are used and it misses by more than half the depth of field, its miss from the surface fitted to the others: a point focused wrongly pulls the surface through it toward itself.

Fat, and the lumens of vessels and glands, take little or no stain: at 10 µm a pixel, they are as light as glass. They are tissue all the same. The closing and the holes find them by the tissue about them; one at the tissue's edge, open to the glass more widely than the disc, is called glass.

**Its result:** the dataset's ID and frames; the tiles across and down; the level and the glass; the tissue's share of the overview; the regions, each its box in µm and its tissue's area; where the overview lies, its first pixel's corner, its pixel and its size; and `focus`, the surface (none without a map):

```json
{ "kind": "quadratic", "centre_um": [x, y], "coefficients": [a, b, c, d, e, f],
  "points": 16, "focused": 15, "used": 14, "skipped": 1, "dropped": 1,
  "rms_um": 0.4, "depth_of_field_um": 7.87 }
```

A point (x, y) µm lies at z = a + b·u + c·v + d·u² + e·u·v + f·v², where u and v are its x and y less the centre's, in mm.

**Its artifacts,** kept with the dataset:

- `overview`, the rectangle in 8-bit sRGB, its glass white, its first row at the least y;
- `tissue`, the same size, 255 where there is tissue and 0 on glass;
- `regions`, each region's box on the overview, numbered, with its tissue's area;
- `focus_points`, a table of each point: its x and y, its focus or none, the surface's z there, its miss, whether the surface used it, and why not;
- `focus_map`, the surface's z, µm, at each of the overview's pixels' middles, in 32-bit floating point;
- `summary`, a report of the rest.

**Its plan,** in the dataset: `{ "rectangle": { "x", "y" }, "tiles", "binning", "z" }`.

## The workflow `histo.scan`

A slide from its rectangle to a stitched picture of each region of its tissue (P3.09b′): `histo.overview`'s run first, then the tiles over the tissue alone, each at the focus map's z, and each region stitched.

| Parameter | Default | What it is |
|---|---|---|
| `overview` | | `histo.overview`'s parameters, all of them: the dataset's project and name, the rectangle, and the rest |
| `overlap` | 0.1 | The least share of a tile's field that overlaps its neighbour's, 0.05 to 0.5: the stitch matches the overlaps |
| `exposure_ms` | the camera's | The tiles' exposure |
| `radius_px` | the stitch's 64 | How far the stitch looks for each pair's shift from where the stage put it, pixels |

1. **The overview, the tissue and the focus map,** as `histo.overview` finds them, and kept with its dataset as it keeps them, each as soon as it is found.
2. **The slide:** the overview's picture again, as a pyramid, `slide`, kept with the same dataset, for deep zoom: the regions' mosaics lie over it.
3. **The camera unbinned,** at `exposure_ms` if given.
4. **Each region's tiles:** as few as cover its box at the overlap, as the overview's cover the rectangle, in the same snake; then only those whose field holds tissue, a pixel of the mask whose middle lies within the field, edges and all.
5. **Each tile's z** is the focus map's at its middle, kept within the stage's travel; the overview's z without a map.
6. **Each region, in turn,** its tiles taken into a dataset of its own, `<name>, region <n>`, each named by its row and column in the region's grid (`r01c03`), raw: the stitch reads them through `raw-to-colour`. The dataset is finished, then stitched as `stitch.mosaic` stitches, into a large pyramid named as the dataset, with its tables `tiles` and `pairs`.

**Its progress, by stages:** the overview takes the first quarter, its messages beginning `the overview:`; each region then takes a share of the rest by its tiles, its messages `region 1 of 3: …`, its tiles 60 % of its share and its stitch the rest.

**A cancel at any time keeps what is done:** the overview's artifacts and the slide, as each is kept; each region's dataset, finished before its stitch; each region's mosaic and tables, once whole. The host finishes the dataset being taken with the tiles it has, and drops a mosaic half written.

**Its result:** `overview`, `histo.overview`'s result; `slide`, its ID; `grid`, the tiles of the whole rectangle at the overlap; `tiles`, how many were taken; `overlap`; and `regions`, each with its number; its box, `x` and `y`; its `tiles` and `dataset`; its `mosaic` and `tables`; the mosaic's `size` and `pixel_size_um`; `corner_um`, where the mosaic's first pixel's corner lies on the stage, by all its tiles on average; `camera_to_stage`, the geometry from its pixels to µm on the stage; each tile's place in it, `places`, and z, `z_um`; and its pairs `used`, `unsure` and `missed`. A mosaic's pixel (u, v) lies on the stage at `corner_um` plus `camera_to_stage` times (u, v). A region whose box holds no tile's worth of tissue has only its number and `tiles`, 0.

## Binning

`camera(binning=…)` (P3.09a) is an extension's: a whole factor, the camera's mode whose frame is the whole sensor's divided by it each way. `state` then says the binned frame's pixel and size, and a dataset's pixel is its frames'. The camera is put back at the run's end. See [ADR-0029](../../../docs/adr/0029-workflow-extensions.md#amendment-p309a-binning).

## Try it

```bash
cargo run --release -p tetera-api --features cuda --example histo-overview
cargo run --release -p tetera-api --features cuda --example histo-scan -- --page
```

The [`tetera-api` README](../../../crates/tetera-api/README.md#histo-overview) says what each does: 10 × 8 mm of the simulator's section at 10×, tilted and bowed, binned 2 × 2, and the tissue and the focus map found against the simulator's truth; then [the scan](../../../crates/tetera-api/README.md#histo-scan) of its tissue, each tile's focus and place against the truth, and the page, held open with `--page`.

`cargo test -p ext-histo` runs the crate's own tests: the grid, a tile's pixels placed and averaged, the glass and the density, Otsu's level and its floor, the distances against a search, the closing against its definition, the holes and specks at their sizes' edges, the regions, and the parameters refused; and the focus map's: the surface's kind by its points, its fit exact on planes and quadratics and its misses orthogonal to its terms, singular fits, the worst points dropped and no more, and the points against a search. The run is tested in `tetera-ext` (`tests/histo.rs`): the library loaded, the workflow run on a pretend instrument with a disc of tissue, the camera binned as asked, and the tissue found where it lies; the focus map through points over the disc, the pretend's surface found, a point without a focus skipped and one focused 30 µm high dropped; a slide of glass alone, its map flat; and what it can't do refused before the first move. Putting the camera back is the host's, tested in `tetera-workflows`. `histo.scan`'s own: the tiles kept over masks drawn by hand, a blob, two parts and a strip, against a search the long way, and none on glass; a field's edges, and the overview's; a mosaic's corner, square and turned; each region's share of the progress; the slide's bands; a tile's name; and its parameters. Through the host, on the pretend, its datasets and artifacts in a real store: the scan of the disc, only the tiles over it, each at the surface's z, its region's dataset, its stitch where the stage put the tiles, and its progress by stages; its parameters refused before the first move; glass alone; and a cancel in each stage, keeping what was done before it.
