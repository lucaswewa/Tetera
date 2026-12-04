//! The nodes on the GPU: `kernels/colour.cu`, built into the library by `build.rs` when `nvcc`
//! is there, loaded through the host's table the first time a node runs on the GPU, and
//! launched one thread a pixel.

use crate::{Encoding, Formula};
use tetera_ext_sdk::abi::Kind;
use tetera_ext_sdk::{Arg, DeviceValue, Format, Host, Kernel, Launch, NodeDescriptor, Outputs};

mod built {
    include!(concat!(env!("OUT_DIR"), "/kernels.rs"));
}

/// `descriptor`, on the GPU too when the kernels were built.
pub fn when_built(descriptor: NodeDescriptor) -> NodeDescriptor {
    if built::COLOUR.is_some() {
        descriptor.on_gpu()
    } else {
        descriptor
    }
}

/// The kernels.
#[derive(Debug, Clone, Copy)]
pub struct Kernels {
    lab_u8: Kernel,
    lab_u16: Kernel,
    lab_f32: Kernel,
    delta_e: Kernel,
}

/// A block's threads: 16 × 16 pixels.
const BLOCK: [u32; 3] = [16, 16, 1];

/// The blocks that cover a picture of `format`'s size.
fn grid(format: &Format) -> [u32; 3] {
    [
        format.width.div_ceil(BLOCK[0]),
        format.height.div_ceil(BLOCK[1]),
        1,
    ]
}

/// The kernels: those in `kept`, or else loaded through `host`, and kept.
pub fn kernels(kept: &mut Option<Kernels>, host: &Host<'_>) -> Result<Kernels, String> {
    if let Some(kernels) = *kept {
        return Ok(kernels);
    }
    let image = built::COLOUR.ok_or("it was built without its kernels")?;
    let gpu = host.gpu();
    let module = gpu.module(image)?;
    let kernels = Kernels {
        lab_u8: gpu.kernel(module, "lab_u8")?,
        lab_u16: gpu.kernel(module, "lab_u16")?,
        lab_f32: gpu.kernel(module, "lab_f32")?,
        delta_e: gpu.kernel(module, "delta_e")?,
    };
    *kept = Some(kernels);
    Ok(kernels)
}

/// RGB picture `image`, on the GPU, in CIELAB there, into output 0.
pub fn lab(
    host: &Host<'_>,
    kernels: Kernels,
    image: &DeviceValue<'_>,
    encoding: Encoding,
    white: Option<f64>,
    outputs: &mut Outputs<'_>,
) -> Result<(), String> {
    let format = image.format();
    if format.channels != 3 {
        return Err(format!(
            "it takes an RGB picture, not one of {} channels",
            format.channels
        ));
    }
    let (kernel, largest) = match format.kind {
        Kind::U8 => (kernels.lab_u8, 255.0),
        Kind::U16 => (kernels.lab_u16, 65_535.0),
        Kind::F32 => (kernels.lab_f32, 1.0),
        _ => return Err("it takes an RGB picture, and its input is a mosaic".into()),
    };
    let out = outputs.device(
        0,
        Format {
            kind: Kind::F32,
            ..format
        },
    )?;
    let (in_pitch, out_pitch) = (image.pitch() as u64, out.pitch() as u64);
    let encoded = u32::from(encoding == Encoding::Srgb);
    let scale = (1.0 / white.unwrap_or(largest)) as f32;
    let args = [
        image.arg(),
        Arg::value(&in_pitch),
        out.arg(),
        Arg::value(&out_pitch),
        Arg::value(&format.width),
        Arg::value(&format.height),
        Arg::value(&encoded),
        Arg::value(&scale),
    ];
    host.gpu()
        .launch(kernel, Launch::new(grid(&format), BLOCK), &args)
}

/// Each pixel's difference from CIELAB picture `image` to `other`, or, with none, to `colour`,
/// by `formula`, on the GPU, into output 0.
pub fn delta_e(
    host: &Host<'_>,
    kernels: Kernels,
    image: &DeviceValue<'_>,
    other: Option<&DeviceValue<'_>>,
    colour: [f64; 3],
    formula: Formula,
    outputs: &mut Outputs<'_>,
) -> Result<(), String> {
    let format = image.format();
    for f in [Some(format), other.map(DeviceValue::format)]
        .into_iter()
        .flatten()
    {
        if f.kind != Kind::F32 || f.channels != 3 {
            return Err("it takes CIELAB pictures, in floats".into());
        }
    }
    if let Some(other) = other {
        let (a, b) = (format, other.format());
        if (a.width, a.height) != (b.width, b.height) {
            return Err(format!(
                "its pictures are ({}, {}) and ({}, {}): they must be one size",
                a.width, a.height, b.width, b.height
            ));
        }
    }
    let out = outputs.device(
        0,
        Format {
            channels: 1,
            ..format
        },
    )?;
    let no_picture = 0_u64;
    let (other_arg, other_pitch) = match other {
        Some(other) => (other.arg(), other.pitch() as u64),
        None => (Arg::value(&no_picture), 0),
    };
    let (in_pitch, out_pitch) = (image.pitch() as u64, out.pitch() as u64);
    let which = u32::from(formula == Formula::Ciede2000);
    let [l, a, b] = colour.map(|v| v as f32);
    let args = [
        image.arg(),
        Arg::value(&in_pitch),
        other_arg,
        Arg::value(&other_pitch),
        out.arg(),
        Arg::value(&out_pitch),
        Arg::value(&format.width),
        Arg::value(&format.height),
        Arg::value(&which),
        Arg::value(&l),
        Arg::value(&a),
        Arg::value(&b),
    ];
    host.gpu()
        .launch(kernels.delta_e, Launch::new(grid(&format), BLOCK), &args)
}
