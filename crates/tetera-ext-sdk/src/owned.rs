//! The host's values (ADR-0026): what a step is lent as an input, and what the host makes for
//! its outputs. Tetera's host holds them (`tetera-ext`), and so does the SDK's in-memory host,
//! so that an extension's author can run a node without Tetera (`run_in_memory`, P2.02c).
//!
//! Moved here from `tetera-ext`'s `calls` in P2.02c, unchanged but for being public.

use crate::abi::{self, Kind, Str};
use std::collections::BTreeMap;

/// A value the host owns: lent to a step as an input, or made by one as an output.
#[derive(Debug, Clone, PartialEq)]
pub enum Data {
    /// A raw mosaic: 16-bit sites, `bits` of each significant, its first 2 × 2 tile `bayer`.
    Raw {
        /// Sites in a row.
        width: u32,
        /// Rows.
        height: u32,
        /// Its first tile, one of ABI 1's.
        bayer: u32,
        /// Significant bits, 1 to 16.
        bits: u32,
        /// Its sites, row after row.
        sites: Vec<u16>,
    },
    /// An image of `u8` samples.
    U8 {
        /// Pixels in a row.
        width: u32,
        /// Rows.
        height: u32,
        /// Samples to a pixel: 1, 3 or 4.
        channels: u32,
        /// Its samples, row after row.
        samples: Vec<u8>,
    },
    /// An image of `u16` samples.
    U16 {
        /// Pixels in a row.
        width: u32,
        /// Rows.
        height: u32,
        /// Samples to a pixel.
        channels: u32,
        /// Its samples.
        samples: Vec<u16>,
    },
    /// An image of `f32` samples.
    F32 {
        /// Pixels in a row.
        width: u32,
        /// Rows.
        height: u32,
        /// Samples to a pixel.
        channels: u32,
        /// Its samples.
        samples: Vec<f32>,
    },
    /// One number.
    Scalar(f64),
    /// Named numbers.
    Table(BTreeMap<String, f64>),
}

/// The most outputs a run makes.
pub const MAX_OUTPUTS: usize = 64;

/// The largest output, in bytes: 4 GiB.
pub const MAX_OUTPUT: usize = 4 << 30;

/// The samples an image of `width × height × channels` holds, checked: a size the host can
/// allocate, `channels` among `allowed`.
fn samples(
    width: u32,
    height: u32,
    channels: u32,
    allowed: &[u32],
    size: usize,
) -> Result<usize, String> {
    if width == 0 || height == 0 {
        return Err(format!("it is {width} × {height}"));
    }
    if !allowed.contains(&channels) {
        return Err(format!("it has {channels} channels"));
    }
    let n = (width as usize)
        .checked_mul(height as usize)
        .and_then(|n| n.checked_mul(channels as usize))
        .filter(|n| n.checked_mul(size).is_some_and(|bytes| bytes <= MAX_OUTPUT))
        .ok_or_else(|| {
            format!("{width} × {height} × {channels} is larger than {MAX_OUTPUT} bytes")
        })?;
    Ok(n)
}

/// The samples of the frame or the image `spec` asks for, on the host or the GPU, checked: its
/// size and channels, a mosaic's tile and bits, and no more than [`MAX_OUTPUT`] bytes.
pub fn samples_of(spec: &abi::Value) -> Result<usize, String> {
    let (width, height, channels) = (spec.width, spec.height, spec.channels);
    match spec.kind.on_host() {
        Kind::RAW => {
            mosaic(spec.bayer, spec.bits)?;
            samples(width, height, channels, &[1], 2)
        }
        Kind::U8 => samples(width, height, channels, &[1, 3, 4], 1),
        Kind::U16 => samples(width, height, channels, &[1, 3, 4], 2),
        Kind::F32 => samples(width, height, channels, &[1, 3, 4], 4),
        Kind(other) => Err(format!("its kind is {other}, no frame or image")),
    }
}

/// A mosaic's tile and bits, checked.
pub(crate) fn mosaic(bayer: u32, bits: u32) -> Result<(), String> {
    if bayer > abi::bayer::GBRG {
        return Err(format!("its tile is {bayer}, which ABI 1 has no tile for"));
    }
    if !(1..=16).contains(&bits) {
        return Err(format!("its sites have {bits} significant bits"));
    }
    Ok(())
}

