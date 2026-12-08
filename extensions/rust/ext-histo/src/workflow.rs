//! `histo.overview`: a slide's rectangle, binned, in one pass at one z; the tissue found in
//! what it saw.

use crate::grid::{self, Rect, Tile};
use crate::overview::{self, Overview};
use crate::tissue::{self, Region};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use tetera_ext_sdk::artifact::{Cell, Contents, NewArtifact, Pixels, Place, SampleType, Shape};
use tetera_ext_sdk::instrument::{Camera, NewDataset, Position, Snap, State};
use tetera_ext_sdk::{Input, Instrument, Level, Stop, Workflow, WorkflowDescriptor};

/// The recipe each tile goes through: the dark, the flat and the colour (P3.02b).
pub const RECIPE: &str = "raw-to-colour";

/// `histo.overview`'s parameters.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OverviewParams {
    /// The project the dataset of tiles goes into.
    pub project: String,
    /// The dataset's name.
    pub name: String,
    /// One corner of the slide's rectangle: its x, µm.
    pub x0: f64,
    /// Its y, µm.
    pub y0: f64,
    /// The opposite corner's x, µm.
    pub x1: f64,
    /// Its y, µm.
    pub y1: f64,
    /// The camera's binning, 1 to 8: 2 when not given.
    #[serde(default = "two")]
    pub binning: u32,
    /// The least share of a tile's field that overlaps its neighbour's, 0 to 0.5: 0.05 when
    /// not given.
    #[serde(default = "a_twentieth")]
    pub overlap: f64,
    /// The overview's one z, µm: where the stage is, when not given.
    #[serde(default)]
    pub z: Option<f64>,
    /// The frames' exposure, ms: the camera's, when not given.
    #[serde(default)]
    pub exposure_ms: Option<f64>,
    /// The overview's pixel, µm, 1 to 100 and at least a binned frame's: 10 when not given.
    #[serde(default = "ten")]
    pub pixel_um: f64,
    /// The least optical density tissue has, 0 to 3: the level is never below it. 0.05 when
    /// not given.
    #[serde(default = "a_twentieth")]
    pub least: f64,
    /// The radius of the disc the tissue is closed by, µm, 0 to 500: gaps and bays in it
    /// narrower than the disc are filled. 50 when not given.
    #[serde(default = "fifty")]
    pub close_um: f64,
    /// Holes in the tissue up to this are filled, µm², 0 to 10⁸: 100,000 when not given.
    #[serde(default = "a_hundred_thousand")]
    pub holes_um2: f64,
    /// Parts of the tissue smaller are removed, µm², 0 to 10⁸: 10,000 when not given.
    #[serde(default = "ten_thousand")]
    pub smallest_um2: f64,
    /// How far each region's box reaches beyond its tissue, µm, 0 to 5,000: 100 when not given.
    #[serde(default = "a_hundred")]
    pub margin_um: f64,
    /// How long the stage has been still when a frame's exposure starts, ms: 50 when not given.
    #[serde(default)]
    pub settle_ms: Option<f64>,
}

fn two() -> u32 {
    2
}

fn a_twentieth() -> f64 {
    0.05
}

fn ten() -> f64 {
    10.0
}

fn a_hundred() -> f64 {
    100.0
}

fn fifty() -> f64 {
    50.0
}

fn ten_thousand() -> f64 {
    10_000.0
}

fn a_hundred_thousand() -> f64 {
    100_000.0
}

/// Whether `v`, `what`, is within `lo` to `hi`: what's wrong if not.
fn between(what: &str, v: f64, lo: f64, hi: f64) -> Result<(), String> {
    if v.is_finite() && (lo..=hi).contains(&v) {
        Ok(())
    } else {
        Err(format!("{what} is {lo} to {hi}, not {v}"))
    }
}

impl OverviewParams {
    /// The slide's rectangle.
    pub fn rect(&self) -> Rect {
        Rect::new(self.x0, self.y0, self.x1, self.y1)
    }

    /// Whether they can be used, before the instrument is touched: what's wrong if not.
    pub fn check(&self) -> Result<(), String> {
        for (what, v) in [
            ("x0", self.x0),
            ("y0", self.y0),
            ("x1", self.x1),
            ("y1", self.y1),
        ] {
            if !v.is_finite() {
                return Err(format!("the rectangle's {what} is a number of µm, not {v}"));
            }
        }
        let [w, h] = self.rect().size();
        if w <= 0.0 || h <= 0.0 {
            return Err(format!("the rectangle is {w} × {h} µm: it has no area"));
        }
        if !(1..=8).contains(&self.binning) {
            return Err(format!("its binning is 1 to 8, not {}", self.binning));
        }
        between("its overlap", self.overlap, 0.0, 0.5)?;
        between("its pixel", self.pixel_um, 1.0, 100.0)?;
        between("its least density", self.least, 0.0, 3.0)?;
        between("its closing's radius", self.close_um, 0.0, 500.0)?;
        between("its holes' size", self.holes_um2, 0.0, 1e8)?;
        between("its smallest part's size", self.smallest_um2, 0.0, 1e8)?;
        between("its margin", self.margin_um, 0.0, 5_000.0)?;
        if let Some(e) = self.exposure_ms
            && !(e.is_finite() && e > 0.0)
        {
            return Err(format!("its exposure is more than 0 ms, not {e}"));
        }
        if let Some(s) = self.settle_ms
            && !(s.is_finite() && s >= 0.0)
        {
            return Err(format!("its settle is 0 ms or more, not {s}"));
        }
        Overview::new(self.rect(), self.pixel_um).map(|_| ())
    }
}

