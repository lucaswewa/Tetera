//! Calibrated frames, and the camera's geometry (P3.02b): a workflow gets frames as calibrated
//! colour pictures, and knows how the camera's pixels lie on the stage.
//!
//! 1. A test extension, `ext-fixture-reader`, is installed with the `instrument` permission.
//! 2. The simulator's 10× is calibrated through the `calibration` Thing: the dark, the flat on
//!    the blank slide, the pixel's size and the camera's angle on a section, and the colour on
//!    the chart. Each step records a new version of the calibration.
//! 3. On the blank slide, the extension's workflow snaps a frame raw, then one through the stock
//!    recipe `raw-to-colour`. The host gives the recipe the dark taken at the frame's exposure
//!    and gain, the flat, the white balance and the colour matrix. The workflow says how even
//!    each frame is: the brightest or darkest patch of a 4 × 4 grid against the mean.
//! 4. The geometry the workflow was given is printed beside the simulator's truths.
//!
//! Run it with `cargo run --release -p tetera-api --example calibrated-frames`; `-- --smoke`
//! takes a small sensor and fewer frames for each master.

use serde_json::{Value, json};
use std::sync::Arc;
use tetera_api::instrument::{Instrument, ObjectivesConfig, SensorSize, SimulatorConfig, Truths};
use tetera_ext::Writer;
use tetera_hal::objective::ObjectiveMount;

#[allow(
    dead_code,
    reason = "the example takes what it needs of the loader's library builder"
)]
#[path = "../../tetera-ext/src/tests/libraries.rs"]
mod libraries;

#[allow(dead_code, reason = "each example takes what it needs of the helpers")]
#[path = "http/mod.rs"]
mod http;
use http::{Fallible, Server, get, invoke, put, upload, wait_job};

/// The extension's manifest: the `instrument` permission, so its workflow can snap.
const MANIFEST: &str = r#"id = "org.example.calibrated"
name = "Calibrated frames"
publisher = "Example"
version = "0.1.0"
license = "MIT"
description = "A workflow that snaps frames through a recipe, and says how even they are."
extension-api = "^1.1"
kind = "rust"
permissions = ["instrument"]

[provides]
workflows = ["fixture.reads"]

[rust]
library = "lib/libext_fixture_reader.so"
"#;

/// How even a flat-corrected frame of the blank slide must be.
const EVEN: f64 = 0.02;

fn main() -> Fallible<()> {
    let smoke = std::env::args().any(|a| a == "--smoke");
    let simulator = SimulatorConfig {
        gpu: false,
        sensor: if smoke {
            SensorSize::Small
        } else {
            SensorSize::Auto
        },
        // The geometry is checked against the truths below, so the stage's moves are exact:
        // its backlash stays, as the calibration reaches each place from below (P3.02e).
        truths: Truths {
            stage_move_um: 0.0,
            ..Truths::default()
        },
        ..SimulatorConfig::default()
    };
    let instrument = Arc::new(Instrument::new(&simulator, &ObjectivesConfig::default())?);
    instrument.objectives.fit(Some("10x"))?;
    let root =
        std::env::temp_dir().join(format!("tetera-calibrated-frames-{}", std::process::id()));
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
    let addr = server.addr;

    calibrate(addr, smoke)?;
    let current = get(addr, "/calibration/current")?;
    println!(
        "10×'s calibration in use: version {}, with {} dark(s), a flat, the geometry and the colour.",
        current["version"],
        current["darks"].as_array().map_or(0, Vec::len)
    );

    // On the blank slide: a frame raw, then one through `raw-to-colour`.
    invoke(addr, "/simulation/unload", json!({}))?;
    let raw = snaps(addr, None)?;
    let colour = snaps(addr, Some("raw-to-colour"))?;
    let (raw_even, colour_even) = (number(&raw["evenness"]), number(&colour["evenness"]));
    println!("\nThe blank slide, snapped by the workflow:");
    println!(
        "  raw, as the camera took it:   even within {:.1} %",
        raw_even * 100.0
    );
    println!(
        "  through `raw-to-colour`:      even within {:.2} %, {} channels in 8 bits",
        colour_even * 100.0,
        colour["channels"]
    );

    // The geometry the workflow was given, beside the simulator's truths.
    let geometry = &colour["geometry"];
    let truths = get(addr, "/simulation/truths")?;
    let ten = truths["objectives"]
        .as_array()
        .and_then(|o| o.iter().find(|o| o["name"] == "10x"))
        .cloned()
        .unwrap_or_default();
    let (pixel, angle) = (
        number(&geometry["pixel_size_um"]),
        number(&geometry["angle_deg"]),
    );
    let (true_pixel, true_angle) = (
        number(&ten["pixel_um"]),
        number(&truths["truths"]["mounting_angle_deg"]),
    );
    let m = &geometry["camera_to_stage"];
    println!(
        "\nThe geometry, from calibration version {}:",
        geometry["calibration"]
    );
    println!(
        "  a pixel:      {pixel:.5} µm, the truth {true_pixel:.5} µm ({:+.3} %)",
        (pixel / true_pixel - 1.0) * 100.0
    );
    println!("  the angle:    {angle:+.3}°, the truth {true_angle:+.3}°");
    println!(
        "  a {} × {} frame; a pixel's place to the stage's, µm: [[{:.5}, {:.5}], [{:.5}, {:.5}]]",
        geometry["width"],
        geometry["height"],
        number(&m[0][0]),
        number(&m[0][1]),
        number(&m[1][0]),
        number(&m[1][1])
    );

    // The same numbers, though each went through JSON its own way, which may change the
    // last digit.
    let measured = &current["geometry"];
    let same = |a: f64, b: f64| (a - b).abs() <= 1e-12 * b.abs();
    if geometry["calibration"] != current["version"]
        || !same(pixel, number(&measured["pixel_um"]))
        || !same(angle, number(&measured["angle_deg"]))
    {
        return Err("the geometry isn't the calibration's".into());
    }
    if (pixel / true_pixel - 1.0).abs() > 0.005 || (angle - true_angle).abs() > 0.1 {
        return Err("the geometry is too far from the simulator's truths".into());
    }
    if colour_even > EVEN || colour["channels"] != 3 {
        return Err(format!(
            "the frame through `raw-to-colour` isn't an even colour picture: {colour}"
        )
        .into());
    }
    server.stop(runtime)?;
    instrument.unload()?;
    Ok(())
}

