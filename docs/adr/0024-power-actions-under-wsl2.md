# ADR-0024: Power actions under WSL2

- Status: Accepted
- Date: 2026-11-29
- Phase: P1.20c

## Context

- **The owner wants four actions** (D20, Q13): restart the service, restart WSL, and reboot or shut down the Windows PC. The Power tab (M4) will offer them.
- **Tetera runs inside WSL2's VM** (ADR-0003, ADR-0018). `systemctl reboot` there restarts only the VM, not the PC. The PC is Windows's to reboot, through `shutdown.exe`.
- **WSL's interop** runs a Windows program from Linux, as the Windows user who started WSL. It works from a systemd unit: on this PC, `cmd.exe` and `schtasks.exe` answer from a transient user unit. A service's `PATH` doesn't have Windows's folders in it, though, so the programs are named by their full paths under `/mnt/c`.
- **WSL can't restart itself from inside.** `wsl.exe --shutdown` stops the VM, and with it the process that asked. Nothing is left to start it again.
- **The service restarting itself:** `systemctl restart` waits for its job by default. The service's own stop then kills the `systemctl` that asked, along with everything else in the service's cgroup. Even with `--no-block`, on this PC's user unit, the stop's SIGTERM reached `systemctl` before it had exited: the restart happened, but the action said it had failed.
- **The service runs as a user of its own** (`DynamicUser`, ADR-0018), which may not manage units unless polkit allows it.
- **An action that reboots the PC is not undone.** It must not run by accident, or from a test.

## Decision

1. **Four actions, each a list of commands** that the configuration's `[power]` table decides:
   - **restart the service:** `systemctl restart --no-block tetera.service`. With `--no-block`, `systemctl` hands the job to systemd and returns. The unit's `KillMode=mixed` sends the stop's SIGTERM to the server alone, which stops gracefully, so `systemctl` finishes and says so. `user_unit = true` adds `--user`, for the user unit that development tests with;
   - **restart WSL:** `schtasks.exe /Run /TN "Tetera restart WSL"`. That task, on Windows, shuts WSL down, then starts the distribution again, and with it the service;
   - **reboot** and **shut down** Windows: `shutdown.exe /r` or `/s`, waiting `delay_s`, 5 s by default, so the answer reaches the client first. `shutdown.exe /a` cancels within the wait.

   The Windows programs are run from `windows`, `/mnt/c/Windows/System32` by default, also as their working folder, so `cmd.exe` doesn't complain about a UNC path.
2. **Two steps.** A request names an action. It answers with a token, the commands it would run, and when it expires: 30 s after it was made. A confirmation gives the token back, and only then do the commands run. A token is used once: confirmed, expired or unknown, it is refused, and the client asks again. A token is 128 random bits from `/dev/urandom`.
3. **A dry run executes nothing.** It runs through both steps, and logs each command it would have run.
   - **A request asks for one** with `dry_run`.
   - **The server makes every request one** with `[power] dry_run = true`.
4. **Only the server binary acts.** The library's servers, which tests and examples build, have a runner that refuses every command. A test that reaches a command records it, through a runner of its own, and never runs it.
5. **Each step is logged:** the request at `info`, each command at `warn` before it runs, a dry run's at `info`, and what fails at `error`.
6. **The polkit rule** lets the service's user, `tetera`, restart `tetera.service` and nothing else. The Windows task is registered by a script. The owner installs both, as both need administrator rights: [`packaging/linux`](../../packaging/linux/README.md) and [`packaging/windows`](../../packaging/windows/README.md).

## Consequences

- **Gains:**
  - a click can't reboot the PC: it takes a request and a confirmation within 30 s;
  - tests and examples go through every step of every action, and nothing acts;
  - restarting WSL and Windows works from a service that has no Windows shell.
- **Costs:**
  - restarting WSL needs a Windows task installed by hand, and the server can't tell whether it is there until it is run;
  - a reboot or a shutdown ends WSL with everything else, mid-job if a job is running: the Power tab must say so;
  - a client may not read a confirmation's outcome: the service it restarts stops within a moment, and the invocation with it. The client sees the service go, then come back;
  - confirming isn't authenticating. Anyone who can reach the server can request and confirm, and the server listens on `127.0.0.1` only (Q11).
- **To watch:**
  - whether interop works from the system unit, as it does from a user unit: the owner's manual test at M1's close;
  - jobs running when a power action is confirmed. M4's tab can warn, or a later phase can refuse.

## Alternatives considered

- **One step, with a flag that says "I mean it":** a client that sends the flag by mistake reboots the PC.
- **`wsl.exe --shutdown` from inside, then `wsl.exe` again:** the second never runs.
- **`systemctl reboot` for a reboot:** it reboots only the VM.
- **The server exiting with a code that makes systemd start it again** (`RestartForceExitStatus=`): no polkit rule, but the server would need a way to end itself from a Thing, and systemd would count each restart as a failure.
- **Running power actions as root, through `sudo`:** a password for the service, or a sudoers rule wider than polkit's, which names the unit and the verb.
- **A dry run only in tests, by a test-only runner:** the owner wants to try every action on the real server without consequences, so it is a switch on the request and on the server.
