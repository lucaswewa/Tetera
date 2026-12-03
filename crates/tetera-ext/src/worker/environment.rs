//! A Python extension's environment: its own Python and libraries, made by uv from the
//! package's lock file when it is installed (P2.04d, ADR-0028).

use super::process::with_tail;
use serde::{Deserialize, Serialize};
use std::ffi::{OsStr, OsString};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// Tetera's own folder in an installed Python extension's.
pub const FOLDER: &str = ".tetera";

/// How the server makes environments and starts workers.
#[derive(Debug, Clone)]
pub struct Python {
    /// Where uv is. If not given, it is looked for.
    pub uv: Option<PathBuf>,
    /// A folder of wheels to install from, instead of the network.
    pub wheelhouse: Option<PathBuf>,
    /// How long making an environment may take.
    pub install_limit: Duration,
    /// How long a worker may take to start.
    pub start_limit: Duration,
    /// How long a call may take, unless its node has a limit of its own.
    pub call_limit: Duration,
    /// How long a worker is kept that nobody calls.
    pub idle_limit: Duration,
}

impl Default for Python {
    fn default() -> Self {
        Self {
            uv: None,
            wheelhouse: None,
            install_limit: Duration::from_secs(600),
            start_limit: Duration::from_secs(120),
            call_limit: Duration::from_secs(120),
            idle_limit: Duration::from_secs(300),
        }
    }
}

/// The same as a configuration file says it, its times in seconds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PythonOptions {
    /// Where uv is. If not given, it is looked for.
    pub uv: Option<PathBuf>,
    /// A folder of wheels to install from, instead of the network.
    pub wheelhouse: Option<PathBuf>,
    /// How long an install may take to make an environment.
    pub install_s: f64,
    /// How long a worker may take to start.
    pub start_s: f64,
    /// How long a call may take, unless its node has a limit of its own.
    pub call_s: f64,
    /// How long a worker is kept that nobody calls.
    pub idle_s: f64,
}

impl Default for PythonOptions {
    fn default() -> Self {
        let python = Python::default();
        Self {
            uv: None,
            wheelhouse: None,
            install_s: python.install_limit.as_secs_f64(),
            start_s: python.start_limit.as_secs_f64(),
            call_s: python.call_limit.as_secs_f64(),
            idle_s: python.idle_limit.as_secs_f64(),
        }
    }
}

impl PythonOptions {
    /// What they say: or which of their times isn't one.
    pub fn python(&self) -> Result<Python, String> {
        let limit = |name: &str, s: f64| {
            Duration::try_from_secs_f64(s)
                .ok()
                .filter(|limit| !limit.is_zero())
                .ok_or_else(|| format!("`{name}` is a time in seconds above 0, not {s}"))
        };
        Ok(Python {
            uv: self.uv.clone(),
            wheelhouse: self.wheelhouse.clone(),
            install_limit: limit("install_s", self.install_s)?,
            start_limit: limit("start_s", self.start_s)?,
            call_limit: limit("call_s", self.call_s)?,
            idle_limit: limit("idle_s", self.idle_s)?,
        })
    }
}

impl Python {
    /// uv: the one given, the one `TETERA_UV` names, or the one on the path or in
    /// `~/.local/bin`.
    pub fn find_uv(&self) -> Result<PathBuf, String> {
        find(
            self.uv.as_deref(),
            std::env::var_os("TETERA_UV").as_deref(),
            std::env::var_os("PATH").as_deref(),
            std::env::var_os("HOME").as_deref(),
        )
    }

