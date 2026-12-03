//! The extension kit (P2.08a): a new extension of each language, made from its template,
//! tested and packed; a package that wouldn't install, refused; then every sample, packed.
//!
//! Run it with `cargo run --release -p tetera-kit --example kit`. Python's are left out unless
//! `-- --python` or `TETERA_PYTHON=1` asks for them, as they need uv. `-- --smoke` does the
//! same.

use std::path::{Path, PathBuf};
use std::process::Command;
use tetera_kit::{Language, Tools, create, pack, tetera};

type Fallible<T> = Result<T, Box<dyn std::error::Error>>;

fn main() -> Fallible<()> {
    let has = |name: &str| std::env::args().any(|a| a == name);
    let python = has("--python") || std::env::var("TETERA_PYTHON").is_ok_and(|v| v == "1");
    // A folder that is kept, so that the libraries are built once.
    let root = tetera().join("target/kit");
    let tools = Tools {
        target: Some(root.join("build")),
        ..Tools::default()
    };
    let new = root.join("new");
    let packages = root.join("packages");
    for folder in [&new, &packages] {
        let _ = std::fs::remove_dir_all(folder);
        std::fs::create_dir_all(folder)?;
    }

    let mut test = Command::new(&tools.cargo);
    test.args(["test", "--offline", "--quiet"])
        .env("CARGO_TARGET_DIR", root.join("build"));
    let folder = made(Language::Rust, "org.example.mine", &new, test)?;
    packed(&folder, &packages, &tools)?;
    if python {
        let mut test = Command::new(tetera_ext::worker::Python::default().find_uv()?);
        test.args(["run", "--locked", "pytest", "--quiet"]);
        let folder = made(Language::Python, "org.example.my-other", &new, test)?;
        packed(&folder, &packages, &tools)?;
    }

    let manifest = folder.join("manifest.toml");
    let text = std::fs::read_to_string(&manifest)?;
    let wrong = text.replace("nodes = [", "panels = [\"mine.panel\"]\nnodes = [");
    std::fs::write(&manifest, wrong)?;
    match pack(&folder, Some(&packages), &tools) {
        Ok(_) => return Err("a package without its panel was made".into()),
        Err(why) => println!("A package without its panel: {why}"),
    }

    let samples = tetera().join("extensions/samples");
    let mut folders = folders(&samples.join("rust"))?;
    if python {
        folders.extend(self::folders(&samples.join("python"))?);
    }
    println!("The samples:");
    for folder in &folders {
        packed(folder, &packages, &tools)?;
    }
    if has("--smoke") {
        println!("smoke: ok");
    }
    Ok(())
}

/// Makes extension `id` in `into`, and runs its tests with `test`: its folder.
fn made(language: Language, id: &str, into: &Path, mut test: Command) -> Fallible<PathBuf> {
    let folder = create(language, id, into)?;
    println!("Made {id}, in {language:?}: {}", folder.display());
    let out = test.current_dir(&folder).output()?;
    if !out.status.success() {
        return Err(format!("its tests fail: {out:?}").into());
    }
    println!("  its own tests pass");
    Ok(folder)
}

fn packed(folder: &Path, into: &Path, tools: &Tools) -> Fallible<()> {
    let packed =
        pack(folder, Some(into), tools).map_err(|why| format!("{}: {why}", folder.display()))?;
    println!(
        "  packed {} {}: {} files, {} bytes",
        packed.id,
        packed.version,
        packed.files.len(),
        packed.bytes
    );
    Ok(())
}

/// The folders in `folder`, by name.
fn folders(folder: &Path) -> Fallible<Vec<PathBuf>> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(folder)? {
        let path = entry?.path();
        if path.join("manifest.toml").is_file() {
            found.push(path);
        }
    }
    found.sort();
    Ok(found)
}
