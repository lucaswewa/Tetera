//! `ext-zstack`, Tetera's tiled z-stack (P3.05b): a z-stack at every tile of a grid, each
//! centred on that tile's own focus, as the workflow `zstack.tiled` of an extension,
//! `org.tetera.zstack`.
//!
//! 1. **The grid:** tiles of the camera's field, sharing an overlap, row by row up y and each row
//!    along +x from its start, come to from below in x and y, as `scans.raster`'s.
//! 2. **The focus is tracked** ([`Tracker`]): the stock autofocus at each tile until three foci
//!    are found, about the nearest's; at each next, the focus predicted from the foci found so
//!    far, a plane, and checked by a short autofocus about the prediction every so many tiles,
//!    and after a check that missed. A short check that finds nothing is followed by the stock
//!    search about the prediction: at high power the focus curve is broad, and a short search
//!    over a tile of little structure can find it too flat to call.
//! 3. **Each stack** has its planes a step apart, from below the focus to above it, each come
//!    to from below.
//! 4. **The dataset** has each tile's planes from the lowest, tile by tile: frame `f` is tile
//!    `f / planes`'s plane `f % planes`, from 0. Each frame is named for its tile and plane,
//!    `r1c2 z03`, and the plan, kept with it, has the step.

#![forbid(unsafe_code)]

mod track;

pub use track::{Found, Tracker, plane};

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use tetera_ext_sdk::instrument::{FocusOptions, NewDataset, Position, Snap, Travel};
use tetera_ext_sdk::{Instrument, Level, Stop, Workflow, WorkflowDescriptor};

/// The most frames a tiled stack takes: its tiles times its planes.
pub const MOST_FRAMES: u64 = 10_000;

/// The most planes a stack has.
pub const MOST_PLANES: u32 = 101;

/// How far below each row's start the stage comes from, in x and y, µm, when not given: more
/// than any stage's backlash.
pub const APPROACH_UM: f64 = 20.0;

/// How far below a stack's lowest plane the stage comes from, µm: as autofocus's own take-up.
pub const TAKE_UP_UM: f64 = 10.0;

/// The default planes, overlap, checks' spacing and a check's reach, in depths of field.
const PLANES: u32 = 11;
const OVERLAP: f64 = 0.1;
const CHECK_EVERY: u32 = 4;
const CHECK_RANGE: f64 = 2.0;

/// `zstack.tiled`'s parameters.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TiledParams {
    /// The project the dataset goes into.
    pub project: String,
    /// The dataset's name.
    pub name: String,
    /// The first tile's middle, µm: the grid's least x.
    pub x: f64,
    /// Its y: the grid's least y.
    pub y: f64,
    /// How many tiles across, up x, and how many rows, up y: 1 or more each.
    pub tiles: [u32; 2],
    /// What neighbouring tiles share, a fraction of the field: 0 to 0.5; 0.1 when not given.
    #[serde(default)]
    pub overlap: Option<f64>,
    /// The z the first tile's autofocus searches about, µm: where the stage is, when not given.
    #[serde(default)]
    pub z: Option<f64>,
    /// How many planes each stack has: odd, from 1 to 101; 11 when not given.
    #[serde(default)]
    pub planes: Option<u32>,
    /// From one plane to the next, µm: more than 0 and at most 100; half the depth of field
    /// when not given.
    #[serde(default)]
    pub step_um: Option<f64>,
    /// A check every so many tiles, 1 or more: every 4th when not given.
    #[serde(default)]
    pub check_every: Option<u32>,
    /// How far a check searches either side of its prediction, in depths of field: more than 0
    /// and at most 20; 2 when not given.
    #[serde(default)]
    pub check_range: Option<f64>,
    /// How far below each row's start the stage comes from, in x and in y, µm: 20 when not
    /// given.
    #[serde(default)]
    pub approach_um: Option<f64>,
    /// How long the stage has been still when a frame's exposure starts, ms: 50 when not given.
    #[serde(default)]
    pub settle_ms: Option<f64>,
}

impl TiledParams {
    fn planes(&self) -> u32 {
        self.planes.unwrap_or(PLANES)
    }

    fn overlap(&self) -> f64 {
        self.overlap.unwrap_or(OVERLAP)
    }
}

/// A tile, in the order taken.
#[derive(Debug, Clone, PartialEq)]
pub struct Tile {
    /// Its row, from 0, up y.
    pub row: u32,
    /// Its column, from 0, up x.
    pub col: u32,
    /// Its middle, µm.
    pub at: [f64; 2],
    /// Its name: `r` and its row, `c` and its column, from 1, each as wide as the largest.
    pub name: String,
}

