//! Artifacts (P2.07a′, ADR-0030): outputs of known kinds, made by a node or a workflow, and kept
//! by the host with what it made.
//!
//! - **Begin** one with what it holds, a [`NewArtifact`]. It is checked at once.
//! - **Give its pixels,** if its kind has some: an image in one part, a pyramid's levels, a
//!   volume's planes. A workflow's volume is written to disk plane by plane, as each is given,
//!   so it may be larger than memory; the host makes its smaller levels when it is finished
//!   (P3.07a).
//! - **Or, for a pyramid larger than memory,** begin it by its size alone, a [`NewPyramid`],
//!   and give it by regions of its largest level, in any order (API 1.1). The host writes each
//!   as it comes, and makes the smaller levels when it is finished. Only a workflow may.
//! - **Finish** it. One that is dropped before that isn't kept.
//! - **A node's** are kept with its batch's result. In the live view they are checked, and
//!   dropped.
//! - **A workflow's** are kept with the dataset it names (API 1.1), or else with the one it is
//!   making, or the last one it finished. A workflow without the instrument must name one.
//!
//! ```no_run
//! # use tetera_ext_sdk::{Host, artifact::*};
//! # fn run(host: &Host<'_>) -> Result<(), String> {
//! let columns = vec![Column::number("area", "µm²")];
//! let rows = vec![vec![31.5.into()], vec![28.0.into()]];
//! host.artifacts()
//!     .begin(&NewArtifact::new("cells", Contents::Table { columns, rows }))?
//!     .finish()?;
//! # Ok(())
//! # }
//! ```

use crate::abi::{Ctx, HostTable, Kind, Status, Str, Value};
use crate::instrument::Stop;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A table's cell, or a shape's property: a number, text, true or false, or null for no value.
pub use serde_json::Value as Cell;

/// The most artifacts that one run of a node makes, and the most that a workflow has begun and
/// not finished.
pub const MAX_ARTIFACTS: usize = 64;

/// The most bytes of pixels in one region of a pyramid written by regions: 2,048 × 2,048 pixels
/// in colour, as 32-bit floats, are 48 MiB.
pub const MAX_REGION_BYTES: usize = 64 << 20;

/// What an extension asks of the host.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "call", rename_all = "snake_case", deny_unknown_fields)]
pub enum Request {
    /// Begins an artifact: its id.
    Begin {
        /// What it is.
        artifact: serde_json::Value,
    },
    /// Gives part `part`'s pixels.
    Part {
        /// The artifact's id.
        id: String,
        /// Which part.
        part: u32,
    },
    /// Gives a region of a pyramid written by regions (API 1.1).
    Region {
        /// The artifact's id.
        id: String,
        /// Its top left on the largest level, pixels.
        at: [u32; 2],
        /// Its width and height, pixels.
        size: [u32; 2],
    },
    /// Finishes it.
    Finish {
        /// Its id.
        id: String,
    },
    /// Drops it.
    Drop {
        /// Its id.
        id: String,
    },
}

/// An artifact to make.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewArtifact {
    /// Its name, up to 64 characters.
    pub name: String,
    /// What it is, in a sentence.
    #[serde(default)]
    pub summary: String,
    /// The dataset's frame that it is about. The host sets a node's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<u64>,
    /// The dataset it is kept with: a workflow's only (API 1.1). A node's are kept with its
    /// frames'.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dataset: Option<String>,
    /// What it holds.
    pub contents: Contents,
}

impl NewArtifact {
    /// One named `name`, holding `contents`.
    pub fn new(name: &str, contents: Contents) -> Self {
        Self {
            name: name.to_owned(),
            summary: String::new(),
            frame: None,
            dataset: None,
            contents,
        }
    }

    /// The same, with a summary.
    pub fn summary(mut self, summary: &str) -> Self {
        summary.clone_into(&mut self.summary);
        self
    }

    /// The same, kept with dataset `dataset` (API 1.1): a workflow's only.
    pub fn dataset(mut self, dataset: &str) -> Self {
        self.dataset = Some(dataset.to_owned());
        self
    }
}

