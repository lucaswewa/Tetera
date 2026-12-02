//! Frames and images on the GPU across the boundary (P2.03c, ADR-0027): a step the pipeline
//! runs on the GPU is lent its frames and images there, by their device addresses and pitches,
//! and its outputs are made there, as the pipeline's own device values, so nothing is copied
//! to the host.
//!
//! The pipeline's device values are packed: a row's pitch is its samples' bytes. They are
//! made with the backend the pipeline runs on, which shares its context and its stream with
//! the GPU lent to extensions, so a kernel an extension launches is ordered with the stock
//! nodes' work.

use crate::nodes::{pattern, tile};
use tetera_compute::CudaBackend;
use tetera_compute::imaging::MosaicLayout;
use tetera_ext_sdk::abi::{Kind, Value as Lent};
use tetera_ext_sdk::owned::samples_of;
use tetera_imaging::{DeviceImage, DeviceMosaic};
use tetera_pipeline::Value;
use tetera_pipeline::port::OnDevice;

/// `value`, a frame or an image on the GPU, lent as ABI 1's: its format, its device address and
/// its pitch. `None` for a value on the host.
pub(crate) fn lend(gpu: &CudaBackend, value: &Value) -> Option<Lent> {
    let (kind, width, height, channels, size, address) = match value {
        Value::DeviceRaw(m) => {
            let l = m.layout();
            let lent = Lent {
                bayer: tile(l.pattern),
                bits: u32::from(l.significant_bits),
                ..packed(
                    Kind::DEVICE_RAW,
                    l.width,
                    l.height,
                    1,
                    2,
                    gpu.address(m.buffer()),
                )
            };
            return Some(lent);
        }
        Value::DeviceU8(i) => (
            Kind::DEVICE_U8,
            i.width(),
            i.height(),
            i.channels(),
            1,
            gpu.address(i.buffer()),
        ),
        Value::DeviceU16(i) => (
            Kind::DEVICE_U16,
            i.width(),
            i.height(),
            i.channels(),
            2,
            gpu.address(i.buffer()),
        ),
        Value::DeviceF32(i) => (
            Kind::DEVICE_F32,
            i.width(),
            i.height(),
            i.channels(),
            4,
            gpu.address(i.buffer()),
        ),
        _ => return None,
    };
    Some(packed(
        kind,
        width,
        height,
        u32::from(channels),
        size,
        address,
    ))
}

/// A packed frame or image of `kind` at `address`: its pitch a row's bytes.
fn packed(kind: Kind, width: u32, height: u32, channels: u32, size: usize, address: u64) -> Lent {
    let pitch = width as usize * channels as usize * size;
    Lent {
        kind,
        channels,
        width,
        height,
        stride: pitch,
        data: address as *mut u8,
        len: pitch * height as usize,
        ..Lent::NONE
    }
}

/// A frame or an image on `gpu`, zeroed, made as `spec`, a device kind, asks: the pipeline's
/// value, and it lent as ABI 1's for the extension's kernels to write. Or why not, as for an
/// output on the host.
pub(crate) fn make(gpu: &CudaBackend, spec: &Lent) -> Result<(Value, Lent), String> {
    samples_of(spec)?;
    let (width, height) = (spec.width, spec.height);
    let failed = |e: tetera_core::Error| e.message().to_owned();
    let channels = u8::try_from(spec.channels).map_err(|_| "too many channels".to_owned())?;
    let made = match spec.kind {
        Kind::DEVICE_RAW => {
            let layout = MosaicLayout {
                width,
                height,
                pattern: pattern(spec.bayer).map_err(failed)?,
                significant_bits: u8::try_from(spec.bits)
                    .map_err(|_| "too many bits".to_owned())?,
            };
            Value::DeviceRaw(OnDevice::new(
                DeviceMosaic::zeros(gpu, layout).map_err(failed)?,
            ))
        }
        Kind::DEVICE_U8 => Value::DeviceU8(OnDevice::new(
            DeviceImage::zeros(gpu, width, height, channels).map_err(failed)?,
        )),
        Kind::DEVICE_U16 => Value::DeviceU16(OnDevice::new(
            DeviceImage::zeros(gpu, width, height, channels).map_err(failed)?,
        )),
        Kind::DEVICE_F32 => Value::DeviceF32(OnDevice::new(
            DeviceImage::zeros(gpu, width, height, channels).map_err(failed)?,
        )),
        Kind(other) => return Err(format!("its kind is {other}, no frame or image on the GPU")),
    };
    let lent = lend(gpu, &made).expect("a value made on the GPU is lent from there");
    Ok((made, lent))
}
