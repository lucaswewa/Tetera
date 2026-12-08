//! `histo.overview`: a slide's rectangle, binned, in one pass at one z; the tissue found in
//! what it saw, and the focus map over it (P3.09a′).

use crate::focus::{self, Surface};
use crate::grid::{self, Rect, Tile};
use crate::overview::{self, Overview};
use crate::tissue::{self, Region};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use stitching::Progress;
use tetera_ext_sdk::artifact::{
    Cell, CellType, Column, Contents, NewArtifact, Pixels, Place, SampleType, Shape,
};
use tetera_ext_sdk::instrument::{
    Camera, FocusOptions, MOST_FOCUS_RANGE, Made, NewDataset, Position, Snap, State,
};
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
    /// How many points the focus map focuses at, at most, 0 to 100: 0 for no map. 16 when not
    /// given (P3.09a′).
    #[serde(default = "sixteen")]
    pub focus_points: u32,
    /// How far into the tissue each focus point lies from its glass, at least, µm, 0 to 5,000:
    /// 100 when not given.
    #[serde(default = "a_hundred")]
    pub focus_inset_um: f64,
    /// How far each focus point's search reaches either side of the surface so far, in depths
    /// of field, more than 0 and at most 20: the stock search's 8 when not given.
    #[serde(default)]
    pub focus_range: Option<f64>,
}

/// The most points a focus map focuses at.
pub const MOST_FOCUS_POINTS: u32 = 100;

fn sixteen() -> u32 {
    16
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
pub(crate) fn between(what: &str, v: f64, lo: f64, hi: f64) -> Result<(), String> {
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
        if self.focus_points > MOST_FOCUS_POINTS {
            return Err(format!(
                "its focus points are 0 to {MOST_FOCUS_POINTS}, not {}",
                self.focus_points
            ));
        }
        between("its focus points' inset", self.focus_inset_um, 0.0, 5_000.0)?;
        if let Some(r) = self.focus_range
            && !(r.is_finite() && r > 0.0 && r <= MOST_FOCUS_RANGE)
        {
            return Err(format!(
                "its focus range is more than 0 and at most {MOST_FOCUS_RANGE} depths of field, not {r}"
            ));
        }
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
            "A slide's rectangle in one binned pass at one z, the tissue found in it, a mask and its regions, and a focus map over it.",
        )
    }

    fn check(&self, params: &OverviewParams) -> Result<(), String> {
        params.check()
    }

    fn run(&self, instrument: &Instrument<'_>, p: OverviewParams) -> Result<Value, Stop> {
        let said = survey(instrument, &p, &|done, message| {
            instrument.progress(done, message)
        })?;
        Ok(said.result())
    }
}

/// What an overview found: its dataset of tiles; the state of the instrument with the camera
/// binned, and the overview's z; the tiles across and down; the overview itself, the tissue in
/// it, and the focus map, if one was asked for; and the ids of the artifacts it kept.
pub struct Surveyed {
    /// The dataset of the overview's tiles.
    pub made: Made,
    /// The instrument's state, the camera binned.
    pub state: State,
    /// The overview's z, µm.
    pub z: f64,
    /// The tiles across and down.
    pub tiles: [usize; 2],
    /// The overview.
    pub overview: Overview,
    /// The tissue in it.
    pub found: Found,
    /// The focus map, if one was asked for.
    pub map: Option<FocusMap>,
    /// The artifacts kept.
    pub ids: Vec<String>,
}

impl Surveyed {
    /// The overview's surface's z at `(x, y)`, within the stage's travel: the focus map's, or
    /// the overview's one z without one.
    pub fn z_at(&self, x: f64, y: f64) -> f64 {
        let z = self.map.as_ref().map_or(self.z, |m| m.surface.at(x, y));
        z.clamp(self.state.travel.z[0], self.state.travel.z[1])
    }

    /// `histo.overview`'s result.
    pub fn result(&self) -> Value {
        let (found, overview) = (&self.found, &self.overview);
        json!({
            "dataset": self.made.id,
            "tiles": self.tiles,
            "frames": self.made.frames,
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
            "focus": self.map.as_ref().map(FocusMap::result),
            "artifacts": self.ids,
        })
    }
}

