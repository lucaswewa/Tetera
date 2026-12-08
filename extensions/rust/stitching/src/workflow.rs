//! The workflow `stitch.mosaic` (P3.02e): a scan's tiles, each read through `raw-to-colour`,
//! placed by how their overlaps match, and blended into one picture, written as a pyramid a
//! band at a time; with a table of the tiles and one of the pairs.
//!
//! Memory stays bounded. To place the tiles, each is read once, and only the windows of it that
//! its pairs need are kept, each until its pair is matched. To blend them, each band of rows is
//! made from only the tiles over it, kept while they are needed, as many as fit.

use crate::mosaic::{Band, Colour, Layout};
use crate::{Fate, Frame, Options, Pair, Shift, Tile, Window, pairs, shift, solve, windows};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::ops::Range;
use tetera_ext_sdk::artifact::{
    CellType, Column, Contents, MAX_REGION_BYTES, NewArtifact, NewPyramid, SampleType,
};
use tetera_ext_sdk::instrument::DatasetAbout;
use tetera_ext_sdk::{Input, Instrument, Stop, Workflow, WorkflowDescriptor};

/// The most memory a band's sums take, in bytes: 16 a pixel.
const BAND_BYTES: usize = 256 << 20;

/// The most memory the tiles kept for blending take, in bytes.
const KEPT_BYTES: usize = 1 << 30;

/// The share of the progress that placing takes; blending takes the rest.
const PLACING: f64 = 0.4;

/// What to stitch, and how.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Params {
    /// The scan's dataset ID.
    pub dataset: String,
    /// The mosaic's name: the scan's, stitched, if not given.
    #[serde(default)]
    pub name: Option<String>,
    /// The recipe each tile is read through: one that gives 8-bit colour.
    #[serde(default = "raw_to_colour")]
    pub recipe: String,
    /// How far off the stage may be, in pixels along each axis.
    #[serde(default = "radius")]
    pub radius_px: f64,
    /// The rows of the mosaic blended at once: as many as 256 MiB holds, in whole chunks of
    /// 512, if not given.
    #[serde(default)]
    pub band_rows: Option<u32>,
}

fn raw_to_colour() -> String {
    "raw-to-colour".into()
}

fn radius() -> f64 {
    Options::default().radius
}

/// What a stitch says of its progress: the share of it done, from 0 to 1, and what it is
/// doing. [`Mosaic`]'s own run says it as the run's progress; a workflow that stitches within
/// its own run gives the stitch a share of its progress.
pub type Progress<'a> = &'a dyn Fn(f64, &str) -> Result<(), Stop>;

/// The workflow.
pub struct Mosaic;

impl Mosaic {
    /// Stitches as the workflow's run does, within another workflow's run: `params` checked as
    /// the host checks the workflow's, and the progress said through `progress`.
    pub fn run_with(
        instrument: &Instrument<'_>,
        params: Params,
        progress: Progress<'_>,
    ) -> Result<Value, Stop> {
        Mosaic.check(&params)?;
        let about = instrument.dataset_info(&params.dataset)?;
        let options = Options {
            radius: params.radius_px,
            ..Options::default()
        };
        let frames = expected(&about)?;
        let reader = Reader {
            instrument,
            about: &about,
            recipe: &params.recipe,
            progress,
        };
        let shifts = place(&reader, &frames, &options)?;
        let placed = solve(&frames, &shifts, &options);
        let layout = Layout::new(&placed.places, frames[0].size)?;
        let name = params
            .name
            .unwrap_or_else(|| format!("{}, stitched", about.name));
        let (mosaic, bands) = blend(&reader, &layout, &name, params.band_rows)?;
        let (tiles, pairs) = tables(instrument, &about, &frames, &layout, &placed.ties)?;
        let count = |f: fn(&Fate) -> bool| placed.ties.iter().filter(|t| f(&t.fate)).count();
        Ok(json!({
            "mosaic": mosaic,
            "tiles": tiles,
            "pairs": pairs,
            "size": layout.size,
            "pixel_size_um": about.geometry.pixel_size_um,
            "radius_px": options.radius,
            "places": layout.places,
            "used": count(|f| matches!(f, Fate::Used { .. })),
            "unsure": count(|f| matches!(f, Fate::Unsure)),
            "missed": count(|f| matches!(f, Fate::Missed { .. })),
            "bands": bands,
        }))
    }
}