impl Data {
    /// The output a spec asks for, its samples zero: the host's buffer.
    pub fn made(spec: &abi::Value) -> Result<Data, String> {
        let (width, height, channels) = (spec.width, spec.height, spec.channels);
        match spec.kind {
            Kind::RAW => Ok(Data::Raw {
                width,
                height,
                bayer: spec.bayer,
                bits: spec.bits,
                sites: vec![0; samples_of(spec)?],
            }),
            Kind::U8 => Ok(Data::U8 {
                width,
                height,
                channels,
                samples: vec![0; samples_of(spec)?],
            }),
            Kind::U16 => Ok(Data::U16 {
                width,
                height,
                channels,
                samples: vec![0; samples_of(spec)?],
            }),
            Kind::F32 => Ok(Data::F32 {
                width,
                height,
                channels,
                samples: vec![0.0; samples_of(spec)?],
            }),
            Kind::SCALAR => Ok(Data::Scalar(spec.scalar)),
            Kind::TABLE => {
                // SAFETY: the extension lends the spec's text for the call to `output`.
                let text = unsafe { spec.text.as_str() }.ok_or("its table isn't UTF-8")?;
                serde_json::from_str(text)
                    .map(Data::Table)
                    .map_err(|e| format!("its table isn't named numbers: {e}"))
            }
            Kind(other) => Err(format!("its kind is {other}, which ABI 1 doesn't have")),
        }
    }

    /// Where its samples are, to write: an output's buffer, the host's. Null for a scalar or
    /// a table.
    pub fn samples_mut(&mut self) -> *mut u8 {
        match self {
            Data::Raw { sites, .. } => sites.as_mut_ptr().cast(),
            Data::U8 { samples, .. } => samples.as_mut_ptr(),
            Data::U16 { samples, .. } => samples.as_mut_ptr().cast(),
            Data::F32 { samples, .. } => samples.as_mut_ptr().cast(),
            Data::Scalar(_) | Data::Table(_) => std::ptr::null_mut(),
        }
    }

    /// The value to lend for it, read only: its samples where the host keeps them, rows
    /// tight. A table's JSON is kept in `texts`, for the call.
    pub fn lend(&self, texts: &mut Vec<String>) -> Result<abi::Value, String> {
        fn image<T>(
            kind: Kind,
            width: u32,
            height: u32,
            channels: u32,
            samples: &[T],
        ) -> abi::Value {
            let stride = width as usize * channels as usize * size_of::<T>();
            abi::Value {
                kind,
                channels,
                width,
                height,
                stride,
                // Lent read only: ABI 1's inputs are never written.
                data: samples.as_ptr().cast_mut().cast(),
                len: stride * height as usize,
                ..abi::Value::NONE
            }
        }
        let check =
            |n: usize, width, height, channels, allowed: &[u32], size| -> Result<(), String> {
                let wanted = samples(width, height, channels, allowed, size)?;
                if wanted == n {
                    Ok(())
                } else {
                    Err(format!(
                        "it holds {n} samples, not the {wanted} its sizes say"
                    ))
                }
            };
        Ok(match self {
            Data::Raw {
                width,
                height,
                bayer,
                bits,
                sites,
            } => {
                mosaic(*bayer, *bits)?;
                check(sites.len(), *width, *height, 1, &[1], 2)?;
                abi::Value {
                    bayer: *bayer,
                    bits: *bits,
                    ..image(Kind::RAW, *width, *height, 1, sites)
                }
            }
            Data::U8 {
                width,
                height,
                channels,
                samples,
            } => {
                check(samples.len(), *width, *height, *channels, &[1, 3, 4], 1)?;
                image(Kind::U8, *width, *height, *channels, samples)
            }
            Data::U16 {
                width,
                height,
                channels,
                samples,
            } => {
                check(samples.len(), *width, *height, *channels, &[1, 3, 4], 2)?;
                image(Kind::U16, *width, *height, *channels, samples)
            }
            Data::F32 {
                width,
                height,
                channels,
                samples,
            } => {
                check(samples.len(), *width, *height, *channels, &[1, 3, 4], 4)?;
                image(Kind::F32, *width, *height, *channels, samples)
            }
            Data::Scalar(value) => abi::Value {
                kind: Kind::SCALAR,
                scalar: *value,
                ..abi::Value::NONE
            },
            Data::Table(table) => {
                texts.push(serde_json::to_string(table).map_err(|e| e.to_string())?);
                let text = texts.last().map_or("", String::as_str);
                abi::Value {
                    kind: Kind::TABLE,
                    text: Str::of(text),
                    ..abi::Value::NONE
                }
            }
        })
    }
}