/// The overview of `p`'s rectangle, the tissue in it, and the focus map, each as `p` says,
/// their artifacts kept: the run of `histo.overview`, and the first stage of `histo.scan`. Its
/// progress, from 0 to 1, is said through `say`.
pub fn survey(
    instrument: &Instrument<'_>,
    p: &OverviewParams,
    say: Progress<'_>,
) -> Result<Surveyed, Stop> {
    let before = instrument.state()?;
    let z = p.z.unwrap_or(before.position.z);
    let depth = match before.depth_of_field_um {
        Some(d) => d,
        None if p.focus_points == 0 => f64::NAN,
        None => {
            return Err("a focus map needs the objective's depth of field: fit an objective, or ask for no focus points"
                .to_owned()
                .into());
        }
    };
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
    take(instrument, p, &state, &tiles, z, &mut overview, say)?;
    let made = instrument.finish()?;
    say(0.8, "finding the tissue")?;
    let found = find(&overview, p, rect)?;
    let kept = keep_found(instrument, &made.id, &overview, &found)?;
    let map = if p.focus_points > 0 {
        let z_travel = state.travel.z;
        Some(map(
            instrument, p, &overview, &found, z, depth, z_travel, say,
        )?)
    } else {
        None
    };
    let ids = keep_map(instrument, &made.id, &overview, &found, map.as_ref(), kept)?;
    instrument.log(
        Level::Info,
        &format!(
            "{} tiles; tissue {:.1} % of the overview, above {:.3}; {} regions{}",
            tiles.len(),
            found.share * 100.0,
            found.level,
            found.regions.len(),
            map.as_ref()
                .map_or(String::new(), |m| format!("; {}", m.said()))
        ),
    );
    Ok(Surveyed {
        made,
        state,
        z,
        tiles: [cols, rows],
        overview,
        found,
        map,
        ids,
    })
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
    say: Progress<'_>,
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
        say(0.8 * done, &format!("tile {} of {}", i + 1, tiles.len()))?;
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

/// A point the focus map focused at.
#[derive(Debug, Clone, PartialEq)]
pub struct FocusPoint {
    /// Where, on the stage, µm.
    pub at: [f64; 2],
    /// Its focus, µm, if autofocus found one.
    pub z: Option<f64>,
    /// Why autofocus found none.
    pub why: Option<String>,
    /// Whether the surface used it.
    pub used: bool,
}

/// The focus map: its points, and the surface fitted to them.
#[derive(Debug, Clone, PartialEq)]
pub struct FocusMap {
    /// The points, in the order focused.
    pub points: Vec<FocusPoint>,
    /// The surface.
    pub surface: Surface,
    /// The depth of field, µm.
    pub depth: f64,
}

impl FocusMap {
    /// The surface fitted to the points of `points` that autofocus found a focus at, the
    /// worst dropped while it misses by more than half of `depth`, µm; flat at `z` if there are
    /// none.
    pub fn new(mut points: Vec<FocusPoint>, z: f64, depth: f64) -> Self {
        let (focused, xyz): (Vec<usize>, Vec<[f64; 3]>) = points
            .iter()
            .enumerate()
            .filter_map(|(i, p)| p.z.map(|z| (i, [p.at[0], p.at[1], z])))
            .unzip();
        let (surface, used) = focus::fit_dropping(&xyz, depth / 2.0);
        for (&i, u) in focused.iter().zip(used) {
            points[i].used = u;
        }
        Self {
            points,
            surface: surface.unwrap_or(Surface::flat(z)),
            depth,
        }
    }

    /// How many points autofocus found a focus at, the surface used, were skipped, and were
    /// dropped.
    pub fn counts(&self) -> [usize; 4] {
        let focused = self.points.iter().filter(|p| p.z.is_some()).count();
        let used = self.points.iter().filter(|p| p.used).count();
        [focused, used, self.points.len() - focused, focused - used]
    }

    /// How far the used points miss the surface, root mean square, µm: none if none is used.
    pub fn rms(&self) -> Option<f64> {
        let misses: Vec<f64> = self
            .points
            .iter()
            .filter(|p| p.used)
            .filter_map(|p| p.z.map(|z| z - self.surface.at(p.at[0], p.at[1])))
            .collect();
        (!misses.is_empty())
            .then(|| (misses.iter().map(|m| m * m).sum::<f64>() / misses.len() as f64).sqrt())
    }

    /// The run's result's `focus`.
    fn result(&self) -> Value {
        let [focused, used, skipped, dropped] = self.counts();
        json!({
            "kind": self.surface.kind.name(),
            "centre_um": self.surface.centre,
            "coefficients": self.surface.coefficients,
            "points": self.points.len(),
            "focused": focused,
            "used": used,
            "skipped": skipped,
            "dropped": dropped,
            "rms_um": self.rms(),
            "depth_of_field_um": self.depth,
        })
    }

    /// What it is, in a phrase, for the run's log.
    pub(crate) fn said(&self) -> String {
        let [_, used, skipped, dropped] = self.counts();
        format!(
            "a {} focus map through {used} of {} points, {skipped} skipped and {dropped} dropped, missing them by {} root mean square",
            self.surface.kind.name(),
            self.points.len(),
            self.rms()
                .map_or("nothing".to_owned(), |r| format!("{r:.2} µm"))
        )
    }
}

/// The focus map over `found`'s tissue in `overview`, as `p` says: autofocus at each point,
/// about the surface's z there so far, within `z_travel`, over `p`'s range; the overview's `z`
/// where there is none; `depth` the depth of field, µm. Its progress is said through `say`.
#[allow(
    clippy::too_many_arguments,
    reason = "the map's inputs, each from a different step of the survey"
)]
fn map(
    instrument: &Instrument<'_>,
    p: &OverviewParams,
    overview: &Overview,
    found: &Found,
    z: f64,
    depth: f64,
    z_travel: [f64; 2],
    say: Progress<'_>,
) -> Result<FocusMap, Stop> {
    let chosen = focus::points(
        &found.mask,
        overview.size,
        p.focus_points as usize,
        p.focus_inset_um / overview.pixel,
    );
    let mut points: Vec<FocusPoint> = Vec::with_capacity(chosen.len());
    for (i, &pixel) in chosen.iter().enumerate() {
        let at = overview.middle(pixel);
        let so_far = FocusMap::new(points.clone(), z, depth).surface;
        let guess = so_far.at(at[0], at[1]).clamp(z_travel[0], z_travel[1]);
        instrument.move_to(Position {
            x: at[0],
            y: at[1],
            z: guess,
        })?;
        let got = instrument.autofocus_with(FocusOptions {
            range: p.focus_range,
            ..FocusOptions::default()
        })?;
        let why = got
            .z
            .is_none()
            .then(|| got.why.unwrap_or_else(|| "none found".to_owned()));
        points.push(FocusPoint {
            at,
            z: got.z,
            why,
            used: false,
        });
        let done = (i + 1) as f64 / chosen.len() as f64;
        say(
            0.8 + 0.15 * done,
            &format!("focus point {} of {}", i + 1, chosen.len()),
        )?;
    }
    Ok(FocusMap::new(points, z, depth))
}

