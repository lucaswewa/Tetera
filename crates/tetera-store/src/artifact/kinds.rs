//! The kinds of artifact, and each one's checks.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use std::collections::BTreeSet;
use tetera_core::{Error, Result};

/// The longest name, in characters.
pub const MAX_NAME: usize = 64;
/// The longest summary, in characters.
pub const MAX_SUMMARY: usize = 1_000;
/// The longest side of an image, pixels, and the most planes of a volume.
pub const MAX_SIDE: u32 = 1 << 20;
/// The most samples in one part: an image, a level, or a plane.
pub const MAX_SAMPLES: u64 = 1 << 30;
/// The most bytes of pixels in one region of a pyramid written by regions: 2,048 × 2,048
/// pixels in colour, as 32-bit floats, are 48 MiB.
pub const MAX_REGION_BYTES: u64 = 64 << 20;
/// A deep-zoom tile's side, pixels. A pyramid written by regions has levels down to the first
/// that fits one tile.
pub const TILE: u32 = 256;
/// The side of an image's and a pyramid's chunks, pixels, with all their channels: a deep-zoom
/// tile reads one.
pub const CHUNK: u32 = 2 * TILE;
/// The most levels of a pyramid, or of a volume.
pub const MAX_LEVELS: usize = 24;
/// A volume has levels down to the first whose sides are each this many voxels or fewer
/// (P3.07a).
pub const VOLUME_SIDE: u32 = 256;
/// The most columns of a table.
pub const MAX_COLUMNS: usize = 256;
/// The most rows of a table.
pub const MAX_ROWS: usize = 1_000_000;
/// The most shapes, and the most points in all of them.
pub const MAX_SHAPES: usize = 100_000;
/// The most points in all the shapes.
pub const MAX_POINTS: usize = 1_000_000;
/// The longest report, bytes.
pub const MAX_REPORT: usize = 1 << 20;
/// The largest report's page, bytes: its pictures are in it (P4.10d).
pub const MAX_PAGE: usize = 64 << 20;

/// A kind of artifact.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// An image.
    Image,
    /// An image in levels, each smaller than the one before, for deep zoom.
    Pyramid,
    /// A volume: planes, one above the other.
    Volume,
    /// A table.
    Table,
    /// Shapes on a frame.
    Annotations,
    /// A section of a report.
    Report,
}

/// The type of an image's samples.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SampleType {
    /// 8 bits.
    U8,
    /// 16 bits.
    U16,
    /// 32-bit floats.
    F32,
}

/// An artifact to make.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NewArtifact {
    /// Its name.
    pub name: String,
    /// What it is, in a sentence.
    #[serde(default)]
    pub summary: String,
    /// The dataset's frame that it is about, if it is about one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frame: Option<u64>,
    /// What it holds.
    pub contents: Contents,
}

/// What an artifact holds: pixels aside, which are given part by part.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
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
    /// An image in levels, the largest first: given a level at a time, a part each; or written
    /// by regions of its largest level, from which the store makes the others (P3.02d).
    Pyramid {
        /// Each level's width and height, pixels. Left out when it is written by regions: the
        /// store makes them, as [`halving`] says.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        levels: Vec<[u32; 2]>,
        /// Its largest level's width and height, pixels, when it is written by regions.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        size: Option<[u32; 2]>,
        /// Its channels, interleaved.
        channels: u8,
        /// Its samples' type.
        sample: SampleType,
        /// A pixel's side at the sample in the largest level, µm, if it is known.
        #[serde(default)]
        pixel_size_um: Option<f64>,
    },
    /// A volume, its planes a part each, from the lowest z. The store makes its smaller levels
    /// when it is finished (P3.07a).
    Volume {
        /// Its width, pixels.
        width: u32,
        /// Its height, pixels.
        height: u32,
        /// Its planes.
        planes: u32,
        /// Its channels, interleaved: 1 for grey, as before P3.07a; 3 for red, green and blue.
        #[serde(default = "grey")]
        channels: u8,
        /// Its samples' type.
        sample: SampleType,
        /// A pixel's side at the sample, µm, if it is known.
        #[serde(default)]
        pixel_size_um: Option<f64>,
        /// From one plane to the next, µm, if it is known.
        #[serde(default)]
        z_step_um: Option<f64>,
        /// Its levels, the finest first, as [`volume_levels`] makes them: never given, as the
        /// store makes them. A volume kept before P3.07a has none.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        levels: Vec<VolumeLevel>,
    },
    /// A table.
    Table {
        /// Its columns.
        columns: Vec<Column>,
        /// Its rows: in each, a cell for each column, null where there is no value.
        rows: Vec<Vec<Value>>,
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
        /// The ids of the artifacts it shows, of the same dataset.
        #[serde(default)]
        shows: Vec<String>,
    },
    /// A report made whole (P4.10d): one HTML page holding everything it shows, kept as a
    /// `report` artifact's `report.html`.
    Page {
        /// The page.
        html: String,
        /// The ids of the artifacts it shows, of the same dataset.
        #[serde(default)]
        shows: Vec<String>,
    },
}

