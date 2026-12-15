# Milestone 5: manual tests

How to try each phase by hand, on the instrument. The agent runs each phase's entry on the camera and records the result in the phase's notes; the owner's own runs of the driver phases, and Checkpoint H, are recorded afterwards.

Every entry runs in WSL, in `~/repos/Tetera`, on the phase's branch or on `main` after it, with the camera attached to WSL (`cargo xtask doctor` says so from P5.01c). A page is opened in a browser on Windows, at `http://localhost:8310/` from `cargo xtask app`; manual checks that need a port of their own use 8311–8319. Entries are added with their phases.

## P5.01a: The instrument from its parts

No camera needed: the fake one stands in for it. Build the app and the release server, and write a configuration with the fake camera, in a scratch folder of your own:

```bash
cargo xtask app --smoke
```

```bash
cargo build --release -p tetera-server
```

```bash
printf '[server]\nport = 8311\n[data]\nroot = "%s/data"\n[camera]\ndriver = "fake"\n[objectives]\ncatalogue = "%s/configs/objectives.toml"\n' "$HOME/rig" "$PWD" > ~/rig.toml
```

```bash
target/release/tetera-server --config ~/rig.toml --web web/dist
```

- [ ] The server's `serving` line says `devices=Devices { camera: Fake, stage: Virtual }`, and the GPU's line in the status says "the previews are made on" the GPU.
- [ ] At `http://localhost:8311/`, the Control tab's *Start* shows the fake camera's moving stripes, 640 × 480; jogging the stage doesn't move them.
- [ ] A burst captured from the Control tab opens in the viewer; its metadata says `"simulated": false` and names the devices, `fake` and `virtual`.
- [ ] Settings' Simulator section: loading a sample, or a target, is refused, saying "needs the simulator's camera, and this camera is `fake`". (The section is still shown; P5.03c hides it with a real camera.)
- [ ] Stopped by its process's id, and started again with `clock_rate = 10.0` under `[simulator]` in `~/rig.toml`, it refuses to start: "the camera (`fake`) isn't the simulator's, so the clock runs at real time".
- [ ] With `driver = "tucsen"`, it refuses to start: "the camera's driver `tucsen` isn't in this build yet".
- [ ] `cargo xtask app`, the shipped configuration: the virtual instrument as before, a sample loaded and the H&E live.
- [ ] `cargo run --release -p tetera-api --example rig` prints the refusals, a snapped frame 640 × 480 and a burst of three.
