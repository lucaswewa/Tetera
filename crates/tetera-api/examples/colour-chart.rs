//! Colour spaces (P3.01): Tetera's first extension of its own, `ext-colour`, installed on a
//! server and loaded at its next start, then used on the simulator's colour chart.
//!
//! The colour calibration runs first, at 10×. Then the stage visits each of the chart's 24
//! patches, as the calibration does, and each frame goes through a recipe: the dark taken
//! away, the stock demosaic and colour nodes, then the extension's `colour.lab` and
//! `colour.delta_e_to`, against the patch's true colour. A patch's ΔE00 is the mean over its
//! middle. This is done twice: with white balance alone, and with the colour matrix too.
//!
//! Run it with `cargo run --release -p tetera-api --features cuda --example colour-chart`;
//! `-- --smoke` takes a small sensor on the CPU.

use serde_json::json;
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;
use tetera_api::instrument::{
    Instrument, ObjectivesConfig, SensorSize, SimulatorConfig, TargetKind,
};
use tetera_core::{StagePos, Um};
use tetera_ext::Writer;
use tetera_hal::Stage;
use tetera_hal::camera::{Camera, CameraConfig};
use tetera_hal::objective::ObjectiveMount;
use tetera_imaging::Mosaic;
use tetera_imaging::colorimetry::srgb_lab;
use tetera_imaging::correct::DarkLibrary;
use tetera_pipeline::{Context, Plan, Recipe, Value};
use tetera_sim::light::CHANNEL;
use tetera_workflows::calibrate::{
    CalibrationRig, Chart, ColourRequest, ColourResult, DarkRequest, MEASURED_UM, SETTLE, colour,
    master_dark,
};

#[allow(
    dead_code,
    reason = "the example takes what it needs of the loader's library builder"
)]
#[path = "../../tetera-ext/src/tests/libraries.rs"]
mod libraries;

#[allow(dead_code, reason = "each example takes what it needs of the helpers")]
#[path = "http/mod.rs"]
mod http;
use http::{Fallible, Server, upload};

