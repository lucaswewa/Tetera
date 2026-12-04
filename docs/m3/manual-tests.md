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
