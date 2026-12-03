//! A Python extension, from its package to its node's result (P2.04d, ADR-0028): the sample
//! `ext-py-threshold` is packed and installed into a scratch data root, with its own Python and
//! libraries; the next start reads its node without running Python; its worker is started, and
//! thresholds an image. Then a level out of its range is refused, and so is a package whose
//! code can't be imported, which leaves nothing.
//!
//! With `--crash` (P2.04e), a node that ends its own process, and one that never ends, are run
//! too: each costs its own call, and the next call is served by a new worker.
//!
//! Run it with `cargo run --release -p tetera-ext --example python-node`; it needs uv, and the
//! network the first time. `-- --smoke` runs it the same, only with `TETERA_PYTHON=1`.

use serde_json::json;
use std::io::Cursor;
use std::path::Path;
use std::time::{Duration, Instant};
use tetera_core::{Error, Result};
use tetera_ext::{Data, Extensions, Writer};

/// The sample's package, each file's text edited.
fn package(edit: impl Fn(&str, String) -> String) -> Result<Vec<u8>> {
    let sample = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../extensions/samples/python/ext-py-threshold");
    let mut writer = Writer::new();
    for name in ["manifest.toml", "pyproject.toml", "uv.lock", "threshold.py"] {
        let text = std::fs::read_to_string(sample.join(name))
            .map_err(|e| Error::internal(e.to_string()))?;
        writer.file(name, edit(name, text).as_bytes())?;
    }
    writer.finish()
}

fn main() -> Result<()> {
    let python = std::env::var("TETERA_PYTHON").is_ok_and(|v| v == "1");
    if std::env::args().any(|a| a == "--smoke") && !python {
        println!("Python skipped: set TETERA_PYTHON=1 to run it");
        return Ok(());
    }
    let scratch = std::env::temp_dir().join(format!("tetera-python-node-{}", std::process::id()));
    let mut result = run(&scratch.join("extensions"));
    if result.is_ok() && std::env::args().any(|a| a == "--crash") {
        result = crash(&scratch.join("crash"));
    }
    let _ = std::fs::remove_dir_all(&scratch);
    result
}

fn run(root: &Path) -> Result<()> {
    let extensions = Extensions::open(root)?;
    let start = Instant::now();
    let done = extensions.install(Cursor::new(package(|_, text| text)?))?;
    println!(
        "Installed {} {}, with its Python and libraries, in {:.1} s",
        done.id,
        done.version,
        start.elapsed().as_secs_f64()
    );
    drop(extensions);

    let mut extensions = Extensions::open(root)?;
    let start = Instant::now();
    extensions.load();
    let ms = start.elapsed().as_secs_f64() * 1e3;
    let found = extensions
        .python()
        .first()
        .ok_or_else(|| Error::internal("the next start didn't find it"))?
        .extension();
    println!("The next start read it in {ms:.1} ms, running no Python:");
    for node in &found.description.nodes {
        println!("  `{}`: {}", node.id, node.more["summary"]);
        println!(
            "  its parameters: {}",
            node.more["parameters"]["properties"]
        );
    }

    let start = Instant::now();
    let mut worker = found
        .launch
        .start(Duration::from_secs(60))
        .map_err(Error::internal)?;
    println!(
        "Its worker, Python {}, started in {:.0} ms",
        worker.hello().python,
        start.elapsed().as_secs_f64() * 1e3
    );
    let image = [Data::U8 {
        width: 4,
        height: 1,
        channels: 1,
        samples: vec![10, 128, 129, 250],
    }];
    for params in [json!({}), json!({ "level": 200 })] {
        let made = worker
            .run("samples.threshold", params.clone(), &image)
            .map_err(|e| Error::internal(e.to_string()))?;
        let [Data::U8 { samples, .. }, Data::Scalar(kept)] = &made[..] else {
            return Err(Error::internal("not an image and a number"));
        };
        println!("  [10, 128, 129, 250] with {params}: {samples:?}, {kept} kept");
    }
    match worker.run("samples.threshold", json!({ "level": 999 }), &image) {
        Ok(_) => return Err(Error::internal("a level of 999 was taken")),
        Err(why) => println!("  a level of 999: refused, {why}"),
    }
    drop(worker);

    let broken = package(|_, text| text.replace("import numpy", "import no_such_library"))?;
    let other = root.with_file_name("other");
    let extensions = Extensions::open(&other)?;
    match extensions.install(Cursor::new(broken)) {
        Ok(_) => return Err(Error::internal("a package that can't run was installed")),
        Err(why) => println!(
            "A package that can't be imported: refused, …{}",
            why.message().lines().last().unwrap_or_default()
        ),
    }
    if !extensions.next()?.extensions.is_empty() || other.join(done.id).exists() {
        return Err(Error::internal("the refused package left something"));
    }
    println!("  and it left nothing");
    Ok(())
}

/// Nodes that go wrong, added to the sample's.
const BAD: &str = r#"

import os
import time


@node("samples.crashes", "Ends its own process.")
def crashes() -> float:
    print("goodbye", flush=True)
    os._exit(1)


@node("samples.hangs", "Never ends.", timeout_s=1)
def hangs() -> float:
    while True:
        time.sleep(1)
"#;

fn crash(root: &Path) -> Result<()> {
    let extensions = Extensions::open(root)?;
    let nodes = r#"nodes = ["samples.threshold", "samples.crashes", "samples.hangs"]"#;
    let bytes = package(|name, text| match name {
        "manifest.toml" => text.replace(r#"nodes = ["samples.threshold"]"#, nodes),
        "threshold.py" => text + BAD,
        _ => text,
    })?;
    extensions.install(Cursor::new(bytes))?;
    drop(extensions);
    let mut extensions = Extensions::open(root)?;
    extensions.load();
    let worker = extensions
        .python()
        .first()
        .ok_or_else(|| Error::internal("the next start didn't find it"))?;
    let image = [Data::U8 {
        width: 2,
        height: 1,
        channels: 1,
        samples: vec![1, 200],
    }];
    println!("When a node goes wrong:");
    for node in ["samples.crashes", "samples.hangs"] {
        let before = worker.run("samples.threshold", json!({}), &image);
        before.map_err(Error::internal)?;
        let first = worker.state().pid;
        match worker.run(node, json!({}), &[]) {
            Ok(_) => return Err(Error::internal(format!("{node} gave an answer"))),
            Err(why) => println!("  `{node}`: {}", why.replace('\n', " ")),
        }
        worker
            .run("samples.threshold", json!({}), &image)
            .map_err(Error::internal)?;
        let next = worker.state().pid;
        if next.is_none() || next == first {
            return Err(Error::internal("the same worker served the next call"));
        }
        println!("    the next call was served by a new worker");
    }
    println!("  failures in the last minute: {}", worker.state().failures);
    Ok(())
}
