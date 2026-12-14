# ADR-0042: The viewers

- Status: Accepted
- Date: 2026-12-12
- Phase: P4.08b; amended in P4.08b′ (2026-12-12): the viewer in the browser, decisions 8 to 11; in P4.08b″ (2026-12-13): over a frame, 12 and 13; in P4.10c (2026-12-14): a volume in 3D, 14 to 19; in P4.10c′ (2026-12-14): its slices and its box, 20 to 24, and 18's camera put right

## Context

- **The Gallery opens any dataset** (plan §9, P4.08): a capture of one frame, a burst or a scan of thousands, a stack, a result, and what an extension made of them. A frame is 20 megapixels, raw: no browser draws it, and no page should fetch it whole to show a corner of it.
- **Deep zoom serves pyramids** (ADR-0032), and only the workflow `zoom.pyramid` and the mosaics make one. A frame isn't one.
- **A raw frame is developed by a recipe,** with its dataset's calibration (P3.02b). A batch refuses a frame whose calibration has no dark for its settings, as a result must be what its recipe says. Most captures are taken before anything is calibrated.
- **The nuclei's labels** are an image artifact of whole numbers, one for each nucleus or cell: as a picture, near black, and averaged into other labels' numbers as it is made smaller.
- **The GPU's memory is shared out** (ADR-0020): the camera, the previews, and the jobs each under a budget.
- **In the browser** (P4.08b′), a frame's tiles are fetched by whatever draws them. OpenSeadragon's own loader gives up only the tiles it hasn't yet asked for: one on its way when its frame is left is still waited for, and the server develops a frame nobody looks at. A browser makes six calls of a server at once.
- **A z-stack makes a volume** (`volume.make`, P3.07b): its planes developed to 8 bits, in colour or as absorbance, with smaller levels each made from the one before (ADR-0033). The volume routes (P3.07a′) serve a brick of it at the finest level that holds a box in a number of voxels, 256³ by default. Two bricks of 512³ in colour hold 806 MB, and the server made as many at once as were asked for.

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

8. **The page draws deep zoom with OpenSeadragon** (P4.08b′; approved by the owner, 2026-12-11). One file wraps it, `features/viewer/deepZoom.ts`, and an ESLint rule keeps its import there.
   - Its buttons and keys are off. The app's keys are +, −, 0 and the arrows; Page Up and Page Down go to the frame before and after.
   - Its navigator is on.
9. **Its tiles come through the app's client,** not OpenSeadragon's loader, each with its frame's signal: a refusal is said in the server's words, and a frame left gives up the tiles on their way too, so that decision 5 holds. Four are asked for at once, fewer than the browser's six, so that a Halt never waits behind them; and four a frame drawn, not OpenSeadragon's one, which takes a view of 37 tiles 0.8 s.
10. **A frame asked for is loaded behind the one shown,** unseen, and shown once the tiles for the view have come; the one before is then let go. One passed before that is let go at once, with its requests. One that can't be had shows nothing, never the one before it, and says why.
11. **The frames either side are read ahead,** once the frame is shown: the coarsest tile of each, so that the server has them developed. Asking for another frame gives that up.

From P4.08b″:

12. **What lies over a frame is what came of that frame:** the same frame of each of its results, then each image or pyramid made of it, by the dataset's own recipe or a result's. Each is chosen by a checkbox and shown as strongly as its slider says; a choice holds from one frame to the next. An image of one channel of whole numbers is shown as labels (decision 7), whoever made it: a mask or a label image, never grey. An image or a pyramid not of one frame, a stitched mosaic, is opened by itself, from its *View it*.
13. **Nearer than one to one, a pixel is drawn as the square it is,** not smoothed: a frame's as it was measured, and a label's edge where it falls. Farther, the tiles are drawn smoothly, as a picture made smaller should be. OpenSeadragon 6.1.1 sets the smoothing of the canvas it blends a layer less than wholly strong on only when it makes it, so the wrapper sets that canvas's too.

From P4.10c:

14. **A volume is drawn by VTK.js,** ray-cast (`@kitware/vtk.js` 38.1.0, BSD-3-Clause; approved by the owner, 2026-12-11).
    - It is in a chunk of its own, loaded when a 3D view first opens.
    - Only `features/volume/` imports it, as an ESLint rule says. One file there, `render.ts`, wraps it.
    - **Its peers aren't installed:** `web/.npmrc` sets `legacy-peer-deps`. VTK.js names `wslink` and `autoprefixer`, and the app uses neither. `autoprefixer` would bring `caniuse-lite`, under CC-BY-4.0, which the licences' list doesn't hold. Before VTK.js, no package of the lock was installed as a peer.
