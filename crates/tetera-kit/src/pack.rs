//! An extension's package, made from its folder.
//!
//! A package is written only once it has been read back as an install reads it, so one that
//! wouldn't install isn't made.

use crate::at;
use serde_json::Value;
use std::ffi::OsString;
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use tetera_ext::worker::Python;
use tetera_ext::{Code, Manifest, Package, Writer};

/// The programs that build extensions.
#[derive(Debug, Clone)]
pub struct Tools {
    /// Cargo, for Rust.
    pub cargo: OsString,
    /// Where cargo builds: its own choice when there is none.
    pub target: Option<PathBuf>,
    /// uv, for Python: found as an install finds it when there is none.
    pub uv: Option<PathBuf>,
}

impl Default for Tools {
    /// The cargo that runs this, or the one on the path.
    fn default() -> Self {
        Self {
            cargo: std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()),
            target: None,
            uv: None,
        }
    }
}

/// A package that was made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Packed {
    /// Where it is.
    pub path: PathBuf,
    /// Its extension's ID.
    pub id: String,
    /// Its extension's version.
    pub version: String,
    /// Its SHA-256.
    pub sha256: String,
    /// Its size, bytes.
    pub bytes: u64,
    /// Its files, each with its size unpacked.
    pub files: Vec<(String, u64)>,
}

/// Packs the extension in `folder` into `<id>-<version>.tetx` in `into`, or in the folder's
/// `dist` when not given.
pub fn pack(folder: &Path, into: Option<&Path>, tools: &Tools) -> Result<Packed, String> {
    let manifest = folder.join("manifest.toml");
    let text = fs::read_to_string(&manifest).map_err(|e| at("reading", &manifest, e))?;
    let manifest = Manifest::parse(&text).map_err(|why| why.reason)?;
    let mut files = match &manifest.code {
        Code::Rust { library } => {
            let mut files = rust_files(folder)?;
            files.push((library.clone(), read(&tools.library(folder)?)?));
            files
        }
        Code::Python { .. } => {
            tools.check_lock(folder)?;
            let mut files = Vec::new();
            collect(folder, "", &mut files, &|name| {
                !matches!(name, "tests" | "dist") && !name.ends_with(".tetx")
            })?;
            files
        }
    };
    files.sort();
    let mut writer = Writer::new();
    for (name, bytes) in &files {
        writer.file(name, bytes).map_err(|e| e.to_string())?;
    }
    let bytes = writer.finish().map_err(|e| e.to_string())?;
    let package = Package::read(Cursor::new(&bytes))
        .map_err(|why| format!("its package wouldn't install: {}", why.reason))?;

    let into = into.map_or_else(|| folder.join("dist"), Path::to_owned);
    fs::create_dir_all(&into).map_err(|e| at("making the folder", &into, e))?;
    let path = into.join(format!("{}-{}.tetx", manifest.id, manifest.version));
    let partial = path.with_extension("tetx.part");
    fs::write(&partial, &bytes)
        .and_then(|()| fs::rename(&partial, &path))
        .map_err(|e| at("writing", &path, e))?;
    Ok(Packed {
        path,
        id: manifest.id,
        version: manifest.version.to_string(),
        sha256: package.sha256_hex(),
        bytes: bytes.len() as u64,
        files: files
            .into_iter()
            .map(|(name, bytes)| (name, bytes.len() as u64))
            .collect(),
    })
}

/// A package's files: each one's name, and its bytes.
type Files = Vec<(String, Vec<u8>)>;

/// What a Rust extension's package has beside its library: its manifest, its README and
/// licence, and its panels.
fn rust_files(folder: &Path) -> Result<Files, String> {
    let mut files = Vec::new();
    collect(folder, "", &mut files, &|name| {
        name == "manifest.toml"
            || name == "panels"
            || name.starts_with("README")
            || name.starts_with("LICENSE")
    })?;
    Ok(files)
}

