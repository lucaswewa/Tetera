//! Settings (P1.20b, plan §6.14): what a person changes and Tetera keeps, in `settings.toml`
//! in the settings folder, beside the Things' own settings, with a version for migrations:
//!
//! - **the data and scratch roots,** taken at the next start;
//! - **the log filter,** taken at once, and at the next start.
//!
//! What waits for the next start is listed with its reason (P4.11a): a root changed since this
//! start took it, and each extension whose next start differs from this one's. The log filter
//! goes back to the configuration's, and each root is changed alone, the other left as it is.
//! Each change is told by the `changed` event.
//!
//! The display defaults are the preview's, `preview/defaults`, which teta-wot keeps in the same
//! folder (P1.14b). A settings file the server reads is migrated to the newest version and
//! written back, the old one kept beside it; one from a newer Tetera is refused.
//!
//! On disk, version 1:
//!
//! ```toml
//! version = 1
//!
//! [data]
//! root = "/srv/tetera"
//! scratch = "/scratch/tetera"
//!
//! [log]
//! filter = "info,tetera_api=debug"
//! ```
//!
//! Version 0, the first, had no version and its keys at the top: `data_root`,
//! `scratch_root` and `log_filter`.

use crate::error;
use anyhow::Context;
use schemars::JsonSchema;
use serde::Deserializer;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use teta_wot::prelude::*;
use tetera_core::{Error, Result};
use tetera_ext::installed::{Pending, Side};
use tetera_ext::{Extensions, Outcome};
use tetera_log::LogHandle;

/// The settings' file, in the settings folder.
pub const FILE: &str = "settings.toml";
/// The version this Tetera writes.
pub const VERSION: u32 = 1;

/// Where Tetera keeps its files, as the settings say: `[data]`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct DataSettings {
    /// The data root, over the configuration's, from the next start.
    pub root: Option<PathBuf>,
    /// The scratch root, over the configuration's, from the next start.
    pub scratch: Option<PathBuf>,
}

/// Logging, as the settings say: `[log]`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct LogSettings {
    /// The filter, over the configuration's, as `RUST_LOG` takes it.
    pub filter: Option<String>,
}

/// The settings.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    /// Where Tetera keeps its files.
    pub data: DataSettings,
    /// Logging.
    pub log: LogSettings,
}

fn io(path: &Path, e: std::io::Error) -> Error {
    Error::internal(format!("{}: {e}", path.display()))
}

/// Version 0's table, as version 1 has it: its keys at the top moved into their tables.
fn from_v0(mut v0: toml::Table) -> Result<toml::Table> {
    let mut data = toml::Table::new();
    let mut log = toml::Table::new();
    for (key, name) in [("data_root", "root"), ("scratch_root", "scratch")] {
        if let Some(value) = v0.remove(key) {
            data.insert(name.into(), value);
        }
    }
    if let Some(value) = v0.remove("log_filter") {
        log.insert("filter".into(), value);
    }
    if let Some(key) = v0.keys().next() {
        return Err(Error::invalid_argument(format!(
            "version 0 of the settings has no key `{key}`"
        )));
    }
    let mut v1 = toml::Table::new();
    v1.insert("version".into(), toml::Value::Integer(1));
    v1.insert("data".into(), toml::Value::Table(data));
    v1.insert("log".into(), toml::Value::Table(log));
    Ok(v1)
}

/// `text`, a settings file, as the newest version, and the version it was.
pub fn parse(text: &str) -> Result<(Settings, u32)> {
    let table: toml::Table = text
        .parse()
        .map_err(|e| Error::invalid_argument(format!("not TOML: {e}")))?;
    let version = match table.get("version") {
        None => 0,
        Some(toml::Value::Integer(v)) if (0..=i64::from(u32::MAX)).contains(v) => *v as u32,
        Some(other) => {
            return Err(Error::invalid_argument(format!(
                "a settings version of {other:?}"
            )));
        }
    };
    let mut table = match version {
        0 => from_v0(table)?,
        VERSION => table,
        newer => {
            return Err(Error::invalid_argument(format!(
                "settings of version {newer}, written by a newer Tetera: this one reads up to {VERSION}"
            )));
        }
    };
    table.remove("version");
    let settings: Settings = toml::Value::Table(table)
        .try_into()
        .map_err(|e| Error::invalid_argument(format!("the settings: {e}")))?;
    Ok((settings, version))
}

