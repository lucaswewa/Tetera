//! Installed extensions, in the data root's `extensions/` (ADR-0025). Each change is acted on
//! at the next start (Q55), and each start makes the load plan.
//!
//! On disk:
//!
//! - **`extensions/.incoming/`:** packages arriving (P2.01c), emptied at each start;
//! - **`extensions/<id>/state.json`:** the version installed, its package's SHA-256, whether
//!   it is enabled, and whether its removal is asked. It is written beside itself, then
//!   renamed over itself, so it is never read half-written;
//! - **`extensions/<id>/<version>/`:** the package, unpacked into a fresh folder, then renamed
//!   into place. A Python extension's has a `.tetera` folder too: its environment, and its
//!   nodes (P2.04d);
//! - **`extensions/.sdk/`:** the Python SDK, written out for the workers.
//!
//! **A start** carries out the removals asked, clears whatever a failure or a crash left (a
//! folder half-unpacked, an older version, a state half-written), and reads each extension's
//! manifest again, so that one this Tetera can no longer take is refused before it is loaded.

use crate::manifest::{Manifest, check_id};
use crate::package::Package;
use crate::panels::{self, Panel};
use crate::worker::{self, Python, Supervised, WorkerState};
use crate::workflows::ExtensionWorkflow;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use tetera_core::{Error, Result};

/// The extensions' folder, in the data root.
pub const FOLDER: &str = "extensions";

/// Packages arriving, in the extensions' folder.
pub const INCOMING: &str = ".incoming";

/// An extension's state, in its folder.
pub const STATE: &str = "state.json";

/// Where a state is written before it is renamed over the last.
const STATE_NEW: &str = "state.json.new";

/// A package being unpacked, in its extension's folder.
const PARTIAL: &str = ".partial";

/// An extension's state, as `state.json` keeps it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct State {
    /// The version installed: the folder a start loads.
    pub version: String,
    /// The SHA-256 of the package it came from, in hex.
    pub sha256: String,
    /// Whether a start loads it.
    pub enabled: bool,
    /// Whether the next start removes it.
    pub remove: bool,
}

/// What a start does with an extension.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// It loads.
    Load,
    /// It is disabled.
    Disabled,
    /// Its removal was asked: the start removes it.
    Removed,
    /// It can't load, and why.
    Failed(String),
}

impl Outcome {
    /// In words.
    pub fn words(&self) -> String {
        match self {
            Outcome::Load => "loads".into(),
            Outcome::Disabled => "disabled".into(),
            Outcome::Removed => "removed".into(),
            Outcome::Failed(why) => format!("fails: {why}"),
        }
    }
}

/// An extension in a load plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planned {
    /// Its id.
    pub id: String,
    /// Its state, unless it can't be read.
    pub state: Option<State>,
    /// Its manifest, as unpacked, if it could be read.
    pub manifest: Option<Manifest>,
    /// Its panels, if its manifest and each of them could be read (P2.07b).
    pub panels: Vec<Panel>,
    /// What the start does with it.
    pub outcome: Outcome,
}

/// A start's load plan: each extension, by its id, and what the start does with it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    /// The extensions, by id.
    pub extensions: Vec<Planned>,
}

impl Plan {
    /// The extensions it loads.
    pub fn loading(&self) -> impl Iterator<Item = &Planned> {
        self.extensions
            .iter()
            .filter(|p| p.outcome == Outcome::Load)
    }

    /// The extension `id`.
    pub fn get(&self, id: &str) -> Option<&Planned> {
        self.extensions.iter().find(|p| p.id == id)
    }
}

/// An extension whose next start differs from this one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pending {
    /// Its id.
    pub id: String,
    /// What this start did: its version and outcome, or none if it wasn't installed.
    pub now: Side,
    /// What the next start will do, or none if it will be gone.
    pub next: Side,
}

/// A start's version and outcome for an extension, or none if it isn't there.
pub type Side = Option<(String, Outcome)>;

