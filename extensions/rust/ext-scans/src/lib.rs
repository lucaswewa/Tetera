//! `ext-scans`, Tetera's raster and position scans (P3.04b): two more ways to take a dataset of
//! frames, as the workflows of an extension, `org.tetera.scans`.
//!
//! - **[`scans.raster`](Raster):** a rectangle in rows. Every row is taken the same way, along
//!   +x, the stage going back to each row's start and coming to it from below, so that its
//!   backlash is the same for every tile.
//! - **[`scans.positions`](Positions):** a list of named places, each come to from below, and
//!   focused if asked.
//!
//! Both check every place against the stage's travel before the first move, name each frame,
//! and keep their plan in the dataset (P3.04a).

#![forbid(unsafe_code)]

mod positions;
mod raster;

pub use positions::{MOST_PLACES, Place, Positions, PositionsParams};
pub use raster::{Autofocus, Grid, MOST_TILES, Raster, RasterParams, Tile};

use tetera_ext_sdk::instrument::{Position, Snap, Travel};
use tetera_ext_sdk::{Instrument, Level, Stop};

/// How far below each row's start, or each place, the stage comes from, in x and in y, µm, when
/// not given: more than any stage's backlash, as calibration's approach.
pub const APPROACH_UM: f64 = 20.0;

/// `at`, `by` µm below it in x and in y.
pub fn below(at: Position, by: f64) -> Position {
    Position {
        x: at.x - by,
        y: at.y - by,
        z: at.z,
    }
}

/// Whether a scan's approach and settle can be used: what's wrong if not.
fn check_how(approach_um: Option<f64>, settle_ms: Option<f64>) -> Result<(), String> {
    if let Some(a) = approach_um
        && !(a.is_finite() && a >= 0.0)
    {
        return Err(format!("its approach is 0 µm or more, not {a}"));
    }
    if let Some(s) = settle_ms
        && !(s.is_finite() && s >= 0.0)
    {
        return Err(format!("its settle is 0 ms or more, not {s}"));
    }
    Ok(())
}

/// Whether `at`, and where the stage comes to it from, `approach` µm below, are within
/// `travel`: what isn't, said of `what`.
fn within(travel: &Travel, at: Position, approach: f64, what: &str) -> Result<(), String> {
    travel.check(at).map_err(|why| format!("{what}: {why}"))?;
    travel
        .check(below(at, approach))
        .map_err(|why| format!("{what}, come to from {approach} µm below: {why}"))
}

/// How a scan takes each frame: the stage brought to it, focused if due, and the frame added
/// under its name.
struct Taker<'a, 'b> {
    instrument: &'a Instrument<'b>,
    /// How far below a row's start or a place the stage comes from, µm.
    approach: f64,
    /// How each frame is taken.
    snap: Snap,
    /// The autofocuses that found the focus.
    focused: u64,
    /// Where one didn't, and why.
    unfocused: Vec<serde_json::Value>,
}

impl<'a, 'b> Taker<'a, 'b> {
    fn new(
        instrument: &'a Instrument<'b>,
        approach_um: Option<f64>,
        settle_ms: Option<f64>,
    ) -> Self {
        Self {
            instrument,
            approach: approach_um.unwrap_or(APPROACH_UM),
            snap: Snap {
                recipe: None,
                settle_ms,
            },
            focused: 0,
            unfocused: Vec::new(),
        }
    }

    /// Brings the stage to `at` from below it, so that its last move is up x and up y.
    fn approach(&self, at: Position) -> Result<(), Stop> {
        if self.approach > 0.0 {
            self.instrument.move_to(below(at, self.approach))?;
        }
        self.instrument.move_to(at)?;
        Ok(())
    }

    /// Focuses at `at`: the focus's z, or none, the stage then put back at `at` and why said.
    fn focus(&mut self, at: Position, what: &str) -> Result<Option<f64>, Stop> {
        let found = self.instrument.autofocus()?;
        if let Some(z) = found.z {
            self.focused += 1;
            return Ok(Some(z));
        }
        let why = found.why.as_deref().unwrap_or("none was found");
        self.instrument.log(
            Level::Warn,
            &format!("no focus at {what}, so it is taken at z {} µm: {why}", at.z),
        );
        self.unfocused
            .push(serde_json::json!({ "at": what, "why": why }));
        self.instrument.move_to(at)?;
        Ok(None)
    }

    /// Takes a frame where the stage is, and adds it to the dataset as `name`.
    fn take(&self, name: &str) -> Result<(), Stop> {
        let frame = self.instrument.snap(&self.snap)?;
        self.instrument.add_named(&frame, name)?;
        Ok(())
    }
}

tetera_ext_sdk::export!(workflows: [Raster, Positions]);

#[cfg(test)]
mod tests;
