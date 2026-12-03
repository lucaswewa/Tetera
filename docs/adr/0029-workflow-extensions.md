# ADR-0029: Workflow extensions

- Status: Accepted
- Date: 2026-12-03
- Phase: P2.06a (P2.06a′ adds the real instrument, P2.06a″ the `workflows` Thing, P2.06b Python)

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
