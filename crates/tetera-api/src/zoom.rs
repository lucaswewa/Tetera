//! Deep zoom (P3.03a, ADR-0032): any pyramid, opened in a browser a tile at a time, in Deep
//! Zoom's format.
//!
//! - **`/api/v1/zoom/{artifact}/image.dzi`,** the DZI file: the picture's size, and its tiles'.
//! - **`…/image_files/{level}/{col}_{row}.jpg`,** a tile: 256 pixels square but at the right
//!   and bottom edges, with no overlap, in JPEG at quality 85. Deep Zoom's levels are matched to
//!   the pyramid's, and those it lacks made by averaging ([`levels`]).
//! - **The look,** in the query of both: `black`, `white` and `gamma`, for 16-bit and float
//!   pyramids above all ([`look`]).
//! - **An artifact is found by its ID alone,** without its dataset.
//!
//! - **What is kept** ([`cache`], P3.03a′): decoded blocks in memory, 256 MiB, and tiles on the
//!   scratch disk, 2 GiB, those used least lately dropped first.
//! - **A pyramid exported** as Deep Zoom's files, in a zip ([`export`], P3.03b): the same
//!   tiles, byte for byte.
//!
//! axum can't match the end of a path, `{col}_{row}.jpg`, so one route takes the rest of the
//! path and reads it itself. A tile's `Server-Timing` says how long it took, and whether it was
//! kept: `kept`, the tile from the disk; `chunk`, cut from its block kept in memory; or `read`,
//! from the pyramid. The DZI file's is `dzi`.

pub mod cache;
pub mod export;
pub mod levels;
pub mod look;

use cache::{Blocks, Tiles, ZoomLimits};
use levels::Levels;
use look::{Look, LookQuery};
use std::path::Path as FsPath;
use std::sync::Arc;
use std::time::Instant;
use teta_wot::http::axum::Router;
use teta_wot::http::axum::extract::rejection::QueryRejection;
use teta_wot::http::axum::extract::{Path, Query, State};
use teta_wot::http::axum::http::{StatusCode, header};
use teta_wot::http::axum::response::{IntoResponse, Response};
use teta_wot::http::axum::routing::get;
use tetera_core::{ErrorKind, Result};
use tetera_store::Store;
use tetera_store::artifact::kinds::TILE;

/// The route: an artifact's DZI file and its tiles, by the rest of the path.
pub const ZOOM: &str = "/api/v1/zoom/{artifact}/{*rest}";

/// The DZI file's name.
pub const DZI: &str = "image.dzi";

/// A tile's JPEG quality.
pub const QUALITY: u8 = 85;

/// The path of pyramid `artifact`'s DZI file.
pub fn dzi_path(artifact: &str) -> String {
    format!("/api/v1/zoom/{artifact}/{DZI}")
}

/// The path of pyramid `artifact`'s tile `[col, row]` of Deep Zoom's level `level`.
pub fn tile_path(artifact: &str, level: u32, tile: [u32; 2]) -> String {
    format!("/api/v1/zoom/{artifact}/{}", tile_file(level, tile))
}

/// Tile `[col, row]` of Deep Zoom's level `level`, beside the DZI file.
pub fn tile_file(level: u32, [col, row]: [u32; 2]) -> String {
    format!("image_files/{level}/{col}_{row}.jpg")
}

/// Tile `tile` of `level` of `pyramid`, of Deep Zoom's `levels`, through `look`, as its JPEG,
/// its block from `blocks` if it is kept there: whether it was. The route and the export both
/// make tiles so, so they are the same bytes.
pub fn encoded(
    levels: &Levels,
    pyramid: &tetera_store::PyramidReader,
    level: u32,
    tile: [u32; 2],
    look: &Look,
    blocks: &Blocks,
) -> Result<(Vec<u8>, bool)> {
    let (image, chunk) = levels.tile(pyramid, level, tile, look, blocks)?;
    Ok((tetera_imaging::jpeg::encode(&image, QUALITY)?, chunk))
}

/// What the route reaches: the store, and what is kept.
#[derive(Debug, Clone)]
struct Zoom {
    store: Arc<Store>,
    blocks: Arc<Blocks>,
    tiles: Arc<Tiles>,
}

/// The routes, for `ThingServerBuilder::merge`: their tiles kept in `scratch`'s folder
/// [`cache::FOLDER`], emptied, within `limits`.
pub(crate) fn routes(store: Arc<Store>, scratch: &FsPath, limits: ZoomLimits) -> Result<Router> {
    let tiles = Tiles::open(&scratch.join(cache::FOLDER), limits.disk)?;
    let zoom = Zoom {
        store,
        blocks: Arc::new(Blocks::new(limits.memory)),
        tiles: Arc::new(tiles),
    };
    Ok(Router::new().route(ZOOM, get(serve)).with_state(zoom))
}

/// What a path asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wanted {
    /// The DZI file.
    Dzi,
    /// A tile: its level, and its column and row.
    Tile(u32, [u32; 2]),
}

