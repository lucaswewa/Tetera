# Settings

The Settings tab holds what the server keeps from one start to the next: where Tetera keeps its files and what it logs, the camera's white balance and the live view's defaults, and the stage's speed. It also holds the app's look, the calibration of each objective, the extensions, and, on the simulator, the simulated slide and its faults. Each section has its own address, `#/settings/<section>`.

## Its parts

The sections are listed beside the page: **System**, **Display**, **Camera**, **Stage**, **Calibration**, **Extensions**, and **Simulator** when the instrument is simulated. Above the section, *A restart is needed* shows while a change waits for the next start.

Each value is the server's, shown as it changes here or anywhere else. A value outside its range is refused at its field, such as *At least 1*, and nothing is sent; a refusal from the server shows at the field, in its words. The instrument's own state, the objective fitted, the light and the camera's settings, is kept across a restart too.

## A restart is needed

A change to a folder, or to an extension, is taken at the next start. While any waits, the banner lists each with its reason.

1. Press **Restart Tetera…**. A dialog, *Restart Tetera?*, says that the app loses the server for a moment and a job running stops, shows what it would run, and says *A dry run* if it is one.
2. Press **Restart**, or **Cancel**.
3. The notice *Tetera is restarting.* shows, the rail says *Restarting*, and the tab's place says *Tetera is restarting…*. The app comes back by itself once the server answers.

A dry run says *A dry run: nothing restarted. The server logged what it would run.* Otherwise **Restart** runs the commands shown: read [Power](power.md#ask-for-a-dry-run) first.

## System

Where Tetera keeps its files, and what it logs.

- **Data folder** and **Scratch folder:** type a folder and press **Apply**. Each is taken at the next start; its hint says the one *In use now*. **Reset** goes back to the configuration's.
- **Log filter:** which records the server keeps, as `RUST_LOG` takes it, such as `info,tetera_api=debug`. Type it and press Enter or **Apply**: it is in force at once. Its hint says the filter in force now, and the configuration's. **Reset** goes back to the configuration's.

## Display

How the app looks, kept by this browser.

- **Theme:** *As the computer is*, *Light* or *Dark*. *In use* says which is shown.
- **Accent:** one of nine colours.
- **Reset** goes back to the computer's theme and the magenta accent.

## Camera

Taken at once, and kept by the server.

- **White balance:** the red, green and blue gains the live view applies. **Reset** balances them for the light's colour temperature as it is now.
- **The live view's defaults:** **JPEG quality**, and **Most frames a second**, fewer if the camera is slower. **Reset** goes back to a quality of 80 and 60 frames a second.

## Stage

**Speed, µm/s:** how fast the stage moves when a move names no speed, as on the [Control](control.md#move-the-stage) tab. **Reset** goes back to 5000.

## Calibration

The objective fitted, calibrated step by step: *For the … objective.* Each step is a job on the instrument, and makes a new version of the objective's calibration, which the live view and new datasets use from their next frame. With no objective fitted, fit one on the Control tab first.

The steps are **Dark**, **Flat field**, **Pixel size** and **Colour**, each *Not done*, *Waiting its turn*, *Running*, *Done*, *Failed* or *Cancelled*. The wizard opens at the step to do next; press another to see it. Each says what to do first.

1. **Dark:** nothing to load. Set the live view's exposure first, as the flat field will need it: with no slide, the field bright but under 90 % of full scale. A dark is for one exposure. Press **Run**. The light is turned off, and on again after.
2. **Flat field:** the dark first, at the same exposure. Take the slide off, or put clear glass under the objective, and press **Run**.
3. **Pixel size:** a sample with texture, in focus: load a section, and run [autofocus](control.md#autofocus) first. Press **Run**.
4. **Colour:** the dark and the flat first, then the colour chart, centred under the objective. On the simulator the step puts the chart there itself, and takes it off after. Press **Run**.

While a step runs it shows its progress, with **Cancel**. A step done says what it found, such as the pixel's size in µm, with **Run again**. A step that failed says why, with **Retry**. When all are done, it says *Every step is done for this objective. Choose one to run it again.*

Under **Versions**, *In use* says which version is used, when it was made, and what it holds. Choose an older **Version** and press **Use this version** to go back to it.

## Extensions

The extensions installed: what each adds, its nodes, workflows, panels and permissions, and what this start did with it.

- **Install a package:** press **Choose a package…** and choose a `.tetx` file, an extension's package, or a newer version of one installed. It says *… is installed, for the next start.*, or *… is installed already: nothing changed.* **Cancel** stops one being sent.
- **Disable**, **Enable** or **Remove** an extension. Each change waits for the next start, as *Waits for a restart* says. **Keep** undoes a removal until then.

What this start did is *Loaded*, *Disabled*, *Removed* or *Failed to load*, with why. [Write an extension](../extensions/guide.md) says how to make one.

## Simulator

The simulated instrument, for trying the app.

- **The sample:** what is on the stage. Set its **Seed**, **Thickness, µm** and **Folded in places**, then **Load**. **Unload** takes the slide off, as the flat field needs.
- **A calibration target:** a stage micrometer or the colour chart, in the sample's place. Give x and y on the slide, or leave them empty for under the objective, and press **Load the target**.
- **Faults:** what *The stage* and *The camera* say now, then four faults, each with **Inject**: the stage stalls, is in alarm, or is at a limit, and the camera stalls. Home the stage on the Control tab to clear its alarm or limit; **Clear** ends the camera's stall.

## What it says

| It says | What it means |
|---|---|
| *The settings can't be read: …* | The server didn't answer; it says why. |
| *Refused: …* | The server refused the change; it says why. |
| *Not installed: …* | The package was refused; it says why. |
| *It failed: …* | A calibration step's job failed, such as the pixel size over bare glass: *needs a sample with texture, in focus*. |
| *No objective is fitted: fit one in the Control tab, then calibrate it here.* | Say which objective is fitted on Control. |
| *Injected: ….* | A fault is on. A stage's alarm shows in the Control tab's stage panel, and a stall in the status. |

See also: [Control](control.md) · [Power](power.md) · [Logging](logging.md) · [The guide](README.md) · [Checkpoint G](../m4/manual-tests.md#checkpoint-g-settings-logging-about-and-power)