/// Whether a report shows each of `shows` once.
fn shown_once(shows: &[String]) -> Result<()> {
    let mut seen = BTreeSet::new();
    match shows.iter().find(|id| !seen.insert(*id)) {
        Some(id) => Err(bad(format!("a report that shows {id} twice"))),
        None => Ok(()),
    }
}

/// A volume's channels when they aren't given.
fn grey() -> u8 {
    1
}

/// One of a volume's levels (P3.07a).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VolumeLevel {
    /// Its width, height and depth, voxels.
    pub size: [u32; 3],
    /// How many of the finest level's voxels each of its own spans, across, down and deep.
    pub scale: [u32; 3],
}

/// A table's column.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Column {
    /// Its name.
    pub name: String,
    /// What its cells hold.
    #[serde(rename = "type")]
    pub ty: CellType,
    /// Its unit, such as `µm`, if it has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unit: Option<String>,
    /// What it is, in a sentence.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub summary: String,
}

/// What a column's cells hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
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

impl CellType {
    /// Whether `cell` is one, or has no value.
    fn holds(self, cell: &Value) -> bool {
        cell.is_null()
            || match self {
                Self::Number => cell.is_number(),
                Self::Integer => cell.is_i64() || cell.is_u64(),
                Self::Text => cell.is_string(),
                Self::Boolean => cell.is_boolean(),
            }
    }
}

/// A shape, in pixels from the frame's top left corner.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Shape {
    /// Where it is.
    pub at: Place,
    /// What it is of.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    /// What else is known of it: numbers, text, true or false.
    #[serde(default, skip_serializing_if = "Map::is_empty")]
    pub properties: Map<String, Value>,
}

/// Where a shape is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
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

/// A part's samples: an image's, a level's or a plane's, row by row, its channels interleaved.
#[derive(Debug, Clone, PartialEq)]
pub enum Pixels {
    /// 8 bits.
    U8(Vec<u8>),
    /// 16 bits.
    U16(Vec<u16>),
    /// 32-bit floats.
    F32(Vec<f32>),
}

impl SampleType {
    /// A sample's bytes.
    pub fn bytes(self) -> u64 {
        match self {
            Self::U8 => 1,
            Self::U16 => 2,
            Self::F32 => 4,
        }
    }
}

impl Pixels {
    /// How many there are.
    pub(crate) fn len(&self) -> usize {
        match self {
            Self::U8(s) => s.len(),
            Self::U16(s) => s.len(),
            Self::F32(s) => s.len(),
        }
    }

    /// Their type.
    pub fn sample(&self) -> SampleType {
        match self {
            Self::U8(_) => SampleType::U8,
            Self::U16(_) => SampleType::U16,
            Self::F32(_) => SampleType::F32,
        }
    }
}

fn bad(why: impl Into<String>) -> Error {
    Error::invalid_argument(why)
}