impl Workflow for Mosaic {
    type Params = Params;

    fn descriptor(&self) -> WorkflowDescriptor {
        WorkflowDescriptor::new(
            "stitch.mosaic",
            "Stitches a scan's tiles into one picture: each placed by how its overlaps match its neighbours', and blended.",
        )
    }

    fn check(&self, params: &Params) -> Result<(), String> {
        if !(params.radius_px.is_finite() && params.radius_px > 0.0) {
            return Err(format!(
                "a radius of {} pixels: more than 0",
                params.radius_px
            ));
        }
        if params.band_rows == Some(0) {
            return Err("bands of 0 rows".into());
        }
        Ok(())
    }

    fn run(&self, instrument: &Instrument<'_>, params: Params) -> Result<Value, Stop> {
        Self::run_with(instrument, params, &|done, message| {
            instrument.progress(done, message)
        })
    }
}

/// Where the stage puts each of the scan's tiles, in pixels on the camera's axes from the
/// first: its µm turned into pixels by the geometry, which takes out the camera's angle.
pub fn expected(about: &DatasetAbout) -> Result<Vec<Frame>, Stop> {
    if about.frames == 0 || about.width == 0 || about.height == 0 {
        return Err(format!("dataset {} has no tiles to stitch", about.id).into());
    }
    let [[a, b], [c, d]] = about.geometry.camera_to_stage;
    let det = a * d - b * c;
    if !(det.is_finite() && det.abs() > 1e-12) {
        return Err(format!("the geometry's {:?} can't be undone", [[a, b], [c, d]]).into());
    }
    let at = |i: usize| {
        let p = about.each.get(i).and_then(|p| p.position);
        p.filter(|p| p.x.is_finite() && p.y.is_finite())
            .ok_or_else(|| Stop::from(format!("tile {i} has no stage position")))
    };
    let first = at(0)?;
    (0..about.frames as usize)
        .map(|i| {
            let p = at(i)?;
            let (x, y) = (p.x - first.x, p.y - first.y);
            Ok(Frame {
                expected: [(d * x - b * y) / det, (a * y - c * x) / det],
                size: [about.width as usize, about.height as usize],
            })
        })
        .collect()
}

/// What reads the scan's tiles.
struct Reader<'a> {
    instrument: &'a Instrument<'a>,
    about: &'a DatasetAbout,
    recipe: &'a str,
    progress: Progress<'a>,
}

impl Reader<'_> {
    /// Tile `i`, through the recipe, in 8-bit colour.
    fn colour(&self, i: usize) -> Result<Colour, Stop> {
        let (dataset, recipe) = (&self.about.id, self.recipe);
        let frame = self
            .instrument
            .read_frame_through(dataset, i as u64, recipe)?;
        let Input::U8(image) = frame.image()? else {
            return Err(format!("tile {i} through {recipe:?} isn't 8-bit").into());
        };
        let size = [image.width(), image.height()];
        if image.channels() != 3 || size != [self.about.width, self.about.height] {
            return Err(format!(
                "tile {i} through {recipe:?} is {} × {} in {} channels: {} × {} in colour was expected",
                size[0],
                size[1],
                image.channels(),
                self.about.width,
                self.about.height
            )
            .into());
        }
        let mut samples = Vec::with_capacity(size[0] as usize * size[1] as usize * 3);
        for row in image.rows() {
            samples.extend_from_slice(row);
        }
        Ok(Colour::new(size[0] as usize, size[1] as usize, samples)?)
    }
}

