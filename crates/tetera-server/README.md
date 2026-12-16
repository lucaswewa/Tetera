# tetera-server

Tetera's server, L6 (plan §6.2): the binary that serves the instrument over HTTP, through `tetera-api`.

- **Its configuration** is `configs/tetera.toml`, or the file `--config` names; without either, the defaults. Every key has a default, so a file names only what it changes, and a key it doesn't know is refused with its name. The tables:
  - `[server]`: the address and port, `127.0.0.1:8310`;
  - `[data]`: the data root, `./.tetera/` in development, and the scratch root;
  - `[simulator]`: the sample, the clock's rate, the GPU, the camera's sensor, the light, where the stage starts;
  - `[objectives]`: the catalogue, and the objective fitted;
  - `[log]`: `tetera-log`'s filter, standard error, journald and files;
  - `[power]`: the power actions (ADR-0024): `dry_run`, to make every request one; the service's `unit`, and `user_unit` for a user unit; Windows's `windows` folder through interop; the `wsl_task` that restarts WSL; and the `delay_s` before a reboot or a shutdown;
  - `[web]`: `root`, the built app's folder, served at `/` (ADR-0036); it must hold `index.html`, or the server won't start. Without it, `/` answers 404.

  Relative paths are from the file's folder, but the data root is from where the server runs, and log files go in the data root.
- **The settings** a person changes, through `tetera-api`'s `settings` Thing, are kept in the data root's `settings/settings.toml`, and read at the start (P1.20b): the log filter replaces `[log]`'s, and the data and scratch roots `[data]`'s. When they move the data root, the settings stay in the configured one's folder, the file's or `--data-root`'s, so the next start finds them. An older settings file is migrated; one from a newer Tetera stops the start, saying so.
- **Its command line** overrides the file: `--address`, `--port`, `--data-root`, `--web`. `--check` prints the configuration it would use, and exits.
- **Once it serves,** it prints `tetera-server: listening on http://<address>` on its standard output: with `port = 0` the system picks the port, and the line says which (P4.01b).
- **It stops gracefully** on Ctrl-C or SIGTERM: unfinished invocations are cancelled, the Things are stopped, within 5 s. It hears them before it prints its listening line, so a signal sent as soon as that line is read stops it the same way.
- **Its power actions run for real,** with the `Spawn` runner, unless `[power] dry_run = true`. The polkit rule and the Windows task they need are installed by hand: [`packaging/linux`](../../packaging/linux/README.md) and [`packaging/windows`](../../packaging/windows/README.md).
- **As a service,** it runs under systemd in WSL: [`packaging/linux`](../../packaging/linux/README.md). A browser on Windows reaches it at <http://localhost:8310>: [`packaging/windows`](../../packaging/windows/README.md) ([ADR-0018](../../docs/adr/0018-the-service-in-wsl2-systemd-start-up-networking-and-devices.md)).

## How to try it

```bash
cargo run --release -p tetera-server
```

Then open <http://localhost:8310/docs> on Windows, or `curl` as `tetera-api`'s README shows. It logs `serving url=http://127.0.0.1:8310 app=none backend=cuda sensor=[5472, 3648]`, then prints its listening line, once it is ready. `cargo xtask app` builds the app and serves it too, at <http://localhost:8310/> ([`web/`](../../web/README.md)).

```bash
cargo run -p tetera-server -- --check                  # the configuration it would use
cargo run -p tetera-server -- --port 9000 --data-root /tmp/tetera
```

It builds with the `cuda` feature by default, which needs no CUDA toolkit: on a machine without a GPU, or with `[simulator] gpu = false`, the camera renders on the CPU, on a 912 × 608 sensor.

VS Code's **Debug the server** configuration runs it under the debugger.
