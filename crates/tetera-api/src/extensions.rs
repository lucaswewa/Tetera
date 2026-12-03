//! The installed extensions over HTTP (P2.01c, ADR-0025): the `extensions` Thing, and the
//! route a package is uploaded to.
//!
//! - **The Thing** says what is installed and what the next start will do with each
//!   extension, this start's load plan, and what waits for the next start; its actions
//!   enable, disable and remove. Each change takes effect at the next start (Q55), which is
//!   `power`'s `restart_service` (P1.20c).
//! - **`POST /extensions/packages`** takes a package's bytes, streams them into the incoming
//!   folder under a limit, and installs the package. A refused package is the client's error,
//!   with why.

use crate::error;
use anyhow::Context;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::path::Path;
use std::sync::{Arc, OnceLock};
use teta_wot::http::axum::Router;
use teta_wot::http::axum::body::Body;
use teta_wot::http::axum::extract::State;
use teta_wot::http::axum::http::StatusCode;
use teta_wot::http::axum::response::{IntoResponse, Json, Response};
use teta_wot::http::axum::routing::post;
use teta_wot::prelude::*;
use tetera_core::{Error, ErrorKind, Result};
use tetera_ext::{Extensions, Manifest, Outcome, Planned};
use tokio::io::AsyncWriteExt;

/// The route a package is uploaded to.
pub const PACKAGES: &str = "/extensions/packages";

/// The largest package an upload takes, by default: 2 GiB.
pub const UPLOAD_LIMIT: u64 = 2 << 30;

/// What a start does with an extension.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Does {
    /// It loads.
    Load,
    /// It is disabled.
    Disabled,
    /// Its removal was asked: the start removes it.
    Removed,
    /// It can't load: `why` says why.
    Failed,
}

/// An extension at a start: its version, and what the start does with it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct AtStart {
    /// Its version, empty if its state can't be read.
    pub version: String,
    /// What the start does with it.
    pub does: Does,
    /// Why it fails, if it does.
    pub why: Option<String>,
}

impl AtStart {
    fn of(version: &str, outcome: &Outcome) -> Self {
        let (does, why) = match outcome {
            Outcome::Load => (Does::Load, None),
            Outcome::Disabled => (Does::Disabled, None),
            Outcome::Removed => (Does::Removed, None),
            Outcome::Failed(why) => (Does::Failed, Some(why.clone())),
        };
        Self {
            version: version.to_owned(),
            does,
            why,
        }
    }

    fn planned(p: &Planned) -> Self {
        let version = p.state.as_ref().map_or("", |s| s.version.as_str());
        Self::of(version, &p.outcome)
    }
}

/// What an extension's manifest says it is, gives and asks for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct About {
    /// Its name, for people.
    pub name: String,
    /// Who publishes it.
    pub publisher: String,
    /// Its licence, an SPDX expression.
    pub license: String,
    /// What it does.
    pub description: String,
    /// The extension API versions it works with.
    pub extension_api: String,
    /// `rust` or `python`.
    pub kind: String,
    /// The nodes it gives.
    pub nodes: Vec<String>,
    /// The workflows it gives.
    pub workflows: Vec<String>,
    /// The panels it gives.
    pub panels: Vec<String>,
    /// What it asks the host to lend it: `gpu`, `instrument`.
    pub permissions: Vec<String>,
}

impl From<&Manifest> for About {
    fn from(m: &Manifest) -> Self {
        let lower = |debug: String| debug.to_lowercase();
        Self {
            name: m.name.clone(),
            publisher: m.publisher.clone(),
            license: m.license.clone(),
            description: m.description.clone(),
            extension_api: m.extension_api.to_string(),
            kind: lower(format!("{:?}", m.code.kind())),
            nodes: m.provides.nodes.clone(),
            workflows: m.provides.workflows.clone(),
            panels: m.provides.panels.clone(),
            permissions: m
                .permissions
                .iter()
                .map(|p| lower(format!("{p:?}")))
                .collect(),
        }
    }
}

