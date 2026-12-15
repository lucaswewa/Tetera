//! What Tetera is built from (P4.11c′): the commit and its date, the source's repository, and
//! the licences of what it is made of, `GET /api/v1/about/licences`. The server's crates and the
//! third-party notices come with its build; the app's packages from the record its build leaves
//! beside it, `.packages.json`, read from the app's folder as each request asks, so an app built
//! again is seen at once.

use crate::web::WebRoot;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use teta_wot::http::axum::extract::State;
use teta_wot::http::axum::response::{IntoResponse, Response};
use teta_wot::http::axum::routing::get;
use teta_wot::http::axum::{Json, Router};

/// The licences' route.
pub const LICENCES: &str = "/api/v1/about/licences";

/// The record of the app's packages, in its folder, as its build writes it.
pub const PACKAGES: &str = ".packages.json";

/// A crate or a package that Tetera is made of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Package {
    /// Its name.
    pub name: String,
    /// Its version.
    pub version: String,
    /// Its licence, an SPDX expression as it gives it; none when it gives none.
    #[serde(default)]
    pub licence: Option<String>,
}

/// What the server is built from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Build {
    /// The commit, its whole hash; none when the build had no history to ask.
    pub commit: Option<String>,
    /// The commit's date, RFC 3339.
    pub committed: Option<String>,
    /// Where its source is kept.
    pub repository: Option<String>,
    /// The crates built into the server, with their licences.
    pub crates: Vec<Package>,
    /// The notices some of them ask to be shown with Tetera, Markdown.
    pub notices: String,
}

impl Build {
    /// A build from what its build script recorded: `commit` and `committed` empty when unknown,
    /// `crates` its record of the crates, JSON. A record that can't be read lists none, and the
    /// log says why.
    pub fn recorded(
        commit: &str,
        committed: &str,
        repository: &str,
        crates: &str,
        notices: &str,
    ) -> Self {
        let given = |s: &str| (!s.is_empty()).then(|| s.to_string());
        Self {
            commit: given(commit),
            committed: given(committed),
            repository: given(repository),
            crates: serde_json::from_str(crates).unwrap_or_else(|e| {
                tracing::warn!("the record of the server's crates can't be read: {e}");
                Vec::new()
            }),
            notices: notices.to_string(),
        }
    }
}

/// What the server says of its build, as the `system` Thing's `build`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct BuildInfo {
    /// The commit, its whole hash; none when the build had no history to ask.
    pub commit: Option<String>,
    /// The commit's date, RFC 3339.
    pub committed: Option<String>,
    /// Where its source is kept.
    pub repository: Option<String>,
}

impl From<&Build> for BuildInfo {
    fn from(build: &Build) -> Self {
        Self {
            commit: build.commit.clone(),
            committed: build.committed.clone(),
            repository: build.repository.clone(),
        }
    }
}

/// The licences of what Tetera is made of.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Licences {
    /// The crates built into the server.
    pub crates: Vec<Package>,
    /// The packages in the app's bundle.
    pub packages: Vec<Package>,
    /// Why the app's packages aren't listed, when they aren't.
    pub packages_unread: Option<String>,
    /// The third-party notices, Markdown.
    pub notices: String,
}

/// The routes, for `ThingServerBuilder::merge`: the licences, of `build` and of the app in
/// `web`, if it is served.
pub(crate) fn routes(build: Arc<Build>, web: Option<WebRoot>) -> Router {
    Router::new()
        .route(LICENCES, get(licences))
        .with_state(Arc::new((build, web)))
}

async fn licences(State(state): State<Arc<(Arc<Build>, Option<WebRoot>)>>) -> Response {
    let (build, web) = &*state;
    let (packages, packages_unread) = match web {
        None => (Vec::new(), Some("the server serves no app".to_string())),
        Some(web) => match packages_in(web).await {
            Ok(packages) => (packages, None),
            Err(why) => (Vec::new(), Some(why)),
        },
    };
    Json(Licences {
        crates: build.crates.clone(),
        packages,
        packages_unread,
        notices: build.notices.clone(),
    })
    .into_response()
}

/// The packages the app in `web` records, or why they can't be read.
async fn packages_in(web: &WebRoot) -> Result<Vec<Package>, String> {
    let path = web.path().join(PACKAGES);
    let text = tokio::fs::read_to_string(&path)
        .await
        .map_err(|e| format!("the app's {PACKAGES} can't be read: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("the app's {PACKAGES} isn't a list: {e}"))
}

#[cfg(test)]
mod tests;
