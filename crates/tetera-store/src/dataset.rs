//! A dataset on disk (ADR-0021): its folder, holding the frames as OME-Zarr v3 with OME-NGFF
//! 0.5's metadata, its `metadata.json`, and a JPEG thumbnail; written frame by frame, and read
//! back. Its frames are in time, or a z-stack's planes along z (P1.17b). They are raw Bayer,
//! grey, or, for a recipe's results, colour: RGB as three channels on OME-NGFF's `c` axis,
//! interleaved as images are when they are written and read (P1.19a).

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tetera_core::frame::format::{BayerPattern, Channel};
use tetera_core::frame::meta::FrameMeta;
use tetera_core::{Error, Frame, PixelFormat, Result, UtcTime};
use zarrs::array::codec::ZstdCodec;
use zarrs::array::{Array, ArraySubset};
use zarrs::filesystem::FilesystemStore;
use zarrs::group::GroupBuilder;

/// The OME-Zarr store's folder in a dataset's.
pub const IMAGE: &str = "image.ome.zarr";
/// The metadata's file.
pub const METADATA: &str = "metadata.json";
/// The thumbnail's file.
pub const THUMBNAIL: &str = "thumbnail.jpg";
/// The thumbnail's longest side, pixels.
pub const THUMBNAIL_SIZE: u32 = 256;
/// zstd's level for the frames: fast, and still a good ratio on raw frames.
pub(crate) const ZSTD_LEVEL: i32 = 3;

pub(crate) fn zarr(e: impl std::fmt::Display) -> Error {
    Error::internal(format!("OME-Zarr: {e}"))
}

/// What a new dataset holds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct DatasetSpec {
    /// Its name, as people see it.
    pub name: String,
    /// What made it, such as `capture` or `scan`.
    pub kind: String,
    /// Its frames' format: raw Bayer, grey or RGB, 8 or 16 bits.
    pub format: PixelFormat,
    /// Its frames' width.
    pub width: u32,
    /// Their height.
    pub height: u32,
    /// The frames it will hold, at most.
    pub frames: u64,
    /// A pixel's size at the sample, µm.
    pub pixel_size_um: f64,
    /// The time between frames, s; 0 for a single one.
    pub interval_s: f64,
    /// The planes' step, µm, for a z-stack, its frames planes rising along z rather than in
    /// time: `None`, or left out, for frames in time.
    #[serde(default)]
    pub z_step_um: Option<f64>,
    /// The instrument as it was: camera settings, objective, calibration and the like.
    pub instrument: serde_json::Value,
}

impl DatasetSpec {
    /// The image's axis its frames go along: 0, time, or 1, z, for a z-stack.
    pub fn frame_axis(&self) -> usize {
        usize::from(self.z_step_um.is_some())
    }

    /// The image's axes, in OME-NGFF 0.5's order, time, the channel, then space: `t`, `c`,
    /// `y` and `x`, or a z-stack's `c`, `z`, `y` and `x`.
    pub fn axes(&self) -> [&'static str; 4] {
        if self.z_step_um.is_some() {
            ["c", "z", "y", "x"]
        } else {
            ["t", "c", "y", "x"]
        }
    }

    /// The image's channel axis: 1 after time, or 0 before a z-stack's z.
    pub(crate) fn channel_axis(&self) -> usize {
        1 - self.frame_axis()
    }

    /// Its frames' channels: 3 for RGB, else 1.
    pub fn channels(&self) -> usize {
        self.format.samples_per_pixel()
    }

    /// The image's shape, holding `frames`.
    pub(crate) fn shape(&self, frames: u64) -> Vec<u64> {
        let mut shape = vec![1, 1, u64::from(self.height), u64::from(self.width)];
        shape[self.frame_axis()] = frames;
        shape[self.channel_axis()] = self.channels() as u64;
        shape
    }

    /// The samples a frame holds.
    pub(crate) fn samples_per_frame(&self) -> usize {
        self.width as usize * self.height as usize * self.channels()
    }

