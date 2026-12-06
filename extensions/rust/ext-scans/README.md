# ext-scans

Tetera's raster and position scans (P3.04b): two more ways to take a dataset of frames, besides the stock snake (P1.17a).

It is an extension, `org.tetera.scans`, with two workflows, `scans.raster` and `scans.positions`. Both need the `instrument` permission, and so run as the microscope's jobs.

Both check every place against the stage's travel before the first move, name each frame, and keep their plan in the dataset's metadata (P3.04a, [ADR-0029](../../../docs/adr/0029-workflow-extensions.md)). A frame is written while the stage moves on.

## The workflow `scans.raster`

A rectangle in rows. Every row is taken along +x, and the stage goes back to each row's start, coming to it from below in x and y. So the stage's last move to each tile is the same way, and its backlash is the same for every tile. The stock snake takes every other row backwards, so half its tiles are off by the backlash from the rest.

| Parameter | Default | What it is |
|---|---|---|
| `project`, `name` | | The dataset's project and name |
| `x0`, `y0`, `x1`, `y1` | | Two opposite corners, µm |
| `overlap` | | What neighbouring tiles share, a fraction of the field: 0 to 0.5 |
| `z` | where the stage is | The z the tiles are taken at, µm, until a focus is found |
| `autofocus` | `{ "at": "first" }` | `{ "at": "never" }`, `{ "at": "first" }`, or `{ "at": "every", "tiles": N }` |
| `approach_um` | 20 | How far below each row's start the stage comes from, µm |
| `settle_ms` | 50 | How long the stage has been still when a frame's exposure starts |

1. **The grid** covers the rectangle and is centred on it, as the stock snake's is: tiles of the field the camera sees, a step of the field less the overlap apart. A raster takes 10,000 tiles at most.
2. **Each tile is checked** against the stage's travel, and so is the place each row's start is come to from. One that is outside is refused, with the tile's name, before the first move.
3. **The rows go up y,** each along +x from its start. The first tile of a row is come to from `approach_um` below it, in x and in y.
4. **An autofocus** at a tile, when it is due, sets the z for the tiles after it. One that finds no focus is said in the result, and the tile is taken at the z it had.
5. **Each tile is named** `r` and its row, `c` and its column, from 1, each padded to the widest: `r1c1` … `r5c5`, or `r01c01` … `r12c12`.

**Its result:** the dataset's ID and frames, the grid across and down, the steps, the autofocuses that found a focus, and those that didn't, with where and why.

**Its plan,** in the dataset: `{ "kind": "raster", "corners", "overlap", "field_um", "grid", "first", "step_um", "z", "autofocus", "approach_um" }`.

## The workflow `scans.positions`

A list of named places, each come to from below, focused if asked, and its frame named for it.

| Parameter | Default | What it is |
|---|---|---|
| `project`, `name` | | The dataset's project and name |
| `places` | | The places, in the order taken: each `{ "name", "x", "y", "z" }`, µm, `z` optional |
| `autofocus` | false | Whether to autofocus at each place |
| `approach_um` | 20 | How far below each place the stage comes from, µm |
| `settle_ms` | 50 | As the raster's |

1. **The list is checked before the run:** from 1 to 1,000 places, each name up to 64 characters, not blank, and no other place's, and each coordinate a number.
2. **Each place is checked** against the stage's travel, with the place it is come to from, before the first move. A place without its z is checked at the z the stage started at.
3. **A place's z** is its own, or else the last focus found, or else where the stage started.
4. **Each frame is named** for its place.

**Its result:** as the raster's, without the grid.

**Its plan:** `{ "kind": "positions", "places", "autofocus", "approach_um", "start_z" }`, the places as they were given.

## Try it

```bash
cargo run --release -p tetera-api --features cuda --example scans
```

The [`tetera-api` README](../../../crates/tetera-api/README.md#raster-and-position-scans) says what it does: a 5 × 5 raster beside the stock snake, both stitched, and ten places read from a CSV file, each autofocused. `-- --places <file>` reads the places from a file of your own, `name,x,y,z` with a header.

`cargo test -p ext-scans` runs the crate's own tests: the grid, its order and its names, the autofocus's schedule, and the parameters refused. The runs are tested in `tetera-ext` (`tests/scans.rs`): the library loaded, each workflow run on a pretend instrument, and its moves, its focuses, its frames' names and its plan checked.
