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
- [ ] `cargo test -p stitching` — expect all 19 tests to pass: whole and fractional shifts with noise; a shift past the radius, not found, also when binned; glass dropped; an overlap too small; the pairs; a 4 × 4 scan; the search's radius, the window and the fraction; the synthetic slide; and the pictures.
- [ ] `cargo run --release -p stitching --example shifts` — expect 40 pairs: 32 over tissue, the worst about 0.11 pixel off; and 8 over glass, each marked "dropped" with a confidence under 0.1. The last line: "each pair over tissue is within 0.25 pixel, and each over glass is dropped".
- [ ] The same with `-- --seed 2`, then `-- --seed 3` — expect the same last line.
- [ ] The same with `-- --smoke` — expect the same last line, then `smoke: ok`.
- [ ] **Broken on purpose:** in `extensions/rust/stitching/src/correlate.rs`, make `fraction` return `0.0` on its first line, so no fraction of a pixel is found. Expect 4 tests to fail, `a_fraction_of_a_pixel_is_found_with_noise` among them, and the example to say "wrong:" for pairs over tissue. Put it back. Then in `src/lib.rs`, at the end of `shift`, make `kept: true`, so glass is never dropped. Expect `glass_is_dropped_and_a_blank_overlap_has_no_shift`, `a_shift_past_the_radius_is_not_found` and `over_a_scan_tissue_is_found_and_glass_dropped` to fail. Put it back with `git checkout extensions`.
- **Result:** see the [notes](notes/P3.02c-stitching-each-pairs-shift.md#manual-test).

## P3.02c′: Stitching: the solve

- **Prerequisites:** none beyond the build. It needs neither the simulator nor the GPU.
- [ ] `cargo test -p stitching` — expect all 27 tests to pass. The new ones: shifts that agree, fitted exactly; a wrong shift dropped, at 3 and at 20 pixels; without Huber's weights, a 3-pixel error spread and kept; a tile with no kept pair where the stage put it; two groups, each where the stage puts it on average; a surer pair missing less; conjugate gradients on a chain; and a 4 × 4 scan with a pair made wrong.
- [ ] `cargo run --release -p stitching --example solve` — expect 25 tiles: 21 on tissue, the worst about 0.06 pixel off once the common shift is taken out; the 4 corners "over glass: where the stage put it", with the same error in both columns; "1 dropped as missed", the pair made wrong, missed by about 12 pixels; and the used pairs missing by under 0.1 pixel. The last line: "each tile on tissue is within 0.5 pixel, each over glass is where the stage put it, and 2,0–2,1, made wrong, was dropped".
- [ ] The same with `-- --seed 2`, then `-- --seed 3` — expect the same last line.
- [ ] The same with `-- --smoke` — expect the same last line, for 2,1–2,2, then `smoke: ok`.
- [ ] **Broken on purpose:** in `extensions/rust/stitching/src/solve.rs`, in `solve`, make the drop never happen: `Some((k, miss)) if false && miss > options.drop_over`. Expect `a_wrong_shift_is_dropped` and `over_a_scan_tiles_on_tissue_are_placed_and_a_wrong_pair_is_dropped` to fail, and the example to say "wrong: … made 15 pixels wrong, was kept". Put it back. Then cut no weights: `if false && miss > options.huber`. Expect `a_wrong_shift_is_dropped` to fail, the 3-pixel error missing by only 1.25. Put it back with `git checkout extensions`.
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
- [ ] `cargo test -p stitching` — expect all 35 tests to pass. The new ones: a pair's windows give the shift of its whole tiles; a window is the overlap and the search's reach; a colour's grey; the stage puts each tile where the geometry says; feathering's weights; a band's tiles; a band's regions; a band blended between its tiles' pixels.
- [ ] `cargo test -p tetera-ext --lib stitch` — expect 4 to pass: a 3 × 3 scan stitched, each tile within half a pixel, in bands as in one; a scan of one tile; a cancel half-way leaving no artifact; and what is refused.
- [ ] `cargo run --release -p tetera-api --features cuda --example stitch` — expect the calibration, "the pixel (0.243… µm) and the angle (0.5…°)"; a 5 × 5 scan; then "Stitched in" about 70 s, in 34 bands, a mosaic of about 25,300 × 17,000. "Of the 40 pairs", most used and a few unsure over glass, "0 missed". The server's memory "at most" about 1,100 MiB more. In the table, the stage's column a few pixels off, the stitch's under 0.1. The last line: "The 25 tiles on tissue: within 0.0… pixel of their truths, stitched".
- [ ] The same with `-- --smoke` — expect a 2 × 2 scan of 912 × 608 tiles on the CPU, unfocused, stitched in about half a second in release. Of the 4 pairs, about half are unsure, over glass. The tiles on tissue within about 0.3 pixel of their truths; one over glass "where the stage put it". Then `smoke: ok`.
- [ ] **Broken on purpose:** in `crates/tetera-sim/src/stage.rs`, in `erred`, take the backlash out: `error[k] = move_um * drawn(seed, n, k);`. Expect `cargo test -p tetera-sim --lib` to fail 2 tests: `with_backlash_an_axis_stops_half_of_it_short_the_way_it_moved`, the stage at 1,100 instead of 1,098.5; and `a_frame_shows_where_the_stage_truly_is_and_records_where_it_was_sent`. Expect `cargo test -p tetera-api --lib the_stage_errs` to fail too. Put it back. Then in `extensions/rust/stitching/src/mosaic.rs`, in `Layout::over`, give each band only the tiles that start in it: `rows.contains(&reaches.start)`. Expect `cargo test -p stitching` to fail `a_bands_tiles_are_those_over_its_rows`, rows 79 to 81 given tiles 2 and 3 alone; and `cargo test -p tetera-ext --lib stitch` to fail `a_scan_is_stitched_each_tile_within_a_pixel_and_in_bands_as_in_one`: "the bands make the same mosaic as one". Put it back with `git checkout crates extensions`.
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

## P3.05a: The section's surface, seen

- **Prerequisites:** as P3.04b's. The full run and the GPU's tests want the GPU; the smoke run needs neither.
- [ ] `cargo test -p tetera-sim --lib -- surface:: levels:: camera::tests::its_focus_is_held` — expect 10 to pass: the surface's height, 0 at the pivot, and its range over a box holding every height in it; a surface too steep or too bowed refused; the levels that cover a frame, and their weights summing to one; each pixel blurred for its own height within the blend's tolerance; a flat section drawn as before, bit for bit; a frame across a tilt sharp where its surface is in focus; and the camera's focus held about the section where the frame looks.
- [ ] `TETERA_CUDA=1 cargo test -p tetera-sim --features cuda --lib gpu::` — expect all to pass, among them `a_flat_section_is_drawn_on_the_gpu_as_before_bit_for_bit`, and `a_tilted_and_bowed_section_on_the_gpu_is_the_cpus_twin`, each case within 5 × 10⁻⁵ of the light. With `-- --nocapture`, `a_full_field_on_a_tilted_section_on_the_gpu_takes_its_time` prints a full field's time, flat, at the default surface and at 5 µm a mm: at the defaults about 14 ms at 10× and 32 ms at 20×.
- [ ] `cargo test -p tetera-api --lib -- a_sample_is_loaded truths_the_simulator simulation_loads` — expect 3 to pass: a sample's surface the truths' or its own, tilted about the start; a surface out of range refused, in the truths and over HTTP; `Truths::ideal()` flat and the default not.
- [ ] `cargo run --release -p tetera-api --features cuda --example surface` — expect the camera on the GPU at 20×, its depth of field 3.40 µm; two places 2 mm apart, each field mostly tissue, autofocus at each within 0.25 of the depth of field of the section's middle there, the second about 10 µm higher; "the two 2 mm apart: 9.99 µm apart, against the tilt's 10.00", within a quarter of the depth of field. Then a frame 657 µm across rising 13.1 µm, "about 17 levels", taken in about a second against about 200 ms flat; and each eighth's ratio, about 1.3 1.9 1.7 1.2 0.9 0.4 0.5 0.7: the left quarter's eighths over 1.3, the right's under 1 / 1.3. `exit 0`. About a minute.
- [ ] The same with `-- --smoke` — expect the camera on the CPU, 912 × 608; the two foci 9.95 µm apart against 10.00; a frame 109 µm across rising 2.2 µm, about 4 levels; each eighth's ratio falling from about 1.1 to about 0.9, left to right; and `smoke: ok`.
- [ ] **Broken on purpose:** in `crates/tetera-sim/src/levels.rs`, in `weight`, replace `(1.0 - t.abs()).max(0.0)` with `(1.0 - 0.5 * t.abs()).max(0.0)`, each level's hat twice as wide, so that the weights sum to more than one. Expect `cargo test -p tetera-sim --lib -- levels:: camera::tests::its_focus_is_held` to fail 3 tests: `each_height_is_weighed_between_the_two_levels_either_side_and_the_weights_sum_to_one`, `each_pixel_is_blurred_for_its_own_height_within_the_blends_tolerance`, its blend within about 0.36 of the light, and `its_focus_is_held_about_the_section_where_the_frame_looks`. Put it back with `git checkout crates`. Then, in `heights`, replace `surface.height(x + dx, y + dy) as f32` with `-surface.height(x + dx, y + dy) as f32`, so that the camera sees the tilt the wrong way. Expect the same to fail 3 tests: `each_pixel_has_the_height_under_its_middle`, `each_pixel_is_blurred_for_its_own_height_within_the_blends_tolerance`, and `a_frame_across_a_tilt_is_sharp_where_its_surface_is_in_focus`. Put it back; then, in `crates/tetera-compute/kernels/field.cu`, in `field_heights`, replace `tilt_x * (from_pivot_x + ox)` with `-tilt_x * (from_pivot_x + ox)`; expect `TETERA_CUDA=1 cargo test -p tetera-sim --features cuda --lib gpu::` to fail `a_tilted_and_bowed_section_on_the_gpu_is_the_cpus_twin`. Put it back with `git checkout crates`.
- **Result:** see the [notes](notes/P3.05a-the-sections-surface-seen.md#manual-test).

## Between phases: defocus blurs the light

- **Prerequisites:** as P3.05a's. The GPU's tests and the full run want the GPU.
- [ ] `cargo test -p tetera-sim --lib -- optics::tests::defocus optics::tests::motion` — expect 3 to pass: a field all tissue at 10× keeping its mean light within 2 × 10⁻⁴ from 12 µm below focus to 12 above, its binned green's normalised variance highest in focus; and a moving frame the mean of the still ones along its path.
- [ ] `TETERA_CUDA=1 cargo test -p tetera-compute --features cuda --lib -- field` and `TETERA_CUDA=1 cargo test -p tetera-sim --features cuda --lib gpu::` — expect all to pass: the GPU's light resampled, blurred and lit, and its fields the CPU's twins, flat and across P3.05a's levels.
- [ ] `cargo run --release -p tetera-api --features cuda --example scans` — expect its ten places, on the default surface, each autofocused within about 0.02 of the depth of field of the true focus, and `exit 0`. About five minutes.
- [ ] **Broken on purpose:** in `crates/tetera-sim/src/optics.rs`, in `field_moving`, replace `let blurred = blur(&resampled, s.width, s.height, &gaussian(at_level[i].sigma));` with `let od: Vec<[f32; 3]> = resampled.iter().map(|t| t.map(density)).collect(); let blurred: Vec<[f32; 3]> = blur(&od, s.width, s.height, &gaussian(at_level[i].sigma)).iter().map(|d| d.map(|d| 10f32.powf(-d))).collect();`, the density blurred, as before the fix. Expect `cargo test -p tetera-sim --lib -- optics::tests::defocus optics::tests::motion` to fail 2 tests: the light 12 µm out of focus about 451 against 460 in focus, 1.9 % less; and the moving frame not the still ones' mean. Put it back with `git checkout crates`.
- **Result:** see the [notes](notes/defocus-blurs-the-light.md#tests).

## P3.05a′: The ground truth over HTTP

- **Prerequisites:** as P3.05a's. The full runs want the GPU; the tests and the smoke runs need neither.
- [ ] `cargo test -p tetera-api --lib -- ground_truth simulation_gives` and `cargo test -p tetera-sim --lib -- he::tests::its_tissue` — expect 8 to pass: the surface on a grid the sample's own, the pivot in focus at `section_z`; a fold doubling the depth to the middle; the mask 0 over glass, 1 over tissue and between at its edge; the nuclei the sample's own, each with its z; a grid or a region too large refused; the instrument's truth the camera's sample's, and none with no sample; and the same over HTTP.
- [ ] Run the server (`tetera-server`'s README), then `curl -X POST -H 'Content-Type: application/json' -d '{"region": {"x": [1900, 2100], "y": [1950, 2050]}, "step": 50}' http://127.0.0.1:8310/simulation/ground_truth` and `curl` the URL in its `Location` — expect `completed`, a grid of `[5, 3]` from `[1900.0, 1950.0]`, the middle point's `lower_face_z_um` 1,000.0 and `middle_z_um` 1,002.0 at the start, `tissue` between 0 and 1, and the nuclei in the region, each with its `z_um` a little above 1,000. With `"step": 0.1`, expect `error`, "invalid_argument … at most 250000".
- [ ] `cargo run --release -p tetera-api --features cuda --example surface` — expect what P3.05a's entry says, its places and the true surface now read over HTTP: two places 2 mm apart, each field mostly tissue, autofocus within 0.25 of the depth of field of the section's middle there, the two about 10 µm apart; a frame across a tilt of 20 µm a mm, sharper over its left quarter focused there, and over its right focused there. `exit 0`.
- [ ] The same with `-- --smoke` — expect the camera on the CPU, the two foci about 10 µm apart, and `smoke: ok`.
- [ ] `cargo run --release -p tetera-api --features cuda --example scans` — expect its ten places each autofocused within about 0.02 of the depth of field of the true focus, now read over HTTP, and `exit 0`. About five minutes.
- [ ] **Broken on purpose:** in `crates/tetera-api/src/ground_truth.rs`, in a nucleus's `z_um`, delete `+ sample.lower_face(n.centre.0, n.centre.1)`, its z without the surface under it. Expect `cargo test -p tetera-api --lib -- ground_truth` to fail `its_nuclei_are_the_samples_own_each_in_focus_where_its_surface_puts_it`, a nucleus about 5 µm too low. Put it back with `git checkout crates`.
- **Result:** see the [notes](notes/P3.05a2-the-ground-truth-over-http.md#manual-test).

## P3.05b: Tiled z-stack

- **Prerequisites:** as P3.05a′'s. The full run wants the GPU; the tests and the smoke run need neither.
- [ ] `cargo test -p ext-zstack` — expect 7 to pass: the tiles row by row up y and their names; the planes about the focus and the frames' names; the prediction, none before a focus, the nearest's with one or two, a plane with three or more, exact on a tilted plane and the least squares' through noisy ones; foci on a line, a column, a diagonal, nearly on a line, and at one place; the checks' schedule, at every tile until three foci, then every N, and after a miss either way; the parameters refused, each said.
- [ ] `cargo test -p tetera-ext --lib zstack` — expect 6 to pass, the workflow run from its library on a pretend instrument with a tilted section: 4 × 4 stacks, each about its tile's true focus, with 7 autofocus runs, the first three the stock search and each check after about its prediction ±2 depths of field; a tile with no focus, its stack about its guess; a check that misses forcing the next; a short check too flat followed by the stock search; the travel and a missing objective refused before the first move; a cancel.
- [ ] `cargo test -p tetera-workflows --lib -- autofocus_searches_about the_stock_autofocus its_state_is_the_instruments a_dataset_has_the_cameras_frames` and `uv run --locked --directory python/tetera-ext pytest -k "each_call or saved_dataset"` — expect autofocus's options passed on, those out of bounds refused before the stage moves, the depth of field in the state, and the plan in `dataset_info`, in Rust and in Python.
- [ ] `cargo run --release -p tetera-api --features cuda --example tiled-stack` — expect a 4 × 4 grid of 11-plane stacks at 20×, 2 mm along x from the start on a section tilted 5 and 3 µm a mm, each tile autofocused or predicted, its true focus between 0.33 and 0.67 of its stack, fewer than 16 autofocus runs, and most stacks about the first tile's focus outside their middle third. `exit 0`.
- [ ] The same with `-- --smoke` — expect 3 × 2 tiles of 5 planes on the CPU, each true focus in its middle third, 4 autofocus runs, and `smoke: ok`.
- [ ] **Broken on purpose, the plane's fit:** in `extensions/rust/ext-zstack/src/track.rs`, `plane`, change `mz + a * dx + b * dy` to `mz + a * dx`, the tilt in y dropped. Expect `cargo test -p ext-zstack` to fail `the_focus_is_none_before_one_is_found_then_the_nearest_tiles_then_a_planes`, and `cargo test -p tetera-ext --lib zstack` to fail `each_tiles_stack_is_about_its_focus_tracked_with_fewer_autofocus_runs_than_tiles`: the third row's check misses, and forces one more. Put it back with `git checkout extensions`.
- [ ] **Broken on purpose, the forced check:** in `Tracker::due`, delete `|| self.missed`. Expect `a_check_is_due_until_a_focus_is_found_every_so_many_tiles_and_after_a_miss` to fail, and in `tetera-ext`, `a_check_that_misses_forces_the_next_tile_to_be_checked` and `each_tiles_stack_is_about_its_focus_tracked_with_fewer_autofocus_runs_than_tiles`. Put it back with `git checkout extensions`.
- **Result:** see the [notes](notes/P3.05b-tiled-z-stack.md#manual-test).

## P3.06a: Depth from focus

- **Prerequisites:** as P3.05b's. The full run wants the GPU, for the camera; the workflow runs on the CPU. The tests and the smoke run need neither.
- [ ] `cargo test -p ext-depth` — expect 19 to pass: the luma's weights; the modified Laplacian on stripes, a saddle and a point, the sum-modified-Laplacian of a point 8 at it; a spacing of 2 finding more of stripes 2 pixels wide than a spacing of 1, and neighbours past the edge the edge's; the spacing's default, λ / NA in pixels, 11 at 20× and 8 at 10×, held from 1 to 50; the window's sum against the sum by hand; the Gaussian fit exact on Gaussians, 0 on a symmetric, flat or bending-up curve, held to half a plane; the peaks a plane at a time equal to the whole curve's, ties to the first; an uneven step; a peak at either end marked, and one under the least confidence, kept at exactly it; the confidence, `1 − floor / peak`; the blend's weights; each half of a stack from its sharp plane; the parameters, their defaults and bounds; the stack sorted by z, a tile's frames by name, and stacks refused.
- [ ] `cargo test -p tetera-ext --lib depth` — expect 4 to pass, the workflow run from its library on a pretend 9-plane stack of a section sloping 6 µm beside glass: each frame read twice, the progress rising to 0.5 then 1; the depth within a tenth of the step of the slope, the glass marked, the picture sharper than every plane; a tiled stack refused without a tile, and a tile's frames alone read; a cancel while blending, nothing kept; a stack that moves across, and a recipe's frame of the wrong size, refused.
- [ ] `cargo run --release -p tetera-api --features cuda --example depth` — expect a 21-plane stack of a section tilted 20 and 10 µm a mm, at 20×, in a field 60 to 90 % tissue; `depth.map` with its second differences 11 pixels apart; over tissue, about a sixth marked and the median error of the rest about 0.17 µm, a tenth of the step; over glass, more than 90 % marked; the all-in-focus picture about 1.1 times as sharp as the sharpest plane. `exit 0`. About three minutes.
- [ ] The same with `-- --smoke` — expect 9 planes on the CPU, the median error within half a step, the picture as sharp as the sharpest plane within 2 %, and `smoke: ok`.
- [ ] **Broken on purpose, the fit's peak:** in `extensions/rust/ext-depth/src/depth.rs`, `gaussian_peak`, change `(l0 - l2)` to `(l2 - l0)`, the refinement turned the wrong way. Expect `cargo test -p ext-depth` to fail `the_gaussian_through_three_points_finds_a_gaussian_s_peak`, `a_gaussian_curve_s_depth_is_its_peak_along_the_planes_own_z` and `an_uneven_step_turns_the_refinement_into_micrometres_by_the_step_on_its_side`, and `cargo test -p tetera-ext --lib depth` to fail `a_stack_s_depth_follows_the_section_and_the_glass_is_marked`, a depth about 2 µm off. Put it back.
- [ ] **Broken on purpose, the marking of glass:** in `Peaks::depths`, change `if inside && c >= least {` to `if inside {`, the confidence ignored. Expect `a_peak_at_either_end_or_one_too_low_is_marked` to fail, and in `tetera-ext`, `a_stack_s_depth_follows_the_section_and_the_glass_is_marked`, a pixel over the glass given a depth. Put it back.
- **Result:** see the [notes](notes/P3.06a-depth-from-focus.md#manual-test).

## P3.06b: Depth from focus on the GPU

- **Prerequisites:** as P3.06a's, and the GPU with `nvcc`, for the kernels.
- [ ] `cargo test -p ext-depth` — expect 20 to pass: P3.06a's, the window's sum by hand for frames up to 200 rows, across its bands of 64; and the picture from the colours each pixel keeps the same, bit for bit, as the blend of every plane.
- [ ] `cargo test -p tetera-ext --lib depth` — expect 5 to pass: each frame read once, the progress told once a plane up to 1; a cancel while measuring, nothing kept; without a GPU, `auto` on the CPU with `cpu_because`, and `gpu` failing with the host's reason, *the server lends no GPU*.
- [ ] `TETERA_CUDA=1 cargo test -p tetera-ext --features cuda --lib depth workflows` — expect, besides those, the GPU's maps the CPU's twins at three settings; a stack too big for a 256 KiB budget, on the CPU with `auto` and refused with `gpu`; a cancel on the GPU, its buffers freed; a workflow lent the GPU only if its extension asks, its buffers freed at the run's end and at a cancel.
- [ ] `cargo run --release -p tetera-api --features cuda --example depth -- --gpu` — expect P3.06a's run, then the same stack on the GPU and the CPU: the same pixels marked, the depths within a hundredth of a step, the picture within a level, and the GPU's computing faster, about twice as fast on the RTX A2000. `exit 0`. About four minutes.
- [ ] The same with `-- --smoke --gpu` — expect *`--gpu` needs the GPU, which the smoke run hasn't*, and P3.06a's smoke run, `smoke: ok`.
- [ ] **Broken on purpose, the buffers' release:** in `crates/tetera-ext/src/workflows.rs`, `run_workflow`, after `let work = call.work.take()…`, add `std::mem::forget(std::mem::take(&mut call.buffers));`, the run's buffers never freed. Expect `TETERA_CUDA=1 cargo test -p tetera-ext --features cuda --lib workflows` to fail `lent_the_gpu_a_workflow_uses_its_buffers_and_the_run_frees_them`, 1,024 bytes left in use, and `a_runs_buffers_live_until_it_ends_and_are_freed_when_it_is_cancelled`, 4,096. Put it back.
- **Result:** see the [notes](notes/P3.06b-depth-from-focus-on-the-gpu.md#manual-test).

## P3.07a: Volumes in levels

- **Prerequisites:** a build; `uv` for Python's tests.
- [ ] `cargo test -p tetera-store volume` — expect 6 to pass. They check:
  - the levels' rule at 50×, just either side of √2, for voxels of unknown size, for a single plane, down to 256 a side, and at most 24 levels;
  - a colour volume written plane by plane, last plane first, each level as halving makes it, its axes `c, z, y, x` and its chunks a plane deep;
  - 16-bit and float volumes, of deep voxels and of cubes;
  - boxes at an edge, and boxes not in their level refused;
  - other kinds of artifact refused, and so are levels given and 2 channels.
- [ ] `cargo test -p tetera-ext --lib artifact` — expect 26 to pass. Among them:
  - a workflow's colour volume, written plane by plane into the store, with its levels and voxels;
  - a plane held only while it is written, and a plane given twice refused;
  - a region refused, and a volume short of a plane refused at its finish, leaving nothing;
  - a node's volume kept when its run ends.
- [ ] `TETERA_PYTHON=1 cargo test -p tetera-ext --lib python_artifacts` — expect 9 to pass, a Python workflow's colour volume in the store among them.
- [ ] `cd python/tetera-ext && uv run --frozen pytest -q tests/test_artifacts.py` — expect 26 to pass. Among them: a colour volume, each plane taken only once the one before was given; and a plane unlike the first, which drops the volume.
- [ ] `cargo run --release -p tetera-api --example large-pyramid -- --volume` — expect:
  - 2.52 GB written plane by plane, the server's memory growing by about 80 MiB, under 512;
  - 4 levels: 2048 × 2048 × 200, 1024 × 1024 × 200, 512 × 512 × 200 and 256 × 256 × 100, the last with each voxel 8 × 8 × 2 of the finest;
  - each level checked at 17 points.

  About a minute with the build.
- [ ] The same with `-- --smoke --volume` — expect 4 levels down to 150 × 100 × 12, and `smoke: ok`.
- [ ] **Broken on purpose, the z-halving rule:**
  - In `crates/tetera-store/src/artifact/kinds.rs`, in `volume_levels`, change `let deeper = cube && d > 1;` to `let deeper = d > 1;`, so that z is halved at every level.
  - Expect `cargo test -p tetera-store volume` to fail `z_is_halved_once_the_voxels_are_near_cubes` and `each_samples_type_is_halved_to_its_nearest_through_planes_and_levels`.
  - Expect `cargo test -p tetera-ext --lib artifact` to fail `a_workflows_volume_goes_to_the_store_a_plane_at_a_time`.
  - Expect the smoke run to stop, its levels not the ones expected.
  - Put it back.
- **Result:** see the [notes](notes/P3.07a-volumes-in-levels.md#manual-test).

## P3.07a′: Volumes over HTTP

- **Prerequisites:** a build.
- [ ] `cargo test -p tetera-api --lib volume` — expect 5 to pass. They check:
  - the header's every field in its place, read back, and what isn't one refused;
  - a box cut at the volume's edge, and the finest level that holds it in so many voxels, each end rounded out;
  - `meta`; a slice along each axis and of a coarser level; a brick of the whole, and one past its budget at the next level; and a box past the edge, cut: each against the voxels kept;
  - 16-bit voxels through the look and as they are, and floats;
  - a volume still being written, an image, and slices, boxes, budgets and looks not in the volume or not right, refused.
- [ ] `cargo test -p tetera-store volume` — expect 6 to pass, the reader's own.
- [ ] `cargo run --release -p tetera-api --example volume-routes` — expect:
  - a 512 × 512 × 512 colour volume written, of 3 levels: 512 × 512 × 512, 256 × 256 × 512 and 128 × 128 × 256;
  - a slice along each axis, each voxel as written;
  - a brick of the whole at up to 512³ voxels, 403 MB, each voxel as written, in under a second;
  - the whole at the default budget at level 2, and a box past the edge cut to 40 × 30 × 20, each checked at 9 points.

  About a minute with the build.
- [ ] The same with `-- --smoke` — expect 2 levels, the whole asked for in the second's voxels coming at level 1, and `smoke: ok`.
- [ ] **Broken on purpose, the brick's level choice:**
  - In `crates/tetera-api/src/volume.rs`, in `level_for`, change `levels.iter().enumerate().find_map(` to `levels.iter().enumerate().rev().find_map(`, so that the coarsest level that holds the box is taken, not the finest.
  - Expect `cargo test -p tetera-api --lib volume` to fail `a_box_is_cut_at_the_edge_and_served_at_the_finest_level_that_holds_it` and `slices_and_bricks_are_the_voxels_kept`.
  - Expect the smoke run to stop at the brick of 512³ voxels, served at level 1, not 0.
  - Put it back.
- **Result:** see the [notes](notes/P3.07a2-volumes-over-http.md#manual-test).

## P3.07b: 3D volume

- **Prerequisites:** as P3.06a's. The full run wants the GPU, for the camera; the workflow runs on the CPU. The tests and the smoke run need neither.
- [ ] `cargo test -p ext-volume` — expect 7 to pass. They check:
  - absorbance on known values: white 0, black 3, mid-grey 0.6658, sRGB's curve either side of its knee, and the cap;
  - a pixel's density the mean of its channels';
  - the step, even within 5 % or refused;
  - the crop: rounded out to the pixels it touches, its planes those within it, cut at the sides, and refused when it keeps nothing;
  - a plane cropped, and the parameters.
- [ ] `cargo test -p tetera-ext --lib tests::volume` — expect 5 to pass, `volume.make` run from its library on a pretend stack taken from the top down and read back from a real store:
  - in colour, every voxel its frame's pixel from the lowest plane, the voxel 0.25 µm across and 0.5 deep;
  - as absorbance, each voxel its pixel's mean density;
  - a tile's stack, cropped;
  - an uneven stack, one plane and a crop that keeps nothing refused before a plane is read;
  - a plane of the wrong size, and a cancel, keeping no volume.
- [ ] `cargo test -p ext-depth` — expect 21 to pass, its stack now the SDK's.
- [ ] `cargo run --release -p tetera-api --features cuda --example volume` — expect:
  - a field of 265 × 176 µm, all tissue, its pixel 0.048 µm, and a stack of 21 planes 0.5 µm apart about the focus;
  - each volume, absorbance and colour, of 5,472 × 3,648 × 21 voxels made in about 20 s, of 6 levels down to 171 × 114 × 6, its voxel 0.048 × 0.5 µm;
  - 40 nuclei, each sharper at its true depth than 4 planes either side, about 1.7 times at the median, and some 36 sharpest within a plane of it;
  - a slice along z, 60 MB, in about 150 ms, and the whole at the default budget at level 3.

  `exit 0`. About a minute and a half with the build.
- [ ] The same with `-- --smoke` — expect 9 planes on a 96 × 72 sensor, each volume's voxel 0.048 × 0.5 µm, the nuclei skipped as the field is too small, and `smoke: ok`.
- [ ] **Broken on purpose, the voxel's depth:**
  - In `extensions/rust/ext-volume/src/workflow.rs`, in `MakeVolume::run`, change `z_step_um: Some(step),` to `z_step_um: Some(about.pixel_size_um),`, so that the voxel is made a cube.
  - Expect `cargo test -p tetera-ext --lib tests::volume` to fail `a_stack_becomes_a_volume_from_its_lowest_plane_its_voxel_the_pixel_by_the_step`, the volume's voxel 0.25 µm deep, not 0.5.
  - Expect the smoke run to stop at the absorbance volume, *a voxel Some(0.048) × 0.048 µm, not the stack's 0.048 × 0.5*.
  - Put it back.
- **Result:** see the [notes](notes/P3.07b-3d-volume.md#manual-test).

## P3.07b′: The volume's page

- **Prerequisites:** as P3.07b's, and a browser on Windows. The full run wants the GPU, for the camera.
- [ ] `cargo run --release -p tetera-api --features cuda --example volume -- --page` — expect P3.07b's run, then the page's two addresses, in colour and as absorbance, its densities from about 0.8 to 1.4 shown black to white, and *press Enter to stop*.
- [ ] Open the colour address in a browser on Windows. Expect:
  - three slices of the coarsest level, 171 × 114 × 6, through its middle: along z at the top left, along x beside it, along y beneath it, each line where the other two cross it;
  - the slices along x and y thin, the stack's true 10 µm against its 265 µm; *z stretched* at 10× makes them some 300 pixels deep;
  - a click on the slice along z moving the crosshairs there, and the slices along x and y drawn through that point; a click on either of those moving z;
  - *level* 0, the finest, 5,472 × 3,648 × 21, drawn in under a second, the point kept where it was;
  - the sliders moving each.
- [ ] Open the absorbance address. Expect the same, in grey, the nuclei brightest, as densest, and the palest tissue dark. Remove `&black=…&white=…` from it: the tissue grey and washed out, a density of 1 at white.
- [ ] Press Enter in the terminal — expect `exit 0`, and the page gone.
- [ ] The same with `-- --smoke` — expect `smoke: ok`, the page and a slice through its server checked.
- [ ] **Broken on purpose, the page's server's passing on:**
  - In `crates/tetera-api/examples/http/mod.rs`, in `pass_on`, change `if path == "/" || path.starts_with("/?") {` to `if path.starts_with('/') {`, so that the page is served for every path and nothing is passed on.
  - Expect `volume -- --smoke` and `deep-zoom -- --smoke` each to stop, *the page's server doesn't serve the page and the service*.
  - Put it back.
- **Result:** see the [notes](notes/P3.07b2-the-volumes-page.md#manual-test).

## P3.08: Object recognition

- **Prerequisites:** as P3.07b's, and uv; the network the first time, for the extension's libraries. The full run wants the GPU, for the camera.
- [ ] `uv run --locked pytest` in `extensions/python/ext-py-nuclei` — expect 45 to pass. They check:
  - the stains: sRGB's curve, the density's cap, the matrix, and each stain's amount from colours made of known amounts;
  - the nuclei a step at a time on pictures made by hand: Otsu's level and its floor, a hole filled and a speck removed at their sizes' edges, two touching discs split along their neck, and a part without a marker; the cells;
  - the measures in µm on a disc and an ellipse, the edge, and the outlines;
  - the node: its artifacts, fields drawn from known nuclei found against their own truth, sizes in µm², glass alone, too many nuclei, and parameters out of range.
- [ ] `cargo run --release -p tetera-api --features cuda --example nuclei` — expect:
  - `org.tetera.nuclei` installed, and a field of 653 × 435 µm, all tissue;
  - at 20×: some 840 nuclei found in about 13 s; of some 640 in focus, all but a few matched, none found that isn't a nucleus, F1 near 1; the median area some 20 % under the truth's;
  - at 50×: some 150 found in about 11 s; of some 64 in focus, all matched; the median area some 20 % under.

  `exit 0`. About a minute with the build.
- [ ] The same with `-- --smoke` and `TETERA_PYTHON=1` — expect a nucleus or none at each magnification, *too few nuclei to judge*, and `smoke: ok`; without `TETERA_PYTHON=1`, *Python skipped*.
- [ ] **Broken on purpose, the watershed's markers:**
  - In `extensions/python/ext-py-nuclei/segment.py`, in `nuclei`, change `seeds = markers(far, h_um)` to `seeds = measure.label(inside, connectivity=EIGHT)`, so that touching nuclei aren't split.
  - Expect the pytest run to fail 5, `test_two_touching_discs_are_split_along_their_neck` among them.
  - Expect the example still to pass, F1 a little lower: the simulator's nuclei seldom touch.
  - Put it back.
- [ ] **Broken on purpose, the area's units:**
  - In `extensions/python/ext-py-nuclei/measures.py`, change `area=float(region.area) * pixel_um**2,` to `area=float(region.area) * pixel_um,`.
  - Expect the pytest run to fail 6, `test_a_discs_measures_are_in_um_through_the_pixel` among them, and the example to stop, *at 20×, the median area … +547 %*.
  - Put it back.
- **Result:** see the [notes](notes/P3.08-object-recognition.md#manual-test).

## P3.09a: Histo scan: the overview and the tissue

- **Prerequisites:** as P3.07b's, and uv. The full run wants the GPU, for the camera.
- [ ] `cargo test -p ext-histo` — expect 23 to pass. They check:
  - the grid: as few tiles as cover the rectangle with the overlap, row by row, every other row backwards, from a corner away from the origin too; one across a rectangle narrower than a field; exactly 2,500, and more refused;
  - the overview: sRGB's curve both ways, a tile's pixels placed by the stage and the geometry from the overview's own corner, what falls before it left out, and overlaps averaged;
  - the glass's percentile, the density against it, and Otsu's level with its floor and against the long way;
  - the distances against a search; the closing against its definition at five radii, a gap and a bay at its width's edge, and no tissue lost;
  - holes and specks at their sizes' edges, the parts against union and find, each edge, and the regions merged;
  - the parameters, and the tissue found in made overviews: closed by its disc, its hole filled and its speck gone, its sizes through the pixel's area, and a pixel at the level glass.
- [ ] `cargo test -p tetera-ext --lib histo` — expect 3 to pass: the library loaded, and the workflow run on a pretend instrument, binned 2 × 2, a disc of tissue found where it lies; a slide of glass alone, with no tissue; and what it can't do refused before the first move.
- [ ] `cargo test -p tetera-workflows --lib` — expect 113 to pass, among them `the_default_darks_are_the_live_views_and_each_mode_at_12_bits_each_once`, `a_mode_is_a_binning_only_when_both_its_sides_are_the_whole_sensors_divided`, `a_run_bins_the_camera_as_asked_and_says_what_its_frames_are`, `a_datasets_frames_are_one_size_and_its_pixel_theirs`, and `after_a_run_that_fails_or_is_cancelled_the_camera_is_as_it_was`, binned 3 × 3 as well.
- [ ] In `python/tetera-ext`, `uv run --locked pytest` — expect 243 to pass, `test_each_call_and_its_answer` with `camera(binning=…)` among them.
- [ ] `cargo run --release -p tetera-api --features cuda --example histo-overview` — expect:
  - `org.tetera.histo` installed, and 10× calibrated;
  - a rectangle of 10.0 × 8.0 mm from (2000, 2000) µm, the focus found at (7000, 6000) µm;
  - the overview in about 33 s: 8 × 10 tiles binned 2 × 2, 1000 × 800 pixels of 10 µm; tissue 68.5 % of it, above an optical density of 0.073; 1 region, the rectangle;
  - against the truth's tissue at 200,000 points 20 µm apart: they agree at 96.5 %; tissue the overview calls glass 1.5 %, glass it calls tissue 2.0 %.

  `exit 0`. About a minute with the build.
- [ ] The same with `-- --smoke` — expect 3 × 3 tiles, 120 × 80 pixels of 5 µm, agreement at 98.7 % of 2,400 points, and `smoke: ok`.
- [ ] **Broken on purpose, the camera put back:**
  - In `crates/tetera-workflows/src/capture.rs`, in `restore`, change `camera.configure(before)?;` to `camera.configure(&CameraConfig { mode: camera.config().mode, ..before.clone() })?;`, so that a run's mode stays.
  - Expect `cargo test -p tetera-workflows --lib` to fail 12, `a_run_bins_the_camera_as_asked_and_says_what_its_frames_are` (*put back*, mode 2 for 1), `after_a_run_that_fails_or_is_cancelled_the_camera_is_as_it_was` and `the_default_darks_are_the_live_views_and_each_mode_at_12_bits_each_once` among them.
  - Put it back.
- [ ] **Broken on purpose, the level's floor:**
  - In `extensions/rust/ext-histo/src/tissue.rs`, in `level`, change `otsu(densities).max(least)` to `otsu(densities)`.
  - Expect `cargo test -p ext-histo` to fail 2, and `cargo test -p tetera-ext --lib histo` to fail `a_slide_of_glass_alone_has_no_tissue`: Otsu's level splits the glass's own noise. The example still passes: its level, 0.073, is above the floor.
  - Put it back.
- [ ] **Broken on purpose, the closing:**
  - In `extensions/rust/ext-histo/src/workflow.rs`, in `find`, delete the line `tissue::close(&mut mask, overview.size, p.close_um / overview.pixel);`.
  - Expect `cargo test -p ext-histo` to fail `the_tissue_is_closed_by_its_disc_before_its_holes_are_filled`, and the example to stop, *agrees with the truth at 94.62 % of its points, under 95 %*: tissue called glass 4.6 %. The smoke stops too, at 94.92 %.
  - Put it back.
- **Result:** see the [notes](notes/P3.09a-the-overview-and-the-tissue.md#manual-test).

## P3.09a′: Histo scan: the focus map

- **Prerequisites:** as P3.09a's. The full run wants the GPU, for the camera.
- [ ] `cargo test -p ext-histo` — expect 34 to pass, P3.09a's 23 and 11 more, 10 of them the focus map's (`tests/focus.rs`):
  - the surface's kind by its points: flat for fewer than 3, a plane to 9, a quadratic from 10; a plane through 9 points of a bowed surface;
  - planes and quadratics fitted exactly through points on them, the quadratic's coefficients those of the surface moved to the points' mean; the misses orthogonal to each term of the fit;
  - singular fits: points along a line, and within 10 nm of one, flat; points on a circle a plane;
  - the worst points dropped, two of 14, and the surface the fit of the other 12; a point that misses by the most kept, and past it dropped; with 3 left, none dropped; of four that tie, the first;
  - a map's points without a focus skipped, and the map flat at the overview's z without any; its root mean square and its phrase for the log;
  - the depths into the tissue, the edge counted as glass, and the points, past the inset, deepest first, then farthest, each against a search the long way; a tissue thinner than the inset;
  - an overview's pixel's middle on the stage.
- [ ] `cargo test -p tetera-ext --lib histo` — expect 4 to pass, among them `a_focus_map_finds_the_surface_through_points_over_the_tissue`: 16 points over the pretend's disc, each moved to at the surface so far and focused, the third finding nothing and skipped, the seventh 30 µm too high and dropped, the pretend's quadratic found through the other 14, the run's progress, and a narrower search when asked; and a slide of glass alone, its map flat.
- [ ] `cargo run --release -p tetera-api --features cuda --example histo-overview` — expect:
  - `org.tetera.histo` installed, and 10× calibrated;
  - the section tilted 2 µm a mm in x and −1 in y, and bowed 6 µm; the focus found at (7000, 6000) µm;
  - the overview and its focus map in about 100 s: 8 × 10 tiles binned 2 × 2, 1000 × 800 pixels of 10 µm; tissue 68.4 % of it; 1 region;
  - against the truth's tissue at 200,000 points: they agree at 96.4 %;
  - the focus map: a quadratic through 16 of 16 points, 0 without a focus and 0 dropped, missing them by some 0.2 µm root mean square; the depth of field 7.87 µm;
  - against the truth's focus at 5,452 points of tissue 100 µm apart: the map misses by about 0.3 µm at most, 0.03 of the depth of field; the overview's one z by 15 µm at most.

  `exit 0`. About two minutes with the build.
- [ ] The same with `-- --smoke` — expect 3 × 3 tiles, agreement at 98.7 %, a plane through 3 of 3 points each searched ±1 depth of field, the map within about 0.3 µm of the truth at 410 points, and `smoke: ok`.
- [ ] **Broken on purpose, the worst point dropped:**
  - In `extensions/rust/ext-histo/src/focus.rs`, in `fit_dropping`, change `Some((i, miss)) if miss > most => used[i] = false,` to `Some((i, miss)) if miss > most && false => used[i] = false,`, so that no point is dropped.
  - Expect `cargo test -p ext-histo` to fail 3, and `cargo test -p tetera-ext --lib histo` to fail `a_focus_map_finds_the_surface_through_points_over_the_tissue`: 15 points used and none dropped, the one 30 µm high among them.
  - Put it back.
- **Result:** see the [notes](notes/P3.09a2-the-focus-map.md#manual-test).

## P3.09b: Stitching as a library

- **Prerequisites:** as P3.02e's. The full run wants the GPU, for the camera.
- [ ] `cargo test -p stitching` — expect all 35 to pass, as `ext-stitch`'s did before the move.
- [ ] `cargo test -p tetera-ext --lib stitch` — expect all 4 to pass: the workflow through the host, its progress rising to 0.4 as the tiles are placed and to 1 as the bands are blended, now said through its caller's.
- [ ] `nm -D --defined-only target/debug/libext_stitch.so | grep tetera_extension` — expect the one entry: the extension's library still has it, the library's code linked in.
- [ ] `cargo run --release -p tetera-api --features cuda --example stitch` — expect 5 × 5 tiles of 1313 × 876 µm stitched into a mosaic of about 25,325 × 16,997 pixels, 36 pairs used, 4 unsure and 0 missed, and the 25 tiles on tissue within 0.05 pixel of their truths, stitched.
- [ ] `cargo run --release -p tetera-api --example stitch -- --smoke` — expect 2 × 2 tiles into 1,737 × 1,155, 2 pairs used and 2 unsure, and the 3 tiles on tissue within a quarter of a pixel of their truths, as on `main`. No run is the same twice: the camera's noise moves the calibration's angle by some 0.01°, and the stitch with it.
- [ ] **Broken on purpose:** in `extensions/rust/stitching/src/workflow.rs`, in `Mosaic`'s `run`, pass `&|_, _| Ok(())` to `run_with`, so that the progress isn't passed on. Expect 2 of `cargo test -p tetera-ext --lib stitch`'s 4 to fail: the stitch's progress, and the cancel half-way, which the pretend says at the progress. Put it back.

## P3.09b′: The histo scan

- **Prerequisites:** as P3.09a′'s. The full run wants the GPU, for the camera, and some 6 GB of disk for its frames and the mosaic.
- [ ] `cargo test -p ext-histo` — expect 41 to pass, P3.09a′'s 34 and 7 more, `histo.scan`'s own (`tests/scan.rs`):
  - a field holds tissue when a mask pixel's middle lies within it, its edges counted;
  - the tiles kept over masks drawn by hand, a blob, two parts and a strip, against a search the long way; none on glass;
  - a mosaic's corner on the stage, square and turned;
  - each region's share of the progress;
  - the slide in bands of whole rows, and a tile's name by its region's extent;
  - the parameters' defaults and refusals.
- [ ] `cargo test -p stitching` — expect 36 to pass, among them `a_tile_a_hair_under_a_whole_pixel_reaches_no_pixel_past_its_own`.
- [ ] `cargo test -p tetera-ext --lib histo` — expect 8 to pass, among them `histo::scan`'s 4: the scan of the pretend's disc, 26 tiles of the grid's 36, each at the surface's z, stitched where the stage put them, and its progress by stages; parameters refused before the first move; glass alone; and a cancel in each of four stages, keeping what was done before it.
- [ ] `cargo run --release -p tetera-api --features cuda --example histo-scan -- --page` — expect:
  10× calibrated; a rectangle of 10 × 8 mm from (2,000, 2,000) µm, focused at the tissue nearest its middle; the scan's progress as it goes, in some 9 min: the overview's 8 × 10 tiles, its tissue some 68 % in 1 region, its focus map a quadratic through 16 points; 90 tiles over the tissue, of 90 in the whole grid, as the simulator's section has no edge until P3.09b″; a mosaic of about 41,458 × 33,293, some 152 pairs used and 0 missed, its 90 tiles within 0.1 pixel of their truths, stitched; each tile's z within 1 µm of the truth's focus; the page's address; and its data root, some 5.2 GB, removed.

  Open the page's address in a browser on Windows: the slide, its region's mosaic over it; zoom in to a single nucleus. Press Enter to end. `exit 0`.
- [ ] The same with `-- --smoke`, without `--release` — expect 0.6 × 0.27 mm from (3800, 2000) µm: 3 × 2 tiles of the overview, its tissue some 45 % in 1 region, its focus map flat through 1 point; 4 tiles over the tissue, of 6 in the whole grid; a mosaic of about 1,624 × 1,112, its 4 pairs used, its tiles within 0.1 pixel of their truths, stitched; each tile's z within 0.3 µm of the truth's focus; the page; and `smoke: ok`.
- [ ] **Broken on purpose, the choice of tiles over tissue:**
  - In `extensions/rust/ext-histo/src/scan.rs`, in `over_tissue`, change `.filter(|t| holds_tissue(t.at, field, overview, mask))` to `.filter(|t| holds_tissue(t.at, field, overview, mask) || true)`, so that every tile of a region's grid is kept.
  - Expect `cargo test -p ext-histo` to fail 1, the tiles against the search, and `cargo test -p tetera-ext --lib histo` to fail `a_scan_takes_the_tiles_over_the_tissue_alone_each_at_the_maps_z_and_stitches_them`: a tile on glass.
  - Put it back.
- [ ] **Broken on purpose, a cancel's keeping what is done:**
  - In `extensions/rust/ext-histo/src/workflow.rs`, in `survey`, move `let kept = keep_found(instrument, &made.id, &overview, &found)?;` from before the focus map to after it, just before `keep_map`.
  - Expect `cargo test -p tetera-ext --lib histo` to fail `a_scan_cancelled_in_each_stage_keeps_what_was_done_before_it`: cancelled during the focus map, nothing kept, not the overview, the tissue and the regions.
  - Put it back.
- **Result:** see the [notes](notes/P3.09b2-the-histo-scan.md#manual-test).

## P3.09b″: The slide's section, and Checkpoint D

- **Prerequisites:** as P3.09b′'s. The GPU's tests and the full run want the GPU, and the full run some 4 GB of disk.
- [ ] `cargo test -p tetera-sim --lib pieces` — expect 3 to pass: a section in two pieces, glass beyond them and the whole section's tissue within, its edges rough; a piece's edge some 4 µm wide, moved in and out by the noise; and pieces refused out of range.
- [ ] `TETERA_CUDA=1 cargo test -p tetera-sim --features cuda --lib a_section_in_pieces_is_drawn -- --nocapture` — expect 1 to pass, each of its 5 regions within the tolerance of the CPU, the worst some 5e-4 OD, and the last, beyond both pieces, 0.
- [ ] `cargo test -p tetera-api --lib sample` — expect 8 to pass, among them `a_sample_is_loaded_and_unloaded` and `simulation_loads_and_unloads_a_sample`, each loading a section in pieces, and the latter reading the ground truth beyond them: glass.
- [ ] `cargo run --release -p tetera-api --features cuda --example histo-scan` — expect:
  10× calibrated; the section in two pieces; a rectangle of 10 × 8 mm from (2,000, 2,000) µm, focused at the tissue nearest its middle; the scan's progress as it goes, in some 7 min: the overview's 8 × 10 tiles, its tissue some 32 % in 2 regions, about each piece, its focus map a quadratic through 16 points; **some 61 tiles over the tissue, of 90 in the whole grid;** two mosaics, of about 21,494 × 25,594 and 13,436 × 21,477, 0 pairs missed, their tiles within 0.1 pixel of their truths, stitched; each tile's z within 1 µm of the truth's focus; the page's address, its slide and 2 regions; and its data root, some 3.5 GB, removed.
- [ ] **Broken on purpose, the GPU's kernels without the pieces:**
  - In `crates/tetera-compute/kernels/he.cu`, in `column`, change `float within = within_pieces(seed, pieces, count, x, y);` to `float within = 1.0f;`.
  - Expect `TETERA_CUDA=1 cargo test -p tetera-sim --features cuda --lib gpu::tests` to fail 1 of its 16, `a_section_in_pieces_is_drawn_on_the_gpu_as_its_cpu_twin_edges_and_all`.
  - Put it back.
- **Result:** see the [notes](notes/P3.09b3-the-sections-pieces.md#manual-test).

## Checkpoint D: a histo scan, zoomed from the whole slide to its nuclei

The owner runs this. The agent ran its demo at P3.09b″, under the owner's standing approval, and at P3.10 looked at its page in a headless Chromium ([what it found](notes/P3.10-milestone-3-close.md#checkpoint-ds-page-looked-at)).

- **Prerequisites:** `main` after P3.09b″; the CUDA toolkit in WSL, and the GPU; some 45 GB free on C: for G2; a browser on Windows.
- [ ] `cargo xtask gate checkpoint` — expect G2 to pass on a fresh clone.
- [ ] `cargo run --release -p tetera-api --features cuda --example histo-scan -- --page` — expect, as [P3.09b″'s entry](#p309b-the-slides-section-and-checkpoint-d) says: 10× calibrated; the section in two pieces; the scan of 10 × 8 mm in some 7 min, its progress as it goes, the overview, the focus map, then each region's tiles and stitch; some 61 tiles over the tissue, of 90 in the whole grid; each region's tiles within a pixel of their truths, and each tile's z within a quarter of the depth of field; then the page's address, and `Open it in a browser; Enter ends.`
- [ ] Open the address in a browser on Windows — expect the slide, the overview's picture, its glass white, and over it the two regions' mosaics, each where its piece of tissue is. **Known faults** (P3.10): the mosaics are darker than the slide, their glass grey against its white, and black margins run along their edges where no tile reached.
- [ ] Zoom into a region, with the wheel or `+`, from the whole slide to a single nucleus — expect the picture sharpening level by level, its tiles loading as they come into view, down to single nuclei, each some 30 of the mosaic's pixels across; the zoom stops at 32 screen pixels to a mosaic's pixel.
- [ ] Pan across a region's edge onto the glass — expect the mosaic's grey glass, its black margin, then the slide's white glass; and between the regions the slide alone.
- [ ] Press Enter in the terminal — expect `exit 0`, and the run's data removed.
- **Result:** see [P3.09b″'s notes](notes/P3.09b3-the-sections-pieces.md#checkpoint-d).

## P3.10: Milestone 3 close

- **Prerequisites:** the phase's branch; the CUDA toolkit and the GPU; uv; 45 GB free on C:.
- [ ] `cargo xtask perf` — expect every budget met or explained, Milestone 3's seven among them, and `docs/performance/m3-baseline.md` written. Some 12 minutes.
- [ ] `cargo xtask soak --minutes 20 --every 5` — expect each cycle's raster scan stitched, no cycle failed, the Python worker served again each time it was killed, each series flat, and `soak: pass`.
- [ ] **Broken on purpose,** a stitch that never ends: with `stitching`'s workflow made to wait until it is cancelled, `cargo xtask soak --minutes 5 --every 5` — expect cycles failed with `/workflows/run: the job didn't end within 2 min 0 s; cancelled`, and `soak: FAIL`. Then the change undone.
- [ ] **Broken on purpose,** a node that leaks, the soak's server handing freed blocks back as it always does now: `cargo xtask soak --minutes 5 --every 5 --leak-node` — expect the memory to grow, by some thousands of MiB an hour, nothing else, and `soak: FAIL`.
- [ ] `TETERA_PYTHON=1 cargo xtask gate milestone --cuda --python --mutants` — expect G3 to pass. Some 2¼ hours.
- **Result:** see the [notes](notes/P3.10-milestone-3-close.md#manual-test).

## Milestone 3's demo

The owner runs this after G3, with [Checkpoint D](#checkpoint-d-a-histo-scan-zoomed-from-the-whole-slide-to-its-nuclei) if it hasn't been run. Each step is an example on the simulator, on the GPU, that starts its own server, checks what it made against the simulator's truth, and stops. Altogether some 40 minutes.

**You need:** `main` after P3.10; the CUDA toolkit in WSL, and the GPU; uv; a browser on Windows. Run everything in Tetera's folder.

### 1. The histo scan

- [ ] Checkpoint D's run, if it hasn't been: `cargo run --release -p tetera-api --features cuda --example histo-scan -- --page`, and its page in a browser on Windows, zoomed from the whole slide to a nucleus.

### 2. A tiled z-stack

```bash
cargo run --release -p tetera-api --features cuda --example tiled-stack
```

- [ ] Expect 4 × 4 tiles of 11 planes on a tilted section, each tile's true focus within its stack's middle third, and fewer autofocus runs than tiles.

### 3. Its depth map, on the GPU and the CPU

```bash
cargo run --release -p tetera-api --features cuda --example depth -- --gpu
```

- [ ] Expect the depth map's median error within half a step of the section's true middle; the GPU's maps the CPU's to the bit; the picture all in focus sharper than any one plane; and each run's time, the GPU's within 15 s.

### 4. Its volume, in a browser

```bash
cargo run --release -p tetera-api --features cuda --example volume -- --page
```

- [ ] Expect the volume's voxel the stack's pixel across and its step deep; nine in ten of the nuclei sharper at their true depth than 4 planes either side; then the page's addresses.
- [ ] Open the colour volume's address in a browser on Windows — expect its three slices, each through the volume's middle, and moving through the planes along z bringing nuclei in and out of focus. Press Enter to end.

### 5. Nuclei, in a batch

```bash
cargo run --release -p tetera-api --features cuda --example nuclei
```

- [ ] Expect `ext-py-nuclei` installed; at 20× and at 50×, the nuclei found against the truth's with F1 0.8 or more, and their median area within 25 % of the truth's.

- **Result:** see [P3.10's notes](notes/P3.10-milestone-3-close.md#milestone-3s-demo).
