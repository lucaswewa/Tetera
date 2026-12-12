# ADR-0040: The preview client

- Status: Accepted
- Date: 2026-12-11
- Phase: P4.05a; amended in P4.05a′, WebGL2, Start and Stop, and the latency measured; in P4.05b, zoom and pan; in P4.05b′, the overlays' layer, the crosshair and the ROI; and in P4.05b″, the histogram, saturation and the profiles

## Context

- **The live view is ADR-0019's stream:** the `preview` Thing's binary WebSocket, `/preview/stream`, each message a 72-byte header and a JPEG. The client's text messages are its whole state, each replacing the last, with the last frame it painted; the server sends a frame only while fewer than two are unacknowledged.
- **The page's thread has the app on it:** Vue, every control, and soon the overlays (P4.05b). Decoding a JPEG takes milliseconds, many times a second.
- **What browsers give,** in Chromium, Firefox and WebKit alike: workers, which can hold a WebSocket and decode with `createImageBitmap`, and hand the bitmap over without copying it; `requestAnimationFrame`, on the page's thread only, which stops while the page is hidden; and Page Visibility.
- **Only `api/` touches the network** ([ADR-0035](0035-the-web-app.md)).
- **Clocks:** a header's times are the server's; the page's are its own, and a worker's `performance.now()` counts from another origin than the page's. On this PC WSL2's clocks disagree with Windows' by seconds, and drift (ADR-0019 §8).
- **A session left open** holds frames and work on the server for as long as its socket is open.

## Decision

1. **A worker holds the stream** (`api/preview/worker.ts`, running `stream.ts`):
   - its WebSocket, binary;
   - the client's whole state sent each time it changes, and each time a frame is drawn, with that frame's sequence number;
   - each frame's header read (`header.ts`): 72 bytes, or 64 from before the latency, and a longer one read as far as it is known. A message that isn't a frame this app reads stops the stream, and says why;
   - each JPEG decoded with `createImageBitmap`, and the bitmap handed to the page, transferred, with the time it spent in the worker;
   - a JPEG that doesn't decode acknowledged, so the server goes on;
   - the socket opened again when it closes unasked: after 250 ms, doubling to 10 s, and back to 250 ms once a frame comes.
2. **The page draws the newest frame, then has it acknowledged** (`api/preview/client.ts`):
   - it holds at most one frame not yet drawn. A newer one replaces it, the older bitmap closed and counted;
   - it draws at the next animation frame, and keeps the frame drawn to draw again as the view changes;
   - only once it has drawn a frame does it tell the worker, which acknowledges it. The server is never more than two frames ahead of the screen.
3. **The view asks for its own size in device pixels,** from `ResizeObserver`'s device-pixel box, within the server's 16 to 8,192.
4. **Its numbers,** each on one clock:
   - the rate: frames drawn a second, over the last second;
   - the server's latency, from the header: exposure to acknowledgement, on the server's clock alone;
   - the page's own part, from receipt to paint: the time in the worker, on its clock, plus the time on the page, on its clock. Never a time from one clock less one from another.
5. **Stale** is no frame for three frame gaps, and at least 2 s: a long exposure looks slow, not broken. Before any frame, the view says it is waiting.
6. **It rests** while the page is hidden, or while the view has no area, as when the shell hides the tab while the server is lost (P4.04a): the worker closes the socket, and the server's session with it, and opens it again when the view shows. **Leaving the tab stops the view:** it asks the worker to close, and ends it once the close has gone, or after 1 s, since a worker ended at once may not send it.
7. **The previews are provided to the app** as its client and sockets are (`PREVIEWS`): the stream's address and a worker for each, so that a test gives workers by hand.
8. **Drawing** is a 2D canvas, the frame fitted whole and centred (P4.05a); WebGL2 since P4.05a′, with this as its fallback (below).

## Consequences

- **Gains:**
  - decoding never holds up the page;
  - a frame drawn is never more than two behind the newest, whatever the link;
  - a hidden page, or a view not seen, costs the server nothing;
  - the latencies shown are each true on their own clock.
- **Costs:**
  - a worker for each live view;
  - each acknowledgement sends the whole state again;
  - the way from the server to the page isn't measured in the view, as no one clock spans it; it is measured on localhost with a browser in WSL (below).
- **To watch:**
  - **`OffscreenCanvas`** could draw in the worker too, but P4.05b's overlays are drawn by the page, where the frame is;
  - a page frozen rather than hidden, which may not say so: the server's two frames in flight wait for it.

## Alternatives considered

- **Decoding on the page's thread,** as the `live-view` page does (P1.14c): simple, but every decode competes with the app.
- **Acknowledging on arrival:** the server would race ahead of what the page has shown, and a busy page would see stale frames.
- **The page's clock against the header's UTC times:** a latency from exposure to paint at once, but WSL2's clocks are seconds apart and drift (ADR-0019 §8).
- **An `<img>` per frame,** or MJPEG: a decode the page can't see the end of, and no acknowledgement after the paint.

