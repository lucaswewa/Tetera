# tetera-api

Tetera's HTTP interface, L5 (plan §6.2, [ADR-0017](../../docs/adr/0017-control-plane-and-media-plane.md)): the instrument as [teta-wot](https://github.com/lucaswewa/teta-wot) v0.2.0 Things. It is the only crate that depends on teta-wot ([ADR-0004](../../docs/adr/0004-teta-wot-v0-2-0-extended-upstream-first.md)).

- **`Instrument`** is the instrument, assembled from `configs/tetera.toml`'s `[camera]`, `[stage]`, `[simulator]` and `[objectives]` tables (`Devices`, `SimulatorConfig`, `ObjectivesConfig`). It holds each device as its trait, virtual unless its table names another driver (P5.01a, [ADR-0013](../../docs/adr/0013-the-hardware-abstraction-layer.md)'s decision 11):
  - the simulated clock, at real time when a device isn't virtual;
  - the stage, `virtual`;
  - the camera: `virtual`, on the GPU when there is one; `fake`, `tetera-hal`'s moving test pattern; `tucsen` from P5.03;
  - the objective mount;
  - the light, on at the start: the virtual one, or one set by hand beside a camera that isn't virtual;
  - the sample on the stage, while the camera is the simulator's;
  - the frame bus, which the camera's stream goes into, and where previews are made, on the GPU when there is one.

  `load` and `unload` change the sample while the camera runs. `Instrument::new` is the all-virtual one; `Instrument::build` takes the devices. `virtual_camera()`, `virtual_stage()` and `virtual_light()` reach the simulator's own, while they are there.
