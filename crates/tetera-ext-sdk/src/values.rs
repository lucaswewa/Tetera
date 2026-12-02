//! A step's values (P2.02b, ADR-0026): the inputs the host lends, read through checked views,
//! and the outputs it makes, written the same way.
//!
//! - **An input** is checked before it is read: its kind one ABI 1 has; its sizes, stride and
//!   samples consistent; its samples where it says, aligned for their type.
//! - **An output** is asked of the host, which makes its buffer, each index once: the step
//!   writes into it, and the host keeps it.
//! - **On the GPU** (P2.03c), a frame or an image is a [`DeviceValue`]: its [`Format`], its device
//!   address and its pitch, checked as an image on the host is. Only kernels touch its
//!   samples.

use crate::abi::{Ctx, HostTable, Kind, Status, Str, Value};
use crate::gpu::Arg;
use crate::owned::mosaic;
use std::collections::BTreeMap;
use std::marker::PhantomData;

/// An image's samples: `channels` to a pixel, `width` pixels to a row, rows `stride`
/// samples apart.
#[derive(Debug, Clone, Copy)]
pub struct Image<'a, T> {
    width: u32,
    height: u32,
    channels: u32,
    stride: usize,
    samples: &'a [T],
}

impl<'a, T> Image<'a, T> {
    /// Pixels in a row.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Rows.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Samples to a pixel.
    pub fn channels(&self) -> u32 {
        self.channels
    }

    /// Row `y`'s samples, `width × channels` of them.
    pub fn row(&self, y: u32) -> &'a [T] {
        let start = y as usize * self.stride;
        &self.samples[start..start + self.width as usize * self.channels as usize]
    }

    /// Each row, from the top.
    pub fn rows(&self) -> impl Iterator<Item = &'a [T]> + '_ {
        (0..self.height).map(|y| self.row(y))
    }
}

/// An output image's samples, to write: as [`Image`], mutable.
#[derive(Debug)]
pub struct ImageMut<'a, T> {
    width: u32,
    height: u32,
    channels: u32,
    stride: usize,
    samples: &'a mut [T],
}

impl<T> ImageMut<'_, T> {
    /// Pixels in a row.
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Rows.
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Samples to a pixel.
    pub fn channels(&self) -> u32 {
        self.channels
    }

    /// Row `y`'s samples, to write.
    pub fn row_mut(&mut self, y: u32) -> &mut [T] {
        let start = y as usize * self.stride;
        let n = self.width as usize * self.channels as usize;
        &mut self.samples[start..start + n]
    }
}

/// A raw mosaic: its sites, 16-bit, `bits` of each significant, its first 2 × 2 tile `bayer`
/// (one of [`crate::abi::bayer`]'s).
#[derive(Debug, Clone, Copy)]
pub struct Raw<'a> {
    /// Its first tile.
    pub bayer: u32,
    /// Significant bits, 1 to 16.
    pub bits: u32,
    /// Its sites, one channel.
    pub sites: Image<'a, u16>,
}

/// An output mosaic, to write.
#[derive(Debug)]
pub struct RawMut<'a> {
    /// Its first tile.
    pub bayer: u32,
    /// Significant bits.
    pub bits: u32,
    /// Its sites, to write.
    pub sites: ImageMut<'a, u16>,
}

/// A frame's or an image's format: its kind on the host, its size, its channels, and a
/// mosaic's tile and bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Format {
    /// Its kind on the host: [`Kind::RAW`], [`Kind::U8`], [`Kind::U16`] or [`Kind::F32`].
    pub kind: Kind,
    /// Pixels, or sites, in a row.
    pub width: u32,
    /// Rows.
    pub height: u32,
    /// Samples to a pixel: 1, 3 or 4, and 1 for a mosaic.
    pub channels: u32,
    /// A mosaic's first 2 × 2 tile, one of [`crate::abi::bayer`]'s; 0 for an image.
    pub bayer: u32,
    /// A mosaic's significant bits, 1 to 16; 0 for an image.
    pub bits: u32,
}

impl Format {
    /// An image of `kind`'s samples.
    pub fn image(kind: Kind, width: u32, height: u32, channels: u32) -> Self {
        Self {
            kind,
            width,
            height,
            channels,
            bayer: 0,
            bits: 0,
        }
    }

    /// A raw mosaic.
    pub fn raw(width: u32, height: u32, bayer: u32, bits: u32) -> Self {
        Self {
            kind: Kind::RAW,
            width,
            height,
            channels: 1,
            bayer,
            bits,
        }
    }

