# tetera-ext-sdk

The SDK a Rust extension of Tetera builds against, L3 (plan §6.12, [ADR-0026](../../docs/adr/0026-the-rust-extension-abi.md)): ABI 1, the C boundary between Tetera and an extension's library, and the glue that lets an extension's crate build without unsafe code.

## ABI 1

`abi` holds what both sides agree on, `#[repr(C)]`, its layouts pinned by a test:

- **one symbol,** `tetera_extension`, which gives the extension's table, living as long as the library;
- **the extension's table:**
  - its ABI version first, then `describe`, `prepare`, `run` and `release`;
- **the host's table,** lent to every call with the call's context:
  - its ABI version first, then `describe`, `output`, `fail` and `log`;
- **values,** one layout for every kind:
  - raw mosaics with their Bayer tile and significant bits;
  - images of `u8`, `u16` or `f32`, with 1, 3 or 4 channels and a row stride;
  - scalars;
  - tables, as JSON;
- **statuses:** OK, FAILED, PANICKED;
- **ownership:** the host owns every buffer, and text is borrowed for the call both ways. Nothing is freed across the boundary.

Kinds, statuses, levels and Bayer tiles are numbers, not Rust enums, so a value the other side sends that this side doesn't know is refused, not misread. **ABI 1 is frozen** since Milestone 2's close (Q56): an extension built against it keeps working, and a change is ABI 2. Tests pin every layout, number and function.

## Writing a node

```rust
#![forbid(unsafe_code)]

use schemars::JsonSchema;
use serde::Deserialize;
use tetera_ext_sdk::{Host, Input, Node, NodeDescriptor, Outputs, Port, PortType, Step};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Params {
    /// The samples' largest value.
    maximum: Option<f64>,
}

struct Invert;

impl Node for Invert {
    type Params = Params;

    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor::new("samples.invert", "Each sample inverted.")
            .input(Port::new("image", PortType::ANY_IMAGE, "The image."))
            .output(Port::new("image", PortType::ANY_IMAGE, "Inverted.").follows("image"))
    }

    fn prepare(&self, params: Params) -> Result<Box<dyn Step>, String> {
        Ok(Box::new(Inverting))
    }
}

struct Inverting;

impl Step for Inverting {
    fn run(&mut self, host: &Host<'_>, inputs: &[Input<'_>], outputs: &mut Outputs<'_>) -> Result<(), String> {
        // Read the input's rows, ask for an output of its size, and write its rows.
        Ok(())
    }
}

tetera_ext_sdk::export!(nodes: [Invert]);
```

- **The crate** is a `cdylib`, built with `panic = "unwind"`, the default, under `#![forbid(unsafe_code)]`. The glue's unsafe code is the SDK's.
- **`Node`:**
  - its descriptor: an id, a version, ports and a summary, in the pipeline's JSON;
  - its parameters' type, read from the recipe's JSON through serde. An unknown or missing field is the prepare's error, naming it. Its JSON Schema, from `schemars`, describes the parameters to the catalogue and, in M4, to forms;
  - its steps, from the parameters.
- **`export!(nodes: [A, B])`** makes the extension: its description from the nodes' descriptors, each with its parameters' schema, CPU as its backend (a node on the GPU comes in P2.03c), and not fusable.
- **A step** may keep state between runs. The host runs it from one thread at a time, and drops it once.
- **Inputs** (`values`) are lent for the call, and read through checked views:
  - each kind, its sizes, its stride and its samples are checked before the step sees them;
  - an image gives its rows, and a mosaic its tile, bits and sites.
- **Outputs** are asked of the host by index: `u8`, `u16`, `f32`, `raw`, `scalar` and `table`.
  - The host makes each buffer, once, of the size asked, and keeps it.
  - A second ask for an index, a size ABI 1 doesn't have, or a gap in a run's outputs is the step's error.
- **Every call is guarded:** a panic is caught, told to the host as the call's failure, and answered PANICKED.
- **The SDK checks the host's version:** a host of another ABI is refused, and nothing of its table but its version is read.
- **The description's names** must be exactly the manifest's `provides`, or the loader refuses the extension.
- **An extension of one's own,** not of nodes, implements `Extension` (`describe` and `prepare`) and is exported with `export!(e)`, as `ext-hello` is.

