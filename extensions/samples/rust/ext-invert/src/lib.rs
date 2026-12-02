//! `ext-invert`, a sample Rust extension of Tetera (P2.02c, ADR-0026): one node,
//! `samples.invert`, which inverts an image's samples: the largest value less each sample.
//! It is written in safe Rust against the SDK's `Node`, and exported with `export!`.

#![forbid(unsafe_code)]

use schemars::JsonSchema;
use serde::Deserialize;
use tetera_ext_sdk::{
    Host, Image, ImageMut, Input, Node, NodeDescriptor, Outputs, Port, PortType, Step,
};

/// `samples.invert`'s parameters.
#[derive(Debug, Clone, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Params {
    /// The samples' largest value: by default the type's, 255 for `u8`, 65535 for `u16`, and 1
    /// for `f32`. A 12-bit image in `u16` takes 4095.
    #[serde(default)]
    pub maximum: Option<f64>,
}

/// The node.
pub struct Invert;

impl Node for Invert {
    type Params = Params;

    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor::new(
            "samples.invert",
            "Each sample inverted: the largest value less the sample.",
        )
        .input(Port::new(
            "image",
            PortType::ANY_IMAGE,
            "The image to invert.",
        ))
        .output(Port::new("image", PortType::ANY_IMAGE, "The image, inverted.").follows("image"))
    }

    fn prepare(&self, params: Params) -> Result<Box<dyn Step>, String> {
        if params.maximum.is_some_and(|m| !m.is_finite() || m <= 0.0) {
            return Err(format!(
                "its maximum must be a positive number, not {:?}",
                params.maximum
            ));
        }
        Ok(Box::new(Inverting {
            maximum: params.maximum,
        }))
    }
}

/// `samples.invert`'s step.
struct Inverting {
    maximum: Option<f64>,
}

impl Inverting {
    /// The maximum for samples of a type whose largest is `largest`: a whole number no larger.
    fn whole(&self, largest: f64) -> Result<f64, String> {
        let maximum = self.maximum.unwrap_or(largest);
        if maximum > largest || maximum.fract() != 0.0 {
            return Err(format!(
                "its maximum, {maximum}, isn't a whole number up to {largest}"
            ));
        }
        Ok(maximum)
    }
}

/// Writes `invert` of each of `image`'s samples into `out`, row by row.
fn each<T: Copy>(image: &Image<'_, T>, mut out: ImageMut<'_, T>, invert: impl Fn(T) -> T) {
    for y in 0..image.height() {
        for (o, &i) in out.row_mut(y).iter_mut().zip(image.row(y)) {
            *o = invert(i);
        }
    }
}

impl Step for Inverting {
    fn run(
        &mut self,
        _host: &Host<'_>,
        inputs: &[Input<'_>],
        outputs: &mut Outputs<'_>,
    ) -> Result<(), String> {
        let [input] = inputs else {
            return Err(format!("it takes one input, not {}", inputs.len()));
        };
        match input {
            Input::U8(image) => {
                let max = self.whole(255.0)? as u8;
                let out = outputs.u8(0, image.width(), image.height(), image.channels())?;
                each(image, out, |v| max.saturating_sub(v));
            }
            Input::U16(image) => {
                let max = self.whole(65_535.0)? as u16;
                let out = outputs.u16(0, image.width(), image.height(), image.channels())?;
                each(image, out, |v| max.saturating_sub(v));
            }
            Input::F32(image) => {
                let max = self.maximum.unwrap_or(1.0) as f32;
                let out = outputs.f32(0, image.width(), image.height(), image.channels())?;
                each(image, out, |v| max - v);
            }
            _ => return Err("it inverts images, and its input isn't one".into()),
        }
        Ok(())
    }
}

tetera_ext_sdk::export!(nodes: [Invert]);

#[cfg(test)]
mod tests;