/// `text` as a TOML basic string: quoted, its quotes, backslashes and control characters
/// escaped (TOML 1.0, "String").
fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// `settings` as the newest version's file.
pub fn write(settings: &Settings) -> String {
    let path = |p: &Path| quoted(&p.to_string_lossy());
    let mut out = format!("version = {VERSION}\n\n[data]\n");
    if let Some(root) = &settings.data.root {
        out.push_str(&format!("root = {}\n", path(root)));
    }
    if let Some(scratch) = &settings.data.scratch {
        out.push_str(&format!("scratch = {}\n", path(scratch)));
    }
    out.push_str("\n[log]\n");
    if let Some(filter) = &settings.log.filter {
        out.push_str(&format!("filter = {}\n", quoted(filter)));
    }
    out
}

/// The settings in `folder`, the defaults if it has none: one of an older version migrated
/// and written back, the old file kept as `settings.toml.v<version>`, and logged.
pub fn load(folder: &Path) -> Result<Settings> {
    let (settings, from) = migrate(folder)?;
    if let Some(from) = from {
        tracing::info!(from, to = VERSION, "the settings were migrated");
    }
    Ok(settings)
}

/// The same, not logged, for a process whose logging hasn't started: the settings, and the
/// version they were migrated from, if they were.
pub fn migrate(folder: &Path) -> Result<(Settings, Option<u32>)> {
    let path = folder.join(FILE);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok((Settings::default(), None));
        }
        Err(e) => return Err(io(&path, e)),
    };
    let (settings, version) = parse(&text).map_err(|e| e.context(path.display().to_string()))?;
    if version == VERSION {
        return Ok((settings, None));
    }
    let kept = folder.join(format!("{FILE}.v{version}"));
    std::fs::copy(&path, &kept).map_err(|e| io(&kept, e))?;
    save(folder, &settings)?;
    Ok((settings, Some(version)))
}

/// Writes `settings` into `folder`, whole or not at all: to a file of its own, renamed over
/// the old.
pub fn save(folder: &Path, settings: &Settings) -> Result<()> {
    std::fs::create_dir_all(folder).map_err(|e| io(folder, e))?;
    let (path, part) = (folder.join(FILE), folder.join(format!("{FILE}.part")));
    std::fs::write(&part, write(settings)).map_err(|e| io(&part, e))?;
    std::fs::rename(&part, &path).map_err(|e| io(&path, e))
}

/// A root a setting names: absolute, as the service's working folder isn't a person's.
fn check_root(name: &str, root: &Option<PathBuf>) -> Result<()> {
    match root {
        Some(p) if !p.is_absolute() => Err(Error::invalid_argument(format!(
            "the {name} root, {}, isn't absolute",
            p.display()
        ))),
        _ => Ok(()),
    }
}

/// What waits for the next start.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Waits {
    /// The data root.
    DataRoot,
    /// The scratch root.
    ScratchRoot,
    /// An extension: installed, changed, enabled, disabled or removed.
    Extension,
}

/// A change that waits for the next start, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct RestartReason {
    /// What waits.
    pub what: Waits,
    /// The extension's id, for an extension's change.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extension: Option<String>,
    /// Why, in words.
    pub why: String,
}

/// A root's reason to restart: none if `kept` is what this start took, `took`, and the server
/// runs on it, `running`.
fn root_reason(
    what: Waits,
    name: &str,
    kept: &Option<PathBuf>,
    took: &Option<PathBuf>,
    running: &Path,
) -> Option<RestartReason> {
    let elsewhere = kept.as_deref().is_some_and(|root| root != running);
    if kept == took && !elsewhere {
        return None;
    }
    let next = match kept {
        Some(root) => format!("moves to {}", root.display()),
        None => "goes back to the configuration's".to_owned(),
    };
    Some(RestartReason {
        what,
        extension: None,
        why: format!(
            "The {name} root {next} at the next start: it is {} now.",
            running.display()
        ),
    })
}

/// What an extension does at a start, in words.
fn does(outcome: &Outcome) -> String {
    match outcome {
        Outcome::Load => "loads".to_owned(),
        Outcome::Disabled => "is disabled".to_owned(),
        Outcome::Removed => "is removed".to_owned(),
        Outcome::Failed(why) => format!("can't load: {why}"),
    }
}

