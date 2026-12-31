# ADR-0047: Captures straightened

- Status: Accepted
- Date: 2026-12-29
- Phase: P5.06d

## Context

- **The microscope vibrates at 50 Hz,** and the MIChrome 20's rolling shutter turns that into a ripple down each frame: about ±3.9 × 3.7 sensor pixels on 2026-12-29. P5.06c steadies the live view against it. A captured frame keeps it, and it's in the way of measuring and of stitching.
- **A correction changes the data.** Each site is interpolated from its neighbours, by a fit that can be wrong. Whoever measures on it later must be able to tell, and to go back.
- **A frame alone doesn't tell its own ripple.** What the sample looks like and how its rows moved can't be told apart in one frame. Others of the same field are needed.
- **A result can't be a source.** What a recipe makes from a dataset (P1.19a) is refused by the stitcher, the viewers' development and other recipes, so frames straightened as a result would be a dead end.

## Decision

1. **Asked for, off by default:** `straighten` on a capture, a series, a burst or a scan. The live view's steadying doesn't decide it.
2. **Two datasets are made** (the owner's answer to Q112, 2026-12-29):
   - `<name> (raw)`, the frames as the camera gave them;
   - `<name>`, the same frames straightened.

   Both are ordinary datasets, so either can be stitched, developed or exported.
3. **The straightened one names its raw,** by id, in its `metadata.json` (`raw`), and `datasets/get` says so. The raw says nothing of the other.
4. **Each of its frames says what was done,** in its metadata's `straightened`:
   - `{"rows": "moved", …}`: the vibration's frequency in Hz, the sine's and the cosine's parts along x and y at the frame's row clock, and the offset, in sensor pixels. With the frame's `line_time`, that gives how far each row was moved;
   - `{"rows": "left", "why": …}`: `small`, `blank`, `still`, `unlike`, `in_step` or `short`. Its rows are the raw's.
5. **A frame that can't be told is left, and the capture goes on:** its raw is as good as it was. The job's log and its result count both kinds. A camera that gives no row time is refused, and nothing is left.
6. **The raw mosaic is moved,** each site from its own colour's sites, so the dataset is still raw Bayer and everything after it works as before.
7. **The frames that tell it:**
   - a burst's, one another;
   - for a single frame, a series' or a scan's tile, those that follow it in the camera's stream, which aren't kept. In a scan the stage stays until then.
8. **The raw is finished first.** A crash between the two leaves the raw listed, and the straightened removed as any half-written dataset is (ADR-0021).

## Consequences

- **Gains:** a straightened capture is a dataset like any other; the raw is always there; and how each row was moved can be read, checked or undone from the metadata alone.
- **Costs:**
  - twice the disk, and twice the writing;
  - in a scan, one or two frames more a tile, 0.3 to 0.5 s in mode 0 at 16 bits, and five or more on the first tile and once a minute after it.
- **To watch:**
  - the two are tied by the id alone. Deleting the raw leaves the straightened naming a dataset that isn't there, and renaming one doesn't rename the other;
  - only the one vibration found is taken away. A second, at 29.5 Hz and a fifth the size, stays (P5.06d's notes).

## Alternatives considered

- **The straightened alone, with its fit recorded** (Q112): half the disk. But moving the rows back again would interpolate twice, so the raw couldn't be had again.
- **The raw alone, straightened when read:** no second dataset. But every reader, Tetera's and others', would have to know how, and the frames that tell a tile's ripple would have to be kept too.
- **A result of the raw's,** as a recipe makes: refused as a source, above. Letting results be sources is a larger change, and this phase doesn't need it.
- **Both in one dataset,** as two arrays or two channels: other tools would show the pair as one image.
