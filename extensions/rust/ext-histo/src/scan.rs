//! `histo.scan` (P3.09b′): a slide, from its rectangle to a stitched picture of each region of
//! its tissue. First the overview, the tissue and the focus map, as `histo.overview` finds
//! them; then, a region at a time, the tiles over its tissue alone, the camera unbinned, each at
//! the focus map's z, into a dataset of the region's own; then those tiles stitched, by the
//! library `stitching` (P3.09b), into a large pyramid, which the deep-zoom route serves.
//!
//! - **Its progress, by stages:** the overview takes the first [`SURVEY`] of it, and the regions
//!   the rest, each by its share of the tiles: within a region, its tiles [`TILES`] of its share,
//!   and its stitch the rest.
//! - **A cancel at any time keeps what is done:** the overview's artifacts and the slide, kept
//!   as soon as each is made; each region's dataset, finished before it is stitched, and its
//!   mosaic, once it is whole. The host finishes the dataset being taken with the tiles it has,
//!   and drops a mosaic half written.

use crate::grid::{self, Tile};
use crate::overview::Overview;
use crate::workflow::{OverviewParams, RECIPE, Surveyed, between, survey};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use stitching::{Mosaic, Options, Params as StitchParams};
use tetera_ext_sdk::artifact::{MAX_REGION_BYTES, NewPyramid, Pixels, SampleType};
use tetera_ext_sdk::instrument::{Camera, NewDataset, Position, Snap};
use tetera_ext_sdk::{Instrument, Level, Stop, Workflow, WorkflowDescriptor};

/// The share of the progress that the overview, the tissue and the focus map take.
pub const SURVEY: f64 = 0.25;

/// The share of a region's progress that its tiles take; its stitch takes the rest.
pub const TILES: f64 = 0.6;

/// `histo.scan`'s parameters.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ScanParams {
    /// The overview, the tissue and the focus map, as `histo.overview` takes them. Its project
    /// takes every dataset of the scan; its name is the overview's, and each region's is that
    /// name, a comma and `region N`.
    pub overview: OverviewParams,
    /// The least share of a tile's field that overlaps its neighbour's, for the stitch, 0.05 to
    /// 0.5: 0.1 when not given.
    #[serde(default = "a_tenth")]
    pub overlap: f64,
    /// The tiles' exposure, ms: the camera's, when not given.
    #[serde(default)]
    pub exposure_ms: Option<f64>,
    /// How far off the stage may be, in pixels along each axis, for the stitch: more than 0, and
    /// the stitch's own, 64, when not given.
    #[serde(default)]
    pub radius_px: Option<f64>,
}

fn a_tenth() -> f64 {
    0.1
}

impl ScanParams {
    /// Whether they can be used, before the instrument is touched, the overview's with them:
    /// what's wrong if not.
    pub fn check(&self) -> Result<(), String> {
        self.overview.check()?;
        between("the tiles' overlap", self.overlap, 0.05, 0.5)?;
        if let Some(e) = self.exposure_ms
            && !(e.is_finite() && e > 0.0)
        {
            return Err(format!("the tiles' exposure is more than 0 ms, not {e}"));
        }
        if let Some(r) = self.radius_px
            && !(r.is_finite() && r > 0.0)
        {
            return Err(format!(
                "the stitch's radius is more than 0 pixels, not {r}"
            ));
        }
        Ok(())
    }
}

/// Whether the field `field` µm wide and high about `at` holds tissue: a pixel of `mask`, the
/// tissue in `overview`, whose middle lies within it.
pub fn holds_tissue(at: [f64; 2], field: [f64; 2], overview: &Overview, mask: &[bool]) -> bool {
    // The pixels along axis `k`, `n` of them, whose middles lie within the field.
    let within = |k: usize, n: usize| {
        let edge =
            |side: f64| (at[k] + side * field[k] / 2.0 - overview.origin[k]) / overview.pixel;
        let first = (edge(-1.0) - 0.5).ceil().max(0.0);
        let last = (edge(1.0) - 0.5).floor().min(n as f64 - 1.0);
        (first <= last).then_some(first as usize..=last as usize)
    };
    let [w, h] = overview.size;
    let (Some(cols), Some(rows)) = (within(0, w), within(1, h)) else {
        return false;
    };
    rows.into_iter()
        .any(|row| cols.clone().any(|col| mask[row * w + col]))
}

/// The tiles of `tiles` whose field holds tissue, in their order.
pub fn over_tissue(
    tiles: Vec<Tile>,
    field: [f64; 2],
    overview: &Overview,
    mask: &[bool],
) -> Vec<Tile> {
    tiles
        .into_iter()
        .filter(|t| holds_tissue(t.at, field, overview, mask))
        .collect()
}

