# Scan

The Scan tab, headed *Scan workflow*, takes many frames in one run: tiles over an area, or planes through z. You fill in a form in the pane, and beside it the tab says what the scan will take and draws its plan, before anything moves. Once it runs, it follows the scan to its end, and its frames go into a project as one dataset. An extension's workflows run from here too.

## Its parts

- **The form,** in the pane: what to scan, where, and how; then the project and the dataset's name.
- **The plan's line,** beside it: how many tiles or planes, about how long, and how many bytes before compression. **Start the scan** is beside it.
- **The warnings,** under the line, while something may spoil the scan.
- **The map,** for an area: each tile in the order it is taken, and where the stage is. Beside it, the stage's whole travel with the plan in it. On the map +x is to the right and +y down.
- **The ruler,** for planes: each plane on z, and where the stage is.

## Plan a scan

1. Under **What to scan**, choose **An area**, **A z range** or **Planes here**.
2. Fill in its fields:
   - **An area:** x and y for **One corner** and for **The opposite corner**. **Here** puts in where the stage is. Then **Overlap, %**, how much each tile overlaps its neighbours, and **Autofocus**: *Never*, *First tile*, or *Every few tiles*, with **Tiles from one autofocus to the next**.
   - **A z range:** **From z, µm** and **To z, µm**, each with **Here**, and **Step, µm**.
   - **Planes here:** how many **Planes** around where the stage is, and their **Step, µm**.
3. **Settle after each move, ms** is how long to wait after each move.
4. **Exposure** is *The live view's*, its value said under it, or *The scan's own*, typed in **The scan's exposure, ms**.
5. **Straighten against the vibration,** off at first, takes the microscope's vibration out of each frame: down a frame, straight edges come out wavy, as the camera reads its rows one after another. It takes a frame or two more at each place, and keeps the frames as they came in a dataset of their own, the scan's name with *(raw)* after it, so the scan holds twice the bytes. A frame it can't be told for, such as one of bare glass, is left as it came.

Each place is held to the stage's travel, and each field's range is under it. A value outside it is refused at the field, such as *At most 50* for the overlap, and the plan waits until every field is right.

The plan is the server's, asked for a moment after each change: to the form, to where the stage is, to the objective or its calibration, or to the live view's exposure. Move the stage on the [Control](control.md) tab and come back, and the plan follows. The form is kept as you leave the tab.

## Choose where it goes

1. Under **Project**, choose one, or press **New project…**, type **Its name** and press **Make it** or Enter. The new project is chosen.
2. Type **The dataset's name**, or leave it empty for the date and time it starts.

A name the server refuses, such as one with a `/`, is refused at the field in the server's words.

## Read the warnings

Each shows while its cause lasts:

- *No objective is fitted, and a scan needs one: say which on the Control tab.* The link opens Control.
- *…'s pixel size isn't calibrated, but taken from its magnification: tiles may overlap more or less than asked.* Calibrate it in [Settings, Calibration](settings.md#calibration).
- *The scan needs … before compression, and the data's disk has … free.*

## Run it

1. Press **Start the scan**. With no project chosen, nothing starts: the project's field says *Choose a project, or make one, for the scan to go in.*
2. The tab says *Scanning.*, the tile or plane it is at, and about how long is left. On the map each tile fills as it is taken and the next is outlined; on the ruler, each plane. The form waits while it runs.
3. **Pause** stops at the next position, and the stage holds where it is. **Resume** goes on.
4. **Cancel** stops it. The tiles taken are kept, and the tab says how many.
5. At its end the tab says how many tiles or planes, how long it took, and its name and project. **Open in the Gallery** opens the dataset; **Back to the plan** shows the form's plan again.

The scan holds the instrument while it runs, and the [Control](control.md#while-a-job-holds-the-instrument) tab says so. **Halt** there cancels it. A scan is the server's, not the page's: any page or window, loaded again or opened later, shows the same scan and can pause or cancel it.

## A first scan

On the simulator, with 20x fitted and the stage at x 2000 and y 2000 (**Move to** there on [Control](control.md#move-the-stage) if it isn't):

1. Choose **An area**, and press **Here** for both corners. The plan is one tile.
2. Type 3000 and 2700 for **The opposite corner**. The plan becomes four tiles, two by two.
3. Make a project, *Liver*, with **New project…**.
4. Press **Start the scan**, and wait for its end.
5. Choose **A z range**, from 1000 to 1008 µm, by 2 µm: five planes. Start it too.
6. Open the [Gallery](gallery.md): *Liver* holds both.

## The extensions' workflows

When an installed extension offers a workflow, or a panel for this tab, **What to run** heads the pane: *A scan*, Tetera's own, then each extension's. It isn't there when there is nothing else to choose.

1. Choose a workflow. Its form fills the pane; beside it, what it does and which extension it is from.
2. Fill in the form. A workflow that runs on a dataset asks for its **Dataset**: the ID at the end of the dataset's address in the Gallery, `#/gallery/<id>`.
3. Press **Run**, or the button the extension names. What is lacking is said before anything is sent: a field that lacks a value says *Needed*.
4. Follow its progress, here and in the status panel's jobs, then *Done in …*. A link opens each dataset it made in the Gallery, and *What it gave* holds the rest. **Cancel** stops it.

## What it says

| It says | What it means |
|---|---|
| *Asking what it will take.* | The plan is being worked out. |
| *What it will take is said once every field is right.* | A field is refused; put it right. |
| *This scan can't be done: …* | The server refuses the plan, such as one of more than 100,000 positions. |
| *Waiting for the job before it to end.* | Another hardware job holds the instrument; the scan starts after it. |
| *Paused: the stage holds where it is.* | Paused, by this page or another. |
| *Failed at tile … of …: …* | It stopped on a fault, such as a stage alarm; the tile is drawn in red. Home the stage on Control. |
| *… tiles of … are kept.* or *Nothing of it is kept.* | What is left of a scan that was cancelled or failed. |
| *Needed* | A workflow's field lacks a value. |
| The server's words at a field, or above the form | It refused a workflow's field, or the whole request. |

See also: [Control](control.md) · [Gallery](gallery.md) · [Settings, Calibration](settings.md#calibration) · [The keys](keys.md) · [The guide](README.md) · [Write an extension](../extensions/guide.md)