/// Calibrates 10×, each routine with its slide: as `checkpoint-c` does.
fn calibrate(addr: std::net::SocketAddr, smoke: bool) -> Fallible<()> {
    put(addr, "/camera/exposure", json!(5.0))?;
    invoke(addr, "/camera/start_streaming", json!({}))?;
    let frames = if smoke { 2 } else { 16 };
    println!("\nCalibrating 10×:");
    job(addr, "/calibration/dark", json!({ "frames": frames }))?;
    println!("  the dark");
    invoke(addr, "/simulation/unload", json!({}))?;
    job(addr, "/calibration/flat", json!({ "frames": frames }))?;
    println!("  the flat, on the blank slide");
    invoke(addr, "/simulation/load", json!({ "seed": 7 }))?;
    job(
        addr,
        "/autofocus/autofocus",
        json!({ "measure": "brenner" }),
    )?;
    job(addr, "/calibration/pixel_size", json!({}))?;
    println!("  the pixel's size and the camera's angle, on a section in focus");
    let chart = json!({ "kind": "colour_chart" });
    invoke(addr, "/simulation/load_target", chart)?;
    let measured = if smoke { json!(40.0) } else { Value::Null };
    job(
        addr,
        "/calibration/colour",
        json!({ "measured_um": measured }),
    )?;
    println!("  the colour, on the chart");
    invoke(addr, "/camera/stop_streaming", json!({}))?;
    Ok(())
}

/// The workflow's snap of a frame, raw or through `recipe`: how even it is, its channels,
/// and the geometry.
fn snaps(addr: std::net::SocketAddr, recipe: Option<&str>) -> Fallible<Value> {
    let asked = json!({
        "workflow": "fixture.reads",
        "parameters": { "does": "snaps", "recipe": recipe },
    });
    let run = invoke(addr, "/workflows/run", asked)?;
    let id = run["id"].as_str().ok_or("not a job")?;
    let ended = wait_job(addr, id)?;
    if ended["state"] != "succeeded" {
        return Err(format!("the workflow ended {ended}").into());
    }
    Ok(ended["result"]["result"].clone())
}

/// Runs the action at `path` as a job, to its end: its result.
fn job(addr: std::net::SocketAddr, path: &str, body: Value) -> Fallible<Value> {
    let started = invoke(addr, path, body)?;
    let id = started["id"].as_str().ok_or("not a job")?;
    let ended = wait_job(addr, id)?;
    if ended["state"] != "succeeded" {
        return Err(format!("{path}: {ended}").into());
    }
    Ok(ended["result"].clone())
}

fn number(value: &Value) -> f64 {
    value.as_f64().unwrap_or(f64::NAN)
}

/// `ext-fixture-reader`'s package, its library built by cargo the first time.
fn package() -> Fallible<Vec<u8>> {
    let library = std::fs::read(libraries::library("ext-fixture-reader"))?;
    let mut writer = Writer::new();
    writer
        .file("manifest.toml", MANIFEST.as_bytes())?
        .file("lib/libext_fixture_reader.so", &library)?;
    Ok(writer.finish()?)
}
