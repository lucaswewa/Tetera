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
use std::collections::BTreeMap;
use tetera_ext_sdk::{Description, Extension, Host, Input, Outputs, Step};

struct Hello;

impl Extension for Hello {
    fn describe(&self) -> Description {
        Description::nodes(["hello.greet"])
    }

    fn prepare(&self, node: &str, params: &str) -> Result<Box<dyn Step>, String> {
        Ok(Box::new(Greet))
    }
}

struct Greet;

impl Step for Greet {
    fn run(&mut self, host: &Host<'_>, inputs: &[Input<'_>], outputs: &mut Outputs<'_>) -> Result<(), String> {
        let counts = BTreeMap::from([("inputs".to_owned(), inputs.len() as f64)]);
        outputs.table(0, &counts)
    }
}

tetera_ext_sdk::export!(Hello);
```

- **The crate** is a `cdylib`, built with `panic = "unwind"`, the default. It takes the workspace's lints, which forbid unsafe code: the glue's unsafe code is the SDK's.
- **`export!`** expands into `tetera_extension` and the table. The extension is made the first time the host asks, and kept for the library's life.
- **`prepare`** makes a step from a node's name and its parameters, JSON as the recipe gives them. The step may keep state between runs. The host runs it from one thread at a time, and drops it once.
- **Inputs** (`values`) are lent for the call, and read through checked views:
  - each kind, its sizes, its stride and its samples are checked before the step sees them;
  - an image gives its rows, and a mosaic its tile, bits and sites;
  - an input that isn't ABI 1's fails the call, naming it.
- **Outputs** are asked of the host by index: `u8`, `u16`, `f32`, `raw`, `scalar` and `table`.
  - The host makes each buffer, once, of the size asked, and keeps it.
  - The step writes rows into it.
  - A second ask for an index, a size ABI 1 doesn't have, or a gap in a run's outputs is the step's error.
- **Every call is guarded:** a panic is caught, told to the host as the call's failure, and answered PANICKED. None unwinds into the host.
- **The description's names** must be exactly the manifest's `provides`, or the loader refuses the extension.
- **The safe node trait,** with its parameters' schema and `run_in_memory`, comes in P2.02c.

The sample is [`ext-hello`](../../extensions/samples/rust/ext-hello/README.md).
