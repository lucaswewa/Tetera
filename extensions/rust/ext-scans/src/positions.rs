//! `scans.positions`: a list of named places, each come to from below, focused if asked, and
//! its frame named for it.

use crate::{Taker, check_how, within};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use tetera_ext_sdk::instrument::{MAX_NAME, NewDataset, Position};
use tetera_ext_sdk::{Instrument, Level, Stop, Workflow, WorkflowDescriptor};

/// The most places a run takes.
pub const MOST_PLACES: usize = 1_000;

/// A place to take a frame at.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Place {
    /// Its name, which its frame is given: up to 64 characters, not blank, and no other
    /// place's.
    pub name: String,
    /// Its x, µm.
    pub x: f64,
    /// Its y, µm.
    pub y: f64,
    /// Its z, µm: when not given, the last focus found, or else where the stage was at the
    /// start.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub z: Option<f64>,
}

/// `scans.positions`' parameters.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PositionsParams {
    /// The project the dataset goes into.
    pub project: String,
    /// The dataset's name.
    pub name: String,
    /// The places, in the order taken: from 1 to 1,000.
    pub places: Vec<Place>,
    /// Whether to autofocus at each place: not, when not given.
    #[serde(default)]
    pub autofocus: bool,
    /// How far below each place the stage comes from, in x and in y, µm: 20 when not given.
    #[serde(default)]
    pub approach_um: Option<f64>,
    /// How long the stage has been still when a frame's exposure starts, ms: 50 when not given.
    #[serde(default)]
    pub settle_ms: Option<f64>,
}

/// The workflow.
pub struct Positions;

impl Workflow for Positions {
    type Params = PositionsParams;

    fn descriptor(&self) -> WorkflowDescriptor {
        WorkflowDescriptor::new(
            "scans.positions",
            "Takes a frame at each of a list of named places, focused if asked, into a dataset.",
        )
    }

    fn check(&self, params: &PositionsParams) -> Result<(), String> {
        let p = params;
        if p.project.trim().is_empty() || p.name.trim().is_empty() {
            return Err("its project and its name aren't blank".into());
        }
        let n = p.places.len();
        if !(1..=MOST_PLACES).contains(&n) {
            return Err(format!("its places are from 1 to {MOST_PLACES}, not {n}"));
        }
        let mut names = BTreeSet::new();
        for (k, place) in (1..).zip(&p.places) {
            let name = &place.name;
            if name.trim().is_empty() || name.chars().count() > MAX_NAME {
                return Err(format!(
                    "place {k}'s name, {name:?}: a name is up to {MAX_NAME} characters, not blank"
                ));
            }
            if !names.insert(name.as_str()) {
                return Err(format!("two places are named {name:?}"));
            }
            let z = place.z.unwrap_or(0.0);
            if ![place.x, place.y, z].iter().all(|v| v.is_finite()) {
                return Err(format!(
                    "place {name:?}, at ({}, {}, {:?}) µm: its coordinates are numbers",
                    place.x, place.y, place.z
                ));
            }
        }
        check_how(p.approach_um, p.settle_ms)
    }

    fn run(&self, instrument: &Instrument<'_>, params: PositionsParams) -> Result<Value, Stop> {
        let p = &params;
        let state = instrument.state()?;
        let start = state.position.z;
        let mut taker = Taker::new(instrument, p.approach_um, p.settle_ms);
        // Every place, and where it is come to from, before the first move. A place without its z
        // is checked at the start's: a focus found later is within the travel anyway.
        for place in &p.places {
            let at = Position {
                x: place.x,
                y: place.y,
                z: place.z.unwrap_or(start),
            };
            within(
                &state.travel,
                at,
                taker.approach,
                &format!("place {:?}", place.name),
            )?;
        }
        let n = p.places.len();
        let plan = json!({
            "kind": "positions",
            "places": p.places,
            "autofocus": p.autofocus,
            "approach_um": taker.approach,
            "start_z": start,
        });
        instrument.dataset(NewDataset::new(&p.project, &p.name, n as u64).plan(plan))?;
        let mut focus = None;
        for (i, place) in p.places.iter().enumerate() {
            let what = format!("place {:?}", place.name);
            instrument.progress(i as f64 / n as f64, &format!("{what}, {} of {n}", i + 1))?;
            let at = Position {
                x: place.x,
                y: place.y,
                z: place.z.or(focus).unwrap_or(start),
            };
            taker.approach(at)?;
            if p.autofocus
                && let Some(found) = taker.focus(at, &what)?
            {
                focus = Some(found);
            }
            taker.take(&place.name)?;
        }
        instrument.progress(1.0, "written")?;
        let made = instrument.finish()?;
        instrument.log(Level::Info, &format!("{n} places taken"));
        Ok(json!({
            "dataset": made.id,
            "frames": made.frames,
            "focused": taker.focused,
            "unfocused": taker.unfocused,
        }))
    }
}
