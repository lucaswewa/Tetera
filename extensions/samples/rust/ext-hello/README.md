# ext-hello

The smallest Rust extension of Tetera (P2.02a, [ADR-0026](../../../../docs/adr/0026-the-rust-extension-abi.md)): it only describes itself, a node, `hello.greet`, which it will run in P2.02b. Its crate has no unsafe code: the SDK's `export!` makes the library's symbol and table.

- `src/lib.rs`: the extension, and `export!`;
- `manifest.toml`: its manifest, for its package (ADR-0025).

## How to try it

```bash
cargo run --release -p tetera-ext --example loader
```

The loader example builds this crate with cargo, packs its library with `manifest.toml`, installs the package in a scratch data root and loads it at a start, printing its description. Beside it, it refuses three fixture libraries, each with why: one built for ABI 2, one without `tetera_extension`, and one whose description panics.

To install it on a server by hand, build it with `cargo build --release -p ext-hello`, and pack `manifest.toml` with `target/release/libext_hello.so` as `lib/libext_hello.so`. Then upload the package to `POST /extensions/packages` (P2.01c) and restart the server. `extensions/plan` lists it as loaded.
