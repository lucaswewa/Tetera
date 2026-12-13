# ADR-0042: The viewers

- Status: Accepted
- Date: 2026-12-12
- Phase: P4.08b

## Context

- **The Gallery opens any dataset** (plan §9, P4.08): a capture of one frame, a burst or a scan of thousands, a stack, a result, and what an extension made of them. A frame is 20 megapixels, raw: no browser draws it, and no page should fetch it whole to show a corner of it.
- **Deep zoom serves pyramids** (ADR-0032), and only the workflow `zoom.pyramid` and the mosaics make one. A frame isn't one.
- **A raw frame is developed by a recipe,** with its dataset's calibration (P3.02b). A batch refuses a frame whose calibration has no dark for its settings, as a result must be what its recipe says. Most captures are taken before anything is calibrated.
- **The nuclei's labels** are an image artifact of whole numbers, one for each nucleus or cell: as a picture, near black, and averaged into other labels' numbers as it is made smaller.
- **The GPU's memory is shared out** (ADR-0020): the camera, the previews, and the jobs each under a budget.

## Decision

1. **A frame has deep zoom's routes** (Q88): `/api/v1/datasets/{id}/frames/{n}/image.dzi` and its tiles, as a pyramid has at `/api/v1/zoom/{artifact}/`, with the same look, the same tiles kept and the same `Server-Timing`.
2. **It is developed when it is first asked for,** not as it is saved: a scan's thousands are never all looked at.
   - A raw frame goes through `raw-to-colour` with its dataset's own calibration.
   - **What the calibration lacks is left out:** no dark for its settings, no flat of its size, no colours, or no set of that version here. To look at a frame is to see it as well as it can be shown; a result still refuses.
   - Its white is the most its bits hold.
   - A frame that isn't raw is as it is, and the look shows 16 bits in 8.
3. **On the CPU.** It takes none of the GPU's memory from a scan or a batch, needs no budget, and can't fail for want of one.
4. **Kept on the scratch disk with its levels,** in a file of planes, 2 GiB of them by default, some 25 frames of 20 megapixels, the least lately used dropped first. The folder is emptied when the server starts, as the tiles' is.
5. **One at a time, and not for one who has gone.** A browser asks for a dozen tiles at once: the first develops the frame, and the others wait for it. A viewer that slides through a stack gives up the frames it has passed, and a request given up while it waits is never developed.
6. **An image artifact is served by the pyramids' route,** as a pyramid of one level: deep zoom makes the levels it lacks already.
7. **Its labels have a description and tiles of their own,** `labels.dzi` and `labels_files/{level}/{col}_{row}.png`: each label a colour of its own, the hues of labels near one another far apart, and nothing where there is none, to lie over the frame. They are halved by taking a pixel of each four, never averaged. Any image of whole numbers, one to a pixel, has them: whoever looks says which it is.

## Consequences

- Any frame of any dataset is looked at, at any zoom, without a job, a result or a file beside the dataset.
- A frame's first look waits for it to be developed; the next are read from the disk.
- What the viewer shows may be less than a result would be, without the dark a batch would have refused to go without. The notes say so, and the details say which calibration a dataset has.
- The image artifacts may be exported as Deep Zoom's files too, as pyramids are.

## Alternatives considered

- **A pyramid made with every dataset,** or a job to make one: a scan of 1,000 frames would take 80 GB more, for frames nobody opens; and a job to wait for before each look.
- **The GPU:** some tenths of a second saved at the first look, against memory taken while a scan may need it, or a budget and a fallback.
- **The browser developing the raw:** 40 MB for each frame, and a second pipeline to keep the same.
- **Labels in JPEG, over the frame by a blend:** no transparency, and colours that bleed at each cell's edge. Labels sent as numbers, coloured by the page, would need the page to decode 16-bit PNGs, which a canvas doesn't give.

## References

- ADR-0020, ADR-0032; plan §9; Q88.
- OScope's ADR-0050 (`docs/adr/0050-the-tile-viewer.md`), read under ADR-0002: a tile with nothing in it is transparent.
- Golden-angle hues: the golden ratio's multiples modulo 1 are the sequence that keeps furthest from its earlier terms: V. Sós, *On the distribution mod 1 of the sequence nα*, 1958.
