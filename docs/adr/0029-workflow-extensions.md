# ADR-0029: Workflow extensions

- Status: Accepted
- Date: 2026-12-03
- Phase: P2.06a (P2.06a′ adds the real instrument, P2.06a″ the `workflows` Thing, P2.06b Python, P2.06b′ its looking after); amended in P3.02a, P3.02a′, P3.02b, P3.04a and P3.05b

## Context

- **A workflow drives the instrument from start to end:** it moves the stage, takes frames and makes datasets. Extensions should be able to add one.
- **The instrument can be damaged, or left in a bad state,** by a careless program. So an extension must not reach its drivers directly.
- **A run takes minutes,** and the user must be able to cancel it.
- **Rust and Python extensions** must get the same calls (P2.06b).
- **The manifest names its permissions** (Q60). `instrument` is one of them.
- **Only extension workflows** are in the catalogue in Milestone 2 (Q62).

## Decision

1. **The instrument is a short list of calls.** Each call and its answer is JSON, the same for Rust and Python.

   | Call | What it does |
   |---|---|
   | `state` | Says where the stage is, the objective, the lights, the camera, and the size of the view |
   | `move` | Moves the stage, and waits until it is still |
   | `light`, `camera` | Sets a light, or the camera's exposure and gain |
   | `snap` | Takes a frame, raw or through a recipe |
   | `release` | Frees a frame |
   | `autofocus` | Runs the stock autofocus |
   | `dataset`, `add`, `finish` | Makes a dataset, adds a frame to it, finishes it |
   | `progress` | Says how far the run has got |

2. **One function carries them all:** the host's `instrument`, added to ABI 1 with `result`, which takes a run's result. The extension's table gains `check` and `work`. The host calls those two only if the extension describes a workflow, as an older library has no place for them.
3. **The permission is checked at each call.** Without it, every call is refused with why, and nothing reaches the instrument.
4. **Parameters are checked before a run is queued:** against their type, then by the workflow's own `check`.
5. **A frame stays in the host's memory,** lent to the workflow until it drops it. At most eight are lent at once. The host frees any that are left when the run ends.
6. **A frame added to a dataset is the camera's own,** named by its number. A workflow can't put other pixels in a dataset of frames. What it computes is an artifact (P2.07a).
7. **Cancelling:** from then on every call answers *cancelled*, with a status of its own. The workflow must end.
   - Freeing a frame still works.
   - A run that was told, and then says all is well, counts as cancelled.
   - One that says it was cancelled, when it wasn't, failed.
   - One that still runs after ten seconds is reported. It can't be stopped, as it runs inside the server.
8. **A panic is the run's failure,** caught as a node's is.
9. **IDs are unique** among all extensions. A second extension with the same workflow is refused whole, as for nodes.
10. **In safe Rust,** an extension writes a `Workflow` and exports it: `export!(workflows: [A])`, or with nodes.

## Consequences

- **Gains:**
  - an extension drives the instrument without its drivers, and without unsafe code;
  - a new call is a new kind of request, and the ABI stays the same;
  - Python gets the same calls with the same checks.
- **Costs:**
  - JSON for each call, which takes microseconds, against milliseconds for a move or a frame;
  - a raw frame is copied twice, once for the workflow and once for a dataset (P2.06a′), as the camera has only a few buffers.
- **To watch:**
  - a Rust workflow that never makes a call can't be cancelled, and blocks the jobs after it until the server restarts;
  - a library built before this phase has a shorter table.

## Alternatives considered

- **One function in the ABI for each call:** checked by the compiler, but each new call changes the ABI, and Python would need its own copy of every check.
- **The drivers themselves, lent to the extension:** nothing would limit what it does, and no cancel would reach it.
- **Rust workflows in a process of their own:** they could be stopped, but frames would need shared memory, and a second way to load extensions. Python's already run that way.
- **A workflow that can add any image to a dataset:** a dataset would no longer be what the camera saw.

## Amendment: P2.06a′, the real instrument

The calls drive the real instrument now, in `tetera-workflows`' `run_workflow`.

