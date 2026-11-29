//! Batches (P1.19a) on the virtual instrument at 10×: a 5 × 5 scan's dataset run through
//! `recipes/denoise-and-colour.json`, its dark taken away, demosaicked, denoised by the
//! bilateral filter, white-balanced and colour-corrected, as a compute job:
//!
//! - **the calibration first,** the master darks and the colour on the chart, so that the
//!   scan's dataset names a set with a dark and a CCM for the batch to take;
//! - **whole frames, then tiles of 1,024,** each kept as a result beside the scan, the tiled
//!   one checked against the whole, sample for sample;
//! - **then again, reused:** the same recipe and inputs find the result there.
//!
//! It prints the provenance, and writes the first result frame as a JPEG to `target/batch/`.
//!
//! Run it with `cargo run --release -p tetera-api --features cuda --example batch`; `-- --smoke`
//! does the same, smaller, with a small sensor on the CPU.

use std::sync::Arc;
use std::time::Duration;
use tetera_api::instrument::{
    Instrument, ObjectivesConfig, SensorSize, SimulatorConfig, TargetKind,
};
use tetera_api::server::{Roots, build};
use tetera_hal::Stage;
use tetera_hal::camera::{Camera, CameraConfig};
use tetera_hal::objective::ObjectiveMount;
use tetera_imaging::correct::DarkLibrary;
use tetera_jobs::{JobKind, JobState};
use tetera_pipeline::{Recipe, Registry};
use tetera_sim::light::CHANNEL;
use tetera_store::Samples;
use tetera_store::calibration::Measurement;
use tetera_workflows::batch::{BatchRequest, BatchResult, BatchRig, ColourFrom, batch, vram};
use tetera_workflows::calibrate::{
    CalibrationRig, Chart, ColourRequest, DarkRequest, colour, master_dark,
};
use tetera_workflows::scan::{AutofocusAt, Pattern, ScanControl, ScanRequest, ScanRig, scan};