/// An installed extension, as the next start will find it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Installed {
    /// Its id.
    pub id: String,
    /// Its state: the version installed, its package's SHA-256, enabled or not, removal
    /// asked or not. None if it can't be read.
    pub state: Option<StateView>,
    /// What its manifest says, if it can be read.
    pub about: Option<About>,
    /// What the next start will do with it.
    pub next: AtStart,
}

/// An extension in this start's load plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct InPlan {
    /// Its id.
    pub id: String,
    /// What this start did with it.
    #[serde(flatten)]
    pub start: AtStart,
}

/// An extension whose next start differs from this one's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Waiting {
    /// Its id.
    pub id: String,
    /// What this start did, or none if it wasn't installed.
    pub now: Option<AtStart>,
    /// What the next start will do, or none if it will be gone.
    pub next: Option<AtStart>,
}

/// An extension's state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct StateView {
    /// The version installed.
    pub version: String,
    /// Its package's SHA-256, in hex.
    pub sha256: String,
    /// Whether a start loads it.
    pub enabled: bool,
    /// Whether the next start removes it.
    pub remove: bool,
}

impl From<tetera_ext::State> for StateView {
    fn from(s: tetera_ext::State) -> Self {
        Self {
            version: s.version,
            sha256: s.sha256,
            enabled: s.enabled,
            remove: s.remove,
        }
    }
}

/// What an upload installed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Uploaded {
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
#[derive(Thing)]
pub struct ExtensionsThing {
    extensions: OnceLock<Arc<Extensions>>,
}

impl ExtensionsThing {
    fn extensions(&self) -> Result<Arc<Extensions>> {
        self.extensions
            .get()
            .cloned()
            .ok_or_else(|| Error::busy("the extensions haven't started"))
    }

    fn change(
        &self,
        how: impl FnOnce(&Extensions) -> Result<tetera_ext::State>,
    ) -> std::result::Result<StateView, ActionError> {
        self.extensions()
            .and_then(|e| how(&e))
            .map(StateView::from)
            .map_err(error::action)
    }
}

#[thing_impl]
impl ExtensionsThing {
    /// Finds the installed extensions.
    #[on_start]
    async fn find_extensions(&self, ctx: ThingCtx) -> anyhow::Result<()> {
        let extensions = ctx
            .server()
            .service::<Extensions>()
            .context("the server has no extensions")?;
        let _ = self.extensions.set(extensions);
        Ok(())
    }

    /// Each installed extension as the next start will find it: its state, what its manifest
    /// says, and what the next start will do with it.
    #[property]
    async fn installed(&self) -> std::result::Result<Vec<Installed>, PropertyError> {
        let next = self
            .extensions()
            .and_then(|e| e.next())
            .map_err(|e| error::property(e, None))?;
        Ok(next
            .extensions
            .iter()
            .map(|p| Installed {
                id: p.id.clone(),
                state: p.state.clone().map(StateView::from),
                about: p.manifest.as_ref().map(About::from),
                next: AtStart::planned(p),
            })
            .collect())
    }

    /// This start's load plan: each extension's version, and whether it loads, is disabled,
    /// was removed, or failed, and why.
    #[property]
    async fn plan(&self) -> std::result::Result<Vec<InPlan>, PropertyError> {
        let extensions = self.extensions().map_err(|e| error::property(e, None))?;
        Ok(extensions
            .plan()
            .extensions
            .iter()
            .map(|p| InPlan {
                id: p.id.clone(),
                start: AtStart::planned(p),
            })
            .collect())
    }

    /// What waits for the next start: each extension whose next start differs from this
    /// one's. `power`'s `restart_service` is the next start.
    #[property]
    async fn pending(&self) -> std::result::Result<Vec<Waiting>, PropertyError> {
        let pending = self
            .extensions()
            .and_then(|e| e.pending())
            .map_err(|e| error::property(e, None))?;
        let side = |s: &tetera_ext::installed::Side| {
            s.as_ref()
                .map(|(version, outcome)| AtStart::of(version, outcome))
        };
        Ok(pending
            .iter()
            .map(|p| Waiting {
                id: p.id.clone(),
                now: side(&p.now),
                next: side(&p.next),
            })
            .collect())
    }

