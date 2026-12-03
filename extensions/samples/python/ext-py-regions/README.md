# ext-py-regions

A sample Python extension of Tetera (P2.07a″, [ADR-0030](../../../../docs/adr/0030-artifacts-and-ui-panels-from-extensions.md)): one node, `samples.py_regions`. It finds the parts of a grey image that are brighter than `level`, and leaves out those with fewer pixels than `smallest`.

It gives the image as it was and how many regions there are. It also makes four artifacts:

| Artifact | What it holds |
|---|---|
| `regions`, a table | Each region's area, centre and mean |
| `outlines`, annotations | A box around each |
| `mask`, an image | 255 in a region, 0 elsewhere |
| `summary`, a report | How many there are, showing the table and the boxes |

A package is four files, zipped: `regions.py`, `manifest.toml`, `pyproject.toml` and `uv.lock`.

## How to try it

```bash
cargo run --release -p tetera-api --example artifacts -- --python
```

It needs uv, and the network the first time.
