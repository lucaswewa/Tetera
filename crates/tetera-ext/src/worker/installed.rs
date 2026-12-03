//! An installed Python extension: what its install adds to the package, in its `.tetera`
//! folder, and what a start reads there without running Python (P2.04d).

use super::environment::{FOLDER, Python, interpreter};
use super::process::{Launch, check};
use super::sdk;
use crate::manifest::{Code, Manifest, Permission};
use std::path::Path;
use tetera_core::{Error, Result};
use tetera_ext_sdk::Description;

/// Its nodes and workflows, as its worker described them when it was installed.
const NODES: &str = "nodes.json";

/// The SDK written out for the workers, in the extensions' folder.
const SDK: &str = ".sdk";

/// A Python extension that a start found installed.
#[derive(Debug, Clone)]
pub struct PythonExtension {
    /// Its manifest.
    pub manifest: Manifest,
    /// Its nodes and workflows, as it described them when it was installed.
    pub description: Description,
    /// How to start its worker.
    pub launch: Launch,
}

impl PythonExtension {
    /// Whether its manifest names the `instrument` permission.
    pub fn instrument(&self) -> bool {
        self.manifest.permissions.contains(&Permission::Instrument)
    }
}

/// Writes the SDK out for the workers of the extensions in `root`.
pub(crate) fn write_sdk(root: &Path) -> std::result::Result<(), String> {
    sdk::write(&root.join(SDK)).map_err(|e| format!("the SDK can't be written out: {e}"))
}

/// How to start the worker of the package in `folder`, of the extensions in `root`.
fn launch(root: &Path, folder: &Path, manifest: &Manifest, entry: &str) -> Launch {
    Launch {
        id: manifest.id.clone(),
        python: interpreter(folder),
        folder: folder.to_owned(),
        entry: entry.to_owned(),
        sdk: root.join(SDK),
        log: folder.join(FOLDER).join("worker.log"),
    }
}

/// Makes the package unpacked in `folder` ready to run, if it is Python's: its environment, and
/// its nodes described once, checked and kept.
pub(crate) fn prepare(
    python: &Python,
    root: &Path,
    folder: &Path,
    manifest: &Manifest,
) -> Result<()> {
    let Code::Python {
        requires_python,
        entry,
    } = &manifest.code
    else {
        return Ok(());
    };
    let refused = |why: String| {
        let (id, version) = (&manifest.id, &manifest.version);
        Error::invalid_argument(format!("{id} {version} can't be installed: {why}"))
    };
    if folder.join(FOLDER).exists() {
        let why = format!("its package has a `{FOLDER}`, which is Tetera's own folder");
        return Err(refused(why));
    }
    let uv = python.find_uv().map_err(Error::internal)?;
    python
        .make(&uv, folder, requires_python)
        .map_err(&refused)?;
    write_sdk(root).map_err(Error::internal)?;
    let mut worker = launch(root, folder, manifest, entry)
        .start(python.start_limit)
        .map_err(&refused)?;
    let description = worker.describe(manifest).map_err(&refused)?;
    let json = serde_json::to_vec_pretty(&description)
        .map_err(|e| Error::internal(format!("its nodes can't be kept: {e}")))?;
    std::fs::write(folder.join(FOLDER).join(NODES), json)
        .map_err(|e| Error::internal(format!("its nodes can't be kept: {e}")))
}

/// The Python extension installed in `folder`, of the extensions in `root`, with module
/// `entry`: or why it can't be run.
pub(crate) fn read(
    root: &Path,
    folder: &Path,
    manifest: &Manifest,
    entry: &str,
) -> std::result::Result<PythonExtension, String> {
    let again = "install it again, with another version";
    let launch = launch(root, folder, manifest, entry);
    if !launch.python.exists() {
        return Err(format!("its environment is missing: {again}"));
    }
    let json = std::fs::read(folder.join(FOLDER).join(NODES))
        .map_err(|e| format!("its nodes can't be read: {e}: {again}"))?;
    let description: Description = serde_json::from_slice(&json)
        .map_err(|e| format!("its nodes can't be read: {e}: {again}"))?;
    check(&description, manifest)?;
    Ok(PythonExtension {
        manifest: manifest.clone(),
        description,
        launch,
    })
}