/// The tiles of a grid from `first`, `step` µm apart, `tiles` across and down: row by row up
/// y, and each row along +x.
pub fn tiles(first: [f64; 2], step: [f64; 2], tiles: [u32; 2]) -> Vec<Tile> {
    let [nx, ny] = tiles;
    let (wide, high) = (nx.to_string().len(), ny.to_string().len());
    let mut all = Vec::new();
    for row in 0..ny {
        for col in 0..nx {
            all.push(Tile {
                row,
                col,
                at: [
                    first[0] + f64::from(col) * step[0],
                    first[1] + f64::from(row) * step[1],
                ],
                name: format!("r{:0high$}c{:0wide$}", row + 1, col + 1),
            });
        }
    }
    all
}

/// A stack's planes about `focus`, `step` µm apart, `planes` of them, from the lowest.
pub fn planes(focus: f64, step: f64, planes: u32) -> Vec<f64> {
    let middle = f64::from(planes.saturating_sub(1)) / 2.0;
    (0..planes)
        .map(|k| focus + (f64::from(k) - middle) * step)
        .collect()
}

/// A frame's name: its tile's, and its plane's, from 1, as wide as the most.
pub fn frame_name(tile: &str, plane: u32, planes: u32) -> String {
    let wide = planes.to_string().len();
    format!("{tile} z{:0wide$}", plane + 1)
}

/// The workflow.
pub struct Tiled;

impl Workflow for Tiled {
    type Params = TiledParams;

    fn descriptor(&self) -> WorkflowDescriptor {
        WorkflowDescriptor::new(
            "zstack.tiled",
            "Takes a z-stack at every tile of a grid, each centred on its own focus, tracked from tile to tile, into a dataset.",
        )
    }

    fn check(&self, params: &TiledParams) -> Result<(), String> {
        let p = params;
        if p.project.trim().is_empty() || p.name.trim().is_empty() {
            return Err("its project and its name aren't blank".into());
        }
        if !(p.x.is_finite() && p.y.is_finite()) {
            return Err(format!("its first tile, ({}, {}) µm, is a place", p.x, p.y));
        }
        if p.z.is_some_and(|z| !z.is_finite()) {
            return Err(format!("its z is a number, not {:?}", p.z));
        }
        let [nx, ny] = p.tiles;
        let planes = p.planes();
        if nx == 0 || ny == 0 {
            return Err(format!("its tiles, {nx} × {ny}: 1 or more each way"));
        }
        if planes == 0 || planes > MOST_PLANES || planes.is_multiple_of(2) {
            return Err(format!(
                "its planes, {planes}: odd, from 1 to {MOST_PLANES}, so that one is the focus"
            ));
        }
        let frames = u64::from(nx) * u64::from(ny) * u64::from(planes);
        if frames > MOST_FRAMES {
            return Err(format!(
                "{nx} × {ny} tiles of {planes} planes: {frames} frames, and it takes {MOST_FRAMES} at most"
            ));
        }
        if !(0.0..=0.5).contains(&p.overlap()) {
            return Err(format!("its overlap is 0 to 0.5, not {}", p.overlap()));
        }
        if p.step_um.is_some_and(|s| !(s > 0.0 && s <= 100.0)) {
            return Err(format!(
                "its step is more than 0 and at most 100 µm, not {:?}",
                p.step_um
            ));
        }
        if p.check_every == Some(0) {
            return Err("it checks every tile or more, not every 0".into());
        }
        if p.check_range.is_some_and(|r| !(r > 0.0 && r <= 20.0)) {
            return Err(format!(
                "a check's range is more than 0 and at most 20 depths of field, not {:?}",
                p.check_range
            ));
        }
        if p.approach_um.is_some_and(|a| !(a.is_finite() && a >= 0.0)) {
            return Err(format!(
                "its approach is 0 µm or more, not {:?}",
                p.approach_um
            ));
        }
        if p.settle_ms.is_some_and(|s| !(s.is_finite() && s >= 0.0)) {
            return Err(format!("its settle is 0 ms or more, not {:?}", p.settle_ms));
        }
        Ok(())
    }