## The GPU

An extension with the `gpu` permission uses the host's GPU through the host's table (P2.03b, [ADR-0027](../../docs/adr/0027-gpu-access-for-extensions.md)). It links no CUDA:

```rust
use tetera_ext_sdk::{Arg, Launch};

const PTX: &[u8] = include_bytes!("add.ptx");

let gpu = host.gpu();
let kernel = gpu.kernel(gpu.module(PTX)?, "add_f32")?;
let samples = gpu.upload(&floats)?;
let n = floats.len() as u32;
gpu.launch(kernel, Launch::linear(n, 256), &[Arg::buffer(&samples), Arg::value(&n), Arg::value(&0.5_f32)])?;
samples.download(0, &mut floats)?;
```

- **`Host::gpu`** gives the GPU for the call. Each of its functions is refused, with why, without the permission or without a GPU on the server.
- **A module** is loaded from the extension's bytes: a fat binary, a cubin, or PTX text, which the driver compiles for the device. **A kernel** is found in it by name, and says how many parameters it takes. Both are the extension's as long as the server runs, so a step may keep their handles between runs; the same bytes give the same module.
- **A `DeviceBuffer`** is the call's: zeroed, counted against the extensions' budget, and freed when it drops. The host frees any left at the call's end.
- **A launch** runs on the host's stream. The SDK checks its arguments' count and that its grid and blocks aren't empty; the host checks each argument's size against the kernel's parameter. A `download` waits for the work queued before it.
- **An argument** is a number (`Arg::value`) or a buffer's address (`Arg::buffer`), lent for the launch. What the kernel does with it is the extension's: the host can't check it, and a kernel that faults spoils the GPU for the server, as a stock kernel's fault would.
- **In memory,** there is no GPU: each function is refused, saying so.

### A node on the GPU

A node may run on the GPU, its frames and images staying there (P2.03c). It says so in its descriptor, and its step is then given a `DeviceValue` for each frame or image, and makes its outputs there:

```rust
NodeDescriptor::new("samples.invert", "Each sample inverted.").on_gpu() // or .on_gpu_alone()

Input::DeviceValue(image) => {
    let out = outputs.device(0, image.format())?;
    let (in_pitch, out_pitch) = (image.pitch() as u64, out.pitch() as u64);
    gpu.launch(kernel, launch, &[image.arg(), Arg::value(&in_pitch), out.arg(), Arg::value(&out_pitch), /* … */])?;
}
```

- **Its backends:** `on_gpu` for both the CPU and the GPU, `on_gpu_alone` for the GPU alone. With a GPU, the host runs it there. Without one, a node on both is given values on the host, and a node on the GPU alone is unavailable: the catalogue says why, and a recipe naming it is refused.
- **The `gpu` permission** is needed. Without it, a node on both runs on the CPU, and a node on the GPU alone refuses its extension.
- **A `DeviceValue`** is a frame or an image on the host's GPU: its `Format` (kind, size, channels, and a mosaic's tile and bits), its device address, and its pitch, the bytes from one row's start to the next's. Its samples are touched only by the extension's kernels. The SDK checks its pitch against a row and its bytes against its rows before giving it.
- **An input** is the pipeline's own buffer, lent for the call and read only.
- **An output** is made by the host, zeroed, for the kernel to write; it becomes the pipeline's value, read by the next node without a copy.
- **`Input` is non-exhaustive:** a match on it needs an arm for the rest, as a later ABI may have more kinds.

## Writing a workflow

A workflow drives the instrument, as a job (P2.06a). To use the microscope, its manifest must name the `instrument` permission.