/// `overview`'s size, as an image of `channels` of `sample`, its pixel the overview's.
fn image_of(overview: &Overview, channels: u8, sample: SampleType) -> Contents {
    let [width, height] = overview.size.map(|s| s as u32);
    Contents::Image {
        width,
        height,
        channels,
        sample,
        pixel_size_um: Some(overview.pixel),
    }
}

/// Keeps the overview, the tissue's mask and its regions with dataset `dataset`, as soon as
/// they are found, so that a cancel during the focus map keeps them: their ids.
fn keep_found(
    instrument: &Instrument<'_>,
    dataset: &str,
    overview: &Overview,
    found: &Found,
) -> Result<Vec<String>, Stop> {
    let [width, height] = overview.size.map(|s| s as u32);
    let image = |channels, sample| image_of(overview, channels, sample);
    let artifacts = instrument.artifacts();
    let picture = NewArtifact::new("overview", image(3, SampleType::U8))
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
    let tissue = NewArtifact::new("tissue", image(1, SampleType::U8))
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
    Ok(vec![picture, tissue, regions])
}

/// Keeps the focus map's points and surface, if there is one, and a report of the overview and
/// the map, with dataset `dataset`: `ids`, the overview's, and theirs.
fn keep_map(
    instrument: &Instrument<'_>,
    dataset: &str,
    overview: &Overview,
    found: &Found,
    map: Option<&FocusMap>,
    mut ids: Vec<String>,
) -> Result<Vec<String>, Stop> {
    let [width, height] = overview.size;
    let artifacts = instrument.artifacts();
    let mut markdown = format!(
        "# The overview\n\n{width} × {height} pixels of {} µm. Tissue is {:.1} % of it, above an optical density of {:.3}, in {} regions.\n",
        overview.pixel,
        found.share * 100.0,
        found.level,
        found.regions.len()
    );
    if let Some(map) = map {
        let table = NewArtifact::new("focus_points", focus_table(map))
            .summary("Each point the focus map focused at, in the order focused: its focus, the surface's z there, and whether the surface used it.")
            .dataset(dataset);
        ids.push(artifacts.begin(&table)?.finish()?);
        let zs: Vec<f32> = (0..overview.size[0] * overview.size[1])
            .map(|i| {
                let [x, y] = overview.middle(i);
                map.surface.at(x, y) as f32
            })
            .collect();
        let surface = NewArtifact::new("focus_map", image_of(overview, 1, SampleType::F32))
            .summary(
                "The focus map: the surface's z, µm, at each of the overview's pixels' middles.",
            )
            .dataset(dataset);
        ids.push(
            artifacts
                .begin(&surface)?
                .part(0, Pixels::F32(&zs))?
                .finish()?,
        );
        let [_, used, skipped, dropped] = map.counts();
        markdown.push_str(&format!(
            "\nThe focus map is {} through {used} of {} points; {skipped} found no focus and {dropped} missed it by more than half the depth of field, {:.2} µm. The points it used miss it by {}, root mean square.\n",
            match map.surface.kind {
                focus::Kind::Flat => "flat",
                focus::Kind::Plane => "a plane",
                focus::Kind::Quadratic => "a quadratic",
            },
            map.points.len(),
            map.depth,
            map.rms()
                .map_or("nothing".to_owned(), |r| format!("{r:.2} µm"))
        ));
    }
    let report = NewArtifact::new(
        "summary",
        Contents::Report {
            markdown,
            shows: ids.clone(),
        },
    )
    .dataset(dataset);
    ids.push(artifacts.begin(&report)?.finish()?);
    Ok(ids)
}

