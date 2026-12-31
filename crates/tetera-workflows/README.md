# tetera-workflows

Tetera's workflows, L4 (plan §6.2 and §6.10): work that drives the instrument from start to end, and batches over what it recorded, run as jobs ([ADR-0020](../../docs/adr/0020-the-job-service.md)).

- **`capture(rig, request, step)`** takes one frame, N frames at an interval, or a burst at the camera's full rate, into a new dataset ([ADR-0021](../../docs/adr/0021-datasets-on-disk.md)):
  - **The request** names the project, the dataset, and what to take: `single`, `series` (`count`, `interval_ms`) or `burst` (`count`). The camera's `mode` is 0, full resolution, unless the request names one; its `bit_depth` is 12, and its `exposure_ms` is the live view's. A request that can't be taken, or a project that isn't there, is refused before the camera is touched.
  - **The mode switch (D5):** the camera is stopped if it streams, set to the capture's mode, and snapped once, which builds the mode's buffers. Afterwards it is set back as it was and, if it streamed, restarted with the live view's sink. Both switches are timed, `switch_ms` and `back_ms`.
  - **A single frame or a series** is snapped frame by frame into a dataset writer, waiting out each interval.
  - **A burst** records the camera's stream through the frame bus into a frame log on the scratch disk (`tetera-acquire`'s recorder), then ingests the first `count` frames into the dataset. The log is removed either way. `missing` counts the frames the camera dropped, each once.
  - **`straighten`** (P5.06d, [ADR-0047](../../docs/adr/0047-captures-straightened.md)), off by default, makes two datasets: `<name> (raw)`, the frames as they came, and `<name>`, their rows moved back from where the microscope's vibration put them, each frame's metadata saying how, or why it was left. A burst's frames are told by one another; a single frame or a series', taken from one stream, by the few that follow each, which aren't kept. `straightened` in the result gives the raw's dataset and counts both kinds.
  - **`step(done, message)`** is called as it goes, `done` from 0 to 1. An error from it cancels the capture: nothing is left, neither the dataset nor the frame log, and the camera is put back as it was.
- **`Rig`** is what a capture works with: the camera, the frame bus, the store, the scratch folder, the live view's sink, a sensor pixel's size at the sample, and the instrument as it is, for the dataset's metadata. The dataset's pixel size is the rig's, times the mode's binning.

The `capture` Thing (`tetera-api`) runs it as a hardware job, its step the job's progress and cancel check.

