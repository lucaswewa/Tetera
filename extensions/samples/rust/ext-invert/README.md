# ext-invert

A sample Rust extension of Tetera (P2.02c, [ADR-0026](../../../../docs/adr/0026-the-rust-extension-abi.md)): one node, `samples.invert`, which inverts an image's samples, the largest value less each sample. It is written in safe Rust, `#![forbid(unsafe_code)]`, against the SDK's `Node`, and exported with `export!(nodes: [Invert])`.

- **Its input and output:** one image of any channels and samples. The output follows the input's type.
- **Its parameter, `maximum`:** the samples' largest value. By default it is the type's: 255 for `u8`, 65535 for `u16`, and 1 for `f32`. A 12-bit image in `u16` takes 4095. An integer type's maximum must be a whole number no larger than the type's.
- **`manifest.toml`:** its manifest, for its package (ADR-0025). It names the `gpu` permission.
- **On the GPU** (P2.03c, [ADR-0027](../../../../docs/adr/0027-gpu-access-for-extensions.md)): `kernels/invert.cu`, one thread to a sample, inverts `u8`, `u16` and `f32` images where they are, each row at its pitch, saturating as the CPU's path does. `build.rs` compiles it to a fat binary with nvcc, as `tetera-compute` compiles its own kernels, and the step loads it through the host's table on its first run on the GPU, keeping its kernels. The crate links no CUDA. Built without nvcc (or with `NVCC=none`), the node runs on the CPU alone.

## How to try it

```bash
cargo test -p ext-invert
```

Its own tests run the node without Tetera, through the SDK's `run_in_memory`:

- each kind of image inverted;
- a maximum that doesn't fit its samples' type;
- no input, or an input that isn't an image;
- its descriptor's ports.

```bash
cargo run --release -p tetera-ext --example loader
```

```bash
cargo run --release -p tetera-api --features cuda --example ext-nodes -- --gpu
```

The node on a server with a GPU: it runs there in the live view, and between two resizes on the GPU its result is the CPU's with one copy up and one down. Its twin, on the GPU against the CPU for each sample type, is `tetera-ext`'s test `on_the_gpu_ext_invert_equals_itself_on_the_cpu_with_no_copy_to_the_host` (`TETERA_CUDA=1`).

The loader example builds this crate, packs its library with `manifest.toml`, installs the package in a scratch data root and loads it at a start. It prints the node's parameter schema, inverts a 12-bit frame with `{"maximum": 4095}`, and shows a misspelt parameter refused by name.