    /// Enables extension `id` from the next start, and withdraws a removal asked: its state.
    #[action(global_lock = false)]
    async fn enable(&self, id: String) -> std::result::Result<StateView, ActionError> {
        self.change(|e| e.enable(&id))
    }

    /// Disables extension `id` from the next start: its state.
    #[action(global_lock = false)]
    async fn disable(&self, id: String) -> std::result::Result<StateView, ActionError> {
        self.change(|e| e.disable(&id))
    }

    /// Asks the next start to remove extension `id`: its state. `enable` withdraws it.
    #[action(global_lock = false)]
    async fn remove(&self, id: String) -> std::result::Result<StateView, ActionError> {
        self.change(|e| e.remove(&id))
    }
}

/// What the upload route reaches.
#[derive(Clone)]
struct Uploads {
    extensions: Arc<Extensions>,
    limit: u64,
}

/// The upload route, for `ThingServerBuilder::merge`: packages of at most `limit` bytes.
pub(crate) fn routes(extensions: Arc<Extensions>, limit: u64) -> Router {
    Router::new()
        .route(PACKAGES, post(upload))
        .with_state(Uploads { extensions, limit })
}

/// Why an upload failed.
enum Failed {
    /// Its body passed the limit.
    TooLarge(u64),
    /// It was received, but couldn't be installed; or it couldn't be received.
    Error(Error),
}

/// `POST /extensions/packages`: the body, a package, received into the incoming folder,
/// installed for the next start, and removed from the incoming folder.
async fn upload(State(uploads): State<Uploads>, body: Body) -> Response {
    let file = uploads
        .extensions
        .incoming()
        .join(format!("{}.tetx", uuid::Uuid::now_v7()));
    let received = receive(&file, body, uploads.limit).await;
    let installed = match received {
        Ok(()) => {
            let (extensions, at) = (uploads.extensions.clone(), file.clone());
            tokio::task::spawn_blocking(move || {
                let source = std::fs::File::open(&at)
                    .map_err(|e| Error::internal(format!("{}: {e}", at.display())))?;
                extensions.install(source)
            })
            .await
            .unwrap_or_else(|e| Err(Error::internal(format!("the install panicked: {e}"))))
            .map_err(Failed::Error)
        }
        Err(failed) => Err(failed),
    };
    let _ = tokio::fs::remove_file(&file).await;
    match installed {
        Ok(done) => Json(Uploaded {
            id: done.id,
            version: done.version,
            sha256: done.sha256,
            changed: done.changed,
        })
        .into_response(),
        Err(Failed::TooLarge(limit)) => (
            StatusCode::PAYLOAD_TOO_LARGE,
            Json(json!({
                "kind": "too_large",
                "error": format!("the package is larger than {limit} bytes"),
            })),
        )
            .into_response(),
        Err(Failed::Error(e)) => {
            let status = match e.kind() {
                ErrorKind::InvalidArgument => StatusCode::UNPROCESSABLE_ENTITY,
                ErrorKind::Busy => StatusCode::CONFLICT,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            };
            (
                status,
                Json(json!({ "kind": e.kind().name(), "error": e.message() })),
            )
                .into_response()
        }
    }
}

/// Writes `body` to `file`, refusing it once it passes `limit` bytes.
async fn receive(file: &Path, body: Body, limit: u64) -> std::result::Result<(), Failed> {
    use futures_util::StreamExt;
    let failed = |e: &dyn std::fmt::Display| {
        Failed::Error(Error::internal(format!("{}: {e}", file.display())))
    };
    let mut out = tokio::fs::File::create(file)
        .await
        .map_err(|e| failed(&e))?;
    let mut stream = body.into_data_stream();
    let mut received = 0_u64;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| {
            Failed::Error(Error::invalid_argument(format!(
                "the package's upload broke off: {e}"
            )))
        })?;
        received = received.saturating_add(chunk.len() as u64);
        if received > limit {
            return Err(Failed::TooLarge(limit));
        }
        out.write_all(&chunk).await.map_err(|e| failed(&e))?;
    }
    out.flush().await.map_err(|e| failed(&e))?;
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests;
