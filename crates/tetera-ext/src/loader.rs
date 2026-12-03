//! The loader (ADR-0026): at a start, each Rust extension the load plan loads, its library
//! loaded and checked. **Libraries are never unloaded:** one that ran code in the process
//! stays, as unloading it isn't safe.
//!
//! The checks, in order:
//!
//! 1. **the library** loads, with `libloading`;
//! 2. **its symbol,** `tetera_extension`, is there, and gives a table;
//! 3. **its ABI version,** the table's first field, is this Tetera's, before anything else of
//!    the table is read;
//! 4. **its description,** asked for through the host's table, is ABI 1's JSON, and names
//!    exactly what its manifest provides.
//!
//! A library that fails is failed in the load plan, with why, and the status says so (P2.01c);
//! the server goes on.

use crate::gpu::{Access, Lent};
use crate::host::{Call, HOST};
use crate::installed::{Extensions, Outcome};
use crate::manifest::{Code, Manifest, Permission};
use crate::worker::{self, Supervised};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tetera_ext_sdk::Description;
use tetera_ext_sdk::abi::{self, Entry, ExtensionTable, Status};

/// A Rust extension, loaded and checked.
#[derive(Debug, Clone)]
pub struct Loaded {
    /// Its id.
    pub id: String,
    /// Its version.
    pub version: String,
    /// Its library's path.
    pub path: PathBuf,
    /// What it gives.
    pub description: Description,
    table: &'static ExtensionTable,
    /// Its access to the host's GPU (P2.03b).
    pub(crate) gpu: Arc<Access>,
    /// Whether its manifest names the `instrument` permission (P2.06a).
    pub(crate) instrument: bool,
}

impl Loaded {
    /// Its table, as long as the process: its library is never unloaded.
    pub fn table(&self) -> &'static ExtensionTable {
        self.table
    }

    /// An extension of `table`, describing itself as `description`, without a library: for
    /// the tests of calls.
    #[cfg(test)]
    pub(crate) fn fake(table: &'static ExtensionTable, description: Description) -> Self {
        Self {
            id: "org.example.fake".into(),
            version: "0.1.0".into(),
            path: PathBuf::new(),
            description,
            table,
            gpu: Arc::new(Access::new(
                "org.example.fake",
                false,
                Err("none lent".into()),
            )),
            instrument: false,
        }
    }
}

impl Extensions {
    /// Loads each Rust extension this start's plan loads, and reads each Python one, which runs
    /// no Python (P2.04d). Each that fails is failed in the plan, with why, and logged.
    pub fn load(&mut self) -> &[Loaded] {
        let root = self.root().to_owned();
        let wanted: Vec<(String, String, Manifest)> = self
            .plan()
            .loading()
            .filter_map(|p| {
                let version = p.state.as_ref()?.version.clone();
                Some((p.id.clone(), version, p.manifest.clone()?))
            })
            .collect();
        let has_python = wanted
            .iter()
            .any(|(_, _, m)| matches!(m.code, Code::Python { .. }));
        // This Tetera's own, over any an older one left.
        let sdk = if has_python {
            worker::write_sdk(&root)
        } else {
            Ok(())
        };
        for (id, version, manifest) in wanted {
            let folder = root.join(&id).join(&version);
            let nodes = match &manifest.code {
                Code::Rust { library } => {
                    load_library(&folder.join(library), &manifest, self.gpu.clone(), None).map(
                        |loaded| {
                            let nodes = loaded.description.nodes.len();
                            self.loaded.push(loaded);
                            nodes
                        },
                    )
                }
                Code::Python { entry, .. } => sdk
                    .clone()
                    .and_then(|()| worker::read(&root, &folder, &manifest, entry))
                    .map(|found| {
                        let nodes = found.description.nodes.len();
                        let making = self.making.clone();
                        self.python.push(Arc::new(Supervised::new(found, making)));
                        nodes
                    }),
            };
            match nodes {
                Ok(nodes) => tracing::info!("extension {id} {version}: loaded, {nodes} nodes"),
                Err(why) => {
                    tracing::warn!("extension {id} {version}: fails: {why}");
                    self.fail(&id, why);
                }
            }
        }
        &self.loaded
    }

    /// The Rust extensions loaded at this start.
    pub fn loaded(&self) -> &[Loaded] {
        &self.loaded
    }

    /// Lends the extensions loaded after it the host's GPU, or says why none (P2.03b): each
    /// with the `gpu` permission may use it. Until it is called, none is lent.
    pub fn lend_gpu(&mut self, gpu: Lent) {
        self.gpu = gpu;
    }