1. **The camera is switched at the first frame,** to full resolution at 12 bits. It stays there until the run ends, and is then put back as it was, whatever happened.
2. **A frame is fresh.** Its exposure starts after the stage has been still for the settle, and after the last change of the light or the camera.
3. **A frame is refused** if the stage moved while it was taken.
4. **A cancel is looked for every 50 ms** in each wait, an autofocus's too. A cancelled move stops the stage. Putting the camera back then takes as long as the camera takes to stop.
5. **A recipe for a frame** takes one raw frame, and gives one image and any numbers. Others are refused before the camera is touched.
6. **The camera's settings are for the run only.** The lights stay as the workflow leaves them, and so does the stage.

## Amendment: P2.06b, Python

1. **The same calls, checked by the same code.** The worker sends each call as a message, and waits for the answer. Only the way a frame is handed over differs.
2. **Each run has a worker of its own,** started for it and ended with it. With one worker for both, a run's frame that goes through a recipe of the same extension's nodes would wait for itself for ever, and a live view through those nodes would stop during every run. The cost is the start of a Python process for each run.
3. **A frame comes in shared memory of its own.** It isn't used again for another frame. So an array that the workflow keeps stays as it was, even after the frame is freed.
4. **A frame is freed** at the end of its `with`, by `release()`, or when nothing refers to it. That last is told to the host with the next call, as Python may notice it in the middle of another one.
5. **`Cancelled` isn't an `Exception`.** A workflow's `except Exception` doesn't swallow it.
6. **A worker that dies** fails its own run, and the error has the last lines it printed.
7. **A run has no time limit.** P2.06b′ adds the pings, and stops a run that goes on after a cancel.

## Amendment: P2.06b′, Python workflows looked after

1. **A Python workflow that goes on after a cancel is stopped with its worker,** ten seconds after it. Its job ends as cancelled, and its error says that it was stopped. Only a Rust workflow, which can't be stopped, is still reported as going on.
2. **The grace counts from the cancel,** also while the worker is starting.
3. **A run has no time limit, but its worker must answer pings.** One is sent when the worker has said nothing for five seconds. It has as long to answer as a node's call may take (two minutes by default). Past it, the worker is stopped and the run fails.
4. **A thread in the worker answers the pings,** so a workflow may compute for as long as it likes. Code that holds Python's lock for longer than the limit, or a process that is stuck, doesn't answer.
5. **The server's stop** stops the runs' workers too.
6. **Cost:** a second thread in a run's worker, and one more step for each answer.

## Amendment: P3.02a, reading saved datasets, and compute workflows

1. **Two new calls read a saved dataset.** Each is a JSON message, like every other call, so ABI 1 doesn't change. The extension API becomes 1.1 (ADR-0025's amendment).

   | Call | What it does |
   |---|---|
   | `dataset_info` | Says what a saved dataset holds: its frames' size, Bayer layout and bits, the objective, and where and when each frame was taken |
   | `read_frame` | Lends one of its frames, as it was stored, the way a frame taken is lent |

2. **Without the permission, only the calls that use the microscope are refused.** Decision 3 refused every call. These four need no permission: `dataset_info`, `read_frame`, `progress` and `release`.
3. **A workflow whose extension doesn't ask for `instrument` runs as a compute job.** It runs beside the microscope's jobs, not after them. Its run has no microscope at all: only saved datasets. It never touches the stage or the camera, even at its end.
4. **A frame read counts like a frame taken.** At most eight are lent at once, of both kinds together.
5. **A dataset is read only once it is finished.** One still being written is refused as busy.
6. **A frame read can't be added to a dataset.** Only frames the camera took can be (decision 6).
7. **When a dataset didn't record where a frame was taken,** `dataset_info` gives `null` for its place, and the frame read gives NaN ("not a number") for x, y and z. Never a made-up zero.

## Amendment: P3.02a′, reading saved datasets in Python

1. **Python's `Instrument` has the same two calls,** `dataset_info` and `read_frame`. They go through the same checks on the host as Rust's.
2. **A frame read is a `Frame`,** like a snapped one, and is freed the same ways. It has no `numbers`. Where the dataset didn't record its position, it has NaN for x, y and z, as in Rust.
3. **A Python workflow without the `instrument` permission runs as a compute job,** as a Rust one does. The host needed no change for it.