    /// The bytes of one sample, or why it is no frame or image.
    pub fn sample_size(&self) -> Result<usize, String> {
        match self.kind {
            Kind::U8 => Ok(1),
            Kind::RAW | Kind::U16 => Ok(2),
            Kind::F32 => Ok(4),
            Kind(other) => Err(format!("its kind is {other}, no frame or image")),
        }
    }

    /// Whether it is a frame or an image ABI 1 has: its sample's size.
    fn check(&self) -> Result<usize, String> {
        let size = self.sample_size()?;
        if self.kind == Kind::RAW {
            if self.channels != 1 {
                return Err(format!("it has {} channels", self.channels));
            }
            mosaic(self.bayer, self.bits)?;
        } else if ![1, 3, 4].contains(&self.channels) {
            return Err(format!("it has {} channels", self.channels));
        }
        Ok(size)
    }

    /// Its value on the GPU, as a spec for the host's `output`.
    fn on_gpu(&self) -> Value {
        Value {
            kind: self.kind.on_gpu().unwrap_or(Kind::NONE),
            channels: self.channels,
            width: self.width,
            height: self.height,
            bayer: self.bayer,
            bits: self.bits,
            ..Value::NONE
        }
    }
}

/// A frame or an image on the host's GPU, lent for the call or made for it: its format, its
/// device address, and its pitch, the bytes from one row's start to the next's. Only the
/// extension's kernels may touch its samples, launched during the call.
#[derive(Debug, Clone, Copy)]
pub struct DeviceValue<'a> {
    format: Format,
    address: u64,
    pitch: usize,
    len: usize,
    call: PhantomData<&'a ()>,
}

impl<'a> DeviceValue<'a> {
    /// `value`, a device kind, checked: its format, and its pitch and bytes against its size.
    fn read(value: &Value) -> Result<DeviceValue<'a>, String> {
        let format = Format {
            kind: value.kind.on_host(),
            width: value.width,
            height: value.height,
            channels: value.channels,
            bayer: value.bayer,
            bits: value.bits,
        };
        let size = format.check()?;
        layout_of(value, size, size)?;
        Ok(DeviceValue {
            format,
            address: value.data as u64,
            pitch: value.stride,
            len: value.len,
            call: PhantomData,
        })
    }

    /// Its format.
    pub fn format(&self) -> Format {
        self.format
    }

    /// Its samples' device address.
    pub fn address(&self) -> u64 {
        self.address
    }

    /// The bytes from one row's start to the next's: at least a row's.
    pub fn pitch(&self) -> usize {
        self.pitch
    }

    /// The bytes at its address.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether it holds no bytes: never, as one of no pixels is refused.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Its address, as a kernel's argument.
    pub fn arg(&self) -> Arg<'_> {
        Arg::value(&self.address)
    }
}