```rust
use tetera_ext_sdk::instrument::{NewDataset, Snap};
use tetera_ext_sdk::{Instrument, Stop, Workflow, WorkflowDescriptor};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Params {
    /// How many frames.
    frames: u64,
    /// From one to the next, in x, µm.
    step: f64,
}

struct Row;

impl Workflow for Row {
    type Params = Params;

    fn descriptor(&self) -> WorkflowDescriptor {
        WorkflowDescriptor::new("example.row", "Takes frames in a row.")
    }

    fn run(&self, instrument: &Instrument<'_>, p: Params) -> Result<serde_json::Value, Stop> {
        let mut at = instrument.state()?.position;
        instrument.dataset(NewDataset::new("demo", "row", p.frames))?;
        for i in 0..p.frames {
            instrument.progress(i as f64 / p.frames as f64, "taking a frame")?;
            instrument.move_to(at)?;
            let frame = instrument.snap(&Snap::default())?;
            instrument.add(&frame)?;
            at.x += p.step;
        }
        Ok(serde_json::to_value(instrument.finish()?).unwrap_or_default())
    }
}

tetera_ext_sdk::export!(workflows: [Row]);
```

- **Use `?` on every call.** When the user cancels, each call gives `Stop::Cancelled`, and `?` ends the run.
- **A frame is freed when it drops.** At most eight are lent at once.
- **`check`** refuses bad parameters before the run is queued.

### What a dataset records

A frame added is written behind the run (P3.04a): `add` returns once the host has it, and the frame is written while the stage moves on. A write that fails is said at the next `add`, or at `finish`, and the dataset is then cleared.

With `extension-api = "^1.1"`, a workflow can also say more of what it took (P3.04a):

```rust
let state = instrument.state()?;
let plan = serde_json::json!({ "kind": "row", "step_um": p.step, "frames": p.frames });
instrument.dataset(NewDataset::new("demo", "row", p.frames).plan(plan))?;
for i in 0..p.frames {
    let to = Position { x: start.x + i as f64 * p.step, ..start };
    state.travel.check(to)?; // or check every place before the first move
    instrument.move_to(to)?;
    instrument.add_named(&instrument.snap(&Snap::default())?, &format!("x{i}"))?;
}
```

- **`add_named`** names the frame in the dataset, such as a place's name: up to 64 characters, not blank. Each frame's name is in the dataset's metadata, `names`, and in `dataset_info`'s `each`.
- **A plan,** any JSON, is kept as it is given, in the dataset's metadata (`spec.instrument.plan`).
- **`state().travel`** is how far the stage goes along each axis. `travel.check(position)` says which coordinate is beyond it. A move beyond it is refused anyway, but a workflow can check all its places before the first.

### Autofocus with options

With `extension-api = "^1.1"`, a workflow can say how autofocus searches (P3.05b), and read the depth of field it searches in:

```rust
let depth = instrument.state()?.depth_of_field_um; // None without an objective
let found = instrument.autofocus_with(FocusOptions {
    around: Some(guess), // µm: the stage goes there first
    range: Some(2.0),    // depths of field either side
    step: Some(0.5),     // depths of field between frames
    measure: Some(FocusMeasure::Brenner),
})?;
let (z, sharpness) = (found.z, found.sharpness); // z None, and `why`, if none was found
```

- **Each option not given** is the stock autofocus's own: about where the stage is, ±8 depths of field by one, by normalised variance. `autofocus()` is `autofocus_with(FocusOptions::default())`.
- **The range** is more than 0 and at most 20 depths of field (`MOST_FOCUS_RANGE`); **the step,** from 0.1 (`LEAST_FOCUS_STEP`) to the range. A finer search follows, over twice the step or the range, whichever is less, by half the step. Options out of bounds, or `around` beyond the stage's travel, are refused, and the stage doesn't move.
- **The measures** are `Brenner`, `LaplacianVariance`, `NormalisedVariance` and `Tenengrad` (P1.16b).
- **`sharpness`** is the search's highest measure, in the measure's own units: to compare one place with another, not one measure with another. A host before 1.1's P3.05b gives none.
- **`dataset_info`** gives the dataset's `plan`, as the workflow that made it gave it, or `None`.

### Reading saved datasets

A workflow can read datasets that are already saved (P3.02a). This needs the extension API 1.1: ask for `extension-api = "^1.1"` in the manifest.

