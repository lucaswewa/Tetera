//! Artifacts (P2.07a, ADR-0030): one of each kind kept with a dataset, then listed and
//! downloaded over HTTP, on a loopback port. Then an extension's node makes some (P2.07a′): the
//! test extension is installed, and its node runs over the dataset in a batch.
//!
//! Run it with `cargo run --release -p tetera-api --example artifacts`; `-- --smoke` runs it on
//! a tiny sensor, without the GPU.

use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use tetera_api::instrument::{Instrument, ObjectivesConfig, SensorSize, SimulatorConfig};
use tetera_core::PixelFormat;
use tetera_core::frame::meta::FrameMeta;
use tetera_ext::Writer;
use tetera_store::{DatasetSpec, Maker, NewArtifact, Pixels, Samples, Store};

#[allow(dead_code, reason = "each example takes what it needs of the helpers")]
#[path = "http/mod.rs"]
mod http;

use http::{Fallible, Server, invoke, upload, wait_job};

#[allow(
    dead_code,
    reason = "the example takes what it needs of the loader's library builder"
)]
#[path = "../../tetera-ext/src/tests/libraries.rs"]
mod libraries;

fn main() -> Fallible<()> {
    let smoke = std::env::args().any(|a| a == "--smoke");
    let simulator = SimulatorConfig {
        gpu: !smoke,
        sensor: if smoke {
            SensorSize::Tiny
        } else {
            SensorSize::Auto
        },
        ..SimulatorConfig::default()
    };
    let instrument = Arc::new(Instrument::new(&simulator, &ObjectivesConfig::default())?);
    let root = std::env::temp_dir().join(format!("tetera-artifacts-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let runtime = tokio::runtime::Runtime::new()?;
    let result = run(&runtime, &instrument, &root);
    let _ = std::fs::remove_dir_all(&root);
    result?;
    if smoke {
        println!("smoke: ok");
    }
    Ok(())
}

fn run(
    runtime: &tokio::runtime::Runtime,
    instrument: &Arc<Instrument>,
    root: &Path,
) -> Fallible<()> {
    let id = {
        let store = Store::open(&root.join("data"))?;
        let id = dataset(&store)?;
        let table = make(&store, &id, "cells", table(), vec![])?;
        make(&store, &id, "outlines", outlines(), vec![])?;
        make(
            &store,
            &id,
            "map",
            map(),
            vec![Pixels::F32(vec![0.5; 64 * 48])],
        )?;
        let levels = vec![Pixels::U8(vec![9; 64 * 48]), Pixels::U8(vec![9; 32 * 24])];
        make(&store, &id, "for zooming", zoom(), levels)?;
        let planes = vec![Pixels::U16(vec![7; 16 * 16]); 3];
        make(&store, &id, "depths", volume(), planes)?;
        make(&store, &id, "what was found", report(&table), vec![])?;
        // One that isn't what it says: refused, and nothing is left of it.
        let wrong = json!({
            "kind": "table",
            "columns": [{ "name": "area", "type": "number" }],
            "rows": [["large"]],
        });
        match make(&store, &id, "wrong", wrong, vec![]) {
            Ok(_) => return Err("a wrong table was kept".into()),
            Err(why) => println!("A wrong table: refused, {why}"),
        }
        id
    };

    let server = Server::start(runtime, instrument, root)?;
    let listed = invoke(server.addr, "/datasets/artifacts", json!({ "id": id }))?;
    let listed = listed.as_array().ok_or("a list")?;
    println!("The dataset's artifacts, as datasets/artifacts lists them:");
    for a in listed {
        let (info, files) = (&a["info"], &a["info"]["files"]);
        println!(
            "  {:12} {:18} {} bytes, by {} of {} {}",
            text(&info["kind"]),
            text(&info["name"]),
            files[0]["bytes"],
            text(&info["maker"]["id"]),
            text(&info["maker"]["extension"]),
            text(&info["maker"]["version"]),
        );
    }
    if listed.len() != 6 {
        return Err(format!("{} artifacts, not six", listed.len()).into());
    }
    let path = text(&listed[0]["downloads"][0]);
    let csv = download(server.addr, path)?;
    println!("The table, from {path}:");
    for line in csv.lines() {
        println!("  {line}");
    }
    if csv.lines().count() != 3 {
        return Err("the table has a line for its names, and two rows".into());
    }
    let (status, done) = upload(server.addr, &package()?)?;
    println!("Installed {}: {status}", text(&done["id"]));
    server.stop(runtime)?;

    let server = Server::start(runtime, instrument, root)?;
    from_a_node(server.addr, &id)?;
    server.stop(runtime)
}

/// Runs the extension's node over dataset `id`, in a batch, and lists what it made.
fn from_a_node(addr: SocketAddr, id: &str) -> Fallible<()> {
    let make = json!([
        { "artifact": { "name": "cells", "contents": table() } },
        { "artifact": { "name": "outlines", "contents": outlines() } },
        { "artifact": { "name": "what was found", "contents": report("#0") } },
    ]);
    let recipe = json!({
        "name": "find cells",
        "inputs": { "image": { "kind": "image", "channels": 1, "sample": "u8" } },
        "nodes": [{ "id": "find", "node": "fixture.makes", "params": { "make": make },
                    "inputs": { "image": "image" } }],
        "outputs": { "image": "find.image" }
    });
    invoke(addr, "/pipeline/save_recipe", json!({ "recipe": recipe }))?;
    let run = json!({ "dataset": id, "recipe": "find cells" });
    let job = invoke(addr, "/pipeline/run", run)?;
    let job = wait_job(addr, text(&job["id"]))?;
    if job["state"] != "succeeded" {
        return Err(format!("the batch failed: {job}").into());
    }
    let result = &job["result"]["results"][0]["dataset"]["id"];
    let listed = invoke(addr, "/datasets/artifacts", json!({ "id": result }))?;
    let listed = listed.as_array().ok_or("a list")?;
    println!("What its node made, kept with the batch's result:");
    for a in listed {
        let (info, maker) = (&a["info"], &a["info"]["maker"]);
        println!(
            "  {:12} {:18} of frame {}, by {} of {}",
            text(&info["kind"]),
            text(&info["name"]),
            info["frame"],
            text(&maker["id"]),
            text(&maker["extension"]),
        );
    }
    let csv = download(addr, text(&listed[0]["downloads"][0]))?;
    if listed.len() != 3 || csv.lines().count() != 3 {
        return Err("its node makes three, and its table has two rows".into());
    }
    println!("Its table's last row: {}", csv.lines().last().unwrap_or(""));
    Ok(())
}

/// The test extension's package, built by cargo the first time.
fn package() -> Fallible<Vec<u8>> {
    let file = "lib/libext_fixture_artifacts.so";
    let manifest = format!(
        r#"id = "org.example.artifacts"
name = "Artifacts"
publisher = "Example"
version = "0.1.0"
license = "MIT"
description = "Makes the artifacts its parameters say."
extension-api = "^1"
kind = "rust"

[provides]
nodes = ["fixture.makes"]
workflows = ["fixture.keeps"]

[rust]
library = "{file}"
"#
    );
    let library = std::fs::read(libraries::library("ext-fixture-artifacts"))?;
    let mut writer = Writer::new();
    writer
        .file("manifest.toml", manifest.as_bytes())?
        .file(file, &library)?;
    Ok(writer.finish()?)
}

/// A dataset of one grey frame: its id.
fn dataset(store: &Store) -> Fallible<String> {
    store.create_project("Example")?;
    let spec = DatasetSpec {
        name: "a frame".into(),
        kind: "capture".into(),
        format: PixelFormat::Mono8,
        width: 64,
        height: 48,
        frames: 1,
        pixel_size_um: 0.5,
        interval_s: 0.0,
        z_step_um: None,
        instrument: json!({}),
    };
    let mut w = store.create_dataset("Example", spec)?;
    w.append_samples(Samples::U8(vec![128; 64 * 48]), FrameMeta::default())?;
    Ok(w.finish()?.id)
}

/// Keeps `contents` with dataset `id`, as an extension's node would: its id.
fn make(
    store: &Store,
    id: &str,
    name: &str,
    contents: Value,
    parts: Vec<Pixels>,
) -> Fallible<String> {
    let new = json!({ "name": name, "frame": 0, "contents": contents });
    let new: NewArtifact = serde_json::from_value(new)?;
    let maker = Maker {
        extension: Some("org.example.cells".into()),
        version: "1.0.0".into(),
        id: "cells.count".into(),
        parameters: json!({ "least": 3 }),
    };
    let mut w = store.create_artifact(id, new, maker, None)?;
    for (n, part) in parts.into_iter().enumerate() {
        w.pixels(n as u32, part)?;
    }
    Ok(w.finish()?.id)
}

fn table() -> Value {
    json!({
        "kind": "table",
        "columns": [
            { "name": "cell", "type": "integer" },
            { "name": "area", "type": "number", "unit": "µm²", "summary": "Its area." },
            { "name": "note", "type": "text" },
        ],
        "rows": [[1, 31.5, "round"], [2, 28.0, null]],
    })
}

fn outlines() -> Value {
    json!({
        "kind": "annotations",
        "width": 64,
        "height": 48,
        "shapes": [
            { "at": { "shape": "box", "x": 4, "y": 4, "width": 9, "height": 8 }, "label": "1" },
            { "at": { "shape": "point", "x": 40, "y": 30 }, "label": "2" },
        ],
    })
}

fn map() -> Value {
    json!({ "kind": "image", "width": 64, "height": 48, "channels": 1, "sample": "f32" })
}

fn zoom() -> Value {
    json!({ "kind": "pyramid", "levels": [[64, 48], [32, 24]], "channels": 1, "sample": "u8" })
}

fn volume() -> Value {
    json!({
        "kind": "volume", "width": 16, "height": 16, "planes": 3, "sample": "u16",
        "pixel_size_um": 0.5, "z_step_um": 2.0,
    })
}

fn report(table: &str) -> Value {
    json!({ "kind": "report", "markdown": "# Cells\n\nTwo were found.\n", "shows": [table] })
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

/// `GET path`: its text.
fn download(addr: SocketAddr, path: &str) -> Fallible<String> {
    let mut s = std::net::TcpStream::connect(addr)?;
    write!(
        s,
        "GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"
    )?;
    let mut answer = String::new();
    s.read_to_string(&mut answer)?;
    let (head, body) = answer.split_once("\r\n\r\n").ok_or("an answer")?;
    if head.starts_with("HTTP/1.1 200") {
        Ok(body.to_owned())
    } else {
        Err(head.to_owned().into())
    }
}
