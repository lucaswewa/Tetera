//! `ext-spiral-scan`, a sample Rust extension of Tetera (P2.06a″, ADR-0029): one workflow,
//! `samples.spiral_scan`, which takes frames along a spiral from where the stage is, into a
//! dataset. It is written in safe Rust against the SDK's `Workflow`, and exported with
//! `export!`.
//!
//! Each frame is named for its point on the spiral, and the dataset keeps the spiral as its
//! plan (P3.04a). The frames are written behind the run, so each `add` returns at once: the
//! result says how long they took.

#![forbid(unsafe_code)]

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use std::f64::consts::TAU;
use std::time::Instant;
use tetera_ext_sdk::instrument::{NewDataset, Position, Snap};
use tetera_ext_sdk::{Instrument, Level, Stop, Workflow, WorkflowDescriptor};

/// The most frames a run takes.
const MOST: u64 = 10_000;

/// How much of the frame's shorter side the spacing is, when none is given.
const COVER: f64 = 0.9;

/// `samples.spiral_scan`'s parameters.
#[derive(Debug, Clone, PartialEq, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Params {
    /// The project the dataset goes into.
    pub project: String,
    /// The dataset's name.
    pub name: String,
    /// How many frames, from 1 to 10,000.
    pub frames: u64,
    /// How far apart the spiral's turns are, and the frames along it, µm: nine tenths of the
    /// frame's shorter side when not given. The first frames are closer, as the spiral is most
    /// curled in its middle.
    #[serde(default)]
    pub spacing_um: Option<f64>,
}

/// The workflow.
pub struct SpiralScan;

impl Workflow for SpiralScan {
    type Params = Params;

    fn descriptor(&self) -> WorkflowDescriptor {
        WorkflowDescriptor::new(
            "samples.spiral_scan",
            "Takes frames along a spiral from where the stage is, into a dataset.",
        )
    }

    fn check(&self, params: &Params) -> Result<(), String> {
        if !(1..=MOST).contains(&params.frames) {
            return Err(format!(
                "its frames are from 1 to {MOST}, not {}",
                params.frames
            ));
        }
        if let Some(spacing) = params.spacing_um
            && !(spacing.is_finite() && spacing > 0.0)
        {
            return Err(format!("its spacing is more than 0 µm, not {spacing}"));
        }
        if params.project.is_empty() || params.name.is_empty() {
            return Err("its project and its name aren't empty".into());
        }
        Ok(())
    }

    fn run(&self, instrument: &Instrument<'_>, params: Params) -> Result<Value, Stop> {
        let state = instrument.state()?;
        let centre = state.position;
        let shorter = state.field[0].min(state.field[1]);
        let spacing = params.spacing_um.unwrap_or(COVER * shorter);
        let points: Vec<[f64; 2]> = spiral(spacing).take(params.frames as usize).collect();
        let plan = json!({
            "kind": "spiral",
            "centre": [centre.x, centre.y, centre.z],
            "spacing_um": spacing,
            "frames": params.frames,
        });
        let new = NewDataset::new(&params.project, &params.name, params.frames).plan(plan);
        instrument.dataset(new)?;
        let mut adds = Vec::with_capacity(points.len());
        for (n, [x, y]) in (1..).zip(points) {
            let done = (n - 1) as f64 / params.frames as f64;
            instrument.progress(done, &format!("frame {n} of {}", params.frames))?;
            instrument.move_to(Position {
                x: centre.x + x,
                y: centre.y + y,
                z: centre.z,
            })?;
            let frame = instrument.snap(&Snap::default())?;
            let began = Instant::now();
            instrument.add_named(&frame, &format!("point {n}"))?;
            adds.push(began.elapsed().as_secs_f64() * 1e3);
        }
        instrument.progress(1.0, "back to the middle")?;
        instrument.move_to(centre)?;
        let made = instrument.finish()?;
        instrument.log(Level::Info, &format!("a spiral of {} frames", made.frames));
        adds.sort_by(f64::total_cmp);
        Ok(json!({
            "dataset": made.id,
            "frames": made.frames,
            "spacing_um": spacing,
            "add_ms": { "median": adds[adds.len() / 2], "longest": adds[adds.len() - 1] },
        }))
    }
}

/// The points of an Archimedean spiral (r = bθ) from its middle: its turns `spacing` apart, and
/// the points as far apart along it. Their angles are found from the spiral's length, b/2 (θ√(1
/// + θ²) + asinh θ), by Newton's method (E. W. Weisstein, "Archimedes' Spiral", MathWorld).
fn spiral(spacing: f64) -> impl Iterator<Item = [f64; 2]> {
    let mut angle = 0.0_f64;
    (0_u32..).map(move |n| {
        // Over b, the length to point n, and the length's slope.
        let length = f64::from(n) * TAU;
        for _ in 0..50 {
            let root = angle.hypot(1.0);
            let step = (0.5 * (angle * root + angle.asinh()) - length) / root;
            angle -= step;
            if step.abs() < 1e-12 {
                break;
            }
        }
        let r = spacing / TAU * angle;
        [r * angle.cos(), r * angle.sin()]
    })
}

tetera_ext_sdk::export!(workflows: [SpiralScan]);

#[cfg(test)]
mod tests;
