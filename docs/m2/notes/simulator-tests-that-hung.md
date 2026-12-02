# Simulator tests that hung

- **Status:** In review: one pull request with [gates measured from origin/main](gates-measured-from-origin-main.md), by the owner's choice
- **Found in:** a G2 run with `--mutants` for the mutants change (pull request 65), 2026-12-02
- **Size:** no estimate (not a phase) → measured 18: all tests

## Summary

The virtual camera's stall test (`tetera-sim`, from P1.20a) waited for the stream to stall, and then to go on, with no time limit. A mutant that made the stream end at once left the test waiting forever. cargo-mutants stopped it after 152 s and reported a timeout, which fails the gate's mutants step.

A search of `tetera-sim`'s tests for other waits like it found one more, in the stage tests' `stepping`. It stepped the clock until the function it was running set a flag. A function that panicked never set it, so the clock was stepped forever.

A broken simulator now fails these tests, with a message, within seconds.

## What changed

Only tests:

- **`camera.rs`:** `wait_for(what, done)` waits for a condition for up to 5 s, then fails with "never …". The stall test uses it for both its waits ("never stalled", "never let go").
- **`stage.rs`:** `stepping` steps the clock until its thread ends (`is_finished`), however it ends, and then passes on its panic.

## Broken on purpose

Each was run before the change and after it, with a limit of 40 s:

| What was broken | Before | After |
|---|---|---|
| `stream` returns at once | hung | "never stalled", in 7 s |
| `stream` never says it goes on | hung | "never let go", in 5 s |
| the function `stepping` runs panics | hung | fails at once, with its message |

**The mutants of `stream`,** run with pull request 65's `xtask mutants` (`-p tetera-sim -f crates/tetera-sim/src/camera.rs -F '(replace stream ->|in stream$)'`): all 17 that build are **caught**, among them the one that timed out in G2 (`replace stream -> Result<()> with Ok(())`). One doesn't build. The run also took in one mutant of `render_here`, which timed out: see the follow-ups.

## Design notes

- **A limit on a condition, not a fixed wait.** The tests still go on as soon as the condition holds. The limit matters only when it never does.
- **5 s.** The stream looks at its flags every 20 ms (`POLL`), so 5 s is 250 looks: long enough for a loaded machine, and far below cargo-mutants' limit.
- **Still `yield_now` between looks, not a sleep.** Looking often is what lets this test catch the resume race fixed in [flakes found by the gate](flakes-found-by-the-gate.md).
- **No shared helper.** `tetera-pipeline`'s tests have a `wait_for` of their own, tied to its `Live` type. Sharing eight lines would need a test-only crate.

## Gate

- **G0** (`cargo xtask gate quick`), on `main` at `4549a9a`: **pass**.
- **`cargo xtask gate phase --cuda --base origin/main`: G1 pass** at `c53b269`, on `main` at `4549a9a`, in 12 min 57 s, with no other gate running: 49 steps. The stress runs (8 binaries, 3 at once) had none failed. Python was skipped, as there's no Python SDK yet.
- **G2 isn't due for this change alone:** the lock file, the toolchain, `.cargo/` and the gate's code are unchanged.
- **Both changes together, at `c0e5059`,** on `main` at `f3ef1bb` (pull request 65 merged): **G1 pass** (`cargo xtask gate phase --cuda`) in 14 min 2 s, 78 steps, the stress runs (32 binaries, 3 at once) none failed; **G2 pass** (`cargo xtask gate checkpoint --cuda --mutants`) on a fresh clone in 11 min 59 s, 78 steps. Its mutants step ran: 14 mutants, **11 caught, 3 unviable, 0 missed**. Python was skipped in both. Both gates passed at `a44b3c0` too, on `main` at `4549a9a`, before 65 was merged.

## Follow-ups and known gaps

- `stepping`'s wait for its thread to begin has no limit. The thread's first act is to say it has begun, so it can't fail to.
- **A slow mutant, not a hang:** with `sensor` deleted from `render_here`'s `Optics`, the camera tests render the MIChrome 20's full sensor in place of a 96 × 72 one. One test fails at once, so the mutant is detected, but the rest are too slow for cargo-mutants' 52 s limit, and it reports a timeout. It would fail the gate's mutants step for a change to that line.
- The rest of `camera.rs` wasn't run through cargo-mutants.
- A function that never returns still hangs `stepping`, as a scoped thread can't be left behind. Both its uses run the stage's `stop`.
