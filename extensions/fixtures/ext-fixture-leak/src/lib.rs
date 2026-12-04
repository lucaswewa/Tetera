//! `ext-fixture-leak`, which `cargo xtask soak --leak-node` must fail on (P2.08b): its node,
//! `fixture.leak`, gives its image as it is, and loses 144 KiB each time.

#![forbid(unsafe_code)]

use schemars::JsonSchema;
use serde::Deserialize;
use tetera_ext_sdk::{Host, Input, Node, NodeDescriptor, Outputs, Port, PortType, Step};

/// What a run leaks: at the soak's live rate, some 8 frames a second, about a mebibyte a second.
const LEAKED: usize = 144 << 10;

// Enough for the soak to see within its five minutes.
const _: () = assert!(LEAKED >= 128 << 10, "the soak needs a leak it can see");

/// `fixture.leak` has no parameters.
#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Params {}

/// The node.
pub struct Leak;

impl Node for Leak {
    type Params = Params;

    fn descriptor(&self) -> NodeDescriptor {
        let image = PortType::ANY_IMAGE;
        NodeDescriptor::new("fixture.leak", "Gives its image as it is, and leaks.")
            .input(Port::new("image", image, "An image of 8-bit samples."))
            .output(Port::new("image", image, "The image.").follows("image"))
    }

    fn prepare(&self, params: Params) -> Result<Box<dyn Step>, String> {
        Ok(Box::new(params))
    }
}

impl Step for Params {
    fn run(
        &mut self,
        _host: &Host<'_>,
        inputs: &[Input<'_>],
        outputs: &mut Outputs<'_>,
    ) -> Result<(), String> {
        let [Input::U8(image)] = inputs else {
            return Err("it takes one image of 8-bit samples".into());
        };
        // Written, so that it takes memory and not only addresses; and looked at, or the compiler
        // removes it.
        std::hint::black_box(Box::leak(vec![1_u8; LEAKED].into_boxed_slice()));
        let mut out = outputs.u8(0, image.width(), image.height(), image.channels())?;
        for (y, row) in (0..).zip(image.rows()) {
            out.row_mut(y).copy_from_slice(row);
        }
        Ok(())
    }
}

tetera_ext_sdk::export!(nodes: [Leak]);

#[cfg(test)]
mod tests;