/// What installing a package did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Install {
    /// The extension's id.
    pub id: String,
    /// The version installed.
    pub version: String,
    /// The package's SHA-256, in hex.
    pub sha256: String,
    /// False if the same package was installed already.
    pub changed: bool,
}

/// The installed extensions.
pub struct Extensions {
    root: PathBuf,
    pub(crate) plan: Plan,
    pub(crate) loaded: Vec<crate::loader::Loaded>,
    pub(crate) gpu: crate::gpu::Lent,
    pub(crate) python: Vec<Arc<Supervised>>,
    pub(crate) workflows: Vec<ExtensionWorkflow>,
    pub(crate) making: Python,
    changing: Mutex<()>,
    fail_at: Mutex<Option<String>>,
}

impl std::fmt::Debug for Extensions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Extensions")
            .field("root", &self.root)
            .finish_non_exhaustive()
    }
}

fn failed(path: &Path, what: &str, e: std::io::Error) -> Error {
    Error::internal(format!("{} can't be {what}: {e}", path.display()))
}

impl Extensions {
    /// A start: the extensions in `root`, the data root's `extensions/`, made if missing. The
    /// incoming folder is emptied, the removals asked are carried out, what a failure or a crash
    /// left is cleared, and the load plan made.
    pub fn open(root: &Path) -> Result<Self> {
        fs::create_dir_all(root).map_err(|e| failed(root, "made", e))?;
        let incoming = root.join(INCOMING);
        if incoming.exists() {
            fs::remove_dir_all(&incoming).map_err(|e| failed(&incoming, "emptied", e))?;
        }
        fs::create_dir(&incoming).map_err(|e| failed(&incoming, "made", e))?;
        // Shared memory that a killed server, or anything else of Tetera's, left.
        let cleared = tetera_shm::clear_dead();
        tracing::debug!("{cleared} pieces of shared memory left by ended processes cleared");
        let plan = plan(root, true)?;
        for planned in &plan.extensions {
            match &planned.outcome {
                Outcome::Load => {
                    tracing::info!("extension {} {}: loads", planned.id, version_of(planned))
                }
                other => tracing::warn!(
                    "extension {} {}: {}",
                    planned.id,
                    version_of(planned),
                    other.words()
                ),
            }
        }
        Ok(Self {
            root: root.to_owned(),
            plan,
            loaded: Vec::new(),
            gpu: Err("the server lent none".into()),
            python: Vec::new(),
            workflows: Vec::new(),
            making: Python::default(),
            changing: Mutex::new(()),
            fail_at: Mutex::new(None),
        })
    }

    /// The folder they are in.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Sets how environments are made and workers started, from now on.
    pub fn set_python(&mut self, making: Python) {
        self.making = making;
    }

    /// The Python extensions found at this start, each with its worker, started when it is
    /// first needed.
    pub fn python(&self) -> &[Arc<Supervised>] {
        &self.python
    }

    /// How each one's worker is.
    pub fn workers(&self) -> Vec<WorkerState> {
        self.python.iter().map(|p| p.state()).collect()
    }

    /// Stops every worker for good, as the server stops.
    pub fn stop_workers(&self) {
        for python in &self.python {
            python.stop();
        }
    }

    /// The folder packages arrive in, emptied at each start.
    pub fn incoming(&self) -> PathBuf {
        self.root.join(INCOMING)
    }

    /// This start's load plan.
    pub fn plan(&self) -> &Plan {
        &self.plan
    }

    /// The panels of the extensions that this start loaded (P2.07b), each with its extension.
    pub fn panels(&self) -> impl Iterator<Item = (&Manifest, &Panel)> {
        self.plan.loading().flat_map(|p| {
            let manifest = p.manifest.iter();
            manifest.flat_map(|m| p.panels.iter().map(move |panel| (m, panel)))
        })
    }