/// Where a mosaic's top-left pixel's corner lies on the stage, µm, by one of its tiles: from
/// where the stage was for it, `at`, its top-left pixel's corner in the mosaic, `place`, a tile's
/// `size` in pixels, and the camera's geometry, `to_stage`, the stage's µm from its pixels.
pub fn corner(at: [f64; 2], place: [f64; 2], size: [u32; 2], to_stage: [[f64; 2]; 2]) -> [f64; 2] {
    let [[a, b], [c, d]] = to_stage;
    let [u, v] = [
        place[0] + f64::from(size[0]) / 2.0,
        place[1] + f64::from(size[1]) / 2.0,
    ];
    [at[0] - (a * u + b * v), at[1] - (c * u + d * v)]
}

/// Each region's share of the progress after the overview's, by its share of `tiles`, each
/// region's count: from and to.
pub fn shares(tiles: &[usize]) -> Vec<[f64; 2]> {
    let total = tiles.iter().sum::<usize>().max(1) as f64;
    let at = |done: usize| SURVEY + (1.0 - SURVEY) * done as f64 / total;
    tiles
        .iter()
        .scan(0, |done, &n| {
            let share = [at(*done), at(*done + n)];
            *done += n;
            Some(share)
        })
        .collect()
}

/// `histo.scan`: a slide from its rectangle to a stitched picture of each region of its
/// tissue.
pub struct HistoScan;

impl Workflow for HistoScan {
    type Params = ScanParams;

    fn descriptor(&self) -> WorkflowDescriptor {
        WorkflowDescriptor::new(
            "histo.scan",
            "A slide from its rectangle to a stitched picture of each region of its tissue: the overview, the tissue and the focus map, then the tiles over the tissue alone, each at the map's z, stitched a region at a time.",
        )
    }

    fn check(&self, params: &ScanParams) -> Result<(), String> {
        params.check()
    }

    fn run(&self, instrument: &Instrument<'_>, p: ScanParams) -> Result<Value, Stop> {
        let surveyed = survey(instrument, &p.overview, &|done, message| {
            instrument.progress(SURVEY * done, &format!("the overview: {message}"))
        })?;
        let slide = slide(instrument, &surveyed)?;
        instrument.camera(Camera {
            exposure_ms: p.exposure_ms,
            gain: None,
            binning: Some(1),
        })?;
        let state = instrument.state()?;
        let field = state.field;
        let (overview, mask) = (&surveyed.overview, &surveyed.found.mask);
        let grid = grid::tiles(p.overview.rect(), field, p.overlap)
            .map(|t| t.len())
            .ok();
        let plans = surveyed
            .found
            .regions
            .iter()
            .map(|r| {
                grid::tiles(r.rect, field, p.overlap).map(|t| over_tissue(t, field, overview, mask))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let counts: Vec<usize> = plans.iter().map(Vec::len).collect();
        let shares = shares(&counts);
        let mut regions = Vec::with_capacity(plans.len());
        for (i, tiles) in plans.iter().enumerate() {
            let region = Region {
                n: i + 1,
                of: plans.len(),
                tiles,
                share: shares[i],
            };
            regions.push(region.scan(instrument, &p, &surveyed, &state.geometry)?);
        }
        let taken: usize = counts.iter().sum();
        let sum = |key: &str| regions.iter().filter_map(|r| r[key].as_u64()).sum::<u64>();
        instrument.log(
            Level::Info,
            &format!(
                "{taken} tiles over the tissue, of {} in the whole grid, in {} regions, each stitched: {} pairs used, {} unsure and {} missed",
                grid.map_or("more than can be taken".to_owned(), |g| g.to_string()),
                regions.len(),
                sum("used"),
                sum("unsure"),
                sum("missed"),
            ),
        );
        for (r, region) in surveyed.found.regions.iter().zip(&mut regions) {
            region["x"] = json!(r.rect.x);
            region["y"] = json!(r.rect.y);
        }
        Ok(json!({
            "overview": surveyed.result(),
            "slide": slide,
            "grid": grid,
            "tiles": taken,
            "overlap": p.overlap,
            "regions": regions,
        }))
    }
}

/// The overview's picture, kept as a pyramid, `slide`, for deep zoom: its id.
fn slide(instrument: &Instrument<'_>, surveyed: &Surveyed) -> Result<String, Stop> {
    let overview = &surveyed.overview;
    let [w, h] = overview.size.map(|s| s as u32);
    let pyramid = NewPyramid::new("slide", [w, h], 3, SampleType::U8)
        .summary("The slide's rectangle as the overview saw it, in 8-bit sRGB, its glass white, for deep zoom: the regions' mosaics lie over it.")
        .dataset(&surveyed.made.id)
        .pixel_size_um(overview.pixel);
    let slide = instrument.artifacts().begin_by_regions(&pyramid)?;
    for (top, high, samples) in bands(&surveyed.found.picture, [w, h], MAX_REGION_BYTES) {
        slide.region([0, top], [w, high], Pixels::U8(samples))?;
    }
    slide.finish()
}

/// `picture`, `size` pixels of 3 samples, in bands of whole rows, each of at most `most` bytes
/// but a row at least: each band's top row, its rows, and its samples.
pub fn bands(picture: &[u8], size: [u32; 2], most: usize) -> Vec<(u32, u32, &[u8])> {
    let [w, h] = size;
    let row = 3 * w as usize;
    let rows = (most / row.max(1)).max(1) as u32;
    (0..h)
        .step_by(rows as usize)
        .map(|top| {
            let end = (top + rows).min(h);
            (
                top,
                end - top,
                &picture[top as usize * row..end as usize * row],
            )
        })
        .collect()
}

/// The rows and columns `tiles` reach, counted from the grid's first.
pub fn extent(tiles: &[Tile]) -> [usize; 2] {
    tiles
        .iter()
        .fold([0, 0], |[r, c], t| [r.max(t.row + 1), c.max(t.col + 1)])
}

/// A tile's name in its region's dataset, `r01c03`: its row and column from 1, as wide as the
/// region's `extent` needs.
pub fn tile_name(tile: &Tile, extent: [usize; 2]) -> String {
    let [high, wide] = extent.map(|n| n.to_string().len());
    format!("r{:0high$}c{:0wide$}", tile.row + 1, tile.col + 1)
}

/// A region to scan: its number, from 1, of how many; its tiles over the tissue; and its share
/// of the progress.
struct Region<'a> {
    n: usize,
    of: usize,
    tiles: &'a [Tile],
    share: [f64; 2],
}

impl Region<'_> {
    /// Says how far the region has got, `done` of its share, and what it is doing.
    fn say(&self, instrument: &Instrument<'_>, done: f64, message: &str) -> Result<(), Stop> {
        let [from, to] = self.share;
        let message = format!("region {} of {}: {message}", self.n, self.of);
        instrument.progress(from + (to - from) * done, &message)
    }

