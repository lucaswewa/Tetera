# Milestone 3: manual tests

How to try each phase by hand, Checkpoint D, and the milestone's demo. The agent runs each phase's entry and records the result in the phase's notes. The owner runs Checkpoint D and the milestone's demo (ADR-0001, Q64).

Every entry runs in WSL, in `~/repos/Tetera`, on the phase's branch or on `main` after it.

## P3.01: Colour spaces

- **Prerequisites:** the CUDA toolkit 13.3 in WSL, and the GPU.
- [ ] `cargo test -p ext-colour` — expect 9 tests to pass, Sharma, Wu and Dalal's 34 pairs among them.
- [ ] `TETERA_CUDA=1 cargo test -p tetera-ext --features cuda colour` — expect 2 tests to pass: the nodes against the server's own colour maths, and on the GPU against the CPU.
- [ ] `cargo run --release -p tetera-api --features cuda --example colour-chart` — expect each node "on the CPU and the GPU"; the calibration's own ΔE00 (about 4.3 with white balance alone, about 0.15 with the colour matrix); then the extension's: about 4.7 on average with white balance alone, about 1.2 with the matrix, and each patch's figure. The darkest grey is furthest off, about 4.4.
- [ ] The same with `-- --smoke` — expect the same lines, without each patch's figure, and `smoke: ok`.
- [ ] **Broken on purpose:** in `extensions/rust/ext-colour/src/maths.rs`, change `v / 12.92` to `v / 12.0` in `decode` — expect `cargo test -p ext-colour` to fail `the_srgb_curve_is_a_line_near_black_and_a_power_above`. Then change `-(2.0 * rotation)` to `(2.0 * rotation)` in `delta_e00` — expect `ciede2000_is_sharma_wu_and_dalals_on_each_of_their_pairs` to fail, with two others. Put both back with `git checkout extensions/rust/ext-colour/src/maths.rs`.
- **Result:** see the [notes](notes/P3.01-colour-spaces.md#manual-test).

## P3.02a: Workflows that read datasets

- **Prerequisites:** none. It runs on the simulator, without the GPU.
- [ ] `cargo test -p tetera-workflows reading` — expect 5 tests to pass: a run without the microscope reads every frame of a saved scan, and where each was taken; a grey dataset that recorded no positions; what it is refused; its instrument, asked directly; a run with the microscope reads too.
- [ ] `cargo test -p tetera-ext tests::workflows::without_the_permission` — expect 3 tests to pass.
- [ ] `cargo test -p tetera-api without_the_instrument` — expect 2 tests to pass: a reader runs while a hardware job holds the microscope, and two readers run at once.
- [ ] `cargo run --release -p tetera-api --example dataset-reads` — expect "a compute job, succeeded in" well under a second, "while the capture was running"; then 25 frames of RGGB in 12 bits, taken with the 10x objective; a table of 25 positions in a snake; "Each within 0.0000 µm"; the scan's artifacts `["positions"]`; and the capture "cancelled".
- [ ] The same with `-- --smoke` — expect the same lines, only the first 3 positions, and `smoke: ok`.
- [ ] **Broken on purpose:** in `crates/tetera-api/src/workflows.rs`, make `let kind = if workflow.uses_instrument() {` read `let kind = if true {` — expect both tests of `cargo test -p tetera-api without_the_instrument` to fail; the second takes a minute, as its readers wait for the hardware job. Put it back. Then in `crates/tetera-workflows/src/reading.rs`, change `if index >= frames {` to `if index > frames {` — expect `a_compute_run_is_refused_what_isnt_there_and_the_microscope` to fail: the store still refuses frame 5, but without saying how many frames there are. Put both back with `git checkout crates`.
- **Result:** see the [notes](notes/P3.02a-workflows-that-read-datasets.md#manual-test).

## P3.02a′: Workflows that read datasets, in Python

- **Prerequisites:** uv. It runs on the simulator, without the GPU.
- [ ] `uv run --locked pytest`, in `python/tetera-ext` — expect every test to pass (235), four of them new: `dataset_info`'s answer; a frame read, with NaN where its place wasn't recorded; a refused read; an artifact that names its dataset.
- [ ] `TETERA_PYTHON=1 cargo test -p tetera-ext python_` — expect 33 tests to pass, `without_the_permission_a_python_workflow_still_reads_saved_datasets` among them.
- [ ] `TETERA_PYTHON=1 cargo test -p tetera-api a_python_and_a_rust` — expect 1 test to pass: a Python and a Rust reader at once, beside a hardware job.
- [ ] `cargo run --release -p tetera-api --example dataset-reads -- --python` — expect both readers installed; `fixture.reads` and then `fixture.py_reads`, each "a compute job, succeeded", "while the capture was running"; the Python one in under a second, its worker's start included; each "Each within 0.0000 µm"; the scan's artifacts `["positions", "positions, from Python"]`; and the capture "cancelled".
- [ ] `TETERA_PYTHON=1 cargo run --release -p tetera-api --example dataset-reads -- --smoke` — expect the same lines, only the first 3 positions of each, and `smoke: ok`.
- [ ] **Broken on purpose:** in `crates/tetera-workflows/src/reading.rs`, change `if index >= frames {` to `if index > frames {` — expect `TETERA_PYTHON=1 cargo test -p tetera-api a_python_and_a_rust` to fail: the Python workflow is told "frame 3 of a dataset of 3", not how many frames there are. Put it back. Then in `python/tetera-ext/src/tetera_ext/instrument.py`, change `_NOWHERE = Position(math.nan, math.nan, math.nan)` to `_NOWHERE = Position(0.0, 0.0, 0.0)` — expect `test_a_frame_read_is_lent_as_one_taken_and_a_place_not_recorded_is_nan` to fail. Put both back with `git checkout crates python`.
- **Result:** see the [notes](notes/P3.02a2-workflows-that-read-datasets-in-python.md#manual-test).

## P3.02b: Calibrated frames, and the camera's geometry

- **Prerequisites:** none beyond the build. It runs on the simulator, without the GPU.
- [ ] `cargo test -p tetera-workflows --lib -- masters instrument::tests reading::tests` — expect every test to pass. The new ones: the dark chosen by the frame's exposure and gain, and none found said; a recipe the calibration can't fill, refused before the camera is touched; the state's geometry, measured or nominal; a frame read through a recipe with the dataset's own masters; a blank frame even after `raw-to-colour`; each dataset's geometry; a binned flat spread over a full frame.
- [ ] `uv run --locked pytest`, in `python/tetera-ext` — expect every test to pass. The new ones: a read through a recipe, and `Geometry.to_stage`.
- [ ] `cargo run --release -p tetera-api --example calibrated-frames` — expect 10× calibrated to version 4; the blank slide "raw … even within" about 6.5 %, and "through `raw-to-colour` … even within" under 2 %, with 3 channels; the pixel within 0.5 % of the truth; and the angle near +0.600°, with the same sign.
- [ ] `cargo run --release -p tetera-api --example calibrated-frames -- --smoke` — expect the same lines, and `smoke: ok`.
- [ ] **Broken on purpose:** in `crates/tetera-workflows/src/through.rs`, just before `masters::given(...)` in `run`, double the frame's exposure in a copy of `meta`, and pass that copy. Expect `a_frame_through_a_recipe_takes_the_dark_at_its_exposure_and_gain` to fail, saying "12.00 taken away at 10ms: its dark is 5". Put it back. Then in `crates/tetera-workflows/src/geometry.rs`, turn the matrix over its diagonal (`[[m[0][0], m[1][0]], [m[0][1], m[1][1]]]`), which turns the camera the other way. Expect `its_state_has_the_geometry_the_calibration_measured_or_else_the_nominal` and `a_datasets_geometry_is_the_one_it_recorded_or_its_calibrations_or_else_the_nominal` to fail. Put it back with `git checkout crates`.
- **Result:** see the [notes](notes/P3.02b-calibrated-frames-and-the-cameras-geometry.md#manual-test).

## P3.02c: Stitching: each pair's shift

- **Prerequisites:** none beyond the build. It needs neither the simulator nor the GPU.
- [ ] `cargo test -p ext-stitch` — expect all 19 tests to pass: whole and fractional shifts with noise; a shift past the radius, not found, also when binned; glass dropped; an overlap too small; the pairs; a 4 × 4 scan; the search's radius, the window and the fraction; the synthetic slide; and the pictures.
- [ ] `cargo run --release -p ext-stitch --example shifts` — expect 40 pairs: 32 over tissue, the worst about 0.11 pixel off; and 8 over glass, each marked "dropped" with a confidence under 0.1. The last line: "each pair over tissue is within 0.25 pixel, and each over glass is dropped".
- [ ] The same with `-- --seed 2`, then `-- --seed 3` — expect the same last line.
- [ ] The same with `-- --smoke` — expect the same last line, then `smoke: ok`.
- [ ] **Broken on purpose:** in `extensions/rust/ext-stitch/src/correlate.rs`, make `fraction` return `0.0` on its first line, so no fraction of a pixel is found. Expect 4 tests to fail, `a_fraction_of_a_pixel_is_found_with_noise` among them, and the example to say "wrong:" for pairs over tissue. Put it back. Then in `src/lib.rs`, at the end of `shift`, make `kept: true`, so glass is never dropped. Expect `glass_is_dropped_and_a_blank_overlap_has_no_shift`, `a_shift_past_the_radius_is_not_found` and `over_a_scan_tissue_is_found_and_glass_dropped` to fail. Put it back with `git checkout extensions`.
- **Result:** see the [notes](notes/P3.02c-stitching-each-pairs-shift.md#manual-test).

## P3.02c′: Stitching: the solve

- **Prerequisites:** none beyond the build. It needs neither the simulator nor the GPU.
- [ ] `cargo test -p ext-stitch` — expect all 27 tests to pass. The new ones: shifts that agree, fitted exactly; a wrong shift dropped, at 3 and at 20 pixels; without Huber's weights, a 3-pixel error spread and kept; a tile with no kept pair where the stage put it; two groups, each where the stage puts it on average; a surer pair missing less; conjugate gradients on a chain; and a 4 × 4 scan with a pair made wrong.
- [ ] `cargo run --release -p ext-stitch --example solve` — expect 25 tiles: 21 on tissue, the worst about 0.06 pixel off once the common shift is taken out; the 4 corners "over glass: where the stage put it", with the same error in both columns; "1 dropped as missed", the pair made wrong, missed by about 12 pixels; and the used pairs missing by under 0.1 pixel. The last line: "each tile on tissue is within 0.5 pixel, each over glass is where the stage put it, and 2,0–2,1, made wrong, was dropped".
- [ ] The same with `-- --seed 2`, then `-- --seed 3` — expect the same last line.
- [ ] The same with `-- --smoke` — expect the same last line, for 2,1–2,2, then `smoke: ok`.
- [ ] **Broken on purpose:** in `extensions/rust/ext-stitch/src/solve.rs`, in `solve`, make the drop never happen: `Some((k, miss)) if false && miss > options.drop_over`. Expect `a_wrong_shift_is_dropped` and `over_a_scan_tiles_on_tissue_are_placed_and_a_wrong_pair_is_dropped` to fail, and the example to say "wrong: … made 15 pixels wrong, was kept". Put it back. Then cut no weights: `if false && miss > options.huber`. Expect `a_wrong_shift_is_dropped` to fail, the 3-pixel error missing by only 1.25. Put it back with `git checkout extensions`.
- **Result:** see the [notes](notes/P3.02c2-stitching-the-solve.md#manual-test).

## P3.02d: Large pictures as artifacts

- **Prerequisites:** about 50 MB free on the disk. It needs neither the GPU nor Python.
- [ ] `cargo test -p tetera-store regions` — expect 6 tests to pass: regions in any order, the later over the earlier, halved to a tile; each sample's type halved to its nearest; pixels never written refused at the finish; a region inside its picture; halving's levels; annotations on a frame of any size.
- [ ] `cargo test -p tetera-workflows pyramid` — expect 3 to pass: a workflow's pyramid kept with its dataset, one cancelled half-way leaving nothing, and a compute run's kept with the dataset it names.
- [ ] `cargo run --release -p tetera-api --example large-pyramid` — expect the tiles' progress, 300 of them, with the server's memory beside each, never more than about 100 MiB over where it began. Then "Written in" about 25 s, "9 levels, from 40000 × 30000 to 157 × 118"; "The server's memory grew by at most" under 512 MiB; and "Each level checked at 117 points".
- [ ] The same with `-- --smoke` — expect 5 levels, down to 188 × 125, then `smoke: ok`.
- [ ] **Broken on purpose:** in `crates/tetera-store/src/artifact/write.rs`, in `finish`, make it `written.missing().filter(|_| false)`, so a gap is never seen. Expect `pixels_never_written_are_refused_at_the_finish_and_leave_nothing` to fail. Put it back. Then in `src/artifact/regions.rs`, take `.round()` out of `u8`'s and `u16`'s `of`, so the levels' means are cut instead of rounded. Expect `regions_in_any_order_…` and `each_samples_type_is_halved_to_its_nearest` to fail, and the smoke run to say "level 1 at (0, 0): [1, 86, 171], not [2, 87, 172]". Put it back with `git checkout crates`.
- **Result:** see the [notes](notes/P3.02d-large-pictures-as-artifacts.md#manual-test).

## P3.02d′: Large pictures as artifacts, from Python

- **Prerequisites:** Python 3.12 and uv, as for P2.04a; about 50 MB free on the disk. It needs no GPU.
- [ ] `cd python/tetera-ext && uv run --locked pytest -q -k by_regions` — expect 3 tests to pass: a pyramid begun by its size and given a region at a time; one dropped when the code in its `with` fails; and one collected whole in a test.
- [ ] `TETERA_PYTHON=1 cargo test -p tetera-ext --lib region` — expect 4 to pass, among them `a_workers_region_comes_through_memory_made_for_it_alone` and `a_workflows_pyramid_by_regions_comes_through_memory_made_for_each_region`.
- [ ] `cargo run --release -p tetera-api --example large-pyramid -- --python` — expect the tiles' progress, 300 of them; "Written in" about 30 s, "9 levels, from 40000 × 30000 to 157 × 118"; "The server's memory grew by at most" under 512 MiB; "The Python worker held at most" about 150 MiB; and "Each level checked at 117 points".
- [ ] `TETERA_PYTHON=1 cargo run -p tetera-api --example large-pyramid -- --smoke` — expect `fixture.py_mosaic` to write 24 tiles, then `smoke: ok`.
- [ ] **Broken on purpose:** in `crates/tetera-ext/src/worker/drafts.rs`, in `pixels`, make the memory match on the artifact alone: `let asked = |m: &mut Memory| m.id == *id;`. Expect `TETERA_PYTHON=1 cargo test -p tetera-ext --lib artifacts` to fail three tests: memory made for one region taken for another, at the host and from Python, and P2.07a″'s part given in memory made for another. Put it back with `git checkout crates`.
- **Result:** see the [notes](notes/P3.02d2-large-pictures-from-python.md#manual-test).

## P3.02e: The stitch workflow

- **Prerequisites:** about 2 GB free on the disk, and 3 GB of memory for the full run. The full run wants the GPU; the smoke run needs neither the GPU nor Python.
- [ ] `cargo test -p tetera-sim --lib -- backlash own_error each_draw truly` — expect 5 tests to pass: an axis that moves stops half its backlash short, the way it moved, and homing clears it; each move draws its own error, the same from the same seed; each draw is from a standard normal; without errors, the stage is truly where it was sent; and a frame shows where the stage truly is, and records where it was sent.
- [ ] `cargo test -p ext-stitch` — expect all 35 tests to pass. The new ones: a pair's windows give the shift of its whole tiles; a window is the overlap and the search's reach; a colour's grey; the stage puts each tile where the geometry says; feathering's weights; a band's tiles; a band's regions; a band blended between its tiles' pixels.
- [ ] `cargo test -p tetera-ext --lib stitch` — expect 4 to pass: a 3 × 3 scan stitched, each tile within half a pixel, in bands as in one; a scan of one tile; a cancel half-way leaving no artifact; and what is refused.
- [ ] `cargo run --release -p tetera-api --features cuda --example stitch` — expect the calibration, "the pixel (0.243… µm) and the angle (0.5…°)"; a 5 × 5 scan; then "Stitched in" about 70 s, in 34 bands, a mosaic of about 25,300 × 17,000. "Of the 40 pairs", most used and a few unsure over glass, "0 missed". The server's memory "at most" about 1,100 MiB more. In the table, the stage's column a few pixels off, the stitch's under 0.1. The last line: "The 25 tiles on tissue: within 0.0… pixel of their truths, stitched".
- [ ] The same with `-- --smoke` — expect a 2 × 2 scan of 912 × 608 tiles on the CPU, unfocused, stitched in about half a second in release. Of the 4 pairs, about half are unsure, over glass. The tiles on tissue within about 0.3 pixel of their truths; one over glass "where the stage put it". Then `smoke: ok`.
- [ ] **Broken on purpose:** in `crates/tetera-sim/src/stage.rs`, in `erred`, take the backlash out: `error[k] = move_um * drawn(seed, n, k);`. Expect `cargo test -p tetera-sim --lib` to fail 2 tests: `with_backlash_an_axis_stops_half_of_it_short_the_way_it_moved`, the stage at 1,100 instead of 1,098.5; and `a_frame_shows_where_the_stage_truly_is_and_records_where_it_was_sent`. Expect `cargo test -p tetera-api --lib the_stage_errs` to fail too. Put it back. Then in `extensions/rust/ext-stitch/src/mosaic.rs`, in `Layout::over`, give each band only the tiles that start in it: `rows.contains(&reaches.start)`. Expect `cargo test -p ext-stitch` to fail `a_bands_tiles_are_those_over_its_rows`, rows 79 to 81 given tiles 2 and 3 alone; and `cargo test -p tetera-ext --lib stitch` to fail `a_scan_is_stitched_each_tile_within_a_pixel_and_in_bands_as_in_one`: "the bands make the same mosaic as one". Put it back with `git checkout crates extensions`.
- **Result:** see the [notes](notes/P3.02e-the-stitch-workflow.md#manual-test).

## P3.03a: Deep-zoom tiles

- **Prerequisites:** about 2 GB free on the disk, and 3 GB of memory for the full run. The full run wants the GPU; the smoke run needs neither the GPU nor Python.
- [ ] `cargo test -p tetera-store --lib read::` — expect 3 tests to pass: an artifact found by its ID alone once it is finished, and only a pyramid read by regions; a pyramid's regions read back, each level's, and halved as its levels were made, in 8-bit, 16-bit and float; and what isn't in a level refused.
- [ ] `cargo test -p tetera-api --lib zoom::` — expect 7 to pass: Deep Zoom's levels down to a pixel, with the pyramid's found among them; a path read to its end; the DZI file; a look on 16-bit and float samples; every tile of every level against the pyramid's pixels, to the edges, and some over HTTP; levels a pyramid lacks made by averaging, through a look; and what isn't a pyramid's tile refused.
- [ ] `cargo run --release -p tetera-api --features cuda --example deep-zoom` — expect the calibration, a 5 × 5 scan and its stitch, as in `stitch`; then the DZI file, `<Size Width="25…" Height="16…"/>`; "Deep Zoom's levels 0 to 15; the pyramid has 8 of them"; a line for each level, those up to 7 "made by averaging", each "off at most" under 6, about 3 on the levels the pyramid has; and the last line, "316 tiles, each read from the pyramid: the median" about 0.9 ms on the server.
- [ ] The same with `-- --smoke` — expect a 2 × 2 scan stitched into a mosaic of about 1,740 × 1,160; levels 0 to 11, the pyramid having 4; and `smoke: ok`.
- [ ] **Broken on purpose:** in `crates/tetera-api/src/zoom/levels.rs`, in `tile`, put each tile at its block's corner: `let at = tile.map(|t| (t / per) * TILE);`. Expect `cargo test -p tetera-api --lib zoom::` to fail 3 tests, `each_levels_tiles_are_the_pyramids_pixels_to_the_edges` among them. Put it back. Then in `block`, make a level from the first of the four blocks it halves alone: `for [dx, dy] in [[0u32, 0u32]] {`. Expect `levels_a_pyramid_lacks_are_made_and_16_bit_and_float_ones_shown_through_a_look` to fail. Put it back with `git checkout crates`.
- **Result:** see the [notes](notes/P3.03a-deep-zoom-tiles.md#manual-test).

## P3.03a′: Deep-zoom caches, and the page

- **Prerequisites:** as P3.03a's, and a browser on Windows for the page.
- [ ] `cargo test -p tetera-api --lib zoom::` — expect 13 to pass, P3.03a's 7 and 6 new: the cache's order and limit; blocks kept by their bytes; tiles as files, written whole, removed when dropped and emptied at the start, and a folder that can't be emptied an error; the limits by default; over HTTP, a tile read, then kept, its neighbour cut from its block, another look, and a deleted artifact's tile not served; and both limits kept to, the least lately used dropped first.
- [ ] `cargo run --release -p tetera-api --features cuda --example deep-zoom -- --page` — expect P3.03a's lines, then "316 tiles, the server's time by where each came from": `read` about 245 tiles at about 1.1 ms, `chunk` about 70 at about 0.35 ms, and `kept` 316 at under 0.1 ms; "The first time, the median" about 1 ms; then "The page: http://localhost:…/?dzi=…".
- [ ] Open that address in a browser on Windows — expect the whole mosaic, fit to the window, and "25325 × 16997 · level 11 of 15" or near it in the corner. Zoom in with the wheel to the section's cells, past 1 : 1 to its pixels; drag to pan; press 0 to fit it again. Expect each new part to show blurred at once and then sharp, no seams between tiles, and no "failed" in the corner. Press Enter in the terminal to stop.
- [ ] The same with `-- --smoke` — expect P3.03a's smoke lines, the times by kind, the page's address, and `smoke: ok`.
- [ ] **Broken on purpose:** in `crates/tetera-api/src/zoom/cache.rs`, in `Lru::put`, never drop anything: `while self.used + bytes > u64::MAX {`. Expect `cargo test -p tetera-api --lib zoom::` to fail 4 tests, `what_is_kept_stays_within_its_limits_the_least_lately_used_dropped_first` among them. Put it back. Then in `crates/tetera-api/src/zoom.rs`, in `answer`, leave the look out of a tile's key: `let key = (artifact.to_owned(), [0u64; 3], level, tile);`. Expect `a_tile_is_kept_and_says_so_and_a_deleted_artifacts_isnt_served` to fail, a tile of another look said to be `kept`. Put it back with `git checkout crates`.
- **Result:** see the [notes](notes/P3.03a2-deep-zoom-caches-and-the-page.md#manual-test).

## P3.03b: 2D deep zoom

- **Prerequisites:** as P3.03a's. The full run wants the GPU; the smoke run needs neither the GPU nor Python.
- [ ] `cargo test -p ext-deepzoom` — expect 2 to pass: a frame's bands, whole chunks within a region, and as many rows as asked up to what a region holds; and a pyramid's name by default, within 64 characters.
- [ ] `cargo test -p tetera-ext --lib deepzoom` — expect 2 to pass: a raw frame and frames through recipes, in 8 and 16 bits and floats, grey and colour, made into pyramids kept with the dataset, each largest level the frame's samples; and a frame past the last, four channels, blank names and bad bands refused, with a cancel leaving nothing.
- [ ] `cargo test -p tetera-store --lib export::` — expect 15 to pass, among them `an_export_written_by_another_is_named_once_whole_and_listed`.
- [ ] `cargo test -p tetera-api --lib zoom::` — expect 17 to pass, P3.03a′'s 13 and 4 new: a pyramid exported as a zip of its DZI file and every tile, in order and byte for byte as served, through a look too; a DZI export of what isn't the dataset's pyramid refused; an export's progress, and its stop; and the first tile of each hundredth, the only ones told.
- [ ] `cargo run --release -p tetera-api --features cuda --example deep-zoom -- --export` — expect `org.tetera.deepzoom` installed, the calibration, "Captured one frame"; "zoom.pyramid made it into a pyramid of [5472,3648] in 3 channels of "u8", in 2 band(s)"; the DZI file, `<Size Width="5472" Height="3648"/>`; "Exported in" a fraction of a second, about 2 MB; "The zip holds the DZI file and 459 tiles over Deep Zoom's 14 levels, each byte for byte as served"; and the page's address. With `--page` too, open it in a browser on Windows: the frame, the section in colour, at any zoom.
- [ ] Unzip the export, from the dataset's `exports/`, and open `image.dzi` in any Deep Zoom viewer — expect the same frame, without the server.
- [ ] The same with `-- --smoke --export` — expect a frame of 912 × 608 in 1 band, 25 tiles over 11 levels, and `smoke: ok`.
- [ ] **Broken on purpose:** in `crates/tetera-api/src/zoom/export.rs`, in `write`, number each level from the top: `zip.start_file(tile_file(levels.top() - level, tile), stored)`. Expect `a_pyramid_exports_as_a_zip_of_its_dzi_file_and_every_tile_as_served` to fail, its first tile `image_files/0/0_0.jpg`, not `image_files/10/0_0.jpg`. Put it back. Then in `extensions/rust/ext-deepzoom/src/lib.rs`, in `write`, put every band at the top: `[0, 0],` for `[0, rows.start],`. Expect `cargo test -p tetera-ext --lib deepzoom` to fail: "artifact "in colour" has pixels never written, the first at (0, 7)". Put it back with `git checkout crates extensions`.
- **Result:** see the [notes](notes/P3.03b-2d-deep-zoom.md#manual-test).

## P3.04a: Frames written behind, and what a dataset records

- **Prerequisites:** as P3.03b's. The full run wants the GPU; the smoke run needs neither, and runs Python's spiral with `TETERA_PYTHON=1` and uv.
- [ ] `cargo test -p tetera-workflows --lib instrument::` — expect 32 to pass, among them the writer behind's 4: frames queued while one is written, then written in order with their names; a write that fails said at the next `add`, and one after the last said at the finish; and a dataset dropped unfinished, written and cleared before the run ends. And the driver's: the stage's travel in `state`; a dataset's places, names and plan; and a frame that can't be written, said at the next `add`, at the finish and at the run's end, with no dataset left.
- [ ] `cargo test -p tetera-store --lib a_frame_written_with_metadata_or_a_name` — expect it to pass: a frame's name kept, and no `names` when none is named.
- [ ] `cargo test -p tetera-ext-sdk` — expect all to pass, among them `the_stages_travel_holds_a_place_or_says_which_coordinate_it_doesnt`.
- [ ] In `python/tetera-ext`, `uv run --locked pytest` — expect all to pass, among them `test_the_stages_travel_holds_a_place_or_says_which_coordinate_it_doesnt`.
- [ ] `cargo run --release -p tetera-api --features cuda --example workflows` — expect a spiral of 25 frames to succeed; "its frames named "point 1", "point 2" … "point 25"; its plan a "spiral" … µm apart"; "written behind the run: an add took" about 15 ms, against 200 to 400 ms for "the store writes such a frame", the more the busier the machine; and the cancelled spiral's frames kept within a second and a half.
- [ ] The same with `-- --smoke`, and `TETERA_PYTHON=1` — expect the same of 6 frames, in Rust and in Python, and `smoke: ok`.
- [ ] **Broken on purpose:** in `crates/tetera-workflows/src/instrument/behind.rs`, in `add`, replace `return Err(self.failed());` with nothing, so that a frame that couldn't be sent counts as added. Expect `cargo test -p tetera-workflows --lib instrument::` to fail: `a_write_that_fails_is_said_at_the_next_add_and_the_writing_ends`, the next `add` answering 3, and `a_frame_that_cant_be_written_is_said_at_the_next_add_or_the_finish_and_leaves_no_dataset`, answering 2. Put it back with `git checkout crates`.
- **Result:** see the [notes](notes/P3.04a-frames-written-behind.md#manual-test).

## P3.04b: Raster and position scans

- **Prerequisites:** as P3.04a's. The full run wants the GPU; the smoke run needs neither.
- [ ] `cargo test -p ext-scans` — expect all 10 to pass: the grid, covering and centred; its tiles row by row up y, each along +x, and their names; the autofocus's schedule; and a raster's parameters and a list of places refused, each said.
- [ ] `cargo test -p tetera-ext --lib scans::` — expect all 6 to pass: a raster of 3 × 2, every move, focus, frame and name in order, each row's start come to from 20 µm below; focused every 2 tiles, one finding nothing; three places, at the start's z, their own, and the last focus; what is beyond the stage's travel refused before any move; a list not fit to take refused before the run; and a cancel.
- [ ] `cargo run --release -p tetera-api --features cuda --example scans` — expect the calibration, as in `stitch`; "Scanned 5 × 5 tiles" and "Rastered [5,5] tiles"; a tile along a row about 690 ms for both, and the raster's return to a row's start 0.8 to 1.4 s; the stage's error in x about ± 1.0 µm for the snake and ± 0.2 µm for the raster; both stitched, 36 pairs used and 4 unsure, each tile on tissue within 0.05 pixel of its truth; then ten places written and printed, two given a z of about 1,017.7 µm, and each taken within half the depth of field, 7.87 µm, of 1002 µm. One near the section's edge may have no focus, which is said. About 5 minutes.
- [ ] The same with `-- --smoke` — expect 2 × 2 tiles each, the raster's x error's σ under half the snake's, both stitched within a pixel, three places, none focused, each at the start's z, the tiles' times printed but not compared, and `smoke: ok`.
- [ ] The same with `-- --places <file>`, a CSV of your own of `name,x,y,z` on the section about (8,000, 6,000) µm, z left empty — expect each place taken and named. Where its field is mostly tissue, within half the depth of field of the focus. Where it is under half tissue, autofocus may land further off, or find none; the example says which, and fails if one is beyond half.
- [ ] **Broken on purpose:** in `extensions/rust/ext-scans/src/raster.rs`, in `Grid::tiles`, take every other row backwards: replace `for col in 0..nx {` with `for k in 0..nx {` and, on the next line, `let col = if row % 2 == 1 { nx - 1 - k } else { k };`. Expect `cargo test -p ext-scans` to fail two tests, and `cargo test -p tetera-ext --lib scans::` two: the raster's second row taken from `r2c3`. Put it back with `git checkout extensions`.
- **Result:** see the [notes](notes/P3.04b-raster-and-position-scans.md#manual-test).
