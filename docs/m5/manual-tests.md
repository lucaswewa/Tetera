# Milestone 5: manual tests

How to try each phase by hand, on the instrument. The agent runs each phase's entry on the camera and records the result in the phase's notes; the owner's own runs of the driver phases, and Checkpoint H, are recorded afterwards.

Every entry runs in WSL, in `~/repos/Tetera`, on the phase's branch or on `main` after it, with the camera attached to WSL (`cargo xtask doctor` says so from P5.01c). A page is opened in a browser on Windows, at `http://localhost:8310/` from `cargo xtask app`; manual checks that need a port of their own use 8311–8319. Entries are added with their phases.