/// Whether `name` is a name: 1 to [`MAX_NAME`] characters, none of them a control character.
fn check_name(what: &str, name: &str) -> Result<()> {
    let n = name.chars().count();
    if !(1..=MAX_NAME).contains(&n) || name.chars().any(char::is_control) {
        return Err(bad(format!(
            "{what}, {name:?}: 1 to {MAX_NAME} characters, and no control characters"
        )));
    }
    Ok(())
}

/// Whether `length`, if it is given, is one.
fn check_length(what: &str, length: Option<f64>) -> Result<()> {
    match length {
        Some(l) if !(l.is_finite() && l > 0.0) => Err(bad(format!("{what} of {l} µm"))),
        _ => Ok(()),
    }
}

/// Whether a picture of `width` × `height` pixels of `channels` can be: of any number of samples.
fn check_sides(width: u32, height: u32, channels: u8) -> Result<()> {
    if !(1..=MAX_SIDE).contains(&width) || !(1..=MAX_SIDE).contains(&height) {
        return Err(bad(format!(
            "{width} × {height} pixels: each side is between 1 and {MAX_SIDE}"
        )));
    }
    if channels != 1 && channels != 3 {
        return Err(bad(format!("{channels} channels: there are 1 or 3")));
    }
    Ok(())
}

/// The same, for a part held whole: of at most [`MAX_SAMPLES`] samples.
fn check_size(width: u32, height: u32, channels: u8) -> Result<()> {
    check_sides(width, height, channels)?;
    if u64::from(width) * u64::from(height) * u64::from(channels) > MAX_SAMPLES {
        return Err(bad(format!(
            "{width} × {height} pixels of {channels}: at most {MAX_SAMPLES} samples"
        )));
    }
    Ok(())
}

fn check_table(columns: &[Column], rows: &[Vec<Value>]) -> Result<()> {
    if !(1..=MAX_COLUMNS).contains(&columns.len()) || rows.len() > MAX_ROWS {
        return Err(bad(format!(
            "a table of {} columns and {} rows: 1 to {MAX_COLUMNS} columns, and at most {MAX_ROWS} rows",
            columns.len(),
            rows.len()
        )));
    }
    let mut names = BTreeSet::new();
    for column in columns {
        check_name("a column's name", &column.name)?;
        if !names.insert(&column.name) {
            return Err(bad(format!("two columns named {:?}", column.name)));
        }
    }
    for (n, row) in rows.iter().enumerate() {
        if row.len() != columns.len() {
            return Err(bad(format!(
                "row {n} has {} cells, and the table {} columns",
                row.len(),
                columns.len()
            )));
        }
        for (column, cell) in columns.iter().zip(row) {
            if !column.ty.holds(cell) {
                return Err(bad(format!(
                    "row {n}, column {:?}: {cell} isn't of type {}",
                    column.name,
                    json!(column.ty).as_str().unwrap_or_default()
                )));
            }
        }
    }
    Ok(())
}

impl Place {
    /// How many points it takes, after checking that it is in a frame of `width` × `height`.
    fn check(&self, width: u32, height: u32) -> Result<usize> {
        let inside = |x: f64, y: f64| {
            if (0.0..=f64::from(width)).contains(&x) && (0.0..=f64::from(height)).contains(&y) {
                Ok(())
            } else {
                Err(bad(format!(
                    "{x}, {y} isn't in a frame of {width} × {height}"
                )))
            }
        };
        let all = |points: &[[f64; 2]], least: usize| {
            if points.len() < least {
                return Err(bad(format!(
                    "{} points: there are {least} or more",
                    points.len()
                )));
            }
            points.iter().try_for_each(|p| inside(p[0], p[1]))?;
            Ok(points.len())
        };
        match self {
            Self::Point { x, y } => inside(*x, *y).map(|()| 1),
            Self::Line { points } => all(points, 2),
            Self::Polygon { points } => all(points, 3),
            Self::Box {
                x,
                y,
                width: w,
                height: h,
            } => {
                if !(*w > 0.0 && *h > 0.0) {
                    return Err(bad(format!("a box of {w} × {h}")));
                }
                inside(*x, *y)?;
                inside(x + w, y + h).map(|()| 2)
            }
        }
    }
}

