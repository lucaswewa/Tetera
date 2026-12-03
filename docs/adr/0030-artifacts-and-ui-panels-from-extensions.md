# ADR-0030: Artifacts and UI panels from extensions

- Status: Accepted
- Date: 2026-12-03
- Phase: P2.07a (P2.07a′ adds Rust extensions, P2.07a″ Python, P2.07b panels)

## Context

- **A recipe gives images and numbers.** Extensions also find things: a table of cells, their outlines, a map, a text. There was no place for those.
- **The app must be able to show them** (M4), whoever made them. So their form must be known.
- **An extension's output can be wrong.** It must be checked before it is kept.
- **Later phases make artifacts too:** deep zoom (P3.03), volumes (P3.07) and object recognition (P3.08).

## Decision

1. **There are six kinds:**

   | Kind | What it holds | Kept as |
   |---|---|---|
   | Image | One image, grey or colour | OME-Zarr |
   | Pyramid | An image in levels, each smaller than the one before | OME-Zarr, a scale for each level |
   | Volume | Planes, one above the other | OME-Zarr |
   | Table | Columns with names, types and units, and rows | CSV |
   | Annotations | Points, lines, polygons and boxes on a frame, with labels | JSON |
   | Report | A section of text, and the artifacts it shows | Markdown |

2. **An artifact belongs to a dataset, or to a result.** It is kept in that folder, in `artifacts/<id>/`, and is deleted with it.
3. **It says what made it:** the extension and its version, the node or workflow, and the parameters. If a recipe made it, it also has the recipe's provenance key.
4. **What it holds is given as JSON.** Pixels are given apart from it, in parts: an image, a level or a plane at a time.
5. **It is checked twice:** its description before anything is written, and that every part is there when it is finished. There are limits on its size.
6. **It is listed only when it is finished.** One that is dropped, or left by a crash, is removed.
7. **It may be written while its dataset is.** A batch can so keep a node's artifacts as it goes.
8. **The `datasets` Thing lists them** (`artifacts`), and their files are downloaded by the files route, as exports are.
9. **Files inside an OME-Zarr folder can be downloaded too,** for any OME-Zarr folder that a dataset lists. A path that leads out of the folder is refused.

## Consequences

- **Gains:** the app knows how to show whatever an extension made. Any program that reads CSV, JSON, Markdown or OME-Zarr can open an artifact.
- **Costs:** a new kind needs a change in Tetera. A table's rows and the shapes are held in memory while they are checked.
- **To watch:** large tables and many shapes. The limits are a million rows and a million points.

## Alternatives considered

- **Any file an extension likes.** The app couldn't show it, and nothing could check it.
- **Artifacts as datasets.** A dataset is frames with one shape and format. A table or a text isn't.
- **Parquet for tables.** It is smaller and typed, but it needs a large new dependency. CSV opens anywhere, and its types are in the description.
- **DZI files for pyramids.** OME-Zarr holds the same levels, and Tetera writes it already. P3.03's route can serve DZI tiles from it.