    /// Frame `i`'s chunk, a frame each.
    pub(crate) fn chunk(&self, i: u64) -> [u64; 4] {
        let mut at = [0; 4];
        at[self.frame_axis()] = i;
        at
    }
}

/// A dataset's `metadata.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Metadata {
    /// Its id.
    pub id: String,
    /// When it was made.
    pub created: UtcTime,
    /// What it holds.
    pub spec: DatasetSpec,
    /// Each frame's metadata: its number, times, settings and where the stage was.
    pub frames: Vec<FrameMeta>,
    /// Each frame's name, given by the workflow that added it (P3.04a): `null` for a frame
    /// without one, and none at all when no frame has one.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub names: Vec<Option<String>>,
    /// What it was derived from, for a result (P1.19a).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub derived: Option<Derivation>,
    /// The dataset of the same frames as the camera gave them, for one straightened, each of
    /// whose frames' metadata says how its rows were moved (P5.06d).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw: Option<String>,
    /// Each frame's scalars and tables, by the recipe's output, for a result whose recipe
    /// gives some.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub values: Vec<serde_json::Value>,
}

impl Metadata {
    /// Frame `i`'s name, if it was given one (P3.04a).
    pub fn name(&self, i: usize) -> Option<&str> {
        self.names.get(i).and_then(Option::as_deref)
    }

    /// The frames from `from`, at most `count` of them (P4.08a).
    pub(crate) fn page(&self, from: u64, count: usize) -> Vec<FrameInfo> {
        let each = self.frames.iter().enumerate();
        each.skip(usize::try_from(from).unwrap_or(usize::MAX))
            .take(count)
            .map(|(i, meta)| FrameInfo {
                index: i as u64,
                name: self.name(i).map(str::to_string),
                meta: meta.clone(),
                values: self.values.get(i).cloned(),
            })
            .collect()
    }
}

/// What a dataset holds and came from: its `metadata.json` but for its frames' (P4.08a).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct About {
    /// Its id.
    pub id: String,
    /// When it was made.
    pub created: UtcTime,
    /// What it holds.
    pub spec: DatasetSpec,
    /// What it was derived from, for a result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub derived: Option<Derivation>,
    /// The dataset of the same frames as the camera gave them, for one straightened (P5.06d).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub raw: Option<String>,
}

/// One of a dataset's frames, as its metadata records it (P4.08a).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct FrameInfo {
    /// Its place in the dataset, from 0.
    pub index: u64,
    /// Its name, if the workflow that added it gave one.
    pub name: Option<String>,
    /// Its number, times, settings and where the stage was.
    pub meta: FrameMeta,
    /// Its scalars and tables, by the recipe's output, for a result whose recipe gives some.
    pub values: Option<serde_json::Value>,
}

/// The `metadata.json` of the dataset in `dir`, whole or in part.
pub(crate) fn read_json<T: serde::de::DeserializeOwned>(dir: &Path) -> Result<T> {
    let path = dir.join(METADATA);
    let json = std::fs::read_to_string(&path)
        .map_err(|e| Error::not_found(format!("{}: {e}", path.display())))?;
    serde_json::from_str(&json).map_err(|e| Error::internal(format!("{}: {e}", path.display())))
}

/// What a result was derived from (P1.19a): kept in its metadata, and in the index.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Derivation {
    /// The dataset it came from.
    pub source: String,
    /// Its provenance's key, which a run with the same recipe and inputs finds it by.
    pub key: String,
    /// The recipe's output it holds.
    pub output: String,
    /// Its provenance, whole: the recipe as it ran, its inputs, and where it ran.
    pub provenance: serde_json::Value,
}

/// A frame's samples, row by row; an RGB frame's interleaved, red, green and blue for each
/// pixel.
#[derive(Debug, Clone, PartialEq)]
pub enum Samples {
    /// One byte each.
    U8(Vec<u8>),
    /// Two bytes each.
    U16(Vec<u16>),
}

impl Samples {
    /// How many it holds.
    pub(crate) fn len(&self) -> usize {
        match self {
            Self::U8(s) => s.len(),
            Self::U16(s) => s.len(),
        }
    }