/// What the rest of a path after the artifact's ID asks for: `image.dzi`, or
/// `image_files/{level}/{col}_{row}.jpg`, each number in decimal without a leading 0.
pub fn wanted(rest: &str) -> Option<Wanted> {
    if rest == DZI {
        return Some(Wanted::Dzi);
    }
    let (level, file) = rest.strip_prefix("image_files/")?.split_once('/')?;
    let (col, row) = file.strip_suffix(".jpg")?.split_once('_')?;
    Some(Wanted::Tile(number(level)?, [number(col)?, number(row)?]))
}

/// `s` as a number: only digits, and no 0 before the others.
fn number(s: &str) -> Option<u32> {
    let digits = !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !digits || (s.len() > 1 && s.starts_with('0')) {
        return None;
    }
    s.parse().ok()
}

/// The DZI file of a picture of `size`: its tiles 256 square, with no overlap, in JPEG.
pub fn dzi(size: [u32; 2]) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8"?>"#,
            "\n",
            r#"<Image xmlns="http://schemas.microsoft.com/deepzoom/2008" Format="jpg" Overlap="0" TileSize="{}">"#,
            "\n",
            r#"  <Size Width="{}" Height="{}"/>"#,
            "\n</Image>\n"
        ),
        TILE, size[0], size[1]
    )
}

/// What a route answers with: its type, its body, and where it came from, as `Server-Timing`
/// names it; or why not.
type Answer = Result<(&'static str, Vec<u8>, &'static str), (StatusCode, String)>;

/// Pyramid `artifact`'s DZI file or tile, as `wanted` asks, through `look`: a tile kept if it
/// is, and kept once made.
fn answer(zoom: &Zoom, artifact: &str, wanted: Wanted, look: LookQuery) -> Answer {
    let failed = |status: StatusCode| move |e: tetera_core::Error| (status, e.to_string());
    let pyramid = zoom.store.pyramid(artifact).map_err(|e| match e.kind() {
        ErrorKind::NotFound | ErrorKind::InvalidArgument => (StatusCode::NOT_FOUND, e.to_string()),
        _ => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    })?;
    let look = Look::new(look, pyramid.sample()).map_err(failed(StatusCode::BAD_REQUEST))?;
    let levels =
        Levels::new(pyramid.levels()).map_err(failed(StatusCode::INTERNAL_SERVER_ERROR))?;
    match wanted {
        Wanted::Dzi => Ok((
            "application/xml",
            dzi(levels.size(levels.top())).into_bytes(),
            "dzi",
        )),
        Wanted::Tile(level, tile) => {
            let refused = |e: tetera_core::Error| match e.kind() {
                ErrorKind::NotFound => (StatusCode::NOT_FOUND, format!("pyramid {artifact}: {e}")),
                _ => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
            };
            levels.check(level, tile).map_err(refused)?;
            let key = (artifact.to_owned(), look.key(), level, tile);
            if let Some(jpeg) = zoom.tiles.get(&key) {
                return Ok(("image/jpeg", jpeg, "kept"));
            }
            let (jpeg, chunk) =
                encoded(&levels, &pyramid, level, tile, &look, &zoom.blocks).map_err(refused)?;
            // A tile that can't be kept is still served.
            if let Err(e) = zoom.tiles.put(key, &jpeg) {
                tracing::warn!("a deep-zoom tile isn't kept: {e}");
            }
            Ok(("image/jpeg", jpeg, if chunk { "chunk" } else { "read" }))
        }
    }
}

/// Pyramid `artifact`'s DZI file or a tile, as the rest of the path asks: a 404 for a path that
/// is neither, an artifact that isn't a finished pyramid, or a tile past the edge; a 400 for a
/// look that isn't one.
async fn serve(
    State(zoom): State<Zoom>,
    Path((artifact, rest)): Path<(String, String)>,
    query: Result<Query<LookQuery>, QueryRejection>,
) -> Response {
    let began = Instant::now();
    let Some(wanted) = wanted(&rest) else {
        return (
            StatusCode::NOT_FOUND,
            format!(
                "{rest:?} is neither the DZI file, {DZI}, nor a tile, image_files/{{level}}/{{col}}_{{row}}.jpg"
            ),
        )
            .into_response();
    };
    let Ok(Query(look)) = query else {
        return (
            StatusCode::BAD_REQUEST,
            "the query takes black, white and gamma, each a number",
        )
            .into_response();
    };
    match tokio::task::spawn_blocking(move || answer(&zoom, &artifact, wanted, look)).await {
        Ok(Ok((kind, body, from))) => {
            let took = began.elapsed().as_secs_f64() * 1e3;
            (
                [
                    (header::CONTENT_TYPE, kind.to_owned()),
                    (header::CACHE_CONTROL, "max-age=3600".to_owned()),
                    (
                        header::HeaderName::from_static("server-timing"),
                        format!("{from};dur={took:.3}"),
                    ),
                ],
                body,
            )
                .into_response()
        }
        Ok(Err(refused)) => refused.into_response(),
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

#[cfg(test)]
mod tests;
