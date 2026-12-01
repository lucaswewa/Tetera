# Milestone 2: manual tests

How to try each phase by hand, and the milestone's demo. The agent runs each phase's entry and records the result in the phase's notes; the owner runs it too before the phase is pushed, and runs the milestone's demo (ADR-0001).

Every entry runs in WSL, in `~/repos/Tetera`, on the phase's branch.

## P2.00: The status while a job holds the camera

- **Prerequisites:** the phase's branch; the CUDA toolkit 13.3 in WSL, and the GPU.
- [ ] `cargo run --release -p tetera-api --features cuda --example scan` — expect, at the paused snake through the `scan` Thing, the line `paused after tile 4 of 9, … 2.2 s on, still 44 %, "paused"; the camera "ok", ["held by `scan`"]`, and the snake ending as before.
- [ ] `cargo xtask soak --minutes 5 --every 5` — expect a line `- **The status:** read about 300 times, never at Fault.`, each series flat, and `soak: pass`.
- [ ] **Broken on purpose:** in `crates/tetera-api/src/status.rs`'s `read`, pass `None` to `camera` in place of `held`, and `false` to `watch.camera` in place of `held.is_some()`; then `cargo xtask soak --minutes 3 --every 5` — expect `- **The status read a Fault,** of … reads: camera … times, first "streaming, but no frame for 2.0 s"` and `soak: FAIL`. Put the two arguments back with `git checkout crates/tetera-api/src/status.rs`.
- [ ] With the service or `cargo run --release -p tetera-server --features cuda -- --port 8311 --data-root /tmp/p200`, the camera streaming (`curl -X POST http://127.0.0.1:8311/camera/start_streaming`), its project made (`curl -X POST -H 'Content-Type: application/json' -d '{"name": "Tonsil 3"}' http://127.0.0.1:8311/datasets/create_project`), a scan started as `crates/tetera-api/README.md`'s *Scans* shows, then, once `curl http://127.0.0.1:8311/scan/running` shows it (a pause before it starts finds no scan), `curl -X POST http://127.0.0.1:8311/scan/pause` — expect `curl http://127.0.0.1:8311/status/status` to give the camera `"level": "ok"`, `"reasons": ["held by `scan`"]` however long it stays paused; after `scan/resume` and the scan's end, `"reasons": ["streaming"]`.
- **Result:** see the [notes](notes/P2.00-the-status-while-a-job-holds-the-camera.md#manual-test).
