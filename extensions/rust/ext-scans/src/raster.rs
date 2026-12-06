//! `scans.raster`: a rectangle in rows, every row taken along +x.
//!
//! The stock snake (P1.17a) takes every other row backwards, so that half of its tiles are come
//! to from the other side, and are off by the stage's backlash from the rest: a stitch must find
//! it. The raster goes back to each row's start instead, and comes to it from below in x and y,
//! as calibration comes to its places: each tile is then off the same way, and only the returns
//! cost time.

use crate::{Taker, check_how, within};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use tetera_ext_sdk::instrument::{NewDataset, Position};
use tetera_ext_sdk::{Instrument, Level, Stop, Workflow, WorkflowDescriptor};

/// The most tiles a raster takes.
pub const MOST_TILES: u64 = 10_000;

/// When a raster autofocuses.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "at", rename_all = "snake_case", deny_unknown_fields)]
pub enum Autofocus {
    /// Never: every tile at the raster's z.
    Never,
    /// At the first tile; the rest at its focus.
    #[default]
    First,
    /// At every `tiles`th tile, the first included; those after at its focus.
    Every {
        /// How many tiles apart, 1 or more.
        tiles: u32,
    },
}

impl Autofocus {
    /// Whether tile `i`, from 0 in the order taken, is focused.
    pub fn at(self, i: u64) -> bool {
        match self {
            Self::Never => false,
            Self::First => i == 0,
            Self::Every { tiles } => tiles > 0 && i.is_multiple_of(u64::from(tiles)),
        }
    }
}

/// `scans.raster`'s parameters.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RasterParams {
    /// The project the dataset goes into.
    pub project: String,
    /// The dataset's name.
    pub name: String,
    /// One corner's x, µm.
    pub x0: f64,
    /// Its y, µm.
    pub y0: f64,
    /// The opposite corner's x, µm.
    pub x1: f64,
    /// Its y, µm.
    pub y1: f64,
    /// What neighbouring tiles share, a fraction of the field: 0 to 0.5.
    pub overlap: f64,
    /// The z the tiles are taken at, µm, until a focus is found: where the stage is, when not
    /// given.
    #[serde(default)]
    pub z: Option<f64>,
    /// When to autofocus: at the first tile, when not given.
    #[serde(default)]
    pub autofocus: Autofocus,
    /// How far below each row's start the stage comes from, in x and in y, µm: 20 when not
    /// given.
    #[serde(default)]
    pub approach_um: Option<f64>,
    /// How long the stage has been still when a frame's exposure starts, ms: 50 when not given.
    #[serde(default)]
    pub settle_ms: Option<f64>,
}

/// A raster's tiles: the first one's middle, the steps between them, and how many across and
/// down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grid {
    /// The first tile's middle, µm: the lowest x and y.
    pub first: [f64; 2],
    /// From one tile to the next, across and down, µm.
    pub step: [f64; 2],
    /// How many across, and how many rows.
    pub tiles: [u64; 2],
}

/// A tile, in the order taken.
#[derive(Debug, Clone, PartialEq)]
pub struct Tile {
    /// Its row, from 0, up y.
    pub row: u64,
    /// Its column, from 0, up x.
    pub col: u64,
    /// Its middle, µm.
    pub at: [f64; 2],
    /// Its name: `r` and its row, `c` and its column, from 1, each as wide as the largest.
    pub name: String,
}

/// One axis of a grid: the first tile's middle, the step, and how many, the tiles centred on
/// `lo` to `hi` and covering it, as the stock snake's (P1.17a).
fn axis(lo: f64, hi: f64, field: f64, overlap: f64) -> (f64, f64, u64) {
    let step = field * (1.0 - overlap);
    let span = hi - lo;
    // A hair under each whole step, so that a span of exactly n steps isn't taken for more.
    let n = if span <= field {
        1
    } else {
        // Saturates, for a span far beyond any stage: such a grid is refused for its size.
        ((span - field) / step - 1e-9).ceil() as u64 + 1
    };
    let covered = field + (n - 1) as f64 * step;
    (lo + field / 2.0 - (covered - span) / 2.0, step, n)
}

impl Grid {
    /// The grid over the rectangle from `corners[0]` to `corners[1]`, of tiles of `field` µm that
    /// share `overlap` of it with their neighbours: or why there is none. The corners are
    /// numbers, and the overlap 0 to 0.5, as the workflow's check has them.
    pub fn new(corners: [[f64; 2]; 2], field: [f64; 2], overlap: f64) -> Result<Self, String> {
        let [[x0, y0], [x1, y1]] = corners;
        if !(field.iter().all(|f| f.is_finite() && *f > 0.0)) {
            return Err(format!(
                "a field of {field:?} µm: there is no frame to tile with"
            ));
        }
        let (fx, dx, nx) = axis(x0.min(x1), x0.max(x1), field[0], overlap);
        let (fy, dy, ny) = axis(y0.min(y1), y0.max(y1), field[1], overlap);
        let grid = Self {
            first: [fx, fy],
            step: [dx, dy],
            tiles: [nx, ny],
        };
        if grid.count() > MOST_TILES {
            return Err(format!(
                "{nx} × {ny} tiles of {:.0} × {:.0} µm: a raster takes {MOST_TILES} at most",
                field[0], field[1]
            ));
        }
        Ok(grid)
    }