- **The Things,** each with its Thing Description at `/{thing}/`:

  | Thing | Properties | Actions |
  |---|---|---|
  | `system` | `version`; `platform` (the kernel, the distribution, WSL's version); `compute` (the GPU or the CPU, and the camera's sensor); `memory`; `disks` (the data and scratch roots') | — |
  | `simulation` | `sample` (its seed and section, or `null`), `target` (a calibration target, or `null`), `truths` (what calibration finds) | `load` (`seed`, `thickness`, `folds`, `surface`, `pieces`), `load_target` (`micrometer` or `colour_chart`, at `x` and `y` or under the objective), `unload`, `ground_truth` (`region`, `step`, `nuclei`: the sample's focus, tissue and nuclei, P3.05a′), `inject` (`stage_stall`, `stage_alarm`, `stage_limit`, `camera_stall`), `clear` (the camera's stall; homing clears the stage's). With a camera that isn't the simulator's, only the stage's faults and `clear`: the rest, and `truths`, are refused, saying why (P5.01a) |
  | `camera` | `capabilities`; `config`, and each of its settings: `mode`, `exposure` (ms), `gain`, `bit_depth`, `binning`, `roi`; `pixel_format`; `white_balance`, for the preview; `streaming`, `frames` (delivered and dropped), `last_frame` (its metadata, its times marked where estimated, P5.06a) | `start_streaming`, `stop_streaming`: the stream goes into the frame bus; `balance_for_light`: the white balance for the light as it is now (P4.11a′) |
  | `stage` | `capabilities`; `position` (µm), `state`, `moving`, kept current as it moves, so they can be watched; `speed`, the speed of moves that name none, a setting | `move_to`, `move_by` (each ends when the stage is still, and stops it if cancelled), `jog`, `stop_jog`, `halt`, `home` |
  | `objective` | `catalogue`; `fitted`, by name, written to say which is fitted; `objective`, in full | `remove`, to say none is |
  | `illumination` | `capabilities`; `on`, `intensity` (0 to 1), `colour_temperature` (K) | — |
  | `jobs` | `active`, the jobs queued and running; the `changed` event, each change to a job | `get` (`id`), `list` (`limit`, the newest first), `cancel` (`id`) |
  | `capture` | `last`, the last capture's result: its dataset, the mode switch's times there and back, and the frames a burst lost | `capture` (`project`, `name`, `kind`, and `mode`, `bit_depth`, `exposure_ms` if not the defaults): queued as a hardware job, which it answers with |
  | `autofocus` | `last`, the last search's result: the focus or why there is none, the measure, and the curve | `autofocus` (`measure`, `options`, each optional): queued as a hardware job, which it answers with; a blank field fails it, the stage back where it was |
  | `datasets` | `projects` | `create_project` (`name`), `list` (`project`, the complete datasets, the newest first), `get` (`id`: the dataset, its files, its metadata and its thumbnail's path), `delete` (`id`); `export` (`id`, `format`: `ome_tiff`, `tiff` or `png`, and `frame` for the last two; or `dzi`, with `artifact`, a pyramid of the dataset's, and a `look`, for a zip of Deep Zoom's files, P3.03b): queued as a compute job, which it answers with, its result the file and the path to download it; `import` (`project`, `upload`, `name`): an upload made a dataset of kind `import` (P4.08c), queued as a compute job, its result the dataset's id; `artifacts` (`id`): the dataset's artifacts, each with what made it, what it holds and the paths to download its files (P2.07a) |
  | `calibration` | `sets`, every objective's versions; `current`, the fitted objective's current set; `steps`, the steps a wizard follows, each with what to load first, its action, whether the current set has its part, and the flat's whether its second place is next (P5.04a) | `dark` (`frames`, `configurations`: a lit dark refused, P5.04a), `flat` (`frames`, `defocus`, `places`: `stage`, or `first` and then `second`, the slide moved by hand, P5.04a), `pixel_size` (`distance_um`; or `pitch_um`, a checkerboard's square, the pixel found on it without moves, which beside a stage that doesn't move the slide it needs, P5.04b), `colour` (`measured_um`), each queued as a hardware job making the fitted objective's next version, but the flat's first place by hand, which is kept for its second; `choose` (`objective`, `version`, the newest when not given) |
  | `pipeline` | `catalogue`, every node's descriptor; `recipes`, Tetera's own, read only, then those saved, each with its summary | `get_recipe` (`name`), `check` (`recipe`: its problems, none for one that runs), `save_recipe` (`recipe`, under its name, refused with its problems or under a stock name), `delete_recipe` (`name`); `run` (`dataset`, `recipe` by name, and `tile`, 1,024 × 1,024 when not given, or `whole`; `frames`; `colour`): checked, then queued as a compute job, which it answers with; `results` (`dataset`: each result, its output and its provenance) |
  | `status` | `status`, each subsystem's health with its reasons, `camera`, `stage`, `gpu`, `disks`, `jobs`, `wsl` and `extensions`, and the roll-up, the worst: `ok`, `degraded` or `fault`, read each second; the `changed` event, each time a level changes | — |
  | `logs` | `ring` (its capacity, the records it holds and has dropped, the newest's number); `filter`, the log filter in force; `files`, the log's files, the current one first, each with its size and time; the `record` event, each new record as it comes, the live tail | `search` (`level` and above, `target` or a module inside it, `since`, `until`, `text` in the message or a field whatever its case, `limit`, 200 when not given): the newest records that match, oldest first |
  | `settings` | `settings`, what `settings.toml` keeps, where, and what is in force: the log filter and the configuration's, the data and scratch roots, and each change that waits for a restart, with its reason: a root, or an extension's change | `set_log_filter` (`filter`, as `RUST_LOG` takes it: in force at once, and kept; `null` or left out for the configuration's; one that isn't a filter refused); `set_roots` (`data`, `scratch`, absolute, or `null` for the configuration's, a root left out left as it is: kept for the next start); the event `changed`, the settings after each change |
  | `power` | `actions`: each action, what it does and the commands it runs; whether the server makes every request a dry run; and how long a request waits for its confirmation, 30 s | `request` (`action`: `restart_service`, `restart_wsl`, `reboot` or `shutdown`; `dry_run`): its token, its commands and when it expires; `confirm` (`token`, within 30 s, once): runs the commands, or for a dry run logs them, and answers with each one's output |
  | `extensions` | `installed`: each extension as the next start will find it, its state (version, SHA-256, enabled, removal asked), what its manifest says, and what the next start will do with it; `plan`: this start's, each extension's version and whether it loads, is disabled, was removed or failed, and why; `pending`: each extension whose next start differs from this one's; `panels`: the loaded extensions' panels, each with its form, its buttons, what it shows and its picture's path (P2.07b) | `act` (`extension`, `panel`, `action`, `values`, `dataset`): a press of a panel's button, answered with its job (P2.07b′). `enable`, `disable`, `remove` (`id`), each from the next start: its state. `POST /extensions/packages` takes a package's bytes (ADR-0025) |
  | `workflows` | `catalogue`: the loaded extensions' workflows, each with what it does, its parameters' schema and its extension (ADR-0029) | `run` (`workflow`, `parameters`): queued as a job, which it answers with. It is a hardware job if the workflow's extension asks for the `instrument`, and a compute job if not (P3.02a). Bad parameters are refused at once |
  | `preview` | `defaults`, what a client's preview starts from (the viewport, region, quality and rate), a setting; `sessions`, the previews open; `statistics`, the live statistics of the camera's latest frame, up to 10 a second | —; its `stream` is the live preview's WebSocket |

  teta-wot takes a `null` body as a missing one, as FastAPI does, so a property can't be written to `null`: an action does that, as `remove` does for the objective.
- **`error`** maps Tetera's errors to teta-wot's.
  - **An action:** an anticipated failure ends its invocation as `error`, with a message led by its kind, such as `invalid_argument: …`. A cancellation ends it `cancelled`.
  - **A property:** a value a device refuses is a 422; anything else is a 500.
- **`media`** has Tetera's own routes, merged in front of the Things' (ADR-0017):
  - `/api/v1/preview/mjpeg`, the preview as MJPEG, for an `<img>` or any tool that plays it, a session for each viewer: `?width=&height=&quality=&max_rate=&recipe=`, the rest from `preview/defaults`;
  - `/live-view`, a plain page: the live image over the stream, its rate and its time from exposure to paint, a histogram, the camera's start and stop, and buttons that jog the stage;
  - `/api/v1/datasets/{id}/thumbnail.jpg`, a dataset's thumbnail: a 404 for one that isn't there, a 409 for one being written;
  - `/api/v1/datasets/{id}/files/{path}`, a dataset's file, its exports among them, streamed to download: only a file its files list, or one in an OME-Zarr folder they list, a 404 otherwise;
  - `/api/v1/logs/files/{name}`, one of the log's files, streamed to download: only one `logs/files` lists, a 404 otherwise.
- **`zoom`** (P3.03a, [ADR-0032](../../docs/adr/0032-deep-zoom-serving.md)): any pyramid in Deep Zoom's format, found by its artifact's ID alone. `/api/v1/zoom/{artifact}/image.dzi` is its DZI file, and `…/image_files/{level}/{col}_{row}.jpg` its tiles: 256 pixels square, no overlap, JPEG at quality 85. Deep Zoom's levels go down to a pixel; those the pyramid lacks are made by averaging, as the store makes its levels. `?black=&white=&gamma=` is the look, for 16-bit and float pyramids above all. A path that isn't one, a tile past the edge, or an artifact that isn't a finished pyramid is a 404; a look that isn't one is a 400. What is read is kept (P3.03a′): decoded blocks of 512 in memory, 256 MiB by default, and tiles as files in the scratch root's `zoom`, 2 GiB by default, emptied at the start; both limits are in `Options::zoom`, and the least lately used go first. Each answer's `Server-Timing` says how long it took and where the tile came from: `kept`, `chunk` (cut from a block in memory), or `read`. `datasets/export` with the format `dzi` writes a pyramid as Deep Zoom's files (P3.03b): a zip of `image.dzi` and every tile, the same bytes as served; `ext-deepzoom`'s workflow `zoom.pyramid` makes a pyramid of any frame. Since P4.08b ([ADR-0042](../../docs/adr/0042-the-viewers.md)):
  - **Any frame of any dataset** is served too, at `/api/v1/datasets/{id}/frames/{n}/image.dzi` and its tiles, `n` from 0. It is developed when first asked for, by `tetera-workflows`' `develop`, on the CPU, and kept with its levels in the scratch root's `frames-developed`, 2 GiB by default (`ZoomLimits::frames`), the least lately used dropped first, emptied at the start. One frame is developed at a time: the tiles asked for meanwhile wait for it, and a request given up while it waits never develops its frame.
  - **An image artifact** is served as a pyramid of one level.
  - **Its labels,** `labels.dzi` and `labels_files/{level}/{col}_{row}.png` beside an image's, each label in a colour of its own and nothing where there is none, in PNG with alpha; halved by taking a pixel of each four, never averaged.
- **`uploads`** (P4.08c, [ADR-0043](../../docs/adr/0043-uploads-and-import.md)): `POST /api/v1/uploads?name=…` takes a file as its body, so that a page can follow its progress, and stages it in the scratch root's `uploads` under an id the server gives: 201 with its id, its name and its bytes.
  - **Its limits,** in `Options::uploads`: 4 GiB, a 413 past it, at once when the length is said; and a 507 when it would leave the scratch disk less free than its reserve, 10 GiB, where the status calls it low.
  - **Its name,** the file's, is checked as Windows would take it, a 422 otherwise: no folder, nothing Windows refuses in a name, and none of its devices' names. It is said, not used for the file.
  - **Cut short,** by a body that breaks off or a client that goes, it leaves nothing.
  - **Staged,** it is used up by `datasets.import`, its file removed when the import's job ends, however it ends; or removed a day after it came, when the next upload or import comes. A restart forgets them all.
  - **What import reads** (`tetera-store`'s `import`): PNG, TIFF and JPEG, told apart by their first bytes, grey or RGB, 8 or 16 bits, how opaque each pixel is left out; a TIFF's pages as frames, in either byte order, Deflate's or not, with the predictor or not. The pixels' size is the file's, from PNG's `pHYs` or TIFF's resolution, else 1 µm, and the dataset's `instrument.import` says whether it was known.
- **`volume`** (P3.07a′, [ADR-0033](../../docs/adr/0033-volumes-on-the-media-plane.md)): any volume, found by its artifact's ID alone, as slices and boxes of voxels that VTK.js can draw. `/api/v1/volume/{artifact}/meta` is its levels, each its size and scale, its channels, its samples' type and its voxel's size, in JSON. `…/slice?axis=&at=&level=` is a slice along `x`, `y` or `z`, `at` in the level's voxels, of level 0 by default. `…/brick?x=&y=&z=&w=&h=&d=&voxels=` is a box in the finest level's voxels, its corner 0 and its sides to the far side by default, cut at the volume's edge, at the finest level that holds it in `voxels` or fewer: 256³ by default, 512³ at most. Each is a 64-byte header, `volume::Header`, then the voxels, x first, then y, then z, a voxel's channels together: in 8 bits through the look, `black`, `white` and `gamma` as deep zoom's, or with `raw=true` the volume's own samples, little-endian. The planes are read in parallel, each into its place in the answer. What isn't a finished volume is a 404; a query that isn't one, a slice or box not in the volume, or a box no level holds in so few voxels, a 400.
- **`extensions`** (P2.01c, [ADR-0025](../../docs/adr/0025-extension-packages.md)): the `extensions` Thing over `tetera-ext`'s installed extensions, opened from the data root's `extensions/` when the server is built, and `POST /extensions/packages`:
  - **the upload** streams the body into the incoming folder, refusing it past `Options::upload_limit` (2 GiB) with a 413, then installs it for the next start: 200 with its id, version, SHA-256 and whether it changed anything;
  - **a refused package** is a 422 with why, led by its guard's words; a version still in use until the next start is a 409; each answer's body is JSON, `kind` and `error`;
  - **each change takes effect at the next start** (Q55): `power`'s `restart_service`;
  - **the GPU** (P2.03b): the extensions with the `gpu` permission are lent the GPU the previews have, with a VRAM budget of their own, `Options::extensions_vram_mib` (1,024 MiB since P3.06b, for a full frame's depth map), reserved from the GPU's budgets at the instrument's first server and kept for its next. Without a GPU, none is lent, and the log says why.
- **`workflows`** (P2.06a″, [ADR-0029](../../docs/adr/0029-workflow-extensions.md)) runs an extension's workflow as a hardware job, through `tetera-workflows`' `run_workflow`. The frames it adds to a dataset are written behind the run, and may be named; the dataset keeps the plan it is given (P3.04a). A workflow whose extension doesn't ask for the `instrument` runs as a compute job instead, through `run_compute` (P3.02a): it reads saved datasets only, so it doesn't wait for the microscope. Either kind gets the calibration sets, for recipes that take `dark` and `flat`; a run on the instrument also gets the set in use as it starts (P3.02b). A run that goes on after it is cancelled is reported in its job's log, after `Options::workflow_grace` (10 s); a Python one is stopped then, and its job's error says so.
- **`power`** (P1.20c, [ADR-0024](../../docs/adr/0024-power-actions-under-wsl2.md)): the four actions' commands, from `PowerOptions`, the server's `[power]`: `systemctl restart --no-block tetera.service`; `schtasks.exe /Run /TN "Tetera restart WSL"`, a Windows task that restarts WSL; and `shutdown.exe /r` or `/s`, 5 s later. The Windows programs run through WSL's interop. Each is confirmed in two steps, a request and its token given back within 30 s, once. Each step is logged: a request at `info`, a command at `warn` before it runs, a dry run's at `info`, a failure at `error`. A dry run runs nothing. A server `build` makes has `Refuse` as its runner, which refuses every command: only `tetera-server` acts, with `Spawn`.
- **`settings`** (P1.20b) reads and writes `settings.toml`, in the settings folder beside the Things' own settings: TOML with a `version`, now 1, `[data]`'s `root` and `scratch` and `[log]`'s `filter`. An older file, version 0's flat `data_root`, `scratch_root` and `log_filter`, is migrated and written back, the old one kept as `settings.toml.v0`; one from a newer Tetera is refused. The display defaults are the preview's `defaults`, a setting teta-wot keeps in the same folder.
- **A device's state** (P4.11a): the objective fitted, the light, and the camera's configuration, as a person last set them through their Things, are kept in each Thing's folder there, `kept.json`, and put back once its device has started. What a job sets for itself isn't kept; a state the device no longer takes is logged and left.
- **`jobs`** is the `jobs` Thing over the job service (`tetera-jobs`, ADR-0020), and `JobsOptions`, the server's `[jobs]`.
- **`autofocus`** runs `tetera-workflows`' autofocus as a hardware job, its curve logged, and the stream started through the `camera` Thing's sink if it wasn't running.
- **`pipeline`** (P1.19b) keeps saved recipes in `tetera.db` (`tetera-store`'s `Recipes`) and runs `tetera-workflows`' batch as a compute job, on the GPU the previews have, with the instrument's calibration sets: checked at once, so what the batch would refuse is refused before a job is queued, and asking the job service's budget what the plan needs. Its step is the job's progress and cancel check.
- **`capture`** runs `tetera-workflows`' capture as a hardware job. Its step is the job's progress and cancel check, and the live view restarts through the `camera` Thing's sink, so `camera/frames` goes on counting.
- **`server::build`** puts the Things on a teta-wot server, with its services: the instrument, the data roots, the job service, the dataset store, the calibration sets and the saved recipes. `build_with` takes the job service's options, and `build_from` takes `Options`: those, the process's logs, which the `logs` Thing serves and the `settings` Thing's filter changes, and the power actions. `Options::default()` has a ring of the server's own for the logs, and power actions that refuse to act. The jobs' history and the datasets' index share the data root's `tetera.db`, and the compute jobs share the GPU's budgets with the camera. `Service::serve` serves them until a shutdown signal, then stops gracefully. The OpenAPI document is at `/openapi.json` and the interactive docs at `/docs`.

## How to try it

Run the server (`tetera-server`'s README), then:

```bash
curl http://127.0.0.1:8310/system/              # system's Thing Description
curl http://127.0.0.1:8310/system/platform      # {"os":"linux","kernel":"…-microsoft-standard-WSL2",…}
curl http://127.0.0.1:8310/system/compute       # the GPU, or the CPU and why
curl http://127.0.0.1:8310/system/disks
curl http://127.0.0.1:8310/simulation/sample    # {"seed":7,"thickness":4.0,"folds":false}
curl -X POST -H 'Content-Type: application/json' -d '{"seed": 8}' http://127.0.0.1:8310/simulation/load
curl -X POST http://127.0.0.1:8310/simulation/unload
curl -X POST -H 'Content-Type: application/json' -d '{"imperfection": "stage_alarm"}' http://127.0.0.1:8310/simulation/inject
curl -X POST -H 'Content-Type: application/json' -d '{"kind": "micrometer"}' http://127.0.0.1:8310/simulation/load_target
curl http://127.0.0.1:8310/simulation/truths      # the true pixel at each objective, the camera's angle, the sensor's
curl -X POST -H 'Content-Type: application/json' -d '{"region": {"x": [1900, 2100], "y": [1950, 2050]}, "step": 50}' http://127.0.0.1:8310/simulation/ground_truth
```

An action's `POST` answers `201 Created` at once, with its invocation's URL in `Location`; `curl` that URL to follow it to `completed`.

The devices:

```bash
curl http://127.0.0.1:8310/camera/config
curl -X PUT -H 'Content-Type: application/json' -d '20' http://127.0.0.1:8310/camera/exposure   # 20 ms
curl -X PUT -H 'Content-Type: application/json' -d '2' http://127.0.0.1:8310/camera/mode        # binned 3 × 3
curl -X POST http://127.0.0.1:8310/camera/start_streaming
curl http://127.0.0.1:8310/camera/frames                       # {"delivered":…,"dropped":0}
curl http://127.0.0.1:8310/camera/last_frame                   # its number, times, where the stage was
curl -X POST http://127.0.0.1:8310/camera/stop_streaming

curl http://127.0.0.1:8310/objective/catalogue
curl -X PUT -H 'Content-Type: application/json' -d '"50x"' http://127.0.0.1:8310/objective/fitted

curl -X PUT -H 'Content-Type: application/json' -d '0.5' http://127.0.0.1:8310/illumination/intensity
curl -X PUT -H 'Content-Type: application/json' -d '5000' http://127.0.0.1:8310/illumination/colour_temperature
```

A move, and its time: 10 mm along x at 20 mm/s takes 0.6 s, with 0.1 s each to speed up and slow down at 200 mm/s²:

```bash
curl http://127.0.0.1:8310/stage/position                      # {"x":2000.0,"y":2000.0,"z":1002.0}
href=$(curl -s -X POST -H 'Content-Type: application/json' \
  -d '{"x": 12000, "y": 2000, "z": 1002, "speed": 20000}' \
  http://127.0.0.1:8310/stage/move_to | python3 -c 'import json,sys; print(json.load(sys.stdin)["href"])')
sleep 1; curl -s $href                                          # "status":"completed", and its times
curl -N http://127.0.0.1:8310/stage/position -H 'Accept: text/event-stream'   # watch it, in another shell
```

The invocation's `timeStarted` and `timeCompleted` are about 0.6 s apart, plus up to 25 ms for the stage's next report. Over WebSocket, `/stage/ws` with `{"messageType": "addPropertyObservation", "data": {"position": true}}` sends the position as it changes.

## The preview stream

`ws://127.0.0.1:8310/preview/stream` is a WebSocket of frames ([ADR-0019](../../docs/adr/0019-the-preview-protocol.md)). Each binary message is a frame: a 112-byte header, little-endian, then a JPEG. The header carries:

- the frame's sequence number;
- its exposure's start and end on the instrument's clock, and its end in UTC;
- when it was sent, in UTC;
- the image's size, its quality, and whether a slow link lowered it;
- the last acknowledged frame's latency: from its exposure's end to its acknowledgement, on the server's clock;
- the camera's frame's size and the region the preview was made from (P4.05b);
- how the frame was steadied against the microscope's vibration (P5.06c): off, learning, steady, straight or passed through, and the vibration's amplitude in frame pixels and its frequency.

The client sends its whole state as JSON text, `{"width", "height", "roi", "quality", "max_rate", "ack", "recipe", "steady"}`, when it changes and once it has painted each frame. `recipe` names a recipe of the preview's own, run on each image before it is encoded: one 8-bit image in, one out, a stock or a saved recipe (P2.03a):

- a field left out takes `preview/defaults`;
- `ack` is the last frame painted, by its sequence number, and no more than two frames go unacknowledged;
- a state no preview can take is answered with `{"error": …}` and changes nothing.

When the window holds previews back for more than half of a second, the link steps down: the quality capped at 60, then 40, then the viewport scaled to 0.75 and 0.5. It steps back up after two quick seconds.

```bash
cargo run --release -p tetera-api --features cuda --example preview-stream
```

It serves the virtual instrument on a loopback port, streams the camera in its binned live mode, and connects two clients: a quick one, and one that takes 200 ms over each frame. On this PC the quick one gets the camera's 51 frames a second, 34 ms from each frame's exposure to its receipt. The slow one gets five a second, its link down to quality 40. `-- --smoke` runs a small sensor on the CPU.

```bash
TETERA_TUCSEN=1 cargo run --release -p tetera-api --features cuda --example camera-budgets
```

The same on the real camera, with its recorder (P5.06a): the MIChrome 20 beside the virtual stage, opened once. First the recorder, in mode 0 at 8 bits for 10 minutes, every frame onto the scratch disk, each segment of its log deleted once the next is begun, and the driver's drops counted by their reason; then the server on a loopback port, and in modes 0 and 1 a client that acknowledges each frame at once. Each part says what it kept or got against what the camera made, and the preview the time from each frame's exposure end, which the driver estimates from its arrival (`last_frame`'s `times_estimated`), to its receipt, and that less the readout. On this PC's link, about 140 MB/s, the recorder kept all 4,242 frames of the 10 minutes, 7.1 a second, writing 141 MB/s, a byte a sample; mode 0's preview took 214 ms at the 95th percentile, 141 of them the readout, and mode 1's 57 ms. `cargo xtask perf --camera` reads its lines. Last, three pages at once in mode 0 (P5.06b), asking every frame, three a second and one: each page's share of what it asked, or of the camera's rate if less, each session's ISP, and the frames copied to the GPU once for all three. All three kept their rates, each frame copied once and taken again by the others. `-- --smoke` records for 20 s and previews each mode, and the three pages, for 5 s; without `TETERA_TUCSEN=1` it opens no camera.

On the GPU, the camera's frames come from pinned memory, and each frame is copied to the GPU once, straight from its buffer, for every session on the instrument: `preview::Uploads`, which the server's sessions share (ADR-0019, as amended in P5.06b). Each session still runs its own ISP for its own viewport.

### Steadied against the vibration

The microscope's table carries a 50 Hz vibration, and the camera's rolling shutter reads each row where the vibration has it then: each frame is rippled, and the ripple moves from frame to frame. Each session's preview is steadied after its recipe and before it is encoded, unless its state says `"steady": false` (P5.06c, [`tetera_imaging::steady`](../tetera-imaging/src/steady.rs)). The first frame is the reference. Each frame's bands are registered against the reference's, and from them the vibration's frequency is found. Each frame's rows are then moved back to match the reference, and, once the reference's own ripple is known from the frames' phasors, moved back to be straight. A blank field, or a stage that moves, passes through, and the steadier starts again.

```bash
cargo run --release -p tetera-api --features cuda --example steady
```

It serves the virtual instrument, its camera vibrating as the real one does, `[simulator.vibration]` in `configs/tetera.toml`, and moves the stage to a field that is all tissue. In the binned live mode and then in mode 0, two pages take the preview at once, one steadied and one not. Each decodes every frame and registers three strips of it, top, middle and bottom, against the frame before: what the page would show shaking. On this PC, the whole sensor rendered on the GPU and the previews 1600 × 1067: in the live mode, 2.52 × 1.47 frame pixels at 50 Hz, the steadied page's frames were straight from the 10th, 0.21 s in, and moved 0.01 px from frame to frame against the raw page's 0.58 × 0.34; the steadier measured 2.50 × 1.50 px at 50.00 Hz and took 7.4 ms a frame. In mode 0, 5.03 × 2.93 px, straight after 1.4 s, 0.01 px against 0.98 × 0.54, measured 5.02 × 2.96 px at 49.93 Hz, in 8.5 ms. `cargo xtask perf` can read its `perf:` lines. `-- --smoke` runs a small sensor on the CPU for 3 s and 5 s, and fails unless each mode is straight and its shake under a fifth of the raw. With `TETERA_TUCSEN=1`, `-- --camera` runs the two pages on the MIChrome 20 instead, at 1 ms, whatever is under it, the vibration the real one: on 2026-12-21, a checkerboard under it, the steadied page's frames moved 0.10 × 0.15 px in the live mode against the raw page's 0.99 × 1.08, straight after 0.26 s, the vibration 1.66 × 1.77 frame pixels at 48.7 Hz, in 8.6 ms a frame. In mode 0 the camera's 7.2 frames a second held the vibration within 0.05 of a cycle of locked, so neither page's frames moved past the measure's floor, 0.11 × 0.17 px; straight after 1.3 s, 3.59 × 3.90 px at 49.6 Hz, in 9.6 ms. The measure sees what moves from frame to frame, not a ripple that stays.

## Captures and datasets

A burst of 20 full frames into a new project, followed as a job:

```bash
curl -X POST -H 'Content-Type: application/json' -d '{"name": "Tonsil 3"}' http://127.0.0.1:8310/datasets/create_project
curl -X POST http://127.0.0.1:8310/camera/start_streaming
curl -X POST -H 'Content-Type: application/json' \
  -d '{"project": "Tonsil 3", "name": "a burst", "kind": {"kind": "burst", "count": 20}}' \
  http://127.0.0.1:8310/capture/capture                        # its invocation, whose output is the job
curl -N http://127.0.0.1:8310/jobs/changed -H 'Accept: text/event-stream'   # the job as it goes
curl http://127.0.0.1:8310/capture/last                         # the dataset, and the switches' times
```

`{"kind": "single"}` takes one frame, and `{"kind": "series", "count": 10, "interval_ms": 1000}` ten, a second apart. `jobs/cancel` with the job's `id` stops a capture and leaves nothing behind. `datasets/list` with `{"project": "Tonsil 3"}` lists the datasets, `datasets/get` with a dataset's `id` says what one holds, `datasets/frames` gives what is recorded of each of its frames, a page at a time, and its thumbnail is at `/api/v1/datasets/{id}/thumbnail.jpg`.

`datasets/changed` is an event for each project or dataset made, renamed or deleted, and for each file added to a dataset. `datasets/rename` gives a dataset a name, and `datasets/rename_project` a project, its folder with it: that one is busy while a job runs or waits. `datasets/delete_project` deletes a project with everything in it.

```bash
cargo run --release -p tetera-api --features cuda --example capture
```

It serves the virtual instrument on a loopback port, streams the camera in its binned live mode, and takes a burst of 20 full frames into a new project. It prints the job as it goes, the dataset as `datasets/get` has it, its tree on disk, and its frames read back. `-- --smoke` takes 5 frames of a tiny sensor on the CPU, and `-- --keep` keeps the data root.

### Straightened against the vibration

With `"straighten": true`, a capture's frames have their rows moved back from where the microscope's vibration put them (P5.06d, [ADR-0047](../../docs/adr/0047-captures-straightened.md)). The frames as they came go into a second dataset beside it, `<name> (raw)`:

```bash
curl -X POST -H 'Content-Type: application/json' \
  -d '{"project": "Tonsil 3", "name": "a burst", "kind": {"kind": "burst", "count": 20}, "straighten": true}' \
  http://127.0.0.1:8310/capture/capture
```

The job's log and result say how many frames were straightened, and how many left as they came. `datasets/get` gives the raw's id, in `metadata.raw`, and `datasets/frames` what was done with each frame, in `meta.straightened`: the vibration's frequency and its sine along x and y, or why it was left. `scan/scan` and `scan/preview` take `straighten` too, each tile a frame or two longer.

```bash
cargo run --release -p tetera-api --features cuda --example straighten
```

It serves the virtual instrument, its camera vibrating as the real one does, and takes a burst of 24 frames and a scan of 4 tiles, both straightened. It prints each frame's ripple as its metadata has it, how much of it is left against what the camera was given, and how far strips of the burst's frames move in the raw and in the straightened. On this PC, the whole sensor rendered on the GPU: 0.9 % of the ripple left in the burst and 0.7 % in the scan. `-- --smoke` takes 12 frames and the scan with a small sensor on the CPU, about 10 % and 4 % left. `TETERA_TUCSEN=1` and `-- --camera` run it on the MIChrome 20, the scan's stage a virtual one, so its nine planes are of one field.

## Autofocus

```bash
curl -X POST -H 'Content-Type: application/json' -d '{}' http://127.0.0.1:8310/autofocus/autofocus
curl -X POST -H 'Content-Type: application/json' -d '{"measure": "tenengrad"}' http://127.0.0.1:8310/autofocus/autofocus
curl http://127.0.0.1:8310/autofocus/last          # the focus, and the curve
```

```bash
cargo run --release -p tetera-api --features cuda --example autofocus
```

It starts the virtual instrument's live stream, then focuses 100 times at 5× and 100 at 50× from random starts within ±6 depths of field of the section's middle, the simulator's true focus, and prints each set's errors. Then it times a search at 10×, and focuses on a blank field, which finds none and leaves the stage where it was. `-- --compare` runs the other three measures too, and `-- --smoke` a single start on a tiny sensor on the CPU.

## Scans

A 3 × 3 snake at the objective fitted, planned, then scanned stop and go as a job, paused and resumed:

```bash
curl -X POST -H 'Content-Type: application/json' \
  -d '{"pattern": {"kind": "snake", "x0": 2000, "y0": 2000, "x1": 4500, "y1": 3700, "overlap": 0.1}}' \
  http://127.0.0.1:8310/scan/preview                            # the plan: positions, grid, estimated time
curl -X POST -H 'Content-Type: application/json' \
  -d '{"project": "Tonsil 3", "name": "a snake", "pattern": {"kind": "snake", "x0": 2000, "y0": 2000, "x1": 4500, "y1": 3700, "overlap": 0.1}}' \
  http://127.0.0.1:8310/scan/scan                              # its invocation, whose output is the job
curl -N http://127.0.0.1:8310/scan/progress -H 'Accept: text/event-stream'   # each tile as it goes, its place in the plan in `tile`
curl -X POST http://127.0.0.1:8310/scan/pause                   # held at its next tile
curl -X POST http://127.0.0.1:8310/scan/resume
curl http://127.0.0.1:8310/scan/last                            # the dataset, each tile's positions, the time
```

`{"kind": "z_around", "planes": 21, "step": 1.0}` scans 21 planes around the current z into a z-stack, and `{"kind": "z_range", "from": 990, "to": 1010, "step": 0.5}` a range. `autofocus` takes `{"at": "first"}` or `{"at": "every", "tiles": 5}`; `straighten` straightens its tiles, as a capture's frames; `settle_ms`, `exposure_ms` and `write_mb_s` change the settle, the exposure and the disk's throughput the estimate assumes. `scan/running` says how far the running scan has got, and `jobs/cancel` stops it, keeping the tiles taken.

```bash
cargo run --release -p tetera-api --features cuda --example scan
```

It plans a 5 × 5 snake of full-resolution tiles at 10× on the virtual instrument, prints the plan and its estimated time, scans it stop and go, and prints the time taken against the estimate and each tile's recorded position against the plan and the simulator's truth. Then a 21-plane z-scan, read back as one 3D array; and a 3 × 3 snake through the `scan` Thing on a loopback port, the live view streaming, paused at its fourth tile past the camera's 2 s stall and resumed. Paused, it prints the status's camera: OK, "held by `scan`", as a hardware job's silence is the job's (P2.00). `-- --smoke` does the same, smaller, with a tiny sensor on the CPU.

## Calibration targets

```bash
cargo run --release -p tetera-api --features cuda --example calibration-targets
```

It puts each calibration target under the 10× objective on the virtual instrument, against the simulator's truths (`[simulator.truths]` in `configs/tetera.toml`): a stage micrometer's lines, their period and angle measured along two rows of a full frame, and the pixel and the rotation they give; the colour chart's patches as the camera sees them, white-balanced on its brightest grey, greyed by the sensor's crosstalk; and 16 dark frames, each pixel's mean against its fixed pattern, and the hot pixels found. The calibration routines that use them come in P1.18b. `-- --smoke` takes a tiny sensor on the CPU.

```bash
cargo run --release -p tetera-api --features cuda --example calibrate
```

It runs every calibration routine (P1.18b) at 10× on the virtual instrument, against the simulator's truths: the master darks, each mode at its deepest bits, their offset from the black level, and the hot pixels they find; a dark with a light set by hand left on, refused (P5.04a); the master flat on the blank field at two places the stage moves the slide between, the share of sites that moved, and the field's evenness with it and without; the pixel and the camera's rotation on the H&E section, focused by Brenner's gradient; and white balance and the CCM on the colour chart, with ΔE00 over its patches. `-- --smoke` takes a small sensor on the CPU.

```bash
cargo run --release -p tetera-api --features cuda --example checkerboard
```

It finds the pixel's size on the simulator's checkerboard of 10 µm squares (P5.04b), under each objective from one frame and no moves, against the simulator's true pixel and the nominal, the camera mounted at 0.6° and then at 30°: each within 0.2 % of the truth or it fails, and the board's angle against the sensor's rows. Then the refusals: the blank field, saturated at the default exposure, and the board 300 µm out of focus. `-- --smoke` takes a small sensor on the CPU, on which the board's squares at 20× and 50× are too few for the field, and refused.

```bash
cargo run --release -p tetera-api --features cuda --example checkpoint-c
cargo run --release -p tetera-api --example checkpoint-c -- --url 127.0.0.1:8310
```

Checkpoint C's demo (P1.18c), over HTTP as a client would: 10× calibrated through the `calibration` Thing, the live preview before and after, autofocus, and a 5 × 5 scan whose dataset's pixel is the calibrated one. On its own it serves itself on the GPU; with `--url`, it drives a running Tetera, the installed service, and changes it as a user would. The fitted objective's current calibration set is taken without being asked: by the live preview, its dark, flat and colour; and by captures and scans, its pixel, their metadata naming its version. `-- --smoke` takes a small sensor on the CPU.

## Batches

```bash
cargo run --release -p tetera-api --features cuda --example batch
```

Batches (P1.19a and P1.19b) on the virtual instrument at 10×: the master darks and the colour on the chart make 10×'s calibration set, then a 5 × 5 scan of H&E names it. Then, over HTTP on a loopback port, a recipe saved through the `pipeline` Thing from [`recipes/denoise-and-colour.json`](../tetera-pipeline/recipes/denoise-and-colour.json), its bilateral filter a little stronger, runs over the scan's dataset as compute jobs, given the set's dark, white balance and CCM: whole frames, then tiles of 1,024, checked the same sample for sample, then again, reused; and the scan's results as `pipeline/results` lists them. Last, the result is exported through the `datasets` Thing as an OME-TIFF and its first frame as a TIFF and a PNG, each downloaded and read back, into `target/batch/`: `result.ome.tif` opens in Fiji. It prints the provenance and where the result is, and writes its first frame to `target/batch/first.jpg`. `-- --smoke` takes a small sensor on the CPU and a 2 × 2 scan.

## Artifacts

```bash
cargo run --release -p tetera-api --example artifacts
```

It keeps one artifact of each kind with a dataset: a table, annotations, an image, a pyramid, a volume and a report (P2.07a). A wrong table is refused. Then it lists them through `datasets/artifacts`, and downloads the table. Last, it installs the test extension, whose node makes three more in a batch; they are kept with the batch's result (P2.07a′).

`-- --python` also runs a Python node, `ext-py-regions`'s (P2.07a″). It finds the frame's two bright cells, and makes a table, boxes, a mask and a report of them. It needs uv, and the network the first time.

`-- --smoke` does the same on a tiny sensor, without the GPU, and runs Python only with `TETERA_PYTHON=1`.

## Panels

```bash
cargo run --release -p tetera-api --example panels
```

An extension's panel, and a press of its button (P2.07b, P2.07b′), over HTTP on a loopback port. The extension is [`ext-regions`](../../extensions/samples/rust/ext-regions/README.md).

1. A package whose panel runs another extension's node is refused with a 422 and why.
2. The sample as it is gets installed. After a restart, `extensions/panels` gives its panel: its tab, form, buttons and results.
3. The panel's picture is downloaded.
4. The button is pressed with a wrong value, and refused.
5. It is pressed with good values, over a frame with two bright boxes. It prints the `curl` command that does the same.
6. When the job ends, the table and the outlines are downloaded, as the panel shows them.

`-- --smoke` does the same on a tiny sensor, without the GPU.

## The system

```bash
cargo run --release -p tetera-api --features cuda --example system
```

The instrument's health (P1.20a), over HTTP on a loopback port: each subsystem's and the roll-up, as the `status` Thing reads them. The camera streams, then its stream stalls: the camera and the roll-up become a fault, said by a `changed` event, then give frames again once cleared. The stage goes into alarm until it is homed. The rules, at their thresholds: a camera streaming without a frame for 2 s is a fault, and one dropping more than a tenth of its frames degraded, unless a hardware job holds it (a capture, a scan, autofocus, a calibration), whose own time-outs judge its silence (P2.00); a stage in alarm or unread, a fault; the GPU on the CPU though asked for, degraded, from 85 °C degraded and from 95 °C a fault, its memory nearly full degraded; a disk below 10 GiB or a twentieth free degraded, below 1 GiB or a hundredth a fault; a job failed in the last hour, or without progress for ten minutes, degraded; WSL's wall clock drifted past a second from Tetera's, or its memory below a tenth, degraded, below a thirtieth a fault; an extension that failed to load at this start, degraded (P2.01c).

Then the logs and the settings (P1.20b), the process's logging installed, its files in the data root's `logs`: the tail of `/logs/record` as server-sent events, while `settings/set_log_filter` changes the filter at once, so a record at `debug` comes through; a search for `status` at `info` and above; the log's files listed, one downloaded. The server is stopped and started again on the same roots: the filter kept is in force from the start.

Then power (P1.20c): the four actions and their commands; a dry-run reboot requested, then confirmed with its token, and the log's record of what it would have run; the token refused a second time; and a real reboot, confirmed, refused by the example's server, which acts on no power. `-- --smoke` takes a tiny sensor on the CPU.

## Extensions

```bash
cargo run --release -p tetera-api --example extensions
```

The `extensions` Thing (P2.01c), over HTTP on a loopback port, through four starts on the same roots:

1. A package is uploaded to `POST /extensions/packages` as `curl --data-binary @package.tetx` would, and waits for the next start. One for the extension API ^2 is refused with a 422 and why.
2. The extension is planned to load, and the status's `extensions` subsystem says "1 loaded". Its removal is asked.
3. The removal is carried out.
4. Nothing is installed.

`-- --smoke` takes a tiny sensor on the CPU.

## Colour spaces

```bash
cargo run --release -p tetera-api --features cuda --example colour-chart
```

Tetera's own extension `ext-colour` (P3.01), on the simulator's colour chart:

1. `ext-colour` is installed on a server, and loads at its next start. Its three nodes run on the CPU and the GPU.
2. The master darks and the colour calibration run at 10×.
3. The stage visits each of the chart's 24 patches. Each frame goes through a recipe: the dark taken away, then the stock demosaic and colour nodes, then `colour.lab` and `colour.delta_e_to`, against the patch's true colour.
4. It prints each patch's colour difference (ΔE00), first with white balance alone, then with the colour matrix too. The matrix must bring the colours closer.

`-- --smoke` takes a small sensor on the CPU, and measures the middle of each patch only.

## Extension nodes

```bash
cargo run --release -p tetera-api --example ext-nodes
```

Extension nodes in recipes (P2.03a), over HTTP on a loopback port:

1. `ext-invert` is installed, and loads at the next start. Its node, `samples.invert`, is in the `pipeline` Thing's catalogue, with its extension.
2. The live view is read through MJPEG, plain and with `?recipe=inverted_view`, a saved recipe of the node: the two images' means add to about 255.
3. A frame is captured, and a batch of a recipe ending with the node runs on it.

The server builds one registry, the stock nodes and the loaded extensions', and gives it to the `pipeline` Thing, its batches and the previews. Without a GPU, it tells the registry why, and the catalogue marks a node on the GPU alone `unavailable`, saying why (P2.03c). While it waits, the two views can be seen in a browser. `-- --smoke` takes a tiny sensor on the CPU, and doesn't wait.

`-- --gpu`, with `--features cuda`, runs it on the GPU (P2.03c): `samples.invert` runs there in the live view and the batch, and between two resizes on the GPU, on the server's own registry, its result is the CPU's with one copy up and one down.

`-- --perf`, with `--features cuda`, does the same, then measures what a Rust node costs beyond its own work (P2.08b). It prints `perf:` lines: a call on a tiny image, on the CPU and the GPU, and larger frames on the CPU.

## Mixed recipes

```bash
cargo run --release -p tetera-api --features cuda --example mixed-recipe
```

Tetera's own steps, a Rust extension's and a Python extension's in one recipe (P2.05). It needs uv.

1. `ext-invert` and `ext-py-threshold` are installed, and load at the next start.
2. A recipe with a bad parameter is refused when it is saved.
3. The live view is read through a recipe with both extensions, then a batch runs both on a capture.
4. The time a frame takes to cross to Python and back is printed, at 1920 × 1280 and at the full frame.
5. The live view's rate is printed, plain and through both extensions (P2.08b).

`-- --smoke` takes a tiny sensor on the CPU, and runs only with `TETERA_PYTHON=1`.

## Workflows

```bash
cargo run --release -p tetera-api --example workflows
```

An extension's workflow, run over HTTP (P2.06a″):

1. `ext-spiral-scan` is installed, and loads at the next start. Its workflow is in the catalogue.
2. A run of 0 frames is refused.
3. A spiral of 25 frames is run as a job. Its progress is followed, and its dataset is made.
   - **Its frames are named,** `point 1` and on, and the dataset keeps the spiral as its plan (P3.04a). They are read back from `datasets/frames` and `datasets/get`.
   - **Its frames were written behind the run** (P3.04a). The example times the store's write of such a frame, and checks that an `add` took less than half of it. On the GPU, at full size, an `add` took 14 ms, against 228 ms for a write.
4. The same is cancelled half-way. The frames taken so far are kept, once those still queued are written.

The request is printed as a `curl` command. `-- --python` does it all again with `ext-py-spiral-scan`, written in Python (P2.06b′); it needs uv. `-- --smoke` takes a tiny sensor and 6 frames, and runs Python only with `TETERA_PYTHON=1`.

## Reading saved datasets

```bash
cargo run --release -p tetera-api --example dataset-reads
```

A workflow reads a saved scan while the microscope is busy with something else (P3.02a):

1. `ext-fixture-reader` is installed, and loads at the next start. Its manifest doesn't ask for the `instrument` permission.
2. A 5 × 5 snake scan is taken.
3. A long capture starts. It is a hardware job, so it holds the microscope.
4. While the capture runs, the workflow `fixture.reads` runs as a compute job. It reads every frame of the scan, and where the stage was for each. It keeps a table of the positions with the scan.
5. It prints the positions, and checks each against the one the scan recorded for its tile. It checks the reader finished while the capture was still running.
6. With `-- --python` (P3.02a′), a Python workflow, `fixture.py_reads`, does the same while the capture still runs. Its code is in [`examples/python/reader.py`](examples/python/reader.py). It needs uv.
7. The capture is cancelled.

`-- --smoke` takes a small sensor and a shorter capture, and runs the Python workflow only with `TETERA_PYTHON=1`.

## Calibrated frames, and the camera's geometry

```bash
cargo run --release -p tetera-api --example calibrated-frames
```

A workflow gets a calibrated colour picture, and knows how the camera lies on the stage (P3.02b):

1. `ext-fixture-reader` is installed, this time with the `instrument` permission.
2. The simulator's 10× is calibrated: the dark, the flat, the pixel's size and the camera's angle, and the colour.
3. On the blank slide, the workflow takes a frame raw, then one through the stock recipe `raw-to-colour`. The server gives the recipe the dark for the frame's exposure and gain, the flat, the white balance and the colour matrix.
4. The workflow measures how even each frame is: how far the brightest or darkest patch of a 4 × 4 grid is from the mean. The raw frame is about 6.5 % uneven; the calibrated one must be within 2 %.
5. It prints the geometry the workflow was given beside the simulator's truths: the pixel's size, and the camera's angle of 0.6°.

`-- --smoke` takes a small sensor and fewer frames for each master.

## Large pictures as artifacts

```bash
cargo run --release -p tetera-api --example large-pyramid
```

A workflow writes a pyramid far larger than the server's memory, region by region (P3.02d):

1. The test extension `ext-fixture-artifacts` is installed, and loads at the next start. Its manifest asks for no permission, so its workflow runs as a compute job.
2. One frame is captured, for the pyramid to be kept with.
3. The workflow writes a 40,000 × 30,000 colour pyramid in tiles of 2,048 pixels: 3.6 GB of pixels. The server writes each tile to disk as it comes, then makes the smaller levels.
4. The server's memory is printed as it goes. It must grow by less than 512 MiB; it grows by about 85.
5. Each level is checked: its size, each half the one before down to one that fits a 256-pixel tile, and 13 of its pixels against what halving the picture makes of them.

It takes about half a minute. `-- --smoke` writes a 3,000 × 2,000 pyramid, in tiles of 512.

`-- --python` writes the same pyramid from a Python workflow, `fixture.py_mosaic` in [`examples/python/mosaic.py`](examples/python/mosaic.py) (P3.02d′). Each tile goes through shared memory made for it alone. The Python worker's memory is read too, and must also stay under 512 MiB: it holds about 150, its own tiles' arrays among it. It takes about 30 s. With `--smoke`, the Python workflow runs only with `TETERA_PYTHON=1`.

`-- --volume` writes a 2,048 × 2,048 × 200 colour volume instead, plane by plane: 2.5 GB, more than a run may hold at once (P3.07a). Its voxels are 0.25 µm wide and 1 µm deep. The server writes each plane as it comes, then makes the smaller levels: x and y halved at each, and z too from the level whose voxels are as wide as they are deep, 256 × 256 × 100 at the last. The server's memory grows by about 80 MiB. Each level's size and scale is printed and checked, and 17 of its voxels against halving. It takes about 20 s once built; `--smoke` writes 1,200 × 800 × 24.

## The stitch workflow

```bash
cargo run --release -p tetera-api --features cuda --example stitch
```

A scan becomes one picture, and each tile is checked against where the simulator says it truly was (P3.02e):

1. `ext-stitch` is installed, and loads at the next start. Its workflow, `stitch.mosaic`, needs no permission, so it runs as a compute job.
2. 10× is calibrated: the dark, the flat, the pixel's size and the camera's angle, and the colour.
3. A 5 × 5 snake is scanned over the section, at 10 % overlap. The stage errs, as the simulator's truths say by default: a backlash of 2 µm, and each move off by σ 0.2 µm. It reports where it was sent; each frame records that, and where it truly was.
4. `stitch.mosaic` reads each tile through `raw-to-colour`, places it by how its overlaps match its neighbours', and blends them a band at a time into a pyramid of 8-bit sRGB, kept with the scan with a table of the tiles and one of the pairs. The server's memory is watched while it runs.
5. Each tile's place is printed against its truth, beside where the stage put it, in pixels. Each tile on tissue must be within a pixel; one over glass stays where the stage put it.

On the GPU, each tile is the MIChrome 20's 5,472 × 3,648; without CUDA, 912 × 608. `-- --smoke` takes 2 × 2 tiles of 912 × 608, on the CPU, and doesn't focus: the simulator starts in focus.

## Deep zoom

```bash
cargo run --release -p tetera-api --features cuda --example deep-zoom
```

The stitched scan, served a tile at a time in Deep Zoom's format (P3.03a), kept, and shown by a page (P3.03a′):

1. A 5 × 5 snake is scanned at 10× and stitched, as `stitch` does: a pyramid in 8-bit colour.
2. Its DZI file is fetched and printed.
3. Tiles of each of Deep Zoom's levels are fetched, from a single pixel to the whole mosaic: every tile of a small level, and the corners, edges and an even spread of a large one. Each is checked against the mosaic as the store keeps it, and those of a level the pyramid lacks against its coarsest level, halved.
4. Each level's times are printed, on the server as its `Server-Timing` says, and the round trip. Each tile was read from the pyramid, or cut from a block an earlier tile left in memory. The median on the server must be 10 ms or less; it is about 1 ms.
5. The same tiles are fetched again, each now kept on the disk and the same bytes. Their median must be 1 ms or less; it is about 0.07 ms.
6. The page, [`deep-zoom.html`](examples/deep-zoom.html), is served on a port the system picks, with the service's routes behind it, and its address printed.

`-- --page` holds the page open until Enter: open its address in a browser on Windows. The picture opens fit to the window; drag to pan, and the wheel or a double click zooms about the pointer; 0 fits it again, and + and − zoom about the middle. `?black=&white=&gamma=` in the page's address are passed on to each tile. `?dzi=` given again lays more pictures over the first (P3.09b′), each placed by an `?at=` of the same order: `a,b,c,d,e,f`, the transform from its pixels to the first's, as a canvas's `setTransform` takes it; [`histo-scan`](#histo-scan) lays each region's mosaic over the slide.

`-- --smoke` stitches 2 × 2 tiles of 912 × 608 on the CPU, and only prints the times, as it isn't optimised.

`-- --export` (P3.03b) makes a pyramid of one frame and exports it, instead of the stitched scan:

1. `ext-deepzoom` is installed, and 10× calibrated, as above.
2. One frame is captured, and [`zoom.pyramid`](../../extensions/rust/ext-deepzoom/README.md) makes it into a pyramid through `raw-to-colour`: 5,472 × 3,648 in colour, written in two bands.
3. Its DZI file is fetched and printed, and `datasets/export` exports it with the format `dzi`.
4. The zip is downloaded, and each file in it fetched from the route and compared: they must be the same bytes. Its tiles are counted against Deep Zoom's levels.
5. The page is served as above, for the frame's pyramid.

## Raster and position scans

```bash
cargo run --release -p tetera-api --features cuda --example scans
```

`ext-scans`' two workflows (P3.04b, [its README](../../extensions/rust/ext-scans/README.md)), beside the stock snake:

1. `ext-scans` and `ext-stitch` are installed, and 10× calibrated, as `stitch` does.
2. The stock snake takes 5 × 5 tiles over the section at 10 % overlap, focused at the first. Then `scans.raster` takes the same rectangle the same way, every row along +x, each row's start come to from 20 µm below.
3. A tile's time along a row, from one frame's exposure to the next's: the median of each. The raster's must be no longer than the snake's, a tenth allowed for the clock. Its return to each row's start is printed too.
4. The stage's error at each tile, where it said it was less where it truly was, from the frames' metadata: the mean and σ in x and y. The snake takes its rows both ways, so its x is short by half the backlash one way or the other, σ about 1 µm; the raster's are all short the same way. The raster's σ in x must be under half the snake's.
5. Both are stitched, and each tile on tissue checked against its truth, as `stitch` does: within a pixel.
6. Ten places on the raster's tissue are written to a CSV file and printed, or read from `--places <file>`, `name,x,y,z` with a header. `scans.positions` takes each, autofocused; two are given a z two depths of field out of focus. Each frame must be in focus: within half the depth of field of the simulator's true focus, the section's middle where the frame was taken, on its tilted and bowed surface (P3.05a), read over HTTP from `simulation.ground_truth` (P3.05a′). At 10×, autofocus on these places lands within about 0.02 of the depth of field, and on a place of little tissue may find none; that is said, and its frame taken at the last focus.

`-- --smoke` takes 2 × 2 tiles and three places, of 912 × 608 on the CPU. None is focused, as the simulator starts in focus: three autofocuses on the CPU in a debug build take longer than a gate's smoke run is given. Its tiles' times are printed but not compared: two tiles along a row each are too few.

## The section's surface

```bash
cargo run --release -p tetera-api --features cuda --example surface
```

The simulated section tilts and bows, and the camera sees each pixel's own distance to focus (P3.05a, [ADR-0015](../../docs/adr/0015-simulated-samples-on-the-gpu.md) amended). The simulator's truths give the surface, `[simulator.truths.surface]`, on by default with small values and flat under `Truths::ideal()`; `simulation.load` may give a sample its own, `{"surface": {"tilt_um_per_mm": [x, y], "bow_um": b, "bow_width_mm": w, "bow_centre_um": [x, y]}}`. It tilts about the simulator's start, where the section's lower face is in focus at `section_z`.

A section may lie in pieces, as a slide holds a section's pieces apart with glass between them (P3.09b″): `simulation.load` takes `{"pieces": [{"centre_um": [x, y], "radii_um": [a, b]}, …]}`, at most four, each an ellipse along the slide's axes, its half-widths 200 to 50,000 µm, its edge wandering from the ellipse by up to 120 µm. Within them, the tissue is the sample's, with its own glass among it; beyond them, glass. Without pieces, the section covers the whole slide, as before.

`simulation.ground_truth` gives what later phases check against (P3.05a′). On a grid `step` µm apart over a `region`, `{"x": [x0, x1], "y": [y0, y1]}`, row by row from its least x and y, it gives three things: the stage's z at which the section's lower face is in focus, and its middle, and how much of each point's column is tissue, 0 over glass and 1 over tissue. With `nuclei`, on unless `false`, it also lists the nuclei whose centres lie in the region: each one's centre, depth in the section, semi-axes, angle, and the z at which it is in focus. A grid of more than 250,000 points is refused, as are nuclei over more than about 10 mm², and a request with no sample on the stage. The example finds its places on tissue, and the surface under them, that way.

1. On a section tilted 5 µm a mm in x, at 20×, autofocus at two places 2 mm apart, each from the flat section's focus. Each is printed against the section's middle under it, and the two must differ by the tilt, 10 µm, within a quarter of the depth of field.
2. On one tilted 20 µm a mm, a full frame across the tilt, focused on its left quarter's middle and then on its right's. For each eighth of the frame's width, left to right, how much sharper it is focused on the left than on the right: more than 1.3 over the left quarter, its second and third eighths, and less than 1 / 1.3 over the right's. Each frame's time is printed against a flat section's: the camera draws it at as many levels as cover the frame's rise, a quarter of the depth of field apart.

`-- --smoke` runs on a 912 × 608 sensor on the CPU, its frame a sixth as wide, so that the tilt across it shows less; its autofocus searches ±4 depths of field, not ±8, in the time a gate gives it.

## Tiled z-stack

```bash
cargo run --release -p tetera-api --features cuda --example tiled-stack
```

`ext-zstack`'s workflow (P3.05b, [its README](../../extensions/rust/ext-zstack/README.md)): a z-stack at every tile of a grid, each centred on that tile's own focus, the focus tracked from tile to tile.

1. `ext-zstack` is installed, and 20× fitted, on a section tilted 5 µm a mm in x and 3 in y about the simulator's start.
2. A 4 × 4 grid of 11-plane stacks, half a depth of field apart, at 10 % overlap: 2 mm along x from the start, at the nearest y, up or down, where the grid is at least 75 % tissue (the section has holes: any 2.4 × 1.6 mm of it is 60 to 85 % tissue). Its first autofocus searches about the start's focus, some 10 µm away.
3. Each tile's true focus, the section's middle at its middle as `simulation.ground_truth` gives it (P3.05a′), against its stack as the frames' metadata records it, where the stage truly was. It must lie within the stack's middle third. Beside it, where it would have been in a stack about the first tile's focus, as one autofocus for the whole grid would have put each: the tilt takes most of those outside.
4. How many autofocus runs it took: fewer than one a tile.

`-- --smoke` takes 3 × 2 tiles of 5 planes on a 96 × 72 sensor on the CPU, at ten times the clock's rate. Its tiles are 12 µm across, too small for the tilt to show, so each stack's focus is in its middle third whichever way.

## Depth from focus

```bash
cargo run --release -p tetera-api --features cuda --example depth
```

`ext-depth`'s workflow (P3.06a, [its README](../../extensions/rust/ext-depth/README.md)): from a z-stack, each pixel's depth, where it is sharpest; how sure that is; and one picture sharp everywhere.

1. `ext-depth` is installed, and 20× fitted and calibrated: the dark, and the flat on the blank slide, which `raw-to-colour` takes. The section goes back on the stage tilted 20 µm a mm in x and 10 in y, so that it rises 17.5 µm across the field, five depths of field.
2. The field nearest the simulator's start that is 60 to 90 % tissue, so that it has some glass. Autofocus there, then a stock z-scan of 21 planes half a depth of field apart, 1.7 µm, about the focus.
3. `depth.map` on its dataset, with its defaults: second differences 11 pixels apart at 20×, a window of 45 × 45, and a least confidence of 0.2, on the GPU when the server lends one (P3.06b). Where it ran, and its time reading the planes, computing and keeping its artifacts, are printed.
4. The depth map against the section's middle, as `simulation.ground_truth` gives it (P3.05a′), at each pixel over tissue, placed on the slide by the simulator's true pixel and angle about where the stage truly was. The median error of those not marked must be within half a step. How much of the tissue, and of the glass, is marked is printed, with the confidence over each.
5. The all-in-focus picture's normalised variance, its luma's variance over its mean, against each plane's, read through `raw-to-colour` by a batch: it must be higher than any one plane's.

`-- --gpu` maps the stack on the GPU and again on the CPU (P3.06b), the live stream still on, as a microscope's preview would be, and compares their maps pixel by pixel: the same pixels marked, the GPU's depths within a hundredth of a step of the CPU's, and its computing faster. On the RTX A2000 the maps were the same to the bit, and the GPU computed in 0.72 s, the CPU in 1.56 s, 2.2 times as fast, short of the 5 P3.06b's spec asked for: copying each plane to the GPU and the maps back through the host takes a third of the GPU's time, and the simulator's camera shares the GPU. The whole run, 12.5 s, is mostly reading the planes through `raw-to-colour`, the same on either.

`-- --smoke` takes 9 planes on a 96 × 72 sensor on the CPU, at ten times the clock's rate. Its field is 12 µm across, flatter than the depth of field, so one plane holds all of it in focus, and the all-in-focus picture need only be as sharp as that plane, within 2 %. It has no GPU, so `--gpu` does nothing more.

## Volumes over HTTP

```bash
cargo run --release -p tetera-api --example volume-routes
```

A volume's routes (P3.07a′, [ADR-0033](../../docs/adr/0033-volumes-on-the-media-plane.md)), as VTK.js would ask for them:

1. `ext-fixture-artifacts` is installed, and its workflow writes a 512 × 512 × 512 colour volume plane by plane: sample `c` at (x, y, z) is x + 2y + 3z + 85c, modulo 256, and a voxel is 0.25 µm wide and 0.5 deep.
2. Its `meta`, and its 3 levels: 512 × 512 × 512; 256 × 256 × 512, z kept as its voxels are twice as deep as wide; and 128 × 128 × 256.
3. A slice along each axis through the middle, every voxel against the planes written.
4. A brick of the whole at up to 512³ voxels: the finest level, its header printed, and every voxel checked. It must come back in under a second; on this PC its 403 MB took 65 ms on the server and 227 ms for the round trip, though the fixture's pattern compresses far better than a stack would.
5. The whole at the default, 256³ voxels: level 2, the finest that holds it in so few. And a box past the volume's edge, cut. Each is checked at its corners and middle against the volume halved.

`-- --smoke` writes a 512 × 128 × 64 volume, of two levels, asks for the whole in its second level's voxels, and only prints the times. The page that shows a volume's slices comes with P3.07b′.

## 3D volumes

```bash
cargo run --release -p tetera-api --features cuda --example volume
```

A z-stack made into volumes by `ext-volume`'s `volume.make` (P3.07b), and read back through the volume's routes:

1. `ext-volume` is installed, and 50× fitted and calibrated: the dark, and the flat on the blank slide, as `raw-to-colour` needs.
2. The section back, a field near the simulator's start that is all tissue; autofocus there, then a stock z-scan of 21 planes 0.5 µm apart about the focus.
3. `volume.make` on it as absorbance, and in colour. Each one's `meta`: its voxel must be the dataset's pixel across and the scan's step deep, and its size the frame's by the planes.
4. The nuclei in the field, from the simulator's ground truth, those with 4 planes to spare either side of their depth, at most 40, the nearest the field's middle first. About each, a brick of absorbance through every plane, at the finest level; in each plane, how sharp the nucleus's edge is, the mean squared gradient from 0.8 to 1.2 times its size. Its slice at its true depth must show it sharper than 4 planes either side for nine in ten of them, and three in four must be sharpest within a plane of it.
5. A slice along z through the colour volume at the first nucleus's depth, and the whole at the routes' default budget: their times.
6. The page (P3.07b′), on a port of its own with the routes behind it on the same origin: it, and a volume's `meta` and a slice through it, checked against the service's own, and its addresses printed, for the colour volume and for the absorbance. The absorbance is shown from its 1st percentile, black, to its 99th, white, through the middle of its coarsest level.

On this PC, the simulator on the GPU: a field of 265 × 176 µm, its pixel 0.048 µm, and each volume of 5,472 × 3,648 × 21 voxels made in about 20 s, of 6 levels, its voxel 0.048 × 0.5 µm. All 40 nuclei were sharper at their true depth than 4 planes either side, 1.67 times at the median and 1.15 at the least; 36 were sharpest within a plane of it, and all within 2. A slice along z of the colour volume, 60 MB, came back in 147 ms; the whole at the default budget, level 3, in 19 ms. About a minute and a quarter.

`-- --smoke` takes 9 planes on a 96 × 72 sensor on the CPU: its field, 4.6 × 3.5 µm, is too small for a nucleus, so it checks the voxel, the routes and the page. [`ext-volume`'s README](../../extensions/rust/ext-volume/README.md) says what the workflow does.

### The volume's page

```bash
cargo run --release -p tetera-api --features cuda --example volume -- --page
```

holds the page open after the run until Enter: open either address it prints in a browser on Windows. It is written without a library (Q71), and shows a volume's three slices through a point: along z, x across and y down, at the top left; along x beside it, z across; along y beneath it, z down. Each is drawn at its voxels' true shape, at one scale, so that the three line up; *z stretched* draws z 2, 5 or 10 times as deep, as the 50× stack is 265 µm wide and 10 µm deep. A click on a slice moves the other two to that point; the sliders move each; *level* shows any of the volume's levels, from the coarsest, where it begins. `?black=`, `?white=` and `?gamma=` are the look, as deep zoom's. In a headless Chromium on this PC, the three slices of the finest level, 5,472 × 3,648 × 21, came in 0.4 s; of the coarser levels, in about 60 ms.

## Object recognition

```bash
cargo run --release -p tetera-api --features cuda --example nuclei
```

runs `ext-py-nuclei`'s `nuclei.find` (P3.08) in a batch on frames of the virtual instrument, its nuclei against the simulator's ground truth:

1. `ext-py-nuclei` is installed: uv makes its environment, from the network the first time.
2. A field near the simulator's start that is all tissue, at 20×'s size.
3. At 20× and at 50×: the objective fitted, and calibrated as `raw-to-colour` needs, the dark and the flat; autofocus on the field, and a frame of it. A recipe of `raw-to-colour` then the node, given the dataset's pixel, run in a batch over the frame, whole; its table read back.
4. The truth's nuclei placed on the frame. Those in focus, within half a depth of field of the focal plane, are matched with those found, within 4 µm, the nearest pairs first, leaving out those within 4 µm of the frame's edge; a nucleus found that matches none of the truth's, in focus or not, is a false one. F1 must be 0.8 or more at each magnification, and the median area found within 25 % of the truth's.

On this PC, the simulator on the GPU: of the nuclei in focus, 642 of 644 found at 20× and 64 of 64 at 50×, none found that isn't a nucleus, F1 0.998 and 1.000. The median area found is about a fifth under the truth's πab, 22 % and 19 %: the simulator's nuclei fade toward their rims. Each frame's batch takes 11 to 13 s. About a minute.

`-- --smoke` runs only with `TETERA_PYTHON=1`, on a 96 × 72 sensor on the CPU: its frames hold a nucleus or none, so it checks the batch and the artifacts, not the truth. [`ext-py-nuclei`'s README](../../extensions/python/ext-py-nuclei/README.md) says what the node does.

## Histo overview

```bash
cargo run --release -p tetera-api --features cuda --example histo-overview
```

runs `ext-histo`'s `histo.overview` (P3.09a, P3.09a′) on the virtual instrument: a slide's rectangle in one binned pass, and the tissue it finds and its focus map against the simulator's truth.

1. `ext-histo` is installed, and 10× calibrated: the dark, of the live view's mode and of each of the camera's modes at 12 bits, so that a binned frame has its own; the flat; the pixel and the angle; the colour.
2. The section is loaded again with a stronger surface than the simulator's own: tilted 2 µm a mm in x and −1 in y, and bowed 6 µm over a σ of 8 mm about (8,000, 5,000) µm.
3. A rectangle of 10 × 8 mm from (2,000, 2,000) µm. The focus is found once, by autofocus, at the tissue nearest its middle, by the truth's mask.
4. `histo.overview` over it at that z, binned 2 × 2, its pixel 10 µm, and its focus map at 16 points.
5. Its `tissue`, read back from the dataset's artifacts, against the truth's tissue over the rectangle on a grid 20 µm apart from the middle of its first pixel, tissue where the truth's is a half or more. They must agree at 95 % of the points or more.
6. Its `focus_map`, read back, against the truth's focus, the section's middle, on a grid 100 µm apart where the truth has tissue. It must be within a quarter of the depth of field at every point.

On this PC, the simulator on the GPU: 8 × 10 tiles of 2,736 × 1,824 and 16 focus points in 101 s; tissue 68.4 % of the overview, above an optical density of 0.073; one region, the rectangle. It agrees with the truth at 96.4 % of 200,000 points: tissue it calls glass 1.6 %, glass it calls tissue 2.0 %. The truth's tissue holds fat and the lumens of vessels and glands, which take little or no stain. The closing finds them by the tissue about them: without it, the overview agreed at 94.6 % on the simulator's own surface, under the bar. The map is a quadratic through all 16 points, which miss it by 0.21 µm root mean square; against the truth at 5,452 points of tissue it misses by 0.26 µm at most, 0.03 of the depth of field of 7.87 µm, where the overview's one z would miss by 15.05 µm. About two minutes with the build.

`-- --smoke` takes 0.6 × 0.4 mm on a 912 × 608 sensor on the CPU, its pixel 5 µm, at the truth's focus, and its focus map at 3 points, each searched ±1 depth of field: 3 × 3 tiles, and the same checks, in some 75 s unoptimised, as the gate runs it. [`ext-histo`'s README](../../extensions/rust/ext-histo/README.md) says what the workflow does.

## Histo scan

```bash
cargo run --release -p tetera-api --features cuda --example histo-scan
```

runs `ext-histo`'s `histo.scan` (P3.09b′) on the virtual instrument: a slide from its rectangle to a stitched picture of each region of its tissue, against the simulator's truth, and shown on a page from the whole slide down to its nuclei. It is Checkpoint D's run (P3.09b″).

1. `ext-histo` is installed, and 10× calibrated: the dark, the flat, the pixel and the angle, the colour.
2. The section is loaded again with the stronger surface of [the overview](#histo-overview)'s, and for the full run in two pieces, with glass about and between them: about (5,000, 6,000) µm, 5 × 6 mm, and (10,000, 6,000) µm, 3 × 5 mm.
3. A rectangle of 10 × 8 mm from (2,000, 2,000) µm, its focus found once, by autofocus, at the tissue nearest its middle.
4. `histo.scan` over it: its overview binned 2 × 2, its pixel 10 µm, and its focus map at 16 points; then, a region at a time, the tiles over the tissue at 10 % overlap, unbinned, each at the map's z, and their stitch. Its progress is printed as it goes, and its log at the end.
5. The tiles taken, against the whole grid's: there must be fewer. The smoke run keeps the section whole, its window two fifths tissue.
6. Each tile's z against the truth's focus, the section's middle, at the tissue nearest the tile's middle within its field, on a grid of 11 points across it. Each must be within a quarter of the depth of field.
7. Each region's tiles, as the stitch placed them, against where the simulator says each truly was. Those in a pair the stitch used must be within a pixel.
8. The page, [`deep-zoom.html`](examples/deep-zoom.html), served on a port the system picks with the service behind it: the slide beneath, and each region's mosaic over it, placed by its corner on the stage and its geometry. Each mosaic's corners must lie on the slide, give or take a field, and each picture's DZI file must come through the page's server.

On this PC, the simulator on the GPU, its section in two pieces: the scan of 10 × 8 mm in 7.3 min, its overview 8 × 10 tiles binned and its focus map a quadratic through 16 points; two regions, 32.0 % of the rectangle tissue; **61 tiles over the tissue, of 90 in the whole grid;** mosaics of 21,494 × 25,594 and 13,436 × 21,477 pixels, 97 pairs used, 2 unsure and 0 missed, their tiles within 0.04 pixel of their truths, and within 9.7 pixels of where the stage put them, its backlash and its moves' errors; each tile's z within 0.99 µm of the truth's focus, 0.13 of the depth of field. The whole run took 9.7 min with the calibration, its data 3.5 GB, removed at the end. On the whole section, before P3.09b″, the full run took all 90 tiles, in 8.7 min.

`-- --page` holds the page open until Enter: open its address in a browser on Windows, and zoom from the whole slide to single nuclei, as Checkpoint D asks. `-- --smoke` takes 0.6 × 0.27 mm, two fifths of it tissue, on a 912 × 608 sensor on the CPU, its pixel 5 µm, at the truth's focus, and its focus map at 1 point searched ±1 depth of field, so that it keeps within the gate's two minutes unoptimised. [`ext-histo`'s README](../../extensions/rust/ext-histo/README.md) says what the workflow does.

## The live view

With the server running, open `http://localhost:8310/live-view` in a browser on Windows and press *Start*. The page shows the camera live, with its rate and its time from each frame's exposure to the page's paint, and a histogram of the frame. Hold an arrow to jog the stage. The MJPEG stream plays on its own at `http://localhost:8310/api/v1/preview/mjpeg?width=960&height=640`.

The tests run each Thing through teta-wot's in-process test client, and the preview's stream over a real socket. A capture is taken, read back, deleted, and cancelled through the `jobs` Thing: `cargo test -p tetera-api`.

## The rig

```bash
cargo run --release -p tetera-api --example rig
```

A camera that isn't the simulator's beside the virtual stage (P5.01a), over HTTP on a loopback port: the fake camera, a moving test pattern whatever the stage does. First a clock ten times real time is refused beside it, before the camera opens. Then the devices and the clock, at real time; the Things served, the simulation among them, as the stage is virtual; the simulation's actions, each tried: the stage's alarm shown and homed away, and the sample, the target, the ground truth, the camera's stall and the truths refused, each saying why. A frame is snapped from the camera, 640 × 480 in 12-bit Bayer, and a burst of three captured, its metadata saying the instrument isn't simulated and naming the devices. `-- --smoke` does the same: the fake camera is small, and nothing renders.

```bash
cargo run --release -p tetera-api --example rig -- --tucsen
```

The same on the MIChrome 20 (P5.03c″), opened as `[camera] driver = "tucsen"` opens it, through the newest kit under `~/sdk/tucam`: its frame 5472 × 3648 at 16 bits. Then, while it streams, the camera is unplugged by `usbipd detach`, and the task that attaches it attaches it again; its device, and the status's camera line, are printed as each changes, with its time from the detach, until it streams again:

```text
The camera unplugged while it streams:
   0.16 s: its device gone; the camera ok, held by `capture`
   0.90 s: its device gone; the camera fault, disconnected since 2026-12-18T07:51:18Z, 0 s ago: its USB device has gone
   2.66 s: its device there; the camera fault, disconnected since 2026-12-18T07:51:18Z, 1 s ago: its USB device has gone
   5.90 s: its device there; the camera ok, streaming
```

The status is read each second, so its first lines may be the last second's: here, the burst's hold. `-- --smoke` runs on the MIChrome 20 with `TETERA_TUCSEN=1`, and on the fake camera without.

In the server, `[camera] driver = "fake"` in the configuration does the same as the fake, and `driver = "tucsen"` as the MIChrome 20; a `clock_rate` other than 1 beside either refuses the start. `configs/instrument.toml` is the instrument's: `cargo xtask app --config configs/instrument.toml`.

## Import

```bash
cargo run --release -p tetera-api --example import -- [file …]
```

Pictures uploaded to `POST /api/v1/uploads`, each made a dataset by `datasets.import` (P4.08c). With files given, each is uploaded and imported into a project, `imports`, and the dataset described: its frames, their size and format, and the pixels' size, said or not known.

Without, what export writes is read back:

1. A frame of the simulated slide is captured, raw, from the whole MIChrome 20's sensor.
2. It is exported as a PNG, a TIFF and an OME-TIFF, each downloaded, uploaded and imported. Each upload's time and rate and each import's time are printed.
3. Each dataset made is exported again as the same format, and its pixels compared with the first export's: they must be the same, sample for sample. The raw frame comes back grey, as export wrote it. The TIFFs keep the pixels' size; the PNG doesn't say it, and its dataset says 1 µm, not known.
4. The frame's thumbnail, a colour JPEG, is imported as well.

`-- --smoke` captures from a sensor of 912 × 608.

## Annotations and measurements

```bash
cargo run --release -p tetera-api --example annotations
```

Shapes drawn on a frame, kept by the server through the `workspace` Thing, and measured (P4.10a, ADR-0044):

1. A frame is captured.
2. A box and a triangle are saved on it, the box's corners clockwise as the frame shows them and the triangle's points the other way round, with `workspace.save_annotations`. They are kept as an `annotations` artifact of the frame whose maker is the user; the next save of the frame replaces it.
3. `workspace.measure` gives each one's perimeter and area, in pixels and in µm from the dataset's pixel, and each channel's mean and deviation over the pixels it covers, on the frame developed as deep zoom shows it. The areas must be the box's sides multiplied and half the triangle's base by its height, whichever way round its points go.
4. The server stops and starts again on the same data root, and `workspace.annotations` gives the same shapes back.

`-- --smoke` takes the simulator's small sensor. Both take under two seconds on the CPU.