/// A pyramid to write by regions (API 1.1): its largest level, which may be far larger than
/// memory. The host makes the smaller levels when it is finished, each half the one before,
/// rounded up, until one fits a 256-pixel tile. A workflow's only.
#[derive(Debug, Clone, PartialEq)]
pub struct NewPyramid {
    /// Its name, up to 64 characters.
    pub name: String,
    /// What it is, in a sentence.
    pub summary: String,
    /// The dataset it is kept with, as [`NewArtifact`]'s.
    pub dataset: Option<String>,
    /// Its largest level's width and height, pixels: each at most 2^20.
    pub size: [u32; 2],
    /// Its channels, interleaved: 1 for grey, 3 for red, green and blue.
    pub channels: u8,
    /// Its samples' type.
    pub sample: SampleType,
    /// A pixel's side at the sample in the largest level, µm, if it is known.
    pub pixel_size_um: Option<f64>,
}

impl NewPyramid {
    /// One named `name`, whose largest level is `size` pixels of `channels` of `sample`.
    pub fn new(name: &str, size: [u32; 2], channels: u8, sample: SampleType) -> Self {
        Self {
            name: name.to_owned(),
            summary: String::new(),
            dataset: None,
            size,
            channels,
            sample,
            pixel_size_um: None,
        }
    }

    /// The same, with a summary.
    pub fn summary(mut self, summary: &str) -> Self {
        summary.clone_into(&mut self.summary);
        self
    }

    /// The same, kept with dataset `dataset`.
    pub fn dataset(mut self, dataset: &str) -> Self {
        self.dataset = Some(dataset.to_owned());
        self
    }

    /// The same, its pixels `um` µm on a side at the sample.
    pub fn pixel_size_um(mut self, um: f64) -> Self {
        self.pixel_size_um = Some(um);
        self
    }

    /// As the host is asked to begin it.
    fn json(&self) -> serde_json::Value {
        let mut json = serde_json::json!({
            "name": self.name,
            "summary": self.summary,
            "contents": {
                "kind": "pyramid",
                "size": self.size,
                "channels": self.channels,
                "sample": self.sample,
                "pixel_size_um": self.pixel_size_um,
            },
        });
        if let Some(dataset) = &self.dataset {
            json["dataset"] = dataset.as_str().into();
        }
        json
    }
}

/// What an artifact holds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Contents {
    /// An image, its pixels in one part.
    Image {
        /// Its width, pixels.
        width: u32,
        /// Its height, pixels.
        height: u32,
        /// Its channels, interleaved: 1 for grey, 3 for red, green and blue.
        channels: u8,
        /// Its samples' type.
        sample: SampleType,
        /// A pixel's side at the sample, µm, if it is known.
        #[serde(default)]
        pixel_size_um: Option<f64>,
    },
    /// An image in levels, a part each, the largest first.
    Pyramid {
        /// Each level's width and height, pixels.
        levels: Vec<[u32; 2]>,
        /// Its channels, interleaved.
        channels: u8,
        /// Its samples' type.
        sample: SampleType,
        /// A pixel's side at the sample in the largest level, µm, if it is known.
        #[serde(default)]
        pixel_size_um: Option<f64>,
    },
    /// A volume, its planes a part each, from the lowest z.
    Volume {
        /// Its width, pixels.
        width: u32,
        /// Its height, pixels.
        height: u32,
        /// Its planes.
        planes: u32,
        /// Its channels, interleaved: 1 for grey; 3 for red, green and blue (API 1.1).
        #[serde(default = "grey", skip_serializing_if = "is_grey")]
        channels: u8,
        /// Its samples' type.
        sample: SampleType,
        /// A pixel's side at the sample, µm, if it is known.
        #[serde(default)]
        pixel_size_um: Option<f64>,
        /// From one plane to the next, µm, if it is known.
        #[serde(default)]
        z_step_um: Option<f64>,
    },
    /// A table.
    Table {
        /// Its columns.
        columns: Vec<Column>,
        /// Its rows: in each, a cell for each column.
        rows: Vec<Vec<Cell>>,
    },
    /// Shapes on a frame.
    Annotations {
        /// The frame's width, pixels: no shape goes beyond it.
        width: u32,
        /// The frame's height, pixels.
        height: u32,
        /// The shapes.
        shapes: Vec<Shape>,
    },
    /// A section of a report.
    Report {
        /// Its text, in Markdown.
        markdown: String,
        /// The ids of the artifacts it shows, finished before it.
        #[serde(default)]
        shows: Vec<String>,
    },
}