const RECIPE: &str = include_str!("../../tetera-pipeline/recipes/denoise-and-colour.json");

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let smoke = std::env::args().any(|a| a == "--smoke");
    let simulator = SimulatorConfig {
        gpu: !smoke,
        // The smoke's on the CPU: the smallest sensor the colour chart's patches fit.
        sensor: if smoke {
            SensorSize::Small
        } else {
            SensorSize::Auto
        },
        ..SimulatorConfig::default()
    };
    let instrument = Arc::new(Instrument::new(&simulator, &ObjectivesConfig::default())?);
    instrument.objectives.fit(Some("10x"))?;
    let root = std::env::temp_dir().join(format!("tetera-batch-{}", std::process::id()));
    let service = build(
        instrument.clone(),
        Roots::make(root.join("data"), root.join("scratch"))?,
    )?;
    let store = service.store().clone();
    store.create_project("Example")?;
    let compute = instrument.compute().clone();
    println!(
        "The virtual instrument: the camera on the {} ({} × {}), at 10×.",
        compute.backend, compute.sensor[0], compute.sensor[1]
    );
    let calibration = instrument
        .calibration()
        .ok_or("the server attaches the calibration sets")?
        .clone();

    // The calibration: the darks at the live view's exposure, then the colour on the chart.
    instrument.camera.configure(&CameraConfig {
        exposure: Duration::from_millis(5),
        ..instrument.camera.config()
    })?;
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
    let darks = master_dark(
        &rig,
        &DarkRequest {
            frames: Some(if smoke { 2 } else { 8 }),
            configurations: None,
        },
        &mut quiet,
    )?;
    let library = DarkLibrary::new(darks.darks.clone());
    let reports = darks
        .reports
        .iter()
        .map(|r| serde_json::to_value(r).unwrap_or_default());
    calibration.record(
        "10x",
        Measurement::Darks(darks.darks.clone().into_iter().zip(reports).collect()),
    )?;
    let here = instrument.stage.reading()?.position;
    let truths = instrument.truths();
    instrument.load_target(TargetKind::ColourChart, None)?;
    let chart = colour(
        &rig,
        &ColourRequest {
            chart: Chart {
                columns: truths.chart.columns,
                rows: truths.chart.rows,
                pitch_um: truths.chart.pitch_um,
                references: truths.chart.patches.clone(),
            },
            measured_um: if smoke { Some(20.0) } else { None },
        },
        &library,
        None,
        &mut quiet,
    )?;
    let set = calibration.record(
        "10x",
        Measurement::Colour {
            white_balance: chart.white_balance,
            ccm: chart.ccm,
            error: chart.ccm_error.mean,
            report: serde_json::json!({}),
        },
    )?;
    println!(
        "Calibrated 10× to version {}: {} master darks, {:.1} s; white balance ({:.3}, 1, {:.3}) and the CCM, ΔE00 {:.2}, {:.1} s.",
        set.version,
        darks.darks.len(),
        darks.seconds,
        chart.white_balance[0],
        chart.white_balance[2],
        chart.ccm_error.mean,
        chart.seconds
    );

    // The scan, on H&E: its dataset names the set.
    instrument.load(simulator.sample.unwrap_or_default())?;
    instrument.stage.move_to(here, None)?;
    instrument.stage.wait(Duration::from_secs(30))?;
    let scan_rig = ScanRig {
        camera: instrument.camera.as_ref(),
        stage: instrument.stage.as_ref(),
        bus: &instrument.bus,
        store: &store,
        live: None,
        objective: instrument.objectives.fitted(),
        sensor_pixel_um: instrument.sensor_pixel_um(),
        pixel_size_um: None,
        instrument: instrument.describe(),
    };
    let n = if smoke { 2.0 } else { 5.0 };
    let pixel = instrument.sensor_pixel_um() / 10.0;
    let (fw, fh) = (
        f64::from(compute.sensor[0]) * pixel,
        f64::from(compute.sensor[1]) * pixel,
    );
    let (cx, cy) = if smoke {
        (here.x.um(), here.y.um())
    } else {
        (8_000.0, 6_000.0)
    };
    let (w, h) = (fw + (n - 1.0) * 0.9 * fw, fh + (n - 1.0) * 0.9 * fh);
    let scanned = scan(
        &scan_rig,
        &ScanRequest {
            project: "Example".into(),
            name: "a scan".into(),
            pattern: Pattern::Snake {
                x0: cx - w / 2.0,
                y0: cy - h / 2.0,
                x1: cx + w / 2.0,
                y1: cy + h / 2.0,
                overlap: 0.1,
            },
            autofocus: AutofocusAt::Never,
            settle_ms: None,
            exposure_ms: None,
            write_mb_s: None,
        },
        &ScanControl::default(),
        &mut quiet,
    )?;
    let dataset = scanned.dataset.id.clone();
    println!(
        "\nThe scan: {} tiles of {} × {} in {:.1} s, dataset {dataset}.",
        scanned.tiles.len(),
        compute.sensor[0],
        compute.sensor[1],
        scanned.seconds
    );

    // The batch, as a compute job: whole frames, then tiles, then again.
    let recipe = Recipe::from_json(RECIPE)?;
    let registry = Arc::new(Registry::stock());
    let plan = tetera_pipeline::Plan::new(&recipe, &registry)?;
    let previews = instrument.previews.clone();
    let run = |tile: Option<[u32; 2]>| -> Result<BatchResult, Box<dyn std::error::Error>> {
        let request = BatchRequest {
            dataset: dataset.clone(),
            recipe: recipe.clone(),
            frames: None,
            tile,
            colour: ColourFrom::Calibration,
        };
        let (store, calibration, registry, previews) = (
            store.clone(),
            calibration.clone(),
            registry.clone(),
            previews.clone(),
        );
        let id = service.jobs().submit(
            JobKind::Compute,
            "batch",
            vram(&plan, compute.sensor[0], compute.sensor[1], tile),
            move |ctx| {
                let rig = BatchRig {
                    store: &store,
                    calibrations: Some(calibration.store()),
                    registry: &registry,
                    compute: &previews,
                };
                let r = batch(&rig, &request, &mut |done, message| {
                    ctx.progress(done, message);
                    ctx.check()
                })?;
                serde_json::to_value(&r)
                    .map_err(|e| tetera_core::Error::internal(format!("a batch's result: {e}")))
            },
        )?;
        let job = service.jobs().wait(&id, Duration::from_secs(600))?;
        if job.state != JobState::Succeeded {
            return Err(format!("the batch {}: {:?}", job.state.name(), job.error).into());
        }
        Ok(serde_json::from_value(job.result.unwrap_or_default())?)
    };
    let read = |r: &BatchResult| -> Result<Vec<Samples>, Box<dyn std::error::Error>> {
        let reader = store.read(&r.results[0].dataset.id)?;
        Ok((0..reader.frames())
            .map(|t| reader.read(t))
            .collect::<tetera_core::Result<_>>()?)
    };
    let whole = run(None)?;
    let p = &whole.provenance;
    println!(
        "\nThe batch, whole frames on the {}: {} frames in {:.2} s, {:.2} s a frame.",
        p.backend,
        whole.frames,
        whole.seconds,
        whole.seconds / whole.frames as f64
    );
    println!("  Its provenance, key {}:", p.key);
    for node in &p.nodes {
        println!("    {} ({} v{})", node.id, node.node, node.version);
    }
    println!(
        "    on {}, Tetera {}; given {}.",
        p.inputs["dataset"], p.tetera, p.inputs["given"]
    );
    let colour_node = p.recipe.nodes.iter().find(|n| n.id == "colour");
    println!(
        "    the colour from calibration {}: white balance {}, the CCM {}.",
        p.inputs["calibration"],
        colour_node.map_or(serde_json::Value::Null, |n| n.params["white_balance"]
            .clone()),
        colour_node.map_or(serde_json::Value::Null, |n| n.params["matrix"].clone())
    );
    let first = read(&whole)?;
    for o in &whole.results {
        store.delete(&o.dataset.id)?;
    }
    let tile = if smoke { [256, 256] } else { [1_024, 1_024] };
    let tiled = run(Some(tile))?;
    let same = read(&tiled)? == first;
    println!(
        "The batch in tiles of {} × {}: {:.2} s; the same as whole, sample for sample: {same}.",
        tile[0], tile[1], tiled.seconds
    );
    if !same {
        return Err("a tiled batch gave something else than the whole one".into());
    }
    let again = run(Some(tile))?;
    println!(
        "Again, the same recipe and inputs: reused {} in {:.3} s, the result {}.",
        again.reused, again.seconds, again.results[0].dataset.id
    );
    if !again.reused || again.results[0].dataset.id != tiled.results[0].dataset.id {
        return Err("the same recipe and inputs ran again".into());
    }
    let info = store.dataset(&tiled.results[0].dataset.id)?;
    println!(
        "The result: {}, {} frames, {:.1} MB, in {}.",
        info.name,
        info.frames,
        info.bytes as f64 / 1e6,
        root.join("data").join(&info.path).display()
    );

    // A look at its first frame.
    let reader = store.read(&info.id)?;
    let spec = reader.metadata().spec.clone();
    if let Samples::U8(rgb) = reader.read(0)? {
        let image = tetera_imaging::Image::new(spec.width, spec.height, 3, rgb)?;
        let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/batch");
        std::fs::create_dir_all(&out)?;
        std::fs::write(
            out.join("first.jpg"),
            tetera_imaging::jpeg::encode(&image, 90)?,
        )?;
        println!("Its first frame: {}.", out.join("first.jpg").display());
    }
    drop(service);
    std::fs::remove_dir_all(&root)?;
    if smoke {
        println!("\nsmoke: ok");
    }
    Ok(())
}
