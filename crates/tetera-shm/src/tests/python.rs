//! Python for the tests and the examples that need it (`TETERA_PYTHON=1`): the SDK's own
//! environment, `python/tetera-ext`'s, run by uv from its lock file.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Whether `TETERA_PYTHON=1` asks for Python.
pub fn enabled() -> bool {
    std::env::var("TETERA_PYTHON").is_ok_and(|v| v == "1")
}

/// The SDK's folder.
pub fn sdk() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../python/tetera-ext")
}

/// Python, in the SDK's environment, its `tetera_ext` found, with `args`.
pub fn python<'a>(args: impl IntoIterator<Item = &'a str>) -> Command {
    let mut command = Command::new(std::env::var("TETERA_UV").unwrap_or_else(|_| "uv".into()));
    command
        .args(["run", "--quiet", "--locked", "--project"])
        .arg(sdk())
        .arg("python")
        .args(args)
        .env("PYTHONPATH", sdk().join("src"))
        .env("PYTHONDONTWRITEBYTECODE", "1");
    command
}

/// What `command` printed, trimmed: or why it failed, with what it said.
pub fn printed(command: &mut Command) -> Result<String, String> {
    let out = command
        .output()
        .map_err(|e| format!("uv didn't start: {e}"))?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    } else {
        Err(format!(
            "{}: {}",
            out.status,
            String::from_utf8_lossy(&out.stderr)
        ))
    }
}
