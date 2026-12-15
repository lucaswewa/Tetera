# Workspace

The Workspace is where you process what the instrument made. A **recipe** is a list of steps that a dataset's frames go through, such as demosaicking, denoising or measuring. Here you edit recipes, run them on datasets, and see their results and where each came from. A **report** is a page made of a dataset by a **template**; the Workspace's reports page edits templates, makes reports, and shows and prints them.

## Its parts

- **The pane:** *Recipes*, the library, with **New recipe**; *Runs*, those run while the app is open; and a link to the reports page.
- **The editor,** beside it: the recipe open, at its own address, `#/workspace/<name>`.
- **A dataset's results,** at `#/results/<id>`.
- **The reports page,** at `#/reports`, and each report made, at `#/report/<dataset>/<report>`.

## Open or begin a recipe

The library lists *Tetera's own* recipes, each *Read only*, then *Yours*, each with when it changed. It is read again every five seconds, so a recipe saved elsewhere shows without a reload.

- **Open** a recipe by its name. It stays open as you leave the tab and come back.
- **New recipe** begins one from nothing.
- One of Tetera's own says *Tetera's own, read only: what you change here is a copy.* Save your changes under another name with **Save as…**.

## Edit a recipe

1. Give it a **Name** and say **What it does**.
2. **Inputs:** **Add an input**, name it, and choose its **Type**: *Raw frame*, *Image*, *Encoded*, *Number* or *Table*, with its channels and samples where it has them.
3. **Steps:** press **Add a step**, search the nodes, and choose one. It is added at the end. For each step:
   - its **Id**, the name others feed from;
   - what feeds each of its inputs, chosen from the recipe's inputs and the outputs of the steps above it, or *Nothing*;
   - its **Version**: *The latest*, or one the catalogue has;
   - its **Parameters**, a form from its node. The form's summary shows them as JSON. Until it lacks nothing it says *Not yet an edit: it lacks …*.
   - its buttons to move it up or down, and to remove it.
4. **Outputs:** **Add an output**, and choose what feeds it.

*The recipe as JSON* shows the whole recipe. **Undo** and **Redo** take back each change, or press Ctrl+Z, and Ctrl+Shift+Z or Ctrl+Y, outside a text field.

What an edit leaves unfed is marked where it is: *Nothing feeds it*, *… isn't there*, or *… comes after it*.

## Check and save

The server checks the recipe a moment after each change. Each problem is shown where it is: at the recipe, an input, a step, a port, an output, or a parameter's field. *It has 2 problems, each shown where it is.* counts them.

- **Save** saves it under its name. While it can't, it says why, such as *Give it a name first.*, *Another recipe has this name.* or *Nothing to save: it is as it was saved.*
- **Save as…** saves a copy under another name, which then opens.
- **Delete** deletes one of yours, after asking. It can't be brought back.

Opening another recipe, or **New recipe**, with changes unsaved asks *Drop the changes to …?* first. A reload or closing the page has the browser ask.

## Run a recipe on datasets

A run runs the recipe as saved, so save your changes first.

1. Press **Run on…** in the editor, or ▷ beside a recipe in the library.
2. Choose the datasets, by project. Results, and datasets still being written, aren't offered.
3. Choose **Frames**: *In tiles* or *Whole*; and **Colour**: *From each dataset's calibration* or *As the recipe has it*.
4. Press **Run on one**, or **Run on** with how many. Each dataset is a job of its own.

A dataset the server refuses stays chosen, saying why at its name. Under *Runs* in the pane, each run is followed to its end: *Waiting to run*, *Running*, then *Done in … s* with how many results, *Failed* or *Cancelled*. *Reused* means the same recipe had already run on the same inputs, so its results are used again. **Results of …** opens them.

## A dataset's results

At `#/results/<id>`, from a run, or from **Its results in the Workspace** on a dataset's page in the [Gallery](gallery.md#a-datasets-page). The runs are listed newest first.

- **View “…”** opens an output in the viewer.
- **Where it came from:** the recipe, the frames, what each input was given, the calibration, Tetera's version, the backend, the key it is known by, and each step with its version and parameters.
- **Its values:** a row a frame, a column for each number and table column it gave. Press a heading to sort; **Show … more** shows more rows.
- **Run again** runs the recipe as saved now, on the same dataset in the same tiles or whole frames. If the recipe changed since, it says what changed, *… then, … now*.
- **Two runs compared,** for a dataset with two or more: the newest and the one before it at first; choose others under **First** and **Second**. It lists each thing that differs, and their values side by side at a frame you choose, each that differs marked *differs*.

## Reports

**Reports: templates, made of a dataset →** at the foot of the pane opens the reports page. **← The recipes** comes back.

The library lists *Tetera's own* templates, *A dataset's summary* and *Recognition's summary*, then *Yours*.

### Edit a template

A template is edited as a recipe is, with **Undo**, **Redo**, **Save**, **Save as…** and **Delete**.

1. Give it a **Name**, say **What it makes**, and write **The report's title**. `{name}`, `{project}`, `{frames}` and `{date}` are filled from the dataset; write a brace twice for one.
2. **Add a block**, of a **Kind**: *Heading*, *Text* in Markdown, *Frame*, *Image*, *Outlines over their frame*, *Shapes measured*, *Chart*, *Table*, or *An extension's report*. Each is set by its own form, and says what it lacks.
3. Move a block with its buttons, or Alt and an arrow; remove it with **Remove block …**.

A block that shows an artifact names it as the dataset does: the newest of that name is shown, and a report says when the dataset has none.

### Make a report

1. Press **Make on…** in the editor, or ▷ beside a template. A template is made as saved.
2. Choose the datasets, each capture followed by its results, and press **Make one**, or **Make** with how many.
3. Under *Reports made*, each is followed: *Waiting to be made*, *Being made*, then *Made*, *Failed* or *Cancelled: nothing was kept*. The button beside one, **Cancel … of …**, cancels it.
4. Press **See the report**.

### See and print a report

A report has its own address, `#/report/<dataset>/<report>`. It is one page, light as paper in either theme, shown in a frame that runs nothing.

- **Print** prints it from the browser, on A4, or saves it as a PDF. A picture and its caption are kept together on one page.
- **Download its HTML** downloads `report.html`, the one file the dataset keeps. It holds everything it shows.

**See the report** beside a report among a dataset's artifacts in the Gallery opens the same page.

## What it says

| It says | What it means |
|---|---|
| *Being checked…* | The server is checking the recipe; **Save** waits. |
| *It couldn't be checked: …* | The check failed; it says why. |
| *One of Tetera's own has this name: save it as another.* | Use **Save as…**. |
| *Save it to run it.* or *Save it to make a report of it.* | Run and make take what is saved. |
| *No datasets to run it on: capture or import one first.* | No dataset can be offered. |
| *One couldn't be run: it says why.* | The server refused a dataset; the reason is at its name. |
| *… is no longer saved, so it can't be run again.* | The recipe was deleted. |
| *It is a result: a recipe runs on its source, whose results these aren't.* | Open the source's results instead. |
| *The report couldn't be read: …* | The report was deleted, or the address is wrong. |

See also: [Gallery](gallery.md) · [The keys](keys.md#the-workspace) · [The guide](README.md) · [ADR-0044](../adr/0044-the-workspace-and-reports.md) · [Write an extension](../extensions/guide.md)
