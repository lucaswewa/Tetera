//! Installed extensions (P2.01b, ADR-0025): packages installed in a scratch data root, each
//! change acted on at the next start, and each start's load plan.
//!
//! Run it with `cargo run --release -p tetera-ext --example installed`; `-- --smoke` runs it
//! the same, as it is brief.

use std::io::Cursor;
use std::path::Path;
use tetera_core::{Error, Result};
use tetera_ext::{Extensions, Outcome, Writer};

const MANIFEST: &str = r#"id = "org.example.ID"
name = "NAME"
publisher = "Example"
version = "VERSION"
license = "MIT"
description = "A sample."
extension-api = "^1"
kind = "rust"

[provides]
nodes = ["example.ID"]

[rust]
library = "lib/libID.so"
"#;

/// A package for extension `id` at `version`, with an x86-64 shared object's header for its
/// library.
fn package(id: &str, version: &str, readme: &str) -> Result<Vec<u8>> {
    let manifest = MANIFEST
        .replace("ID", id)
        .replace("NAME", id)
        .replace("VERSION", version);
    let mut library = vec![0_u8; 4_096];
    library[..4].copy_from_slice(b"\x7fELF");
    library[4] = 2;
    library[5] = 1;
    library[16] = 3;
    library[18] = 62;
    let mut writer = Writer::new();
    writer
        .file("manifest.toml", manifest.as_bytes())?
        .file(&format!("lib/lib{id}.so"), &library)?
        .file("README.md", readme.as_bytes())?;
    writer.finish()
}

/// A start: the extensions opened, and their load plan printed.
fn start(root: &Path, n: u32) -> Result<Extensions> {
    let extensions = Extensions::open(root)?;
    println!("Start {n}:");
    if extensions.plan().extensions.is_empty() {
        println!("  nothing installed");
    }
    for planned in &extensions.plan().extensions {
        let version = planned.state.as_ref().map_or("?", |s| s.version.as_str());
        println!("  {} {version}: {}", planned.id, planned.outcome.words());
    }
    Ok(extensions)
}

fn pending(extensions: &Extensions) -> Result<()> {
    for p in extensions.pending()? {
        let side = |s: &Option<(String, Outcome)>| match s {
            Some((version, outcome)) => format!("{version} {}", outcome.words()),
            None => "not there".into(),
        };
        println!(
            "    waits for the next start: {}: {} -> {}",
            p.id,
            side(&p.now),
            side(&p.next)
        );
    }
    Ok(())
}

fn main() -> Result<()> {
    let _smoke = std::env::args().any(|a| a == "--smoke");
    let data = std::env::temp_dir().join(format!("tetera-installed-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&data);
    let root = data.join("extensions");
    let result = run(&root);
    let _ = std::fs::remove_dir_all(&data);
    result
}

fn run(root: &Path) -> Result<()> {
    let extensions = start(root, 1)?;
    for (id, version) in [("invert", "1.0.0"), ("blur", "0.3.0")] {
        let done = extensions.install(Cursor::new(package(id, version, "# A sample\n")?))?;
        println!(
            "  installed {} {}, SHA-256 {}…",
            done.id,
            done.version,
            &done.sha256[..12]
        );
    }
    pending(&extensions)?;
    drop(extensions);

    let extensions = start(root, 2)?;
    let done = extensions.install(Cursor::new(package("invert", "1.1.0", "# Newer\n")?))?;
    println!("  installed {} {}", done.id, done.version);
    extensions.disable("org.example.blur")?;
    println!("  disabled org.example.blur");
    let again = extensions.install(Cursor::new(package("blur", "0.3.0", "# A sample\n")?))?;
    println!(
        "  the same package of blur again: {}",
        if again.changed {
            "changed"
        } else {
            "nothing changed"
        }
    );
    match extensions.install(Cursor::new(package("blur", "0.3.0", "# Rebuilt\n")?)) {
        Ok(_) => return Err(Error::internal("another package of blur 0.3.0 was taken")),
        Err(e) => println!("  another package of blur 0.3.0: refused, {}", e.message()),
    }
    pending(&extensions)?;
    drop(extensions);

    let extensions = start(root, 3)?;
    extensions.remove("org.example.invert")?;
    println!("  asked to remove org.example.invert");
    pending(&extensions)?;
    drop(extensions);

    let extensions = start(root, 4)?;
    drop(extensions);
    let extensions = start(root, 5)?;
    let left: Vec<_> = extensions
        .plan()
        .extensions
        .iter()
        .map(|p| p.id.clone())
        .collect();
    if left != ["org.example.blur"] {
        return Err(Error::internal(format!("left after the removal: {left:?}")));
    }
    Ok(())
}
