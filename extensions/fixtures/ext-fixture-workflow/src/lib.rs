//! A fixture for the workflows' tests (P2.06a): one workflow that does as its parameters say,
//! well or badly.

use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};
use std::time::{Duration, Instant};
use tetera_ext_sdk::instrument::{Camera, Frame, Light, NewDataset, Position, Snap};
use tetera_ext_sdk::{Input, Instrument, Level, Stop, Workflow, WorkflowDescriptor};

/// What to do.
#[derive(Deserialize, JsonSchema)]
#[serde(tag = "does", rename_all = "snake_case", deny_unknown_fields)]
enum Params {
    /// Each call once, and what each said.
    Tour {
        /// Where to, in x, µm: 0 or more.
        x: f64,
    },
    /// Takes `count` frames, keeping `kept` of them, the camera binned `binning` times if
    /// given (P3.09a).
    Frames {
        count: usize,
        kept: usize,
        #[serde(default)]
        binning: Option<u32>,
    },
    /// Moves until it is cancelled, then ends as it should.
    Moves,
    /// Moves until it is cancelled, then says that all is well.
    Glosses,
    /// Goes on for `ms` after it is cancelled.
    Lingers { ms: u64 },
    /// Says it is cancelled, when it isn't.
    Fibs,
    /// Fails.
    Fails,
    /// Panics.
    Panics,
    /// Only logs, and gives its result.
    Nothing,
    /// On the GPU (P3.06b): a buffer of `bytes`, the first of them written and read back; the
    /// buffer never freed, if it `leaks`, for the host to free at the run's end; and held
    /// until the run is cancelled, if it `holds`.
    Gpu {
        bytes: usize,
        #[serde(default)]
        leaks: bool,
        #[serde(default)]
        holds: bool,
    },
}

/// The workflow.
struct Does;

impl Workflow for Does {
    type Params = Params;

    fn descriptor(&self) -> WorkflowDescriptor {
        WorkflowDescriptor::new("fixture.does", "Does as its parameters say.")
    }

    fn check(&self, params: &Params) -> Result<(), String> {
        match params {
            Params::Tour { x } if *x < 0.0 => Err(format!("x is 0 or more, not {x}")),
            _ => Ok(()),
        }
    }

    fn run(&self, instrument: &Instrument<'_>, params: Params) -> Result<Value, Stop> {
        match params {
            Params::Tour { x } => tour(instrument, x),
            Params::Frames {
                count,
                kept,
                binning,
            } => frames(instrument, count, kept, binning),
            Params::Moves => until_stopped(instrument).map(|()| json!(null)),
            Params::Glosses => {
                let _ = until_stopped(instrument);
                Ok(json!("all is well"))
            }
            Params::Lingers { ms } => {
                let _ = until_stopped(instrument);
                let until = Instant::now() + Duration::from_millis(ms);
                while Instant::now() < until {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(Stop::Cancelled)
            }
            Params::Fibs => Err(Stop::Cancelled),
            Params::Fails => Err("it is meant to fail".into()),
            Params::Panics => panic!("a fixture's workflow panics"),
            Params::Nothing => {
                instrument.log(Level::Info, "nothing to do");
                Ok(json!({ "did": "nothing" }))
            }
            Params::Gpu {
                bytes,
                leaks,
                holds,
            } => on_the_gpu(instrument, bytes, leaks, holds),
        }
    }
}

fn on_the_gpu(
    instrument: &Instrument<'_>,
    bytes: usize,
    leaks: bool,
    holds: bool,
) -> Result<Value, Stop> {
    let gpu = instrument.gpu();
    let mut buffer = gpu.alloc(bytes)?;
    let written: Vec<u8> = (1..=bytes.min(4) as u8).collect();
    buffer.upload(0, &written)?;
    let mut back = vec![0_u8; written.len()];
    buffer.download(0, &mut back)?;
    if holds {
        // Each call says *cancelled* once the run is.
        loop {
            if let Err(stop) = instrument.progress(0.5, "holding a buffer") {
                if leaks {
                    std::mem::forget(buffer);
                }
                return Err(stop);
            }
        }
    }
    if leaks {
        std::mem::forget(buffer);
    }
    Ok(json!({ "back": back }))
}

fn until_stopped(instrument: &Instrument<'_>) -> Result<(), Stop> {
    loop {
        instrument.move_to(Position::default())?;
    }
}

/// A frame's samples, added up.
fn sum(frame: &Frame<'_>) -> Result<u64, Stop> {
    let add = |row: &[u16]| row.iter().map(|s| u64::from(*s)).sum::<u64>();
    match frame.image()? {
        Input::Raw(raw) => Ok(raw.sites.rows().map(add).sum()),
        Input::U16(image) => Ok(image.rows().map(add).sum()),
        _ => Err("another kind of frame".into()),
    }
}

fn tour(instrument: &Instrument<'_>, x: f64) -> Result<Value, Stop> {
    let state = instrument.state()?;
    instrument.progress(0.25, "moving")?;
    let moved = instrument.move_to(Position {
        x,
        ..state.position
    })?;
    let light = instrument.light(Light {
        channel: state.lights[0].channel.clone(),
        on: true,
        intensity: 0.5,
        colour_temperature_k: None,
    })?;
    let camera = instrument.camera(Camera {
        exposure_ms: Some(4.0),
        gain: None,
        binning: None,
    })?;
    let refused = instrument
        .snap(&Snap {
            recipe: Some("missing".into()),
            settle_ms: None,
        })
        .err()
        .map(|why| why.to_string());
    instrument.dataset(NewDataset::new("p", "d", 2))?;
    let raw = instrument.snap(&Snap::default())?;
    let seen = instrument.snap(&Snap {
        recipe: Some("view".into()),
        settle_ms: Some(0.0),
    })?;
    let added = instrument.add(&raw)?;
    let sums = [sum(&raw)?, sum(&seen)?];
    let at = raw.position();
    let numbers = seen.numbers().clone();
    let focused = instrument.autofocus()?;
    let made = instrument.finish()?;
    Ok(json!({
        "state": state, "moved": moved, "light": light, "camera": camera, "refused": refused,
        "added": added, "sums": sums, "at": at, "numbers": numbers, "focused": focused,
        "made": made,
    }))
}

fn frames(
    instrument: &Instrument<'_>,
    count: usize,
    kept: usize,
    binning: Option<u32>,
) -> Result<Value, Stop> {
    if binning.is_some() {
        instrument.camera(Camera {
            binning,
            ..Camera::default()
        })?;
    }
    let mut held = Vec::new();
    let mut total = 0;
    for _ in 0..count {
        let frame = instrument.snap(&Snap::default())?;
        total += sum(&frame)?;
        held.push(frame);
        if held.len() > kept {
            held.remove(0);
        }
    }
    // Those kept are still as they were taken.
    let mut again = Vec::new();
    for frame in &held {
        again.push(sum(frame)?);
    }
    Ok(json!({ "total": total, "held": again }))
}

tetera_ext_sdk::export!(workflows: [Does]);
