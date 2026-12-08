# ext-stitch

Tetera's stitching as an extension, `org.tetera.stitch` (P3.02e): one workflow, `stitch.mosaic`, which places a scan's tiles by how their overlaps match and blends them into one picture, a large pyramid, with tables of the tiles and the pairs.

The code is the library [`stitching`](../stitching/README.md)'s, linked into this extension's library: what the workflow takes, does and keeps is in its README. The library is apart so that other first-party extensions can stitch within their own runs too, as the histo scan does: each extension's library exports `tetera_extension`, and two of those don't link into one ([ADR-0034](../../../docs/adr/0034-code-that-extensions-share.md)).

## How to try it

```bash
cargo test -p tetera-ext --lib stitch
```

The workflow through the host, on synthetic colour tiles: each tile within half a pixel of its truth, the mosaic the same in bands as in one, a scan of one tile, a cancel half-way, and the refusals.

```bash
cargo run --release -p tetera-api --features cuda --example stitch
```

On the simulator: 10× calibrated, a 5 × 5 snake scanned with the stage's errors, stitched, and each tile's place printed against its truth. See [`tetera-api`'s README](../../../crates/tetera-api/README.md#the-stitch-workflow).