    /// The file at `path` in extension `id`, the picture of one of its panels.
    pub fn picture(&self, id: &str, path: &str) -> Result<PathBuf> {
        self.panels()
            .find(|(m, panel)| m.id == id && panel.icon.as_deref() == Some(path))
            .map(|(m, _)| self.root.join(id).join(m.version.to_string()).join(path))
            .ok_or_else(|| Error::not_found(format!("no panel of `{id}` has a picture `{path}`")))
    }

    /// The load plan the next start will make, as things stand: nothing is changed.
    pub fn next(&self) -> Result<Plan> {
        plan(&self.root, false)
    }

    /// The extensions whose next start differs from this one's.
    pub fn pending(&self) -> Result<Vec<Pending>> {
        let next = self.next()?;
        let key = |p: &Planned| (version_of(p), p.outcome.clone());
        let mut ids: BTreeMap<&str, (Side, Side)> = BTreeMap::new();
        for p in &self.plan.extensions {
            // A removal this start carried out is done, not pending.
            if p.outcome != Outcome::Removed {
                ids.entry(&p.id).or_default().0 = Some(key(p));
            }
        }
        for p in &next.extensions {
            ids.entry(&p.id).or_default().1 = Some(key(p));
        }
        Ok(ids
            .into_iter()
            .filter(|(_, (now, next))| now != next)
            .map(|(id, (now, next))| Pending {
                id: id.to_owned(),
                now,
                next,
            })
            .collect())
    }

    /// Installs a package, read from `source`: checked (ADR-0025), then unpacked into a fresh
    /// folder of its version, and its state written. A Python extension's environment is made,
    /// and its nodes described and kept. A new extension is enabled; a new version
    /// of one installed keeps its being enabled or not, and withdraws a removal asked. The same
    /// package again changes nothing; the same id and version from another package is refused.
    /// Each takes effect at the next start.
    pub fn install<R: Read + Seek>(&self, mut source: R) -> Result<Install> {
        let package = Package::read(&mut source)?;
        let _changing = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        let manifest = package.manifest();
        let id = manifest.id.clone();
        let version = manifest.version.to_string();
        let sha256 = package.sha256_hex();
        let folder = self.root.join(&id);
        let was = read_state(&folder)?;
        if let Some(was) = &was
            && was.version == version
        {
            if was.sha256 == sha256 {
                return Ok(Install {
                    id,
                    version,
                    sha256,
                    changed: false,
                });
            }
            return Err(Error::invalid_argument(format!(
                "{id} {version} is installed from another package; give this one another version"
            )));
        }
        let target = folder.join(&version);
        if target.exists() {
            return Err(Error::busy(format!(
                "{id} {version} was installed before, and its folder is kept until the next start"
            )));
        }
        let partial = folder.join(PARTIAL);
        if partial.exists() {
            fs::remove_dir_all(&partial).map_err(|e| failed(&partial, "removed", e))?;
        }
        fs::create_dir_all(&folder).map_err(|e| failed(&folder, "made", e))?;
        let unpacked = package
            .unpack_with(&mut source, &partial, &mut |entry| {
                self.fault(&format!("unpack {}", entry.name))
            })
            .and_then(|()| worker::prepare(&self.making, &self.root, &partial, manifest))
            .and_then(|()| self.fault("rename"))
            .and_then(|()| {
                fs::rename(&partial, &target).map_err(|e| failed(&target, "renamed into place", e))
            });
        if let Err(e) = unpacked {
            let _ = fs::remove_dir_all(&partial);
            if was.is_none() {
                let _ = fs::remove_dir(&folder);
            }
            return Err(e);
        }
        let state = State {
            version: version.clone(),
            sha256: sha256.clone(),
            enabled: was.as_ref().is_none_or(|w| w.enabled),
            remove: false,
        };
        if let Err(e) = self.write_state(&folder, &state) {
            let _ = fs::remove_dir_all(&target);
            if was.is_none() {
                let _ = fs::remove_dir_all(&folder);
            }
            return Err(e);
        }
        tracing::info!("extension {id} {version} installed, for the next start");
        Ok(Install {
            id,
            version,
            sha256,
            changed: true,
        })
    }

