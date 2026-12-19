//! The calibration routines (P1.18b, ADR-0023), every one at 10× on the virtual instrument,
//! each against what the simulator truly does:
//!
//! - **the master darks,** 16 frames with the light off in the live view's configuration and
//!   in each mode at its deepest bits: their level above the black level, their spread, and
//!   the hot pixels found against the truth's; and a dark with a light set by hand left on,
//!   refused (P5.04a);
//! - **the master flat,** on the blank field, defocused, at two places the stage moves the
//!   slide between (P5.04a): its level, the share of sites that moved, and the blank field's
//!   evenness after it and before;
//! - **the pixel's size and the camera's rotation,** on the H&E section, focused first by
//!   Brenner's gradient: four
//!   stage moves registered by phase correlation, against the true pixel and the mount's angle;
//! - **white balance and the colour matrix** on the colour chart: ΔE00 over its patches with
//!   white balance alone, with the CCM, and with the root-polynomial fit.
//!
//! Run it with `cargo run --release -p tetera-api --features cuda --example calibrate`;
//! `-- --smoke` takes a tiny sensor on the CPU.

use std::time::Duration;
use tetera_api::instrument::{
    Instrument, ObjectivesConfig, SensorSize, SimulatorConfig, TargetKind,
};
use tetera_hal::camera::CameraConfig;
use tetera_hal::illumination::ManualIllumination;
use tetera_hal::objective::ObjectiveMount;
use tetera_imaging::correct::DarkLibrary;
use tetera_imaging::focus::FocusMeasure;
use tetera_sim::light::CHANNEL;
use tetera_sim::noise::Seed;
use tetera_sim::sensor::{FixedPattern, fixed_at};
use tetera_workflows::calibrate::{
    CalibrationRig, Chart, ColourRequest, DarkRequest, FlatRequest, PixelSizeRequest,
    SECOND_PLACE_UM, Second, colour, master_dark, master_flat, pixel_size,
};
use tetera_workflows::{AutofocusRequest, FocusRig, autofocus};

