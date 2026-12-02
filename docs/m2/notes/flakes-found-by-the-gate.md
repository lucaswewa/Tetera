# Flakes found by the gate

- **Status:** Done: its own pull request, merged on the owner's word
- **Found in:** G1 runs for the mutants change (`cargo xtask mutants`, its own pull request, 2026-12-02), on a machine loaded by another gate at once; plan risk R11 for the second and third
- **Size:** no estimate (not a phase) → measured 114: code 14, tests 100

## Summary

Three runs of `cargo xtask gate phase --cuda` failed on tests that the change they gated doesn't reach at run time, one or two at a time, each a different test. Three had a cause in the code or in the test:

1. **The virtual camera's resume after a stall** (`tetera-sim`): `a_stalled_stream_gives_nothing_loses_nothing_and_goes_on_when_let_go` timed out waiting for its first frame. Let go, the stream said it was no longer stalled and only then read the clock for its next frame. The test, waiting on `is_stalled`, could step the stepped clock in between, and the frame was then due after the step and never came.
2. **Newest first by the wall clock** (`tetera-jobs`, `tetera-store`): `tetera-api`'s `the_jobs_are_followed_listed_and_cancelled_over_http` found an older job listed as the newest. The jobs' history and the datasets' index listed by `created`, the wall clock, which WSL's clock steps (R11) can move back. The two jobs' ids give it away: the same millisecond, the counter one apart. The second job was made after the first had ended, at 04:32:17.468 by the first's own times, and its id still carries 17.384, so the wall clock had stepped back at least 84 ms. `uuid`'s `now_v7` keeps the last millisecond and counts on when the clock hasn't moved forward, so the ids stayed in order, and `created` didn't.
3. **A job pruned by its own end** (`tetera-jobs`): the restart test's `wait` found no job. [P2.03b](P2.03b-the-gpu-through-the-hosts-table.md) fixed the cause in the meantime, the prune's cutoff now taken before the job's end. Run 200 times, the restart test still failed twice, on its own timing: it aged its jobs past a 50 ms keep with fixed 100 ms sleeps, and when WSL stepped the wall clock back across a sleep (the first and later jobs' ids in one millisecond, 100 ms apart), a job outlived its pruning.

## What changed

- **`stream` in `camera.rs`:** the next frame's time is read before `stalling` is cleared, as `start` already reads the first frame's before the stream's thread runs.
- **`History::recent`, `Index::datasets` and `Index::results`:** newest first by id (`ORDER BY id DESC`), not by `created` and then id. Ids are UUID v7, made in order by one process whatever the wall clock does, as `Id`'s documentation already says of Tetera's typed ids. Across processes they're as good as `created`, being the same clock's millisecond. Nothing imports a dataset or job with an id from elsewhere.
- **The jobs tests' pruning:** the restart test, and P2.03b's test of a job's own end, wait until the wall clock, as the pruning reads it, is past a job's end and its keep (`until_past`), in place of a fixed sleep. A clock stepped back makes the wait longer, not the test wrong.

## Broken on purpose

- **The camera:** a 50 ms sleep between clearing `stalling` and reading the clock fails the test every time, with the panic the gate saw (`Timeout`, at its `recv_timeout`). With the clock read first and the same sleep after it, it passes. The sleep was then removed.
- **The lists:** two new tests make a second job, and a second dataset and a second result, after the first, each with an earlier `created`, as after a clock step back. On the old order both fail (`["first", "second"]`). On the new one they pass. The history's restart test checked "newest first" by `created`; it checks ids now.
- **A job's own end:** before P2.03b's fix reached `main`, this branch fixed it another way, the prune before the save. A 100 ms stall after the save failed the restart test every time, with "no job …". Interleaved, 150 runs each, the old `end()` failed 7 times, every one "no job …", and the reordered one never so. Rebased on P2.03b, the reorder was dropped for its fix, which closes the same gap.
- **The jobs tests' waits:** run 200 times before them, the restart test failed twice on a job not pruned in time; rebased, with them, 150 runs of the restart test, P2.03b's test and the new list test: none failed.

## Design notes

- **Read, then publish.** The stall flag is what a test waits on before stepping the clock, so everything the stream needs from the clock comes before it.
- **Ids, not a monotonic `created`.** Clamping `created` to be no earlier than the last job's would hide the clock step in the data. The id already carries the order. `created` stays what the wall clock said.
- **The `created` indexes stay.** `jobs_created` and the datasets' `created` column no longer order the lists. Dropping the index would need a migration, for no gain at these sizes.
- **Wait for the clock the code reads.** Pruning compares wall-clock times, so the tests wait on the wall clock, not on a duration of the host's monotonic clock.

## Gate

- **G0** (`cargo xtask gate quick`), rebased on `main` at `3fc3e93`, at `9ee379e` with these notes uncommitted: **pass**, 6 steps: fmt, layering, clippy, and the unit tests of `tetera-store`, `tetera-jobs` and `tetera-sim`.
- **`cargo xtask gate phase --cuda`: G1 pass**, on 2026-12-02, at `fb02ba4`, rebased on `main` at `299817e` (P2.03c), with the notes' gate section uncommitted, in 13 min 41 s, with no other gate running. It ran 51 steps over the 7 crates the change reaches: their suites and smoke runs, again with CUDA. The stress runs (10 binaries, 3 at once on 2 CPUs each) had none failed. Python was skipped, as there's no Python SDK yet. An earlier G1, at `6a227d3` on `3fc3e93`, passed too.
- **G2 isn't due:** the lock file, the toolchain, `.cargo/` and the gate's code are unchanged.

## Follow-ups and known gaps

- **Stopping within a second** (ADR-0020): while this branch's reordered `end()` was in, the restart test's bound on `stop()` failed 6 times in 650 runs, under another build's I/O, and the old `end()` never in 350. The reorder is dropped. Rebased on P2.03b's fix, the restart test passed 150 runs of 150. The bound is the spec's, so it stays. If it fails again, look at the SQLite writes `stop()` makes under the jobs' lock.
- The gate's stress runs assume they have the machine to themselves. Two gates at once (load near 40 on 24 CPUs) produced every failure above.