    /// Its bytes a sample: 1 or 2.
    pub(crate) fn bytes(&self) -> usize {
        match self {
            Self::U8(_) => 1,
            Self::U16(_) => 2,
        }
    }

    /// Interleaved samples of `channels` channels as planes, one channel after another, or
    /// back with `planar` false.
    fn reordered(self, channels: usize, planar: bool) -> Self {
        fn go<T: Copy + Default>(s: Vec<T>, channels: usize, planar: bool) -> Vec<T> {
            let pixels = s.len() / channels;
            let mut out = vec![T::default(); s.len()];
            for p in 0..pixels {
                for c in 0..channels {
                    let (interleaved, plane) = (p * channels + c, c * pixels + p);
                    if planar {
                        out[plane] = s[interleaved];
                    } else {
                        out[interleaved] = s[plane];
                    }
                }
            }
            out
        }
        if channels == 1 {
            return self;
        }
        match self {
            Self::U8(s) => Self::U8(go(s, channels, planar)),
            Self::U16(s) => Self::U16(go(s, channels, planar)),
        }
    }
}

/// Whether `format` is one a dataset holds: raw Bayer, grey or RGB.
pub(crate) fn check_format(format: PixelFormat) -> Result<()> {
    match format {
        PixelFormat::Bayer8 { .. }
        | PixelFormat::Bayer16 { .. }
        | PixelFormat::Mono8
        | PixelFormat::Mono16
        | PixelFormat::Rgb8
        | PixelFormat::Rgb16 => Ok(()),
        other => Err(Error::invalid_argument(format!(
            "a dataset holds raw Bayer, grey or RGB frames, not {other:?}"
        ))),
    }
}

/// Whether `samples` make one frame of `spec`.
pub(crate) fn check_samples(samples: &Samples, spec: &DatasetSpec) -> Result<()> {
    if samples.bytes() != spec.format.bytes_per_sample()
        || samples.len() != spec.samples_per_frame()
    {
        return Err(Error::invalid_argument(format!(
            "{} {}-byte samples in a dataset of {} × {} {:?}, which takes {} {}-byte samples a frame",
            samples.len(),
            samples.bytes(),
            spec.width,
            spec.height,
            spec.format,
            spec.samples_per_frame(),
            spec.format.bytes_per_sample()
        )));
    }
    Ok(())
}

/// OME-NGFF 0.5's metadata for the image, one scale: axes t, c, y and x, time's the interval;
/// or a z-stack's c, z, y and x, z's the planes' step.
pub fn ngff(spec: &DatasetSpec) -> serde_json::Value {
    let space =
        |name: &str| serde_json::json!({"name": name, "type": "space", "unit": "micrometer"});
    let channel = serde_json::json!({"name": "c", "type": "channel"});
    let (outer, scale) = match spec.z_step_um {
        Some(step) => ([channel, space("z")], [1.0, step]),
        None => {
            let interval = if spec.interval_s > 0.0 {
                spec.interval_s
            } else {
                1.0
            };
            let time = serde_json::json!({"name": "t", "type": "time", "unit": "second"});
            ([time, channel], [interval, 1.0])
        }
    };
    let [first, second] = outer;
    serde_json::json!({
        "version": "0.5",
        "multiscales": [{
            "name": spec.name,
            "axes": [first, second, space("y"), space("x")],
            "datasets": [{
                "path": "0",
                "coordinateTransformations": [{
                    "type": "scale",
                    "scale": [scale[0], scale[1], spec.pixel_size_um, spec.pixel_size_um]
                }]
            }]
        }]
    })
}

