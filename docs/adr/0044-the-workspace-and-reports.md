# ADR-0044: The workspace and reports

- Status: Accepted
- Date: 2026-12-13
- Phase: P4.10a; amended in P4.10d (2026-12-14): a report's page, decisions 8 to 12; in P4.10d′ (2026-12-14): its figures, 13 to 17; in P4.10d″ (2026-12-14): templates and the job, 18 to 22; in P4.10d‴ (2026-12-14): templates edited, 23 to 27; in P4.10d⁗ (2026-12-14): reports made, seen and printed, 28 to 31

## Context

- **The plan asks for measurements** (Q39): distance, area, intensity and counts. Annotations are to be kept on the server, in a `workspace` Thing, as artifacts (Q91).
- **An `annotations` artifact exists already** (P2.07a, ADR-0030): shapes in a frame's pixels, a point, a line, a polygon or a box, each with a label and properties, checked against the frame's size. Extensions make them, and a maker names who did.
- **Artifacts are written once.** The store has no way to change one; it can remove one, which it keeps to itself.
- **What the viewer shows is a developed frame** (P4.08b, ADR-0042): a raw mosaic made colour through the stock recipe and the dataset's calibration, as deep zoom develops it. The user draws on that, and expects to measure what they see.
- **A dataset knows its pixel's size** in µm. An imported one may only say 1 µm, not known (ADR-0043).
- **The nuclei's table gives each nucleus's centre** in pixels, as columns `x` and `y` (P3.08, `ext-py-nuclei`). A table is written as CSV; nothing read one back.
- **The tools measure as a shape is drawn.** A round trip at every move of the pointer is too slow for that, and too many.
- **Reports** (Q40, P4.10d): an extension writes a `report` artifact's `report.md` (P2.07a), up to 1 MiB, naming the artifacts it shows. Until P4.10d the viewer showed it as raw text (P4.10b′). The plan asks for reports a user makes from a dataset's results, to print and to keep.
- **A report's text is the data's,** an extension's or a user's: whatever it holds must not run in the app's page, nor fetch anything, nor tell anyone that it was read.
- **OScope's ADR-0030** (read for its ideas, ADR-0002): a report as one HTML file that holds everything, served as `text/html` under `Content-Security-Policy: sandbox`.

## Decision

1. **A `workspace` Thing** holds what the user makes of a dataset's frames:
   - `annotations(dataset)`: the user's shapes, frame by frame;
   - `save_annotations(dataset, frame, shapes)`: the frame's shapes, replaced as one; none deletes them;
   - `delete_annotations(dataset, frame)`;
   - `measure(dataset, frame, shapes, table?)`;
   - a `changed` event of the dataset and frame, on each save and on each deletion of something.
2. **The user's annotations are an `annotations` artifact of the frame,** whose maker has no extension, the id `user`, and Tetera's version. Other annotations, an extension's even if it names itself `user`, are left alone.
3. **A save writes the new artifact, then removes the frame's old one,** one save at a time in a store. A frame has one, or none, never two; a reader never finds none while it is saved. Each save and each deletion tells of the dataset's files changing, as an export does.
4. **The measures,** in the frame's pixels from its top left corner, a pixel `[i, i + 1) × [j, j + 1)`:
   - **length:** a line's, or a polygon's or a box's perimeter, closed; none for a point;
   - **area:** a polygon's or a box's, by the shoelace formula, its absolute value, whichever way round the points go; none for a point or a line;
   - **each in µm** from the dataset's pixel, as it says it;
   - **intensity:** each channel's mean, standard deviation of the pixels, least and most, over the pixels the shape covers: a point's own pixel; each pixel a line passes through, sampled a pixel apart along it; each pixel whose centre is within a polygon or a box. Pixels beyond the frame are left out; a shape with none has no intensity;
   - **count:** given a table with `x` and `y` columns in pixels, how many of its rows lie within a polygon or a box, by a ray's crossings. Rows without both are left out.

   They are `tetera-store`'s (`annotations::measure`), beside the shapes they measure and the region they read; the Thing develops the frame and wires them. A closed shape's pixels are found row by row, as runs between its edges' crossings, so that a shape as large as the frame needs no more memory than its rows.