/// Whether `shapes` may be annotations of a frame of `width` × `height`: each within it, a line of
/// two points or more, a polygon of three, a box not empty; each label no longer than a name, and
/// each property a number, text, true or false; no more shapes, nor points, than an artifact may
/// hold.
pub fn check_shapes(width: u32, height: u32, shapes: &[Shape]) -> Result<()> {
    // Shapes take no pixels, so their frame may be as large as a pyramid's (P3.02d).
    check_sides(width, height, 1)?;
    if shapes.len() > MAX_SHAPES {
        return Err(bad(format!(
            "{} shapes: at most {MAX_SHAPES}",
            shapes.len()
        )));
    }
    let mut points = 0;
    for (n, shape) in shapes.iter().enumerate() {
        let of = |why: Error| bad(format!("shape {n}: {}", why.message()));
        points += shape.at.check(width, height).map_err(of)?;
        if shape.label.chars().count() > MAX_NAME {
            return Err(bad(format!(
                "shape {n}: a label of more than {MAX_NAME} characters"
            )));
        }
        let odd = |v: &Value| v.is_array() || v.is_object();
        if let Some((name, _)) = shape.properties.iter().find(|(_, v)| odd(v)) {
            return Err(bad(format!(
                "shape {n}: property {name:?} is a list or an object"
            )));
        }
    }
    if points > MAX_POINTS {
        return Err(bad(format!(
            "{points} points in the shapes: at most {MAX_POINTS}"
        )));
    }
    Ok(())
}

impl NewArtifact {
    /// Whether it makes an artifact: its name, and what it holds.
    pub fn check(&self) -> Result<()> {
        check_name("an artifact's name", &self.name)?;
        if self.summary.chars().count() > MAX_SUMMARY {
            return Err(bad(format!(
                "a summary of more than {MAX_SUMMARY} characters"
            )));
        }
        self.contents
            .check()
            .map_err(|e| bad(format!("artifact {:?}: {}", self.name, e.message())))
    }
}

/// The levels of a pyramid whose largest is `size`: each half the one before, rounded up, until
/// one fits a [`TILE`].
pub fn halving(size: [u32; 2]) -> Vec<[u32; 2]> {
    let mut levels = vec![size];
    let [mut w, mut h] = size;
    while w.max(h) > TILE {
        (w, h) = (w.div_ceil(2), h.div_ceil(2));
        levels.push([w, h]);
    }
    levels
}

/// The levels of a volume of `size` voxels, the finest first: x and y halved at each level,
/// rounded up, and z too once the voxels are near cubes, their depth less than √2 times their
/// side; down to the first level whose sides are each [`VOLUME_SIDE`] or fewer, or to
/// [`MAX_LEVELS`]. A voxel whose side, `pixel_um`, or depth, `z_step_um`, isn't known is taken
/// for a cube.
pub fn volume_levels(
    size: [u32; 3],
    pixel_um: Option<f64>,
    z_step_um: Option<f64>,
) -> Vec<VolumeLevel> {
    let (side, depth) = pixel_um.zip(z_step_um).unwrap_or((1.0, 1.0));
    let mut levels = vec![VolumeLevel {
        size,
        scale: [1, 1, 1],
    }];
    while let Some(&VolumeLevel {
        size: [w, h, d],
        scale: [sx, sy, sz],
    }) = levels.last()
    {
        if [w, h, d].iter().all(|&n| n <= VOLUME_SIDE) || levels.len() == MAX_LEVELS {
            break;
        }
        // Halving the depth too keeps its ratio to the side nearer 1 once it is under √2.
        let cube = depth * f64::from(sz) < std::f64::consts::SQRT_2 * side * f64::from(sx);
        let deeper = cube && d > 1;
        levels.push(VolumeLevel {
            size: [
                w.div_ceil(2),
                h.div_ceil(2),
                if deeper { d.div_ceil(2) } else { d },
            ],
            scale: [2 * sx, 2 * sy, if deeper { 2 * sz } else { sz }],
        });
    }
    levels
}

