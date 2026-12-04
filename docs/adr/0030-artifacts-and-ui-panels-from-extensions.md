# ADR-0030: Artifacts and UI panels from extensions

- Status: Accepted
- Date: 2026-12-03
- Phase: P2.07a (P2.07a′ adds Rust extensions, P2.07a″ Python, P2.07b panels, P2.07b′ their buttons, P3.02d pyramids larger than memory, P3.02d′ those from Python)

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

## Amendment: P2.07a′, from Rust extensions

1. **One new function in the host's table,** `artifact`. It takes a request as JSON (begin, part, finish or drop), and a part's pixels. It answers with the artifact's id, or why not.
2. **The SDK has its own types for the six kinds.** An extension needs nothing else of Tetera's. The store's checks are the only checks.
3. **An artifact stays in memory until it is finished.** Only then does the host keep it, so a failed run leaves nothing half-written.
4. **A node doesn't know its dataset.** So its artifacts travel with the run's outputs, and the batch keeps them, with the first result by name, the frame's number and the provenance key.
5. **A node's are kept only if its run goes well.** In the live view, and in a workflow's snap, they are checked and dropped: there is no result to keep them with.
6. **A workflow's are kept as soon as each is finished,** with the dataset it is making, or the last one it finished. Without one, it is refused. They stay if the run fails later, as its datasets do.
7. **A workflow needs the `instrument` permission** for its artifacts too, and a cancel stops it at its next one.
8. **A batch that is reused** reuses its artifacts: they are kept with its result.
9. **Limits:** 64 artifacts in a node's run, or begun at once by a workflow; and 2 GiB of pixels in memory at once.

## Amendment: P2.07a″, from Python extensions

1. **A worker asks in messages,** with the same requests as Rust's `artifact` function. The same code checks them and keeps them.
2. **Pixels go through shared memory.** For each part, the worker asks for memory, fills it, and says that the part is there.
3. **The host makes that memory,** as large as the part that it checked when the artifact was begun. So a worker can't make the host read memory it chose itself.
4. **The host copies the part out at once.** What the worker does to the memory later changes nothing.
5. **Python has a function for each kind,** for nodes and workflows alike. They work in the run's own thread, because only that thread may use the channel.
6. **What isn't finished goes when the run ends,** also when the worker dies. So does the memory that it was given.
7. **A table, shapes or a text must fit in one message,** 16 MiB. Rust has no such limit, as nothing is sent.

## Amendment: P2.07b, panels

1. **A panel is a file in the package,** `panels/<id>.json`. So Rust and Python have the same panels, and nothing is run to read one.
2. **It holds four things:** a form, buttons, the artifacts to show, and where it goes in the app.
3. **The form is a JSON Schema,** but only a small part of it: an object whose fields are numbers, integers, strings and booleans, with their limits, choices and defaults. The app must be able to draw every field.
4. **A button runs a node or a workflow of its own extension,** never of another. The panel's form gives the parameters.
5. **What it shows is named by artifact kind,** so the app knows how to show it.
6. **It is checked at install, and again at each start,** because a newer Tetera may take less, or a file may have changed.
7. **A panel never holds code** (Q35). Its picture is a PNG, a JPEG or a WebP file, not an SVG, which can hold a script. It is served so that a browser takes it for nothing else.
8. **The description that an extension gives of itself doesn't name its panels.** The field stays in ABI 1, and isn't read.

**Not done:** panels declared in the SDKs' code. Those of a Rust extension could only be read by running it, so a wrong one would be found at the next start, not at install.

## Amendment: P2.07b′, a panel's buttons

1. **The app never runs a node itself.** It sends the extension, the panel, the button and the form's values. The server looks up what that button runs. So a request can't run anything that isn't a button.
2. **The values are checked against the form,** then by the node or the workflow. A wrong one is refused before there is a job.
3. **A node runs as a batch,** through a recipe of its own that the server writes. So it has everything a batch has: a job, progress, a cancel, provenance, and results that are kept and reused.
4. **The recipe isn't saved** among the user's. It is in the results' provenance.
5. **A raw frame is demosaiced** for a node that takes an image, because the camera's frames are raw. Nothing else is done to a frame for a node.
6. **A workflow runs as it does from `workflows/run`,** and takes no dataset.
7. **The answer is the job.** The app follows it, then shows the artifacts that the panel names.

**Not done:** a node of several inputs, and one that gives no image. Both are refused, with why.

## Amendment: P3.02a, an artifact names its dataset