## Amendment: P3.02b, calibrated frames, and the camera's geometry

1. **A recipe may take the masters.** `snap` and `read_frame` may name a recipe whose inputs are the raw frame, `dark` and `flat`. The host fills `dark` and `flat` from a calibration set, as a batch does:
   - **for a snap,** the set in use when the run started;
   - **for a frame read,** the set that its dataset names.
2. **The dark is the one taken at the frame's exposure and gain,** in its mode and binning, within 2 % of its exposure. If there is none, the call fails, and says what it looked for.
3. **The flat is spread over a full-size frame.** The calibration measures it in the binned live view. Each full-size site takes the flat of its own colour in the binned block that covers it.
4. **The colour comes from the set too.** Each `tetera.colour` node takes the set's white balance and colour matrix.
5. **A recipe with any other input is refused** before the camera is touched. So is one that takes a master the set doesn't have.
6. **A stock recipe, `raw-to-colour`:** the dark, the flat, demosaicking, white balance and the colour matrix, to 8-bit sRGB.
7. **A frame read through a recipe has its numbers,** as a snapped one has.
8. **The geometry says how a frame's pixels lie on the stage.** `state()` and `dataset_info` give it:

   | Field | What it is |
   |---|---|
   | `pixel_size_um` | A pixel's size at the sample |
   | `width`, `height` | A frame's size, in pixels |
   | `angle_deg` | How far the camera's rows are turned from the stage's x axis, counterclockwise |
   | `camera_to_stage` | The 2 × 2 matrix from a pixel's place, counted from the frame's middle, to µm on the stage. It holds the angle and the pixel size |
   | `calibration` | The calibration version it comes from, or `null` if it is nominal |

9. **Where the geometry comes from:**
   - **the calibration in use,** when it measured the camera against the stage;
   - **else the nominal values:** the pixel size from the objective's magnification, and the camera square to the stage.
10. **Each new dataset records the geometry in use,** with the instrument. An older dataset takes it from the calibration version it names, or else it is nominal.


## Amendment: P3.04a, frames written behind, and what a dataset records

1. **A frame added is written behind the run.** `add` queues the frame and returns. A thread of the dataset's own writes it while the stage moves on, as the stock scan's writer does (ADR-0022). Two frames may wait besides the one being written. An `add` past them waits for room.
2. **A write that fails ends the dataset.** It is said at the next `add`, or at `finish`, or as the run's error at its end: "frame 4 of dataset … wasn't written: why". The dataset is then cleared, with the frames written before it, as a scan's is, and no dataset is open.
3. **`finish` waits for every frame queued,** then finishes the dataset. So does the run's end, a cancelled run's too. After a cancel, the run ends once the frames queued are written: up to three writes later.
4. **A frame may be named** when it is added: up to 64 characters, not blank. The dataset's metadata keeps each frame's name, in `names`: `null` for a frame without one, and no `names` at all when no frame has one. `dataset_info` gives each frame's name in `each`.
5. **A dataset may be given its plan,** any JSON, such as a scan's places. It is kept as it was given, in the dataset's metadata, as `plan` beside the instrument and the workflow.
6. **`state` gives the stage's travel,** each axis's least and most, so that a workflow can check every place before it moves. A move beyond it is still refused.
7. **Each is a new field,** so the extension API stays 1.1 (ADR-0025's amendment for P3.02b). Python has the same: `add(frame, name)`, `dataset(…, plan=…)`, `State.travel` and `Place.name`.

- **Gain:** a frame costs the run a copy, not a write. For a frame of the MIChrome 20, an `add` took 21 ms against 406 ms for the store's write (`tetera-api`'s example `workflows`).
- **Costs:**
  - up to three frames in memory, 120 MB at full size, and a thread for each dataset;
  - a write that fails is said one call late, and the frames before it are lost with the dataset;
  - a cancel ends the run up to three writes later than before.
