# ADR-0032: Deep-zoom serving

- Status: Accepted
- Date: 2026-12-04
- Phase: P3.03a (P3.03a′ adds the caches)

## Context

- **A stitched scan is far larger than a screen.** The 5 × 5 snake at 10× makes a mosaic of 25,325 × 16,997 pixels, 1.3 GB in colour. A browser can't load it whole. It needs the part on screen, at the zoom on screen.
- **The store already keeps it in levels.** A pyramid written by regions has every level down to one that fits a 256-pixel tile, each the one before halved, rounded up (P3.02d). Its chunks are 512 pixels square, with all their channels.
- **Viewers know a few formats.** OpenSeadragon, which M4's app brings (Q71), reads Deep Zoom (DZI), IIIF and others. P3.03b exports a pyramid as files, which a viewer can open without a server.
- **Not every pyramid is 8-bit colour.** An extension may write 16-bit or float levels: a depth map, a fluorescence channel. A browser shows 8 bits.
- **Not every pyramid halves.** One given a level at a time may have any smaller levels (P2.07a), and every pyramid stops at a tile, where Deep Zoom goes down to a single pixel.

## Decision

1. **Deep Zoom's format.** Each pyramid has a DZI file, `/api/v1/zoom/{artifact}/image.dzi`, and tiles at `…/image_files/{level}/{col}_{row}.jpg`. Tiles are 256 pixels square but at the right and bottom edges, with no overlap. Level 0 is a single pixel; the largest, `⌈log₂ max(W, H)⌉`, is the picture itself; each level is the next one halved, rounded up.
2. **One route reads the rest of the path itself:** `/api/v1/zoom/{artifact}/{*rest}`. axum can't match a name with a suffix, such as `{col}_{row}.jpg`. A number is only digits, with no 0 before the others, so each tile has one path. Anything else is a 404.
3. **An artifact is found by its ID alone.** IDs are UUIDs, unique across datasets, and the index keeps each one's dataset. Only a finished pyramid is served; any other artifact, or none, is a 404.
4. **A level the pyramid has, of just that size, is read from it.** As the store halves the same way, every level of a pyramid written by regions is one of Deep Zoom's.
5. **A level it lacks is made by averaging,** from the next larger, as the store makes its levels: each pixel the mean of the two by two it halves, or of fewer at an odd edge, whole numbers rounded to the nearest. The store and the route share the code.
6. **Blocks of 512 pixels, the store's chunks.** A tile of 256 lies in one chunk, so reading it decodes one. A block of a level that is made is made from the four blocks of the next larger level that it halves, each halved. Their sides are even but at the picture's edge, so this is the level halved whole.
7. **JPEG at quality 85,** in 4:2:0 colour or in grey, by libjpeg-turbo (`tetera-imaging`).
8. **The look is in the query:** `black`, `white` and `gamma`, as the live view's display transform has them. At or below black a sample is 0, at or above white 255, and between them `t^(1/γ)`. Black defaults to 0, white to the type's largest (255, 65,535, or 1 for floats), and γ to 1. A look that isn't one, or a key that isn't one of these, is a 400. The DZI file takes the same query, so a viewer that passes it on to the tiles works.
9. **Each answer's `Server-Timing` says how long it took on the server,** as `read;dur=` in ms.
10. **Answers may be kept for an hour** (`Cache-Control: max-age=3600`). A finished artifact never changes.

## Consequences

- **Gains:**
  - Any pyramid opens at any zoom: of any sample type, of levels that halve or not, down to a pixel.
  - A tile of the stitched 5 × 5 mosaic, read cold from the pyramid, takes 0.89 ms on the server, as a median of 316 over its 16 levels; the aim was 10 ms.
  - P3.03b's export can write the same files, so a viewer opens them the same way with or without the server.
- **Costs:**
  - Every tile is read, cut and encoded each time it is asked for, until P3.03a′ keeps them.
  - A level made from levels that don't halve is made from the largest level the pyramid has above it. For a pyramid of one large level, a tile of a small level reads the whole picture, a block at a time.
  - JPEG halves the colour's resolution, so a tile of a few pixels has its colours a little off. A pyramid's own pixels are what is checked, before JPEG.
- **To watch:**
  - Extensions that give their own smaller levels: they should halve as the store does, or they are made again from the larger.

## Alternatives considered

- **IIIF's Image API.** It serves any region at any size, which a viewer of tiles doesn't need. Deep Zoom is a fixed set of files, the same that P3.03b exports.
- **The chunks themselves, to a viewer that reads OME-Zarr in the browser.** It needs a new class of JavaScript dependency (Q71), zstd in the browser, and the look in the browser. M4 may revisit it for volumes.
- **Tiles of 512, one a chunk.** Fewer requests, but a quarter of a tile off screen at every edge.
- **An overlap of a pixel.** It hides seams when a viewer filters across tiles, but a tile would read up to four chunks. OpenSeadragon draws tiles without an overlap without seams at whole zooms.
- **Two routes, `image.dzi` and `image_files/{level}/{file}`.** As good; one route keeps every 404 under an artifact in one place.
- **PNG for 16-bit and float pyramids.** Lossless, but a browser shows 8 bits, so the look is needed anyway.