impl Contents {
    /// A pyramid's size, if it is written by regions.
    pub fn by_regions(&self) -> Option<[u32; 2]> {
        match self {
            Self::Pyramid { size, .. } => *size,
            _ => None,
        }
    }

    /// The same with the levels that the store makes: a pyramid written by regions described by
    /// its levels instead of its size, and a volume's levels (P3.07a).
    pub(crate) fn with_levels(mut self) -> Self {
        match &mut self {
            Self::Pyramid { levels, size, .. } => {
                if let Some(size) = size.take() {
                    *levels = halving(size);
                }
            }
            Self::Volume {
                width,
                height,
                planes,
                pixel_size_um,
                z_step_um,
                levels,
                ..
            } => {
                *levels = volume_levels([*width, *height, *planes], *pixel_size_um, *z_step_um);
            }
            _ => {}
        }
        self
    }

    /// Its kind.
    pub fn kind(&self) -> Kind {
        match self {
            Self::Image { .. } => Kind::Image,
            Self::Pyramid { .. } => Kind::Pyramid,
            Self::Volume { .. } => Kind::Volume,
            Self::Table { .. } => Kind::Table,
            Self::Annotations { .. } => Kind::Annotations,
            Self::Report { .. } | Self::Page { .. } => Kind::Report,
        }
    }

    fn check(&self) -> Result<()> {
        match self {
            Self::Image {
                width,
                height,
                channels,
                pixel_size_um,
                ..
            } => {
                check_length("a pixel", *pixel_size_um)?;
                check_size(*width, *height, *channels)
            }
            Self::Pyramid {
                levels,
                size,
                channels,
                pixel_size_um,
                ..
            } => {
                check_length("a pixel", *pixel_size_um)?;
                match size {
                    Some(_) if !levels.is_empty() => {
                        return Err(bad(
                            "a pyramid written by regions has its size, and no levels: the store makes them",
                        ));
                    }
                    Some([w, h]) => return check_sides(*w, *h, *channels),
                    None => {}
                }
                if !(1..=MAX_LEVELS).contains(&levels.len()) {
                    return Err(bad(format!("{} levels: 1 to {MAX_LEVELS}", levels.len())));
                }
                for [w, h] in levels {
                    check_size(*w, *h, *channels)?;
                }
                for pair in levels.windows(2) {
                    let ([w, h], [next_w, next_h]) = (pair[0], pair[1]);
                    if next_w > w || next_h > h || (next_w, next_h) == (w, h) {
                        return Err(bad(format!(
                            "a level of {next_w} × {next_h} after one of {w} × {h}: each is smaller"
                        )));
                    }
                }
                Ok(())
            }
            Self::Volume {
                width,
                height,
                planes,
                channels,
                pixel_size_um,
                z_step_um,
                levels,
                ..
            } => {
                check_length("a pixel", *pixel_size_um)?;
                check_length("a z step", *z_step_um)?;
                if !levels.is_empty() {
                    return Err(bad(
                        "a volume is given without its levels: the store makes them",
                    ));
                }
                if !(1..=MAX_SIDE).contains(planes) {
                    return Err(bad(format!("{planes} planes: 1 to {MAX_SIDE}")));
                }
                check_size(*width, *height, *channels)
            }
            Self::Table { columns, rows } => check_table(columns, rows),
            Self::Annotations {
                width,
                height,
                shapes,
            } => check_shapes(*width, *height, shapes),
            Self::Report { markdown, shows } => {
                if markdown.len() > MAX_REPORT {
                    return Err(bad(format!(
                        "a report of {} bytes: at most {MAX_REPORT}",
                        markdown.len()
                    )));
                }
                shown_once(shows)
            }
            Self::Page { html, shows } => {
                if html.len() > MAX_PAGE {
                    return Err(bad(format!(
                        "a report's page of {} bytes: at most {MAX_PAGE}",
                        html.len()
                    )));
                }
                shown_once(shows)
            }
        }
    }

