//! An extension's workflow on the simulated microscope (P2.06a′, ADR-0029): it moves the stage,
//! sets the light and the camera, takes frames and makes a dataset; then a run is cancelled in
//! the middle of a move. After each, the camera is as it was.
//!
//! Run it with `cargo run --release -p tetera-workflows --example instrument`. `-- --smoke`
//! takes smaller frames.

use serde_json::json;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tetera_acquire::FrameBus;
use tetera_compute::Compute;
use tetera_core::frame::meta::LightState;
use tetera_core::{Error, ErrorKind, StagePos, Um};
use tetera_ext::workflows::GRACE;
use tetera_ext::{Extensions, Writer};
use tetera_hal::camera::{Camera, CameraConfig};
use tetera_hal::illumination::Illumination;
use tetera_hal::objective::{ManualObjectiveMount, ObjectiveCatalogue, ObjectiveMount};
use tetera_hal::stage::Stage;
use tetera_pipeline::{Recipe, Registry};
use tetera_sim::camera::{Backend, Scene, VirtualCamera, VirtualCameraConfig};
use tetera_sim::light::CHANNEL;
use tetera_sim::optics::Sensor;
use tetera_sim::{
    HeSample, Rate, SectionConfig, SimClock, VirtualIllumination, VirtualStage, VirtualStageConfig,
};
use tetera_store::Store;
use tetera_workflows::{WorkflowControl, WorkflowRig, run_workflow};

#[allow(
    dead_code,
    reason = "the example takes what it needs of tetera-ext's library builder"
)]
#[path = "../../tetera-ext/src/tests/libraries.rs"]
mod libraries;

type Fallible<T> = Result<T, Box<dyn std::error::Error>>;

fn main() -> Fallible<()> {
    let smoke = std::env::args().any(|a| a == "--smoke");
    let root = std::env::temp_dir().join(format!("tetera-instrument-{}", std::process::id()));
    let result = show(&root, smoke);
    let _ = std::fs::remove_dir_all(&root);
    result
}

/// Installs the test extension under `root`, and loads it.
fn loaded(root: &Path) -> Fallible<Extensions> {
    let manifest = r#"id = "org.example.workflow"
name = "Workflow"
publisher = "Example"
version = "0.1.0"
license = "MIT"
description = "A workflow that does as its parameters say."
extension-api = "^1"
kind = "rust"
permissions = ["instrument"]

[provides]
workflows = ["fixture.does"]

[rust]
library = "lib/libext_fixture_workflow.so"
"#;
    let mut writer = Writer::new();
    writer.file("manifest.toml", manifest.as_bytes())?.file(
        "lib/libext_fixture_workflow.so",
        &std::fs::read(libraries::library("ext-fixture-workflow"))?,
    )?;
    let package = std::io::Cursor::new(writer.finish()?);
    Extensions::open(root)?.install(package)?;
    let mut extensions = Extensions::open(root)?;
    extensions.load();
    extensions.register_workflows();
    Ok(extensions)
}

/// The recipe `view`: a frame binned 2 × 2, and measured.
fn recipe(name: &str) -> tetera_core::Result<Recipe> {
    if name != "view" {
        return Err(Error::not_found(format!("there is no recipe `{name}`")));
    }
    let json = json!({
        "name": "view",
        "inputs": { "raw": { "kind": "raw" } },
        "nodes": [
            { "id": "small", "node": "tetera.bin", "params": { "factor": 2 },
              "inputs": { "raw": "raw" } },
            { "id": "rgb", "node": "tetera.demosaic", "inputs": { "raw": "raw" } },
            { "id": "stats", "node": "tetera.statistics", "inputs": { "image": "rgb.image" } }
        ],
        "outputs": { "small": "small.raw", "stats": "stats.table" }
    });
    Recipe::from_json(&json.to_string())
}

