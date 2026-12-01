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

## Writing a node

```rust
#![forbid(unsafe_code)]

use schemars::JsonSchema;
use serde::Deserialize;
use tetera_ext_sdk::{Host, Input, Node, NodeDescriptor, Outputs, Port, PortType, Step};

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct Params {
    /// The samples' largest value.
    maximum: Option<f64>,
}

struct Invert;

impl Node for Invert {
    type Params = Params;

    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor::new("samples.invert", "Each sample inverted.")
            .input(Port::new("image", PortType::ANY_IMAGE, "The image."))
            .output(Port::new("image", PortType::ANY_IMAGE, "Inverted.").follows("image"))
    }

    fn prepare(&self, params: Params) -> Result<Box<dyn Step>, String> {
        Ok(Box::new(Inverting))
    }
}

struct Inverting;

impl Step for Inverting {
    fn run(&mut self, host: &Host<'_>, inputs: &[Input<'_>], outputs: &mut Outputs<'_>) -> Result<(), String> {
        // Read the input's rows, ask for an output of its size, and write its rows.
        Ok(())
    }
}

tetera_ext_sdk::export!(nodes: [Invert]);
```

- **The crate** is a `cdylib`, built with `panic = "unwind"`, the default, under `#![forbid(unsafe_code)]`. The glue's unsafe code is the SDK's.
- **`Node`:**
  - its descriptor: an id, a version, ports and a summary, in the pipeline's JSON;
  - its parameters' type, read from the recipe's JSON through serde. An unknown or missing field is the prepare's error, naming it. Its JSON Schema, from `schemars`, describes the parameters to the catalogue and, in M4, to forms;
  - its steps, from the parameters.
- **`export!(nodes: [A, B])`** makes the extension: its description from the nodes' descriptors, each with its parameters' schema, CPU as its backend (the GPU comes in P2.03b), and not fusable.
- **A step** may keep state between runs. The host runs it from one thread at a time, and drops it once.
- **Inputs** (`values`) are lent for the call, and read through checked views:
  - each kind, its sizes, its stride and its samples are checked before the step sees them;
  - an image gives its rows, and a mosaic its tile, bits and sites.
- **Outputs** are asked of the host by index: `u8`, `u16`, `f32`, `raw`, `scalar` and `table`.
  - The host makes each buffer, once, of the size asked, and keeps it.
  - A second ask for an index, a size ABI 1 doesn't have, or a gap in a run's outputs is the step's error.
- **Every call is guarded:** a panic is caught, told to the host as the call's failure, and answered PANICKED.
- **The SDK checks the host's version:** a host of another ABI is refused, and nothing of its table but its version is read.
- **The description's names** must be exactly the manifest's `provides`, or the loader refuses the extension.
- **An extension of one's own,** not of nodes, implements `Extension` (`describe` and `prepare`) and is exported with `export!(e)`, as `ext-hello` is.

## Testing a node without Tetera

```rust
use tetera_ext_sdk::{Data, run_in_memory};

let inverted = run_in_memory(&Invert, Params { maximum: None }, &[Data::U8 { width: 1, height: 1, channels: 1, samples: vec![10] }])?;
```

`run_in_memory` prepares a node and runs it once, and `prepare_in_memory` gives its step to run as often as a test likes, with what it logged. The step is called directly, but on an in-memory host with Tetera's host's rules: inputs lent and read through the same views; outputs each made once, their sizes checked; gaps refused; failures and panics given as Tetera would give them. `Data`, the host's values, is the SDK's, so an extension's tests need no Tetera.

The samples are [`ext-invert`](../../extensions/samples/rust/ext-invert/README.md), a node, and [`ext-hello`](../../extensions/samples/rust/ext-hello/README.md), an extension of its own.
