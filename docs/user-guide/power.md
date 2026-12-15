# Power

The Power tab restarts Tetera's service or WSL, and reboots or shuts down the Windows PC, from the browser. Use it when the instrument's computer is out of reach, or when a restart is the way out. Each action is asked for, then confirmed within its time, and both steps show the commands it runs. A dry run logs the commands and runs none, so you can see what an action would do.

## Its parts

- **As a dry run:** a tick, for each action asked while it is ticked. When the server makes every action a dry run, the tab says so in its place.
- **The actions,** each with what it does, and *It runs:* the commands:
  - **Restart the service:** Tetera's server stops and starts again.
  - **Restart WSL:** WSL stops and starts, and the service with it.
  - **Reboot the PC** and **Shut the PC down:** the Windows PC, after a few seconds' wait. Their buttons are red.

## Ask for a dry run

`cargo xtask app` runs `configs/tetera.toml`, whose power acts: a reboot confirmed is a real one. Unless the tab says *The server makes every action a dry run…*:

1. Tick **As a dry run** before you ask for anything. The tick lasts only while the tab is open: tick it again each time you come back.
2. Confirm nothing whose dialog doesn't say *A dry run: the commands are logged, and none is run.*

## Run an action

1. Press the action's button, such as **Restart the service…**. A dialog asks, such as *Restart Tetera's service?*: *Nothing runs until you confirm.*, whether it is a dry run, and *It runs:* with the commands.
2. Read the commands. *Confirm within 30 seconds.* counts down.
3. Press the dialog's button, such as **Restart the service**, to confirm; or **Cancel**, or Escape, and nothing runs. A click outside the dialog does nothing.

If the time runs out, the dialog says *The time to confirm is up: cancel, and ask again.*, and its button is disabled. Press **Cancel** and ask again.

What it came to shows under the action:

- *Done as a dry run: the commands were logged, and none was run.* The server's log has them: see [Logging](logging.md).
- *Confirmed: the server restarts, and the app comes back by itself.* The rail says *Restarting*, and after 2 s the tab's place says *Tetera is restarting…*. The app comes back once the server answers. A server not back within two minutes is shown as *Lost*, and the app goes on trying.
- *Sent: the server went away as it restarts, and the app comes back by itself.* The server stopped before it answered, as a restart may.
- *Confirmed: the commands ran.* For a reboot or a shut-down.

## While a job runs

A hardware job queued or running, such as a scan, refuses each action, naming the job, so a restart doesn't cut it short.

1. Wait for the job to end, or cancel it, and ask again.
2. Or press **Force it** under the refusal. The dialog says *Forced: a hardware job queued or running is cut short.* Confirm only if you mean it.

## Restart from Settings

When a change waits for the next start, [Settings](settings.md#a-restart-is-needed) offers **Restart Tetera…**, which asks for the same restart of the service. It has no tick of its own: it is a dry run only when the server makes every action one.

## What it says

| It says | What it means |
|---|---|
| *Reading the actions.* | The tab is asking the server what it can do. |
| *The actions can't be read: …* | The server didn't answer; it says why. |
| *The server makes every action a dry run: it logs the commands, and runs nothing.* | The configuration's `[power] dry_run` is on. Nothing runs. |
| A refusal naming a job, with **Force it** | A hardware job is queued or running. |
| *The time to confirm is up: cancel, and ask again.* | The confirmation lapsed; nothing ran. |
| Another refusal, in the server's words | The request or its confirmation was refused; it says why. |

See also: [Settings](settings.md#a-restart-is-needed) · [Logging](logging.md) · [About](about.md) · [The guide](README.md) · [Checkpoint G](../m4/manual-tests.md#checkpoint-g-settings-logging-about-and-power)
