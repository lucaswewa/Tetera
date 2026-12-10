# Milestone 4: manual tests

How to try each phase by hand, in the app. The agent runs each phase's entry and records the result in the phase's notes, with its screenshots. The owner runs the milestone's checkpoints (Q43).

Every entry runs in WSL, in `~/repos/Tetera`, on the phase's branch or on `main` after it. A page is opened in a browser on Windows, at `http://localhost:8310/` from `cargo xtask app`, or at `http://localhost:8380/` from `cargo xtask app --dev`; manual checks that need a port of their own use 8311–8319.