/// `histo.overview`: a slide's rectangle, binned, in one pass at one z, each tile through
/// `raw-to-colour` into a dataset; the tissue found in the overview, and its regions.
pub struct HistoOverview;

impl Workflow for HistoOverview {
    type Params = OverviewParams;

    fn descriptor(&self) -> WorkflowDescriptor {
        WorkflowDescriptor::new(
            "histo.overview",
            "A slide's rectangle in one binned pass at one z, and the tissue found in it: a mask and its regions.",
        )
    }

    fn check(&self, params: &OverviewParams) -> Result<(), String> {
        params.check()
    }

    fn run(&self, instrument: &Instrument<'_>, p: OverviewParams) -> Result<Value, Stop> {
        let before = instrument.state()?;
        let z = p.z.unwrap_or(before.position.z);
        let rect = p.rect();
        for (x, y) in [(rect.x[0], rect.y[0]), (rect.x[1], rect.y[1])] {
            before
                .travel
                .check(Position { x, y, z })
                .map_err(|why| format!("the rectangle's corner: {why}"))?;
        }
        instrument.camera(Camera {
            exposure_ms: p.exposure_ms,
            gain: None,
            binning: Some(p.binning),
        })?;
        let state = instrument.state()?;
        let frame_pixel = state.geometry.pixel_size_um;
        if p.pixel_um < frame_pixel {
            return Err(format!(
                "the overview's pixel, {} µm, is smaller than a frame's binned {}, {frame_pixel} µm",
                p.pixel_um, p.binning
            )
            .into());
        }
        let tiles = grid::tiles(rect, state.field, p.overlap)?;
        let mut overview = Overview::new(rect, p.pixel_um)?;
        let rows = tiles.iter().map(|t| t.row).max().map_or(0, |r| r + 1);
        let cols = tiles.iter().map(|t| t.col).max().map_or(0, |c| c + 1);
        let plan = json!({
            "rectangle": { "x": rect.x, "y": rect.y },
            "tiles": [cols, rows],
            "binning": p.binning,
            "z": z,
        });
        instrument.dataset(NewDataset::new(&p.project, &p.name, tiles.len() as u64).plan(plan))?;
        take(instrument, &p, &state, &tiles, z, &mut overview)?;
        let made = instrument.finish()?;
        instrument.progress(0.95, "finding the tissue")?;
        let found = find(&overview, &p, rect)?;
        let ids = keep(instrument, &made.id, &overview, &found)?;
        instrument.log(
            Level::Info,
            &format!(
                "{} tiles; tissue {:.1} % of the overview, above {:.3}; {} regions",
                tiles.len(),
                found.share * 100.0,
                found.level,
                found.regions.len()
            ),
        );
        Ok(json!({
            "dataset": made.id,
            "tiles": [cols, rows],
            "frames": made.frames,
            "level": found.level,
            "glass": found.glass,
            "tissue_share": found.share,
            "regions": found.regions.iter().map(|r| json!({
                "x": r.rect.x, "y": r.rect.y, "tissue_um2": r.tissue_um2,
            })).collect::<Vec<_>>(),
            "overview": {
                "origin_um": overview.origin,
                "pixel_um": overview.pixel,
                "size": overview.size,
            },
            "artifacts": ids,
        }))
    }
}

/// Takes each of `tiles` at `z`, through [`RECIPE`], adds it to the dataset, and places it in
/// `overview` by where the stage was and `state`'s geometry.
fn take(
    instrument: &Instrument<'_>,
    p: &OverviewParams,
    state: &State,
    tiles: &[Tile],
    z: f64,
    overview: &mut Overview,
) -> Result<(), Stop> {
    let snap = Snap {
        recipe: Some(RECIPE.into()),
        settle_ms: p.settle_ms,
    };
    let (rows, cols) = tiles
        .iter()
        .fold((0, 0), |(r, c), t| (r.max(t.row + 1), c.max(t.col + 1)));
    let (high, wide) = (rows.to_string().len(), cols.to_string().len());
    let to_stage = state.geometry.camera_to_stage;
    for (i, tile) in tiles.iter().enumerate() {
        let [x, y] = tile.at;
        instrument.move_to(Position { x, y, z })?;
        let frame = instrument.snap(&snap)?;
        let Input::U8(image) = frame.image()? else {
            return Err(format!("{RECIPE} didn't give an 8-bit picture").into());
        };
        if image.channels() != 3 {
            return Err(format!("{RECIPE} gave {} channels, not 3", image.channels()).into());
        }
        let at = frame.position();
        overview.add(
            image.rows(),
            [image.width(), image.height()],
            [at.x, at.y],
            to_stage,
        );
        let name = format!("r{:0high$}c{:0wide$}", tile.row + 1, tile.col + 1);
        instrument.add_named(&frame, &name)?;
        let done = (i + 1) as f64 / tiles.len() as f64;
        instrument.progress(0.9 * done, &format!("tile {} of {}", i + 1, tiles.len()))?;
    }
    Ok(())
}