/// Each pair of neighbours' shift, the tiles read one at a time: of each, only the windows its
/// pairs need are kept, and each only until its pair is matched.
fn place(
    reader: &Reader<'_>,
    frames: &[Frame],
    options: &Options,
) -> Result<Vec<(Pair, Option<Shift>)>, Stop> {
    let pairs = pairs(frames);
    let cuts: Vec<[Window; 2]> = pairs
        .iter()
        .map(|p| windows(&frames[p.first], &frames[p.second], options))
        .collect();
    // Each pair's two windows, once read: its first's and its second's.
    let mut held: BTreeMap<usize, [Option<Tile>; 2]> = BTreeMap::new();
    let mut shifts = vec![None; pairs.len()];
    let n = frames.len();
    for (i, frame) in frames.iter().enumerate() {
        let colour = reader.colour(i)?;
        for (k, pair) in pairs.iter().enumerate() {
            for (side, tile) in [pair.first, pair.second].into_iter().enumerate() {
                if tile == i {
                    let window = cuts[k][side];
                    let corner = window.at.map(|v| v as f64);
                    let expected = frame.expected;
                    held.entry(k).or_default()[side] = Some(Tile {
                        picture: colour.grey(window),
                        expected: [expected[0] + corner[0], expected[1] + corner[1]],
                    });
                }
            }
        }
        // Each pair with both its windows is matched, and let go.
        let ready: Vec<usize> = held
            .iter()
            .filter(|(_, w)| w.iter().all(Option::is_some))
            .map(|(k, _)| *k)
            .collect();
        for k in ready {
            if let Some([Some(a), Some(b)]) = held.remove(&k) {
                let [wa, wb] = cuts[k];
                // Its windows' shift, less the difference of their corners.
                shifts[k] = shift(&a, &b, options).map(|s| Shift {
                    shift: [0, 1].map(|j| s.shift[j] - wb.at[j] as f64 + wa.at[j] as f64),
                    ..s
                });
            }
        }
        let message = format!("placing: tile {} of {n} read", i + 1);
        (reader.progress)(PLACING * (i + 1) as f64 / n as f64, &message)?;
    }
    Ok(pairs.into_iter().zip(shifts).collect())
}

/// How many rows a band of a mosaic `width` wide has, if not asked: as many as
/// [`BAND_BYTES`] holds, in whole chunks of 512, and at least one chunk.
pub fn band_rows(width: u32, asked: Option<u32>) -> u32 {
    asked.unwrap_or_else(|| {
        let rows = BAND_BYTES / (16 * width.max(1) as usize);
        (rows / 512).max(1) as u32 * 512
    })
}

/// A band of `rows` rows of a mosaic `width` wide, cut into regions of whole columns from the
/// left, each as wide as [`MAX_REGION_BYTES`] of colour allows, and at least a column.
pub fn regions(width: u32, rows: usize) -> impl Iterator<Item = Range<u32>> {
    let most = (MAX_REGION_BYTES / (3 * rows.max(1))).max(1) as u32;
    (0..width)
        .step_by(most as usize)
        .map(move |left| left..left.saturating_add(most).min(width))
}

/// The mosaic, blended a band at a time and written as a pyramid by regions: its ID, and how
/// many bands it took.
fn blend(
    reader: &Reader<'_>,
    layout: &Layout,
    name: &str,
    asked: Option<u32>,
) -> Result<(String, u32), Stop> {
    let instrument = reader.instrument;
    let about = reader.about;
    let [width, height] = layout.size;
    let pyramid = NewPyramid::new(name, layout.size, 3, SampleType::U8)
        .summary(&format!(
            "{} tiles of {} stitched, in 8-bit sRGB.",
            about.frames, about.name
        ))
        .dataset(&about.id)
        .pixel_size_um(about.geometry.pixel_size_um);
    let mosaic = instrument.artifacts().begin_by_regions(&pyramid)?;
    let rows = band_rows(width, asked);
    let mut kept: BTreeMap<usize, Colour> = BTreeMap::new();
    let mut bands = 0;
    for top in (0..height).step_by(rows as usize) {
        let band_rows = top..(top + rows).min(height);
        let over = layout.over(&band_rows);
        // A tile kept that isn't over this band is past: the bands go down.
        kept.retain(|i, _| over.contains(i));
        let mut band = Band::new(band_rows.clone(), width);
        for &i in &over {
            if let Some(colour) = kept.get(&i) {
                band.add(colour, layout.places[i]);
                continue;
            }
            let colour = reader.colour(i)?;
            band.add(&colour, layout.places[i]);
            let held: usize = kept.values().map(Colour::bytes).sum();
            if held + colour.bytes() <= KEPT_BYTES && layout.rows(i).end > band_rows.end {
                kept.insert(i, colour);
            }
        }
        for columns in regions(width, band_rows.len()) {
            let (left, size) = (
                columns.start,
                [columns.len() as u32, band_rows.len() as u32],
            );
            let pixels = band.pixels(columns);
            mosaic.region(
                [left, top],
                size,
                tetera_ext_sdk::artifact::Pixels::U8(&pixels),
            )?;
        }
        bands += 1;
        let done = f64::from(band_rows.end) / f64::from(height);
        let message = format!("blending: {} of {height} rows", band_rows.end);
        (reader.progress)(PLACING + (1.0 - PLACING) * done, &message)?;
    }
    Ok((mosaic.finish()?, bands))
}

