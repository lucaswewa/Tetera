//! Calls across the boundary (P2.02b, ADR-0026): an extension's node prepared into a step,
//! the step run on the host's values, its outputs the host's, and the step released once.
//!
//! - **Inputs** are lent for a call, never written.
//! - **Outputs** are made by the host through its `output`, each index once, of the size its
//!   value says, filled by the extension, and kept by the host. A run's outputs must have no
//!   gap.
//! - **A step's failure, or its panic,** is the call's error, never the server's.

use crate::host::{Call, HOST};
use crate::loader::Loaded;
use std::collections::BTreeMap;
use std::ffi::c_void;
use tetera_ext_sdk::abi::{self, ExtensionTable, Kind, Status, Str};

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

/// A mosaic's tile and bits, checked.
fn mosaic(bayer: u32, bits: u32) -> Result<(), String> {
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
    pub(crate) fn made(spec: &abi::Value) -> Result<Data, String> {
        let (width, height, channels) = (spec.width, spec.height, spec.channels);
        match spec.kind {
            Kind::RAW => {
                mosaic(spec.bayer, spec.bits)?;
                let n = samples(width, height, channels, &[1], 2)?;
                Ok(Data::Raw {
                    width,
                    height,
                    bayer: spec.bayer,
                    bits: spec.bits,
                    sites: vec![0; n],
                })
            }
            Kind::U8 => Ok(Data::U8 {
                width,
                height,
                channels,
                samples: vec![0; samples(width, height, channels, &[1, 3, 4], 1)?],
            }),
            Kind::U16 => Ok(Data::U16 {
                width,
                height,
                channels,
                samples: vec![0; samples(width, height, channels, &[1, 3, 4], 2)?],
            }),
            Kind::F32 => Ok(Data::F32 {
                width,
                height,
                channels,
                samples: vec![0.0; samples(width, height, channels, &[1, 3, 4], 4)?],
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
    pub(crate) fn samples_mut(&mut self) -> *mut u8 {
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
    pub(crate) fn lend(&self, texts: &mut Vec<String>) -> Result<abi::Value, String> {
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

/// An extension's node, prepared: it runs on the host's values, and is released once, when it
/// drops.
#[derive(Debug)]
pub struct Step {
    id: String,
    node: String,
    table: &'static ExtensionTable,
    handle: *mut c_void,
    /// The host's function to panic in during a run, for the tests of its guard.
    pub(crate) panic_in: Option<&'static str>,
}

// SAFETY: a step's handle is the extension's, which ABI 1 lets the host use from any thread,
// one at a time: `run` takes the step mutably, and only `drop` releases it.
unsafe impl Send for Step {}

impl Loaded {
    /// Prepares node `node` with its parameters, `params` as JSON: a step, or why not.
    pub fn prepare(&self, node: &str, params: &str) -> Result<Step, String> {
        if !self.description.nodes.iter().any(|n| n.id == node) {
            return Err(format!("{} gives no node `{node}`", self.id));
        }
        let table = self.table();
        let mut call = Call::to(&self.id);
        let mut handle: *mut c_void = std::ptr::null_mut();
        // SAFETY: the host's table is static, and the call, the texts and the step's place
        // outlive the call to `prepare`.
        let status = unsafe {
            (table.prepare)(
                &HOST,
                call.ctx(),
                Str::of(node),
                Str::of(params),
                &raw mut handle,
            )
        };
        if status == Status::OK && !handle.is_null() {
            return Ok(Step {
                id: self.id.clone(),
                node: node.to_owned(),
                table,
                handle,
                panic_in: None,
            });
        }
        if !handle.is_null() {
            // A step given with a failure: released, as the host keeps none.
            // SAFETY: the handle is the extension's, from this `prepare`, released once here.
            unsafe { (table.release)(handle) };
        }
        Err(match status {
            Status::OK => format!("`{node}`: its `prepare` gave no step"),
            Status::FAILED => format!("`{node}` can't be prepared: {}", call.why()),
            Status::PANICKED => format!("`{node}`: its `prepare` panicked: {}", call.why()),
            Status(other) => {
                format!("`{node}`: its `prepare` answered {other}, which ABI 1 has no status for")
            }
        })
    }
}

impl Step {
    /// The node it runs.
    pub fn node(&self) -> &str {
        &self.node
    }

    /// Runs on `inputs`, lent for the call: its outputs, in order, or why not.
    pub fn run(&mut self, inputs: &[Data]) -> Result<Vec<Data>, String> {
        let node = self.node.clone();
        let mut texts = Vec::with_capacity(inputs.len());
        let mut lent = Vec::with_capacity(inputs.len());
        for (i, input) in inputs.iter().enumerate() {
            lent.push(
                input
                    .lend(&mut texts)
                    .map_err(|e| format!("`{node}`: input {i}: {e}"))?,
            );
        }
        let mut call = Call::to(&self.id);
        call.running = true;
        call.panic_in = self.panic_in;
        // SAFETY: the host's table is static; the call, the inputs lent and their texts outlive
        // the call to `run`; the handle is the step's, not released, and taken mutably here.
        let status =
            unsafe { (self.table.run)(&HOST, call.ctx(), self.handle, lent.as_ptr(), lent.len()) };
        match status {
            Status::OK => {}
            Status::FAILED => return Err(format!("`{node}` failed: {}", call.why())),
            Status::PANICKED => return Err(format!("`{node}` panicked: {}", call.why())),
            Status(other) => {
                return Err(format!(
                    "`{node}`: its `run` answered {other}, which ABI 1 has no status for"
                ));
            }
        }
        let count = call.outputs.len();
        call.outputs
            .into_iter()
            .enumerate()
            .map(|(i, made)| {
                made.ok_or_else(|| {
                    format!("`{node}` made no output {i}, though it made {count} outputs")
                })
            })
            .collect()
    }
}

impl Drop for Step {
    fn drop(&mut self) {
        // SAFETY: the handle is the step's, from `prepare`, and is released here, once.
        unsafe { (self.table.release)(self.handle) }
    }
}
