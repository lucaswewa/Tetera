# ADR-0044: The workspace and reports

- Status: Accepted
- Date: 2026-12-13
- Phase: P4.10a

## Context

- **The plan asks for measurements** (Q39): distance, area, intensity and counts. Annotations are to be kept on the server, in a `workspace` Thing, as artifacts (Q91).
- **An `annotations` artifact exists already** (P2.07a, ADR-0030): shapes in a frame's pixels, a point, a line, a polygon or a box, each with a label and properties, checked against the frame's size. Extensions make them, and a maker names who did.
- **Artifacts are written once.** The store has no way to change one; it can remove one, which it keeps to itself.
- **What the viewer shows is a developed frame** (P4.08b, ADR-0042): a raw mosaic made colour through the stock recipe and the dataset's calibration, as deep zoom develops it. The user draws on that, and expects to measure what they see.
- **A dataset knows its pixel's size** in µm. An imported one may only say 1 µm, not known (ADR-0043).
- **The nuclei's table gives each nucleus's centre** in pixels, as columns `x` and `y` (P3.08, `ext-py-nuclei`). A table is written as CSV; nothing read one back.
- **The tools measure as a shape is drawn.** A round trip at every move of the pointer is too slow for that, and too many.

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

## Consequences

- **Gains:**
  - Annotations kept with the data, read by every page and by extensions as any artifact is.
  - Measurements of what the user sees, made where the pixels are.
  - No new dependency.
- **Costs:**
  - A save writes a whole artifact, however small the change: the tools save when a shape is let go, not as it moves.
  - Two copies of the geometry, in Rust and TypeScript, held together by tests of the same shapes.
  - A deleted artifact's id isn't reused, so a frame's annotations change id at each save.
  - The kept frame holds a developed frame's memory, as deep zoom does while it develops one: up to 120 MB for a full MIChrome 20 frame, three channels of 16 bits.
- **To watch:**
  - A frame's intensity in its developed units, not the camera's: the raw values aren't offered.
  - A table whose points aren't the frame's: a count is only as good as the table's frame.
  - Shapes saved by two pages at once: the last save wins, and the `changed` event tells the other.

## Alternatives considered

- **Annotations in their own table in the index:** a second way to keep shapes, apart from the artifacts extensions make, exports and the Gallery read.
- **Changing an artifact in place:** artifacts are written once (ADR-0030), and a reader could find one half written.
- **Measuring in the browser alone:** the browser has the tiles, not the frame's pixels at full resolution, and a count needs the table, which it would have to read whole.
- **Measuring the raw frame:** a Bayer mosaic has one channel a site; what the user sees and draws on is the developed frame.
- **Pixels covered by area, partly:** fractions of pixels at the edges give an intensity no one can check by eye. A pixel's centre decides it, as most tools do.