/// An extension's pending change, as a reason to restart.
fn extension_reason(pending: &Pending) -> RestartReason {
    let id = &pending.id;
    fn side(s: &Side) -> Option<(&str, &Outcome)> {
        s.as_ref()
            .map(|(version, outcome)| (version.as_str(), outcome))
    }
    let why = match (side(&pending.now), side(&pending.next)) {
        (_, None) => format!("{id} is gone at the next start."),
        (None, Some((version, outcome))) => format!(
            "{id} {version} is installed: it {} at the next start.",
            does(outcome)
        ),
        (Some((was, _)), Some((version, outcome))) if was != version => format!(
            "{id} {version} replaces {was}: it {} at the next start.",
            does(outcome)
        ),
        (Some(_), Some((_, outcome))) => format!("{id} {} at the next start.", does(outcome)),
    };
    RestartReason {
        what: Waits::Extension,
        extension: Some(id.clone()),
        why,
    }
}

/// Every change that waits for the next start, and why: the roots `kept`, against those this
/// start took, `took`, which the server runs on, `running`; then each extension's `pending`
/// change.
pub fn restart_reasons(
    kept: &DataSettings,
    took: &DataSettings,
    running: &crate::server::Roots,
    pending: &[Pending],
) -> Vec<RestartReason> {
    let roots = [
        root_reason(
            Waits::DataRoot,
            "data",
            &kept.root,
            &took.root,
            &running.data,
        ),
        root_reason(
            Waits::ScratchRoot,
            "scratch",
            &kept.scratch,
            &took.scratch,
            &running.scratch,
        ),
    ];
    roots
        .into_iter()
        .flatten()
        .chain(pending.iter().map(extension_reason))
        .collect()
}

/// What the `settings` Thing works with, found when it starts.
#[derive(Clone)]
struct Parts {
    folder: PathBuf,
    logs: LogHandle,
    /// The roots the server runs with now.
    running: crate::server::Roots,
    /// The roots the settings named as this start took them.
    took: DataSettings,
    /// The extensions, for their pending changes, if the server has them.
    extensions: Option<Arc<Extensions>>,
}

/// The settings.
#[derive(Thing)]
pub struct SettingsThing {
    /// Each change to the settings: the settings as they are now.
    #[event]
    changed: Event<SettingsView>,
    parts: OnceLock<Parts>,
    /// The settings as kept, guarded so two changes don't cross.
    kept: Mutex<Option<Settings>>,
}

/// `Some` of what a field holds, even `null`: for a field whose absence means "unchanged".
fn given<'de, D: Deserializer<'de>, T: Deserialize<'de>>(d: D) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

/// What `set_roots` changes: each root given, a path or `null` for the configuration's; a root
/// not given is left as it is.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct RootsChange {
    /// The data root, absolute, or `null` for the configuration's; left out, it is unchanged.
    #[serde(
        default,
        deserialize_with = "given",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(with = "Option<PathBuf>")]
    pub data: Option<Option<PathBuf>>,
    /// The scratch root, absolute, or `null` for the configuration's; left out, it is
    /// unchanged.
    #[serde(
        default,
        deserialize_with = "given",
        skip_serializing_if = "Option::is_none"
    )]
    #[schemars(with = "Option<PathBuf>")]
    pub scratch: Option<Option<PathBuf>>,
}

/// The settings, and what they make of the server.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SettingsView {
    /// The settings as kept.
    pub settings: Settings,
    /// The file they are kept in.
    pub file: PathBuf,
    /// The log filter in force now.
    pub log_filter: String,
    /// The data root the server runs with now.
    pub data_root: PathBuf,
    /// The scratch root the server runs with now.
    pub scratch_root: PathBuf,
    /// The log filter the configuration gives, which a reset goes back to.
    pub log_filter_configured: String,
    /// Every change that waits for the next start, and why: a root changed since this start,
    /// and each extension whose next start differs from this one's. Empty, none does.
    pub restart_needed: Vec<RestartReason>,
}

impl SettingsThing {
    fn parts(&self) -> Result<Parts> {
        self.parts
            .get()
            .cloned()
            .ok_or_else(|| Error::busy("the settings haven't started"))
    }