15. **A brick is read at the level that fits the stage.** That is the finest level whose longest side is no more than the stage's longer side in device pixels, and whose voxels are no more than 256³, the server's own default; if none fits, the coarsest. A stage that changes size reads another level only if another fits.
16. **Bricks are kept in the page,** 256 MiB of them, the one used least lately dropped first. A brick larger than that isn't kept. A volume opened again is read from what is kept.
17. **How a volume is seen:**
    - **One value a voxel:** its colour from a preset (grey, hot, or cool to warm) across its range. Its opacity is a ramp: nothing up to *Clear up to*, rising to 0.8 at *Dense from*, so what lies behind still shows. The ramp turns over if *Clear up to* is past *Dense from*.
    - **The first ramp comes from the volume's histogram:** clear up to its median, and dense from its 99th percentile. Most of a stack is glass or background, and it is left clear.
    - **A colour volume** keeps its own colours. Its opacity is the voxel's darkness, 255 less its luminance as BT.709 weighs it, so the glass's white is clear and the stain is seen. The ramp acts on that darkness.
    - **The opacity's unit distance is a tenth of the volume's thinnest side,** and its samples are half its finest voxel apart, so a volume looks the same at any level.
    - **A ray takes as many samples as the volume's diagonal needs.** VTK.js takes that many whatever its maximum, and warns at each frame drawn when they are more. Its maximum is set to them, and never less than its own 1,000.
18. **The camera** turns by a drag, the arrows (10°, or 45° with Shift) or buttons. It zooms by the wheel, + and −, or buttons. 0 or *From in front* puts it back: the volume seen along z from its first plane's side, x to the right and its first row at the top, as the viewer shows a frame. P4.10c's camera looked from the other side, which, with the rows down, shows a frame mirrored; P4.10c′ put it right.
19. **The server makes two bricks at once** (`BRICKS_AT_ONCE`). Another waits its turn; one given up while it waits is never made.

From P4.10c′:

20. **The stage shows the volume or its slices,** one at a time, as the pane's *Shown* says. The volume's scene is kept while its slices are shown, and fitted to its stage again as it comes back.
21. **Three slices, linked through one point:**
    - **They are laid out as a stack's views are:** the view from above top left, x across and y down; the view along x to its right, turned so that z runs across and its y lies along the first's; and the view along y below, z down.
    - **Each is drawn a pixel a voxel,** stretched to its sides in µm. A thin stack's depth is drawn at least a quarter of its shorter side, so a section's few planes can be seen and clicked.
    - **The point starts at the volume's middle.** A click on a slice moves it along the two axes that slice shows, and the other two are read there. The pane's sliders move it along each axis, by the keys too. A crosshair on each slice shows it.
22. **The slices are the slice route's,** not cut from the brick:
    - **They are read at the finest level whose sides fit the view from above** in device pixels, however many voxels it holds. A brick is coarser for a large stack.
    - **Each comes through the route's look at its defaults:** 8 bits, a value for each of an 8-bit volume's own. One value a voxel is coloured by the preset chosen, over 0 to 255, so grey shows the route's own values. A colour volume's slices keep their own colours.
    - **A slice asked for again before it came is given up,** and leaving gives up all three.
23. **The box clips the volume in 3D.** Each of its six sides is moved on its own, from 0 to 100 % along its axis, by a slider. A side moved in is one of VTK.js's clipping planes, facing what it keeps; a side at its end is none. The box holds as the volume is read again at another level.
24. **Without WebGL2,** the page says so, reads no brick, and shows the slices alone. A canvas is asked for WebGL2 once, as the page opens, and the context it gives is let go.

## Consequences

- Any frame of any dataset is looked at, at any zoom, without a job, a result or a file beside the dataset.
- A frame's first look waits for it to be developed; the next are read from the disk.
- What the viewer shows may be less than a result would be, without the dark a batch would have refused to go without. The notes say so, and the details say which calibration a dataset has.
- The image artifacts may be exported as Deep Zoom's files too, as pyramids are.
- Going through a stack a frame at a time, the next is mostly developed before it is asked for; sliding past many, only the one stopped at is.
- The wrapper's tests stand in for OpenSeadragon, and only the specs see what it draws.
- Each layer is laid across the frame's width, so a result binned or made smaller lines up with its frame; one cropped, or of another shape, doesn't, and the viewer doesn't say so.
- **VTK.js isn't in the app's first load:** its 923 kB, 244 kB gzipped, come with the first volume opened.
- **A peer that some other package needs will not be installed either:** `npm ci` doesn't say so, and the build or a test would fail.
- **A large stage reads a finer level,** up to 256³ voxels, 48 MiB in colour, and the cache holds five of those. A volume may be drawn coarser than its stage once its finest level is past 256³.
- **The wrapper's tests stand in for VTK.js,** as the viewer's do for OpenSeadragon. Only the specs see what it draws, in Chromium's software WebGL2.
- **A third brick asked for at once waits;** two of 512³ is the most the server holds at a time for volumes.
- **Each move of the point reads slices:** a click reads two, and a slider's step one. A slice overtaken by a later one is given up, so sliding through a stack asks for many and draws the last.
- **A thin stack's side views are drawn deeper than it is.** The facts give a voxel's size, and the slices' captions their planes.
- **A slice's pixels are the route's,** byte for byte through grey, and the specs compare them so.