```rust
let about = instrument.dataset_info(&dataset)?;
for index in 0..about.frames {
    let frame = instrument.read_frame(&dataset, index)?;
    let at = frame.position(); // where the stage was; NaN if the dataset didn't record it
    // ... frame.image()? as for a frame taken ...
}
```

- **`dataset_info`** gives the frames' size, Bayer layout and bits, the pixel size, the objective, and where and when each frame was taken (`each`).
- **`read_frame`** lends a frame as `snap` does. It counts towards the eight.
- **Neither needs the `instrument` permission.** A workflow whose manifest doesn't ask for it runs as a compute job, beside the microscope's jobs. It can only read: it can't move the stage, take a frame or make a dataset.

### Calibrated frames, and the camera's geometry

A frame can go through a recipe that takes the calibration's masters (P3.02b):

```rust
let colour = instrument.snap(&Snap { recipe: Some("raw-to-colour".into()), settle_ms: None })?;
let read = instrument.read_frame_through(&dataset, 0, "raw-to-colour")?;
```

- **Such a recipe takes the raw frame, and may take `dark` and `flat`.** The host fills them from the calibration: the set in use for a snap, and the dataset's own for a frame read. The dark is the one taken at the frame's exposure and gain.
- **The stock recipe `raw-to-colour`** gives an 8-bit sRGB picture: dark, flat, demosaicking, white balance and the colour matrix.
- **A recipe with any other input is refused.** So is one that takes a master the calibration doesn't have.

`state()` and `dataset_info` give the **geometry**: how a frame's pixels lie on the stage.

```rust
let g = instrument.state()?.geometry;
// A pixel dx columns and dy rows from the frame's middle is this far from where the stage was:
let m = g.camera_to_stage;
let (x_um, y_um) = (m[0][0] * dx + m[0][1] * dy, m[1][0] * dx + m[1][1] * dy);
```

