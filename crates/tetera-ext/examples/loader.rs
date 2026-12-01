//! The loader (P2.02a, ADR-0026): `ext-hello`, the sample, packed, installed in a scratch
//! data root, and loaded at a start, its description printed; beside it, three libraries
//! that fail, each refused with why, while the process goes on. Then `hello.greet` prepared
//! and run on a frame and a number, its output the host's (P2.02b); and `ext-invert`'s node,
//! in safe Rust, inverting a frame (P2.02c).
//!
//! Run it with `cargo run --release -p tetera-ext --example loader`; `-- --smoke` runs it the
//! same, as it is brief. The libraries are built by cargo the first time, into
//! `target/extensions/`.

use std::io::Cursor;
use std::path::Path;
use tetera_core::{Error, Result};
use tetera_ext::{Data, Extensions, Outcome, Writer};

#[allow(
    dead_code,
    reason = "the example takes what it needs of the tests' library builder"
)]
#[path = "../src/tests/libraries.rs"]
mod libraries;

/// `ext-hello`'s package, its library crate `name`'s, as extension `id`.
fn package(name: &str, id: &str) -> Result<Vec<u8>> {
    let sample = if name == "ext-invert" {
        "extensions/samples/rust/ext-invert/manifest.toml"
    } else {
        "extensions/samples/rust/ext-hello/manifest.toml"
    };
    let sample = libraries::workspace().join(sample);
    let failed = |e: std::io::Error| Error::internal(e.to_string());
    let library = format!("lib/lib{}.so", name.replace('-', "_"));
    let manifest = std::fs::read_to_string(sample)
        .map_err(failed)?
        .replace("org.tetera.samples.hello", id)
        .replace("lib/libext_hello.so", &library);
    let bytes = std::fs::read(libraries::library(name)).map_err(failed)?;
    let mut writer = Writer::new();
    writer
        .file("manifest.toml", manifest.as_bytes())?
        .file(&library, &bytes)?;
    writer.finish()
}

fn main() -> Result<()> {
    let _smoke = std::env::args().any(|a| a == "--smoke");
    let data = std::env::temp_dir().join(format!("tetera-loader-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&data);
    let result = run(&data.join("extensions"));
    let _ = std::fs::remove_dir_all(&data);
    result
}

fn run(root: &Path) -> Result<()> {
    let extensions = Extensions::open(root)?;
    for (name, id) in [
        ("ext-hello", "org.tetera.samples.hello"),
        ("ext-invert", "org.tetera.samples.invert"),
        ("ext-fixture-abi2", "org.example.abi"),
        ("ext-fixture-bare", "org.example.bare"),
        ("ext-fixture-panics", "org.example.panics"),
    ] {
        let done = extensions.install(Cursor::new(package(name, id)?))?;
        println!("installed {} {}, from {name}", done.id, done.version);
    }
    drop(extensions);

    println!("\nA start, ABI {}:", tetera_ext_sdk::abi::ABI);
    let mut extensions = Extensions::open(root)?;
    for loaded in extensions.load() {
        println!(
            "  loaded {} {} from {}",
            loaded.id,
            loaded.version,
            loaded.path.display()
        );
        println!(
            "    its table: ABI {}; its description: {}",
            loaded.table().abi,
            serde_json::to_string(&loaded.description)
                .map_err(|e| Error::internal(e.to_string()))?
        );
    }
    let mut failed = 0;
    for planned in &extensions.plan().extensions {
        if let Outcome::Failed(why) = &planned.outcome {
            println!("  refused {}: {why}", planned.id);
            failed += 1;
        }
    }
    if extensions.loaded().len() != 2 || failed != 3 {
        return Err(Error::internal(format!(
            "{} loaded and {failed} refused, not 2 and 3",
            extensions.loaded().len()
        )));
    }
    // A call (P2.02b): `hello.greet`, prepared and run on a frame and a number, its output the
    // host's.
    let loaded = |id: &str| extensions.loaded().iter().find(|l| l.id == id);
    let hello = loaded("org.tetera.samples.hello").ok_or_else(|| Error::internal("no hello"))?;
    let mut step = hello
        .prepare("hello.greet", r#"{"greeting": "hello from the example"}"#)
        .map_err(Error::internal)?;
    let inputs = [
        Data::U16 {
            width: 640,
            height: 480,
            channels: 1,
            samples: vec![1_000; 640 * 480],
        },
        Data::Scalar(2.5),
    ];
    let outputs = step.run(&inputs).map_err(Error::internal)?;
    println!(
        "\n`hello.greet` run on a 640 × 480 frame and 2.5: {:?}",
        outputs
    );
    if outputs.len() != 1 {
        return Err(Error::internal("hello.greet made other than one output"));
    }
    drop(step);

    // A node in safe Rust (P2.02c): `samples.invert`, its parameters read through serde, a
    // 12-bit frame inverted.
    let invert = loaded("org.tetera.samples.invert").ok_or_else(|| Error::internal("no invert"))?;
    let schema = &invert.description.nodes[0].more["parameters"]["properties"]["maximum"];
    println!("\n`samples.invert`'s parameter `maximum`: {schema}");
    let mut step = invert
        .prepare("samples.invert", r#"{"maximum": 4095}"#)
        .map_err(Error::internal)?;
    let frame = Data::U16 {
        width: 4,
        height: 1,
        channels: 1,
        samples: vec![0, 1_000, 4_000, 4_095],
    };
    let inverted = step.run(&[frame]).map_err(Error::internal)?;
    println!("`samples.invert` on [0, 1000, 4000, 4095]: {inverted:?}");
    match invert.prepare("samples.invert", r#"{"maximm": 1}"#) {
        Ok(_) => return Err(Error::internal("a misspelt parameter was taken")),
        Err(why) => println!("a misspelt parameter: {why}"),
    }
    println!("\nThe process goes on.");
    Ok(())
}
