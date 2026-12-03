//! UI panels as data (P2.07b, ADR-0030), over HTTP on a loopback port: an extension whose panel
//! runs another's node is refused; one with a sound panel is installed, and after a restart its
//! panel and its picture are served, for the app to draw.
//!
//! Run it with `cargo run --release -p tetera-api --example panels`; `-- --smoke` runs it on a
//! tiny sensor, without the GPU.

use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;
use tetera_api::instrument::{Instrument, ObjectivesConfig, SensorSize, SimulatorConfig};
use tetera_ext::Writer;

#[allow(dead_code, reason = "each example takes what it needs of the helpers")]
#[path = "http/mod.rs"]
mod http;

use http::{Fallible, Server, get, upload};

#[allow(
    dead_code,
    reason = "the example takes what it needs of the loader's library builder"
)]
#[path = "../../tetera-ext/src/tests/libraries.rs"]
mod libraries;

/// The panel's picture: `ext-py-regions`'s.
const PICTURE: &[u8] =
    include_bytes!("../../../extensions/samples/python/ext-py-regions/panels/regions.png");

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
    let root = std::env::temp_dir().join(format!("tetera-panels-{}", std::process::id()));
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
    let server = Server::start(runtime, instrument, root)?;
    let (status, refused) = upload(server.addr, &package("tetera.crop")?)?;
    println!(
        "A panel that runs another's node: {status}, {}",
        text(&refused["error"])
    );
    if status != 422 {
        return Err("it was taken".into());
    }
    let (status, done) = upload(server.addr, &package("hello.greet")?)?;
    println!("Installed {}: {status}", text(&done["id"]));
    server.stop(runtime)?;

    let server = Server::start(runtime, instrument, root)?;
    let panels = get(server.addr, "/extensions/panels")?;
    let panel = panels.get(0).ok_or("no panel is served")?;
    println!(
        "Panel {} of {}: \"{}\", in the {} tab",
        text(&panel["id"]),
        text(&panel["extension"]["id"]),
        text(&panel["title"]),
        text(&panel["tab"]),
    );
    for (name, field) in panel["form"]["properties"].as_object().ok_or("a form")? {
        println!(
            "  field {name}: {}, {} at first",
            text(&field["type"]),
            field["default"]
        );
    }
    for action in list(&panel["actions"]) {
        println!(
            "  button \"{}\": runs {}",
            text(&action["label"]),
            text(&action["node"])
        );
    }
    for view in list(&panel["results"]) {
        println!(
            "  shows \"{}\": {}",
            text(&view["title"]),
            text(&view["kind"])
        );
    }
    let icon = text(&panel["icon"]);
    let picture = http::download(server.addr, icon)?;
    println!("Its picture, from {icon}: {} bytes", picture.len());
    if picture != PICTURE {
        return Err("the picture isn't the package's".into());
    }
    server.stop(runtime)
}

/// `ext-hello`'s package, its library built by cargo the first time, with a panel whose button
/// runs `node`.
fn package(node: &str) -> Fallible<Vec<u8>> {
    let sample = libraries::workspace().join("extensions/samples/rust/ext-hello");
    let manifest = std::fs::read_to_string(sample.join("manifest.toml"))?
        .replace("[provides]", "[provides]\npanels = [\"hello.panel\"]");
    let panel = json!({
        "id": "hello.panel",
        "title": "Hello",
        "summary": "Greets the frame in view.",
        "tab": "workspace",
        "icon": "panels/hello.png",
        "form": { "type": "object", "properties": {
            "times": { "type": "integer", "title": "Times", "minimum": 1, "default": 3 },
        } },
        "actions": [{ "id": "greet", "label": "Greet", "node": node }],
        "results": [{ "title": "Greetings", "kind": "table" }],
    });
    let library = std::fs::read(libraries::library("ext-hello"))?;
    let mut writer = Writer::new();
    writer
        .file("manifest.toml", manifest.as_bytes())?
        .file("lib/libext_hello.so", &library)?
        .file("panels/hello.panel.json", panel.to_string().as_bytes())?
        .file("panels/hello.png", PICTURE)?;
    Ok(writer.finish()?)
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
