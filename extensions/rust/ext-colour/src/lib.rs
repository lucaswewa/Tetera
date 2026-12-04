//! `ext-colour`, Tetera's colour spaces (P3.01): the first of Tetera's own extensions, built
//! only on the public SDK, as anyone's would be (D12). Three nodes:
//!
//! - `colour.lab`: an RGB picture in CIELAB, under sRGB's D65 white;
//! - `colour.delta_e`: the colour difference between two CIELAB pictures, pixel by pixel;
//! - `colour.delta_e_to`: the colour difference between a CIELAB picture and one colour.
//!
//! Differences are by ΔE*ab (CIE 1976) or by CIEDE2000 (Sharma, Wu and Dalal, 2005). The maths
//! is in [`maths`]. On the GPU, the extension's own kernels, `kernels/colour.cu`, do the same
//! in `f32`, loaded through the host's table: the extension links no CUDA. Built without
//! `nvcc`, the nodes run on the CPU alone.

#![forbid(unsafe_code)]

mod gpu;
pub mod maths;

use schemars::JsonSchema;
use serde::Deserialize;
use tetera_ext_sdk::{
    Host, Image, Input, Node, NodeDescriptor, Outputs, Port, PortType, Sample, Step,
};

/// Any RGB picture.
const RGB: PortType = PortType::Image {
    channels: Some(3),
    sample: None,
};

/// A CIELAB picture: L*, a* and b* as floats.
const LAB: PortType = PortType::Image {
    channels: Some(3),
    sample: Some(Sample::F32),
};

/// A grey picture of floats.
const GREY: PortType = PortType::Image {
    channels: Some(1),
    sample: Some(Sample::F32),
};

/// How a picture's values stand for light.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Encoding {
    /// Through sRGB's curve, as the stock colour node gives them, and as screens show them.
    #[default]
    Srgb,
    /// In proportion to the light, as the camera's raw values are.
    Linear,
}

/// `colour.lab`'s parameters.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LabParams {
    /// How the picture's values stand for light: `srgb` (the default) or `linear`.
    #[serde(default)]
    pub encoding: Encoding,
    /// The value of white: by default the samples' largest, 255 for 8 bits and 65535 for 16,
    /// and 1 for floats. A 12-bit picture in 16 bits takes 4095.
    #[serde(default)]
    pub white: Option<f64>,
}

/// A colour-difference formula.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Formula {
    /// ΔE*ab, the straight distance in CIELAB (CIE 1976).
    Cie76,
    /// CIEDE2000, closer to what people see (Sharma, Wu and Dalal, 2005).
    #[default]
    Ciede2000,
}

/// `colour.delta_e`'s parameters.
#[derive(Debug, Clone, Copy, Default, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeltaParams {
    /// The formula: `ciede2000` (the default) or `cie76`.
    #[serde(default)]
    pub formula: Formula,
}

/// `colour.delta_e_to`'s parameters.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DeltaToParams {
    /// The formula: `ciede2000` (the default) or `cie76`.
    #[serde(default)]
    pub formula: Formula,
    /// The colour to compare with: L*, a* and b*.
    pub colour: [f64; 3],
}

/// `colour.lab`.
pub struct Lab;

impl Node for Lab {
    type Params = LabParams;

    fn descriptor(&self) -> NodeDescriptor {
        gpu::when_built(
            NodeDescriptor::new(
                "colour.lab",
                "An RGB picture in CIELAB, under D65: lightness L* from 0 to 100, and a* and b*.",
            )
            .input(Port::new(
                "image",
                RGB,
                "An RGB picture, in 8 bits, 16 bits or floats.",
            ))
            .output(Port::new("image", LAB, "L*, a* and b*, as floats.")),
        )
    }

    fn prepare(&self, params: LabParams) -> Result<Box<dyn Step>, String> {
        if params.white.is_some_and(|w| !w.is_finite() || w <= 0.0) {
            return Err(format!(
                "its white must be a positive number, not {:?}",
                params.white
            ));
        }
        Ok(Box::new(ToLab {
            params,
            kernels: None,
        }))
    }
}

