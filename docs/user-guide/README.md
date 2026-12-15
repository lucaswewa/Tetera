# Tetera's user's guide

This guide is for the person at the microscope. It says what each of the app's eight tabs is for, and how to do the common tasks in each, step by step. In Milestone 4 the instrument is a simulator: a virtual camera, stage and slide, which behave as the real ones do. The real devices are [Milestone 5's](../implementation-plan.md#milestone-5-real-hardware-and-performance).

## Open the app

The app runs in a browser on Windows, and the server behind it runs in WSL. You need the tools of the [set-up](../setup/toolchain.md), and Node 24 or later, in WSL.

1. In WSL, in Tetera's folder, run:

   ```bash
   cargo xtask app
   ```

   It builds the app and the server, then runs the server with `configs/tetera.toml`. It is ready when it says *tetera-server: listening on http://127.0.0.1:8310*.
2. In a browser on Windows, open `http://localhost:8310/`. The app opens on the Control tab.
3. To stop it, press Ctrl-C in the terminal.

`cargo xtask app --port <port>` serves it on another port. Working on the app itself is in [the app's README](../../web/README.md).

With this configuration the Power tab's actions are real: read [Power](power.md#ask-for-a-dry-run) before pressing anything there.

## The parts every tab shares

### The rail

The bar down the left side holds the tabs: Control, Scan, Gallery and Workspace at the top, for the work; Settings, Logging, About and Power at the bottom, for the instrument itself. The tab that is open is filled with the accent colour, and the browser's window is named after it.

- **Each tab has its own address,** such as `#/control` or `#/gallery`, so a tab can be bookmarked or opened in a second window. `#/` opens Control.
- **The keys 1 to 8** open the tabs in the rail's order, unless the focus is in a field, a list, a menu or a dialog. [The keys](keys.md) lists the rest.
- **Skip to the content** is the first thing Tab reaches. It takes the focus to the tab's heading.

### The Status Indicator

Under the tabs, an icon over a word says how the instrument is: **OK**, **Degraded**, **Fault** or **Unknown**. It is Unknown until the server first answers, while the server is lost, and once its news is 5 s old. A number beside it counts the notices you haven't read.

Press it to open the status panel beside the rail. It holds:

- **The instrument:** each part, such as the camera, the stage, the GPU, the disks, the jobs, WSL and the extensions, with its level and its reasons. *As read at* says when. Under WSL it may be *Degraded* because WSL's clock has drifted from Tetera's by more than a second; its reason says so.
- **Jobs:** those *Running and queued*, each with its progress, **Cancel** and its log; and *The last ten ended*, with how and when each ended.
- **Notices:** the last 100, the newest first. Opening the panel counts them read.

Press Escape, its close button or the indicator again to close it.

### The connection

Under the indicator, one word says how the app stands with the server:

| Word | What it means |
|---|---|
| Waiting | The app hasn't heard from the server since it opened. |
| Online | The server answers. |
| Lost | The server has said nothing for 3 s, or its connection closed. The app keeps trying. |
| Mismatch | The server's API isn't the one this app was built for. `cargo xtask app` builds both together. |
| Restarting | The server is away for a restart you asked for, in [Settings](settings.md#a-restart-is-needed) or [Power](power.md). |

When the server has been away for 2 s, a page takes the tab's place: *The server isn't answering*, or *Tetera is restarting…* for a restart you asked for. The tab is kept behind it, and comes back as it was once the server answers. You needn't reload.

### Notices

What the app tells you shows at the bottom right, over the page, three at a time: *Information*, *Done*, *Warning* or *Failed*, each with its icon. Information and Done go after six seconds, or later while the pointer or the focus is on them. Warnings and failures stay until you close them. Every notice is also kept in the status panel, under *Notices*.

Press F8 to reach the notices from the keyboard, and Escape to close the one with the focus.

If a tab itself goes wrong, it says *Something went wrong in …* or *… couldn't be loaded*, with **Load it again**.

### The theme and the accent

The app follows the computer's light or dark mode. To choose for yourself, open [Settings, Display](settings.md#display): a theme, one of nine accent colours, and **Reset**. This browser keeps your choice.

## The pages

| Page | What it covers |
|---|---|
| [Control](control.md) | The live view, the camera, the stage, autofocus, the objective and the light |
| [Scan](scan.md) | Planning and running a scan, and the extensions' workflows |
| [Gallery](gallery.md) | Projects and datasets, import and export, the viewer, volumes and depth maps in 3D |
| [Workspace](workspace.md) | Recipes, their runs and results, and reports |
| [Settings](settings.md) | The system, the display, the camera, the stage, calibration, extensions and the simulator |
| [Logging](logging.md) | The server's log, filtered and followed |
| [About](about.md) | What Tetera is and runs on, and its licences |
| [Power](power.md) | Restarting the service or WSL, and rebooting or shutting down the PC |
| [The keys](keys.md) | Every key the app answers, by place |

See also: [the documentation](../README.md) · [the app's README](../../web/README.md) · [Milestone 4's manual tests](../m4/manual-tests.md)
