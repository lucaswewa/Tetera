//! Uploads (P4.08c, ADR-0043): a file as a request's body, `POST /api/v1/uploads?name=…`, so
//! that a page can follow its progress, staged in the scratch root under an id the server
//! gives, for an action to use: `datasets.import`.
//!
//! - **Its limits:** [`LIMIT`] bytes, 413 past it; and refused, 507, when it would leave the
//!   scratch disk less free than its reserve, [`RESERVE`], where the status calls it low.
//! - **Its name,** the file's, checked: no folder, nothing Windows refuses in a name, and none
//!   of the names Windows keeps for its devices. It is said, not used for the file.
//! - **Cut short,** by a body that breaks off or a client that goes, it leaves nothing.
//! - **Staged,** it is used up by the action that takes it, or removed a day after it came,
//!   when the next upload or import comes; a restart forgets them all.

use crate::status::DISK_LOW;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;
use teta_wot::http::axum::Router;
use teta_wot::http::axum::body::Body;
use teta_wot::http::axum::extract::{Query, State};
use teta_wot::http::axum::http::{HeaderMap, StatusCode, header};
use teta_wot::http::axum::response::{IntoResponse, Json, Response};
use teta_wot::http::axum::routing::post;
use tetera_core::{Clock, Error, Result, SystemClock, Timestamp};
use tokio::io::AsyncWriteExt;

/// The route a file is uploaded to.
pub const UPLOADS: &str = "/api/v1/uploads";

/// The folder in the scratch root that holds what is staged.
pub const FOLDER: &str = "uploads";

/// The largest file an upload takes, by default: 4 GiB.
pub const LIMIT: u64 = 4 << 30;

/// The scratch disk's space an upload leaves free, at least, by default: as much as the status
/// calls low, so that an upload never takes what a capture needs.
pub const RESERVE: u64 = DISK_LOW;

/// How long a file stays staged, unused, by default: a day.
pub const KEEP: Duration = Duration::from_secs(24 * 60 * 60);

/// What uploads take, and how long they are kept.
#[derive(Clone)]
pub struct UploadOptions {
    /// The largest file, bytes.
    pub limit: u64,
    /// The scratch disk's free space an upload leaves, at least, bytes.
    pub reserve: u64,
    /// How long a file stays staged, unused.
    pub keep: Duration,
    /// The clock that says how long it has been.
    pub clock: Arc<dyn Clock>,
}

impl std::fmt::Debug for UploadOptions {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UploadOptions")
            .field("limit", &self.limit)
            .field("reserve", &self.reserve)
            .field("keep", &self.keep)
            .finish_non_exhaustive()
    }
}

impl Default for UploadOptions {
    /// [`LIMIT`], [`RESERVE`] and [`KEEP`], on the host's clock.
    fn default() -> Self {
        Self {
            limit: LIMIT,
            reserve: RESERVE,
            keep: KEEP,
            clock: Arc::new(SystemClock::new()),
        }
    }
}

/// A file staged: its id, the name it came with, and its bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Uploaded {
    /// The id an action takes it by.
    pub id: String,
    /// The file's name.
    pub name: String,
    /// Its bytes.
    pub bytes: u64,
}

/// A staged file's record.
struct Staged {
    name: String,
    came: Timestamp,
}

/// What is staged, in the scratch root's [`FOLDER`].
pub struct Uploads {
    dir: PathBuf,
    options: UploadOptions,
    staged: Mutex<HashMap<String, Staged>>,
}

impl std::fmt::Debug for Uploads {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Uploads")
            .field("dir", &self.dir)
            .field("options", &self.options)
            .finish_non_exhaustive()
    }
}

/// A file that is removed when it is dropped, unless kept: an upload being received, or one
/// taken by an action.
#[derive(Debug)]
pub struct Removed {
    path: PathBuf,
    name: String,
    kept: bool,
}

