//! A new extension, from a template.
//!
//! It needs no network: the lock files that come with it are made from Tetera's own, so its
//! libraries are the versions that Tetera has.

use crate::{at, tetera};
use std::fs;
use std::path::{Path, PathBuf};
use tetera_ext::Manifest;

/// What an extension is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Language {
    /// Rust.
    Rust,
    /// Python.
    Python,
}

/// A template's files: each one's path, and its text. The names in braces are filled in, the
/// paths' too.
type Files = &'static [(&'static str, &'static str)];

const RUST: Files = &[
    (
        "manifest.toml",
        include_str!("../templates/rust/manifest.toml"),
    ),
    (
        "Cargo.toml",
        include_str!("../templates/rust/Cargo.toml.in"),
    ),
    // Cargo takes from it what it needs, and drops the rest.
    ("Cargo.lock", include_str!("../../../Cargo.lock")),
    (
        "rust-toolchain.toml",
        include_str!("../../../rust-toolchain.toml"),
    ),
    ("README.md", include_str!("../templates/rust/README.md")),
    ("src/lib.rs", include_str!("../templates/rust/src/lib.rs")),
    (
        "src/tests.rs",
        include_str!("../templates/rust/src/tests.rs"),
    ),
    (".gitignore", "/dist\n/target\n"),
];

const PYTHON: Files = &[
    (
        "manifest.toml",
        include_str!("../templates/python/manifest.toml"),
    ),
    (
        "pyproject.toml",
        include_str!("../templates/python/pyproject.toml.in"),
    ),
    ("uv.lock", SDK_LOCK),
    ("README.md", include_str!("../templates/python/README.md")),
    ("{module}.py", include_str!("../templates/python/node.py")),
    (
        "tests/test_{module}.py",
        include_str!("../templates/python/test_node.py"),
    ),
    (".gitignore", "/.venv\n/dist\n__pycache__\n"),
];

/// The Python SDK's lock file. The template needs the same libraries.
const SDK_LOCK: &str = include_str!("../../../python/tetera-ext/uv.lock");

/// Makes extension `id` in a new folder of `into`, named after the id's last part: the folder.
/// What isn't an extension's id is refused, as is a folder that is there; then nothing is
/// written.
pub fn create(language: Language, id: &str, into: &Path) -> Result<PathBuf, String> {
    let last = id.rsplit('.').next().unwrap_or_default();
    let before = id.rsplit('.').nth(1).unwrap_or_default();
    let word = last.replace('-', "_");
    let folder = into.join(format!("ext-{last}"));
    let names = [
        ("{id}", id.to_owned()),
        ("{crate}", format!("ext-{last}")),
        ("{module}", format!("ext_{word}")),
        ("{node}", format!("{word}.gain")),
        ("{name}", title(last)),
        ("{publisher}", title(before)),
        ("{tetera}", tetera().display().to_string()),
        ("{folder}", folder.display().to_string()),
        ("{newest}", newest().to_owned()),
    ];
    let fill = |text: &str| {
        let each = |text: String, (name, value): &(&str, String)| text.replace(name, value);
        names.iter().fold(text.to_owned(), each)
    };
    let template = match language {
        Language::Rust => RUST,
        Language::Python => PYTHON,
    };
    let files: Vec<(String, String)> = template
        .iter()
        .map(|&(path, text)| match path {
            // The SDK's own package is the extension's.
            "uv.lock" => {
                let name = format!("\"ext-{last}\"");
                (path.to_owned(), text.replace("\"tetera-ext\"", &name))
            }
            _ => (fill(path), fill(text)),
        })
        .collect();
    // The manifest's own checks say whether the id is one.
    Manifest::parse(&files[0].1).map_err(|why| why.reason)?;

    fs::create_dir(&folder).map_err(|e| at("making the folder", &folder, e))?;
    for (path, text) in &files {
        let path = folder.join(path);
        let made = match path.parent() {
            Some(parent) => fs::create_dir_all(parent),
            None => Ok(()),
        };
        if let Err(e) = made.and_then(|()| fs::write(&path, text)) {
            let _ = fs::remove_dir_all(&folder);
            return Err(at("writing", &path, e));
        }
    }
    Ok(folder)
}

/// `word` as a title: `spiral-scan` is `Spiral scan`.
fn title(word: &str) -> String {
    let word = word.replace('-', " ");
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => word,
    }
}

/// The newest that a library may be, as the SDK's lock file has it.
fn newest() -> &'static str {
    let line = SDK_LOCK.lines().find(|l| l.starts_with("exclude-newer"));
    line.and_then(|l| l.split('"').nth(1)).unwrap_or_default()
}