/// The OME-Zarr image of `spec` made in `dir`: its group's metadata, and its empty array.
pub(crate) fn create_image(dir: &Path, spec: &DatasetSpec) -> Result<Array<FilesystemStore>> {
    let store = Arc::new(FilesystemStore::new(dir.join(IMAGE)).map_err(zarr)?);
    let mut group = GroupBuilder::new()
        .build(store.clone(), "/")
        .map_err(zarr)?;
    group.attributes_mut().insert("ome".into(), ngff(spec));
    group.store_metadata().map_err(zarr)?;
    let data_type = if spec.format.bytes_per_sample() == 1 {
        zarrs::array::data_type::uint8()
    } else {
        zarrs::array::data_type::uint16()
    };
    let shape = spec.shape(spec.frames);
    let chunk = spec.shape(1);
    let fill: zarrs::array::FillValue = if spec.format.bytes_per_sample() == 1 {
        0u8.into()
    } else {
        0u16.into()
    };
    let array = zarrs::array::ArrayBuilder::new(shape, chunk, data_type, fill)
        .bytes_to_bytes_codecs(vec![Arc::new(ZstdCodec::new(ZSTD_LEVEL, false))])
        .dimension_names(Some(spec.axes()))
        .build(store, "/0")
        .map_err(zarr)?;
    array.store_metadata().map_err(zarr)?;
    Ok(array)
}

/// `frame`'s samples, its rows packed, after checking it fits `spec`.
pub(crate) fn samples(frame: &Frame, spec: &DatasetSpec) -> Result<Samples> {
    let layout = frame.layout();
    if (layout.format, layout.width, layout.height) != (spec.format, spec.width, spec.height) {
        return Err(Error::invalid_argument(format!(
            "a {} × {} {:?} frame in a dataset of {} × {} {:?}",
            layout.width, layout.height, layout.format, spec.width, spec.height, spec.format
        )));
    }
    let row = layout.width as usize * layout.format.bytes_per_pixel();
    let rows = frame
        .data()
        .chunks(layout.stride)
        .take(layout.height as usize)
        .map(|r| &r[..row]);
    Ok(if layout.format.bytes_per_sample() == 1 {
        Samples::U8(rows.flatten().copied().collect())
    } else {
        Samples::U16(
            rows.flat_map(|r| r.as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b)))
                .collect(),
        )
    })
}

/// A frame's samples from its rows, `packed`, as a frame log keeps them.
pub(crate) fn samples_from_packed(packed: &[u8], spec: &DatasetSpec) -> Result<Samples> {
    let bytes = spec.format.bytes_per_sample();
    let expected = spec.samples_per_frame() * bytes;
    if packed.len() != expected {
        return Err(Error::invalid_argument(format!(
            "a frame of {} bytes in a dataset of {} × {} {:?}, {expected} bytes a frame",
            packed.len(),
            spec.width,
            spec.height,
            spec.format
        )));
    }
    Ok(if bytes == 1 {
        Samples::U8(packed.to_vec())
    } else {
        Samples::U16(
            packed
                .as_chunks::<2>()
                .0
                .iter()
                .map(|b| u16::from_le_bytes(*b))
                .collect(),
        )
    })
}

/// Stores `samples` as frame `i` of `array`, an image of `spec`: an RGB frame's as three
/// planes.
pub(crate) fn store_frame(
    array: &Array<FilesystemStore>,
    spec: &DatasetSpec,
    i: u64,
    samples: Samples,
) -> Result<()> {
    let at = spec.chunk(i);
    match samples.reordered(spec.channels(), true) {
        Samples::U8(s) => array.store_chunk(&at, s),
        Samples::U16(s) => array.store_chunk(&at, s),
    }
    .map_err(zarr)
}

/// A z-stack read back whole: its planes as one 3D array.
#[derive(Debug, Clone, PartialEq)]
pub struct Stack {
    /// Its shape: planes, rows and columns.
    pub shape: [u64; 3],
    /// The planes' step, µm.
    pub z_step_um: f64,
    /// Its samples, plane by plane, each row by row.
    pub samples: Samples,
}

/// A dataset read back from its folder.
pub struct DatasetReader {
    array: Array<FilesystemStore>,
    metadata: Metadata,
}

impl std::fmt::Debug for DatasetReader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DatasetReader")
            .field("id", &self.metadata.id)
            .finish_non_exhaustive()
    }
}

impl DatasetReader {
    /// The dataset in `dir`.
    pub fn open(dir: &Path) -> Result<Self> {
        let metadata: Metadata = read_json(dir)?;
        let store = Arc::new(FilesystemStore::new(dir.join(IMAGE)).map_err(zarr)?);
        let array = Array::open(store, "/0").map_err(zarr)?;
        Ok(Self { array, metadata })
    }