5. **Intensity is of the frame as the viewer shows it,** developed as deep zoom develops it, with the same calibration, registry and compute, now a service the two share. The frame last developed is kept, one for the server, because a frame's shapes are measured again and again as they change.
6. **A shape is checked before it is measured** as a save checks it: within the frame, a polygon of at least three points, at most as many shapes and points as an artifact may hold. A frame the dataset hasn't is not found, for both.
7. **The browser has the same geometry** (`features/annotations/`): length, area, µm and whether a point is in a shape, for the tools to show while a shape is drawn. The server's figures are the ones kept and exported.

### Reports (P4.10d)

8. **A report is a list of blocks made into one HTML page** by the server: a heading, of level 2 to 6 under the report's title; text, in Markdown's subset; a table artifact of the dataset's, its first 1,000 rows, its caption saying how many it has. The page holds its styles, light, for paper; a print stylesheet (A4, 18 mm by 16 mm margins, no figure, picture or table row broken across pages, a table's head on each page); and no script, nor any address outside itself, which a check of every tag (`page::outside`) finds in the tests.
9. **Markdown's subset is the server's own,** one renderer for both kinds of report: headings `#` to `######`; paragraphs, their lines joined; `*` and `_` emphasis, `**` and `__` strong, `_` only at a word's edges; lists `-`, `*`, `+` or numbered, one level, a number's start kept; tables, a header row, its dashes (their colons aligning a column) and its rows. Everything is escaped first, and anything else stays text: a link is its text and its address, as text. It is a crate of its own, `tetera-report` (layer 1), with no dependencies, so that its mutants build in seconds.
10. **A report's page is kept** as a `report` artifact holding `report.html`, up to 64 MiB, as P4.10d′'s pictures need; the artifacts it shows checked as a Markdown report's are, each once and its dataset's.
11. **The route `/api/v1/reports/{id}`** serves a report artifact's page: its `report.html` as it was kept, or its `report.md` made into a page titled by the artifact's name. It is `text/html; charset=utf-8`, `nosniff`, shown and not downloaded, under `Content-Security-Policy: sandbox allow-same-origin allow-modals; default-src 'none'; img-src data:; style-src 'unsafe-inline'`: it runs no script, fetches nothing, and its pictures are its own. `allow-same-origin` and `allow-modals` are there for P4.10d‴'s page to print it; without scripts they give it nothing more. What isn't a report, or isn't there, is not found. Downloaded from the dataset's files, `report.html` is an attachment, as every file is.
12. **The browser shows a report's page in a frame,** `<iframe sandbox="">`, titled by its name, never in the app's own document: recognition's summary is the first.

### A report's figures (P4.10d′)

