# tetera_ext

Tetera's Python SDK ([ADR-0028](../../docs/adr/0028-the-python-extension-runtime.md)). A node is a function:

```python
from typing import Annotated
import numpy as np
from tetera_ext import Between, Image, node

@node("example.threshold", "Keeps the samples above a level, and counts them.")
def threshold(
    image: Image(channels=1, sample="u8"),
    *,
    level: Annotated[int, Between(0, 255), "Samples above it are kept."] = 128,
) -> {"image": Image(like="image"), "kept": float}:
    kept = image > level
    return np.where(kept, image, 0).astype("uint8"), kept.sum()
```

- **Its inputs** come first: an `Image`, a `Raw` frame, a `float` (a number) or a `dict` (named numbers). An image's channels and samples, left out, are any. An input can't be written, and is only good during its call: copy what you keep.
- **Its parameters** come after `*`: a `bool`, `int`, `float` or `str`, a choice (`Literal["a", "b"]`), or any of these or nothing (`int | None`). `Between` limits a number, and a text says what it is for. Each is checked before the function is called.
- **Its outputs** are the return hint: one, or a `dict` of them by name for a function that returns a tuple. `Image(like="image")` is an image like that input.
- **`@node(…, timeout_s=30)`** gives a node a time limit of its own. Past it, the worker is stopped and the call fails. Without one, the server's limit holds.
- **The function isn't changed,** so it can be called and tested as any other.

The package's lock file must have NumPy. Tetera brings `tetera_ext` itself.

## Workflows

A workflow drives the microscope ([ADR-0029](../../docs/adr/0029-workflow-extensions.md)). It is a function too:

```python
from typing import Annotated
from tetera_ext import Between, Instrument, workflow

@workflow("example.stack", "Takes frames at some heights, into a dataset.")
def stack(
    instrument: Instrument,
    *,
    project: str,
    frames: Annotated[int, Between(1, 100)] = 5,
    step_um: float = 2.0,
):
    start = instrument.state().position
    instrument.dataset(project, "stack", frames=frames)
    for n in range(frames):
        instrument.progress(n / frames, f"frame {n + 1} of {frames}")
        instrument.move_to(start.x, start.y, start.z + n * step_um)
        with instrument.snap() as frame:
            instrument.add(frame)
    instrument.move_to(*start)
    return {"dataset": instrument.finish().id}
```

| Call | What it does |
|---|---|
| `state()` | Says where the stage is, the objective, the lights, the camera, the size of the view, the `geometry`: how a frame's pixels lie on the stage, and the stage's `travel` (P3.04a) |
| `move_to(x, y, z)` | Moves the stage, and waits until it is still |
| `light(channel, on=…, intensity=…)`, `camera(exposure_ms=…, gain=…, binning=…)` | Sets a light, or the camera: `binning`, a whole factor the camera has a mode for, 1 the whole sensor (P3.09a) |
| `snap(recipe)` | Takes a frame: raw, or through a recipe. It has an `image`, a `position` and `numbers`. A recipe may take the calibration's `dark` and `flat` |
| `autofocus(around=…, range=…, step=…, measure=…)` | Finds the focus: about a z, over a range and by a step in depths of field, with a focus measure, each only if it is given (P3.05b). It gives the `z`, or `None` and `why`, and the `sharpness` |
| `dataset(project, name, frames=…, plan=…)`, `add(frame, name)`, `finish()` | Makes a dataset, with a plan if it is given; adds a frame to it, named if it is given; finishes it |
| `progress(done, message)` | Says how far the run has got |
| `dataset_info(id)` | Says what a saved dataset holds: its frames, their size, Bayer layout and bits, the pixel size, the objective, the geometry, and where and when each frame was taken |
| `read_frame(id, index, recipe)` | Reads one of a saved dataset's frames: raw, as it was stored, or through a recipe. It is a `Frame`, like a snapped one |

