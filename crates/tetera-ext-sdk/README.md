# tetera-ext-sdk

The SDK a Rust extension of Tetera builds against, L3 (plan §6.12, [ADR-0026](../../docs/adr/0026-the-rust-extension-abi.md)): ABI 1, the C boundary between Tetera and an extension's library, and the glue that lets an extension's crate build without unsafe code.

## ABI 1

`abi` holds what both sides agree on, `#[repr(C)]`, its layouts pinned by a test:

- **one symbol,** `tetera_extension`, which gives the extension's table, living as long as the library;
- **the extension's table:**
  - its ABI version first, then `describe`, `prepare`, `run` and `release`;
- **the host's table,** lent to every call with the call's context:
  - its ABI version first, then `describe`, `output`, `fail` and `log`;
- **values,** one layout for every kind:
  - raw mosaics with their Bayer tile and significant bits;
  - images of `u8`, `u16` or `f32`, with 1, 3 or 4 channels and a row stride;
  - scalars;
  - tables, as JSON;
- **statuses:** OK, FAILED, PANICKED;
- **ownership:** the host owns every buffer, and text is borrowed for the call both ways. Nothing is freed across the boundary.

Kinds, statuses, levels and Bayer tiles are numbers, not Rust enums, so a value the other side sends that this side doesn't know is refused, not misread. ABI 1 grows in place until Milestone 2's close, then is frozen (Q56).

## Writing an extension

```rust
use tetera_ext_sdk::{Description, Extension};

struct Hello;

impl Extension for Hello {
    fn describe(&self) -> Description {
        Description::nodes(["hello.greet"])
    }
}

tetera_ext_sdk::export!(Hello);
```

- **The crate** is a `cdylib`, built with `panic = "unwind"`, the default. It takes the workspace's lints, which forbid unsafe code: the glue's unsafe code is the SDK's.
- **`export!`** expands into `tetera_extension` and the table. The extension is made the first time the host asks, and kept for the library's life.
- **Every call is guarded:** a panic is caught, told to the host as the call's failure, and answered PANICKED. None unwinds into the host.
- **The description's names** must be exactly the manifest's `provides`, or the loader refuses the extension.
- **Steps on values** come in P2.02b, and the safe node trait in P2.02c. Until then, `prepare` and `run` refuse, with why.

The sample is [`ext-hello`](../../extensions/samples/rust/ext-hello/README.md).
