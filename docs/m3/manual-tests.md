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
