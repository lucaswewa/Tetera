//! The pixel's size from a checkerboard (P5.04b, ADR-0023), on the virtual instrument: the
//! simulator's board of 10 µm squares under each objective, one frame each, no moves, the
//! pixel found against the simulator's true pixel and its nominal, and the board's angle
//! against the camera's mounting; then with the camera turned 30°, and the refusals, on the
//! blank field and with the board far out of focus.
//!
//! Each pixel found must be within 0.2 % of the truth, or it fails. Run it with
//! `cargo run --release -p tetera-api --features cuda --example checkerboard`; `-- --smoke`
//! takes a small sensor on the CPU, 912 × 608, on which the board's squares at 20× and 50×
//! are too few for its field, and refused.

use tetera_api::instrument::{
    Instrument, ObjectivesConfig, SensorSize, SimulatorConfig, TargetKind, Truths,
};
use tetera_core::{StagePos, Um};
use tetera_hal::objective::ObjectiveMount;
use tetera_sim::light::CHANNEL;
use tetera_workflows::calibrate::{CalibrationRig, CheckerboardRequest, checkerboard};

/// How near the truth each pixel found must be.
const WITHIN: f64 = 0.002;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let smoke = std::env::args().any(|a| a == "--smoke");
    let simulator = |angle: f64| SimulatorConfig {
        gpu: !smoke,
        sensor: if smoke {
            SensorSize::Small
        } else {
            SensorSize::Auto
        },
        truths: Truths {
            mounting_angle_deg: angle,
            ..Truths::default()
        },
        ..SimulatorConfig::default()
    };
    let objectives = ["5x", "10x", "20x", "50x"];
    for angle in [Truths::default().mounting_angle_deg, 30.0] {
        let instrument = Instrument::new(&simulator(angle), &ObjectivesConfig::default())?;
        let compute = instrument.compute().clone();
        let report = instrument.truths();
        let side = report.checkerboard.side_um;
        println!(
            "\nThe virtual instrument: the camera on the {} ({} × {}), mounted at {angle}°; the checkerboard's squares {side} µm.",
            compute.backend, compute.sensor[0], compute.sensor[1]
        );
        for name in objectives {
            instrument.objectives.fit(Some(name))?;
            instrument.load_target(TargetKind::Checkerboard, None)?;
            let truth = report
                .objectives
                .iter()
                .find(|o| o.name == name)
                .ok_or("an objective not in the catalogue")?
                .pixel_um;
            let rig = CalibrationRig {
                camera: instrument.camera.as_ref(),
                stage: instrument.stage.as_ref(),
                light: instrument.light.as_ref(),
                channel: CHANNEL,
                bus: &instrument.bus,
                live: None,
                objective: instrument.objectives.fitted(),
                sensor_pixel_um: instrument.sensor_pixel_um(),
            };
            match checkerboard(
                &rig,
                &CheckerboardRequest { pitch_um: side },
                &mut |_, _| Ok(()),
            ) {
                Ok(r) => {
                    let off = r.pixel_um / truth - 1.0;
                    println!(
                        "  {name}: a pixel of {:.5} µm, {:+.4} % off the true {truth:.5}; {:.4} times the nominal {:.5}; the diagonals {:.2} and {:.2} pixels, {:.3}° apart; the board at {:+.3}° to the sensor's rows; {:.2} s.",
                        r.pixel_um,
                        100.0 * off,
                        r.ratio,
                        r.nominal_pixel_um,
                        r.periods_px[0],
                        r.periods_px[1],
                        r.between_deg,
                        r.board_angle_deg,
                        r.seconds
                    );
                    if off.abs() > WITHIN {
                        return Err(format!("{name}: {:+.3} % off the truth", 100.0 * off).into());
                    }
                }
                Err(e)
                    if smoke
                        && ["20x", "50x"].contains(&name)
                        && (e.message().contains("too few squares")
                            || e.message().contains("no grid stands out")) =>
                {
                    println!("  {name}: refused, as the small sensor sees too little: {e}.")
                }
                Err(e) => return Err(format!("{name}: {e}").into()),
            }
        }
    }

    // The refusals, at 10×: the blank field, which the default exposure saturates, and the
    // board 300 µm out of focus.
    let instrument = Instrument::new(&simulator(0.6), &ObjectivesConfig::default())?;
    instrument.objectives.fit(Some("10x"))?;
    let side = instrument.truths().checkerboard.side_um;
    let rig = CalibrationRig {
        camera: instrument.camera.as_ref(),
        stage: instrument.stage.as_ref(),
        light: instrument.light.as_ref(),
        channel: CHANNEL,
        bus: &instrument.bus,
        live: None,
        objective: instrument.objectives.fitted(),
        sensor_pixel_um: instrument.sensor_pixel_um(),
    };
    let request = CheckerboardRequest { pitch_um: side };
    instrument.unload()?;
    match checkerboard(&rig, &request, &mut |_, _| Ok(())) {
        Err(e) => println!("\nThe blank field at 10×: refused, {e}."),
        Ok(r) => return Err(format!("the blank field gave a pixel: {r:?}").into()),
    }
    instrument.load_target(TargetKind::Checkerboard, None)?;
    let here = instrument.stage.reading()?.position;
    instrument
        .stage
        .move_to(StagePos::new(here.x, here.y, Um(here.z.um() + 300.0)), None)?;
    instrument.stage.wait(std::time::Duration::from_secs(60))?;
    match checkerboard(&rig, &request, &mut |_, _| Ok(())) {
        Err(e) => println!("The board 300 µm out of focus: refused, {e}."),
        Ok(r) => return Err(format!("the board out of focus gave a pixel: {r:?}").into()),
    }
    Ok(())
}