fn main() -> Fallible<()> {
    let smoke = std::env::args().any(|a| a == "--smoke");
    let simulator = SimulatorConfig {
        gpu: !smoke,
        sensor: if smoke {
            SensorSize::Small
        } else {
            SensorSize::Auto
        },
        ..SimulatorConfig::default()
    };
    let instrument = Arc::new(Instrument::new(&simulator, &ObjectivesConfig::default())?);
    instrument.objectives.fit(Some("10x"))?;
    let root = std::env::temp_dir().join(format!("tetera-colour-chart-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let runtime = tokio::runtime::Runtime::new()?;
    let result = run(&runtime, &instrument, &root, smoke);
    let _ = std::fs::remove_dir_all(&root);
    result?;
    if smoke {
        println!("\nsmoke: ok");
    }
    Ok(())
}

fn run(
    runtime: &tokio::runtime::Runtime,
    instrument: &Arc<Instrument>,
    root: &std::path::Path,
    smoke: bool,
) -> Fallible<()> {
    // Installed, then loaded at the next start, as any extension is.
    let server = Server::start(runtime, instrument, root)?;
    let (status, done) = upload(server.addr, &package()?)?;
    println!("Installed {} {}: {status}", done["id"], done["version"]);
    server.stop(runtime)?;
    let server = Server::start(runtime, instrument, root)?;
    let registry = instrument.registry();
    for node in ["colour.lab", "colour.delta_e", "colour.delta_e_to"] {
        let found = registry.find(node, None)?;
        let found = found.descriptor();
        let on = if found.backends.cuda {
            "the CPU and the GPU"
        } else {
            "the CPU"
        };
        println!("  {node}, on {on}");
    }

    // The colour calibration, at 10×, after the master darks.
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
    instrument.camera.configure(&CameraConfig {
        exposure: Duration::from_millis(5),
        ..instrument.camera.config()
    })?;
    let frames = if smoke { 4 } else { 16 };
    let request = DarkRequest {
        frames: Some(frames),
        configurations: None,
    };
    let darks = DarkLibrary::new(master_dark(&rig, &request, &mut quiet)?.darks);
    instrument.load_target(TargetKind::ColourChart, None)?;
    let report = instrument.truths();
    let chart = Chart {
        columns: report.chart.columns,
        rows: report.chart.rows,
        pitch_um: report.chart.pitch_um,
        references: report.chart.patches.clone(),
    };
    // The small sensor's field is narrow: the patches' middles only.
    let measured = if smoke { 20.0 } else { MEASURED_UM };
    let request = ColourRequest {
        chart: chart.clone(),
        measured_um: Some(measured),
    };
    let calibrated = colour(&rig, &request, &darks, None, &mut quiet)?;
    println!(
        "\nThe calibration's own ΔE00, mean and largest: {:.2} and {:.2} with white balance alone, {:.2} and {:.2} with the colour matrix.",
        calibrated.white_balance_error.mean,
        calibrated.white_balance_error.max,
        calibrated.ccm_error.mean,
        calibrated.ccm_error.max
    );

    // Each patch through the extension, with white balance alone, then with the matrix.
    let alone = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
    let mut means = Vec::new();
    for (what, matrix) in [
        ("white balance alone", alone),
        ("the colour matrix", calibrated.ccm),
    ] {
        let errors = walk(instrument, &chart, &calibrated, matrix, &darks, measured)?;
        let mean = errors.iter().sum::<f64>() / errors.len() as f64;
        let largest = errors.iter().copied().fold(0.0, f64::max);
        println!(
            "Through `colour.lab` and `colour.delta_e_to`, with {what}: ΔE00 {mean:.2} on average, {largest:.2} at most."
        );
        if !smoke {
            let each: Vec<String> = errors.iter().map(|e| format!("{e:.1}")).collect();
            println!("  each patch: {}", each.join(" "));
        }
        means.push(mean);
    }
    server.stop(runtime)?;
    instrument.unload()?;
    if means[1] >= means[0] {
        return Err("the colour matrix didn't bring the colours closer".into());
    }
    Ok(())
}

/// Each patch's ΔE00 to its true colour: the stage at its middle, a frame, and the recipe
/// with `calibrated`'s white balance and `matrix`.
fn walk(
    instrument: &Instrument,
    chart: &Chart,
    calibrated: &ColourResult,
    matrix: [[f64; 3]; 3],
    darks: &DarkLibrary,
    measured: f64,
) -> Fallible<Vec<f64>> {
    let registry = instrument.registry();
    let centre = instrument.stage.reading()?.position;
    let whitest = brightest(&chart.references);
    let mut errors = Vec::new();
    for (k, reference) in chart.references.iter().enumerate() {
        let (i, j) = (k % chart.columns, k / chart.columns);
        let at = |index: usize, count: usize| {
            (index as f64 - (count as f64 - 1.0) / 2.0) * chart.pitch_um
        };
        let to = StagePos::new(
            Um(centre.x.um() + at(i, chart.columns)),
            Um(centre.y.um() + at(j, chart.rows)),
            centre.z,
        );
        instrument.stage.move_to(to, None)?;
        instrument.stage.wait(Duration::from_secs(10))?;
        std::thread::sleep(SETTLE);
        let frame = instrument.camera.snap(Duration::from_secs(10))?;
        let mosaic = Mosaic::from_frame(&frame)?;
        let layout = *mosaic.layout();
        let dark = darks.select(frame.meta(), &layout)?;

        // White, in counts: the white patch's green, measured, over its true green.
        let white = calibrated.patches[whitest].colour[1] / chart.references[whitest][1];
        let level = json!({ "black": 0, "white": white.round().clamp(1.0, 65_535.0) as u16 });
        let recipe = json!({
            "name": "patch",
            "inputs": { "raw": { "kind": "raw" }, "dark": { "kind": "raw" } },
            "nodes": [
                { "id": "less", "node": "tetera.dark", "inputs": { "raw": "raw", "dark": "dark" } },
                { "id": "rgb", "node": "tetera.demosaic", "inputs": { "raw": "less.raw" } },
                { "id": "show", "node": "tetera.colour",
                  "params": { "white_balance": calibrated.white_balance, "matrix": matrix, "levels": [level, level, level] },
                  "inputs": { "image": "rgb.image" } },
                { "id": "lab", "node": "colour.lab", "inputs": { "image": "show.image" } },
                { "id": "diff", "node": "colour.delta_e_to", "params": { "colour": srgb_lab(*reference) },
                  "inputs": { "image": "lab.image" } }
            ],
            "outputs": { "image": "diff.image" }
        });
        let mut plan = Plan::new(&Recipe::from_json(&recipe.to_string())?, &registry)?;
        let inputs = BTreeMap::from([
            ("raw".to_owned(), Value::Raw(mosaic)),
            ("dark".to_owned(), Value::Raw(dark.mosaic.clone())),
        ]);
        let out = plan.run(
            &Context {
                compute: &instrument.previews,
            },
            inputs,
        )?;
        let Some(Value::F32(diff)) = out.get("image") else {
            return Err("the recipe gave no picture of differences".into());
        };
        // The patch's middle: `measured` µm across, at the frame's centre.
        let whole = instrument
            .camera
            .capabilities()
            .modes
            .first()
            .map_or(layout.width, |m| m.width);
        let pixel =
            instrument.sensor_pixel_um() / 10.0 * f64::from(whole) / f64::from(layout.width);
        let half = (measured / 2.0 / pixel).round().max(1.0) as u32;
        let (cx, cy) = (diff.width() / 2, diff.height() / 2);
        let mut sum = 0.0;
        let mut n = 0.0;
        for y in cy - half..cy + half {
            for x in cx - half..cx + half {
                sum += f64::from(diff.data()[(y * diff.width() + x) as usize]);
                n += 1.0;
            }
        }
        errors.push(sum / n);
    }
    instrument.stage.move_to(centre, None)?;
    instrument.stage.wait(Duration::from_secs(10))?;
    Ok(errors)
}

/// The chart's white, as the calibration takes it: the brightest of the greys, the patches
/// whose true red, green and blue are the same.
fn brightest(references: &[[f64; 3]]) -> usize {
    (0..references.len())
        .filter(|&k| references[k][0] == references[k][1] && references[k][1] == references[k][2])
        .max_by(|&a, &b| references[a][1].total_cmp(&references[b][1]))
        .unwrap_or(0)
}

/// `ext-colour`'s package, its library built by cargo the first time.
fn package() -> Fallible<Vec<u8>> {
    let folder = libraries::workspace().join("extensions/rust/ext-colour");
    let manifest = std::fs::read_to_string(folder.join("manifest.toml"))?;
    let library = std::fs::read(libraries::library("ext-colour"))?;
    let mut writer = Writer::new();
    writer
        .file("manifest.toml", manifest.as_bytes())?
        .file("lib/libext_colour.so", &library)?;
    Ok(writer.finish()?)
}