/// `colour.lab`'s step.
struct ToLab {
    params: LabParams,
    kernels: Option<gpu::Kernels>,
}

impl Step for ToLab {
    fn run(
        &mut self,
        host: &Host<'_>,
        inputs: &[Input<'_>],
        outputs: &mut Outputs<'_>,
    ) -> Result<(), String> {
        let [input] = inputs else {
            return Err(format!("it takes one input, not {}", inputs.len()));
        };
        let LabParams { encoding, white } = self.params;
        match input {
            Input::U8(image) => to_lab(image, white.unwrap_or(255.0), encoding, outputs),
            Input::U16(image) => to_lab(image, white.unwrap_or(65_535.0), encoding, outputs),
            Input::F32(image) => to_lab(image, white.unwrap_or(1.0), encoding, outputs),
            Input::DeviceValue(image) => {
                let kernels = gpu::kernels(&mut self.kernels, host)?;
                gpu::lab(host, kernels, image, encoding, white, outputs)
            }
            _ => Err("it takes an RGB picture, and its input isn't one".into()),
        }
    }
}

/// `image` in CIELAB into output 0, its values over `white` and decoded by `encoding`.
fn to_lab<T: Copy + Into<f64>>(
    image: &Image<'_, T>,
    white: f64,
    encoding: Encoding,
    outputs: &mut Outputs<'_>,
) -> Result<(), String> {
    if image.channels() != 3 {
        return Err(format!(
            "it takes an RGB picture, not one of {} channels",
            image.channels()
        ));
    }
    let mut out = outputs.f32(0, image.width(), image.height(), 3)?;
    for y in 0..image.height() {
        let (pixels, _) = out.row_mut(y).as_chunks_mut::<3>();
        for (to, from) in pixels.iter_mut().zip(image.row(y).as_chunks::<3>().0) {
            let rgb = [0, 1, 2].map(|k| {
                let v = from[k].into() / white;
                match encoding {
                    Encoding::Srgb => maths::decode(v),
                    Encoding::Linear => v,
                }
            });
            let lab = maths::lab(maths::xyz(rgb));
            for (t, l) in to.iter_mut().zip(lab) {
                *t = l as f32;
            }
        }
    }
    Ok(())
}

/// `colour.delta_e`.
pub struct DeltaE;

impl Node for DeltaE {
    type Params = DeltaParams;

    fn descriptor(&self) -> NodeDescriptor {
        gpu::when_built(
            NodeDescriptor::new(
                "colour.delta_e",
                "The colour difference between two CIELAB pictures of one size, pixel by pixel.",
            )
            .input(Port::new("image", LAB, "One CIELAB picture."))
            .input(Port::new("other", LAB, "The other, of the same size."))
            .output(Port::new(
                "image",
                GREY,
                "Each pixel's difference: about 1 is just seen side by side.",
            )),
        )
    }

    fn prepare(&self, params: DeltaParams) -> Result<Box<dyn Step>, String> {
        Ok(Box::new(Differ {
            formula: params.formula,
            colour: None,
            kernels: None,
        }))
    }
}

/// `colour.delta_e_to`.
pub struct DeltaETo;

impl Node for DeltaETo {
    type Params = DeltaToParams;

    fn descriptor(&self) -> NodeDescriptor {
        gpu::when_built(
            NodeDescriptor::new(
                "colour.delta_e_to",
                "The colour difference between a CIELAB picture and one colour, pixel by pixel.",
            )
            .input(Port::new("image", LAB, "A CIELAB picture."))
            .output(Port::new(
                "image",
                GREY,
                "Each pixel's difference from the colour: about 1 is just seen side by side.",
            )),
        )
    }