/// Adds the files in `folder` to `files`, under `prefix`: of the folder itself, those that
/// `takes` takes. What is hidden, and what Python keeps for itself, is left out.
fn collect(
    folder: &Path,
    prefix: &str,
    files: &mut Files,
    takes: &dyn Fn(&str) -> bool,
) -> Result<(), String> {
    let failed = |e| at("reading", folder, e);
    for entry in fs::read_dir(folder).map_err(failed)? {
        let entry = entry.map_err(failed)?;
        let path = entry.path();
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            return Err(at("packing", &path, "its name isn't UTF-8"));
        };
        if name.starts_with('.') || name == "__pycache__" || !takes(name) {
            continue;
        }
        let name_in = format!("{prefix}{name}");
        let kind = entry.file_type().map_err(failed)?;
        if kind.is_dir() {
            collect(&path, &format!("{name_in}/"), files, &|_| true)?;
        } else if kind.is_file() {
            files.push((name_in, read(&path)?));
        } else {
            return Err(at("packing", &path, "it is a link, or not a file"));
        }
    }
    Ok(())
}

fn read(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|e| at("reading", path, e))
}

impl Tools {
    /// The library of the Rust extension in `folder`, built in release. One whose panics don't
    /// unwind is refused, as Tetera couldn't catch them.
    pub(crate) fn library(&self, folder: &Path) -> Result<PathBuf, String> {
        let cfg = self.cargo(
            folder,
            &["rustc", "--release", "--lib", "--quiet"],
            &["--print", "cfg"],
        )?;
        if !cfg.lines().any(|l| l == "panic=\"unwind\"") {
            return Err(
                "its panics don't unwind, so one would end Tetera: in Cargo.toml, \
                 `[profile.release]` needs `panic = \"unwind\"`"
                    .into(),
            );
        }
        let built = [
            "build",
            "--release",
            "--message-format=json-render-diagnostics",
        ];
        let built = self.cargo(folder, &built, &[])?;
        let manifest = folder.join("Cargo.toml");
        let manifest = manifest
            .canonicalize()
            .map_err(|e| at("finding", &manifest, e))?;
        built
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .filter(|m| m["reason"] == "compiler-artifact")
            .filter(|m| m["manifest_path"].as_str().map(Path::new) == Some(&*manifest))
            .flat_map(|m| m["filenames"].as_array().cloned().unwrap_or_default())
            .filter_map(|file| file.as_str().map(PathBuf::from))
            .find(|file| file.extension().is_some_and(|e| e == "so"))
            .ok_or_else(|| {
                "it builds no library that Tetera can load: in Cargo.toml, `[lib]` needs \
                 `crate-type = [\"cdylib\"]`"
                    .into()
            })
    }

    /// What cargo prints, run in `folder` with `args`, and with `after` for the compiler. Its
    /// messages go to the terminal.
    fn cargo(&self, folder: &Path, args: &[&str], after: &[&str]) -> Result<String, String> {
        let mut command = Command::new(&self.cargo);
        command.args(args).current_dir(folder).stdin(Stdio::null());
        command.stderr(Stdio::inherit());
        if !after.is_empty() {
            command.arg("--").args(after);
        }
        if let Some(target) = &self.target {
            command.env("CARGO_TARGET_DIR", target);
        }
        let out = command
            .output()
            .map_err(|e| format!("cargo doesn't start: {e}"))?;
        if !out.status.success() {
            return Err("cargo can't build it: its messages say why".into());
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    /// Refuses the Python extension in `folder` if its lock file isn't its `pyproject.toml`'s.
    fn check_lock(&self, folder: &Path) -> Result<(), String> {
        let uv = Python {
            uv: self.uv.clone(),
            ..Python::default()
        };
        let out = Command::new(uv.find_uv()?)
            .args(["lock", "--check"])
            .current_dir(folder)
            .env_remove("VIRTUAL_ENV")
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("uv, which packs a Python extension, doesn't start: {e}"))?;
        if out.status.success() {
            return Ok(());
        }
        Err(format!(
            "its uv.lock isn't what its pyproject.toml asks for: run `uv lock` in its folder. \
             uv says: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}
