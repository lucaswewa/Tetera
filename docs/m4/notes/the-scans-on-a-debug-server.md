# Scans without a frame on a debug server

- **Status:** Done: on its own branch, `m4/fix-scan-frames`, pushed, opened and merged on the owner's word of 2026-12-11
- **Found in:** a manual check on 2026-12-11, on a debug `tetera-server` on port 8311, with `[simulator] gpu = false, sensor = "small"` and `[power] dry_run = true`. Every scan failed after "tile 1 of 1" with `no frame exposed after Timestamp(123370000000) within 10s`, whether the camera was streaming first or not. Meanwhile the camera's status said "213 of 214 frames dropped since the last look", and WSL's said the wall clock had drifted +6.0 s
- **Size:** no estimate (not a phase) → measured 115: tests 109, glue 6

## Summary

A scan waits 10 s for the first frame exposed after the stage's settle (`FrameBus::first_after`). In the debug build, the simulated camera took 6 to 17 s to render each full frame of the small sensor on the CPU when the stage was far from focus. The scans asked for z = 100 µm, which is 900 µm below the section's focus at 1 mm, where the simulator's blur is at its widest. No frame could come in time, so every scan failed. The release build renders the same frame in 0.3 s, and its scans succeed.

The workspace already builds its dependencies optimised in dev and test builds (ADR-0005). The simulator, being one of the workspace's own crates, wasn't. Now it is, at `opt-level = 2`: a far frame takes 0.4 s on the debug server, and the same scans succeed.

## What was ruled out

- **Two clocks:** the stage's `at` and the frames' `exposure_start` both come from the simulator's one clock (ADR-0014). Read side by side over HTTP, the latest frame's exposure began 0.3 to 0.5 s before the stage's reading, which a frame's render and the preview's latency account for. The wall clock's drift (WSL's steps, R11) touches neither.
- **Frames not reaching the bus:** the bus's only lossless subscriber is a capture's recorder, which a scan doesn't start, so `publish` never waits. The scan's camera is started into the same bus the scan waits on. A scan in focus (z 1002) succeeded in 6 s on the same debug server. An in-focus scan that failed earlier had started with the stage at z 900, left there by an earlier probe of mine, so its frames were rendered far from focus too.
- **The dropped frames:** the "N of M frames dropped" status comes from the live view's mode, binned 2 × 2 at 53 frames a second. The CPU can't render that in any build: about 45 of 55 frames are dropped in release, and 148 of 149 in the debug build as it was. The status is true, and it isn't this fault.

## Measured

On the same machine (24 CPUs), with the debug server on 8311 and the release one on 8312. Full frames (mode 0, 12 bits, 10 ms) of the small sensor on the CPU, the default sample, counted from the preview's statistics:

| Build | A frame in focus (z 1002) | A frame far from focus (z 100) | A scan of one plane at z 100 | A scan of 31 planes, z 100 → 400 |
|---|---|---|---|---|
| Debug, as it was | 1.1 to 1.4 s | 6 s (a flat section) to 17 s (the default, tilted and bowed) | failed, no frame within 10 s | failed after some 30 s, as the app's jobs spec said |
| Debug, the simulator optimised | 0.1 to 0.3 s | 0.4 s | succeeded in 2 s | succeeded in 32 s |
| Release | 0.1 to 0.3 s | 0.3 s | succeeded in 2 s | succeeded in 28 s |

On the debug server pinned to 2 CPUs (`taskset -c 0,1`), with the fix, three scans of one plane at z 100 each succeeded in 6.2 s. Each frame's exposure began 1.1 s after the stage was still.

While the old debug server streamed full frames far from focus, its 24 "virtual camera" threads used 235 s of CPU in 10 s. The next busiest, the jobs' and the statistics' threads, used under 0.1 s.

## What changed

- **`Cargo.toml`:** `[profile.dev.package.tetera-sim] opt-level = 2`, with [ADR-0005's amendment](../../adr/0005-layered-crates-and-the-local-gates.md) and its row in the index.
- **A test, `a_plane_far_below_focus_is_scanned_from_the_small_sensor_on_the_cpu`,** in `crates/tetera-server/tests/serve.rs`. It starts the binary as a debug server runs it, with the report's configuration, scans one plane at z 100, and requires the scan to succeed with that plane. `post`, `send` and `invoke` join `get` there, and `Serving` kills the test's server if the test ends before stopping it.
- **`web/e2e/jobs.spec.ts`'s header** no longer says a scan fails on the simulator. Its 31 planes far below focus now take some 30 s and succeed, which is still long enough to see them running and cancel them. The spec's failed job is the fixture workflow's, as before. The screenshots start the same scans; a scan now succeeds at about the time it used to fail, so their timing is unchanged.

## Broken on purpose

- **Without the fix,** the new test failed at once, with the report's error: `no frame exposed after Timestamp(2330000000) within 10s`, after 14.5 s. With the fix, `serve.rs`'s three tests pass in 2.2 s.
- **A failed run left its server running:** that first failure panicked before the test stopped its server, and the server ran on until I stopped it. With `Serving`, the run without the fix failed the same way and left no server running.
- **First, in `tetera-api`'s own tests:** I first wrote the same scan as a unit test of `tetera-api`, with the CPU lock held. It failed without the fix and passed with it when run alone, on all CPUs (2.1 s) and on 2 (6.7 s). But it failed in all three runs of the whole test binary on 2 CPUs each, side by side, as the stress step runs it. The binary's other tests share those 2 CPUs, and a far frame then took over 10 s. So the test moved to `serve.rs`, a binary of three tests. There it passed 9 of 9 runs, three side by side on 2 CPUs each, with `tetera-api`'s whole binary running beside them on three other pairs of CPUs; each run took about 8 s.

## Design notes

- **Why the build, not the scan's wait:** 10 s is ample for the camera, which makes 7 full frames a second at 12 bits, and a release build's simulator is well inside it. Lengthening the wait would hide a camera that had stopped. Making the simulator's widest blur cheaper would change the frames every test and every ground truth gets. The fault is a debug build's simulator running 20 to 50 times slower than the release build's, and the existing rule for dependencies already covers that.
- **Only `tetera-sim`:** the camera's threads were where the debug server's time went. Optimising the other crates would cost their build time, and their debugging, for little.
- **The test in `tetera-server`:** it runs the binary, as the manual checks and the app's end-to-end tests do, with the report's configuration, in a test binary of its own. Broken on purpose says why it isn't in `tetera-api`.
- **One plane far below focus:** the cheapest scan the old build fails and the new one passes with room to spare. On 2 CPUs, the whole scan took 6.2 s, its frame's exposure beginning 1.1 s after the stage was still, against the 10 s allowed for the frame alone.

## How to try it

With a configuration such as the report's, on port 8311 (the [manual checks' ports](../../../CLAUDE.md)):