    /// Enables extension `id` from the next start, and withdraws a removal asked.
    pub fn enable(&self, id: &str) -> Result<State> {
        self.change(id, |s| {
            s.enabled = true;
            s.remove = false;
        })
    }

    /// Disables extension `id` from the next start.
    pub fn disable(&self, id: &str) -> Result<State> {
        self.change(id, |s| s.enabled = false)
    }

    /// Asks the next start to remove extension `id`. An extension whose state can't be read can
    /// be removed too.
    pub fn remove(&self, id: &str) -> Result<State> {
        let _changing = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        let folder = self.folder(id)?;
        let state = match read_state(&folder) {
            Ok(Some(state)) => State {
                remove: true,
                ..state
            },
            Ok(None) => return Err(not_installed(id)),
            Err(_) => State {
                version: String::new(),
                sha256: String::new(),
                enabled: false,
                remove: true,
            },
        };
        self.write_state(&folder, &state)?;
        Ok(state)
    }

    fn change(&self, id: &str, how: impl FnOnce(&mut State)) -> Result<State> {
        let _changing = self.changing.lock().unwrap_or_else(PoisonError::into_inner);
        let folder = self.folder(id)?;
        let mut state = read_state(&folder)?.ok_or_else(|| not_installed(id))?;
        how(&mut state);
        self.write_state(&folder, &state)?;
        Ok(state)
    }

    fn folder(&self, id: &str) -> Result<PathBuf> {
        check_id(id).map_err(|_| not_installed(id))?;
        Ok(self.root.join(id))
    }

    /// Writes a state beside the last, then renames it over it.
    fn write_state(&self, folder: &Path, state: &State) -> Result<()> {
        let bytes = serde_json::to_vec_pretty(state)
            .map_err(|e| Error::internal(format!("a state won't serialise: {e}")))?;
        let new = folder.join(STATE_NEW);
        let mut file = fs::File::create(&new).map_err(|e| failed(&new, "written", e))?;
        if let Err(e) = self.fault("state") {
            // Torn: half of it written, as a crash or a full disk might leave it.
            let _ = file.write_all(&bytes[..bytes.len() / 2]);
            return Err(e);
        }
        file.write_all(&bytes)
            .and_then(|()| file.sync_all())
            .map_err(|e| failed(&new, "written", e))?;
        let path = folder.join(STATE);
        fs::rename(&new, &path).map_err(|e| failed(&path, "renamed into place", e))
    }

    /// Makes the step `step` fail, for the tests; `None` for none.
    #[cfg(test)]
    pub(crate) fn fail_at(&self, step: Option<&str>) {
        *self.fail_at.lock().unwrap_or_else(PoisonError::into_inner) = step.map(str::to_owned);
    }

    fn fault(&self, step: &str) -> Result<()> {
        let fail_at = self.fail_at.lock().unwrap_or_else(PoisonError::into_inner);
        if fail_at.as_deref() == Some(step) {
            return Err(Error::internal(format!("a fault at `{step}`")));
        }
        Ok(())
    }
}

fn not_installed(id: &str) -> Error {
    Error::not_found(format!("no extension `{id}` is installed"))
}

fn version_of(planned: &Planned) -> String {
    planned
        .state
        .as_ref()
        .map(|s| s.version.clone())
        .unwrap_or_default()
}

/// An extension's state: none if it has no state file, an error if it can't be read.
fn read_state(folder: &Path) -> Result<Option<State>> {
    let path = folder.join(STATE);
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(failed(&path, "read", e)),
    };
    serde_json::from_slice(&bytes)
        .map(Some)
        .map_err(|e| Error::invalid_argument(format!("its state can't be read: {e}")))
}

