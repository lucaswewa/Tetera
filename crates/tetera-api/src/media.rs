//! Tetera's own routes (ADR-0017, ADR-0019), merged in front of the Things': the preview as
//! MJPEG, a session of its own for each viewer; the `live-view` page; a dataset's thumbnail;
//! a dataset's files, its exports among them, to download (P1.19c); and the log's files
//! (P1.20b).

use crate::instrument::Instrument;
use crate::preview::{PreviewThing, Slot};
use serde::Deserialize;
use std::sync::Arc;
use teta_wot::http::ShutdownToken;
use teta_wot::http::axum::Router;
use teta_wot::http::axum::body::{Body, Bytes};
use teta_wot::http::axum::extract::rejection::QueryRejection;
use teta_wot::http::axum::extract::{Path, Query, State};
use teta_wot::http::axum::http::{StatusCode, header};
use teta_wot::http::axum::response::{Html, IntoResponse, Response};
use teta_wot::http::axum::routing::get;
use tetera_acquire::{PreviewParams, Session};
use tetera_core::ErrorKind;
use tetera_store::Store;

/// The MJPEG stream's path.
pub const MJPEG: &str = "/api/v1/preview/mjpeg";

/// The live-view page's path.
pub const LIVE_VIEW: &str = "/live-view";

/// A dataset's thumbnail's route.
pub const THUMBNAIL: &str = "/api/v1/datasets/{id}/thumbnail.jpg";

/// Dataset `id`'s thumbnail's path.
pub fn thumbnail_path(id: &str) -> String {
    THUMBNAIL.replace("{id}", id)
}

/// A dataset's files' route, each by its path in the dataset's folder.
pub const FILES: &str = "/api/v1/datasets/{id}/files/{*path}";

/// The path to download dataset `id`'s file `path`, as its files list it.
pub fn file_path(id: &str, path: &str) -> String {
    FILES.replace("{id}", id).replace("{*path}", path)
}

/// The log's files' route, each by its name (P1.20b).
pub const LOG_FILES: &str = "/api/v1/logs/files/{name}";

/// A file's bytes a part of its download.
const CHUNK: usize = 1 << 20;

/// The parts' boundary.
pub const BOUNDARY: &str = "tetera-frame";

/// The page: plain HTML and JavaScript, no framework.
const PAGE: &str = include_str!("live-view.html");

/// What the routes reach.
#[derive(Clone)]
struct Media {
    instrument: Arc<Instrument>,
    preview: Arc<PreviewThing>,
    store: Arc<Store>,
    logs: tetera_log::LogHandle,
}

/// What an MJPEG viewer asks for in its query; the rest is the preview's defaults.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct MjpegQuery {
    width: Option<u32>,
    height: Option<u32>,
    quality: Option<u8>,
    max_rate: Option<f64>,
    recipe: Option<String>,
}

/// An MJPEG viewer's preview: its query over the preview's defaults.
fn mjpeg_params(query: MjpegQuery, defaults: PreviewParams) -> PreviewParams {
    PreviewParams {
        width: query.width.unwrap_or(defaults.width),
        height: query.height.unwrap_or(defaults.height),
        quality: query.quality.unwrap_or(defaults.quality),
        max_rate: query.max_rate.unwrap_or(defaults.max_rate),
        recipe: query.recipe.or(defaults.recipe.clone()),
        ..defaults
    }
}

/// The routes, for `ThingServerBuilder::merge`.
pub(crate) fn routes(
    instrument: Arc<Instrument>,
    preview: Arc<PreviewThing>,
    store: Arc<Store>,
    logs: tetera_log::LogHandle,
) -> Router {
    Router::new()
        .route(MJPEG, get(mjpeg))
        .route(LIVE_VIEW, get(|| async { Html(PAGE) }))
        .route(THUMBNAIL, get(thumbnail))
        .route(FILES, get(file))
        .route(LOG_FILES, get(log_file))
        .with_state(Media {
            instrument,
            preview,
            store,
            logs,
        })
}

