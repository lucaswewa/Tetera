# {crate}

An extension of Tetera, in Rust. Its node, `{node}`, makes an image brighter or darker.

| File | What it is |
|---|---|
| `manifest.toml` | What Tetera needs to know of it |
| `src/lib.rs` | The node |
| `src/tests.rs` | Its tests, which run without Tetera |
| `Cargo.toml` | Its libraries. Tetera's SDK is found at `{tetera}` |

Test it, in this folder:

```bash
cargo test
```

Pack it, in Tetera's folder:

```bash
cargo xtask ext pack {folder}
```
