# ext-regions

A sample Rust extension of Tetera (P2.07b′, [ADR-0030](../../../../docs/adr/0030-artifacts-and-ui-panels-from-extensions.md)). It shows the whole of what a node can give: outputs, artifacts and a panel. It is written in safe Rust, `#![forbid(unsafe_code)]`.

Its node, `samples.regions`, finds the parts of an image that are brighter than a level:

| Parameter | What it is |
|---|---|
| `level` | Pixels brighter than it are in a region. 128 by default. The camera's go up to 4095 |
| `smallest` | The fewest pixels in a region. 4 by default |

| It gives | What it is |
|---|---|
| `image` | The image, as it was |
| `regions` | How many there are |
| The artifact `regions` | A table: each one's area, centre and mean |
| The artifact `outlines` | A box around each |

- **Pixels that touch by a side** are in the same region.
- **Its panel,** [`panels/samples.regions_panel.json`](panels/samples.regions_panel.json), has a form for the two parameters, a button that runs the node, and the two artifacts to show.

## How to try it

```bash
cargo run --release -p tetera-api --example panels
```

The tests run the node without Tetera: `cargo test -p ext-regions`.
