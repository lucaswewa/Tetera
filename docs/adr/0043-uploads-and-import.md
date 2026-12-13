# ADR-0043: Uploads and import

- Status: Accepted
- Date: 2026-12-13
- Phase: P4.08c

## Context

- **The Gallery imports** (plan §9, P4.08): pictures that other programs wrote, PNG, TIFF and JPEG, made datasets beside the instrument's own.
- **A page that sends a file shows how far it has got.** A browser tells a request's progress through its body as it goes (`XMLHttpRequest`'s `upload` events). A form of several parts would need a parser on the server and gives nothing more (Q89).
- **Packages are uploaded already** (ADR-0025): the body streamed into a folder under a limit. A client that goes mid-way leaves its file there.
- **The scratch disk is shared:** a capture's frame log is written there as fast as the camera makes frames. The status calls it low below 10 GiB.
- **The store reads back only what it writes** (P1.19c): PNG in stored blocks, its rows unfiltered; TIFF little-endian and uncompressed. Other programs compress, filter, write in either byte order, use TIFF's predictor, and give a resolution in inches.
- **A dataset's pixels have a size,** greater than 0, and many files don't say theirs.
- **Deflate is in the lock already,** `flate2` with the `zlib-rs` back end, through `zip` (Q57).

## Decision

1. **An upload is the file as a request's body,** `POST /api/v1/uploads?name=…`, staged in the scratch root's `uploads` under an id the server gives: 201, its id, its name and its bytes. An action takes it by its id. The upload's progress is the browser's to tell; what is done with the file is a job's, told and cancelled as any other.
2. **Its limits,** in `Options::uploads`:
   - **4 GiB.** A 413 past it: at once when the request says its length, and as soon as the body passes it when it doesn't.
   - **The scratch disk's reserve, 10 GiB,** where the status calls it low. A 507 when the file would leave the disk with less than that, so that an upload never takes what a capture needs.
3. **Its name is checked as Windows would take it.** No folder's separator, no control character, none of `: * ? " < > |`, no dot or space at its end, and none of Windows' device names, such as `CON` or `LPT1`, with an extension or without. Otherwise it is a 422. The name is said, and kept as the dataset's default name, but is never used for a file: the file is staged under its id.
4. **An upload cut short leaves nothing.** Its file is removed when it is dropped, unless it was received whole: when its body breaks off, when its client goes, and when it passes the limit.
5. **A staged file is used once.** The action that takes it removes it when its job ends, however the job ends. One not taken is removed a day after it came, when the next upload or import comes. A restart empties the folder.
6. **`datasets.import(project, upload, name?)`** is a compute job into a dataset of kind `import`, named `name` or by the file's name without its extension. Its result is the dataset's id. It is refused at once for a project that isn't there, keeping the upload for another try; for an upload that isn't staged; and for a file that is none of the three, which is removed. A file's format is told by its first bytes, never by its name. Why a picture can't be read is said of the name it was uploaded as, never of its path on the server.
7. **The readers are Tetera's own, from the formats' specifications,** as export's writers are (ADR-0002):
   - **PNG:** inflated through `flate2`, now `tetera-store`'s own dependency, and each row's filter undone. Grey, grey and alpha, RGB, or RGB and alpha, at 8 or 16 bits.
   - **TIFF:** either byte order, classic or BigTIFF. Uncompressed, or Deflate's, compression 8 or 32946. With or without the horizontal predictor. Pages of reduced resolution are left out.
   - **JPEG:** through libjpeg-turbo, grey kept grey.
   - **Refused:** a palette, interlacing, other depths, LZW and other compressions, tiles, planes apart, and samples that are signed or floats.
   - **Alpha is left out:** a dataset is grey or RGB.
   - **A TIFF's pages are frames,** and must all be alike in size and samples.
8. **The pixels' size is the file's:** from PNG's `pHYs` in metres, or TIFF's resolution in centimetres or inches, to nine significant figures. Where the file gives none, it is 1 µm, and the dataset's `instrument.import.pixel_size_known` is `false`.
9. **What a file makes the server hold is bounded:**
   - a frame's samples are at most 1 GiB;
   - a picture's compressed data is no more than its rows could be compressed to;
   - nothing is read past a file's end.

## Consequences

- **Gains:**
  - The three formats most programs write, from a page that can show its progress.
  - A capture's room on the scratch disk is kept.
  - No new class of dependency: `flate2` was in the lock.
- **Costs:**
  - Two readers to keep, against their specifications.
  - Files of the forms refused can't be imported. LZW TIFFs are common from desktop programs.
  - A restart forgets what was staged.
  - The packages' upload still leaves its file when cut short. It wasn't changed here.
- **To watch:**
  - LZW, and OME-TIFF's own metadata: its channels and planes are read as pages.
  - JPEG of 12 bits, which libjpeg-turbo's 8-bit decoder refuses.
  - A client that starts an upload and stalls. A body has no time limit.

## Alternatives considered

- **A form of several parts:** a parser for no gain. The name comes in the query instead.
- **Importing in the upload's request:** one request, but its progress would be only the bytes'. A long import would hold the request, and it couldn't be cancelled from the jobs' list.
- **The `image`, `png` or `tiff` crates:** a new class of dependency, for formats the store half read already. Our own readers bound memory as the server needs.
- **Staging in the data root:** the data root is what is kept and backed up. The scratch root is for what may be lost.
- **A timer that sweeps:** a task for every server. Sweeping at each upload and import keeps the folder no fuller than the uploads themselves make it.