/// A volume's channels when they aren't given.
fn grey() -> u8 {
    1
}

/// Whether a volume is grey: as a host of API 1.0 took it, without its channels.
#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde's `skip_serializing_if` passes a reference"
)]
fn is_grey(channels: &u8) -> bool {
    *channels == 1
}

/// The type of an image's samples.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SampleType {
    /// 8 bits.
    U8,
    /// 16 bits.
    U16,
    /// 32-bit floats.
    F32,
}

/// A table's column.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Column {
    /// Its name.
    pub name: String,
    /// What its cells hold.
    #[serde(rename = "type")]
    pub ty: CellType,
    /// Its unit, if it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// What it is, in a sentence.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub summary: String,
}

impl Column {
    /// Column `name` of cells of type `ty`, without a unit.
    pub fn new(name: &str, ty: CellType) -> Self {
        Self {
            name: name.to_owned(),
            ty,
            unit: None,
            summary: String::new(),
        }
    }

    /// Column `name` of numbers, in `unit`.
    pub fn number(name: &str, unit: &str) -> Self {
        Self {
            unit: Some(unit.to_owned()),
            ..Self::new(name, CellType::Number)
        }
    }
}

/// What a column's cells hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CellType {
    /// Numbers.
    Number,
    /// Whole numbers.
    Integer,
    /// Text.
    Text,
    /// True or false.
    Boolean,
}

/// A shape, in pixels from the frame's top left corner.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shape {
    /// Where it is.
    pub at: Place,
    /// What it is of.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    /// What else is known of it.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub properties: BTreeMap<String, Cell>,
}

/// Where a shape is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "shape", rename_all = "snake_case", deny_unknown_fields)]
pub enum Place {
    /// At a point.
    Point {
        /// Its x.
        x: f64,
        /// Its y.
        y: f64,
    },
    /// Along a line of two points or more.
    Line {
        /// Its points, each an x and a y.
        points: Vec<[f64; 2]>,
    },
    /// In a polygon of three points or more, closed from the last to the first.
    Polygon {
        /// Its points, each an x and a y.
        points: Vec<[f64; 2]>,
    },
    /// In a box.
    Box {
        /// Its left side.
        x: f64,
        /// Its top.
        y: f64,
        /// Its width.
        width: f64,
        /// Its height.
        height: f64,
    },
}

/// A part's samples, row by row, its channels interleaved.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pixels<'a> {
    /// 8 bits.
    U8(&'a [u8]),
    /// 16 bits.
    U16(&'a [u16]),
    /// 32-bit floats.
    F32(&'a [f32]),
}

impl Pixels<'_> {
    /// Lent to the host for a call, as one row.
    pub(crate) fn lend(&self) -> Result<Value, String> {
        let (kind, data, samples, size) = match self {
            Self::U8(s) => (Kind::U8, s.as_ptr().cast::<u8>(), s.len(), 1),
            Self::U16(s) => (Kind::U16, s.as_ptr().cast(), s.len(), 2),
            Self::F32(s) => (Kind::F32, s.as_ptr().cast(), s.len(), 4),
        };
        let width = u32::try_from(samples).map_err(|_| format!("{samples} samples in a part"))?;
        Ok(Value {
            kind,
            channels: 1,
            width,
            height: 1,
            stride: samples * size,
            data: data.cast_mut(),
            len: samples * size,
            ..Value::NONE
        })
    }
}

/// The artifacts of one run of a node, or of a workflow.
#[derive(Clone, Copy)]
pub struct Artifacts<'a> {
    table: &'a HostTable,
    ctx: Ctx,
}

