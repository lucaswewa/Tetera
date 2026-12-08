# ext-volume

Tetera's 3D volumes (P3.07b): a z-stack made into a volume, its voxel the stack's pixel across and its step deep, in colour or as absorbance.

It is an extension, `org.tetera.volume`, with one workflow, `volume.make`. It is a compute workflow: it reads a saved dataset and doesn't use the microscope, so it runs beside the microscope's jobs. It asks for no permissions, and for extension API `^1.1`, for `dataset_info`, `read_frame_through` and artifacts kept with a dataset.

## The workflow `volume.make`

| Parameter | Default | What it is |
|---|---|---|
| `dataset` | | The z-stack's dataset ID |
| `tile` | | The tile, such as `r1c2`, if the dataset is a tiled z-stack (P3.05b): its frames are those named for it |
| `values` | `colour` | What each voxel holds: `colour`, or `absorbance` |
| `crop` | the whole | A box to keep, `{ "at_um": [x, y, z], "size_um": [w, h, d] }`: x and y from the frame's left and top edges, z from the lowest plane; each side above 0 |
| `recipe` | `raw-to-colour` | The recipe each plane is read through: one that gives 8-bit colour |

1. **The stack** is every frame of the dataset, or a tile's, sorted by the z each was taken at, as `depth.map` finds it (the SDK's `stack`, since P3.07b). Its frames must share their x and y to within 1 µm, and no two their z; there must be from 2 to 1,000.
2. **Its step** is the mean of the steps from one plane to the next. Each must be within 5 % of it: a volume's planes are evenly apart, and one that isn't is refused, saying which two planes.
3. **The crop** keeps the pixels the box touches, rounded out, and the planes within it, to a millionth of a µm. A box past the frame's or the stack's sides is cut there; one that keeps nothing is refused.
4. **Each plane** is read through the recipe, from the lowest, cropped, and given to the volume as it is read: the host writes it to the store then, so the run holds a plane (ADR-0033).
5. **In colour,** a voxel is the plane's pixel, 3 channels of 8 bits. **As absorbance,** it is the pixel's optical density, one 32-bit float: each channel made linear (IEC 61966-2-1), the light let through being that linear value, the glass's 1 once the flat is applied; its density −log₁₀ of it, held at 3 below a thousandth of the light; the voxel's the mean of its three channels'. Stained tissue is then brightest, and glass 0.

**Its volume,** kept with the dataset, its voxel the dataset's pixel across and the step deep, so that the store's levels and P3.07a′'s routes know its true shape. It is named `volume` or `absorbance`, after the tile if there is one (`r1c2, volume`).

**Its result:** the volume's ID (`volume`); the `values`; the `tile`, the `frames` kept from the lowest and their `z_um`; its `size` in voxels and `voxel_um`, its width, height and depth; the `crop` in pixels and planes, `x`, `y` and `planes`, each from the first to past the last; and its `seconds`.

## Try it

```bash
cargo run --release -p tetera-api --features cuda --example volume
```

The [`tetera-api` README](../../../crates/tetera-api/README.md#3d-volumes) says what it does: a 21-plane stack at 50× made into volumes, their voxels checked through P3.07a′'s routes, and the simulator's nuclei found at their true depths. With `-- --page`, it holds a page open on the volumes, their three slices through a point (P3.07b′).

`cargo test -p ext-volume` runs the crate's own tests: absorbance on known values, sRGB's curve on either side of its knee, and its cap; a pixel's density the mean of its channels'; the step, even or refused; the crop's edges, rounded out, cut at the sides, and refused when it keeps nothing; a plane cropped; the parameters. The runs are tested in `tetera-ext` (`tests/volume.rs`): the library loaded and the workflow run on a pretend stack taken from the top down, written to a real store and read back, in colour and as absorbance; a tile's stack, cropped; stacks refused before a plane is read; and a plane not in colour, or a cancel, keeping no volume.