13. **Its figures are blocks too,** each with its caption, given or made from what it shows:
    - a frame of the dataset, developed as the viewer shows it (P4.08b's `develop`), a region of it if given, through a look whose black, white and γ default as deep zoom's do: 0 to the most of its samples' type, so a 12-bit frame kept in 16 bits is given its white, as in the viewer;
    - an image or pyramid artifact, at its largest level within the page's 1,600 pixels, or its smallest;
    - annotations, drawn over the frame they are of; annotations of no frame are refused;
    - the user's shapes on a frame, measured by the workspace's own `measure` (decision 4) on the frame developed, as a table: each shape's label, kind, length and area in µm, its pixels and each channel's mean; a frame with none says so;
    - a chart of a table artifact's column.

    The frame last developed is kept while a report is made, as its picture, its shapes and its measurements each need it.
14. **A picture is at most 1,600 pixels either way,** enough for a page printed at 300 dots an inch, 13.5 cm across: each pixel the mean of a square `k` pixels a side, `k` the least whole number that fits, and JPEG at deep zoom's quality, 85, held in the page as a `data:` address in base64 (RFC 4648), written here.
15. **Shapes are SVG laid over their picture,** in their frame's pixels, its viewBox stretched with the picture, so a picture fitted needs nothing more of them. Their lines keep their width at any size; each is drawn over a dark halo, to be seen on any stain; labels are drawn for 100 shapes at most.
16. **Charts are SVG, drawn by the server** (`tetera-report`'s `chart`): one measure on one axis, round numbers of 1, 2 or 5 of a power of ten along both, as the app's own charts have them; the column's unit from the table's columns:
    - a histogram, its bins by Sturges' rule or given, 1 to 100, from the least value to the most, its counts in whole numbers;
    - a series, the values in their rows' order, a line through each run, a dot for a value alone, a gap where a row has none.

    Their colours are the page's, by class: one blue for marks, greys for axes and the grid.
17. **What a figure can't show is refused,** and the report with it: a region not within its frame, a frame the dataset hasn't, an artifact not the dataset's or not of the block's kind, a column the table hasn't, bins outside 1 to 100.

### Templates, and the job (P4.10d″)

18. **A template is a report's blocks, kept to be made of any dataset:** a name, a summary, a title, and the blocks, as JSON. Its text, its title, headings, text and captions, is filled from the dataset: `{name}`, `{project}`, `{frames}` and `{date}`, the day it was made (UTC); `{{` and `}}` are braces. Its blocks name their artifacts, not their ids: each is the dataset's newest of that name, and one the dataset hasn't is a line saying so, so that a template is made of any dataset.
19. **Two are Tetera's own, read only:** *A dataset's summary*, its frame and the user's shapes measured on it; and *Recognition's summary*, the extension's own summary, its outlines over the frame, a histogram of *nuclei*'s areas and its table. The user's are kept by name in `tetera.db`'s `report_templates`, beside the recipes, by one store of named JSON for both. A template is checked when it is saved, each block alone, for what no dataset could show: a heading's level, a region of no pixels, bins, text that isn't filled, a block that names no artifact.
20. **A block shows an extension's Markdown report,** its headings under the report's title. A report made whole, a page of its own, isn't shown in another.
21. **The `reports` Thing** lists the templates, Tetera's first; reads, saves and deletes them, refusing Tetera's own names; and makes a report of a dataset from one, `make`, as a compute job that the `jobs` Thing follows and cancels. Its result is the report, a `report` artifact holding `report.html`, named by the template's title, its maker `reports.make` and the template's name.
22. **A report is made a block at a time** and kept once it is whole: the job is told before each block and can be stopped there, and nothing is written until the last is made. A report cancelled, or one whose block fails, keeps nothing.

### Templates edited (P4.10d‴)

23. **The reports page is the Workspace's,** at `#/reports/<template>`, reached from its recipes, the rail marking the Workspace: a library of the templates, Tetera's own and then the user's, with when each changed, read every 5 s; and an editor of the one open. Tetera's own open as the user's do, to be saved as another; they can't be saved under their name, or deleted.
24. **A block's form is drawn from the server's schema,** the `reports` Thing's `save_template` input, by the forms the recipes' parameters have (P4.07c): its fields, their hints and what may be left out. A limit is said in its field's hint and checked by the server when the template is saved, not put in the schema: teta-wot would refuse what breaks it before the Thing could say why. A text's Markdown is `contentMediaType: text/markdown`, which the form gives lines (`ui/TextArea`). An `Option` is `oneOf` it and null in a Thing's description, as `anyOf` is in a node's: both may be left unset.
25. **A block is added of a kind, at the end, and moved by its buttons or by Alt and an arrow,** the focus going with it, on the same button while it can, else the block's first field; removed, the focus goes to the block that takes its place, or to *Add a block*. A kind's block begins with what it needs left empty, and the form says what it lacks; a block that lacks anything is not an edit.
26. **Every change is one step to undo,** as the recipes' are (P4.09a), and one history serves both, moved to `ui/history.ts`. A line of text is one change as it is left, or as its block is moved or removed, not a change a letter; what is chosen, switched or committed is one at once. Ctrl+Z undoes, and Ctrl+Shift+Z or Ctrl+Y redo, except in a text field, whose own they are.
27. **What isn't saved isn't lost without asking:** opening another template, beginning one, or leaving the page asks first, the browser asking too before a reload or a close. Saving says why it can't (a name that is empty, malformed, taken or Tetera's own, or nothing changed); what the server refuses is shown in its words.
28. **A report is made from the reports page,** by *Make on…* from a template's row or its editor, of the template as saved: a dialog of the datasets, by project, each capture followed by its results, a report each of those chosen. One refused stays chosen, saying why. Each is a job (decision 22), followed in the page's pane, *Reports made*, as the recipes' runs are (P4.07b): waiting, running, cancelled there, failed with why, or made, with a link to it. The list is the page's while the app is open; the reports are the dataset's artifacts, and the Gallery lists them.
29. **A report made is seen at its own address,** `#/report/<dataset>/<report>`, the Workspace's: its name, read from the dataset's artifacts, over the report's page in a frame, sandboxed as decision 12's is, with `allow-same-origin allow-modals` as the route's policy has, so that the app may print it. A report that isn't the dataset's, or isn't there, is said to be so. The Gallery's details link each report kept as a page to it.
30. **A report's PDF is the browser's,** printed from its page (Q38, Q92): *Print* calls the frame's own window's, so that what prints is the report's page, not the app's, by its print stylesheet (decision 8): A4, each figure and table row kept on one page, a heading with what follows it. Its HTML is downloaded as the dataset keeps it, the one file that holds everything.
31. **That a figure is kept whole is checked in a PDF,** read by the specs (`e2e/pdf.ts`): its pages, the pictures each draws, and its text, through each font's ToUnicode map. A figure made to end at a page's foot, measured as printed, is moved on with its caption, not parted from it. Chromium never parts a picture itself: a picture is one box, which it moves on whole.

## Consequences

- **Gains:**
  - Annotations kept with the data, read by every page and by extensions as any artifact is.
  - Measurements of what the user sees, made where the pixels are.
  - No new dependency.
  - A report is one file, to print, keep and send, and the same page wherever it is opened.
  - Nothing a report says can run, in its frame or out of it: its text is escaped as it is made, and its frame and its policy run nothing even if it weren't.
  - A report's figures are what the viewer and the workspace showed: the same development, looks and measures.
  - A template is made of any dataset, the blocks it can't show said, not refused.
  - A block's form is the server's schema: a field the server adds, or a hint it changes, reaches the page with no change to it.
- **Costs:**
  - A save writes a whole artifact, however small the change: the tools save when a shape is let go, not as it moves.
  - Two copies of the geometry, in Rust and TypeScript, held together by tests of the same shapes.
  - A deleted artifact's id isn't reused, so a frame's annotations change id at each save.
  - The kept frame holds a developed frame's memory, as deep zoom does while it develops one: up to 120 MB for a full MIChrome 20 frame, three channels of 16 bits.
  - A Markdown of Tetera's own, smaller than CommonMark: an extension's links, code and quotes are shown as their text.
  - A report's page is light in the app's dark theme too: it is paper.
  - Looking into a sandboxed frame, Playwright's own scripts are blocked, and the browser writes an error each time: the specs' fixture lets that line pass, for a report's page only.
  - Pictures make a page large: a camera's frame twice, its 2,000 outlines over it and two charts came to 1.7 MB.
  - Labels are left out over more than 100 shapes, where they would hide the picture.
  - A template names its artifacts as an extension names them: an extension that names its table otherwise isn't shown by *Recognition's summary*.
  - A brace in a template's text is written twice.
  - Two editors of the same shape, the recipes' and the templates': their stores are copies, but for what each saves.
  - What a block lacks is said, but not refused by the form: a template is checked whole when it is saved. A limit, as a chart's bins, is refused then, not at its field.
- **To watch:**
  - A frame's intensity in its developed units, not the camera's: the raw values aren't offered.
  - A table whose points aren't the frame's: a count is only as good as the table's frame.
  - Shapes saved by two pages at once: the last save wins, and the `changed` event tells the other.
  - A report's page near 64 MiB, its pictures in it: how a browser's frame and its print take one.
  - A series of a column whose rows aren't in an order that means anything draws a band, not a line: the chart shows what it is given.
  - A dataset's name with Markdown's marks in it, filled into a template's text, is read as Markdown.
  - A template edited in two pages at once: the last save wins; the library shows when it changed.
  - A figure taller than a page: it can't be kept whole, and is printed as the browser parts it.
  - The reports made are the page's until the app is closed: one made before is found in the Gallery.

## Alternatives considered

- **Annotations in their own table in the index:** a second way to keep shapes, apart from the artifacts extensions make, exports and the Gallery read.
- **Changing an artifact in place:** artifacts are written once (ADR-0030), and a reader could find one half written.
- **Measuring in the browser alone:** the browser has the tiles, not the frame's pixels at full resolution, and a count needs the table, which it would have to read whole.
- **Measuring the raw frame:** a Bayer mosaic has one channel a site; what the user sees and draws on is the developed frame.
- **Pixels covered by area, partly:** fractions of pixels at the edges give an intensity no one can check by eye. A pixel's centre decides it, as most tools do.
- **A Markdown crate** (pulldown-cmark, MIT): a new dependency, and CommonMark passes raw HTML through unless told not to; links and images would have to be taken out after. The subset a report needs is a few hundred lines.
- **Markdown rendered in the browser:** a library in the app, HTML made in the app's own document, and a sanitiser to trust; a report printed or sent would not be the one shown.
- **A PDF made by the server:** a PDF library or a headless browser on the server, for what a browser prints from HTML already.
- **A report's page in the app's document** (`v-html`): one mistake in the escaping runs in the app's origin, with its API.
- **`<iframe srcdoc>` with the page fetched by the app:** the app would read and hold the page, and the policy would be the app's, not the page's own.
- **Pictures as PNG:** exact, but a camera's frame fitted is several times a JPEG's size, and the store's PNG is uncompressed.
- **Pictures fitted by halving,** as a pyramid's levels are: a frame 4,000 wide would be shown at 1,000, not 1,334.
- **Charts drawn in the browser by a library:** a report's page runs no script, and its print must look as it does on the screen.
- **A labelled picture for each shape:** thousands of outlines would be thousands of figures.
- **A template language,** with conditions and loops (minijinja, as OScope's): a new dependency, and a template that is code; a list of blocks is what the reports page edits (P4.10d‴).
- **A template refused for a dataset without its artifacts:** *Recognition's summary* couldn't be made of a capture, and the user would learn why only by its failing.
- **A report written as it is made,** each block to the file: a cancel would have to remove what was written, and a reader could find it half made.
- **Forms for each kind of block written by hand:** a second copy of what the server says of a block, its limits and hints, to keep in step with it.
- **Limits in the schema** (`minimum`, `maximum`): the form would refuse them at the field, but teta-wot checks an action's input against its schema first, and a block, one of nine, breaking one is refused with a line for each kind, not the Thing's one sentence.
- **A template edited as JSON:** what the recipes' page shows beside its editor, but not a way to make one.
- **Blocks dragged to move them:** a pointer only; buttons and keys do it for everyone, as the recipes' steps are moved.
- **A letter typed one step to undo:** undo would go back a letter at a time.
- **A PDF made on the server by Typst,** in process, as Q38 thought: a new class of dependency, the owner's to raise; the browser prints the same page now, and the report's model wouldn't change if it came.
- **The report's page opened in a tab of its own to print:** the app's page keeps the user where they were, and its *Print* is one click.
- **A PDF library in the specs** (pdf.js): a new dependency to read pages, pictures and text, which a reader of two hundred lines does for Chromium's PDFs.
- **The reports made read back from the server's jobs:** a job ends with its result; the dataset's artifacts are where a report stays.

## References

- OScope's ADR-0030 (`docs/adr/0030-*`), read under ADR-0002: a report as one HTML file that holds everything, served sandboxed; a stock template that can't be replaced or removed; a template checked when it is saved, not when a report is due; a cancel keeping nothing.
- CommonMark 0.31.2, [spec.commonmark.org](https://spec.commonmark.org/0.31.2/): ATX headings, emphasis's flanking rules (of which the subset keeps `_`'s word edges), and ordered lists' start; GitHub Flavored Markdown's tables, [github.github.com/gfm](https://github.github.com/gfm/#tables-extension-), their delimiter row and alignment.
- W3C, *Content Security Policy Level 3*, its `sandbox` and fetch directives; WHATWG HTML, the `iframe` element's `sandbox` attribute and its flags.
- ISO 32000-1:2008, *Document management — Portable document format — Part 1: PDF 1.7*: its objects and streams (§7.3), the page tree (§7.7.3), XObjects (§8.8, §8.10), text (§9.4) and the ToUnicode CMap (§9.10.3), as `e2e/pdf.ts` reads them.
- CSS Paged Media Module Level 3 (`@page`, `size`) and CSS Fragmentation Module Level 3 (`break-inside`, `break-after`).
- S. Josefsson, *The Base16, Base32, and Base64 Data Encodings*, RFC 4648, 2006: its section 4, and its section 10's test vectors.
- H. A. Sturges, *The choice of a class interval*, Journal of the American Statistical Association 21 (153), 65–66, 1926: ⌈log₂ n⌉ + 1 bins.
- W3C, *Scalable Vector Graphics (SVG) 2*: `viewBox`, `preserveAspectRatio="none"`, and `vector-effect: non-scaling-stroke`.
