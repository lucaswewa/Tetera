//! Tetera's 2D deep zoom (P3.03b): the workflow `zoom.pyramid`, which makes any frame of a
//! dataset or a result into a large pyramid, for the deep-zoom route to serve (ADR-0032).
//!
//! - **The frame** is read raw, as the camera took it, or through a recipe, in whatever that
//!   gives: 8 or 16 bits or floats, in grey or colour.
//! - **It is written by regions** (P3.02d), a band of rows at a time: as many rows as
//!   [`MAX_REGION_BYTES`] holds, in whole chunks of 512 when it holds as many, or as many as
//!   asked. The host makes the smaller levels when it is finished, each half the one before.
//! - **A raw frame** is its mosaic's sites, in 16-bit grey. Its bits are often fewer than 16,
//!   so its result gives the look that shows them: white at the largest a site can be.
//!
//! The pyramid is kept with the dataset or the result that the frame is of.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use std::ops::Range;
use tetera_ext_sdk::artifact::{MAX_REGION_BYTES, NewPyramid, Pixels, SampleType};
use tetera_ext_sdk::{Image, Input, Instrument, Stop, Workflow, WorkflowDescriptor};

/// The store's chunks' side: a band is whole chunks of rows, when a region holds more.
pub const CHUNK: u32 = 512;

/// The longest name a pyramid may have, in characters.
const NAME: usize = 64;

/// What to make a pyramid of.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Params {
    /// The dataset's ID, or a result's.
    pub dataset: String,
    /// The frame, from 0.
    #[serde(default)]
    pub frame: u64,
    /// The recipe the frame is read through: raw, as the camera took it, if not given.
    #[serde(default)]
    pub recipe: Option<String>,
    /// The pyramid's name: the dataset's, and the frame's number, if not given.
    #[serde(default)]
    pub name: Option<String>,
    /// The rows written at once: as many as a region holds, in whole chunks of 512 when it
    /// holds as many, if not given.
    #[serde(default)]
    pub band_rows: Option<u32>,
}

/// The workflow.
pub struct Pyramid;

impl Workflow for Pyramid {
    type Params = Params;

    fn descriptor(&self) -> WorkflowDescriptor {
        WorkflowDescriptor::new(
            "zoom.pyramid",
            "Makes a frame of a dataset or a result, raw or through a recipe, into a large pyramid, for deep zoom.",
        )
    }

    fn check(&self, params: &Params) -> Result<(), String> {
        if params
            .recipe
            .as_deref()
            .is_some_and(|r| r.trim().is_empty())
        {
            return Err("a recipe of no name".into());
        }
        if params.name.as_deref().is_some_and(|n| n.trim().is_empty()) {
            return Err("a pyramid of no name".into());
        }
        if params.band_rows == Some(0) {
            return Err("bands of 0 rows".into());
        }
        Ok(())
    }

    fn run(&self, instrument: &Instrument<'_>, params: Params) -> Result<Value, Stop> {
        let about = instrument.dataset_info(&params.dataset)?;
        let n = params.frame;
        if n >= about.frames {
            return Err(format!("frame {n} of a dataset of {}", about.frames).into());
        }
        instrument.progress(0.0, "reading the frame")?;
        let (frame, read) = match &params.recipe {
            Some(recipe) => (
                instrument.read_frame_through(&about.id, n, recipe)?,
                format!("through {recipe}"),
            ),
            None => (instrument.read_frame(&about.id, n)?, "raw".to_owned()),
        };
        let name = params.name.unwrap_or_else(|| named(&about.name, n));
        let asked = params.band_rows;
        let pyramid = |size: [u32; 2], channels: u32, sample: SampleType| {
            let channels = match channels {
                1 | 3 => channels as u8,
                _ => {
                    return Err(Stop::from(format!(
                        "frame {n} {read} is in {channels} channels: a pyramid takes 1 or 3"
                    )));
                }
            };
            let mut new = NewPyramid::new(&name, size, channels, sample)
                .summary(&format!("Frame {n} of {}, {read}.", about.name))
                .dataset(&about.id);
            if about.pixel_size_um > 0.0 {
                new = new.pixel_size_um(about.pixel_size_um);
            }
            Ok(new)
        };
        let (made, look) = match frame.image()? {
            Input::Raw(raw) => {
                let white = (raw.bits < 16).then(|| json!({ "white": (1u32 << raw.bits) - 1 }));
                (write(instrument, &raw.sites, &pyramid, asked)?, white)
            }
            Input::U8(image) => (write(instrument, &image, &pyramid, asked)?, None),
            Input::U16(image) => (write(instrument, &image, &pyramid, asked)?, None),
            Input::F32(image) => (write(instrument, &image, &pyramid, asked)?, None),
            _ => return Err(format!("frame {n} {read} isn't a picture").into()),
        };
        Ok(json!({
            "pyramid": made.id,
            "size": made.size,
            "channels": made.channels,
            "sample": made.sample,
            "bands": made.bands,
            "look": look,
        }))
    }
}