    /// The parts its pixels come in: none for a kind that has no pixels.
    pub fn parts(&self) -> u32 {
        match self {
            Self::Image { .. } => 1,
            Self::Pyramid { levels, .. } => levels.len() as u32,
            Self::Volume { planes, .. } => *planes,
            _ => 0,
        }
    }

    /// Part `part`'s width, height, channels and samples' type.
    pub fn part(&self, part: u32) -> Result<([u32; 2], u8, SampleType)> {
        let none = || {
            bad(format!(
                "part {part} of {}, which has {}",
                json!(self.kind()).as_str().unwrap_or_default(),
                self.parts()
            ))
        };
        if part >= self.parts() {
            return Err(none());
        }
        match self {
            Self::Image {
                width,
                height,
                channels,
                sample,
                ..
            } => Ok(([*width, *height], *channels, *sample)),
            Self::Pyramid {
                levels,
                channels,
                sample,
                ..
            } => Ok((levels[part as usize], *channels, *sample)),
            Self::Volume {
                width,
                height,
                channels,
                sample,
                ..
            } => Ok(([*width, *height], *channels, *sample)),
            _ => Err(none()),
        }
    }

    /// Whether `pixels` are its part `part`.
    pub fn check_part(&self, part: u32, pixels: &Pixels) -> Result<()> {
        let ([w, h], channels, sample) = self.part(part)?;
        let samples = w as usize * h as usize * usize::from(channels);
        if pixels.len() != samples || pixels.sample() != sample {
            return Err(bad(format!(
                "part {part} has {} samples of type {:?}: it takes {samples} of type {sample:?}",
                pixels.len(),
                pixels.sample()
            )));
        }
        Ok(())
    }

    /// What it holds, in short: without a table's rows, the shapes or the text.
    pub fn about(&self) -> Value {
        match self {
            Self::Table { columns, rows } => json!({ "columns": columns, "rows": rows.len() }),
            Self::Annotations {
                width,
                height,
                shapes,
            } => json!({ "width": width, "height": height, "shapes": shapes.len() }),
            Self::Report { shows, .. } | Self::Page { shows, .. } => json!({ "shows": shows }),
            pixels => {
                let mut about = json!(pixels);
                if let Some(about) = about.as_object_mut() {
                    about.remove("kind");
                }
                about
            }
        }
    }
}

/// `columns` and `rows` as CSV (RFC 4180): the names, and then a line for each row. A cell with
/// no value is empty; empty text is in quotes.
pub fn csv(columns: &[Column], rows: &[Vec<Value>]) -> String {
    fn text(out: &mut String, s: &str) {
        if s.is_empty() || s.contains([',', '"', '\r', '\n']) {
            out.push('"');
            out.push_str(&s.replace('"', "\"\""));
            out.push('"');
        } else {
            out.push_str(s);
        }
    }
    let mut out = String::new();
    for (n, column) in columns.iter().enumerate() {
        if n > 0 {
            out.push(',');
        }
        text(&mut out, &column.name);
    }
    out.push_str("\r\n");
    for row in rows {
        for (n, cell) in row.iter().enumerate() {
            if n > 0 {
                out.push(',');
            }
            match cell {
                Value::Null => {}
                Value::String(s) => text(&mut out, s),
                other => out.push_str(&other.to_string()),
            }
        }
        out.push_str("\r\n");
    }
    out
}

/// `text`, as [`csv`] writes it, as rows of cells: a quoted cell's quotes doubled within it, and
/// its commas and line ends its own.
pub fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let (mut rows, mut row, mut cell) = (Vec::new(), Vec::new(), String::new());
    let mut chars = text.chars().peekable();
    let mut quoted = false;
    while let Some(c) = chars.next() {
        match (quoted, c) {
            (true, '"') if chars.peek() == Some(&'"') => {
                cell.push('"');
                chars.next();
            }
            (_, '"') => quoted = !quoted,
            (false, ',') => row.push(std::mem::take(&mut cell)),
            (false, '\r') => {}
            (false, '\n') => {
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
            }
            (_, c) => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows
}
