# ext-zstack

Tetera's tiled z-stack (P3.05b): a z-stack at every tile of a grid, each centred on that tile's own focus.

It is an extension, `org.tetera.zstack`, with one workflow, `zstack.tiled`. It needs the `instrument` permission, and so runs as the microscope's job. It asks for extension API `^1.1`: it uses autofocus's options and the depth of field in the instrument's state, both new in P3.05b ([ADR-0029](../../../docs/adr/0029-workflow-extensions.md)).

A section is never quite level, and a stack only a few depths of field deep is lost if it is centred on the wrong z. So each tile's stack is centred on that tile's focus, tracked from tile to tile, and an autofocus checks the tracking from time to time.

## The workflow `zstack.tiled`

| Parameter | Default | What it is |
|---|---|---|
| `project`, `name` | | The dataset's project and name |
| `x`, `y` | | The first tile's middle, µm: the grid's least x and y |
| `tiles` | | `[across, rows]`: 1 or more each |
| `overlap` | 0.1 | What neighbouring tiles share, a fraction of the field: 0 to 0.5 |
| `z` | where the stage is | The z the first tile's autofocus searches about, µm |
| `planes` | 11 | How many planes each stack has: odd, from 1 to 101, so that the middle one is the focus |
| `step_um` | half the depth of field | From one plane to the next, µm: more than 0, at most 100 |
| `check_every` | 4 | A check every so many tiles, 1 or more |
| `check_range` | 2 | How far a check searches either side of its prediction, in depths of field: more than 0, at most 20 |
| `approach_um` | 20 | How far below each row's start the stage comes from, in x and in y, µm |
| `settle_ms` | 50 | How long the stage has been still when a frame's exposure starts |

It takes 10,000 frames at most: its tiles times its planes. It needs an objective fitted, to know the depth of field.

1. **The grid** is of the field the camera sees, a step of the field less the overlap apart. The rows go up y, each along +x from its start, come to from `approach_um` below it in x and y, as `scans.raster`'s are. Every tile, and the place each row's start is come to from, is checked against the stage's travel before the first move.
2. **The focus is predicted** from the foci found so far: none before the first; the nearest tile's while there are one or two; then the plane through them all, fitted by least squares. A section's surface is nearly flat over a few millimetres, so a plane follows its tilt, and the foci's own errors average out. Foci in a line, as a first row's are, give the line through them along it, level across it.
3. **The checks.** Until three foci are found, every tile has the stock autofocus, ±8 depths of field, about the nearest tile's focus, or about `z` at first: a plane needs three, and the nearest tile's focus doesn't follow a tilt. After that, a check is a short autofocus about the prediction, `check_range` depths of field either side. One runs every `check_every` tiles, and at the tile after a check that missed its prediction by more than a quarter of the depth of field.
4. **A short check that finds nothing** is followed by the stock search about the same prediction. At high power the focus curve is broad, and a short search over a tile of little structure can find it too flat to call. A tile where neither finds a focus takes its stack about its prediction, or about `z` before any focus is found. Its name and why are in the result, and a warning in the job's log.
5. **Each stack** has its planes `step_um` apart, from below the focus to above it. The stage comes to the lowest from 10 µm below, and to each next from the one below, so that z's backlash is taken up the same way for every plane.
6. **Each frame is named** for its tile and plane, from 1: `r1c2 z03`, the tile as `scans.raster`'s, the plane padded to the widest.

**Its result:** the dataset's ID and frames, the tiles, the planes and their step, how many autofocus runs it took, the tiles with no focus, and each tile's focus: `{ "tile", "at", "focus", "predicted", "checked", "searches" }`, `predicted` null before any focus was found, `searches` the autofocus runs at the tile, 0 to 2.

**Its dataset's layout:** tile by tile, in the order taken, each tile's planes from the lowest: frame `f` is tile `f / planes`'s plane `f % planes`, from 0.

**Its plan,** in the dataset: `{ "kind": "tiled_stack", "tiles", "first", "step_um", "field_um", "overlap", "planes", "z_step_um", "order", "check_every", "check_range", "approach_um" }`.

## Try it

```bash
cargo run --release -p tetera-api --features cuda --example tiled-stack
```

The [`tetera-api` README](../../../crates/tetera-api/README.md#tiled-z-stack) says what it does: a 4 × 4 grid of 11-plane stacks at 20× on a tilted section, each tile's true focus checked against its stack, and the autofocus runs counted.

`cargo test -p ext-zstack` runs the crate's own tests: the grid and its names, the planes, the prediction with none, one, two and many foci, foci on a line, the checks' schedule, and the parameters refused. The runs are tested in `tetera-ext` (`tests/zstack.rs`): the library loaded, the workflow run on a pretend instrument with a tilted section, and its focuses, its stacks, its frames' names and its plan checked.
