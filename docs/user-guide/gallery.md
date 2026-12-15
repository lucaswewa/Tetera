# Gallery

The Gallery holds what the instrument has made: projects, and in each its datasets. A dataset is one capture, scan, workflow's run, recipe's result or import, with its frames, files and what was made of it. From here you open a dataset, look at its frames in deep zoom, draw and measure on them, open a volume or a depth map in 3D, export what others read, and import pictures from elsewhere. It shows what changes as it changes, whichever page or job made the change.

## Its parts

- **The pane:** *Projects*, each with how many datasets it holds, and **New project…**.
- **A project's datasets,** beside it: its name, **Import pictures…**, **Rename…** and **Delete…**; the search and the sort; then a card for each dataset, with its thumbnail, name, kind, frames, size and date.
- **A dataset's page,** at `#/gallery/<id>`, in the cards' place.
- **The viewer,** **3D** and **the surface**, each a page of its own, reached from a dataset's page.

## Projects

1. Press **New project…**, type **Its name**, and press **Make it** or Enter. A project keeps datasets together, in a folder of its name.
2. Press a project in the pane to show its datasets.

**Rename…** and **Delete…** beside its name rename it or delete it. A project's folder takes its new name too, and a rename waits for the jobs running to end.

## Find a dataset

- **Search by name or kind** keeps the cards that match, and says how many, such as *1 of 2 datasets*. The search stays as you leave the tab and as you choose another project: clear it if a project seems empty.
- **Sort by** *Newest*, *Name* or *Size*.
- **Open a card** to open its dataset. **Back to …** goes back to its project.

## Where datasets come from

- **A scan,** from the [Scan](scan.md) tab, or a workflow of an extension's.
- **A recipe's result,** from the [Workspace](workspace.md#run-a-recipe-on-datasets).
- **An import,** of pictures, below.
- **A capture:** no tab captures in this milestone. With the live view started on [Control](control.md), open the developer's page of Things at `#/dev/things/capture`. Type `capture`'s input as JSON, such as `{"project": "Liver", "name": "a burst", "kind": {"kind": "burst", "count": 5}}`, or with `"kind": {"kind": "single"}` for one frame, and press **Run**.

## A dataset's page

- **Its facts:** what made it and when, its frames, pixels and format, a pixel's size, the step between planes or frames, its size on disk, and its ID.
- **View** opens its first frame in the viewer.
- **Where it came from,** for a recipe's result: the recipe as it ran, each step with its version and parameters, its inputs, and a link to *its source*.
- **Results,** for a dataset a recipe has run on, with **Its results in the Workspace**.
- **Files,** each to download; **Artifacts**, what was made of it, each with its kind and maker, and **View it**, **In 3D** or **See the report** where it has one.
- **Export,** below.
- **Frames,** fifty at a time, with **The 50 before** and **The 50 after**: each frame's name, its time after the first, where the stage was, its exposure and gain, and what a recipe gave of it. Each frame's number opens it in the viewer.
- **The instrument as it was,** when the dataset was made.

## Import pictures

1. Choose a project.
2. Drop PNG, TIFF or JPEG pictures on its datasets, or press **Import pictures…** and choose them.
3. Each goes from *Uploading* to *Importing* to *Imported*, with **Open it**, and a card of kind *Import* appears.

A file that can't be imported says *Couldn't be imported*, and why, at its name. **Cancel** stops an upload or an import, and **Put away** removes one that has ended from the list. Imports go on while you are in another tab.

## Export

On a dataset's page, under **Export**:

1. Choose a **Format**: *OME-TIFF, every frame*; *TIFF, a frame* or *PNG, a frame*, with its **Frame**; or *Deep Zoom, a pyramid*, for a dataset that has one, with **Black**, **White** and **γ**, the pyramid's own when left empty.
2. Press **Export**. Its percent shows; **Cancel the export** stops it.
3. Press **Download …** once it is done. The file is also listed among the dataset's files.

## Rename and delete

- **Rename…** on a dataset's page renames it. Its files and its address stay as they are.
- **Delete…** asks first, naming what goes with it: a dataset's results, or a project's datasets and theirs. It can't be undone. On a card, the Delete key asks the same.

## The viewer

The viewer shows a frame in deep zoom, at `#/gallery/<id>/view/<n>`, frames counted from 1. An image or a pyramid opened by **View it** is shown by itself.