    fn run(&self, instrument: &Instrument<'_>, params: TiledParams) -> Result<Value, Stop> {
        let p = &params;
        let state = instrument.state()?;
        let depth = state
            .depth_of_field_um
            .ok_or("a tiled stack needs an objective fitted, to know its depth of field")?;
        let overlap = p.overlap();
        let step = [
            state.field[0] * (1.0 - overlap),
            state.field[1] * (1.0 - overlap),
        ];
        let first = [p.x, p.y];
        let all = tiles(first, step, p.tiles);
        let approach = p.approach_um.unwrap_or(APPROACH_UM);
        let start = p.z.unwrap_or(state.position.z);
        // Every tile, and where each row is come to from, before the first move.
        for tile in &all {
            let at = Position {
                x: tile.at[0],
                y: tile.at[1],
                z: start,
            };
            let from = if tile.col == 0 { approach } else { 0.0 };
            within(&state.travel, at, from).map_err(|why| format!("tile {}: {why}", tile.name))?;
        }
        let n = p.planes();
        let z_step = p.step_um.unwrap_or(depth / 2.0);
        let every = p.check_every.unwrap_or(CHECK_EVERY);
        let reach = p.check_range.unwrap_or(CHECK_RANGE);
        let frames = all.len() as u64 * u64::from(n);
        let plan = json!({
            "kind": "tiled_stack",
            "tiles": p.tiles,
            "first": first,
            "step_um": step,
            "field_um": state.field,
            "overlap": overlap,
            "planes": n,
            "z_step_um": z_step,
            "order": "tile by tile, row by row up y and each row along +x; each tile's planes from the lowest: frame f is tile f / planes, plane f % planes",
            "check_every": every,
            "check_range": reach,
            "approach_um": approach,
        });
        instrument.dataset(NewDataset::new(&p.project, &p.name, frames).plan(plan))?;
        let snap = Snap {
            recipe: None,
            settle_ms: p.settle_ms,
        };
        let mut tracker = Tracker::new(every, depth);
        let (mut runs, mut unfocused, mut foci) = (0u64, Vec::new(), Vec::new());
        for (i, tile) in (0u64..).zip(&all) {
            let done = i as f64 / all.len() as f64;
            let what = format!("tile {} of {}, {}", i + 1, all.len(), tile.name);
            instrument.progress(done, &what)?;
            let predicted = tracker.predict(tile.at);
            let guess = predicted.unwrap_or(start);
            let at = Position {
                x: tile.at[0],
                y: tile.at[1],
                z: guess,
            };
            if tile.col == 0 && approach > 0.0 {
                instrument.move_to(below(at, approach))?;
            }
            instrument.move_to(at)?;
            let checked = tracker.due(i);
            let mut searches = 0u64;
            let focus = if checked {
                // A short search about a plane's prediction, and the stock search after one
                // that finds nothing; the stock search alone about a guess that doesn't follow
                // the tilt.
                let ranges: &[Option<f64>] = if tracker.found().len() >= 3 {
                    &[Some(reach), None]
                } else {
                    &[None]
                };
                let (mut found, mut why) = (None, None);
                for &range in ranges {
                    searches += 1;
                    let options = FocusOptions {
                        around: Some(guess),
                        range,
                        ..FocusOptions::default()
                    };
                    let got = instrument.autofocus_with(options)?;
                    (found, why) = (got.z, got.why);
                    if found.is_some() {
                        break;
                    }
                }
                runs += searches;
                match found {
                    Some(z) => {
                        tracker.keep(tile.at, z, predicted);
                        z
                    }
                    None => {
                        tracker.none();
                        let why = why.unwrap_or_else(|| "none was found".into());
                        instrument.log(
                            Level::Warn,
                            &format!(
                                "no focus at tile {}, so its stack is about {guess} µm: {why}",
                                tile.name
                            ),
                        );
                        unfocused.push(json!({ "tile": tile.name, "why": why }));
                        guess
                    }
                }
            } else {
                guess
            };
            foci.push(json!({
                "tile": tile.name,
                "at": tile.at,
                "focus": focus,
                "predicted": predicted,
                "checked": checked,
                "searches": searches,
            }));
            let zs = planes(focus, z_step, n);
            instrument.move_to(Position {
                z: zs[0] - TAKE_UP_UM,
                ..at
            })?;
            for (k, z) in (0u32..).zip(zs) {
                instrument.move_to(Position { z, ..at })?;
                let frame = instrument.snap(&snap)?;
                instrument.add_named(&frame, &frame_name(&tile.name, k, n))?;
            }
        }
        instrument.progress(1.0, "written")?;
        let made = instrument.finish()?;
        let [nx, ny] = p.tiles;
        instrument.log(
            Level::Info,
            &format!("{nx} × {ny} stacks of {n} planes, {runs} autofocus runs"),
        );
        Ok(json!({
            "dataset": made.id,
            "frames": made.frames,
            "tiles": p.tiles,
            "planes": n,
            "z_step_um": z_step,
            "autofocus_runs": runs,
            "unfocused": unfocused,
            "foci": foci,
        }))
    }
}

/// `at`, `by` µm below it in x and in y.
pub fn below(at: Position, by: f64) -> Position {
    Position {
        x: at.x - by,
        y: at.y - by,
        z: at.z,
    }
}

/// Whether `at`, and where the stage comes to it from, `approach` µm below, are within
/// `travel`: what isn't, if not.
fn within(travel: &Travel, at: Position, approach: f64) -> Result<(), String> {
    travel.check(at)?;
    travel
        .check(below(at, approach))
        .map_err(|why| format!("come to from {approach} µm below: {why}"))
}

tetera_ext_sdk::export!(workflows: [Tiled]);

#[cfg(test)]
mod tests;
