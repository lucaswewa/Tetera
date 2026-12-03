//! UI panels as data (P2.07b and P2.07b′, ADR-0030), over HTTP on a loopback port: `ext-regions`
//! with a panel that runs another's node is refused; as it is, it is installed, and after a
//! restart its panel and its picture are served, for the app to draw. Its button is pressed as
//! the app will press it, over a frame with two bright boxes; the table it makes is downloaded.
//!
//! Run it with `cargo run --release -p tetera-api --example panels`; `-- --smoke` runs it on a
//! tiny sensor, without the GPU.

use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;
use tetera_api::instrument::{Instrument, ObjectivesConfig, SensorSize, SimulatorConfig};
use tetera_core::PixelFormat;
use tetera_ext::Writer;
use tetera_store::{DatasetSpec, Samples, Store};

#[allow(dead_code, reason = "each example takes what it needs of the helpers")]
#[path = "http/mod.rs"]
mod http;

use http::{Fallible, Server, download, get, invoke, upload, wait_job};

#[allow(
    dead_code,
    reason = "the example takes what it needs of the loader's library builder"
)]
#[path = "../../tetera-ext/src/tests/libraries.rs"]
mod libraries;

/// The panel's picture.
const PICTURE: &[u8] =
    include_bytes!("../../../extensions/samples/rust/ext-regions/panels/regions.png");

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
    let dataset = dataset(&Store::open(&root.join("data"))?)?;
    let server = Server::start(runtime, instrument, root)?;
    let (status, refused) = upload(server.addr, &package("tetera.crop")?)?;
    println!(
        "A panel that runs another's node: {status}, {}",
        text(&refused["error"])
    );
    if status != 422 {
        return Err("it was taken".into());
    }
    let (status, done) = upload(server.addr, &package("samples.regions")?)?;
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
    let picture = download(server.addr, icon)?;
    println!("Its picture, from {icon}: {} bytes", picture.len());
    if picture != PICTURE {
        return Err("the picture isn't the package's".into());
    }
    press(&server, panel, &dataset)?;
    server.stop(runtime)
}

/// Presses `panel`'s button over dataset `dataset`, and shows what it made.
fn press(server: &Server, panel: &Value, dataset: &str) -> Fallible<()> {
    let body = |values: Value| {
        json!({
            "extension": panel["extension"]["id"], "panel": panel["id"],
            "action": panel["actions"][0]["id"], "values": values, "dataset": dataset,
        })
    };
    let act = |values| invoke(server.addr, "/extensions/act", body(values));
    let Err(refused) = act(json!({ "smallest": 0 })) else {
        return Err("a value that the form can't hold was taken".into());
    };
    let refused = refused.to_string();
    let answer = refused.find('{').ok_or("an answer")?;
    let answer: Value = serde_json::from_str(&refused[answer..])?;
    println!(
        "Pressed with a wrong value: {}",
        text(&answer["error"]["detail"])
    );
    let values = json!({ "level": 100, "smallest": 4 });
    println!(
        "Pressed, as: curl -X POST http://{}/extensions/act -H 'Content-Type: application/json' -d '{}'",
        server.addr,
        body(values.clone())
    );
    let job = act(values)?;
    let job = wait_job(server.addr, text(&job["id"]))?;
    println!(
        "Its job, \"{}\": {}",
        text(&job["name"]),
        text(&job["state"])
    );
    let result = &job["result"]["results"][0]["dataset"]["id"];
    let made = invoke(server.addr, "/datasets/artifacts", json!({ "id": result }))?;
    for view in list(&panel["results"]) {
        let shown = list(&made)
            .iter()
            .find(|a| a["info"]["name"] == view["artifact"])
            .ok_or("what the panel shows wasn't made")?;
        let path = text(&shown["downloads"][0]);
        println!("\"{}\", from {path}:", text(&view["title"]));
        let file = String::from_utf8(download(server.addr, path)?)?;
        for line in file.lines() {
            println!("  {line}");
        }
        let rows: Vec<_> = file.lines().skip(1).collect();
        if view["kind"] == "table" && rows != ["1,72,7.5,7.0,200.0", "2,30,42.0,32.5,200.0"] {
            return Err("the frame has two boxes, of 72 and 30 pixels".into());
        }
    }
    Ok(())
}

/// A dataset of a grey 64 × 48 frame, dark but for two boxes, of 8 × 9 and 5 × 6 pixels: its ID.
fn dataset(store: &Store) -> Fallible<String> {
    store.create_project("p")?;
    let spec = DatasetSpec {
        name: "boxes".into(),
        kind: "capture".into(),
        format: PixelFormat::Mono8,
        width: 64,
        height: 48,
        frames: 1,
        pixel_size_um: 0.5,
        interval_s: 0.0,
        z_step_um: None,
        instrument: json!({ "instrument": { "calibration": null } }),
    };
    let bright = |i: usize| {
        let (x, y) = (i % 64, i / 64);
        ((4..12).contains(&x) && (3..12).contains(&y))
            || ((40..45).contains(&x) && (30..36).contains(&y))
    };
    let frame = (0..64 * 48).map(|i| if bright(i) { 200 } else { 20 });
    let mut dataset = store.create_dataset("p", spec)?;
    dataset.append_samples(Samples::U8(frame.collect()), Default::default())?;
    Ok(dataset.finish()?.id)
}

/// `ext-regions`' package, its library built by cargo the first time, its panel's button running
/// `node`.
fn package(node: &str) -> Fallible<Vec<u8>> {
    let sample = libraries::workspace().join("extensions/samples/rust/ext-regions");
    let panel = "panels/samples.regions_panel.json";
    let shown = std::fs::read_to_string(sample.join(panel))?
        .replace("\"samples.regions\"", &format!("\"{node}\""));
    let mut writer = Writer::new();
    writer
        .file(
            "manifest.toml",
            &std::fs::read(sample.join("manifest.toml"))?,
        )?
        .file(panel, shown.as_bytes())?
        .file("panels/regions.png", PICTURE)?
        .file(
            "lib/libext_regions.so",
            &std::fs::read(libraries::library("ext-regions"))?,
        )?;
    Ok(writer.finish()?)
}

fn text(v: &Value) -> &str {
    v.as_str().unwrap_or_default()
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
