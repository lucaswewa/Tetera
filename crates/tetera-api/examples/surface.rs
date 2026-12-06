//! The section's surface, seen (P3.05a): the simulated section tilts and bows, and the camera
//! sees each pixel's own distance to focus.
//!
//! 1. On a section tilted 5 µm a mm in x, autofocus at 20× at two places 2 mm apart, each from
//!    the flat section's focus. The two differ by the tilt, 10 µm, within a quarter of the
//!    depth of field, and each lies near the true surface under it.
//! 2. On one tilted 20 µm a mm, a frame across the tilt, focused on its left quarter, then on
//!    its right: each eighth of the frame's width, how much sharper it is focused on the left
//!    than on the right. The left is sharp where the right is blurred, and the other way round.
//!
//! Each place is the nearest to the start, up or down y, whose field is mostly tissue. Where
//! the tissue is, and the true surface, are read over HTTP: the simulation's ground truth
//! (P3.05a′).
//!
//! Run it with `cargo run --release -p tetera-api --features cuda --example surface`, for the
//! MIChrome 20's 5,472 × 3,648 on the GPU; `-- --smoke` on a 912 × 608 sensor on the CPU, its
//! frame too narrow for the tilt to show much, and its autofocus searching ±4 depths of field.

use serde_json::json;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tetera_api::instrument::{
    Instrument, ObjectivesConfig, Sample, SensorSize, SimulatorConfig, SurfaceTruth,
};
use tetera_core::{Frame, StagePos, Um};
use tetera_hal::Stage;
use tetera_hal::camera::{Camera, CameraConfig};
use tetera_hal::objective::ObjectiveMount;
use tetera_sim::levels::STEP;
use tetera_workflows::{AutofocusRequest, FocusRig, SearchOptions, autofocus, depth_of_field};

#[allow(dead_code, reason = "each example takes what it needs of the helpers")]
#[path = "http/mod.rs"]
mod http;
use http::{Fallible, Server, focus, invoke};

/// The simulator's start: the surface tilts about it.
const START: (f64, f64) = (5_800.0, 6_100.0);
/// The two places autofocused at, apart in x, µm.
const APART: f64 = 2_000.0;
/// How much of a field is to be tissue.
const MOSTLY: f64 = 0.75;