/// The live view's exposure, ms: the blank field's brightest colour 40 to 80 % of full scale less its dark.
const EXPOSURE_MS: u64 = 5;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let smoke = std::env::args().any(|a| a == "--smoke");
    let simulator = SimulatorConfig {
        gpu: !smoke,
        // The smoke's sensor on the CPU, the smallest whose green image registers.
        sensor: if smoke {
            SensorSize::Small
        } else {
            SensorSize::Auto
        },
        ..SimulatorConfig::default()
    };
    let instrument = Instrument::new(&simulator, &ObjectivesConfig::default())?;
    instrument.objectives.fit(Some("10x"))?;
    let compute = instrument.compute().clone();
    let report = instrument.truths();
    let ten = report
        .objectives
        .iter()
        .find(|o| o.name == "10x")
        .ok_or("no 10x in the catalogue")?
        .clone();
    let angle = report.truths.mounting_angle_deg;
    println!(
        "The virtual instrument: the camera on the {} ({} × {}), at 10×; truly {:.2}×, a pixel of {:.5} µm, the camera at {angle}°.",
        compute.backend, compute.sensor[0], compute.sensor[1], ten.magnification, ten.pixel_um
    );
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
    let mut quiet = |_: f64, _: &str| Ok(());
    // The exposure first, the blank field about half full scale: the darks are for it.
    instrument.camera.configure(&CameraConfig {
        exposure: Duration::from_millis(EXPOSURE_MS),
        ..instrument.camera.config()
    })?;
    let live = instrument.camera.config();
    println!(
        "The live view: mode {}, {} bits, {:.1} ms.",
        live.mode,
        live.bit_depth,
        live.exposure.as_secs_f64() * 1e3
    );

    // The master darks.
    let frames = if smoke { 4 } else { 16 };
    let darks = master_dark(
        &rig,
        &DarkRequest {
            frames: Some(frames),
            configurations: None,
        },
        &mut quiet,
    )?;
    let t = &report.truths;
    let pattern = FixedPattern {
        offset: t.offset_e as f32,
        response: t.response as f32,
        hot_fraction: t.hot_fraction as f32,
        hot_dark_current: t.hot_dark_current as f32,
    };
    let seed = Seed::new(simulator.noise_seed);
    println!(
        "\nThe master darks, {frames} frames each, {:.1} s:",
        darks.seconds
    );
    for (dark, r) in darks.darks.iter().zip(&darks.reports) {
        let layout = dark.mosaic.layout();
        let binning = compute.sensor[0] / layout.width;
        let truly: Vec<[u32; 2]> = (0..layout.height)
            .flat_map(|row| (0..layout.width).map(move |col| [col, row]))
            .filter(|&[col, row]| fixed_at(&pattern, seed, col, row, binning).2 > 0.0)
            .collect();
        let found = r.hot.iter().filter(|p| truly.contains(p)).count();
        println!(
            "  mode {}, {} bits, {} × {}: a level of {:.2} counts, {:+.2} off the black level of {:.0}, σ {:.2}; its first frame {:+.3} % of full scale above it; {} hot pixels found, {found} of the {} truly hot.",
            r.config.mode,
            r.config.bit_depth,
            layout.width,
            layout.height,
            r.mean,
            r.offset,
            r.black,
            r.sigma,
            100.0 * r.level,
            r.hot.len(),
            truly.len()
        );
    }
    let library = DarkLibrary::new(darks.darks.clone());

    // A light set by hand, as a real microscope's is: "off" is only told to it, and a dark
    // taken with the lamp still on is refused, saying what to do.
    let by_hand = ManualIllumination::new(instrument.light.capabilities());
    let lit = master_dark(
        &CalibrationRig {
            camera: instrument.camera.as_ref(),
            stage: instrument.stage.as_ref(),
            light: &by_hand,
            channel: CHANNEL,
            bus: &instrument.bus,
            live: None,
            objective: instrument.objectives.fitted(),
            sensor_pixel_um: instrument.sensor_pixel_um(),
        },
        &DarkRequest {
            frames: Some(1),
            configurations: Some(vec![live.clone()]),
        },
        &mut quiet,
    );
    match lit {
        Err(e) => println!(
            "
A dark with a light set by hand left on: refused, {e}."
        ),
        Ok(_) => return Err("a dark with the light left on was kept".into()),
    }

    // The master flat, on the blank field; the section kept to load again.
    let section = instrument.sample().ok_or("no section on the stage")?;
    instrument.unload()?;
    let flat = master_flat(
        &rig,
        &FlatRequest {
            frames: Some(frames),
            defocus: None,
        },
        &library,
        Second::Stage([SECOND_PLACE_UM, 0.0]),
        &mut quiet,
    )?;
    let u = flat.report.uniformity;
    let percent = |v: [f64; 3]| {
        format!(
            "{:.2}, {:.2} and {:.2} %",
            100.0 * v[0],
            100.0 * v[1],
            100.0 * v[2]
        )
    };
    let r = &flat.report;
    println!(
        "\nThe master flat, {frames} frames at each of two places {SECOND_PLACE_UM:.0} µm apart, its brightest colour at {:.1} and {:.1} % of full scale less the dark, {:.1} µm above focus, {:.1} s: {:.2} % of its sites moved with the slide; the blank field's worst cell of red, green and blue {} off its mean after it, {} before.",
        100.0 * r.levels[0],
        100.0 * r.levels[1],
        r.defocus_um,
        flat.seconds,
        100.0 * r.moved,
        percent(u.corrected),
        percent(u.uncorrected)
    );

    // The pixel's size and the camera's rotation, on the section, focused.
    instrument.load(section)?;
    let focus = autofocus(
        &FocusRig {
            camera: instrument.camera.as_ref(),
            stage: instrument.stage.as_ref(),
            bus: &instrument.bus,
            live: None,
            objective: instrument.objectives.fitted(),
            sensor_pixel_um: instrument.sensor_pixel_um(),
        },
        // Brenner's gradient: normalised variance, the default, is nearly flat over a whole
        // 10× frame that isn't clipped, the section's large structures outweighing its detail.
        &AutofocusRequest {
            measure: FocusMeasure::Brenner,
            ..AutofocusRequest::default()
        },
        &mut quiet,
    )?;
    let size = pixel_size(&rig, &PixelSizeRequest::default(), &mut quiet)?;
    println!(
        "\nThe pixel and the rotation, on the section focused at {:.2} µm, four moves of {:.1} µm, {:.1} s:",
        focus.focus.found()?,
        size.distance_um,
        size.seconds
    );
    for m in &size.moves {
        println!(
            "  the stage by ({:+.2}, {:+.2}) µm: the image by ({:+.2}, {:+.2}) pixels, its peak {:.0} times the next.",
            m.stage_um[0], m.stage_um[1], m.shift_px[0], m.shift_px[1], m.ratio
        );
    }
    println!(
        "  The pixel, {:.5} µm, {:+.3} % off the truth, {:.5}; the angle, {:.3}°, {:+.3}° off it; the residual {:.2} pixels, the axes' scales {:.3} % apart.",
        size.pixel_um,
        (size.pixel_um / ten.pixel_um - 1.0) * 100.0,
        ten.pixel_um,
        size.angle_deg,
        size.angle_deg - angle,
        size.residual_px,
        100.0 * size.anisotropy
    );

    // White balance and the colour matrix, on the chart.
    instrument.load_target(TargetKind::ColourChart, None)?;
    let request = ColourRequest {
        chart: Chart {
            columns: report.chart.columns,
            rows: report.chart.rows,
            pitch_um: report.chart.pitch_um,
            references: report.chart.patches.clone(),
        },
        measured_um: if smoke { Some(20.0) } else { None },
    };
    let c = colour(&rig, &request, &library, Some(&flat.flat), &mut quiet)?;
    println!(
        "\nThe colour, over the chart's 24 patches, {:.1} s: white balance ({:.3}, 1, {:.3}); ΔE00's mean and largest",
        c.seconds, c.white_balance[0], c.white_balance[2]
    );
    for (what, e) in [
        ("white balance alone", c.white_balance_error),
        ("the CCM", c.ccm_error),
        ("the root-polynomial fit", c.root_polynomial_error),
    ] {
        println!("  with {what}: {:.2} and {:.2}", e.mean, e.max);
    }
    println!("  The CCM:");
    for row in c.ccm {
        println!("    [{:+.3} {:+.3} {:+.3}]", row[0], row[1], row[2]);
    }
    instrument.unload()?;
    instrument.stage.reading()?;
    if smoke {
        println!("\nsmoke: ok");
    }
    Ok(())
}