- **Zoom** with the wheel, **Nearer** and **Farther**, or `+` and `−`; **The whole**, or `0`, shows the whole frame. **Move** by dragging, or with the arrows. A navigator shows where the view is in the frame. Nearer than one to one, each pixel is a square.
- **The frames** of a burst or a stack: the **Frame** slider, **Before** and **After**, or Page Up and Page Down. Each frame's name and z are shown, and the frames either side are read ahead.
- **The cursor's place** is said under the picture, in µm once a pixel's size is known, with a scale bar.
- **Over it** lists what came of this frame, such as a recipe's result or its labels. Tick one to lay it over the frame, and set **How strongly … is shown**, 60 % to start. A choice holds from frame to frame.

### Draw and measure

Under **Shapes**, choose a **Tool**: **Choose**, **Point**, **Line**, **Polygon** or **Box**.

1. **Point:** press on the frame. **Line** or **Box:** drag, or press at each end. **Polygon:** press at each corner, then double-click, press its first point, or press Enter.
2. While you draw, *Drawing:* gives its measures. Each shape is listed with its label, at first its kind and a number, and its measures: a point's place, a line's length, a box's or a polygon's area and perimeter. They are in µm where a pixel's size is known, and in pixels where it isn't.
3. Type over its **Label** to name it.
4. With **Choose**, press a shape to choose it, drag it to move it, or drag a handle to move a corner. **Remove …** removes it.

Each change is kept by the server as it ends, and every page sees it: the pane says *Saving…*, then *Saved.* Under the picture, **Measurements** gives each shape's row: its length and area, its pixels, and each colour's mean and deviation. **Export as CSV** downloads it. **Count the points of** counts a table's points inside each box or polygon.

### Outlines found in a frame

A run that found outlines, such as nuclei, lists them under **Over it** as *Outlines*. Tick them to draw them, with how many are in the view and in the frame, and how many to a mm². Click one to choose it; click between them to choose none.

Under the picture, a switch then offers *Measurements*, the run's table and its summary. In the table, a hundred rows a page, press a heading to sort by it, and **The rows before** or **The rows after** to page. Press a row's first cell to centre the view on its outline; click an outline to mark its row.

## A volume in 3D

**In 3D** beside a volume among a dataset's artifacts opens it.

- **Turn** it by dragging, the arrows or **Left**, **Right**, **Up** and **Down**; **zoom** with the wheel, `+` and `−`, or **Nearer** and **Farther**. **From in front**, or `0`, puts it back.
- **Colours** chooses *Grey*, *Hot* or *Cool to warm* for a volume of one value a voxel. A colour volume keeps its own.
- **Clear up to** and **Dense from** set what is see-through and what is solid.
- **The box:** move each side in, from 0 to 100 % along its axis, to cut the volume.
- **Shown:** *Slices* shows three slices, across z, x and y, crossing at one point. Click a slice to move the other two there, or move **Across x**, **Across y** and **Across z**.

Without WebGL2 in the browser, the page says so and shows the slices alone.

## A depth map as a surface

**In 3D** beside a depth map opens it as a surface, with the map as a picture below it.

- **Turn** and **zoom** it as a volume; **From above**, or `0`, puts it back.
- **Heights exaggerated** stretches the heights, from × 1 to × 100. **Colours** colours it by height.
- **Its profile:** drag across the map below for the heights along a line; the arrows move the line. Its chart is distance against height, its gaps unjoined, and it says the rise from end to end. Move the pointer over the chart, or use the arrows, to read one sample. Its samples are in a table under it.

Without WebGL2, the page says so and shows the map and its profile alone.

## What it says

| It says | What it means |
|---|---|
| *None of this project's datasets match.* | The search hides them all. Clear it. |
| *This dataset can't be opened: …* | It was deleted, or the server refused; it says why. |
| *The dataset has no frame ….* or *The dataset has no such picture.* | The address names a frame or picture it hasn't. |
| *Couldn't be imported* | The server refused the file, such as *not a PNG, a TIFF or a JPEG*. |
| *The export failed: …* | The export's job failed; it says why. |
| *Not saved: …* | The server didn't keep a shape. It is tried again after your next change, or once the server is back. |
| *It couldn't be shown: …* or *It couldn't be drawn: …* | The picture or the volume couldn't be read. |

See also: [Workspace](workspace.md) · [Scan](scan.md) · [The keys](keys.md#the-gallery) · [The guide](README.md) · [ADR-0042](../adr/0042-the-viewers.md) · [ADR-0043](../adr/0043-uploads-and-import.md) · [Checkpoint F](../m4/manual-tests.md#checkpoint-f-the-gallery-from-capture-to-deletion)
