# Windows as a second platform: manual tests

How to try each W-phase by hand. The agent runs each phase's entry and records the result, and the platform it ran on, in the phase's notes. The owner's run of Checkpoint W is recorded afterwards.

On Windows, every entry runs in PowerShell, in the Windows working copy (`C:\repos\Tetera` on this PC), on the phase's branch or on `main` after it. In WSL, every entry runs in `~/repos/Tetera`, as before. A page is opened in a browser on Windows at `http://localhost:8310/`. Manual checks that need a port of their own use 8311–8319. Entries are added with their phases.