/// The focus map's points as a table.
fn focus_table(map: &FocusMap) -> Contents {
    let about = |column: Column, summary: &str| Column {
        summary: summary.to_owned(),
        ..column
    };
    let columns = vec![
        about(Column::number("x", "µm"), "Its x on the stage."),
        about(Column::number("y", "µm"), "Its y on the stage."),
        about(
            Column::number("z", "µm"),
            "The focus autofocus found, or none.",
        ),
        about(Column::number("map_z", "µm"), "The surface's z there."),
        about(
            Column::number("miss", "µm"),
            "Its focus less the surface's z.",
        ),
        about(
            Column::new("used", CellType::Boolean),
            "Whether the surface used it.",
        ),
        about(
            Column::new("why", CellType::Text),
            "Why the surface didn't use it.",
        ),
    ];
    let rows = map
        .points
        .iter()
        .map(|p| {
            let at = map.surface.at(p.at[0], p.at[1]);
            let why = match (&p.why, p.used) {
                (Some(why), _) => Some(format!("no focus: {why}")),
                (None, false) => Some(
                    "dropped: it missed the surface by more than half the depth of field"
                        .to_owned(),
                ),
                (None, true) => None,
            };
            vec![
                Cell::from(p.at[0]),
                Cell::from(p.at[1]),
                p.z.map_or(Cell::Null, Cell::from),
                Cell::from(at),
                p.z.map_or(Cell::Null, |z| Cell::from(z - at)),
                Cell::from(p.used),
                why.map_or(Cell::Null, Cell::from),
            ]
        })
        .collect();
    Contents::Table { columns, rows }
}