- **The manifest** must name the permission to use the microscope: `permissions = ["instrument"]`.
- **Reading saved datasets needs no permission** (P3.02a′). The manifest must ask for `extension-api = "^1.1"`. A workflow whose manifest doesn't ask for the permission runs as a compute job, at the same time as the microscope's jobs. It can only read.
- **Calibrated frames** (P3.02b): `snap("raw-to-colour")` gives an 8-bit sRGB picture, with the dark, the flat, white balance and the colour matrix applied. The host fills a recipe's `dark` and `flat` from the calibration: the set in use for a snap, and the dataset's own for a frame read. The dark is the one taken at the frame's exposure and gain.
- **The geometry** (P3.02b): `geometry.to_stage(dx, dy)` says where a pixel `dx` columns and `dy` rows from the frame's middle lies, in µm from where the stage was. It comes from the calibration, or is nominal when there is none (`geometry.calibration` is `None`).
- **What a dataset records** (P3.04a): a frame added is written behind the run, so `add` returns at once, and a write that fails is said at the next `add`, or at `finish`. With `extension-api = "^1.1"`, `add(frame, "A1")` names a frame (up to 64 characters, not blank), and `dataset(…, plan={…})` keeps the workflow's plan, anything JSON can hold, in the dataset's metadata. `dataset_info` gives each frame's `name`. `state().travel.check(position)` says why a place is beyond the stage's travel, or `None`.
- **Autofocus with options** (P3.05b): with `extension-api = "^1.1"`, `autofocus(around=1002.0, range=2.0, step=0.5, measure="brenner")` searches ±2 depths of field about 1,002 µm, by half of one, with Brenner's measure; `state().depth_of_field_um` is the depth of field, or `None` without an objective. The range is more than 0 and at most 20; the step from 0.1 to the range. The measures are `"brenner"`, `"laplacian_variance"`, `"normalised_variance"` and `"tenengrad"`. `sharpness` is the search's highest measure. `dataset_info(id).plan` is the plan the dataset was made with, or `None`.
- **A frame read from a dataset that didn't record where it was taken** has NaN for x, y and z in its `position`. It has no `numbers`, and it can't be added to a dataset.
- **A call that fails** raises `InstrumentError`, saying why.
- **Once the run is cancelled,** every call raises `Cancelled`, which ends the workflow. `except Exception` doesn't catch it.
- **At most 8 frames are held at once.** A frame is freed at the end of its `with`, by `release()`, or when nothing refers to it. An array kept of it stays as it was.
- **What it returns** is the run's result: anything JSON can hold.
- **What it prints** goes to `workflow.log`, in the extension's `.tetera` folder.

## Artifacts

An artifact is something a node or a workflow found or made ([ADR-0030](../../docs/adr/0030-artifacts-and-ui-panels-from-extensions.md)). Tetera keeps it with the result:

```python
from tetera_ext import artifacts

columns = [artifacts.Column("area", unit="px"), artifacts.Column("note", "text")]
cells = artifacts.table("cells", columns, [[31.5, "round"], [28.0, None]])
artifacts.annotations("outlines", [artifacts.box(4, 4, 9, 8, "1")], size=(64, 48))
artifacts.image("mask", mask)
artifacts.report("summary", "# Cells\n\nTwo were found.", shows=[cells])
```

| Function | What it keeps |
|---|---|
| `image(name, pixels)` | An image, grey or of 3 channels |
| `pyramid(name, levels)` | An image in levels, the largest first |
| `volume(name, planes)` | Planes from the lowest, grey or of 3 channels, each given in turn |
| `table(name, columns, rows)` | A table. `None` and NaN are no value |
| `annotations(name, shapes, size=…)` | Shapes on a frame: `point`, `line`, `polygon` and `box` |
| `report(name, markdown, shows=…)` | A text, and the artifacts it shows |

