//! Annotations and measurements (P4.10a, ADR-0044): shapes drawn on a capture's frame, kept by
//! the server, measured on the frame as the viewer shows it, and read back after the server
//! starts again.
//!
//! 1. A frame is captured through the `capture` Thing.
//! 2. A box and a polygon, a triangle, are saved on it through the `workspace` Thing: the box's
//!    corners go clockwise as the frame shows them, the triangle's points the other way round. The
//!    Thing keeps them as an `annotations` artifact whose maker is the user.
//! 3. Each is measured: its perimeter and area, in pixels and µm, and each channel's intensity
//!    over the pixels it covers. The areas are checked against the box's sides and the
//!    triangle's base and height.
//! 4. The server stops, starts again on the same data root, and gives the shapes back.
//!
//! Run it with `cargo run --release -p tetera-api --example annotations`; `-- --smoke` takes a
//! small sensor.

use serde_json::{Value, json};
use std::sync::Arc;
use tetera_api::instrument::{Instrument, ObjectivesConfig, SensorSize, SimulatorConfig};

#[allow(dead_code, reason = "each example takes what it needs of the helpers")]
#[path = "http/mod.rs"]
mod http;
use http::{Fallible, Server, invoke, wait_job};

fn main() -> Fallible<()> {
    let smoke = std::env::args().any(|a| a == "--smoke");
    let simulator = SimulatorConfig {
        gpu: false,
        sensor: if smoke {
            SensorSize::Small
        } else {
            SensorSize::Auto
        },
        ..SimulatorConfig::default()
    };
    let instrument = Arc::new(Instrument::new(&simulator, &ObjectivesConfig::default())?);
    let root = std::env::temp_dir().join(format!("tetera-annotations-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let runtime = tokio::runtime::Runtime::new()?;
    let result = run(&runtime, &instrument, &root);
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
) -> Fallible<()> {
    let server = Server::start(runtime, instrument, root)?;
    let addr = server.addr;
    invoke(
        addr,
        "/datasets/create_project",
        json!({ "name": "Example" }),
    )?;
    let capture =
        json!({ "project": "Example", "name": "a frame", "kind": { "kind": "burst", "count": 1 } });
    let job = invoke(addr, "/capture/capture", capture)?;
    let job = wait_job(addr, job["id"].as_str().unwrap_or_default())?;
    if job["state"] != "succeeded" {
        return Err(format!("the capture ended {job}").into());
    }
    let id = job["result"]["dataset"]["id"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    let got = invoke(addr, "/datasets/get", json!({ "id": id }))?;
    let spec = &got["metadata"]["spec"];
    let number = |key: &str| spec[key].as_f64().unwrap_or(0.0);
    let (w, h, pixel) = (number("width"), number("height"), number("pixel_size_um"));
    println!("A frame captured: dataset {id}, {w} × {h} pixels, each {pixel:.3} µm across.");

    // A box a quarter of the frame across, and a triangle, its points the other way round.
    let (bw, bh) = ((w / 4.0).floor(), (h / 4.0).floor());
    let a_box = json!({ "at": { "shape": "box", "x": w / 8.0, "y": h / 8.0, "width": bw, "height": bh }, "label": "a box" });
    let (base, height) = ((w / 3.0).floor(), (h / 3.0).floor());
    let (x0, y0) = ((w / 2.0).floor(), (h / 2.0).floor());
    let points = [[x0, y0], [x0, y0 + height], [x0 + base, y0]];
    let triangle = json!({ "at": { "shape": "polygon", "points": points }, "label": "a triangle" });
    let shapes = json!([a_box, triangle]);
    let save = json!({ "dataset": id, "frame": 0, "shapes": shapes });
    let saved = invoke(addr, "/workspace/save_annotations", save)?;
    println!(
        "Saved as artifact {}.",
        saved["artifact"].as_str().unwrap_or_default()
    );

    let measured = invoke(
        addr,
        "/workspace/measure",
        json!({ "dataset": id, "frame": 0, "shapes": shapes }),
    )?;
    let expected = [bw * bh, base * height / 2.0];
    for ((shape, m), area) in shapes
        .as_array()
        .into_iter()
        .flatten()
        .zip(measured.as_array().into_iter().flatten())
        .zip(expected)
    {
        let f = |key: &str| m[key].as_f64().unwrap_or(f64::NAN);
        let channels: Vec<String> = m["intensity"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|c| {
                format!(
                    "{:.1} ± {:.1}",
                    c["mean"].as_f64().unwrap_or(0.0),
                    c["std"].as_f64().unwrap_or(0.0)
                )
            })
            .collect();
        println!(
            "  {}: perimeter {:.1} px, {:.1} µm; area {:.0} px, {:.1} µm²; over {} pixels, {}",
            shape["label"].as_str().unwrap_or_default(),
            f("length_px"),
            f("length_um"),
            f("area_px"),
            f("area_um2"),
            m["pixels"],
            channels.join(", "),
        );
        if f("area_px") != area || (f("area_um2") - area * pixel * pixel).abs() > 1e-9 * area {
            return Err(format!("the area should be {area} pixels: {m}").into());
        }
    }
    server.stop(runtime)?;

    let server = Server::start(runtime, instrument, root)?;
    let kept = invoke(
        server.addr,
        "/workspace/annotations",
        json!({ "dataset": id }),
    )?;
    println!(
        "After the server starts again: {} frame annotated.",
        kept.as_array().map_or(0, Vec::len)
    );
    let back: Value = kept[0]["shapes"].clone();
    if back != shapes {
        return Err(format!("the shapes came back as {back}, not {shapes}").into());
    }
    println!(
        "  the same shapes, from artifact {}.",
        kept[0]["artifact"].as_str().unwrap_or_default()
    );
    server.stop(runtime)?;
    Ok(())
}
