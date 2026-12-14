# ADR-0044: The workspace and reports

- Status: Accepted
- Date: 2026-12-13
- Phase: P4.10a; amended in P4.10d (2026-12-14): a report's page, decisions 8 to 12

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

## Consequences

- **Gains:**
  - Annotations kept with the data, read by every page and by extensions as any artifact is.
  - Measurements of what the user sees, made where the pixels are.
  - No new dependency.
  - A report is one file, to print, keep and send, and the same page wherever it is opened.
  - Nothing a report says can run, in its frame or out of it: its text is escaped as it is made, and its frame and its policy run nothing even if it weren't.
- **Costs:**
  - A save writes a whole artifact, however small the change: the tools save when a shape is let go, not as it moves.
  - Two copies of the geometry, in Rust and TypeScript, held together by tests of the same shapes.
  - A deleted artifact's id isn't reused, so a frame's annotations change id at each save.
  - The kept frame holds a developed frame's memory, as deep zoom does while it develops one: up to 120 MB for a full MIChrome 20 frame, three channels of 16 bits.
  - A Markdown of Tetera's own, smaller than CommonMark: an extension's links, code and quotes are shown as their text.
  - A report's page is light in the app's dark theme too: it is paper.
  - Looking into a sandboxed frame, Playwright's own scripts are blocked, and the browser writes an error each time: the specs' fixture lets that line pass, for a report's page only.
- **To watch:**
  - A frame's intensity in its developed units, not the camera's: the raw values aren't offered.
  - A table whose points aren't the frame's: a count is only as good as the table's frame.
  - Shapes saved by two pages at once: the last save wins, and the `changed` event tells the other.
  - A report's page near 64 MiB, its pictures in it: how a browser's frame and its print take one.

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

## References

- OScope's ADR-0030 (`docs/adr/0030-*`), read under ADR-0002: a report as one HTML file that holds everything, served sandboxed.
- CommonMark 0.31.2, [spec.commonmark.org](https://spec.commonmark.org/0.31.2/): ATX headings, emphasis's flanking rules (of which the subset keeps `_`'s word edges), and ordered lists' start; GitHub Flavored Markdown's tables, [github.github.com/gfm](https://github.github.com/gfm/#tables-extension-), their delimiter row and alignment.
- W3C, *Content Security Policy Level 3*, its `sandbox` and fetch directives; WHATWG HTML, the `iframe` element's `sandbox` attribute and its flags.
- CSS Paged Media Module Level 3 (`@page`, `size`) and CSS Fragmentation Module Level 3 (`break-inside`, `break-after`).
