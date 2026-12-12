# The race in cancelling a running job

- **Status:** Done: on its own branch, `m4/fix-cancel-running-job-race`, pushed and opened on the owner's word of 2026-12-11, [#131](https://github.com/lucaswewa/Tetera/pull/131), and merged on their word of the same day
- **Found in:** G0 while finishing P4.01a′, on 2026-12-10: `tetera-api`'s `the_jobs_are_followed_listed_and_cancelled_over_http` failed once, the job it had cancelled returned as `"state":"cancelled","cancel_requested":false`, about 25 ms after it started
- **Size:** no estimate (not a phase) → measured 68: code 24, of which the test hook is 13; tests 44

## Summary

`JobService::cancel` set a running job's cancel flag under the jobs' lock, let the lock go, and only then marked the job `cancel_requested` and saved it. A worker that saw the flag in that gap ended the job from its copy in memory, without the mark, saved that record to the history and let the job leave memory. The mark then found no job, and `cancel` returned, from the history, a cancelled job that said no cancel was asked. The history kept it so. The same gap was there for a queued job a worker had just taken from its queue, which ends as *cancelled before it ran*.

Now the mark goes in with the flag, under the same lock. A worker that sees the flag can only end the job after that lock is let go, from a copy that carries the mark, so the record says cancel was asked however soon the job ends.

## What changed

- **`cancel`, in `crates/tetera-jobs/src/service.rs`:** under the jobs' lock, the job is marked `cancel_requested`, its flag set, and the listeners told, as `end` tells under that lock, so no listener hears "running, cancel asked" after the job's end. After the lock, a job still in its queue ends there; one that isn't is saved, unless it has ended meanwhile, when its end has already saved it with the mark. The lock order is unchanged: the jobs', then the listeners' or the history's.
- **The queued job's end** no longer sets the mark itself: the job already carries it.
- **A test hook,** for tests only: `after_cancel_flag` runs once in the next `cancel`, when the flag is set and the jobs' lock let go.
- **A test,** `a_running_job_that_ends_as_soon_as_it_is_cancelled_keeps_the_cancel_in_its_record`: a running job is cancelled, and `cancel` is held by the hook until the job has ended from the flag alone. Then `cancel`'s answer and the history's record must both be *cancelled*, with the mark. Before the fix it fails every time, not one run in many.

## Broken on purpose

- **The old `cancel`:** with the hook and the test in, and before the fix, the test failed at once, `(Cancelled, false)` where `(Cancelled, true)` was wanted, the record the gate saw.
- **The fix, its mark removed:** with only `entry.job.cancel_requested = true` taken out, two tests fail: the new one, `(Cancelled, false)`, and `a_job_cancelled_while_queued_never_runs_and_one_running_stops_within_a_second`, whose queued job no longer gets its mark from its end. Put back, all 14 pass.
- **Repeated:** the new test and `a_job_cancelled_as_it_ends_is_recorded_as_it_ended`, 50 runs: none failed.

## Design notes

- **Mark and flag under one lock,** rather than the mark first and the flag after it: either order inside the lock is safe, as a worker that sees the flag waits for the lock before it can end the job. One critical section keeps that reasoning in one place.
- **Told under the lock.** Told after it, the change could reach a listener after the job's end, and a page following the job would see it running again. `end` already tells under the lock for the same reason.
- **The save stays after the lock,** through `save`, which writes only a job still in memory: it can't write a running record over the one the job ended with.
- **A hook, not a sleep.** The race needs the job to end in a gap of a few instructions. The hook holds `cancel` in that gap until the job's end is heard, so the test fails every time on the old code and waits for a condition, never a fixed time.
- **The VRAM wait and the queued job taken by a worker** are closed by the same change, as any end after the flag clones a job that carries the mark. Their own tests are unchanged.

## Gate

- **G0** (`cargo xtask gate quick`) at `8b56b65`: **pass**: fmt, layering, clippy and `tetera-jobs`' unit tests. A first run failed on formatting, two lines rustfmt split; formatted, it passed.
- **A first G1, at `8b56b65`, was stopped:** it ran while P4.02b was being built and tested beside it, at a load near 24 on 24 CPUs, and its smoke run of `tetera-api`'s `checkpoint-c` passed its 120 s limit, having calibrated fully. That example takes 1 min 13 s to 1 min 44 s in the gates on record. Its unit tests, `tetera-api`'s jobs test among them, had passed. It was stopped at step 23 of 101 and run again with the machine to itself.
- **G1 passed** at `8b56b65` (20261210-155126, 44 min 30 s), with these notes' gate uncommitted, on a quiet machine: 101 steps over the 6 crates the change reaches (`tetera-jobs`, and through it `tetera-acquire`, `tetera-api`, `tetera-workflows`, `tetera-kit` and `tetera-server`), their suites, smoke runs (`checkpoint-c` in 1 min 42 s), docs, and every spec of the app, as the server it runs is reached. The stress runs, 12 binaries 3 times side by side on 2 CPUs each, had none failed.
- **Rebased after G1** on `main` at `7e667f7` (P4.02a′), whose changes since `fe02a85` were the app's and the docs': the code G1 passed is unchanged; G0 passed on the rebased branch. The change log's two new rows from each side are both kept.
- **Rebased again** on `main` at `1d71df2` (P4.03a), whose changes reach `tetera-api`, `tetera-server` and the gates: the change log's rows from each side kept; G0 passed.
- **G1 passed again** at `a0b4948` (20261211-144316, 44 min 28 s), on the new base and a quiet machine: 102 steps, every one passed, over the same 6 crates, their suites and smoke runs (`checkpoint-c` in 1 min 42 s), the stress runs, 12 binaries 3 times side by side, none failed, and the app's steps, P4.03a's `web api` among them, the API's types in step, and every spec.
- **Merged with `main` twice more** (`7bc9f72`, then `e6641e3` at P4.05b″'s `0e8dbaa`), only `docs/m4/notes/README.md` in conflict, both sides' lines kept; G0 passed. `main`'s Rust changes since G1's base are the preview's, the statistics' and the gates', none in the jobs, so G1 wasn't run a third time.
- **G2 isn't due:** the lock files, the toolchain, `.cargo/` and the gates' code are unchanged by this change.

## Follow-ups and known gaps

- **`update` tells after letting the lock go,** for a job's progress and log, so one of those can still reach a listener after the job's end. A late progress line doesn't change what the job's end says; left as it is.