- **`focus::search(probe, depth_of_field, limits, options, step)`** (P1.16a) finds focus through z, as [P1.16a's behaviour spec](../../docs/m1/notes/P1.16a-focus-measures-and-the-search.md#behaviour-spec) has it:
  - **a coarse sweep** of ±8 depths of field in steps of one, then **a fine one** of ±2 in halves around its peak, and **a parabola** through the logarithm of the fine sweep's top half, whose vertex is the focus;
  - **against backlash,** every position approached from below: down by the take-up, 10 µm, before each sweep and the focus, then only up;
  - **no focus** on a flat curve, its peak less than 5 % above its median, or a peak at the range's end; the stage goes back to its start, and `Focus::found` gives a `not_found` error saying why;
  - **the result,** `Focus`: where it found focus, where it started, and the curve, each position as the stage reported it and its measure.
- **`autofocus(rig, request, step)`** (P1.16b) runs the search on the instrument. Each position is measured on **the first frame of the live stream exposed after the stage reported itself still,** through the frame bus, so a moving stage never blurs a measurement. The depth of field comes from the objective fitted and the sensor's pitch. The stream is started for it if it wasn't running, and stopped after. The request names the measure, normalised variance by default, and the search's options; the result is the search's, with the measure, the objective and the time.
- **`scan`** (P1.17a, [ADR-0022](../../docs/adr/0022-scan-planning-and-the-scan-engine.md)) plans a scan and runs it stop and go:
  - **planners:** `Pattern::Snake`, a rectangle of x and y covered with tiles of the field of view at an overlap, the grid centred on it, in serpentine order; `ZRange` and `ZAround`, planes rising;
  - **`preview`:** the plan, its positions and its estimated time, from the stage's speeds and accelerations, the settle, the frames and their writing; nothing moves;
  - **`scan`:** for each position, a move, the stage's report that it is still, an autofocus if `AutofocusAt` says so, the first frame of the full-resolution stream exposed a settle (50 ms) after, and its position from the stage, checked unchanged through the exposure; frames are written by a thread of their own, two deep, into one dataset of tiles;
  - **`straighten`** (P5.06d) straightens its tiles as a capture's frames are, each told by the next frame or two of the stream, the stage still there; the first tile, and one a minute after it, takes five or more. The plan counts two a tile, and both datasets' writing;
  - **`ScanControl`** pauses and resumes it between positions; a cancel keeps the tiles taken as a valid, partial dataset;
  - **a z-scan's dataset is a z-stack** (P1.17b): its planes one 3D array along z, their step in its scale.
- **`develop(darkroom, id, n)`** (P4.08b, [ADR-0042](../../docs/adr/0042-the-viewers.md)) gives frame `n` of dataset `id` developed to be looked at, a plane for each channel. A raw frame goes through `raw-to-colour` with its dataset's own calibration, and what that lacks is left out: no dark for its settings, no flat of its size, no colours, or no set of that version here. Where a batch refuses such a frame, the viewer shows it as well as it can be shown. Its white is the most its own bits hold. Any other frame is as it is. `Darkroom` is what it is done with: the store, the calibration sets, the nodes and where they run.
- **`calibrate`** (P1.18b, [ADR-0023](../../docs/adr/0023-the-calibration-model.md)): calibration's routines, each finding a part of the calibration model from frames alone, as [P1.18a's behaviour spec](../../docs/m1/notes/P1.18a-calibration-targets-and-the-simulators-truths.md#behaviour-spec) has it. Each snaps its frames with the live stream stopped, and leaves the light, the focus, the stage and the camera as it found them, whatever happens:
  - **`master_dark`:** N frames with the light off, 16 by default, for each configuration, the live view's and each of the camera's modes' at its deepest bits by default (P3.09a, P5.04a), the whole sensor first, each once: each site's mean, a `MasterDark` the `DarkLibrary` selects; its level, spread and hot pixels, 10 σ above the median, σ the interquartile range over 1.349, or a count's rounding at the least; the offset, its median less the black level. Each configuration's first frame more than 1 % of full scale above the black level is refused, as lit: a light set by hand is only told to go off (P5.04a);
  - **`master_flat`:** on the blank field, the focus 3 depths of field up, N frames less their dark at each of two places, a `FlatField`. Each place's first frame less its dark with its brightest colour from 40 % to 80 % of full scale, and at most 0.1 % of its sites saturated, or refused, saying what to change. The places' frames each over its colour's mean, each site's 5 × 5 neighbourhood of its colour compared, so noise averages away: their mean where they agree within 3 %, the brighter place's where not, as dust on the slide moved; refused if more than 5 % moved, the light changed by more than 5 %, or the camera did (P5.04a). `Second::Stage` moves the slide by the stage and back; `Second::Moved` takes a first place, `flat_place`'s, the slide moved by hand since. Judged on a new frame in focus, each colour's worst 32 × 32 cell against its mean, with it and without;
  - **`pixel_size`:** on a sample with texture, the stage moved a quarter of the field's shorter side along +x, −x, +y and −y, back to the start between, each frame taken a settle after the stage is still; each pair's green images registered, and the similarity fitted: the pixel at the sample, the camera's angle and the camera-to-stage affine. A registration whose peak is under twice the next is refused, as a scene without texture;
  - **`checkerboard`:** the pixel without moves, on a checkerboard of a given side filling the field, in focus (P5.04b): one frame's green image, levelled by a polynomial of degree 4, or a tenth of its mean where that is less, its two diagonals in its power spectrum by `tetera_imaging::grid`, each √2 sides apart, the pixel the side's √2 over their periods, averaged, and its ratio to the nominal. Refused, saying what to change, for an even field, a diagonal under 100 times its ring of the spectrum, a period under 4 pixels of the green image or fewer than 8 across its shorter side, periods more than 1 % apart, or diagonals more than 0.5° from right angles. The board's angle against the sensor is reported; the camera's rotation against the stage is not measured;
  - **`colour`:** on a chart, centred, its layout and references given: the stage at each patch in turn, its middle 100 µm's colours less the dark and divided by the flat; white balance from the brightest grey; the CCM and the root-polynomial fit; ΔE00 over the chart for each, and for white balance alone.
- **`run_workflow(rig, workflow, params, control)`** (P2.06a′, [ADR-0029](../../docs/adr/0029-workflow-extensions.md)) runs an extension's workflow on the instrument:

  | Part | What it does |
  |---|---|
  | Moving | Waits until the stage is still |
  | Taking a frame | Full resolution, 12 bits, once the stage has been still for 50 ms (or what the workflow asks) |
  | A recipe | Takes one raw frame, and may take `dark` and `flat` (P3.02b). Gives one image, and numbers: a table's are named `output.name` |
  | The masters | From the calibration set in use when the run started: the dark taken at the frame's exposure and gain, and the flat, spread over a full-size frame. Each `tetera.colour` node takes the set's white balance and colour matrix |
  | The geometry | `state()` says how a frame's pixels lie on the stage: from the calibration, or else nominal (P3.02b) |
  | A frame held | A copy, so eight held frames don't use up the camera's buffers |
  | A dataset | One at a time. One left open is finished with its frames, or cleared if it has none |
  | A cancel | Looked for every 50 ms. It stops the stage |
  | At the end | The camera is put back as it was, whatever happened |

- **`run_compute(rig, workflow, params, control)`** (P3.02a) runs a workflow whose extension doesn't ask for the `instrument`. It has no microscope at all: only saved datasets. Its `ComputeRig` is the store, the calibration sets, the recipes, the registry and where recipes run.
  - **What it can do:** `dataset_info` says what a dataset holds, with its geometry; `read_frame` lends one of its frames, raw or through a recipe. A recipe's `dark` and `flat` come from the calibration set the dataset names (P3.02b). A dataset is opened once a run, at its first read, and only once it is finished. Frames read count towards the eight that may be lent at once.
  - **What it can't do:** move the stage, take a frame, or make a dataset. Each of its artifacts must name the dataset it is kept with.
  - `run_workflow` answers the same two calls, for a workflow that does have the instrument.
- **`batch(rig, request, step)`** (P1.19a, plan §6.11) runs a recipe over a dataset's frames, a compute job's work, and keeps what it gives beside the dataset:
  - **what the recipe is given:** its input named `frames`, or else its one input that is neither `dark` nor `flat`, takes each frame, raw, grey or colour as the dataset holds it; `dark` the master dark of the calibration set the dataset names that matches the frame's mode, binning, gain and exposure; `flat` the set's flat, spread over full-size frames when it was measured binned (P3.02b). With `ColourFrom::Calibration`, the default, each `tetera.colour` node takes the set's white balance and CCM. Workflows choose their masters with the same code;
  - **how it runs:** in tiles of `tile` when every step reaches a bounded way, whole frames otherwise, on the GPU when the backends have one; frames in order;
  - **what it keeps:** each image or frame output a result, its frames the source's, its pixel scaled with its width; scalars and tables in the results' metadata. A cancel or an error leaves none;
  - **reuse:** the provenance's key finds a run's results; when every output is there they are given back, `reused`, with the provenance of the run that made them. A partial set is removed and made again;
  - **refused before it runs:** an input it can't give, frames of another type than the dataset's, an output a result can't hold (JPEG, floats), a recipe with no image, and masters the dataset's calibration hasn't. `vram` says what to ask of the job service's budget;
  - **`check`** (P1.19b) makes sure of all of it without running: the provenance the results will have, `vram`'s estimate and the frames, so a job is refused before it is queued.
- **`FocusProbe`** is what the search drives: a z move that returns once the stage is still, and a measure of an image exposed since. P1.16b's is the instrument; **`focus::synthetic::Synthetic`** is a stage with backlash and steps over a known curve with noise, for tests and examples.

## How to try it

```bash
cargo run --release -p tetera-api --features cuda --example capture
```

The example lives in `tetera-api`, as it goes through the `capture`, `jobs` and `datasets` Things.

```bash
cargo run --release -p tetera-workflows --example focus-search
```

```bash
cargo run --release -p tetera-workflows --example instrument
```

It runs a test extension's workflow on the simulated microscope:

1. The workflow moves the stage, sets the light and the camera, takes frames and makes a dataset.
2. A run that would move for ever is cancelled in the middle of a move.
3. After each run, it checks that the camera is as it was.

`-- --smoke` takes smaller frames.

`tetera-api`'s example `autofocus` runs it on the virtual instrument, 100 times at 5× and at 50×, and its example `scan` takes a 5 × 5 snake at 10×, its time against the plan's estimate, and a 21-plane z-stack.

`focus-search` takes each focus measure through a stack of frames from the virtual camera, H&E at 20× on the CPU, and says where each peaks against the section's middle. Then it runs the search 100 times at each objective's depth of field, on noisy curves through a stage with backlash and steps, and prints its errors. `-- --smoke` takes a short stack from a tiny sensor and 20 searches. The tests run each kind of capture on a small virtual camera and the fake one, a cancel at each stage, and bad requests; and the search on synthetic curves, 100 times on narrow peaks and 100 on broad ones, through a stage with backlash: `cargo test -p tetera-workflows`.