- **Each gives the artifact's id.** Each also takes a `summary`, a `frame` and a `dataset`.
- **One that is wrong** raises `ArtifactError`, saying why.
- **A node's** are kept if its run goes well, in a batch. The live view keeps none.
- **A workflow's** are kept at once, with the dataset it is making, or the last one it finished. With `dataset=`, it names the dataset itself (P3.02a′). A workflow without the `instrument` permission makes no dataset, so it must name one.
- **Only in the run's own thread.**
- **In a test,** `with artifacts.collected() as made:` gives what was made. Tetera's checks don't run there.

### A pyramid larger than memory

A workflow writes a picture too large for memory, such as a stitched mosaic, a region at a time (P3.02d′):

```python
with artifacts.pyramid_by_regions("mosaic", (40_000, 30_000), channels=3) as mosaic:
    for x, y, tile in tiles:
        mosaic.region(x, y, tile)
```

- **Tetera writes each region to disk as it comes,** through memory made for it alone, so neither the worker nor the server holds more than a region. At most 64 MiB.
- **Regions come in any order.** One over another takes its place.
- **At the end, every pixel must have been written.** Tetera then makes the smaller levels that deep zoom needs, each half the one before.
- **With `with`,** it is finished at the end, or dropped if the code in it fails. Without, call `finish()` or `drop()`.
- **It takes** `channels`, 1 or 3, a `dtype`, `uint8` by default, and a `pixel_size_um`, `summary` and `dataset`, as the others do. Its id is `mosaic.id`.
- **A workflow's only:** a node's artifacts are kept once its run ends.
- **In a test,** the whole picture is kept, as its one part.

### Volumes

`volume` takes each plane from `planes` only once the one before has been given, so a sequence that reads its planes as it is indexed holds one at a time (P3.07a). A workflow's is written to disk plane by plane, and Tetera makes its smaller levels at the end: x and y halved at each, and z too once the voxels are near cubes.

## Shared memory

What is underneath maps the host's shared memory as NumPy arrays:

```python
from tetera_ext import shm

frame = shm.array("tetera-1234-0", "uint16", (3648, 5472))               # an input: read-only
out = shm.array("tetera-1234-1", "uint16", (3648, 5472), writable=True)  # an output
out[:] = 4095 - frame
```

- **Nothing is copied:** an array is the segment's own memory, for as long as it, or a view of it, is held.
- **An input can't be written,** and can't be made writable: the system maps it read-only.
- **The samples** are `uint8`, `uint16` or `float32`.
- **`shm.SegmentError`** says why a segment can't be mapped: a name that isn't one, a segment that is gone, or one too small for its array.

The host makes the segments ([`tetera-shm`](../../crates/tetera-shm/README.md)).

## Messages

A worker talks to the host over file descriptor 3, so it may print what it likes:

```python
from tetera_ext import protocol, values

def run(message):
    inputs = [values.read(v) for v in message["inputs"]]
    outputs = [255 - inputs[0]]
    return {"outputs": [values.write(channel, i, v) for i, v in enumerate(outputs)]}

channel = protocol.Channel.to_host()
channel.hello()
channel.serve({"run": run})   # until the host closes the channel
```

| In a message | In Python |
|---|---|
| an image | a NumPy array, rows by columns (by channels, if 3 or 4), of `uint8`, `uint16` or `float32` |
| a raw frame | `values.Raw(sites, tile, bits)` |
| a number | a `float` |
| named numbers | a `dict` |

- **An input** shares the host's memory and is read-only. **An output** is copied into memory the host makes for it.
- **A function that raises** answers with the error and its traceback, and the next question is served.

During a run, a worker also asks for an artifact (`artifact`), and for memory to write its pixels to (`memory`): a part's, or a region's.

`python -P -m tetera_ext.worker <module>` does this for a module's nodes and workflows, so an extension's author needn't write it.

## How to try it

```bash
cd python/tetera-ext
uv run --locked pytest
```

The environment is made from `uv.lock` the first time: NumPy, and pytest for the tests. No version is newer than the date in `pyproject.toml`'s `exclude-newer`. To move them on, set that date to two weeks ago and run `uv lock --upgrade`.

`cargo run --release -p tetera-shm --example segment`, from the repository's root, shares a frame between Rust and Python.
