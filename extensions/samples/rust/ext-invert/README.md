# ext-invert

A sample Rust extension of Tetera (P2.02c, [ADR-0026](../../../../docs/adr/0026-the-rust-extension-abi.md)): one node, `samples.invert`, which inverts an image's samples, the largest value less each sample. It is written in safe Rust, `#![forbid(unsafe_code)]`, against the SDK's `Node`, and exported with `export!(nodes: [Invert])`.

- **Its input and output:** one image of any channels and samples. The output follows the input's type.
- **Its parameter, `maximum`:** the samples' largest value. By default it is the type's: 255 for `u8`, 65535 for `u16`, and 1 for `f32`. A 12-bit image in `u16` takes 4095. An integer type's maximum must be a whole number no larger than the type's.
- **`manifest.toml`:** its manifest, for its package (ADR-0025).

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

The loader example builds this crate, packs its library with `manifest.toml`, installs the package in a scratch data root and loads it at a start. It prints the node's parameter schema, inverts a 12-bit frame with `{"maximum": 4095}`, and shows a misspelt parameter refused by name.
