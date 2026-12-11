# ADR-0040: The preview client

- Status: Accepted
- Date: 2026-12-11
- Phase: P4.05a; P4.05a′ adds WebGL2 and Start and Stop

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
8. **Drawing** is a 2D canvas, the frame fitted whole and centred (P4.05a); WebGL2, one textured quad with this as its fallback, comes with P4.05a′.

## Consequences

- **Gains:**
  - decoding never holds up the page;
  - a frame drawn is never more than two behind the newest, whatever the link;
  - a hidden page, or a view not seen, costs the server nothing;
  - the latencies shown are each true on their own clock.
- **Costs:**
  - a worker for each live view;
  - each acknowledgement sends the whole state again;
  - the way from the server to the page isn't measured, as no one clock spans it.
- **To watch:**
  - **`OffscreenCanvas`** could draw in the worker too, but P4.05b's overlays are drawn by the page, where the frame is;
  - a page frozen rather than hidden, which may not say so: the server's two frames in flight wait for it.

## Alternatives considered

- **Decoding on the page's thread,** as the `live-view` page does (P1.14c): simple, but every decode competes with the app.
- **Acknowledging on arrival:** the server would race ahead of what the page has shown, and a busy page would see stale frames.
- **The page's clock against the header's UTC times:** a latency from exposure to paint at once, but WSL2's clocks are seconds apart and drift (ADR-0019 §8).
- **An `<img>` per frame,** or MJPEG: a decode the page can't see the end of, and no acknowledgement after the paint.