fn main() -> Fallible<()> {
    let smoke = std::env::args().any(|a| a == "--smoke");
    let simulator = SimulatorConfig {
        gpu: !smoke,
        sensor: if smoke {
            SensorSize::Small
        } else {
            SensorSize::Auto
        },
        clock_rate: if smoke { 10.0 } else { 1.0 },
        start: [START.0, START.1, 1_002.0],
        sample: Some(tilted(5.0)),
        ..SimulatorConfig::default()
    };
    let instrument = Arc::new(Instrument::new(&simulator, &ObjectivesConfig::default())?);
    let root = std::env::temp_dir().join(format!("tetera-surface-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let runtime = tokio::runtime::Runtime::new()?;
    let server = Server::start(&runtime, &instrument, &root)?;
    let result = run(&instrument, server.addr, &simulator, smoke);
    let stopped = server.stop(&runtime);
    let _ = std::fs::remove_dir_all(&root);
    result.and(stopped)?;
    if smoke {
        println!("\nsmoke: ok");
    }
    Ok(())
}

fn run(
    instrument: &Instrument,
    addr: SocketAddr,
    simulator: &SimulatorConfig,
    smoke: bool,
) -> Fallible<()> {
    instrument.objectives.fit(Some("20x"))?;
    let compute = instrument.compute();
    let middle = simulator.section_z + f64::from(Sample::default().thickness) / 2.0;
    let d = depth(instrument)?;
    println!(
        "The virtual instrument: the camera on the {} ({} × {}), at 20×, its depth of field {d:.2} µm; the section's middle in focus at {middle} µm at the start, ({}, {}) µm.",
        compute.backend, compute.sensor[0], compute.sensor[1], START.0, START.1
    );
    let pixel = instrument.sensor_pixel_um() / 20.0;
    let field = (
        f64::from(compute.sensor[0]) * pixel,
        f64::from(compute.sensor[1]) * pixel,
    );

    // 1. Autofocus at two places on a section tilted 5 µm a mm.
    let y = nearest(|y| {
        Ok(tissue(addr, (START.0, y), field)? >= MOSTLY
            && tissue(addr, (START.0 + APART, y), field)? >= MOSTLY)
    })?;
    let (first, second) = ((START.0, y), (START.0 + APART, y));
    // The smoke run searches ±4 depths of field, not ±8: enough for the tilt's 10 µm, 2.9 of
    // them, in the time a gate gives a smoke run in a debug build.
    let request = AutofocusRequest {
        options: SearchOptions {
            range: if smoke { 4.0 } else { 8.0 },
            ..SearchOptions::default()
        },
        ..AutofocusRequest::default()
    };
    instrument.camera.start(instrument.bus.clone())?;
    let mut found = Vec::new();
    for (x, y) in [first, second] {
        move_to(instrument, x, y, middle)?;
        let r = autofocus(&rig(instrument), &request, &mut |_, _| Ok(()))?;
        let z = r
            .focus
            .found()
            .map_err(|e| format!("no focus at ({x}, {y}): {e}"))?;
        let truth = focus(addr, x, y)?;
        println!(
            "  At ({x}, {y}) µm, its field {:.0} % tissue: autofocus found {z:.2} µm; the section's middle is at {truth:.2} µm there, {:+.2} of the depth of field away.",
            100.0 * tissue(addr, (x, y), field)?,
            (z - truth) / d
        );
        found.push(z);
    }
    instrument.camera.stop()?;
    let apart = found[1] - found[0];
    let tilt = focus(addr, second.0, second.1)? - focus(addr, first.0, first.1)?;
    let off = (apart - tilt).abs() / d;
    println!(
        "On a section tilted 5 µm a mm, the two 2 mm apart: {apart:.2} µm apart, against the tilt's {tilt:.2}, within {off:.2} of the depth of field; the bar, a quarter."
    );
    if off > 0.25 {
        return Err(format!("the two foci {apart:.2} µm apart, not {tilt:.2}").into());
    }

    // 2. A frame across a steeper tilt, after one of a flat section for its time.
    instrument.camera.configure(&CameraConfig {
        mode: 0,
        bit_depth: 12,
        ..instrument.camera.config()
    })?;
    let edges = |y: f64| -> Fallible<f64> {
        let eighth = (field.0 / 8.0, field.1);
        let at = |k: f64| tissue(addr, (START.0 + k * 7.0 / 16.0 * field.0, y), eighth);
        Ok(at(-1.0)?.min(at(1.0)?))
    };
    let (x, y) = (START.0, nearest(|y| Ok(edges(y)? >= MOSTLY))?);
    load(addr, tilted(0.0))?;
    move_to(instrument, x, y, middle)?;
    instrument.camera.snap(Duration::from_secs(60))?;
    let began = Instant::now();
    instrument.camera.snap(Duration::from_secs(60))?;
    let flat = began.elapsed();
    load(addr, tilted(20.0))?;
    let width = field.0;
    let (left, right) = (x - width / 4.0, x + width / 4.0);
    let rise = focus(addr, x + width / 2.0, y)? - focus(addr, x - width / 2.0, y)?;
    let levels = 1 + (rise / (STEP * d)).ceil() as u32;
    println!(
        "\nOn a section tilted 20 µm a mm, at ({x}, {y}) µm, its left and right eighths at least {:.0} % tissue, a frame {width:.0} µm across rises {rise:.1} µm from its left edge to its right: {:.1} depths of field, about {levels} levels a quarter of one apart.",
        100.0 * edges(y)?,
        rise / d
    );
    instrument.camera.snap(Duration::from_secs(60))?;
    let mut sharpness = Vec::new();
    let mut took = Vec::new();
    for at in [left, right] {
        move_to(instrument, x, y, focus(addr, at, y)?)?;
        let began = Instant::now();
        let frame = instrument.camera.snap(Duration::from_secs(60))?;
        took.push(began.elapsed());
        sharpness.push(eighths(&frame));
    }
    println!(
        "A frame taken in {} and {} ms across the tilt, against {} ms on a flat section.",
        took[0].as_millis(),
        took[1].as_millis(),
        flat.as_millis()
    );
    let ratios: Vec<f64> = sharpness[0]
        .iter()
        .zip(&sharpness[1])
        .map(|(l, r)| l / r)
        .collect();
    println!(
        "Each eighth across, left to right: how much sharper focused on the left quarter's middle than on the right's.\n  {}",
        ratios
            .iter()
            .map(|r| format!("{r:.2}"))
            .collect::<Vec<_>>()
            .join("  ")
    );
    // Where each is focused, the left quarter's two eighths and the right's.
    let bar = if smoke { 1.0 } else { 1.3 };
    let (sharper, blurred) = (ratios[1].min(ratios[2]), ratios[5].max(ratios[6]));
    if !(sharper > bar && blurred < 1.0 / bar) {
        return Err(format!(
            "the left quarter at least {sharper:.2} and the right at most {blurred:.2} as sharp, focused on the left as on the right; the bar, {bar} and 1 / {bar}"
        )
        .into());
    }
    Ok(())
}

/// Puts `sample` on the stage, over HTTP.
fn load(addr: SocketAddr, sample: Sample) -> Fallible<()> {
    invoke(addr, "/simulation/load", serde_json::to_value(sample)?)?;
    Ok(())
}

/// The default sample, its section tilted `tilt` µm a mm in x.
fn tilted(tilt: f64) -> Sample {
    Sample {
        surface: Some(SurfaceTruth {
            tilt_um_per_mm: [tilt, 0.0],
            ..SurfaceTruth::FLAT
        }),
        ..Sample::default()
    }
}

/// The y nearest the start's, up or down in steps of 100 µm within 3 mm, that is `fine`.
fn nearest(fine: impl Fn(f64) -> Fallible<bool>) -> Fallible<f64> {
    for k in 0..=30 {
        for y in [
            START.1 + 100.0 * f64::from(k),
            START.1 - 100.0 * f64::from(k),
        ] {
            if fine(y)? {
                return Ok(y);
            }
        }
    }
    Err("no place on tissue within 3 mm of the start".into())
}

/// How much of the field `size` µm about `at` is tissue: the ground truth's mask, its mean on
/// a grid 4 µm apart.
fn tissue(addr: SocketAddr, at: (f64, f64), size: (f64, f64)) -> Fallible<f64> {
    let region = json!({
        "x": [at.0 - size.0 / 2.0, at.0 + size.0 / 2.0],
        "y": [at.1 - size.1 / 2.0, at.1 + size.1 / 2.0],
    });
    let truth = invoke(
        addr,
        "/simulation/ground_truth",
        json!({ "region": region, "step": 4.0, "nuclei": false }),
    )?;
    let mask: Vec<f64> = truth["tissue"]
        .as_array()
        .ok_or_else(|| format!("no mask: {truth}"))?
        .iter()
        .filter_map(serde_json::Value::as_f64)
        .collect();
    Ok(mask.iter().sum::<f64>() / mask.len().max(1) as f64)
}

/// Each eighth of `frame`'s width: the sum of the squared steps between neighbours of one
/// colour along its rows.
fn eighths(frame: &Frame) -> Vec<f64> {
    let l = frame.layout();
    let (w, h) = (l.width as usize, l.height as usize);
    let at = |row: usize, col: usize| {
        let i = row * l.stride + 2 * col;
        f64::from(u16::from_le_bytes([frame.data()[i], frame.data()[i + 1]]))
    };
    (0..8)
        .map(|k| {
            let (from, to) = (k * w / 8, ((k + 1) * w / 8).min(w - 2));
            (0..h)
                .flat_map(|row| (from..to).map(move |col| (row, col)))
                .map(|(row, col)| (at(row, col + 2) - at(row, col)).powi(2))
                .sum()
        })
        .collect()
}

/// The fitted objective's depth of field, µm.
fn depth(instrument: &Instrument) -> Fallible<f64> {
    let o = instrument.objectives.fitted().ok_or("no objective")?;
    Ok(depth_of_field(
        o.magnification,
        o.numerical_aperture,
        instrument.sensor_pixel_um(),
    ))
}

/// The stage to (`x`, `y`, `z`), and waited for.
fn move_to(instrument: &Instrument, x: f64, y: f64, z: f64) -> Fallible<()> {
    instrument
        .stage
        .move_to(StagePos::new(Um(x), Um(y), Um(z)), None)?;
    instrument.stage.wait(Duration::from_secs(60))?;
    Ok(())
}

/// Autofocus's rig on `instrument`, the stream already running.
fn rig(instrument: &Instrument) -> FocusRig<'_> {
    FocusRig {
        camera: instrument.camera.as_ref(),
        stage: instrument.stage.as_ref(),
        bus: &instrument.bus,
        live: None,
        objective: instrument.objectives.fitted(),
        sensor_pixel_um: instrument.sensor_pixel_um(),
    }
}