fn show(root: &Path, smoke: bool) -> Fallible<()> {
    let (width, height) = if smoke { (192, 128) } else { (768, 512) };
    let clock = Arc::new(SimClock::new(Rate::RealTime)?);
    let stage = Arc::new(VirtualStage::new(
        clock,
        VirtualStageConfig {
            start: StagePos::new(Um(2_000.0), Um(2_000.0), Um(1_002.0)),
            ..VirtualStageConfig::default()
        },
    )?);
    let mount = Arc::new(ManualObjectiveMount::new(ObjectiveCatalogue::load(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../configs/objectives.toml"),
    )?));
    mount.fit(Some("20x"))?;
    let light = Arc::new(VirtualIllumination::new(1_000.0, 0.05));
    light.set(
        CHANNEL,
        LightState {
            on: true,
            intensity: 1.0,
            colour_temperature_k: Some(3_200.0),
        },
    )?;
    let camera = VirtualCamera::new(
        Scene {
            stage: stage.clone(),
            objectives: mount.clone(),
            light: light.clone(),
            sample: HeSample::new(7, SectionConfig::default())?,
        },
        VirtualCameraConfig {
            sensor: Sensor {
                width,
                height,
                pixel: 2.4,
            },
            section_z: 1_000.0,
            ..VirtualCameraConfig::default()
        },
        Backend::Cpu,
    )?;
    camera.configure(&CameraConfig {
        mode: 1,
        bit_depth: 8,
        exposure: Duration::from_millis(30),
        ..camera.config()
    })?;
    let live = camera.config();
    let bus = FrameBus::new();
    camera.start(bus.clone())?;
    let store = Store::open(&root.join("data"))?;
    store.create_project("p")?;

    let extensions = loaded(&root.join("extensions"))?;
    let workflow = extensions.workflow("fixture.does")?;
    let (registry, compute) = (Registry::stock(), Compute::cpu_only()?);
    let rig = WorkflowRig {
        camera: &camera,
        stage: stage.as_ref(),
        light: light.as_ref(),
        bus: &bus,
        store: &store,
        live: None,
        objective: mount.fitted(),
        sensor_pixel_um: 2.4,
        pixel_size_um: None,
        instrument: json!({ "simulated": true }),
        recipes: &recipe,
        registry: &registry,
        compute: &compute,
        calibrations: None,
        calibration: None,
    };
    let cancel = AtomicBool::new(false);
    let control = WorkflowControl {
        cancelled: &|| cancel.load(Ordering::Relaxed),
        progress: &|done, message| println!("  {:3.0} %, {message}", done * 100.0),
        made: &|info| println!("  a dataset, {} frame(s)", info.frames),
        overdue: &|| println!("  it still runs"),
        grace: GRACE,
    };
    let as_it_was = || {
        if camera.config() != live || !camera.is_streaming() {
            return Err("the camera isn't as it was");
        }
        println!("  The camera is as it was: live, {} bits.", live.bit_depth);
        Ok(())
    };

    println!("A run through every call:");
    let params = json!({ "does": "tour", "x": 2_020 });
    let done = run_workflow(&rig, workflow, &params, &control)?;
    let said = &done.result;
    println!("  the stage: x = {} µm", said["moved"]["x"]);
    println!("  the light: {} of full", said["light"]["intensity"]);
    println!("  the camera: {} ms", said["camera"]["exposure_ms"]);
    println!(
        "  a recipe measured {} pixels",
        said["numbers"]["stats.pixels"]
    );
    println!("  {:.1} s in all", done.seconds);
    if done.datasets.len() != 1 || said["moved"]["x"] != json!(2_020.0) {
        return Err(format!("the run went wrong: {said}").into());
    }
    as_it_was()?;

    println!("A run that moves for ever, cancelled in the middle of a move:");
    let told = std::sync::Mutex::new(None);
    let ended = std::thread::scope(|s| {
        s.spawn(|| {
            // It heads for x = 0.
            let until = Instant::now() + Duration::from_secs(20);
            while stage.reading().is_ok_and(|r| r.position.x.um() > 1_500.0)
                && Instant::now() < until
            {
                std::thread::sleep(Duration::from_millis(1));
            }
            if let Ok(mut told) = told.lock() {
                *told = Some(Instant::now());
            }
            cancel.store(true, Ordering::Relaxed);
        });
        run_workflow(&rig, workflow, &json!({ "does": "moves" }), &control)
    });
    let told = told.into_inner()?.ok_or("it was never cancelled")?;
    match ended {
        Err(e) if e.kind() == ErrorKind::Cancelled => {
            println!("  {}, {} ms after", e.message(), told.elapsed().as_millis())
        }
        other => return Err(format!("it wasn't cancelled: {other:?}").into()),
    }
    let reading = stage.reading()?;
    println!(
        "  The stage is still, at x = {:.0} µm.",
        reading.position.x.um()
    );
    if !reading.state.is_still() {
        return Err("the stage still moves".into());
    }
    as_it_was()?;
    camera.stop()?;
    if smoke {
        println!("smoke: ok");
    }
    Ok(())
}