    /// Its metadata.
    pub fn metadata(&self) -> &Metadata {
        &self.metadata
    }

    /// Its frames, or a z-stack's planes.
    pub fn frames(&self) -> u64 {
        self.array.shape()[self.metadata.spec.frame_axis()]
    }

    /// Frame `t`'s samples, or a z-stack's plane `t`: an RGB frame's interleaved.
    pub fn read(&self, t: u64) -> Result<Samples> {
        if t >= self.frames() {
            return Err(Error::invalid_argument(format!(
                "frame {t} of a dataset of {}",
                self.frames()
            )));
        }
        let spec = &self.metadata.spec;
        let at = spec.chunk(t);
        let planes = if spec.format.bytes_per_sample() == 1 {
            Samples::U8(self.array.retrieve_chunk::<Vec<u8>>(&at).map_err(zarr)?)
        } else {
            Samples::U16(self.array.retrieve_chunk::<Vec<u16>>(&at).map_err(zarr)?)
        };
        Ok(planes.reordered(spec.channels(), false))
    }

    /// A z-stack's planes, read at once as one 3D array, z by y by x. Refused for frames in
    /// time, and for colour, whose planes are read one by one.
    pub fn read_stack(&self) -> Result<Stack> {
        let spec = &self.metadata.spec;
        let z_step_um = spec.z_step_um.ok_or_else(|| {
            Error::invalid_argument(format!(
                "dataset {} holds frames in time, not a z-stack",
                self.metadata.id
            ))
        })?;
        if spec.channels() != 1 {
            return Err(Error::invalid_argument(format!(
                "dataset {} is a z-stack in colour: read its planes one by one",
                self.metadata.id
            )));
        }
        let (n, h, w) = (self.frames(), u64::from(spec.height), u64::from(spec.width));
        let all = ArraySubset::new_with_ranges(&[0..1, 0..n, 0..h, 0..w]);
        let samples = if spec.format.bytes_per_sample() == 1 {
            Samples::U8(
                self.array
                    .retrieve_array_subset::<Vec<u8>>(&all)
                    .map_err(zarr)?,
            )
        } else {
            Samples::U16(
                self.array
                    .retrieve_array_subset::<Vec<u16>>(&all)
                    .map_err(zarr)?,
            )
        };
        Ok(Stack {
            shape: [n, h, w],
            z_step_um,
            samples,
        })
    }
}

/// A JPEG thumbnail of `samples`, a frame of `spec`, of [`thumbnail_rgb`]'s pixels.
pub(crate) fn thumbnail(samples: &Samples, spec: &DatasetSpec) -> Result<Vec<u8>> {
    let (w, h, rgb) = thumbnail_rgb(samples, spec)?;
    let image = tetera_imaging::Image::new(w, h, 3, rgb)?;
    tetera_imaging::jpeg::encode(&image, 80)
}

