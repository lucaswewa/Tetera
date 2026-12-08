# ext-py-nuclei

Tetera's object recognition (P3.08): the nuclei and cells of an H&E picture, found and measured, by classical image analysis with scikit-image and SciPy (Q65); no trained model.

It is a Python extension, `org.tetera.nuclei`, with one node, `nuclei.find`, for a recipe after `raw-to-colour`, in a batch over whole frames. uv makes its environment from `uv.lock` when it is installed.

## The node `nuclei.find`

Its input is an H&E picture, 8-bit sRGB, 3 channels, its flat applied so that the glass is white. Its outputs are the picture, as it came, and how many nuclei.

| Parameter | Default | Range | What it is |
|---|---|---|---|
| `pixel_size_um` | | 0.01 to 10 | The picture's pixel, µm: every size below is made pixels through it |
| `least` | 0.3 | 0 to 5 | The least haematoxylin a nucleus has: the level's floor |
| `smallest_um2` | 6 | 0 to 1,000 | Specks smaller are removed, µm² |
| `holes_um2` | 5 | 0 to 1,000 | Holes in a nucleus up to this are filled, µm² |
| `h_um` | 0.5 | 0.01 to 10 | How much higher than the saddle to its neighbour a nucleus's middle stands, in its distance from the edge, to be a nucleus of its own, µm |
| `cell_um` | 4 | 0 to 50 | How far each nucleus grows into its cell, µm |

1. **The stains** (`stains.py`), by colour deconvolution (Ruifrok and Johnston, 2001): each sample made linear by sRGB's curve, its optical density, and each stain's amount through the inverse of the matrix of haematoxylin's, eosin's and a third vector across both.
2. **The level** (`segment.py`): Otsu's (1979) on the haematoxylin, never below `least`, so that glass or eosin alone finds nothing.
3. **The mask:** the pixels above it, 8-connected; holes up to `holes_um2` filled, then parts smaller than `smallest_um2` removed.
4. **Touching nuclei split:** the watershed of the distance transform, from its h-maxima as markers (Soille, 2003; Vincent and Soille, 1991; Beucher and Meyer, 1993). A part of the mask without a marker is one nucleus.
5. **The cells:** each nucleus grown by up to `cell_um`, each pixel going to the nearest nucleus, so that none overlap.
6. **The measures** (`measures.py`), of each nucleus: its area, perimeter, eccentricity, mean haematoxylin, centre, its cell's area, and whether it touches the picture's edge; its outline as a polygon.

[P3.08's notes](../../../docs/m3/notes/P3.08-object-recognition.md) give the method in full, and its literature.

**Its artifacts,** kept with the frame:

- `nuclei`, a table, a row for each nucleus: `nucleus`, `x` and `y` (px, from the left and top edges), `area` (µm²), `perimeter` (µm), `eccentricity`, `haematoxylin`, `cell_area` (µm²), `edge` (1 if it touches the picture's edge);
- `labels` and `cells`, pictures of 16-bit labels, each nucleus or cell its number, 0 outside; a picture of more than 65,535 nuclei is refused;
- `outlines`, each nucleus's outline as a polygon, through its pixels' edge;
- `summary`, a report of how many, and their median area.

On a full frame of 5,472 × 3,648 pixels holding some 10,000 nuclei, it takes about 22 s, most in the markers' reconstruction and the outlines.

## Try it

```bash
cargo run --release -p tetera-api --features cuda --example nuclei
```

The [`tetera-api` README](../../../crates/tetera-api/README.md#object-recognition) says what it does: frames of the simulator at 20× and 50×, the node in a batch after `raw-to-colour`, its nuclei against the ground truth.

`uv run --locked pytest`, in this folder, runs its own tests, as G1p does:

- the stains: sRGB's curve either side of its knee, the density's cap, the matrix, and each stain's amount found from colours made of known amounts;
- the nuclei, a step at a time on pictures made by hand: Otsu's level and its floor; a hole filled and a speck removed, each at its size's edge; the distance in µm; two touching discs split along their neck, and kept one when `h` is above their saddle; a part without a marker;
- the cells, grown to meet halfway and no further;
- the measures in µm on a disc and an ellipse, the edge, and the outlines;
- the node: its artifacts and their columns and units; fields drawn from known nuclei, found against their own truth; glass and eosin alone; too many nuclei; and parameters out of range.