- **Alternative considered: keeping the frames written before a failed write,** as a dataset of fewer frames. A dataset whose writing failed may be short of any frame, and the workflow is told only later. Clearing it is what the stock scan does, and leaves nothing half-made.

## Amendment: P3.05b, autofocus with options

1. **Autofocus may be given options** (`Request::Autofocus(FocusOptions)`), each optional:
   - `around`, a z, µm: the stage goes there first, at the x and y where it is;
   - `range`, how far either side to search, in depths of field: more than 0 and at most 20;
   - `step`, between the coarse search's frames, in depths of field: from 0.1 to the range;
   - `measure`: `brenner`, `laplacian_variance`, `normalised_variance` or `tenengrad` (P1.16b).

   Each option not given is the stock search's own: where the stage is, ±8 by 1, and normalised variance. The fine search covers twice the step or the range, whichever is less, by half the step. Options out of bounds are refused before the stage moves.
2. **What it finds says how sharp it was:** `sharpness`, the search's highest measure, in the measure's own units, beside `z`, or `why` none was found.
3. **`state` gives the depth of field,** `depth_of_field_um`, as autofocus counts it: from the objective's magnification and numerical aperture and the camera's pixel (P1.16b). It is `null` without an objective.
4. **`dataset_info` gives the dataset's plan,** as the workflow that made it gave it (P3.04a), or `null`.
5. **Each is a new field, or an optional one,** so the extension API stays 1.1, and an `autofocus` without options is the stock search, as it was. A host from before P3.05b gives no `sharpness`, `depth_of_field_um` or `plan`; a reader takes their absence as none. Python has the same: `autofocus(around=…, range=…, step=…, measure=…)`, `Focused.sharpness`, `State.depth_of_field_um` and `DatasetAbout.plan`.

- **Gain:** a workflow that tracks the focus, as `ext-zstack`'s tiled stack does, checks it with a short search about its prediction: ±2 depths of field, 14 frames, against the stock search's 26.
- **Costs:** a search narrower than the defocus misses the focus and says so, and so may a short one about the focus: the search calls a peak less than 5 % above its coarse sweep's median flat, and at 20× over a tile of little tissue ±2 depths of field saw 4 %. The workflow chooses its range, and with it that risk; `ext-zstack` follows a short search that finds nothing with the stock one.
- **Alternative considered: a call of its own,** `focus_near`, beside `autofocus`. Two calls that differ only in their defaults are one call with options; an enum of requests that grows a variant for each is harder to keep to 1.1.

## Amendment: P3.09a, binning

1. **The camera call takes `binning`,** a whole factor: the camera's mode whose frame is its whole sensor's, its first mode's, divided by that factor each way, rounded down. The field is the same, in fewer, larger pixels. 1 is the whole sensor, as before, and what a run starts with. A factor the camera has no such mode for is refused before the camera is touched, naming the factors it has. A binned frame is 12-bit, as every run's (decision 1 of P2.06a′).
2. **`state` says what a frame is as binned:** `camera.binning`; the field unchanged; the geometry's pixel, width and height the binned frame's. The depth of field stays as autofocus counts it, from the sensor's own pixel.
3. **A dataset's frames are one size:** its pixel is its frames', and a change of binning while it is open is refused.
4. **The camera is put back at the run's end,** its mode with the rest, as it always was (decision 1 of P2.06a′).
5. **`binning` is an optional field,** which the host leaves out of its answers when it is 1, so an extension built before P3.09a reads them, and the extension API stays 1.1. An extension sends it only when it is given: a host before P3.09a refuses it, as a field it doesn't know, and takes the camera call without it as before. Python has the same: `camera(binning=…)` and `Camera.binning`.

- **Gain:** a pass over a slide at 10× binned 2 × 2 takes a quarter of the pixels a frame, read faster, through recipes that each do a quarter of the work; the overview of P3.09a needs no more.
- **Costs:** the camera's modes are named by their sizes, not their binning, so a mode that crops as well as bins would be taken for a binning; the simulator's don't, and the Tucsen driver (M5) is to be checked against it.
- **Alternative considered: the mode's id,** as the camera's own routes take it. A workflow would need the camera's list of modes, and a different id on each camera; a factor means the same on any.