/// An input, read. ABI 1 may grow more kinds until Milestone 2's close, so a match on one
/// needs an arm for the rest.
#[derive(Debug, Clone)]
#[non_exhaustive]
pub enum Input<'a> {
    /// A raw mosaic.
    Raw(Raw<'a>),
    /// An image of `u8` samples.
    U8(Image<'a, u8>),
    /// An image of `u16` samples.
    U16(Image<'a, u16>),
    /// An image of `f32` samples.
    F32(Image<'a, f32>),
    /// One number.
    Scalar(f64),
    /// Named numbers.
    Table(BTreeMap<String, f64>),
    /// A frame or an image on the host's GPU, for a step the host runs there (P2.03c).
    DeviceValue(DeviceValue<'a>),
}

/// A sample type an image may hold.
trait Sample: Copy {
    const KIND: Kind;
}

impl Sample for u8 {
    const KIND: Kind = Kind::U8;
}

impl Sample for u16 {
    const KIND: Kind = Kind::U16;
}

impl Sample for f32 {
    const KIND: Kind = Kind::F32;
}

/// Whether `value`'s sizes and stride are an image of `T`'s, `channels` to a pixel: the
/// samples the buffer must hold, and its stride in samples.
fn layout<T>(value: &Value) -> Result<(usize, usize), String> {
    layout_of(value, size_of::<T>(), align_of::<T>())
}

/// The same for samples of `size` bytes, aligned to `align`: on the host or the GPU.
fn layout_of(value: &Value, size: usize, align: usize) -> Result<(usize, usize), String> {
    if value.width == 0 || value.height == 0 {
        return Err(format!("it is {} × {}", value.width, value.height));
    }
    let row = (value.width as usize)
        .checked_mul(value.channels as usize)
        .and_then(|n| n.checked_mul(size))
        .ok_or("its rows are too long")?;
    if value.stride < row || !value.stride.is_multiple_of(size) {
        return Err(format!(
            "its stride, {} bytes, isn't whole samples of a row of {row}",
            value.stride
        ));
    }
    let needed = value
        .stride
        .checked_mul(value.height as usize - 1)
        .and_then(|n| n.checked_add(row))
        .ok_or("it is too large")?;
    if value.len < needed {
        return Err(format!(
            "it holds {} bytes, fewer than its {needed}",
            value.len
        ));
    }
    if value.data.is_null() || !(value.data as usize).is_multiple_of(align) {
        return Err("its samples aren't where an image of its type can be".into());
    }
    let samples = value.len / size;
    // The view holds no more samples than the buffer's bytes.
    debug_assert!(samples * size <= value.len);
    Ok((samples, value.stride / size))
}

/// `value`'s image, read.
///
/// # Safety
///
/// `value.data` must point at `value.len` bytes, readable and unchanged for `'a`.
unsafe fn image<'a, T: Sample>(value: &Value) -> Result<Image<'a, T>, String> {
    let (n, stride) = layout::<T>(value)?;
    // SAFETY: `layout` found the pointer non-null and aligned for `T`, and `n` samples fit in
    // the `len` bytes the caller promises are readable for `'a`.
    let samples = unsafe { std::slice::from_raw_parts(value.data.cast::<T>(), n) };
    Ok(Image {
        width: value.width,
        height: value.height,
        channels: value.channels,
        stride,
        samples,
    })
}

fn channels(value: &Value, allowed: &[u32]) -> Result<(), String> {
    if allowed.contains(&value.channels) {
        Ok(())
    } else {
        Err(format!("it has {} channels", value.channels))
    }
}

impl<'a> Input<'a> {
    /// Reads an input the host lent, checked.
    ///
    /// # Safety
    ///
    /// `value`'s samples, and its text, must be readable and unchanged for `'a`, as the host
    /// lends them for the call.
    pub unsafe fn read(value: &Value) -> Result<Input<'a>, String> {
        match value.kind {
            Kind::RAW => {
                channels(value, &[1])?;
                mosaic(value.bayer, value.bits)?;
                Ok(Input::Raw(Raw {
                    bayer: value.bayer,
                    bits: value.bits,
                    // SAFETY: as the caller promises.
                    sites: unsafe { image(value)? },
                }))
            }
            Kind::U8 | Kind::U16 | Kind::F32 => {
                channels(value, &[1, 3, 4])?;
                // SAFETY: as the caller promises.
                Ok(unsafe {
                    match value.kind {
                        Kind::U8 => Input::U8(image(value)?),
                        Kind::U16 => Input::U16(image(value)?),
                        _ => Input::F32(image(value)?),
                    }
                })
            }
            kind if kind.on_device() => DeviceValue::read(value).map(Input::DeviceValue),
            Kind::SCALAR => Ok(Input::Scalar(value.scalar)),
            Kind::TABLE => {
                // SAFETY: as the caller promises.
                let text = unsafe { value.text.as_str() }.ok_or("its table isn't UTF-8")?;
                serde_json::from_str(text)
                    .map(Input::Table)
                    .map_err(|e| format!("its table isn't named numbers: {e}"))
            }
            Kind(other) => Err(format!("its kind is {other}, which ABI 1 doesn't have")),
        }
    }
}

/// A step's outputs, each made by the host when asked, once.
pub struct Outputs<'a> {
    host: &'a HostTable,
    ctx: Ctx,
}

impl<'a> Outputs<'a> {
    /// The outputs of a call, made through `host`'s table and its context.
    ///
    /// # Safety
    ///
    /// The table and its context must be the host's, for the length of the call `'a`.
    pub(crate) unsafe fn new(host: &'a HostTable, ctx: Ctx) -> Self {
        Self { host, ctx }
    }

    /// Asks the host for output `index`, as `spec` says: the value it made.
    fn ask(&mut self, index: usize, spec: &Value) -> Result<Value, String> {
        let mut made = Value::NONE;
        // SAFETY: the table and its context are the host's for this call (`new`), and the spec
        // and the value to fill outlive the call to `output`.
        let status = unsafe { (self.host.output)(self.ctx, index, spec, &raw mut made) };
        if status == Status::OK {
            Ok(made)
        } else {
            Err(format!("the host refused output {index}"))
        }
    }

    /// Output `index`'s image of `T`, as the host made it, checked.
    fn image<T: Sample>(
        &mut self,
        index: usize,
        width: u32,
        height: u32,
        channels: u32,
    ) -> Result<ImageMut<'a, T>, String> {
        let spec = Value {
            kind: T::KIND,
            channels,
            width,
            height,
            ..Value::NONE
        };
        let made = self.ask(index, &spec)?;
        if (made.kind, made.width, made.height, made.channels) != (T::KIND, width, height, channels)
        {
            return Err(format!("the host made output {index} other than asked"));
        }
        let (n, stride) = layout::<T>(&made).map_err(|e| format!("output {index}: {e}"))?;
        // SAFETY: the host made the buffer for this call, writable, `len` bytes, and gives
        // each output once, so no other view of it exists; `layout` found it non-null,
        // aligned for `T`, and holding `n` samples.
        let samples = unsafe { std::slice::from_raw_parts_mut(made.data.cast::<T>(), n) };
        Ok(ImageMut {
            width,
            height,
            channels,
            stride,
            samples,
        })
    }

    /// Output `index`, an image of `u8` samples, to write.
    pub fn u8(
        &mut self,
        index: usize,
        width: u32,
        height: u32,
        channels: u32,
    ) -> Result<ImageMut<'a, u8>, String> {
        self.image(index, width, height, channels)
    }

    /// Output `index`, an image of `u16` samples, to write.
    pub fn u16(
        &mut self,
        index: usize,
        width: u32,
        height: u32,
        channels: u32,
    ) -> Result<ImageMut<'a, u16>, String> {
        self.image(index, width, height, channels)
    }

    /// Output `index`, an image of `f32` samples, to write.
    pub fn f32(
        &mut self,
        index: usize,
        width: u32,
        height: u32,
        channels: u32,
    ) -> Result<ImageMut<'a, f32>, String> {
        self.image(index, width, height, channels)
    }

    /// Output `index`, a raw mosaic, to write.
    pub fn raw(
        &mut self,
        index: usize,
        width: u32,
        height: u32,
        bayer: u32,
        bits: u32,
    ) -> Result<RawMut<'a>, String> {
        mosaic(bayer, bits).map_err(|e| format!("output {index}: {e}"))?;
        let spec = Value {
            kind: Kind::RAW,
            channels: 1,
            width,
            height,
            bayer,
            bits,
            ..Value::NONE
        };
        let made = self.ask(index, &spec)?;
        if (made.kind, made.bayer, made.bits) != (Kind::RAW, bayer, bits) {
            return Err(format!("the host made output {index} other than asked"));
        }
        let (n, stride) = layout::<u16>(&made).map_err(|e| format!("output {index}: {e}"))?;
        // SAFETY: as for `image`.
        let samples = unsafe { std::slice::from_raw_parts_mut(made.data.cast::<u16>(), n) };
        Ok(RawMut {
            bayer,
            bits,
            sites: ImageMut {
                width,
                height,
                channels: 1,
                stride,
                samples,
            },
        })
    }

    /// Output `index`, a frame or an image of `format` on the host's GPU, for its kernels to
    /// write (P2.03c). The host makes it only for a step it runs on the GPU.
    pub fn device(&mut self, index: usize, format: Format) -> Result<DeviceValue<'a>, String> {
        format.check().map_err(|e| format!("output {index}: {e}"))?;
        let made = self.ask(index, &format.on_gpu())?;
        let device = DeviceValue::read(&made).map_err(|e| format!("output {index}: {e}"))?;
        if !made.kind.on_device() || device.format != format {
            return Err(format!("the host made output {index} other than asked"));
        }
        Ok(device)
    }

    /// Output `index`, one number.
    pub fn scalar(&mut self, index: usize, value: f64) -> Result<(), String> {
        let spec = Value {
            kind: Kind::SCALAR,
            scalar: value,
            ..Value::NONE
        };
        self.ask(index, &spec).map(|_| ())
    }

    /// Output `index`, named numbers.
    pub fn table(&mut self, index: usize, table: &BTreeMap<String, f64>) -> Result<(), String> {
        let json = serde_json::to_string(table).map_err(|e| e.to_string())?;
        let spec = Value {
            kind: Kind::TABLE,
            text: Str::of(&json),
            ..Value::NONE
        };
        self.ask(index, &spec).map(|_| ())
    }
}