    /// Refuses extension `id` whole, for `why`: it gives nothing at this start.
    pub(crate) fn refuse(&mut self, id: &str, why: String) {
        tracing::warn!("extension {id}: fails: {why}");
        self.fail(id, why);
        self.loaded.retain(|l| l.id != id);
        self.python.retain(|p| p.extension().manifest.id != id);
        self.workflows.retain(|w| w.extension() != id);
    }

    /// Fails extension `id` in this start's plan, for `why`.
    fn fail(&mut self, id: &str, why: String) {
        if let Some(planned) = self.plan.extensions.iter_mut().find(|p| p.id == id) {
            planned.outcome = Outcome::Failed(why);
        }
    }
}

/// Loads the library at `path` for the extension `manifest` says, and checks it, lending it
/// `gpu` if its manifest names the permission; the host's function `panic_in` panics, for the
/// tests of its guard.
pub(crate) fn load_library(
    path: &Path,
    manifest: &Manifest,
    gpu: Lent,
    panic_in: Option<&'static str>,
) -> Result<Loaded, String> {
    // SAFETY: loading a library runs its initialisers in this process. Extensions are trusted
    // code (Q34), installed by Tetera's user, and checked as packages first (ADR-0025).
    let library = unsafe { libloading::Library::new(path) }
        .map_err(|e| format!("its library can't be loaded: {e}"))?;
    // Never unloaded, whatever the checks find: it may have run code already.
    let library: &'static libloading::Library = Box::leak(Box::new(library));
    // SAFETY: the symbol, if there, is ABI 1's `Entry`: every Tetera extension exports it so.
    let entry = unsafe { library.get::<Entry>(abi::SYMBOL) }
        .map_err(|_| "its library has no `tetera_extension`".to_owned())?;
    // SAFETY: as above; it takes nothing and gives its table's address, or null.
    let table = unsafe { entry() };
    if table.is_null() {
        return Err("its `tetera_extension` gave no table: making the extension failed".into());
    }
    // SAFETY: every table of every ABI begins with its version, a `u32`, readable while the
    // library is loaded, which is for good.
    let version = unsafe { table.cast::<u32>().read() };
    if version != abi::ABI {
        return Err(format!(
            "its library is built for ABI {version}, and this Tetera loads ABI {}",
            abi::ABI
        ));
    }
    // SAFETY: the table is ABI 1's, as its version says, and lives as long as its library.
    let table: &'static ExtensionTable = unsafe { &*table };
    let mut call = Call::to(&manifest.id);
    call.panic_in = panic_in;
    // SAFETY: the host's table is static, and the call outlives the call to `describe`.
    let status = unsafe { (table.describe)(&HOST, call.ctx()) };
    let json = match status {
        Status::OK => call
            .described
            .take()
            .ok_or_else(|| "its `describe` gave no description".to_owned())?,
        Status::FAILED => return Err(format!("its `describe` failed: {}", call.why())),
        Status::PANICKED => return Err(format!("its `describe` panicked: {}", call.why())),
        Status(other) => {
            return Err(format!(
                "its `describe` answered {other}, which ABI 1 has no status for"
            ));
        }
    };
    let description: Description =
        serde_json::from_str(&json).map_err(|e| format!("its description isn't ABI 1's: {e}"))?;
    check_names(&description, manifest)?;
    Ok(Loaded {
        id: manifest.id.clone(),
        version: manifest.version.to_string(),
        path: path.to_owned(),
        description,
        table,
        gpu: Arc::new(Access::new(
            &manifest.id,
            manifest.permissions.contains(&Permission::Gpu),
            gpu,
        )),
        instrument: manifest.permissions.contains(&Permission::Instrument),
    })
}

/// The description names exactly the nodes and workflows that the manifest provides: no more, no
/// less, each once. Its panels are files of its package (P2.07b), so it needn't name them.
pub(crate) fn check_names(description: &Description, manifest: &Manifest) -> Result<(), String> {
    let provides = &manifest.provides;
    for (what, described, provided) in [
        ("nodes", &description.nodes, &provides.nodes),
        ("workflows", &description.workflows, &provides.workflows),
    ] {
        let ids: Vec<&str> = described.iter().map(|i| i.id.as_str()).collect();
        let unique: BTreeSet<&str> = ids.iter().copied().collect();
        let provided: BTreeSet<&str> = provided.iter().map(String::as_str).collect();
        if unique.len() != ids.len() || unique != provided {
            return Err(format!(
                "it describes {what} {ids:?}, and its manifest provides {:?}",
                provided.iter().collect::<Vec<_>>()
            ));
        }
    }
    Ok(())
}
