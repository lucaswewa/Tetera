//! `ext-invert`, a sample Rust extension of Tetera (P2.02c, ADR-0026): one node,
//! `samples.invert`, which inverts an image's samples: the largest value less each sample.
//! It is written in safe Rust against the SDK's `Node`, and exported with `export!`.
//!
//! On the GPU (P2.03c, ADR-0027), its kernel, `kernels/invert.cu` compiled by its `build.rs`
//! with nvcc, inverts the image where it is, through the host's table: the extension links no
//! CUDA. Built without nvcc, the node runs on the CPU alone.

#![forbid(unsafe_code)]

use schemars::JsonSchema;
use serde::Deserialize;
use tetera_ext_sdk::abi::Kind;
use tetera_ext_sdk::{
    Arg, DeviceValue, Host, Image, ImageMut, Input, Kernel, Launch, Node, NodeDescriptor, Outputs,
    Port, PortType, Step,
};

mod kernels {
    include!(concat!(env!("OUT_DIR"), "/kernels.rs"));
}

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
        let d = NodeDescriptor::new(
            "samples.invert",
            "Each sample inverted: the largest value less the sample.",
        )
        .input(Port::new(
            "image",
            PortType::ANY_IMAGE,
            "The image to invert.",
        ))
        .output(Port::new("image", PortType::ANY_IMAGE, "The image, inverted.").follows("image"));
        if kernels::INVERT.is_some() {
            d.on_gpu()
        } else {
            d
        }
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
            kernels: None,
        }))
    }
}

/// `samples.invert`'s step.
struct Inverting {
    maximum: Option<f64>,
    /// Its kernels, found on its first run on the GPU, and kept.
    kernels: Option<Kernels>,
}

/// The kernels, one to each sample type.
#[derive(Debug, Clone, Copy)]
struct Kernels {
    u8: Kernel,
    u16: Kernel,
    f32: Kernel,
}

/// A block's threads: 32 samples of 8 rows.
const BLOCK: [u32; 3] = [32, 8, 1];

impl Inverting {
    /// Its kernels: loaded from the fat binary through `host`, the first time.
    fn kernels(&mut self, host: &Host<'_>) -> Result<Kernels, String> {
        if let Some(kernels) = self.kernels {
            return Ok(kernels);
        }
        let image = kernels::INVERT.ok_or("it was built without its kernel")?;
        let gpu = host.gpu();
        let module = gpu.module(image)?;
        let kernels = Kernels {
            u8: gpu.kernel(module, "invert_u8")?,
            u16: gpu.kernel(module, "invert_u16")?,
            f32: gpu.kernel(module, "invert_f32")?,
        };
        self.kernels = Some(kernels);
        Ok(kernels)
    }

    /// `image`, on the GPU, inverted there into output 0.
    fn on_gpu(
        &mut self,
        host: &Host<'_>,
        image: &DeviceValue<'_>,
        outputs: &mut Outputs<'_>,
    ) -> Result<(), String> {
        let kernels = self.kernels(host)?;
        let format = image.format();
        let (kernel, whole, float) = match format.kind {
            Kind::U8 => (kernels.u8, self.whole(255.0)? as u32, 0.0),
            Kind::U16 => (kernels.u16, self.whole(65_535.0)? as u32, 0.0),
            Kind::F32 => (kernels.f32, 0, self.maximum.unwrap_or(1.0) as f32),
            _ => return Err("it inverts images, and its input is a mosaic".into()),
        };
        let out = outputs.device(0, format)?;
        let (in_pitch, out_pitch) = (image.pitch() as u64, out.pitch() as u64);
        let (row, height) = (format.width * format.channels, format.height);
        let maximum = if format.kind == Kind::F32 {
            Arg::value(&float)
        } else {
            Arg::value(&whole)
        };
        let args = [
            image.arg(),
            Arg::value(&in_pitch),
            out.arg(),
            Arg::value(&out_pitch),
            Arg::value(&row),
            Arg::value(&height),
            maximum,
        ];
        let grid = [row.div_ceil(BLOCK[0]), height.div_ceil(BLOCK[1]), 1];
        host.gpu().launch(kernel, Launch::new(grid, BLOCK), &args)
    }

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
        host: &Host<'_>,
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
            Input::DeviceValue(image) => self.on_gpu(host, image, outputs)?,
            _ => return Err("it inverts images, and its input isn't one".into()),
        }
        Ok(())
    }
}

tetera_ext_sdk::export!(nodes: [Invert]);

#[cfg(test)]
mod tests;