    /// How many tiles.
    pub fn count(&self) -> u64 {
        self.tiles[0].saturating_mul(self.tiles[1])
    }

    /// Each tile, in the order taken: row by row up y, and each row along +x.
    pub fn tiles(&self) -> Vec<Tile> {
        let [nx, ny] = self.tiles;
        let (wide, high) = (nx.to_string().len(), ny.to_string().len());
        let mut tiles = Vec::with_capacity(self.count() as usize);
        for row in 0..ny {
            for col in 0..nx {
                tiles.push(Tile {
                    row,
                    col,
                    at: [
                        self.first[0] + col as f64 * self.step[0],
                        self.first[1] + row as f64 * self.step[1],
                    ],
                    name: format!("r{:0high$}c{:0wide$}", row + 1, col + 1),
                });
            }
        }
        tiles
    }
}

/// The workflow.
pub struct Raster;

impl Workflow for Raster {
    type Params = RasterParams;

    fn descriptor(&self) -> WorkflowDescriptor {
        WorkflowDescriptor::new(
            "scans.raster",
            "Takes a rectangle in rows, every row along +x from its start, into a dataset.",
        )
    }

    fn check(&self, params: &RasterParams) -> Result<(), String> {
        let p = params;
        if p.project.trim().is_empty() || p.name.trim().is_empty() {
            return Err("its project and its name aren't blank".into());
        }
        if ![p.x0, p.y0, p.x1, p.y1].iter().all(|v| v.is_finite()) {
            return Err(format!(
                "its corners, ({}, {}) and ({}, {}) µm, are numbers",
                p.x0, p.y0, p.x1, p.y1
            ));
        }
        if !(0.0..=0.5).contains(&p.overlap) {
            return Err(format!("its overlap is 0 to 0.5, not {}", p.overlap));
        }
        if let Some(z) = p.z
            && !z.is_finite()
        {
            return Err(format!("its z is a number, not {z}"));
        }
        if p.autofocus == (Autofocus::Every { tiles: 0 }) {
            return Err("it autofocuses every tile or more, not every 0".into());
        }
        check_how(p.approach_um, p.settle_ms)
    }

    fn run(&self, instrument: &Instrument<'_>, params: RasterParams) -> Result<Value, Stop> {
        let p = &params;
        let state = instrument.state()?;
        let corners = [[p.x0, p.y0], [p.x1, p.y1]];
        let grid = Grid::new(corners, state.field, p.overlap)?;
        let tiles = grid.tiles();
        let mut taker = Taker::new(instrument, p.approach_um, p.settle_ms);
        let mut z = p.z.unwrap_or(state.position.z);
        let place = |tile: &Tile, z: f64| Position {
            x: tile.at[0],
            y: tile.at[1],
            z,
        };
        // Every tile, and where each row is come to from, before the first move.
        for tile in &tiles {
            let approach = if tile.col == 0 { taker.approach } else { 0.0 };
            within(
                &state.travel,
                place(tile, z),
                approach,
                &format!("tile {}", tile.name),
            )?;
        }
        let n = grid.count();
        let plan = json!({
            "kind": "raster",
            "corners": corners,
            "overlap": p.overlap,
            "field_um": state.field,
            "grid": grid.tiles,
            "first": grid.first,
            "step_um": grid.step,
            "z": z,
            "autofocus": p.autofocus,
            "approach_um": taker.approach,
        });
        instrument.dataset(NewDataset::new(&p.project, &p.name, n).plan(plan))?;
        for (i, tile) in (0..).zip(&tiles) {
            let done = i as f64 / n as f64;
            instrument.progress(done, &format!("tile {} of {n}, {}", i + 1, tile.name))?;
            let at = place(tile, z);
            if tile.col == 0 {
                // Back to the row's start, come to from below.
                taker.approach(at)?;
            } else {
                instrument.move_to(at)?;
            }
            if p.autofocus.at(i)
                && let Some(found) = taker.focus(at, &format!("tile {}", tile.name))?
            {
                z = found;
            }
            taker.take(&tile.name)?;
        }
        instrument.progress(1.0, "written")?;
        let made = instrument.finish()?;
        let [nx, ny] = grid.tiles;
        instrument.log(Level::Info, &format!("a raster of {nx} × {ny} tiles"));
        Ok(json!({
            "dataset": made.id,
            "frames": made.frames,
            "grid": grid.tiles,
            "step_um": grid.step,
            "focused": taker.focused,
            "unfocused": taker.unfocused,
        }))
    }
}