    /// Takes its tiles into a dataset of its own, each at `surveyed`'s z, then stitches them:
    /// what it made, for the run's result.
    fn scan(
        &self,
        instrument: &Instrument<'_>,
        p: &ScanParams,
        surveyed: &Surveyed,
        geometry: &tetera_ext_sdk::instrument::Geometry,
    ) -> Result<Value, Stop> {
        if self.tiles.is_empty() {
            return Ok(json!({ "region": self.n, "tiles": 0 }));
        }
        let name = format!("{}, region {}", p.overview.name, self.n);
        let at: Vec<[f64; 3]> = self
            .tiles
            .iter()
            .map(|t| [t.at[0], t.at[1], surveyed.z_at(t.at[0], t.at[1])])
            .collect();
        let plan = json!({ "region": self.n, "overlap": p.overlap, "tiles": at });
        let count = self.tiles.len() as u64;
        instrument.dataset(NewDataset::new(&p.overview.project, &name, count).plan(plan))?;
        let snap = Snap {
            recipe: None,
            settle_ms: p.overview.settle_ms,
        };
        let reach = extent(self.tiles);
        let mut were = Vec::with_capacity(self.tiles.len());
        for (k, (tile, &[x, y, z])) in self.tiles.iter().zip(&at).enumerate() {
            instrument.move_to(Position { x, y, z })?;
            let frame = instrument.snap(&snap)?;
            let was = frame.position();
            were.push([was.x, was.y]);
            instrument.add_named(&frame, &tile_name(tile, reach))?;
            let done = (k + 1) as f64 / self.tiles.len() as f64;
            let message = format!("tile {} of {}", k + 1, self.tiles.len());
            self.say(instrument, TILES * done, &message)?;
        }
        let made = instrument.finish()?;
        let params = StitchParams {
            dataset: made.id.clone(),
            name: Some(name),
            recipe: RECIPE.into(),
            radius_px: p.radius_px.unwrap_or(Options::default().radius),
            band_rows: None,
        };
        let stitched = Mosaic::run_with(instrument, params, &|done, message| {
            self.say(instrument, TILES + (1.0 - TILES) * done, message)
        })?;
        let places: Vec<[f64; 2]> = serde_json::from_value(stitched["places"].clone())
            .map_err(|e| format!("the stitch's places: {e}"))?;
        let size = [geometry.width, geometry.height];
        // The mosaic is placed on the stage by all its tiles, on average, as the stitch places
        // them by the stage on average: one tile's error moves it less.
        let corners: Vec<[f64; 2]> = were
            .iter()
            .zip(&places)
            .map(|(&was, &place)| corner(was, place, size, geometry.camera_to_stage))
            .collect();
        let n = corners.len().max(1) as f64;
        let corner_um = [0, 1].map(|k| corners.iter().map(|c| c[k]).sum::<f64>() / n);
        Ok(json!({
            "region": self.n,
            "tiles": made.frames,
            "dataset": made.id,
            "mosaic": stitched["mosaic"],
            "tables": [stitched["tiles"], stitched["pairs"]],
            "size": stitched["size"],
            "pixel_size_um": stitched["pixel_size_um"],
            "corner_um": corner_um,
            "camera_to_stage": geometry.camera_to_stage,
            "places": stitched["places"],
            "z_um": at.iter().map(|a| a[2]).collect::<Vec<_>>(),
            "used": stitched["used"],
            "unsure": stitched["unsure"],
            "missed": stitched["missed"],
        }))
    }
}