    /// Makes the environment of the package in `folder`, with a Python that `requires` allows
    /// and exactly what its `uv.lock` says.
    pub fn make(&self, uv: &Path, folder: &Path, requires: &str) -> Result<(), String> {
        let ours = folder.join(FOLDER);
        std::fs::create_dir_all(&ours).map_err(|e| format!("{FOLDER} can't be made: {e}"))?;
        let until = Instant::now() + self.install_limit;
        let log = ours.join("install.log");
        // uv's own program, in the package's folder, with nothing of the user's settings.
        let command = |args: &[&OsStr]| {
            let mut command = Command::new(uv);
            command
                .args(args)
                .args(["--no-config", "--no-progress"])
                .current_dir(folder)
                .env("UV_PROJECT_ENVIRONMENT", venv(folder))
                .env_remove("VIRTUAL_ENV")
                .env_remove("PYTHONPATH")
                .env_remove("PYTHONHOME");
            command
        };
        let run = |args: &[&OsStr]| finished(command(args), &log, until);
        let requires = OsStr::new(requires);
        let own = ["--frozen", "--no-dev"].map(OsStr::new);
        let Some(wheelhouse) = &self.wheelhouse else {
            let sync = ["sync", "--no-install-project", "--python"].map(OsStr::new);
            return run(&[&sync[..], &[requires], &own[..]].concat());
        };
        let venv = venv(folder);
        let wanted = ours.join("requirements.txt");
        let args = ["venv", "--offline", "--python"].map(OsStr::new);
        run(&[&args[..], &[requires, venv.as_os_str()]].concat())?;
        let args = ["export", "--offline", "--no-emit-project", "--output-file"].map(OsStr::new);
        run(&[&args[..], &[wanted.as_os_str()], &own[..]].concat())?;
        let python = interpreter(folder);
        let args = ["pip", "install", "--no-index", "--require-hashes"].map(OsStr::new);
        let from = [
            OsStr::new("--python"),
            python.as_os_str(),
            OsStr::new("--find-links"),
            wheelhouse.as_os_str(),
            OsStr::new("--requirements"),
            wanted.as_os_str(),
        ];
        run(&[&args[..], &from[..]].concat())
    }
}

/// The environment of the package in `folder`.
fn venv(folder: &Path) -> PathBuf {
    folder.join(FOLDER).join("venv")
}

/// Its Python.
pub(crate) fn interpreter(folder: &Path) -> PathBuf {
    venv(folder).join("bin/python")
}

/// uv: `given`; or as `named`, the `TETERA_UV` variable; or on `path`, or in `home`.
pub(crate) fn find(
    given: Option<&Path>,
    named: Option<&OsStr>,
    path: Option<&OsStr>,
    home: Option<&OsStr>,
) -> Result<PathBuf, String> {
    let there = |uv: PathBuf, whose: &str| {
        if uv.is_file() {
            Ok(uv)
        } else {
            Err(format!("uv isn't where {whose} says: {}", uv.display()))
        }
    };
    if let Some(uv) = given {
        return there(uv.to_owned(), "the configuration");
    }
    if let Some(uv) = named {
        return there(uv.into(), "TETERA_UV");
    }
    let path: OsString = path.unwrap_or_default().to_owned();
    std::env::split_paths(&path)
        .chain(home.map(|home| Path::new(home).join(".local/bin")))
        .map(|folder| folder.join("uv"))
        .find(|uv| uv.is_file())
        .ok_or_else(|| {
            "uv isn't found, and Python extensions need it: install uv, or say where it is".into()
        })
}

/// Runs `command` to its end, what it says added to `log`. It is stopped at `until`.
fn finished(mut command: Command, log: &Path, until: Instant) -> Result<(), String> {
    let out = File::options()
        .create(true)
        .append(true)
        .open(log)
        .and_then(|f| Ok((f.try_clone()?, f)));
    let (out, err) = out.map_err(|e| format!("{} can't be made: {e}", log.display()))?;
    let mut child = command
        .stdin(Stdio::null())
        .stdout(out)
        .stderr(err)
        .spawn()
        .map_err(|e| format!("uv didn't start: {e}"))?;
    loop {
        match child.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(_)) => return Err(with_tail(log, "its environment can't be made")),
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(20)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(with_tail(log, "making its environment took too long"));
            }
            Err(e) => return Err(format!("uv can't be waited for: {e}")),
        }
    }
}