/// A pyramid's name by default: `dataset`'s, cut short to leave room, and frame `n`'s number.
fn named(dataset: &str, n: u64) -> String {
    let frame = format!(", frame {n}");
    let room = NAME.saturating_sub(frame.chars().count());
    dataset.chars().take(room).collect::<String>() + &frame
}

/// A sample type a pyramid may hold.
trait Sample: Copy {
    const TYPE: SampleType;
    fn pixels(samples: &[Self]) -> Pixels<'_>;
}

impl Sample for u8 {
    const TYPE: SampleType = SampleType::U8;
    fn pixels(samples: &[u8]) -> Pixels<'_> {
        Pixels::U8(samples)
    }
}

impl Sample for u16 {
    const TYPE: SampleType = SampleType::U16;
    fn pixels(samples: &[u16]) -> Pixels<'_> {
        Pixels::U16(samples)
    }
}

impl Sample for f32 {
    const TYPE: SampleType = SampleType::F32;
    fn pixels(samples: &[f32]) -> Pixels<'_> {
        Pixels::F32(samples)
    }
}

/// A pyramid made.
struct Made {
    id: String,
    size: [u32; 2],
    channels: u32,
    sample: SampleType,
    bands: u32,
}

/// The rows of a band, of rows of `row` bytes: `asked`, or as many as a region holds, in whole
/// chunks of [`CHUNK`] rows when it holds as many. An error for more than a region holds.
pub fn band_rows(row: usize, asked: Option<u32>) -> Result<u32, String> {
    let most = u32::try_from(MAX_REGION_BYTES / row.max(1))
        .unwrap_or(u32::MAX)
        .max(1);
    match asked {
        Some(rows) if rows > most => Err(format!(
            "bands of {rows} rows of {row} bytes: a region holds {most}"
        )),
        Some(rows) => Ok(rows),
        None if most >= CHUNK => Ok(most / CHUNK * CHUNK),
        None => Ok(most),
    }
}

/// The bands of a picture `height` high, `rows` at a time, the last what is left.
pub fn bands(height: u32, rows: u32) -> impl Iterator<Item = Range<u32>> {
    (0..height)
        .step_by(rows.max(1) as usize)
        .map(move |top| top..top.saturating_add(rows).min(height))
}

/// `image` written as the pyramid that `pyramid` describes, a band of `asked` rows at a time,
/// or of as many as a region holds.
fn write<T: Sample>(
    instrument: &Instrument<'_>,
    image: &Image<'_, T>,
    pyramid: &dyn Fn([u32; 2], u32, SampleType) -> Result<NewPyramid, Stop>,
    asked: Option<u32>,
) -> Result<Made, Stop> {
    let size = [image.width(), image.height()];
    let channels = image.channels();
    let new = pyramid(size, channels, T::TYPE)?;
    let row = size[0] as usize * channels as usize;
    let rows = band_rows(row * size_of::<T>(), asked)?;
    let artifact = instrument.artifacts().begin_by_regions(&new)?;
    let (mut band, mut written) = (Vec::new(), 0);
    for rows in bands(size[1], rows) {
        band.clear();
        for y in rows.clone() {
            band.extend_from_slice(image.row(y));
        }
        artifact.region(
            [0, rows.start],
            [size[0], rows.len() as u32],
            T::pixels(&band),
        )?;
        written += 1;
        let done = f64::from(rows.end) / f64::from(size[1]);
        instrument.progress(done, &format!("{} of {} rows", rows.end, size[1]))?;
    }
    Ok(Made {
        id: artifact.finish()?,
        size,
        channels,
        sample: T::TYPE,
        bands: written,
    })
}

tetera_ext_sdk::export!(workflows: [Pyramid]);

#[cfg(test)]
mod tests;
