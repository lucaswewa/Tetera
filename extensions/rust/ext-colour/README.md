# ext-colour

Tetera's colour spaces (P3.01). It turns RGB pictures into CIELAB, and measures how different two colours look. It is the first of Tetera's own extensions, and uses only the public SDK, as anyone's extension would.

**CIELAB** describes a colour by its lightness, L\* (0 is black, 100 is white), and two colour axes: a\* (green to red) and b\* (blue to yellow). Equal steps in it look roughly equal to people, so the distance between two colours says how different they look. A difference of about 1 can just be seen when the two are side by side.

## Its nodes

| Node | Takes | Gives |
|---|---|---|
| `colour.lab` | An RGB picture: 8-bit, 16-bit or floats | CIELAB: L\*, a\* and b\*, as floats |
| `colour.delta_e` | Two CIELAB pictures of one size: `image` and `other` | Each pixel's colour difference, as a grey picture of floats |
| `colour.delta_e_to` | One CIELAB picture | Each pixel's difference from one colour, given as a parameter |

**Parameters:**

| Node | Parameter | What it is |
|---|---|---|
| `colour.lab` | `encoding` | `srgb` (the default): the values went through sRGB's curve, as the stock colour node's output and screens' pictures do. `linear`: they are in proportion to the light, as the camera's are |
| | `white` | The value of white. By default 255 for 8 bits, 65535 for 16 bits, and 1 for floats. A 12-bit picture in 16 bits takes 4095 |
| `colour.delta_e`, `colour.delta_e_to` | `formula` | `ciede2000` (the default), which matches what people see best; or `cie76`, the straight distance |
| `colour.delta_e_to` | `colour` | The colour to compare with: `[L, a, b]` |

**The white** is D65, as sRGB's. The maths follows IEC 61966-2-1 (the sRGB curve and matrix), CIE 15:2018 (XYZ and CIELAB), and Sharma, Wu and Dalal (2005) for CIEDE2000.

**On the GPU:** `kernels/colour.cu` does the same maths in 32-bit floats. `build.rs` compiles it with `nvcc` when it is there, and the nodes load it through the host's table the first time they run on the GPU. Built without `nvcc` (or with `NVCC=none`), the nodes run on the CPU alone.

## How to try it

```bash
cargo test -p ext-colour
```

Its own tests, without Tetera: the sRGB curve, white and grey in CIELAB, Sharma, Wu and Dalal's 34 published pairs, and the nodes through the SDK's `run_in_memory`.

```bash
cargo run --release -p tetera-api --features cuda --example colour-chart
```

The extension installed on a server, then used on the simulator's colour chart: each patch's colour against its true colour, with white balance alone and with the colour matrix. `-- --smoke` runs it on the CPU with a small sensor. See [`tetera-api`'s README](../../../crates/tetera-api/README.md#colour-spaces).

Its tests on the server side are in `tetera-ext`: the nodes against the server's own colour maths, and on the GPU against themselves on the CPU (`TETERA_CUDA=1`).

## Its files

- `manifest.toml`: its manifest, ID `org.tetera.colour`. It asks for the `gpu` permission.
- `src/maths.rs`: the colour maths, in 64-bit floats.
- `src/lib.rs`: the three nodes.
- `src/gpu.rs` and `kernels/colour.cu`: the same on the GPU.