    /// The settings, and what they make of the server.
    fn view(&self) -> Result<SettingsView> {
        let parts = self.parts()?;
        let settings = self
            .kept
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .unwrap_or_default();
        // An extension's pending changes that can't be read aren't a reason to fail.
        let pending = parts
            .extensions
            .as_ref()
            .and_then(|e| {
                e.pending()
                    .inspect_err(
                        |e| tracing::warn!(error = %e, "the extensions' changes won't read"),
                    )
                    .ok()
            })
            .unwrap_or_default();
        Ok(SettingsView {
            file: parts.folder.join(FILE),
            log_filter: parts.logs.filter(),
            data_root: parts.running.data.clone(),
            scratch_root: parts.running.scratch.clone(),
            log_filter_configured: parts.logs.configured().to_owned(),
            restart_needed: restart_reasons(&settings.data, &parts.took, &parts.running, &pending),
            settings,
        })
    }

    /// Changes the settings as `change` says, checks them, applies the log filter at once, or
    /// the configuration's if there is none, keeps them, and tells of them.
    fn change(&self, change: impl FnOnce(&mut Settings)) -> Result<SettingsView> {
        let parts = self.parts()?;
        {
            let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
            let mut settings = kept.clone().unwrap_or_default();
            change(&mut settings);
            check_root("data", &settings.data.root)?;
            check_root("scratch", &settings.data.scratch)?;
            if let Some(filter) = &settings.log.filter {
                tetera_log::check_filter(filter)?;
            }
            save(&parts.folder, &settings)?;
            let filter = settings.log.filter.as_deref();
            parts
                .logs
                .set_filter(filter.unwrap_or(parts.logs.configured()))?;
            *kept = Some(settings);
        }
        tracing::info!("the settings changed");
        let view = self.view()?;
        self.changed.emit(view.clone());
        Ok(view)
    }
}

#[thing_impl]
impl SettingsThing {
    /// Finds the settings folder, the logs and the roots, and reads the settings.
    #[on_start]
    async fn read_settings(&self, ctx: ThingCtx) -> anyhow::Result<()> {
        let server = ctx.server();
        let roots = server
            .service::<crate::server::Roots>()
            .context("the server has no roots")?;
        let logs = server
            .service::<LogHandle>()
            .context("the server has no logs")?;
        let folder = roots.settings();
        let read = folder.clone();
        let settings = tokio::task::spawn_blocking(move || load(&read)).await??;
        // The kept filter in force, as the server's start put it, or as a test's didn't.
        if let Some(filter) = &settings.log.filter {
            logs.set_filter(filter)?;
        }
        let took = settings.data.clone();
        *self.kept.lock().unwrap_or_else(PoisonError::into_inner) = Some(settings);
        let _ = self.parts.set(Parts {
            folder,
            logs: (*logs).clone(),
            running: (*roots).clone(),
            took,
            extensions: server.service::<Extensions>(),
        });
        Ok(())
    }

    /// The settings as kept, the file they are in, the log filter in force and the
    /// configuration's, the roots the server runs with, and every change that waits for the
    /// next start, with its reason.
    #[property]
    async fn settings(&self) -> Result<SettingsView, PropertyError> {
        self.view().map_err(|e| error::property(e, None))
    }

    /// Sets the log filter, as `RUST_LOG` takes it, such as `info,tetera_api=debug`, or `null`
    /// for the configuration's: in force at once, and kept. Refused if it isn't one.
    #[action(global_lock = false)]
    async fn set_log_filter(
        &self,
        #[param(default)] filter: Option<String>,
    ) -> Result<SettingsView, ActionError> {
        self.change(|s| s.log.filter = filter)
            .map_err(error::action)
    }

    /// Sets the data root, the scratch root, or both, each absolute, or `null` for the
    /// configuration's; a root left out is left as it is. Kept, and taken at the next start.
    #[action(global_lock = false)]
    async fn set_roots(&self, #[input] roots: RootsChange) -> Result<SettingsView, ActionError> {
        self.change(|s| {
            if let Some(data) = roots.data {
                s.data.root = data;
            }
            if let Some(scratch) = roots.scratch {
                s.data.scratch = scratch;
            }
        })
        .map_err(error::action)
    }
}

#[cfg(test)]
mod tests;