1. **A workflow's artifact may name the dataset it is kept with** (extension API 1.1). Without a name, it is kept as before: with the dataset the run is making, or the last one it finished.
2. **A workflow doesn't need the `instrument` permission for its artifacts any more.** This replaces the first half of item 7 of P2.07a′'s amendment. A cancel still stops it at its next artifact.
3. **A compute workflow makes no dataset,** so each of its artifacts must name one. One that doesn't is refused.
4. **A node's artifact can't name a dataset.** It is kept as before, with the frames it was made from.

## Amendment: P3.02a′, in Python

1. **Each of Python's artifact functions takes `dataset=`,** the ID of the dataset it is kept with. The same rules as Rust's apply.

## Amendment: P3.02d, pyramids larger than memory

1. **A pyramid may be written by regions.** It is begun with the size of its largest level alone, `size`, without `levels`. Then it is given regions of that level, in any order. A region over another takes its place.
2. **Each region is written to disk as it comes,** into the artifact's OME-Zarr. So a run holds no more than a region: at most 64 MiB of pixels.
3. **At its finish, every pixel must have been written.** The store keeps track a chunk at a time: each chunk is either written whole, or the rectangles written of it are kept until it is.
4. **Then the store makes the smaller levels,** each half the one before, rounded up, until one fits a 256-pixel tile: the levels deep zoom needs. Each pixel is the mean of the two by two that it halves, or of fewer at an odd edge, rounded for whole numbers. Each level's scale is twice the one before.
5. **A workflow's only.** A node's artifacts are kept once its run ends (P2.07a′, item 4), so a node can't write one as it comes. It is refused, with why.
6. **It is kept with the dataset that a finished one would be** (P2.07a′, item 6; P3.02a). It is begun in the store at once, noted as being written. Dropped, cancelled or left at the run's end, it is removed. One left by a crash is cleared at the next start, as any is.
7. **Limits:** each side up to 2^20 pixels, as before, and any number of samples. The 2^30 limit is on a part held whole, and no level of this pyramid is.
8. **Chunks are 512 × 512 pixels, with all of an image's channels together,** for every image and pyramid, so that a 256-pixel tile reads one chunk. They were 1,024 a side, a channel each. A volume's planes are still chunked apart.
9. **Annotations' frame may be of any size,** up to 2^20 a side: shapes take no pixels.
10. **Rust's SDK begins one with a `NewPyramid`,** by `begin_by_regions`, and gives each with `region`. Its `Contents` is unchanged, so no extension's code breaks. Python's follows in P3.02d′.

### Consequences

- **Gains:** a 40,000 × 30,000 colour pyramid, 3.6 GB of pixels, was written in tiles of 2,048 with the server's memory growing by at most 85 MiB, in 25.8 s.
- **Costs:**
  - **The finish takes a while:** each level is read back to make the next. It took 8.0 of the 25.8 s.
  - **A region that doesn't line up with the chunks** has the chunks it covers in part read and written again.
- **To watch:** only the disk limits a pyramid now. One that fills it fails, and is removed.

### Alternatives considered

- **Making the smaller levels as the regions come.** It would save reading the largest level back. But a region's halves line up with the smaller levels' chunks only if every region does, at every level, and its edges need its neighbours. Made at the finish, the levels are simple and exact.
- **The extension making every level itself,** by regions. More work for every extension, and each would have to get the halving right.
- **A bit for each pixel, to know what was written:** 150 MB for 40,000 × 30,000. Chunk by chunk, with rectangles, it is a few MB.
- **A new field in the SDK's `Contents::Pyramid`.** Simpler, but Rust extensions that build one by its fields would no longer compile.

## Amendment: P3.02d′, pyramids larger than memory, from Python

1. **Python's SDK begins one with `artifacts.pyramid_by_regions`,** with its size, channels and samples' type. It gives a writer: its regions in any order, by `region`, then its `finish`. Used with `with`, it is finished at the end, or dropped if the code in it fails.
2. **Each region's pixels go through shared memory made for that region,** as a part's do (P2.07a″). The worker asks for memory with the region's place and size. The host checks the region first, with the store's own checks: inside the picture, at most 64 MiB, and within the run's bytes. Only then does it make the memory, as large as the region.
3. **The region given must be the one the memory was made for,** at the same place and of the same size. Any other is refused. The memory is mapped for that region alone, and let go once it is copied, so the worker holds one region at a time.
4. **In a test,** without a host, the writer keeps the whole picture, the later regions over the earlier, as the pyramid's one part.

### Consequences

- **Gains:** the same 40,000 × 30,000 pyramid, written from Python, with the server's and the worker's memory each growing by far less than 512 MiB (the [notes](../m3/notes/P3.02d2-large-pictures-from-python.md#performance) give the numbers).
- **Costs:** a region is copied twice on its way: by the worker into the memory, and by the host out of it.