/// What the overview shows.
#[derive(Debug, Clone, PartialEq)]
pub struct Found {
    /// The overview in 8-bit sRGB, its glass white.
    pub picture: Vec<u8>,
    /// The glass's light, by channel.
    pub glass: [f64; 3],
    /// The tissue's level.
    pub level: f32,
    /// The tissue's mask, a pixel each.
    pub mask: Vec<bool>,
    /// The tissue's share of the overview.
    pub share: f64,
    /// Its regions.
    pub regions: Vec<Region>,
}

/// The tissue in `overview`, of `rect`, as `p` says to find it.
pub fn find(overview: &Overview, p: &OverviewParams, rect: Rect) -> Result<Found, String> {
    let light = overview.light();
    let glass = overview::glass(&light)?;
    let densities = overview::densities(&light, glass);
    let level = tissue::level(&densities, p.least as f32);
    let mut mask: Vec<bool> = densities.iter().map(|&d| d > level).collect();
    tissue::close(&mut mask, overview.size, p.close_um / overview.pixel);
    let pixel_area = overview.pixel * overview.pixel;
    tissue::fill_holes(&mut mask, overview.size, p.holes_um2 / pixel_area);
    tissue::remove_specks(&mut mask, overview.size, p.smallest_um2 / pixel_area);
    let (_, parts) = tissue::parts(&mask, overview.size, true, true);
    let regions = tissue::regions(&parts, overview.origin, overview.pixel, p.margin_um, rect);
    let share = mask.iter().filter(|&&m| m).count() as f64 / mask.len() as f64;
    Ok(Found {
        picture: overview::picture(&light, glass),
        glass,
        level,
        mask,
        share,
        regions,
    })
}

/// Keeps the overview, the tissue's mask, its regions and a report with dataset `dataset`:
/// their ids.
fn keep(
    instrument: &Instrument<'_>,
    dataset: &str,
    overview: &Overview,
    found: &Found,
) -> Result<Vec<String>, Stop> {
    let [width, height] = overview.size.map(|s| s as u32);
    let image = |channels| Contents::Image {
        width,
        height,
        channels,
        sample: SampleType::U8,
        pixel_size_um: Some(overview.pixel),
    };
    let artifacts = instrument.artifacts();
    let picture = NewArtifact::new("overview", image(3))
        .summary(
            "The slide's rectangle in 8-bit sRGB, its glass white; its first row at the least y.",
        )
        .dataset(dataset);
    let picture = artifacts
        .begin(&picture)?
        .part(0, Pixels::U8(&found.picture))?
        .finish()?;
    let mask: Vec<u8> = found
        .mask
        .iter()
        .map(|&m| if m { 255 } else { 0 })
        .collect();
    let tissue = NewArtifact::new("tissue", image(1))
        .summary("The tissue: 255 where there is tissue, 0 on glass.")
        .dataset(dataset);
    let tissue = artifacts
        .begin(&tissue)?
        .part(0, Pixels::U8(&mask))?
        .finish()?;
    let to_pixels = |v: f64, o: f64| (v - o) / overview.pixel;
    let shapes = (1..)
        .zip(&found.regions)
        .map(|(n, r)| {
            let (x, y) = (
                to_pixels(r.rect.x[0], overview.origin[0]),
                to_pixels(r.rect.y[0], overview.origin[1]),
            );
            let [w, h] = r.rect.size().map(|s| s / overview.pixel);
            Shape {
                at: Place::Box {
                    x,
                    y,
                    width: w,
                    height: h,
                },
                label: n.to_string(),
                properties: [("tissue_um2".to_owned(), Cell::from(r.tissue_um2))].into(),
            }
        })
        .collect();
    let regions = NewArtifact::new(
        "regions",
        Contents::Annotations {
            width,
            height,
            shapes,
        },
    )
    .summary("Each region of tissue's box on the overview, numbered, with its tissue's area, µm².")
    .dataset(dataset);
    let regions = artifacts.begin(&regions)?.finish()?;
    let markdown = format!(
        "# The overview\n\n{width} × {height} pixels of {} µm. Tissue is {:.1} % of it, above an optical density of {:.3}, in {} regions.\n",
        overview.pixel,
        found.share * 100.0,
        found.level,
        found.regions.len()
    );
    let report = NewArtifact::new(
        "summary",
        Contents::Report {
            markdown,
            shows: vec![picture.clone(), tissue.clone(), regions.clone()],
        },
    )
    .dataset(dataset);
    let report = artifacts.begin(&report)?.finish()?;
    Ok(vec![picture, tissue, regions, report])
}