/// The load plan of the extensions in `root`. If `act`, the removals are carried out and the
/// leftovers cleared, as at a start; otherwise nothing is changed.
fn plan(root: &Path, act: bool) -> Result<Plan> {
    let entries = fs::read_dir(root).map_err(|e| failed(root, "read", e))?;
    let mut ids = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| failed(root, "read", e))?;
        let name = entry.file_name().to_string_lossy().into_owned();
        // Only an extension's folder: anything else in the folder isn't Tetera's.
        if entry.path().is_dir() && check_id(&name).is_ok() {
            ids.push(name);
        }
    }
    ids.sort();
    let mut extensions = Vec::new();
    for id in ids {
        if let Some(planned) = plan_one(root, &id, act)? {
            extensions.push(planned);
        }
    }
    Ok(Plan { extensions })
}

fn plan_one(root: &Path, id: &str, act: bool) -> Result<Option<Planned>> {
    let folder = root.join(id);
    let remove_folder = |folder: &Path| -> Result<()> {
        if act {
            fs::remove_dir_all(folder).map_err(|e| failed(folder, "removed", e))?;
        }
        Ok(())
    };
    let state = match read_state(&folder) {
        Ok(Some(state)) => state,
        // A folder without a state: an install that stopped before its first state.
        Ok(None) => {
            remove_folder(&folder)?;
            return Ok(None);
        }
        Err(e) => {
            return Ok(Some(Planned {
                id: id.to_owned(),
                state: None,
                manifest: None,
                panels: Vec::new(),
                outcome: Outcome::Failed(e.message().to_owned()),
            }));
        }
    };
    let mut planned = Planned {
        id: id.to_owned(),
        state: Some(state.clone()),
        manifest: None,
        panels: Vec::new(),
        outcome: Outcome::Load,
    };
    if state.remove {
        remove_folder(&folder)?;
        planned.outcome = Outcome::Removed;
        return Ok(Some(planned));
    }
    if act {
        clear_leftovers(&folder, &state.version)?;
    }
    let version = folder.join(&state.version);
    let text = match fs::read_to_string(version.join(crate::package::MANIFEST)) {
        Ok(text) => text,
        Err(e) => {
            planned.outcome =
                Outcome::Failed(format!("its files are missing: {}: {e}", version.display()));
            return Ok(Some(planned));
        }
    };
    match Manifest::parse(&text) {
        Ok(manifest) if manifest.id != id || manifest.version.to_string() != state.version => {
            planned.outcome = Outcome::Failed(format!(
                "its folder holds {} {}, not {id} {}",
                manifest.id, manifest.version, state.version
            ));
        }
        Ok(manifest) => {
            if !state.enabled {
                planned.outcome = Outcome::Disabled;
            }
            match panels(&version, &manifest) {
                Ok(panels) => planned.panels = panels,
                Err(why) => planned.outcome = Outcome::Failed(why),
            }
            planned.manifest = Some(manifest);
        }
        Err(refusal) => planned.outcome = Outcome::Failed(refusal.reason),
    }
    Ok(Some(planned))
}

/// The panels of the extension whose files are in `version`, read and checked: or why not.
fn panels(version: &Path, manifest: &Manifest) -> std::result::Result<Vec<Panel>, String> {
    let read = |id: &String| {
        let why = |why: String| format!("panel `{id}`: {why}");
        let bytes = fs::read(version.join(panels::path(id))).map_err(|e| why(e.to_string()))?;
        Panel::read(id, &bytes, manifest).map_err(why)
    };
    manifest.provides.panels.iter().map(read).collect()
}

/// Everything in an extension's folder but its state and its version's folder: older
/// versions, a package half-unpacked, a state half-written.
fn clear_leftovers(folder: &Path, version: &str) -> Result<()> {
    let entries = fs::read_dir(folder).map_err(|e| failed(folder, "read", e))?;
    for entry in entries {
        let entry = entry.map_err(|e| failed(folder, "read", e))?;
        let name = entry.file_name();
        if name == STATE || name == version {
            continue;
        }
        let path = entry.path();
        let removed = if path.is_dir() {
            fs::remove_dir_all(&path)
        } else {
            fs::remove_file(&path)
        };
        removed.map_err(|e| failed(&path, "removed", e))?;
    }
    Ok(())
}
