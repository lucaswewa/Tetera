# tetera-store

Tetera's dataset store, L2 (plan §6.2 and §6.9, [ADR-0021](../../docs/adr/0021-datasets-on-disk.md)): projects of datasets under the data root, and their index.

- **`Store::open(root)`** keeps projects in `root/projects/` and its index in `root/tetera.db`, beside the jobs' history. A dataset left half written by a crash is removed when the store opens.
- **Projects** have names that make folders: 1 to 64 letters, digits, spaces, dots, dashes or underscores.
- **`create_dataset`** gives a `DatasetWriter`. It writes frames one by one, `append_as` with metadata of the caller's (a scan's position, as the stage recorded it), and `finish` lists the dataset: with fewer frames than planned, if it stopped early. Dropped before `finish`, the writer leaves nothing: no folder, no row.
- **A dataset's folder,** `projects/<project>/<id>/`:
  - `image.ome.zarr/`: OME-Zarr v3, the frames as one array `0` with axes t, c, y and x, one chunk a frame, compressed with zstd, and OME-NGFF 0.5's metadata on the group. Raw Bayer is one channel, its pattern in `metadata.json`. **A z-stack** (P1.17b), a spec with `z_step_um`, has axes c, z, y and x instead, its planes rising along z and their step z's scale;
  - `metadata.json`: what it holds, the instrument as it was, and each frame's metadata, its number, times, settings and stage position;
  - `thumbnail.jpg`: each 2 × 2 Bayer cell as a pixel, at most 256 across.
- **Reading back:** `read` gives a `DatasetReader`, frame by frame or plane by plane, and a z-stack whole as one 3D array, `read_stack`; `projects`, `project`, `datasets`, `dataset`, `files`, `thumbnail`, `delete`. A dataset being written is busy.
- **Calibration sets** (P1.18c, [ADR-0023](../../docs/adr/0023-the-calibration-model.md)): `Calibrations` keeps each objective's in versions, in `tetera.db`'s `calibration_sets`, the masters as raw 16-bit files under the data root's `calibration/<objective>/<version>/`. A routine's `Measurement`, darks, a flat, the geometry or the colour, makes the objective's next version, its other parts the newest's, each part saying when and how it was measured; a new dark replaces the one for its configuration. A version never changes once written. The current version is the newest, unless another is `choose`n; a new measurement makes the new one current. `masters` reads a set's darks into a `DarkLibrary`, and its flat.
- **The frame log,** for the scratch disk (P1.15c): `FrameLogWriter` appends raw frames, their rows packed, to segment files preallocated `segment_frames` at a time, and a line for each in `index.jsonl`; `FrameLog` reads them back in order. A crash's torn last line is passed over.
- **`ingest`** writes a frame log into a new dataset, calling a step before each frame: an error from it stops the ingest, and the half-written dataset goes with it. A job runs it, its progress and cancel check as the step.

## How to try it

```bash
cargo run --release -p tetera-store --example datasets
```

It writes 20 full-size raw frames into a new project, reads them back, prints the dataset's tree, and drops a second dataset half way to show it leaves nothing behind. `-- --smoke` writes small frames.
