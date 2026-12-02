# Gates measured from origin/main

- **Status:** In review: one pull request with [simulator tests that hung](simulator-tests-that-hung.md), by the owner's choice
- **Found in:** a G2 run with `--mutants` for the mutants change (pull request 65), 2026-12-02
- **Size:** no estimate (not a phase) → measured 114: code 44, tests 70

## Summary

A gate compares a branch with `main` to work out what the branch changed. It used the local `main`. In a worktree that copy falls behind after a pull request is merged, because git won't update a branch that another checkout (`~/repos/Tetera`) has open.

So a gate run from a worktree could count pull requests that were already merged as part of the change. On 2026-12-02 a G2 ran mutants on pull request 64's files that way, and failed on one of them.

Gates now compare with `origin/main`, git's copy of GitHub's `main` as last fetched.

## What changed

- **The default:** with no `--base`, a gate uses `origin/main`. A repository without one uses `main`, as before (`reach::default_base`).
- **`--base <ref>`** still picks any other ref (`Options::base_in`).
- **The summary's base line** names the ref that was used.
- **Docs:** `cargo xtask help`, CLAUDE.md's gates, ADR-0005's reach and the plan's §8.

## Tests, and broken on purpose

`xtask/tests/reach.rs` builds a real repository, a clone of it with `main` open, and a worktree beside it. A commit then lands on the remote, and the worktree's branch is rebased onto it. The test checks that git refuses to move the local `main`, that the local `main` counts the merged file as part of the change, and that the default doesn't.

| What was broken | Result |
|---|---|
| the default is `main`, as before | the worktree test fails |
| the default is always `origin/main` | the test with no remote fails |
| a given `--base` is ignored | the worktree test fails |

**For real:** G0 in a worktree whose local `main` was one pull request behind (`299817e`) measured from `origin/main` at `4549a9a`.

**Mutants,** run with pull request 65's `xtask mutants` on this change's lines in `xtask/`: 14 mutants, **11 caught, 3 unviable, 0 missed**, in 2 minutes.

## Design notes

- **No fetch.** Gates stay off the network. They don't need it: to build on a newer `main`, a branch has to fetch it, and that fetch moves `origin/main` too.
- **If `origin/main` is behind,** the branch is built on that older `main` as well, so the comparison is still right.
- **Not a warning.** Keeping `main` and warning would leave every worktree run needing `--base origin/main` by hand.
- **Commits on the local `main` alone** now count as part of a branch built on them. Nothing is committed there (CLAUDE.md), and the mistake would only make a gate check more.

## Gate

- **G0** (`cargo xtask gate quick`), on `main` at `4549a9a`: **pass**, 26 steps.
- **`cargo xtask gate phase --cuda`: G1 pass** at `bae45bc`, measured from `origin/main` at `4549a9a` with no `--base` given, in 14 min 33 s, with no other gate running: 78 steps. The stress runs (31 binaries, 3 at once) had none failed.
- **`cargo xtask gate checkpoint --cuda`: G2 pass,** as the gate's own code changed, on a fresh clone of `bae45bc`, in 10 min 50 s: 77 steps. Its mutants step was skipped: it would run plain `cargo mutants`, which can test a stale build (R11), until pull request 65 is merged. The mutants were run on this change's lines above.
- Python was skipped in both, as there's no Python SDK yet.
- **Both changes together, at `c0e5059`,** on `main` at `f3ef1bb` (pull request 65 merged): **G1 pass** (`cargo xtask gate phase --cuda`) in 14 min 2 s, 78 steps, the stress runs (32 binaries, 3 at once) none failed; **G2 pass** (`cargo xtask gate checkpoint --cuda --mutants`) on a fresh clone in 11 min 59 s, 78 steps. Its mutants step ran: 14 mutants, **11 caught, 3 unviable, 0 missed**. Python was skipped in both. Both gates passed at `a44b3c0` too, on `main` at `4549a9a`, before 65 was merged.

## Follow-ups and known gaps

- **The G2 summary's commit** is read when the run ends, not when it starts. If the worktree moves to another commit meanwhile, the outer summary names the wrong one. The summary inside the fresh clone is right.
