# ext-depth

Tetera's depth from focus (P3.06a): from a z-stack, each pixel's depth, where it is sharpest; how sure that is; and the stack's picture all in focus.

It is an extension, `org.tetera.depth`, with one workflow, `depth.map`. It is a compute workflow: it reads a saved dataset and needs no permission, so it runs beside the microscope's jobs. It asks for extension API `^1.1`, for `dataset_info`, `read_frame_through` and artifacts kept with a dataset.

The method is Nayar and Nakagawa's (1994): a focus measure at each pixel of each plane, its peak along the stack as the depth, refined between planes by a Gaussian. [P3.06a's notes](../../../docs/m3/notes/P3.06a-depth-from-focus.md) give it in full, its literature, and how its defaults were chosen.

## The workflow `depth.map`

| Parameter | Default | What it is |
|---|---|---|
| `dataset` | | The z-stack's dataset ID |
| `tile` | | The tile, such as `r1c2`, if the dataset is a tiled z-stack (P3.05b): its frames are those named for it |
| `spacing` | `λ / NA` at the sample | The pixels between those each second difference takes, 1 to 50: λ 0.55 µm, NA the objective's, as the dataset records it, in its pixels, rounded; 1 if it doesn't say |
| `window_radius` | twice the spacing | The focus measure's window, this many pixels either side of each pixel: 1 to 100 |
| `min_confidence` | 0.2 | The least confidence of a depth, 0 to 1 |
| `recipe` | `raw-to-colour` | The recipe each plane is read through: one that gives 8-bit colour |

1. **The stack** is every frame of the dataset, or a tile's, sorted by the z each was taken at. Its frames must share their x and y to within 1 µm, and no two their z; there must be from 3 to 1,000. A tiled z-stack, whose plan says `"kind": "tiled_stack"`, needs a tile. The step need not be even.
2. **The focus measure,** at each pixel of each plane, is the sum-modified-Laplacian of its brightness, the Rec. 709 luma of its colour. The modified Laplacian adds the magnitudes of the second differences across x and across y, each between the pixel and those `spacing` pixels either side. The measure is its sum over the window, `(2r + 1)²` pixels, cut to the frame at its edges. At 20× on the MIChrome 20 the defaults are a spacing of 11 pixels, 1.3 µm, and a window of 45 × 45.
3. **The depth** is the plane where the measure peaks, refined by the parabola through the logarithms of the measure at the peak and its two neighbours, within half a plane. It is turned into µm along the planes' own z.
4. **The confidence** is how far the peak rises above the curve's floor, its least measure, as a fraction of the peak: `1 − floor / peak`, from 0, a flat curve, to 1.
5. **A pixel is marked,** its depth not a number, when its confidence is below `min_confidence`, or its peak is at the stack's first or last plane, where the focus may lie beyond the stack.
6. **All in focus:** each pixel's colour is blended from the two planes either side of its depth, by how near each is: at plane 4.3, 70 % of plane 4 and 30 % of plane 5. A marked pixel takes its peak's plane.

The stack is read twice, a plane at a time: once to find each pixel's peak, keeping 18 bytes a pixel, and once to blend the picture. Nothing more is held than a plane, its measure, and the picture's sums.

**Its artifacts,** kept with the dataset, named for the tile if there is one (`r1c2, depth`):

- `depth`: 32-bit floats, each pixel's depth in µm, NaN where it is marked.
- `confidence`: 32-bit floats, from 0 to 1.
- `all in focus`: 8-bit sRGB.

**Its result:** the three artifacts' IDs (`depth`, `confidence`, `all_in_focus`); the `tile`, the `frames` from the lowest and their `z_um`; the `planes`, `size` and `pixel_size_um`; the `spacing`, `window_radius` and `min_confidence` used; how many `pixels` there are, how many `marked`, how many of those `at_edge` and how many `unsure`; and the depths' `lowest`, `median` and `highest`, leaving out those marked.

## Try it

```bash
cargo run --release -p tetera-api --features cuda --example depth
```

The [`tetera-api` README](../../../crates/tetera-api/README.md#depth-from-focus) says what it does: a 21-plane stack of a tilted section at 20×, its depth map against the section's true surface, and the all-in-focus picture against each plane.

`cargo test -p ext-depth` runs the crate's own tests: the measure on stripes, a saddle and a point; the spacing against stripes two pixels wide, and its default; the window's sum against the sum by hand; the Gaussian fit on Gaussians, and where it is held; the peaks a plane at a time against the whole curve; an uneven step; a peak at either end, and one too low; the confidence; the blend; each half of a stack from its sharp plane; the parameters; the stack picked out of a dataset, and refused. The runs are tested in `tetera-ext` (`tests/depth.rs`): the library loaded and the workflow run on a pretend stack of a sloping section beside glass, its depths against the slope, the glass marked, the picture sharper than any plane; a tile of a tiled stack; a cancel; and stacks refused.
