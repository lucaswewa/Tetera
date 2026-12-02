//! A Python function as a node (P2.04c, ADR-0028): its worker is started, with the SDK this
//! Tetera carries; it describes its node, which is checked against a manifest; and it
//! thresholds an image. Then a parameter out of its range is refused, and so is a manifest that
//! names another node.
//!
//! Run it with `cargo run --release -p tetera-ext --example python-node`; it needs uv.
//! `-- --smoke` runs it the same, only with `TETERA_PYTHON=1`.

use serde_json::json;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use tetera_core::{Error, Result};
use tetera_ext::worker::{Launch, sdk};
use tetera_ext::{Data, Manifest};

#[allow(
    dead_code,
    reason = "the example takes what it needs of tetera-shm's helper"
)]
#[path = "../../tetera-shm/src/tests/python.rs"]
mod python;

fn manifest(node: &str) -> Result<Manifest> {
    Manifest::parse(&format!(
        r#"id = "org.example.threshold"
name = "Threshold"
publisher = "Tetera"
version = "0.1.0"
license = "MIT"
description = "Keeps the samples above a level."
extension-api = "^1"
kind = "python"

[provides]
nodes = ["{node}"]

[python]
requires-python = ">=3.12"
entry = "threshold"
"#
    ))
    .map_err(|e| Error::internal(e.reason))
}

fn main() -> Result<()> {
    if std::env::args().any(|a| a == "--smoke") && !python::enabled() {
        println!("Python skipped: set TETERA_PYTHON=1 to run it");
        return Ok(());
    }
    let scratch = std::env::temp_dir().join(format!("tetera-python-node-{}", std::process::id()));
    std::fs::create_dir_all(&scratch).map_err(|e| Error::internal(e.to_string()))?;
    let result = run(&scratch);
    let _ = std::fs::remove_dir_all(&scratch);
    result
}

fn run(scratch: &Path) -> Result<()> {
    sdk::write(&scratch.join("sdk")).map_err(|e| Error::internal(e.to_string()))?;
    let mut asked = python::python(["-c", "import sys; print(sys.executable)"]);
    let launch = Launch {
        id: "org.example.threshold".into(),
        python: PathBuf::from(python::printed(&mut asked).map_err(Error::internal)?),
        folder: Path::new(env!("CARGO_MANIFEST_DIR")).join("examples/python_node"),
        entry: "threshold".into(),
        sdk: scratch.join("sdk"),
        log: scratch.join("worker.log"),
    };
    let start = Instant::now();
    let mut worker = launch
        .start(Duration::from_secs(60))
        .map_err(Error::internal)?;
    println!(
        "A worker, Python {}, started in {:.0} ms",
        worker.hello().python,
        start.elapsed().as_secs_f64() * 1e3
    );
    let described = worker
        .describe(&manifest("example.threshold")?)
        .map_err(Error::internal)?;
    for node in &described.nodes {
        println!("Its node `{}`: {}", node.id, node.more["summary"]);
        println!(
            "  its parameters: {}",
            node.more["parameters"]["properties"]
        );
    }

    let image = [Data::U8 {
        width: 4,
        height: 1,
        channels: 1,
        samples: vec![10, 128, 129, 250],
    }];
    for params in [json!({}), json!({ "level": 200 })] {
        let made = worker
            .run("example.threshold", params.clone(), &image)
            .map_err(|e| Error::internal(e.to_string()))?;
        let [Data::U8 { samples, .. }, Data::Scalar(kept)] = &made[..] else {
            return Err(Error::internal("not an image and a number"));
        };
        println!("[10, 128, 129, 250] with {params}: {samples:?}, {kept} kept");
    }
    match worker.run("example.threshold", json!({ "level": 999 }), &image) {
        Ok(_) => return Err(Error::internal("a level of 999 was taken")),
        Err(why) => println!("A level of 999: refused, {why}"),
    }
    match worker.describe(&manifest("example.other")?) {
        Ok(_) => return Err(Error::internal("another node's manifest was taken")),
        Err(why) => println!("Another node in the manifest: refused, {why}"),
    }
    Ok(())
}
