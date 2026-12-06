# ext-deepzoom

Tetera's 2D deep zoom (P3.03b). Any frame of a dataset or a result becomes a large pyramid, which the deep-zoom route serves a tile at a time ([ADR-0032](../../../docs/adr/0032-deep-zoom-serving.md)): to look at in a browser, or to export as Deep Zoom's files and share.

It is an extension, `org.tetera.deepzoom`, with one workflow, `zoom.pyramid`.

## The workflow `zoom.pyramid`

A compute workflow: it needs no permission, and runs beside the microscope's jobs.

| Parameter | Default | What it is |
|---|---|---|
| `dataset` | | The dataset's ID, or a result's |
| `frame` | 0 | The frame, from 0 |
| `recipe` | none: raw | The recipe the frame is read through, such as `raw-to-colour` |
| `name` | the dataset's, `, frame` and its number | The pyramid's name, up to 64 characters |
| `band_rows` | as many as a region holds | The rows written at once |

1. **The frame is read,** raw as the camera took it, or through the recipe. Whatever the recipe gives is kept as it is: 8 or 16 bits or floats, in grey or colour. Four channels are refused.
2. **It is written as a pyramid by regions** (P3.02d), a band of rows at a time. By default a band is as many rows as a region's 64 MiB holds, in whole chunks of 512: two bands for the MIChrome 20's frame in colour. The host makes the smaller levels when it is finished, each half the one before, down to one that fits a tile.
3. **The pyramid is kept** with the dataset or the result, its pixel the dataset's.

**Its result:** the pyramid's ID, its size, channels and sample type, the bands it took, and its look. For a raw frame the look is `{ "white": 4095 }` for 12 bits, the largest a site can be. A raw frame's sites are 16-bit grey, and without that look its tiles would be dark.

A frame past the dataset's last, a recipe or a name that is blank, bands of 0 rows, or more rows than a region holds, are refused.

## What then

- **Look at it:** `/api/v1/zoom/{pyramid}/image.dzi` and its tiles, as the [`tetera-api` README](../../../crates/tetera-api/README.md#deep-zoom) has them, with `?white=4095` for a raw frame.
- **Export it:** `datasets/export` with `{ "id": dataset, "format": "dzi", "artifact": pyramid }`, and a `look` if it needs one. The result is a zip of `image.dzi` and every tile, the same bytes as served, which any Deep Zoom viewer opens once unzipped.

## Try it

```bash
cargo run --release -p tetera-api --features cuda --example deep-zoom -- --export
```

This captures one frame, makes it into a pyramid through `raw-to-colour`, exports it, and compares every file in the zip with the one served.

The tests are in `tetera-ext` (`tests/deepzoom.rs`): they load the library and run the workflow on a pretend dataset against a real store. `cargo test -p ext-deepzoom` runs the crate's own tests, of the bands and the names.