## Alternatives considered

- **A pyramid made with every dataset,** or a job to make one: a scan of 1,000 frames would take 80 GB more, for frames nobody opens; and a job to wait for before each look.
- **The GPU:** some tenths of a second saved at the first look, against memory taken while a scan may need it, or a budget and a fallback.
- **The browser developing the raw:** 40 MB for each frame, and a second pipeline to keep the same.
- **OpenSeadragon's own loader,** with its `loadTilesWithAjax`: the tiles given up only before they are asked for, and a refusal said as a broken image.
- **Leaflet, or a viewer of our own on a canvas:** Leaflet's coordinates are a map's, and it has no Deep Zoom source of its own; our own would be the pyramid's levels, its blending, its navigator and its gestures to write and keep.
- **Labels in JPEG, over the frame by a blend:** no transparency, and colours that bleed at each cell's edge. Labels sent as numbers, coloured by the page, would need the page to decode 16-bit PNGs, which a canvas doesn't give.
- **three.js,** for volumes: MIT, and smaller, but no volume ray-casting of its own. VTK.js has it, with transfer functions and a camera's controls.
- **The peers installed, and `caniuse-lite`'s licence taken to the owner:** a licence for a package the app doesn't use. `--legacy-peer-deps` given to each `npm` command instead of a file would be forgotten once.
- **A fixed level,** as OScope's surfaces have, with a few hundred thousand voxels: too coarse for a volume across a wide stage. The finest level would be up to 512³ voxels, 384 MiB in colour.
- **The opacity from the values, for colour volumes too:** each component's own ramp makes the glass, the brightest of all, the densest.
- **Slices cut from the brick in the page:** no call of the server for each move, but at the brick's level, coarser than the slices' for a large stack, and nothing to show without WebGL2 but the same coarse brick.
- **Slices drawn by VTK.js** (`vtkImageSlice`): three more scenes, or viewports of one, and nothing without WebGL2.
- **The volume and its slices in one view,** four panes: the volume would have a quarter of the stage.
- **Each slice grey over its own range,** as OScope's are: a slice's colours would not be the volume's, and its pixels not the route's.
- **VTK.js's widget to drag the box's faces in 3D** (`vtkImageCroppingWidget`): pointer only, and more of VTK.js in the chunk. Sliders are reached by the keys.

## References

- ADR-0020, ADR-0032, ADR-0033, ADR-0035; plan §9; Q88.
- OScope's ADR-0050 (`docs/adr/0050-the-tile-viewer.md`), read under ADR-0002: a tile with nothing in it is transparent; one component wraps the library, and the caller gives it its tiles; a changed picture is loaded beside the old one, which stays until the new one's tiles have come.
- OScope's ADR-0054 (`docs/adr/0054-3d-in-the-app-on-vtk-js.md`) and its W7.8, read under ADR-0002: VTK.js in a chunk of its own, loaded when first needed, and imported in one folder only; bricks read by level; a cache of bricks under a budget, the least recently used going first.
- OScope's W7.8 notes (`docs/milestone-2/notes/W7.8-volumes.md`), read under ADR-0002: slices from the slice route, not cut from the brick; a voxel a canvas pixel, the canvas stretched to its plane in µm; a spec reading each slice's pixels against the route's; without WebGL2, the slices alone; six clipping planes.
- VTK.js 38.1.0, BSD-3-Clause: [kitware.github.io/vtk-js](https://kitware.github.io/vtk-js/), its `vtkVolumeMapper` (and its `addClippingPlane`), `vtkPlane`, `vtkVolumeProperty` and `vtkGenericRenderWindow`.
- BT.709's luminance: ITU-R Recommendation BT.709-6, *Parameter values for the HDTV standards for production and international programme exchange*, 2015, its luminance signal's weights, 0.2126, 0.7152 and 0.0722.
- OpenSeadragon 6.1.1, BSD-3-Clause: [openseadragon.github.io](https://openseadragon.github.io/), its `TileSource.downloadTileStart` and `downloadTileAbort`.
- Golden-angle hues: the golden ratio's multiples modulo 1 are the sequence that keeps furthest from its earlier terms: V. Sós, *On the distribution mod 1 of the sequence nα*, 1958.
