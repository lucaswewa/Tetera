//! A fixture for the GPU's tests (P2.03b): an extension that runs its own kernel, written in
//! PTX by hand, on its own buffers, through the host's table; and misuses the GPU on purpose.
//! It links no CUDA.
//!
//! - `gpu.add`: a 32-bit float image, each sample plus its parameter `value`, on the GPU. Its
//!   step finds its kernel once and keeps the handle between runs.
//! - `gpu.misuse`: copies its image, after doing on the GPU what its parameter `what` says:
//!   - `big`: a buffer of `bytes`;
//!   - `bad_module`: a module of bytes that are none;
//!   - `no_kernel`: a kernel its module hasn't;
//!   - `wrong_count`: a launch of two arguments, which the SDK refuses;
//!   - `wrong_size`: a launch whose count is 8 bytes, not 4, which the host refuses;
//!   - `leak`: a buffer never freed, which the host frees at the call's end;
//!   - anything else: nothing.

use tetera_ext_sdk::{
    Arg, Description, Extension, Gpu, Host, ImageMut, Input, Item, Kernel, Launch, NodeDescriptor,
    Outputs, Port, PortType, Sample, Step,
};

/// The kernel `add_f32(float* data, unsigned int n, float value)`.
const PTX: &[u8] = include_bytes!("add.ptx");

/// Its nodes.
const NODES: [&str; 2] = ["gpu.add", "gpu.misuse"];

/// An image of 32-bit floats, of any channels.
const FLOATS: PortType = PortType::Image {
    channels: None,
    sample: Some(Sample::F32),
};

/// The extension.
struct Fixture;

impl Extension for Fixture {
    fn describe(&self) -> Description {
        let nodes = NODES
            .iter()
            .map(|&id| {
                let d = NodeDescriptor::new(id, "A fixture's node, on the GPU.")
                    .input(Port::new("image", FLOATS, "A float image."))
                    .output(Port::new("image", FLOATS, "A float image.").follows("image"));
                Item::node(d, serde_json::json!({ "type": "object" }))
            })
            .collect();
        Description {
            nodes,
            ..Description::default()
        }
    }

    fn prepare(&self, node: &str, params: &str) -> Result<Box<dyn Step>, String> {
        let params: serde_json::Value =
            serde_json::from_str(params).map_err(|e| format!("its parameters: {e}"))?;
        match node {
            "gpu.add" => Ok(Box::new(Add {
                value: params["value"].as_f64().unwrap_or(0.0) as f32,
                kernel: None,
            })),
            "gpu.misuse" => Ok(Box::new(Misuse {
                what: params["what"].as_str().unwrap_or_default().to_owned(),
                bytes: params["bytes"].as_u64().unwrap_or(0) as usize,
            })),
            _ => Err(format!("the fixture runs no node `{node}`")),
        }
    }
}

/// `gpu.add`'s step.
struct Add {
    value: f32,
    kernel: Option<Kernel>,
}

/// `gpu.misuse`'s step.
struct Misuse {
    what: String,
    bytes: usize,
}

/// The one float image of `inputs`, its samples in order, its width, height and channels.
fn samples(inputs: &[Input<'_>]) -> Result<(Vec<f32>, [u32; 3]), String> {
    let [Input::F32(image)] = inputs else {
        return Err("one float image in, please".into());
    };
    let samples = image.rows().flatten().copied().collect();
    Ok((samples, [image.width(), image.height(), image.channels()]))
}

/// `samples` written to output 0, an image of `shape`.
fn write(outputs: &mut Outputs<'_>, samples: &[f32], [w, h, c]: [u32; 3]) -> Result<(), String> {
    let mut out: ImageMut<'_, f32> = outputs.f32(0, w, h, c)?;
    let row = (w * c) as usize;
    for (y, chunk) in (0..).zip(samples.chunks(row.max(1))) {
        out.row_mut(y).copy_from_slice(chunk);
    }
    Ok(())
}

/// The kernel, found in the fixture's module.
fn kernel(gpu: &Gpu<'_>) -> Result<Kernel, String> {
    gpu.kernel(gpu.module(PTX)?, "add_f32")
}

impl Step for Add {
    fn run(
        &mut self,
        host: &Host<'_>,
        inputs: &[Input<'_>],
        outputs: &mut Outputs<'_>,
    ) -> Result<(), String> {
        let (mut samples, shape) = samples(inputs)?;
        let gpu = host.gpu();
        let kernel = match self.kernel {
            Some(kernel) => kernel,
            None => *self.kernel.insert(kernel(&gpu)?),
        };
        let buffer = gpu.upload(&samples)?;
        let n = u32::try_from(samples.len()).map_err(|_| "too many samples")?;
        let args = [
            Arg::buffer(&buffer),
            Arg::value(&n),
            Arg::value(&self.value),
        ];
        gpu.launch(kernel, Launch::linear(n, 256), &args)?;
        buffer.download(0, &mut samples)?;
        write(outputs, &samples, shape)
    }
}

impl Step for Misuse {
    fn run(
        &mut self,
        host: &Host<'_>,
        inputs: &[Input<'_>],
        outputs: &mut Outputs<'_>,
    ) -> Result<(), String> {
        let (samples, shape) = samples(inputs)?;
        let gpu = host.gpu();
        let n = 4_u32;
        match self.what.as_str() {
            "big" => drop(gpu.alloc(self.bytes)?),
            "bad_module" => drop(gpu.module(b"\x7fELF, but not a module")?),
            "no_kernel" => drop(gpu.kernel(gpu.module(PTX)?, "sub_f32")?),
            "wrong_count" => {
                let buffer = gpu.alloc(16)?;
                let args = [Arg::buffer(&buffer), Arg::value(&n)];
                gpu.launch(kernel(&gpu)?, Launch::linear(n, 32), &args)?;
            }
            "wrong_size" => {
                let buffer = gpu.alloc(16)?;
                let wide = u64::from(n);
                let args = [
                    Arg::buffer(&buffer),
                    Arg::value(&wide),
                    Arg::value(&1.0_f32),
                ];
                gpu.launch(kernel(&gpu)?, Launch::linear(n, 32), &args)?;
            }
            "leak" => std::mem::forget(gpu.alloc(self.bytes.max(1))?),
            _ => {}
        }
        write(outputs, &samples, shape)
    }
}

tetera_ext_sdk::export!(Fixture);