impl Removed {
    /// Its path.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The name it came with.
    pub fn name(&self) -> &str {
        &self.name
    }
}

impl Drop for Removed {
    fn drop(&mut self) {
        if !self.kept {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

impl Uploads {
    /// Uploads into `scratch`'s [`FOLDER`], made, and emptied of what an earlier run staged.
    pub fn open(scratch: &Path, options: UploadOptions) -> Result<Self> {
        let dir = scratch.join(FOLDER);
        let failed = |e: std::io::Error| Error::internal(format!("{}: {e}", dir.display()));
        if dir.exists() {
            std::fs::remove_dir_all(&dir).map_err(failed)?;
        }
        std::fs::create_dir_all(&dir).map_err(failed)?;
        Ok(Self {
            dir,
            options,
            staged: Mutex::new(HashMap::new()),
        })
    }

    /// Takes upload `id`: no longer staged, its file removed when what it gives is dropped.
    pub fn take(&self, id: &str) -> Result<Removed> {
        self.sweep();
        let staged = self
            .staged
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(id)
            .ok_or_else(|| {
                Error::not_found(format!(
                    "upload {id}: none is staged by that id; one is used once, and kept a day"
                ))
            })?;
        Ok(Removed {
            path: self.dir.join(id),
            name: staged.name,
            kept: false,
        })
    }

    /// Removes what has been staged longer than it is kept: how many.
    pub fn sweep(&self) -> usize {
        let now = self.options.clock.now().as_duration();
        let mut staged = self.staged.lock().unwrap_or_else(PoisonError::into_inner);
        let old: Vec<String> = staged
            .iter()
            .filter(|(_, s)| now.saturating_sub(s.came.as_duration()) > self.options.keep)
            .map(|(id, _)| id.clone())
            .collect();
        for id in &old {
            staged.remove(id);
            let _ = std::fs::remove_file(self.dir.join(id));
        }
        old.len()
    }

    /// The ids staged.
    pub fn staged(&self) -> Vec<String> {
        let staged = self.staged.lock().unwrap_or_else(PoisonError::into_inner);
        staged.keys().cloned().collect()
    }
}

/// The upload route, for `ThingServerBuilder::merge`.
pub(crate) fn routes(uploads: Arc<Uploads>) -> Router {
    Router::new()
        .route(UPLOADS, post(upload))
        .with_state(uploads)
}

/// The query an upload comes with: its file's name.
#[derive(Debug, Deserialize)]
struct Named {
    name: String,
}

/// Whether `name` may be a file's: neither empty nor longer than 255 bytes; no folder's
/// separator, control character, nor any of `: * ? " < > |`; not ending in a dot or a space;
/// and not one of the names Windows keeps for its devices, `CON`, `PRN`, `AUX`, `NUL`, `COM1`
/// to `COM9` and `LPT1` to `LPT9`, with an extension or without. From Microsoft's *Naming
/// Files, Paths, and Namespaces*.
pub fn check_name(name: &str) -> Result<()> {
    let refused = |why: &str| {
        Err(Error::invalid_argument(format!(
            "a file named {name:?}: {why}"
        )))
    };
    if name.is_empty() || name.len() > 255 {
        return refused("a name is 1 to 255 bytes");
    }
    if name.chars().any(|c| {
        c.is_control() || matches!(c, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
    }) {
        return refused("a name holds no folder, control character, nor any of : * ? \" < > |");
    }
    if name.ends_with(['.', ' ']) {
        return refused("a name doesn't end in a dot or a space");
    }
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    let numbered = |prefix: &str| {
        stem.strip_prefix(prefix)
            .is_some_and(|n| n.len() == 1 && matches!(n.as_bytes()[0], b'1'..=b'9'))
    };
    if matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL") || numbered("COM") || numbered("LPT")
    {
        return refused("Windows keeps that name for a device");
    }
    Ok(())
}

/// An answer of `status`, its error of `kind`.
fn refusal(status: StatusCode, kind: &str, error: String) -> Response {
    (status, Json(json!({ "kind": kind, "error": error }))).into_response()
}

/// `POST /api/v1/uploads?name=…`: the body received into a file of its own, then staged.
async fn upload(
    State(uploads): State<Arc<Uploads>>,
    named: std::result::Result<
        Query<Named>,
        teta_wot::http::axum::extract::rejection::QueryRejection,
    >,
    headers: HeaderMap,
    body: Body,
) -> Response {
    let Ok(Query(Named { name })) = named else {
        return refusal(
            StatusCode::UNPROCESSABLE_ENTITY,
            "invalid_argument",
            "an upload names its file: ?name=".into(),
        );
    };
    if let Err(e) = check_name(&name) {
        return refusal(
            StatusCode::UNPROCESSABLE_ENTITY,
            e.kind().name(),
            e.message().into(),
        );
    }
    let limit = uploads.options.limit;
    let too_large = || {
        refusal(
            StatusCode::PAYLOAD_TOO_LARGE,
            "too_large",
            format!("the file is larger than {limit} bytes"),
        )
    };
    let declared = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok()?.parse::<u64>().ok());
    if declared.is_some_and(|n| n > limit) {
        return too_large();
    }
    // What has stayed too long goes first, then the room is measured.
    let (at, reserve) = (uploads.clone(), uploads.options.reserve);
    let free = tokio::task::spawn_blocking(move || {
        at.sweep();
        crate::host::disk("scratch", &at.dir).map(|d| d.free)
    })
    .await
    .ok()
    .flatten();
    let wanted = reserve.saturating_add(declared.unwrap_or(0));
    if let Some(free) = free
        && free < wanted
    {
        return refusal(
            StatusCode::INSUFFICIENT_STORAGE,
            "no_room",
            format!(
                "the scratch disk has {free} bytes free, and keeps {reserve} free besides the file's"
            ),
        );
    }
    let id = uuid::Uuid::now_v7().to_string();
    let mut file = Removed {
        path: uploads.dir.join(&id),
        name: name.clone(),
        kept: false,
    };
    match receive(&file.path, body, limit).await {
        Ok(bytes) => {
            file.kept = true;
            let came = uploads.options.clock.now();
            uploads
                .staged
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .insert(
                    id.clone(),
                    Staged {
                        name: name.clone(),
                        came,
                    },
                );
            (StatusCode::CREATED, Json(Uploaded { id, name, bytes })).into_response()
        }
        Err(Failed::TooLarge) => too_large(),
        Err(Failed::BrokeOff(why)) => refusal(StatusCode::BAD_REQUEST, "cut_short", why),
        Err(Failed::Disk(why)) => refusal(StatusCode::INTERNAL_SERVER_ERROR, "internal", why),
    }
}

/// Why a body wasn't received.
enum Failed {
    /// It passed the limit.
    TooLarge,
    /// It broke off.
    BrokeOff(String),
    /// It couldn't be written.
    Disk(String),
}

/// Writes `body` to `file`, refusing it once it passes `limit` bytes: its bytes.
async fn receive(file: &Path, body: Body, limit: u64) -> std::result::Result<u64, Failed> {
    use futures_util::StreamExt;
    let disk = |e: std::io::Error| Failed::Disk(format!("{}: {e}", file.display()));
    let mut out = tokio::fs::File::create(file).await.map_err(disk)?;
    let mut stream = body.into_data_stream();
    let mut received = 0_u64;
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(|e| Failed::BrokeOff(format!("the upload broke off: {e}")))?;
        received = received.saturating_add(chunk.len() as u64);
        if received > limit {
            return Err(Failed::TooLarge);
        }
        out.write_all(&chunk).await.map_err(disk)?;
    }
    out.flush().await.map_err(disk)?;
    Ok(received)
}

#[cfg(test)]
mod tests;