/// Dataset `id`'s thumbnail, a JPEG: a 404 for one that isn't there, a 409 for one being
/// written.
async fn thumbnail(State(media): State<Media>, Path(id): Path<String>) -> Response {
    let store = media.store.clone();
    match tokio::task::spawn_blocking(move || store.thumbnail(&id)).await {
        Ok(Ok(jpeg)) => (
            [
                (header::CONTENT_TYPE, "image/jpeg"),
                (header::CACHE_CONTROL, "max-age=3600"),
            ],
            jpeg,
        )
            .into_response(),
        Ok(Err(e)) => {
            let status = match e.kind() {
                ErrorKind::NotFound => StatusCode::NOT_FOUND,
                ErrorKind::Busy => StatusCode::CONFLICT,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            };
            (status, e.to_string()).into_response()
        }
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

/// Dataset `id`'s file `path`, as its files list it, or one in an OME-Zarr folder that they
/// list, streamed a mebibyte at a time: a 404 for any other or a folder, a 409 for a dataset being written.
async fn file(State(media): State<Media>, Path((id, path)): Path<(String, String)>) -> Response {
    let store = media.store.clone();
    match tokio::task::spawn_blocking(move || store.file_path(&id, &path)).await {
        Ok(Ok(found)) => stream(&found, kind_of(&found)).await,
        Ok(Err(e)) => {
            let status = match e.kind() {
                ErrorKind::NotFound => StatusCode::NOT_FOUND,
                ErrorKind::Busy => StatusCode::CONFLICT,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            };
            (status, e.to_string()).into_response()
        }
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

/// The log's file `name`, as the `logs` Thing lists it, streamed: a 404 for one it doesn't
/// list.
async fn log_file(State(media): State<Media>, Path(name): Path<String>) -> Response {
    match media.logs.file_path(&name) {
        // JSON lines, rotated or not, `tetera.log.1` as much as `tetera.log`: plain text.
        Some(found) => stream(&found, "text/plain; charset=utf-8").await,
        None => (
            StatusCode::NOT_FOUND,
            format!("the log has no file {name:?}"),
        )
            .into_response(),
    }
}

/// A dataset's file's type, by its extension.
fn kind_of(path: &std::path::Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()) {
        Some("tif" | "tiff") => "image/tiff",
        Some("png") => "image/png",
        Some("jpg") => "image/jpeg",
        Some("json") => "application/json",
        Some("csv") => "text/csv; charset=utf-8",
        Some("md") => "text/markdown; charset=utf-8",
        Some("html") => "text/html; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// The file at `found`, streamed a mebibyte at a time, its type `kind`, and its length and
/// name, in its headers.
async fn stream(found: &std::path::Path, kind: &str) -> Response {
    let opened = match tokio::fs::File::open(found).await {
        Ok(f) => f,
        Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    };
    let length = opened.metadata().await.map(|m| m.len()).unwrap_or(0);
    let name = found
        .file_name()
        .map(|n| n.to_string_lossy().replace('"', ""))
        .unwrap_or_default();
    let chunks = futures_util::stream::unfold(opened, |mut f| async move {
        use tokio::io::AsyncReadExt;
        let mut buf = vec![0; CHUNK];
        match f.read(&mut buf).await {
            Ok(0) => None,
            Ok(n) => {
                buf.truncate(n);
                Some((Ok::<_, std::io::Error>(Bytes::from(buf)), f))
            }
            Err(e) => Some((Err(e), f)),
        }
    });
    (
        [
            (header::CONTENT_TYPE, kind.to_string()),
            (header::CONTENT_LENGTH, length.to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{name}\""),
            ),
        ],
        Body::from_stream(chunks),
    )
        .into_response()
}

/// A session that stops off the async threads when its viewer goes.
struct Running(Option<Session>);

impl Drop for Running {
    fn drop(&mut self) {
        if let Some(session) = self.0.take() {
            match tokio::runtime::Handle::try_current() {
                Ok(handle) => drop(handle.spawn_blocking(move || session.stop())),
                Err(_) => session.stop(),
            }
        }
    }
}

/// The preview as `multipart/x-mixed-replace`, each part a JPEG, as fast as the viewer takes
/// them, up to its rate: a session of its own, which ends when the viewer goes or the server
/// shuts down.
async fn mjpeg(
    State(media): State<Media>,
    shutdown: ShutdownToken,
    query: Result<Query<MjpegQuery>, QueryRejection>,
) -> Response {
    let Ok(Query(query)) = query else {
        return (
            StatusCode::BAD_REQUEST,
            "the query takes width, height, quality, max_rate and recipe",
        )
            .into_response();
    };
    let params = mjpeg_params(query, media.preview.defaults());
    let slot = Arc::new(Slot::default());
    let into = slot.clone();
    let session = match Session::start_with(
        &media.instrument.bus,
        media.instrument.previews.clone(),
        media.instrument.registry(),
        params,
        move |p| into.put(p),
    ) {
        Ok(session) => {
            session.share_uploads(media.instrument.uploads.clone());
            session.set_calibration(Some(media.instrument.calibration_source()));
            session.set_recipes(Some(media.instrument.recipe_source()));
            Running(Some(session))
        }
        Err(e) => return (StatusCode::BAD_REQUEST, e.to_string()).into_response(),
    };
    let parts = futures_util::stream::unfold(
        (slot, session, shutdown),
        |(slot, session, shutdown)| async move {
            loop {
                if shutdown.is_shutting_down() {
                    return None;
                }
                if let Some(p) = slot.take() {
                    let part = Ok::<_, std::convert::Infallible>(part(&p.jpeg));
                    return Some((part, (slot, session, shutdown)));
                }
                tokio::select! {
                    () = slot.ready.notified() => {}
                    () = shutdown.cancelled() => return None,
                }
            }
        },
    );
    (
        [
            (
                header::CONTENT_TYPE,
                format!("multipart/x-mixed-replace; boundary={BOUNDARY}"),
            ),
            (header::CACHE_CONTROL, "no-store".to_string()),
        ],
        Body::from_stream(parts),
    )
        .into_response()
}

/// One part: its boundary, its headers, the JPEG, and a line's end.
fn part(jpeg: &[u8]) -> Bytes {
    let mut b = format!(
        "--{BOUNDARY}\r\nContent-Type: image/jpeg\r\nContent-Length: {}\r\n\r\n",
        jpeg.len()
    )
    .into_bytes();
    b.extend_from_slice(jpeg);
    b.extend_from_slice(b"\r\n");
    Bytes::from(b)
}

#[cfg(test)]
mod params_tests {
    use super::*;

    #[test]
    fn an_mjpeg_viewers_query_overrides_the_defaults_its_recipe_among_them() {
        let query: MjpegQuery =
            serde_json::from_value(serde_json::json!({ "width": 320, "recipe": "inverted_view" }))
                .unwrap();
        let params = mjpeg_params(query, PreviewParams::default());
        assert_eq!((params.width, params.height), (320, 1_280));
        assert_eq!(params.recipe.as_deref(), Some("inverted_view"));
        let defaults = PreviewParams {
            recipe: Some("kept".into()),
            ..PreviewParams::default()
        };
        let none: MjpegQuery = serde_json::from_value(serde_json::json!({})).unwrap();
        assert_eq!(mjpeg_params(none, defaults).recipe.as_deref(), Some("kept"));
    }
}