/// The tables: each tile's place, and how far it is from the stage's; each pair's shift, its
/// confidence, and what became of it. Their IDs.
fn tables(
    instrument: &Instrument<'_>,
    about: &DatasetAbout,
    frames: &[Frame],
    layout: &Layout,
    ties: &[crate::Tie],
) -> Result<(String, String), Stop> {
    // The stage's places, moved as the solve's were, so that the two agree on average.
    let n = frames.len() as f64;
    let mean = |of: &dyn Fn(usize) -> f64| (0..frames.len()).map(of).sum::<f64>() / n;
    let moved = [0, 1].map(|k| mean(&|i| layout.places[i][k]) - mean(&|i| frames[i].expected[k]));
    let px = |name: &str| Column::number(name, "px");
    let columns = vec![
        Column::new("tile", CellType::Integer),
        Column::number("stage x", "µm"),
        Column::number("stage y", "µm"),
        px("x"),
        px("y"),
        px("from the stage x"),
        px("from the stage y"),
    ];
    let rows = (0..frames.len())
        .map(|i| {
            let stage = about.each[i].position.map_or([f64::NAN; 2], |p| [p.x, p.y]);
            let [x, y] = layout.places[i];
            let off = [0, 1].map(|k| layout.places[i][k] - frames[i].expected[k] - moved[k]);
            vec![
                i.into(),
                stage[0].into(),
                stage[1].into(),
                x.into(),
                y.into(),
                off[0].into(),
                off[1].into(),
            ]
        })
        .collect();
    let tiles = NewArtifact::new("tiles", Contents::Table { columns, rows })
        .summary("Where each tile lies in the mosaic, its top-left pixel, and how far that is from where the stage put it.")
        .dataset(&about.id);
    let tiles = instrument.artifacts().begin(&tiles)?.finish()?;
    let columns = vec![
        Column::new("first", CellType::Integer),
        Column::new("second", CellType::Integer),
        px("shift x"),
        px("shift y"),
        Column::number("confidence", ""),
        Column::new("fate", CellType::Text),
        px("miss"),
    ];
    let rows = ties
        .iter()
        .map(|t| {
            let (shift, confidence) = t
                .shift
                .map_or(([Value::Null, Value::Null], Value::Null), |s| {
                    (s.shift.map(Value::from), s.confidence.into())
                });
            let (fate, miss) = match t.fate {
                Fate::Used { miss } => ("used", miss.into()),
                Fate::Unsure => ("unsure", Value::Null),
                Fate::Missed { miss } => ("missed", miss.into()),
            };
            let [sx, sy] = shift;
            vec![
                t.pair.first.into(),
                t.pair.second.into(),
                sx,
                sy,
                confidence,
                fate.into(),
                miss,
            ]
        })
        .collect();
    let pairs = NewArtifact::new("pairs", Contents::Table { columns, rows })
        .summary("Each pair of neighbouring tiles: the second's shift from the first, how sure it is, and whether the places found use it.")
        .dataset(&about.id);
    let pairs = instrument.artifacts().begin(&pairs)?.finish()?;
    Ok((tiles, pairs))
}
