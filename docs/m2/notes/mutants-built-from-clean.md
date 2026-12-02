# Mutants built from clean

- **Status:** Done: its own pull request, merged on the owner's word
- **Found in:** P2.02b (2026-12-01), plan risk R11
- **Size:** no estimate (not a phase) → measured 815: code 317, tests 498

## Summary

Under WSL2, `cargo mutants` sometimes tested a stale build. WSL's wall clock is stepped now and then (R11; the status's `wsl` subsystem reports the drift), so a file cargo-mutants has just mutated can carry an mtime no newer than its package's last build. Cargo tells a stale build by mtimes, so it doesn't build again, and the mutant is tested against the binary before: the original's, a false "missed", or the last mutant's, a false "caught". In P2.02b's first run, 9 of the 10 "missed" mutants were caught when built from clean by hand, most in `tetera-ext-sdk`'s `values.rs` ([P2.02b's notes](P2.02b-calls-across-the-boundary-values-and-outputs.md#tests-and-the-mutants)).

`cargo xtask mutants` and the checkpoint gate's `--mutants` now run cargo-mutants through a cargo wrapper, part of xtask, that cleans the packages each build names before handing it to the real cargo, on the workspace's pinned toolchain.

## What was built

- **`cargo xtask mutants [options]`** (`xtask/src/mutants.rs`): runs cargo-mutants' binary directly, as `cargo-mutants mutants <options>`, with:
  - `CARGO` set to the wrapper, so every cargo command cargo-mutants runs goes through it. Run as `cargo mutants`, cargo would set `CARGO` to itself;
  - `TETERA_CARGO` set to the real cargo: the one running xtask, as `cargo run` names it in `CARGO`. If that's missing, rustup's, asked from the workspace's root and nowhere else;
  - `RUSTUP_TOOLCHAIN` set to that cargo's toolchain, read from its path (`~/.rustup/toolchains/<toolchain>/bin/cargo`).

  The options are cargo-mutants' own: `-p <crate> -f <file>` for a phase, `--in-diff <diff>`, `-j`, `-o`.
- **The wrapper, `cargo-clean-first`:** a copy of xtask's binary in `target/mutants-cargo/`. Run under that name, xtask is the wrapper. For each cargo command line:
  - `test --no-run` (cargo-mutants' build), `check` or `build`: `cargo clean -p` each package it names, with its `--release`, `--profile`, `--target` and `--target-dir`, as `cargo clean -p` alone clears only the default profile's folder. Then it becomes the real cargo (`exec`);
  - `test` right after its own `test --no-run`, with the same build arguments: runs on that build, without cleaning again. The build is noted in `target/cargo-clean-first.last` and used once. Any other `test` cleans first;
  - a build that names no package (`--workspace`, cargo-mutants' `--test-workspace`): refused with the reason, as the wrapper can't tell which package to build again;
  - anything else (`metadata`, `locate-project`): handed over as it is.
- **The gate:** G2's and G3's `mutants` step is `Action::Mutants`, run by the same `mutants::run_in`, its output in the step's log.
- **CLAUDE.md:** the per-phase command is `cargo xtask mutants -p <crate> -f <file>`, and plain `cargo mutants` is not to be used.

## How to try it

```bash
cargo xtask mutants -p tetera-ext-sdk -f crates/tetera-ext-sdk/src/values.rs -j 1 -o target/mutants-check
```

Each build line in `target/mutants-check/mutants.out/log/*.log` starts with `…/target/mutants-cargo/cargo-clean-first`.

## Manual test

- **The stale build, by hand,** on a scratch crate: `cargo test` passes; the answer mutated from 42 to 43 and the file dated 2001 with `touch -d`, `cargo test` passes again on the stale build; after `cargo clean -p stale@0.1.0`, it fails.
- **cargo-mutants, broken on purpose,** on the same crate, with a stand-in `CARGO` that dates every source file 2001 before each build: alone, `2 mutants tested: 2 missed`; through the home-folder wrapper from P2.02b, `2 caught`. The third test below makes this automatic, through xtask.
- **`cargo xtask mutants` on P2.02b's `values.rs`** (at `048bb4a`, P2.02b's last commit): 109 mutants, **75 caught, 34 unviable, 0 missed**, in 2 minutes. P2.02b's first, plain run had reported 9 missed in this file, the six of `Image::row` among them. All are caught here, with no change to the code or tests. Every build went through `target/mutants-cargo/cargo-clean-first`.

## Design notes

- **Clean, not touch.** Touching the mutated file to "now" doesn't help when the clock has stepped back, as "now" is then older than the build. Cleaning the one package removes its fingerprints, so it's built whatever the clock says, and its dependencies stay built.
- **One clean a mutant, not two.** cargo-mutants runs a build (`test --no-run`) and then the tests (`test`) for each mutant, with no change to the files in between (`Options::phases` in 27.1.0). Cleaning before both would build each mutant twice. The note in `target/` lets the test run use the build just made. It fails safe: a `test` that doesn't follow its own build cleans first.
- **A copy of xtask, not a script.** The gate's tooling is Rust (plan §5.5), so the wrapper is tested with the rest. It's a copy so that a mutant of xtask built into the same target folder doesn't become the wrapper, and so a rebuild of xtask during a run doesn't change it. It's copied from `/proc/self/exe`, the running binary itself, not from the path `current_exe` names: a gate's build steps replace xtask's file before its mutants step, and that path is then gone.
- **The toolchain.** cargo-mutants copies `rust-toolchain.toml` into its build folder, but a test that runs cargo in a scratch folder outside the workspace (xtask's own tests do) gets rustup's default toolchain unless `RUSTUP_TOOLCHAIN` says otherwise. That is the likeliest cause of P2.02b's incident, where rustup started updating `stable` twice at once. `cargo xtask` already inherits the variable from rustup's proxy, and xtask now sets it explicitly for cargo-mutants and the wrapper. The wrapper sets it again for the real cargo, from `TETERA_CARGO`'s path.
- **Not fixed upstream.** Cargo's checksum freshness (`-Zchecksum-freshness`) would make mtimes irrelevant, but it is nightly only. The first test checks that cargo still goes stale on a backdated file, and says the wrapper may be unneeded if it ever doesn't.

## Tests, and the mutants

- **Unit tests** (`mutants.rs`): which commands clean, note, reuse, refuse or pass; the clean's arguments from each form of `-p`, `--package`, `--profile`, `--target`, `--target-dir` and `-r`; the toolchain from a cargo's path; the wrapper known by its name; the real cargo a whole path and not the wrapper; cargo-mutants' command, environment and arguments. The gate's plan test expects `Action::Mutants`.
- **Broken on purpose** (`xtask/tests/mutants.rs`), each on a scratch crate outside the workspace:
  1. a mutant dated 2001 passes under plain `cargo test` (the stale build), and fails through the wrapper. The wrapper's build compiles and keeps its note, and its test run compiles nothing and uses the note once. A test run with no build before it cleans first;
  2. the wrapper refuses a build of no package, and needs `TETERA_CARGO`;
  3. cargo-mutants with the stand-in `CARGO` that dates every file 2001 before each build: run as `cargo mutants` would, **0 caught, 2 missed**; run as `cargo xtask mutants`, **2 caught, 0 missed**, with the stand-in seen in front of the baseline's and each mutant's build;
  4. xtask started from a copy deleted before it runs, through `/proc/self/fd`, as a gate's builds leave it (G2 found this, below): before the fix, it fails with G2's error (`copying …/xtask-replaced (deleted) to …: No such file or directory`); after it, the wrapper is the running binary, byte for byte.
- **Mutants:** what must hold: each build cleans what it names, in the right folder; only a test run straight after its own build skips the clean; a build of no package is refused; the toolchain is pinned; the wrapper never takes itself as the real cargo. `cargo xtask mutants -p xtask --in-diff <the change>` (`-j 3`, 6 minutes): 54 mutants, **43 caught, 9 unviable, 2 missed**:
  - `==` → `!=` in `decide`'s check for a package: no test had a build naming only `--release` or a profile, and no package. Now `build --release` and `test --no-run --profile=mutants --workspace` are refused in the unit test;
  - a failed `cargo clean` taken as passed, in `wrap`: no test made the clean fail. Now the wrapper, cleaning a package that doesn't exist, stops with its own message before the build, and keeps no record.

  Run again, the 6 mutants of those two patterns: **6 caught**.

## Gate

- **G0** (`cargo xtask gate quick`), on `main` at `47845e2` with this change: **pass**, 24 steps. A change to `xtask/` reaches every package, so it lints and unit-tests the whole workspace.
- **`cargo xtask gate phase --cuda`: G1 pass** at `e2589a3`, rebased on `main` at `299817e` (P2.03c), in 15 min 35 s, with no other gate running: 78 steps, the stress runs (32 binaries, 3 at once on 2 CPUs each) none failed. It passed too at `35dae95` on `3fc3e93`. Three runs before those failed on tests this change doesn't reach, with another gate running at once: they were flakes, fixed in their own pull request ([flakes found by the gate](flakes-found-by-the-gate.md)).
- **`cargo xtask gate checkpoint --cuda --mutants`: G2 failed** at `e2589a3`, due as the gate's own code changes. Its 77 steps before the mutants passed. The mutants step failed at once: `copying …/target/debug/xtask (deleted) to …/cargo-clean-first: No such file or directory`. The gate's build steps had rebuilt xtask's binary under the gate running from it. G1 has no mutants step, and `cargo xtask mutants` starts from a binary just built, so neither could find it. Fixed, and broken on purpose as the fourth test above.
- **After the fix, `cargo xtask gate phase --cuda`: G1 pass** at `aadf969`, with the notes' gate section uncommitted, in 15 min 7 s: 78 steps, the stress runs (32 binaries, 3 at once) none failed. Its summary names `main` at `299817e` as the base: the local `main`, which git won't update from a worktree while the main checkout has it checked out. As an xtask change reaches every crate, it ran the same steps either way.
- **After the fix, `cargo xtask gate checkpoint --cuda --mutants`: G2 pass** at `aadf969`, on a fresh clone, measured from `origin/main` at `4549a9a`, in 15 min 7 s: 78 steps, Python skipped. Its mutants step, the gate's own path through the wrapper, ran for real: 54 mutants, **45 caught, 9 unviable, 0 missed**, in 5 minutes. A run before it, from the stale local `main`, passed every other step. Its mutants step took in the flakes' change, already merged, and failed on one timeout there, `stream` in `tetera-sim`'s `camera.rs` made to return at once. The stall test waits for the stream to stall with no bound, so it hung rather than failed. That's outside this change. Both it and the gate's base are follow-ups below.

## Follow-ups and known gaps

- `~/.cache/tetera/cargo-clean-first` is no longer needed.
- **The gate's base from a worktree:** `--base` defaults to the local `main`, which lags `origin/main` there after a merge. Fixed since: [gates measured from origin/main](gates-measured-from-origin-main.md).
- **The stall test's waits** (`tetera-sim`, from P1.20a): its two spin loops on `is_stalled` have no bound, so a stream that never stalls hangs the test past cargo-mutants' timeout, and the gate's mutants step fails on the timeout. Fixed since: [simulator tests that hung](simulator-tests-that-hung.md).
- `--test-workspace` is refused, not supported. Supporting it would mean cleaning every member for each mutant. Tetera's `mutants.toml` doesn't set it.
- `--test-tool nextest` goes through the same rules (`nextest run --no-run`, then `nextest run`), untried: Tetera doesn't use nextest.
