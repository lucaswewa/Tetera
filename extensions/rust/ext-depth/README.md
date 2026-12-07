# ext-depth

Tetera's depth from focus (P3.06a): from a z-stack, each pixel's depth, where it is sharpest; how sure that is; and the stack's picture all in focus. On the GPU when it can, else on the CPU (P3.06b).

It is an extension, `org.tetera.depth`, with one workflow, `depth.map`. It is a compute workflow: it reads a saved dataset and doesn't use the microscope, so it runs beside the microscope's jobs. It asks for the `gpu` permission, and for extension API `^1.1`, for `dataset_info`, `read_frame_through` and artifacts kept with a dataset.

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
| `device` | `auto` | Where it runs: `auto`, the GPU when it can, else the CPU; `cpu`; or `gpu`, else it fails |

1. **The stack** is every frame of the dataset, or a tile's, sorted by the z each was taken at. Its frames must share their x and y to within 1 µm, and no two their z; there must be from 3 to 1,000. A tiled z-stack, whose plan says `"kind": "tiled_stack"`, needs a tile. The step need not be even.
2. **The focus measure,** at each pixel of each plane, is the sum-modified-Laplacian of its brightness, the Rec. 709 luma of its colour. The modified Laplacian adds the magnitudes of the second differences across x and across y, each between the pixel and those `spacing` pixels either side. The measure is its sum over the window, `(2r + 1)²` pixels, cut to the frame at its edges, in fixed point. At 20× on the MIChrome 20 the defaults are a spacing of 11 pixels, 1.3 µm, and a window of 45 × 45.
3. **The depth** is the plane where the measure peaks, refined by the parabola through the logarithms of the measure at the peak and its two neighbours, within half a plane. It is turned into µm along the planes' own z.
4. **The confidence** is how far the peak rises above the curve's floor, its least measure, as a fraction of the peak: `1 − floor / peak`, from 0, a flat curve, to 1.
5. **A pixel is marked,** its depth not a number, when its confidence is below `min_confidence`, or its peak is at the stack's first or last plane, where the focus may lie beyond the stack.
6. **All in focus:** each pixel's colour is blended from the two planes either side of its depth, by how near each is: at plane 4.3, 70 % of plane 4 and 30 % of plane 5. A marked pixel takes its peak's plane.

The stack is read once, a plane at a time. Each pixel keeps 27 bytes: its peak's plane, its measure there and either side, its least measure, and its colour at its peak's plane and either side, which are all the picture needs, as no other plane weighs anything. Nothing more is held than a plane and the plane before, and their measures. (P3.06a read the stack twice, the second time to blend the picture; P3.06b keeps the colours instead, and the picture is the same to the bit.)

## On the GPU

`kernels/depth.cu` holds the GPU's twins of the CPU's code: the modified Laplacian; the window's sum, across the rows as down the columns of the measure turned by a tiled transpose, and down the columns in bands of 64 rows; the peaks and their colours a plane at a time; and the depths, their fit and the picture. The window's sums are in 64-bit fixed point, 2⁻⁴⁰ a unit, on the CPU too (P3.06b): exact, so the same in any order, and in integers, which the GPU adds as fast as floats, where it adds doubles at a 32nd of the rate. Each does the CPU's arithmetic in the CPU's order, and `build.rs` compiles them with `nvcc` into a fat binary, without fused multiply-adds, so that their floats are the CPU's. Without `nvcc`, the library is built without them, and `depth.map` runs on the CPU.

The server lends the GPU to the run (ADR-0027). The run holds 45 bytes a pixel there, 857 MiB for a full frame of the MIChrome 20, asked for before the first frame is read; the extensions' budget is 1,024 MiB by default. With `auto`, a library built without its kernels, a server that lends no GPU, or a budget without room for the stack runs on the CPU, and the result's `cpu_because` says which. With `gpu`, each fails the run, the host saying why.

On a 21-plane stack of full frames, the GPU's maps were the CPU's bit for bit. Its computing took 0.72 s, the CPU's 1.56, 2.2 times as fast, short of the 5 P3.06b's spec asked for: copying each plane up and the maps back, through the host, is a third of the GPU's time, and the simulator's camera shares the GPU. The run's time, 12.5 s, is mostly reading the planes through `raw-to-colour`, the same on either; reading each once, not twice as P3.06a did, halved it.

**Its artifacts,** kept with the dataset, named for the tile if there is one (`r1c2, depth`):

- `depth`: 32-bit floats, each pixel's depth in µm, NaN where it is marked.
- `confidence`: 32-bit floats, from 0 to 1.
- `all in focus`: 8-bit sRGB.

**Its result:** the three artifacts' IDs (`depth`, `confidence`, `all_in_focus`); the `tile`, the `frames` from the lowest and their `z_um`; the `planes`, `size` and `pixel_size_um`; the `spacing`, `window_radius` and `min_confidence` used; how many `pixels` there are, how many `marked`, how many of those `at_edge` and how many `unsure`; the depths' `lowest`, `median` and `highest`, leaving out those marked; the `device` it ran on, and `cpu_because`, why `auto` ran on the CPU; and its `seconds`: `all`, `reading` the planes, `computing` and `keeping` the artifacts.

## Try it

```bash
cargo run --release -p tetera-api --features cuda --example depth
```

The [`tetera-api` README](../../../crates/tetera-api/README.md#depth-from-focus) says what it does: a 21-plane stack of a tilted section at 20×, its depth map against the section's true surface, and the all-in-focus picture against each plane. `-- --gpu` maps it on the GPU and on the CPU, and compares them.

`cargo test -p ext-depth` runs the crate's own tests: the measure on stripes, a saddle and a point; the spacing against stripes two pixels wide, and its default; the window's sum against the sum by hand, bit for bit in fixed point, and the fixed point's unit; the Gaussian fit on Gaussians, and where it is held; the peaks a plane at a time against the whole curve; an uneven step; a peak at either end, and one too low; the confidence; the blend, and the picture from the colours kept against the blend of every plane; each half of a stack from its sharp plane; the parameters; the stack picked out of a dataset, and refused. The runs are tested in `tetera-ext` (`tests/depth.rs`): the library loaded and the workflow run on a pretend stack of a sloping section beside glass, its depths against the slope, the glass marked, the picture sharper than any plane; a tile of a tiled stack; a cancel; stacks refused; and without a GPU, `auto` on the CPU and `gpu` refused. With `TETERA_CUDA=1` and `--features cuda`: the GPU's maps against the CPU's at three settings, a stack too big for the budget, and a cancel on the GPU, its buffers freed.