- **It holds** the pixel size, the frame's size, the camera's angle (counterclockwise from the stage's x axis), the matrix, and the calibration version it comes from.
- **Without a calibration, it is nominal:** the pixel size from the objective's magnification, and the camera square to the stage (`calibration` is `None`).
- **A dataset gives the geometry it recorded.** An older one takes it from the calibration it names, or else it is nominal.

### Binning

A workflow can bin the camera (P3.09a): the same field in fewer, larger pixels, such as for a quick pass over a whole slide.

```rust
instrument.camera(Camera { binning: Some(2), ..Camera::default() })?;
let g = instrument.state()?.geometry; // the binned frame's pixel, width and height
```

- **A factor** is the camera's mode whose frame is the whole sensor's divided by it each way. One the camera has no mode for is refused, with the factors it has; the simulator has 1, 2 and 3. 1 is the whole sensor, as before.
- **`state`** says `camera.binning`, and the binned frame's pixel and size in the geometry. The field is the same, and so is the depth of field.
- **A dataset's frames are one size:** its pixel is theirs, and a change of binning while it is open is refused. The camera is put back at the run's end.
- **`binning` is sent only when it is given:** a host before P3.09a refuses it, as a field it doesn't know. A host since leaves it out of its answers when it is 1. The extension API is 1.1 either way ([ADR-0029](../../docs/adr/0029-workflow-extensions.md#amendment-p309a-binning)).

## Making artifacts

An artifact is something a node or a workflow found or made: an image, a pyramid, a volume, a table, annotations or a section of a report (P2.07a′, [ADR-0030](../../docs/adr/0030-artifacts-and-ui-panels-from-extensions.md)).

```rust
use tetera_ext_sdk::artifact::{Column, Contents, NewArtifact, Pixels, SampleType};

let columns = vec![Column::number("area", "µm²")];
let rows = vec![vec![31.5.into()], vec![28.0.into()]];
let table = NewArtifact::new("cells", Contents::Table { columns, rows });
host.artifacts().begin(&table)?.finish()?;

let contents = Contents::Image { width, height, channels: 1, sample: SampleType::U8, pixel_size_um: None };
host.artifacts().begin(&NewArtifact::new("mask", contents))?.part(0, Pixels::U8(&mask))?.finish()?;
```

- **Begin, give its pixels, finish.** Only images, pyramids and volumes have pixels.
- **It is checked** when it is begun and when it is finished. A wrong one is refused, with why.
- **It is kept only if it is finished.** One that is dropped before isn't.
- **A node's** are kept with its batch's first result, if the run goes well. The live view keeps none.
- **A workflow's** are kept at once, with the dataset it is making, or the last one it finished. It asks `instrument.artifacts()`. With `.dataset(id)` (API 1.1), it names the dataset itself. A workflow without the `instrument` permission makes no dataset, so it must name one.
- **`finish` gives its id,** which a report names to show it.
- **Limits:** 64 artifacts in a node's run, or begun at once by a workflow; and 2 GiB of pixels in memory at once.

### A pyramid larger than memory

A workflow can write a pyramid far larger than memory, such as a stitched mosaic, a region at a time (API 1.1, P3.02d):

```rust
use tetera_ext_sdk::artifact::{NewPyramid, Pixels, SampleType};

let mosaic = NewPyramid::new("mosaic", [40_000, 30_000], 3, SampleType::U8).dataset(&scan);
let pyramid = instrument.artifacts().begin_by_regions(&mosaic)?;
for (at, size, pixels) in tiles {
    pyramid.region(at, size, Pixels::U8(&pixels))?;
}
pyramid.finish()?;
```

- **Begin it by its size alone:** the size of its largest level, each side up to 2^20 pixels.
- **Give it by regions,** in any order: each its top left and its size, its pixels row by row with their channels interleaved. A region over another takes its place. A region holds at most 64 MiB of pixels (`MAX_REGION_BYTES`).
- **The host writes each region to disk as it comes,** so the run holds no more than a region.
- **When it is finished,** every pixel must have been given. The host makes the smaller levels: each half the one before, rounded up, until one fits a 256-pixel tile.
- **A workflow's only.** A node's artifacts are kept once its run ends, so a node can't write one as it goes.

### Volumes

A volume's planes are its parts, from the lowest z, grey or in colour (P3.07a, [ADR-0033](../../docs/adr/0033-volumes-on-the-media-plane.md)):

```rust
use tetera_ext_sdk::artifact::{Contents, NewArtifact, Pixels, SampleType};

let contents = Contents::Volume {
    width, height, planes: 21, channels: 3, sample: SampleType::U8,
    pixel_size_um: Some(0.048), z_step_um: Some(0.5),
};
let mut volume = instrument.artifacts().begin(&NewArtifact::new("stack", contents).dataset(&scan))?;
for (z, plane) in planes.enumerate() {
    volume = volume.part(z as u32, Pixels::U8(&plane))?;
}
volume.finish()?;
```

- **`channels`,** 1 or 3 (API 1.1): a plane's channels are interleaved, as an image's.
- **A workflow's is written to disk plane by plane,** as each is given, so it may be larger than memory. A node's is kept once its run ends, as its other artifacts are.
- **When it is finished,** every plane must have been given. The host makes its smaller levels: x and y halved at each, and z too once the voxels are near cubes, down to a level of 256 voxels a side or fewer.

## Testing a node without Tetera

```rust
use tetera_ext_sdk::{Data, run_in_memory};

let inverted = run_in_memory(&Invert, Params { maximum: None }, &[Data::U8 { width: 1, height: 1, channels: 1, samples: vec![10] }])?;
```

`run_in_memory` prepares a node and runs it once, and `prepare_in_memory` gives its step to run as often as a test likes, with what it logged and the artifacts it finished. The step is called directly, but on an in-memory host with Tetera's host's rules: inputs lent and read through the same views; outputs each made once, their sizes checked; gaps refused; failures and panics given as Tetera would give them. `Data`, the host's values, is the SDK's, so an extension's tests need no Tetera.

The samples are [`ext-invert`](../../extensions/samples/rust/ext-invert/README.md), a node, and [`ext-hello`](../../extensions/samples/rust/ext-hello/README.md), an extension of its own.