## Amendment, P4.05a′: WebGL2, Start and Stop, and the latency measured

- **WebGL2 draws the frame** (`features/live/webgl.ts`): one quad of two triangles, the frame its texture, uploaded with each draw. It is filtered linearly and clamped at its edges, in a viewport fitted as the 2D canvas's is. The context is asked for without antialiasing, depth or stencil, which a picture doesn't use. The quad's corners are read through the context's own vertex array: nothing else is drawn.
- **The 2D canvas where WebGL2 is refused** (`renderer.ts`): the browser gives no context, as with WebGL turned off or a GPU blocklisted. The view says which it draws with in `data-renderer`, for the specs and for a user's report.
- **A lost context is made again:** the renderer lets the browser restore it, and holds nothing meanwhile. Frames go on coming and are acknowledged, though nothing is drawn, so the server isn't held up; a loss is short. Once restored, the program, buffer and texture are made again and the frame shown is drawn again, before the next.
- **Start and Stop,** one button under the view, start and stop the camera with `camera.start_streaming` and `stop_streaming`. It follows the camera's `streaming` property, observed, so that a start from elsewhere shows too:
  - Start while the camera is stopped, Stop while it streams;
  - disabled until `streaming` is known, while its value is stale or the connection lost, and while the action asked is running. *Starting…* or *Stopping…* says which;
  - `streaming` read again once the action completes, rather than waiting for its event;
  - a refusal is a notice in the server's words, and the button is offered again.
- **A stopped camera is said,** *The camera is stopped.*, in place of *Waiting* or late. Once no frame has come for 2 s or more, the rate is 0: none was drawn in the last second.
- **The latency from exposure end to paint is measured** by `npm run latency`, outside the specs. Its Chromium runs in WSL, beside the server, on the same clock, so the header's exposure end in UTC can be set against the page's clock after the paint. The alternative ruled out above still holds for a browser on Windows. The server's exposure to acknowledgement, on its own clock, checks it: the two differ by the acknowledgement's way back and the paint.
- **Costs:**
  - a texture uploaded with each frame, from a bitmap the GPU may already hold;
  - while a context is lost, frames are acknowledged that weren't seen;
  - Start and Stop act on the instrument, not on the view: a second window's view sees its camera stop too.

## Amendment, P4.05b: zoom and pan

- **One transform** (`features/live/view.ts`) maps the frame's pixels to the canvas's device pixels: a scale, and the frame's point at the canvas's centre. Everything the view draws or asks for goes through it. It is held to the frame:
  - no further out than fitted, the whole frame in view, as the view starts;
  - no closer than 16 device pixels a frame pixel;
  - an axis the canvas shows whole stays centred; along another, the frame's edges never come inside the canvas.
- **Zoom and pan,** as OScope's ADR-0049 has them:
  - **the wheel** zooms about the pointer, which stays over the same point of the frame, 1.25 a notch. A notch is 100 pixels, 3 lines or a page, and a hard flick zooms four notches at most;
  - **a drag** with the primary button pans, the pointer captured;
  - **the keys,** on the focused view: `+` (or `=`) and `−` zoom about the middle, `0` fits, `1` shows one frame pixel a device pixel. Keys with Ctrl, Alt or Meta are the browser's, and the arrows are left for the stage (P4.06). The view says its keys to a screen reader;
  - the zoom is shown with the numbers, 100 % at one to one.
