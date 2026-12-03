//! `{crate}`, an extension of Tetera: one node, `{node}`.

#![forbid(unsafe_code)]

use schemars::JsonSchema;
use serde::Deserialize;
use tetera_ext_sdk::{Host, Input, Node, NodeDescriptor, Outputs, Port, PortType, Step};

/// `{node}`'s parameters. Their names, defaults and comments are what its users see.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields, default)]
pub struct Params {
    /// What each sample is multiplied by.
    pub gain: f64,
}

impl Default for Params {
    fn default() -> Self {
        Self { gain: 2.0 }
    }
}

/// The node.
pub struct Gain;

impl Node for Gain {
    type Params = Params;

    fn descriptor(&self) -> NodeDescriptor {
        let image = PortType::ANY_IMAGE;
        NodeDescriptor::new("{node}", "Multiplies each sample of an image by a gain.")
            .input(Port::new("image", image, "An image of 8-bit samples."))
            .output(Port::new("image", image, "The image, multiplied.").follows("image"))
    }

    /// Checks the parameters, once, before any image comes.
    fn prepare(&self, params: Params) -> Result<Box<dyn Step>, String> {
        if !params.gain.is_finite() || params.gain < 0.0 {
            return Err(format!("its gain is 0 or more, not {}", params.gain));
        }
        Ok(Box::new(params))
    }
}

impl Step for Params {
    /// Runs on one image.
    fn run(
        &mut self,
        _host: &Host<'_>,
        inputs: &[Input<'_>],
        outputs: &mut Outputs<'_>,
    ) -> Result<(), String> {
        let [Input::U8(image)] = inputs else {
            return Err("it takes one image of 8-bit samples".into());
        };
        let mut out = outputs.u8(0, image.width(), image.height(), image.channels())?;
        for (y, row) in (0..).zip(image.rows()) {
            for (to, &from) in out.row_mut(y).iter_mut().zip(row) {
                // Too large a number becomes 255.
                *to = (f64::from(from) * self.gain).round() as u8;
            }
        }
        Ok(())
    }
}

tetera_ext_sdk::export!(nodes: [Gain]);

#[cfg(test)]
mod tests;