    fn prepare(&self, params: DeltaToParams) -> Result<Box<dyn Step>, String> {
        if !params.colour.iter().all(|v| v.is_finite()) {
            return Err(format!(
                "its colour must be three numbers, not {:?}",
                params.colour
            ));
        }
        Ok(Box::new(Differ {
            formula: params.formula,
            colour: Some(params.colour),
            kernels: None,
        }))
    }
}

/// `colour.delta_e`'s and `colour.delta_e_to`'s step: from the first input to the second, or to
/// `colour`.
struct Differ {
    formula: Formula,
    colour: Option<[f64; 3]>,
    kernels: Option<gpu::Kernels>,
}

impl Step for Differ {
    fn run(
        &mut self,
        host: &Host<'_>,
        inputs: &[Input<'_>],
        outputs: &mut Outputs<'_>,
    ) -> Result<(), String> {
        let wanted = if self.colour.is_some() { 1 } else { 2 };
        if inputs.len() != wanted {
            return Err(format!("it takes {wanted} inputs, not {}", inputs.len()));
        }
        let difference = match self.formula {
            Formula::Cie76 => maths::delta_e76,
            Formula::Ciede2000 => maths::delta_e00,
        };
        match (&inputs[0], inputs.get(1), self.colour) {
            (Input::F32(image), None, Some(colour)) => {
                same_size(image, image)?;
                differ(image, |_, _| colour, difference, outputs)
            }
            (Input::F32(image), Some(Input::F32(other)), None) => {
                same_size(image, other)?;
                differ(image, |x, y| pixel(other, x, y), difference, outputs)
            }
            (Input::DeviceValue(image), None, Some(colour)) => {
                let kernels = gpu::kernels(&mut self.kernels, host)?;
                gpu::delta_e(host, kernels, image, None, colour, self.formula, outputs)
            }
            (Input::DeviceValue(image), Some(Input::DeviceValue(other)), None) => {
                let kernels = gpu::kernels(&mut self.kernels, host)?;
                let unused = [0.0; 3];
                gpu::delta_e(
                    host,
                    kernels,
                    image,
                    Some(other),
                    unused,
                    self.formula,
                    outputs,
                )
            }
            _ => Err("it takes CIELAB pictures, in floats, and an input isn't one".into()),
        }
    }
}

/// Whether `first` and `second` are CIELAB pictures of one size.
fn same_size(first: &Image<'_, f32>, second: &Image<'_, f32>) -> Result<(), String> {
    for image in [first, second] {
        if image.channels() != 3 {
            return Err(format!(
                "it takes CIELAB pictures, of 3 channels, not {}",
                image.channels()
            ));
        }
    }
    let size = |i: &Image<'_, f32>| (i.width(), i.height());
    if size(first) != size(second) {
        return Err(format!(
            "its pictures are {:?} and {:?}: they must be one size",
            size(first),
            size(second)
        ));
    }
    Ok(())
}

/// Pixel (`x`, `y`) of CIELAB picture `image`.
fn pixel(image: &Image<'_, f32>, x: usize, y: u32) -> [f64; 3] {
    let row = image.row(y);
    [0, 1, 2].map(|k| f64::from(row[3 * x + k]))
}

/// Each pixel's `difference` from `image` to `reference`'s colour at its place, into output 0.
fn differ(
    image: &Image<'_, f32>,
    reference: impl Fn(usize, u32) -> [f64; 3],
    difference: fn([f64; 3], [f64; 3]) -> f64,
    outputs: &mut Outputs<'_>,
) -> Result<(), String> {
    let mut out = outputs.f32(0, image.width(), image.height(), 1)?;
    for y in 0..image.height() {
        let row = out.row_mut(y);
        let (pixels, _) = image.row(y).as_chunks::<3>();
        for (x, (to, from)) in row.iter_mut().zip(pixels).enumerate() {
            let lab = [0, 1, 2].map(|k| f64::from(from[k]));
            *to = difference(lab, reference(x, y)) as f32;
        }
    }
    Ok(())
}

tetera_ext_sdk::export!(nodes: [Lab, DeltaE, DeltaETo]);

#[cfg(test)]
mod tests;