```bash
cargo build -p tetera-server
target/debug/tetera-server --config tetera.toml
```

Then `POST /datasets/create_project {"name": "p"}` and `POST /scan/scan {"project": "p", "name": "far", "pattern": {"kind": "z_range", "from": 100, "to": 100, "step": 10}}`. Follow the job with `POST /jobs/get {"id": …}`: it succeeds within a few seconds, where it used to fail after 17 to 25 s.

## Gate

- **A first G0,** on `0e8dbaa` with the change uncommitted, failed one step of 47: xtask's `soak::tests::a_free_port_is_free_and_the_gpus_memory_is_read` couldn't bind a port that `free_port` had just let go of. That's a race with the gate's other servers on port 0, which may take the port in between. Alone, the test passed 3 of 3. It ran because `Cargo.toml` is the workspace's, and its change reaches every check.
- **G0 passed** on `c55f83a` (#131 merged meanwhile), 20261212-061315, 47 steps; the notes' index kept both fixes' entries.
- **G1 passed** at `8526cb0` (20261212-061803, 29 min 21 s), first time: 155 steps over everything, as `Cargo.toml` changed. The tests in 4 min 29 s, the new one among them; every example's smoke run; the stress run, 52 test binaries 3 times side by side on 2 CPUs each, 0 failed, in 2 min 25 s; with CUDA, the tests in 2 min 35 s and every smoke run; Python's; and the app's, its 95 end-to-end specs passed in 42 s, `jobs.spec.ts`'s scan among them, and Vitest's stress run.

## Follow-ups and known gaps

- **xtask's free-port test is racy** under a gate that reaches everything: see Gate. It should keep its listener while it checks the port.
- **`serve.rs`'s other two tests** still leave their server running if an assertion fails before they stop it. `Serving` would close that; they're left as they were.
- **The live view's dropped frames on the CPU:** the simulator can't make 53 frames a second of the binned mode on the CPU, in any build, and the status rightly says so. Left as it is.
- **A frame far from focus still costs more than one in focus** (0.4 s against 0.1 to 0.3 s here), because the widest blur is 48 pixels. On a much slower machine, or one with the CPUs shared, a scan's frame could again take longer than its 10 s. Rendering the widest blurs at a coarser scale would bound that, at the cost of changing the frames; not done here.