- **The region shown is asked for** as the state's `roi`, with the canvas's size. It is the frame's pixels the view shows, rounded outwards, within the frame, and at least 16 each way. The whole frame is asked for without one. A zoom or a drag changes it with each event, so it is sent at most every 100 ms, and the last one always. The server then sends the region at its own resolution, or the view's, whichever is less (ADR-0019's amendment).
- **Each frame is drawn where its header says its region is,** not where the view is now. A zoom or pan moves the frame shown at once. The frames already asked for are drawn where they belong until the new region's come, sharper. A frame whose header says nothing of what it shows, from a server before P4.05b, is drawn fitted, and the view doesn't zoom.
- **A new frame size,** as when the camera's binning changes, fits the view afresh.
- **Placing:** the frame's part on the canvas goes in whole device pixels, and the part of the image drawn is matched to them, fractions of a pixel included. Up to one to one the image is smoothed. Past it, its pixels are drawn as squares: `NEAREST` in WebGL2, no smoothing on the 2D canvas. WebGL2 draws the part through its viewport, the quad's texture coordinates set to the part.
- **The latency's measure checks its clocks:** `npm run latency` sets its median exposure end to paint against the server's median exposure to acknowledgement. Over 100 ms apart, the server's mapping to UTC has moved with a step of WSL's wall clock, and it says so rather than give a verdict. On this PC that happened within half a minute of a server's start.
- **Costs:**
  - while the region changes, the server is asked up to ten times a second, and the first frames after a zoom are the old region's, less sharp, for a frame or two;
  - a region smaller than the view's pixels still costs a whole frame's capture: the camera's region is P4.06's.

## Amendment, P4.05b′: the overlays' layer, the crosshair and the ROI

- **The overlays are elements over the canvas,** as OScope's ADR-0049 has them: lines in an SVG, in the canvas's device pixels, and handles as buttons, placed in hundredths of the canvas.
  - Each is placed in the frame's pixels through the view's one transform, so it follows the frame as it is zoomed and panned. The wheel over one reaches the view.
  - The layer, and the view's box, clip rather than scroll (`overflow: clip`): a handle focused off the canvas moves nothing.
  - Over the image, whatever its colours, each is a light line on a dark halo: two tokens, the same in both schemes.
- **A toolbar under the view** switches each overlay: a group of toggle buttons, each pressed while its overlay is on. P4.05b″ adds the histogram, saturation and the profiles.
- **The crosshair** runs through the frame's centre, across the frame.
- **The ROI:**
  - switched on, it is placed in the middle of what is shown, half of it each way;
  - a drag with Shift held draws it afresh, wherever it begins, on the ROI too. A drag on it moves it, and on a corner stretches it, the opposite corner staying;
  - on the focused ROI, or a corner, the arrows move it a frame pixel, ten with Shift. Tab reaches the ROI, then its corners, right after the view;
  - it is in whole frame pixels, at least 2 × 2 so each colour of the mosaic has a site, and held inside the frame, moved rather than cut. A frame that shrinks holds it again;
  - it is written to the `preview` Thing's `statistics_region` at most every 100 ms, the last always, one write after another so the last made is the last taken. Switched off, or as the view goes, the whole frame is written. A refusal is a notice.
- **The ROI's statistics,** each colour's mean, standard deviation, least and greatest, come from `preview.statistics`, which its socket tells up to ten times a second. They are followed only while the ROI is on, and shown only once they say they are of the ROI: until then, dashes, the caption saying so to a reader. The table keeps its three rows, and none wraps, so the view above keeps its size as they go and come with each move.
- **The server's part:**
  - `statistics_region` holds the region whose statistics are worked out, and the row and column of the profiles, in the frame's pixels. Each is `null` for the server's own: the whole frame, the middle row and column. It is written whole;
  - it is checked against the camera's frame, its binning and region included. A region empty or outside it, or a row or column past it, is refused, a 422 in the server's words;
  - it applies from the next frame the statistics are worked out from;
  - **each set of statistics says its `region`, `row` and `column`.** A region set before the frame shrank is clipped to it, and one that holds none of it is the whole frame, rather than every frame's statistics failing.
- **Costs:**
  - there is one region for the server: a second page's ROI replaces the first's, and each page shows the statistics only while they are its own;
  - while the ROI is on, the statistics' socket carries each set whole, profiles and mask included, up to ten times a second.

## Amendment, P4.05b″: the histogram, saturation and the profiles

- **Three more switches on the toolbar,** for the overlays that read the rest of the live statistics: *Histogram*, *Saturation* and *Profiles*. While any of them is on, the view follows `preview.statistics`, in a scope of its own that ends as the last of them goes, and as the view does.
- **The histogram** is a panel over the view's top-left corner, away from the profiles along the right and bottom edges: each colour's counts from 0 to the full scale, a line in its colour, each scaled to its own tallest bin, so a colour bunched at a few levels doesn't flatten the others. *Logarithmic* switches the scale to log(1 + count). Under it, the share of sites at the full scale. A press on the panel is its own: it neither pans nor picks a point.
- **Saturation** is the server's 48 × 32 mask, drawn as elements, as the other overlays are, not in the renderer's shader as OScope's ADR-0049 has it: each saturated cell a box in the frame's pixels, filled red at 0.45 over the image, a row's neighbours one box. A cell begins where the server's begins: pixel *x* is in cell ⌊*x* · 48 / width⌋.
- **The profiles:**
  - through a point, a frame pixel: the frame's middle, as the server's are, until one is picked. A click on the frame picks one, a press that moves no more than 4 device pixels; further, it is a pan. The point's handle, a button, takes Tab after the ROI's, and the arrows move it a pixel, ten with Shift, held in the frame;
  - the point picked is written as `statistics_region`'s `row` and `column`, beside the ROI, the whole region at once, as P4.05b′ writes it. Switched off, or as the view goes, the server's own again;
  - their lines, dashed, run across and down the frame through the middle of the point's pixel;
  - each colour's values, one for each 2 × 2 cell at the cell's middle, are drawn along the canvas's edges: the row's along the bottom under the frame's columns, the column's along the right beside its rows, the full scale a fifth of the canvas's shorter side in from the edge. Only statistics through the point, of a frame of the size shown, are drawn; until then, the lines alone.
- **The channels' colours** are three tokens, a red, a green and a blue, darker in the light scheme and lighter in the dark, each at least 3:1 against the panel.
- **Costs:**
  - one point for the server, as one region: a second page's point replaces the first's, and the first draws its lines alone until it picks again;
  - while any of the three is on, the statistics' socket carries each set whole, up to ten times a second, and each set redraws the profiles' six lines, one point for each 2 × 2 cell.