/// A thumbnail's pixels, red, green and blue, and its size: each 2 × 2 Bayer cell as one
/// pixel, its red, the mean of its greens, and its blue (grey frames 2 × 2 binned), every
/// `step`th cell so that it is at most [`THUMBNAIL_SIZE`] each way, brightened by a display
/// gamma of 2.2. Colour frames are [`thumbnail_colour`]'s.
pub(crate) fn thumbnail_rgb(samples: &Samples, spec: &DatasetSpec) -> Result<(u32, u32, Vec<u8>)> {
    if spec.channels() == 3 {
        return Ok(thumbnail_colour(samples, spec));
    }
    let (w, h) = (spec.width as usize, spec.height as usize);
    let full = match spec.format {
        PixelFormat::Bayer16 {
            significant_bits, ..
        } => ((1u32 << significant_bits) - 1) as f32,
        PixelFormat::Mono16 => 65_535.0,
        _ => 255.0,
    };
    let at = |x: usize, y: usize| -> f32 {
        match samples {
            Samples::U8(s) => f32::from(s[y * w + x]),
            Samples::U16(s) => f32::from(s[y * w + x]),
        }
    };
    let pattern: Option<BayerPattern> = match spec.format {
        PixelFormat::Bayer8 { pattern } | PixelFormat::Bayer16 { pattern, .. } => Some(pattern),
        _ => None,
    };
    let (cw, ch) = (w / 2, h / 2);
    let step = cw
        .div_ceil(THUMBNAIL_SIZE as usize)
        .max(ch.div_ceil(THUMBNAIL_SIZE as usize))
        .max(1);
    // At least a pixel each way, however skinny the frame: a dataset's frames are 2 × 2 or more.
    let (tw, th) = ((cw / step).max(1), (ch / step).max(1));
    let gamma: Vec<u8> = (0..=255u32)
        .map(|v| ((v as f32 / 255.0).powf(1.0 / 2.2) * 255.0).round() as u8)
        .collect();
    let level = |v: f32| gamma[((v / full).clamp(0.0, 1.0) * 255.0).round() as usize];
    let mut rgb = Vec::with_capacity(tw * th * 3);
    for ty in 0..th {
        for tx in 0..tw {
            let (x, y) = (tx * step * 2, ty * step * 2);
            let mut sum = [0.0f32; 3];
            let mut n = [0.0f32; 3];
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let c = match pattern.map(|p| p.channel_at((x + dx) as u32, (y + dy) as u32)) {
                    Some(Channel::Red) => 0,
                    Some(Channel::Blue) => 2,
                    Some(_) => 1,
                    None => 3,
                };
                let v = at(x + dx, y + dy);
                if c == 3 {
                    for k in 0..3 {
                        sum[k] += v;
                        n[k] += 1.0;
                    }
                } else {
                    sum[c] += v;
                    n[c] += 1.0;
                }
            }
            for k in 0..3 {
                rgb.push(level(sum[k] / n[k]));
            }
        }
    }
    Ok((tw as u32, th as u32, rgb))
}

/// A colour frame's thumbnail: every `step`th pixel, so that it is at most [`THUMBNAIL_SIZE`]
/// each way. 8-bit colour is taken as an image for display, as it is; 16-bit as linear, scaled
/// to its brightest sample and brightened by a display gamma of 2.2.
fn thumbnail_colour(samples: &Samples, spec: &DatasetSpec) -> (u32, u32, Vec<u8>) {
    let (w, h) = (spec.width as usize, spec.height as usize);
    let step = w
        .div_ceil(THUMBNAIL_SIZE as usize)
        .max(h.div_ceil(THUMBNAIL_SIZE as usize))
        .max(1);
    let (tw, th) = ((w / step).max(1), (h / step).max(1));
    let mut rgb = Vec::with_capacity(tw * th * 3);
    let picked = (0..th).flat_map(|ty| (0..tw).map(move |tx| ((ty * step) * w + tx * step) * 3));
    match samples {
        Samples::U8(s) => {
            for at in picked {
                rgb.extend_from_slice(&s[at..at + 3]);
            }
        }
        Samples::U16(s) => {
            let full = f32::from(s.iter().copied().max().unwrap_or(0).max(1));
            for at in picked {
                for &v in &s[at..at + 3] {
                    let level = (f32::from(v) / full).powf(1.0 / 2.2);
                    rgb.push((level * 255.0).round() as u8);
                }
            }
        }
    }
    (tw as u32, th as u32, rgb)
}

/// The bytes the files under `dir` take.
pub(crate) fn size(dir: &Path) -> u64 {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .map(|e| match e.file_type() {
            Ok(t) if t.is_dir() => size(&e.path()),
            _ => e.metadata().map(|m| m.len()).unwrap_or(0),
        })
        .sum()
}

/// The bytes the file at `path` takes.
pub(crate) fn size_of(path: &Path) -> u64 {
    std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

/// `dir`'s path relative to `root`, as the index keeps it.
pub(crate) fn relative(dir: &Path, root: &Path) -> PathBuf {
    dir.strip_prefix(root).unwrap_or(dir).to_path_buf()
}