impl<'a> Artifacts<'a> {
    pub(crate) fn new(table: &'a HostTable, ctx: Ctx) -> Self {
        Self { table, ctx }
    }

    fn ask(&self, request: &Request, pixels: Option<&Value>) -> Result<String, Stop> {
        let json = serde_json::to_string(request).map_err(|e| e.to_string())?;
        let pixels = pixels.map_or(std::ptr::null(), std::ptr::from_ref);
        let mut reply = Value::NONE.text;
        // SAFETY: the table and its context are the host's for this call; the request, the
        // pixels and the reply's place outlive it.
        let status =
            unsafe { (self.table.artifact)(self.ctx, Str::of(&json), pixels, &raw mut reply) };
        // SAFETY: the host lends the reply until the next call, and it is copied here.
        let reply = unsafe { reply.as_str() }.ok_or("the host's answer isn't UTF-8")?;
        match status {
            Status::OK => Ok(reply.to_owned()),
            Status::CANCELLED => Err(Stop::Cancelled),
            _ => Err(Stop::Failed(reply.to_owned())),
        }
    }

    /// Begins `artifact`, checked: refused with why.
    pub fn begin(&self, artifact: &NewArtifact) -> Result<Artifact<'a>, Stop> {
        let artifact = serde_json::to_value(artifact).map_err(|e| e.to_string())?;
        self.begun(artifact)
    }

    /// Begins `pyramid`, to give by [regions](Artifact::region) (API 1.1), checked: refused with
    /// why. A workflow's only.
    pub fn begin_by_regions(&self, pyramid: &NewPyramid) -> Result<Artifact<'a>, Stop> {
        self.begun(pyramid.json())
    }

    fn begun(&self, artifact: serde_json::Value) -> Result<Artifact<'a>, Stop> {
        Ok(Artifact {
            id: self.ask(&Request::Begin { artifact }, None)?,
            artifacts: *self,
            open: true,
        })
    }
}

/// An artifact, begun.
pub struct Artifact<'a> {
    artifacts: Artifacts<'a>,
    id: String,
    open: bool,
}

impl Artifact<'_> {
    /// Its id, which a report names to show it.
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Gives part `part`'s pixels: an image's only one, 0, a pyramid's level, a volume's plane.
    pub fn part(self, part: u32, pixels: Pixels<'_>) -> Result<Self, Stop> {
        let id = self.id.clone();
        let lent = pixels.lend()?;
        self.artifacts
            .ask(&Request::Part { id, part }, Some(&lent))?;
        Ok(self)
    }

    /// Gives a region of a pyramid [begun by regions](Artifacts::begin_by_regions): `pixels`,
    /// `size` wide and high, at `at` on its largest level, row by row, its channels
    /// interleaved; at most [`MAX_REGION_BYTES`]. Regions come in any order, and one over
    /// another takes its place.
    pub fn region(&self, at: [u32; 2], size: [u32; 2], pixels: Pixels<'_>) -> Result<(), Stop> {
        let id = self.id.clone();
        let lent = pixels.lend()?;
        self.artifacts
            .ask(&Request::Region { id, at, size }, Some(&lent))
            .map(drop)
    }

    /// Finishes it, every part or every pixel given: its id. A pyramid written by regions has
    /// its smaller levels made first.
    pub fn finish(mut self) -> Result<String, Stop> {
        let id = self.id.clone();
        self.artifacts.ask(&Request::Finish { id }, None)?;
        self.open = false;
        Ok(std::mem::take(&mut self.id))
    }
}

impl Drop for Artifact<'_> {
    fn drop(&mut self) {
        if self.open {
            let id = std::mem::take(&mut self.id);
            // The host drops what is left at the end anyway.
            let _ = self.artifacts.ask(&Request::Drop { id }, None);
        }
    }
}
