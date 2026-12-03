//! An extension from its template to a live recipe (P2.08a′): made, packed, installed on a
//! server over HTTP, and after a restart, seen in the live view.
//!
//! Run it with `cargo run --release -p tetera-kit --example install`. Python's is left out
//! unless `-- --python` or `TETERA_PYTHON=1` asks for it, as it needs uv. `-- --smoke` runs it
//! on a tiny sensor, without the GPU.

use serde_json::json;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tetera_api::instrument::{Instrument, ObjectivesConfig, SensorSize, SimulatorConfig};
use tetera_api::media::MJPEG;
use tetera_kit::{Language, Start, Tools, create, pack, tetera};

#[allow(dead_code, reason = "each example takes what it needs of the helpers")]
#[path = "../../tetera-api/examples/http/mod.rs"]
mod http;

use http::{Fallible, Server, invoke, mean, mjpeg_frame};

fn main() -> Fallible<()> {
    let has = |name: &str| std::env::args().any(|a| a == name);
    let python = has("--python") || std::env::var("TETERA_PYTHON").is_ok_and(|v| v == "1");
    let smoke = has("--smoke");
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
    let root = std::env::temp_dir().join(format!("tetera-install-{}", std::process::id()));
    std::fs::create_dir_all(&root)?;
    let runtime = tokio::runtime::Runtime::new()?;
    let result = run(&runtime, &instrument, &root, python);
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
    python: bool,
) -> Fallible<()> {
    let mut made = vec![(Language::Rust, "org.example.mine", "mine.gain")];
    if python {
        made.push((Language::Python, "org.example.my-other", "my_other.gain"));
    }
    let packages = made
        .iter()
        .map(|&(language, id, _)| package(language, id, root))
        .collect::<Fallible<Vec<_>>>()?;

    let server = Server::start(runtime, instrument, root)?;
    let client = tetera_kit::Server::at(&format!("http://{}", server.addr))?;
    match client.install(&root.join("ext-mine/Cargo.toml")) {
        Ok(_) => return Err("a file that isn't a package was taken".into()),
        Err(why) => println!("A file that isn't a package: {why}"),
    }
    let mut installed = Vec::new();
    for package in &packages {
        let done = client.install(package)?;
        if client.start_of(&done)? != Start::Before {
            return Err("it is used before a restart".into());
        }
        println!("Installed {} {}, for the next start", done.id, done.version);
        installed.push(done);
    }
    server.stop(runtime)?;

    let server = Server::start(runtime, instrument, root)?;
    let client = tetera_kit::Server::at(&format!("http://{}", server.addr))?;
    for done in &installed {
        match client.start_of(done)? {
            Start::Loaded => println!("After a restart, the server has loaded {}", done.id),
            other => return Err(format!("{}: {other:?}", done.id).into()),
        }
    }
    invoke(server.addr, "/camera/start_streaming", json!({}))?;
    for (_, _, node) in &made {
        live(server.addr, node)?;
    }
    invoke(server.addr, "/camera/stop_streaming", json!({}))?;
    server.stop(runtime)
}

/// Makes extension `id` in `root`, and packs it: its package.
fn package(language: Language, id: &str, root: &Path) -> Fallible<PathBuf> {
    let folder = create(language, id, root)?;
    let tools = Tools {
        // Kept, so that the libraries are built once.
        target: Some(tetera().join("target/kit/build")),
        ..Tools::default()
    };
    let packed = pack(&folder, None, &tools)?;
    println!(
        "Made and packed {id}, in {language:?}: {} bytes",
        packed.bytes
    );
    Ok(packed.path)
}

/// Looks at the live view through `node`, at a gain of a half: as bright as it, halved.
fn live(addr: SocketAddr, node: &str) -> Fallible<()> {
    let name = node.replace('.', "_");
    let recipe = json!({
        "name": name,
        "inputs": { "image": { "kind": "image", "channels": 3, "sample": "u8" } },
        "nodes": [{ "id": "gain", "node": node, "params": { "gain": 0.5 },
                    "inputs": { "image": "image" } }],
        "outputs": { "image": "gain.image" }
    });
    invoke(addr, "/pipeline/save_recipe", json!({ "recipe": recipe }))?;
    let view = format!("{MJPEG}?width=320&height=240");
    let plain = mean(&mjpeg_frame(addr, &view)?)?;
    let through = mean(&mjpeg_frame(addr, &format!("{view}&recipe={name}"))?)?;
    println!("The live view's mean: {plain:.1}; through {node}, {through:.1}");
    if (through - plain / 2.0).abs() > 8.0 {
        return Err(format!("{node} didn't halve it").into());
    }
    Ok(())
}
