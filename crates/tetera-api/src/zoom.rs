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
//! From P4.08b (ADR-0042), so that a viewer opens whatever a dataset holds:
//!
//! - **A frame of a dataset,** `/api/v1/datasets/{id}/frames/{n}/image.dzi` and its tiles,
//!   developed when it is first asked for, and kept, 2 GiB of them ([`frames`]).
//! - **An image artifact,** by the route a pyramid has.
//! - **Its labels,** `labels.dzi` and `labels_files/{level}/{col}_{row}.png` beside an
//!   artifact's `image.dzi`: each label in its own colour, and nothing where there is none
//!   ([`source`]).
//!
//! axum can't match the end of a path, `{col}_{row}.jpg`, so one route takes the rest of the
//! path and reads it itself. A tile's `Server-Timing` says how long it took, and whether it was
//! kept: `kept`, the tile from the disk; `chunk`, cut from its block kept in memory; `read`,
//! from the pyramid; or `developed`, from a frame that wasn't kept. The DZI file's is `dzi`.

pub mod cache;
pub mod export;
pub mod frames;
pub mod levels;
pub mod look;
pub mod source;

use cache::{Blocks, Tiles, ZoomLimits};
use frames::Frames;
use levels::Levels;
use look::{Look, LookQuery};
use source::{Labels, Source};
use std::path::Path as FsPath;
use std::sync::Arc;
use std::time::Instant;
use teta_wot::http::axum::Router;
use teta_wot::http::axum::extract::rejection::QueryRejection;
use teta_wot::http::axum::extract::{Path, Query, State};
use teta_wot::http::axum::http::{StatusCode, header};
use teta_wot::http::axum::response::{IntoResponse, Response};
use teta_wot::http::axum::routing::get;
use tetera_compute::Compute;
use tetera_core::{Error, ErrorKind, Result};
use tetera_pipeline::Registry;
use tetera_store::Store;
use tetera_store::artifact::kinds::TILE;

use tetera_workflows::develop::{Darkroom, develop};

/// The route: an artifact's DZI file and its tiles, by the rest of the path.
pub const ZOOM: &str = "/api/v1/zoom/{artifact}/{*rest}";

/// The route: a frame's DZI file and its tiles.
pub const FRAME: &str = "/api/v1/datasets/{id}/frames/{index}/{*rest}";

/// The labels' DZI file's name.
pub const LABELS: &str = "labels.dzi";

/// The DZI file's name.
pub const DZI: &str = "image.dzi";

/// A tile's JPEG quality.
pub const QUALITY: u8 = 85;

/// The path of pyramid `artifact`'s DZI file.
pub fn dzi_path(artifact: &str) -> String {
    format!("/api/v1/zoom/{artifact}/{DZI}")
}

/// The path of the DZI file of dataset `id`'s frame `index`.
pub fn frame_dzi_path(id: &str, index: u64) -> String {
    format!("/api/v1/datasets/{id}/frames/{index}/{DZI}")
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
    pyramid: &dyn Source,
    level: u32,
    tile: [u32; 2],
    look: &Look,
    blocks: &Blocks,
) -> Result<(Vec<u8>, bool)> {
    let (image, chunk) = levels.tile(pyramid, level, tile, look, blocks)?;
    Ok((tetera_imaging::jpeg::encode(&image, QUALITY)?, chunk))
}

/// What frames are developed with.
#[derive(Clone)]
pub(crate) struct Developer {
    pub(crate) calibration: Arc<crate::calibration::Calibration>,
    pub(crate) registry: Arc<Registry>,
    pub(crate) compute: Arc<Compute>,
}

/// What the routes reach: the store, what frames are developed with, and what is kept.
#[derive(Clone)]
struct Zoom {
    store: Arc<Store>,
    developer: Developer,
    frames: Arc<Frames>,
    blocks: Arc<Blocks>,
    tiles: Arc<Tiles>,
}

/// The routes, for `ThingServerBuilder::merge`: their tiles kept in `scratch`'s folder
/// [`cache::FOLDER`] and their frames in its [`frames::FOLDER`], each emptied, within `limits`.
pub(crate) fn routes(
    store: Arc<Store>,
    developer: Developer,
    scratch: &FsPath,
    limits: ZoomLimits,
) -> Result<Router> {
    let tiles = Tiles::open(&scratch.join(cache::FOLDER), limits.disk)?;
    let frames = Frames::open(&scratch.join(frames::FOLDER), limits.frames)?;
    let zoom = Zoom {
        store,
        developer,
        frames: Arc::new(frames),
        blocks: Arc::new(Blocks::new(limits.memory)),
        tiles: Arc::new(tiles),
    };
    Ok(Router::new()
        .route(ZOOM, get(serve))
        .route(FRAME, get(serve_frame))
        .with_state(zoom))
}

/// What a path asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wanted {
    /// The DZI file.
    Dzi,
    /// A tile: its level, and its column and row.
    Tile(u32, [u32; 2]),
    /// The labels' DZI file.
    LabelsDzi,
    /// The labels' tile.
    LabelsTile(u32, [u32; 2]),
}

/// What the rest of a path after the artifact's ID asks for: `image.dzi`, or
/// `image_files/{level}/{col}_{row}.jpg`, each number in decimal without a leading 0; or the
/// labels' of each, `labels.dzi` and `labels_files/{level}/{col}_{row}.png`.
pub fn wanted(rest: &str) -> Option<Wanted> {
    let tile = |files: &str, suffix: &str| {
        let (level, file) = rest.strip_prefix(files)?.split_once('/')?;
        let (col, row) = file.strip_suffix(suffix)?.split_once('_')?;
        Some((number(level)?, [number(col)?, number(row)?]))
    };
    match rest {
        DZI => Some(Wanted::Dzi),
        LABELS => Some(Wanted::LabelsDzi),
        _ => tile("image_files/", ".jpg")
            .map(|(level, at)| Wanted::Tile(level, at))
            .or_else(|| {
                tile("labels_files/", ".png").map(|(level, at)| Wanted::LabelsTile(level, at))
            }),
    }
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
    described(size, "jpg")
}

/// The DZI file of a picture of `size`, its tiles in `format`.
fn described(size: [u32; 2], format: &str) -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8"?>"#,
            "\n",
            r#"<Image xmlns="http://schemas.microsoft.com/deepzoom/2008" Format="{}" Overlap="0" TileSize="{}">"#,
            "\n",
            r#"  <Size Width="{}" Height="{}"/>"#,
            "\n</Image>\n"
        ),
        format, TILE, size[0], size[1]
    )
}

/// What a route answers with: its type, its body, and where it came from, as `Server-Timing`
/// names it; or why not.
type Answer = Result<(&'static str, Vec<u8>, &'static str), (StatusCode, String)>;

/// What `e` is over HTTP: 404 for what isn't there, or isn't of its kind; else 500.
fn refused(e: Error) -> (StatusCode, String) {
    let status = match e.kind() {
        ErrorKind::NotFound | ErrorKind::InvalidArgument => StatusCode::NOT_FOUND,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };
    (status, e.to_string())
}

/// Artifact `artifact`'s DZI file or tile, as `wanted` asks.
fn artifact(zoom: &Zoom, artifact: &str, wanted: Wanted, look: LookQuery) -> Answer {
    let pyramid = zoom.store.pyramid(artifact).map_err(refused)?;
    let of = format!("pyramid {artifact}");
    match wanted {
        Wanted::Dzi | Wanted::Tile(..) => picture(zoom, &pyramid, &of, wanted, look),
        Wanted::LabelsDzi | Wanted::LabelsTile(..) => {
            labels(zoom, &Labels::of(pyramid).map_err(refused)?, &of, wanted)
        }
    }
}

/// `picture`'s DZI file or tile, as `wanted` asks, through `look`: a tile kept if it is, and
/// kept once made. `of` names it in an error.
fn picture(zoom: &Zoom, picture: &dyn Source, of: &str, wanted: Wanted, look: LookQuery) -> Answer {
    let look =
        Look::new(look, picture.sample()).map_err(|e| (StatusCode::BAD_REQUEST, e.to_string()))?;
    let levels = Levels::new(picture.levels()).map_err(refused)?;
    let Wanted::Tile(level, tile) = wanted else {
        let dzi = dzi(levels.size(levels.top()));
        return Ok(("application/xml", dzi.into_bytes(), "dzi"));
    };
    let refused = |e: Error| refused(e.context(of));
    levels.check(level, tile).map_err(refused)?;
    let key = (picture.id().to_owned(), look.key(), level, tile);
    if let Some(jpeg) = zoom.tiles.get(&key) {
        return Ok(("image/jpeg", jpeg, "kept"));
    }
    let (jpeg, chunk) =
        encoded(&levels, picture, level, tile, &look, &zoom.blocks).map_err(refused)?;
    // A tile that can't be kept is still served.
    if let Err(e) = zoom.tiles.put(key, &jpeg) {
        tracing::warn!("a deep-zoom tile isn't kept: {e}");
    }
    Ok(("image/jpeg", jpeg, if chunk { "chunk" } else { "read" }))
}

/// `labels`' DZI file or tile, as `wanted` asks: no look changes a label's colour, and a tile
/// is cut from its block alone, which is kept.
fn labels(zoom: &Zoom, labels: &Labels, of: &str, wanted: Wanted) -> Answer {
    let levels = Levels::new(labels.levels()).map_err(refused)?;
    let Wanted::LabelsTile(level, tile) = wanted else {
        let dzi = described(levels.size(levels.top()), "png");
        return Ok(("application/xml", dzi.into_bytes(), "dzi"));
    };
    let refused = |e: Error| refused(e.context(of));
    let (cut, chunk) = levels
        .part(labels, level, tile, &zoom.blocks)
        .map_err(refused)?;
    let png = source::png(&cut.block, cut.at, cut.size).map_err(refused)?;
    Ok(("image/png", png, if chunk { "chunk" } else { "read" }))
}

/// What a path asks for, and the look in its query, or why they aren't a picture's: a 404 for
/// a path that is neither a DZI file nor a tile, and a 400 for a look that isn't one.
fn read(
    rest: &str,
    query: Result<Query<LookQuery>, QueryRejection>,
) -> Result<(Wanted, LookQuery), (StatusCode, String)> {
    let Some(wanted) = wanted(rest) else {
        return Err((
            StatusCode::NOT_FOUND,
            format!(
                "{rest:?} is neither the DZI file, {DZI}, nor a tile, image_files/{{level}}/{{col}}_{{row}}.jpg"
            ),
        ));
    };
    let Ok(Query(look)) = query else {
        let why = "the query takes black, white and gamma, each a number";
        return Err((StatusCode::BAD_REQUEST, why.to_owned()));
    };
    Ok((wanted, look))
}

/// What `work` answers, off the async threads, with how long it has taken since `began`, and
/// `from` in place of where it says it came from, if given.
async fn answered(
    began: Instant,
    from: Option<&'static str>,
    work: impl FnOnce() -> Answer + Send + 'static,
) -> Response {
    match tokio::task::spawn_blocking(work).await {
        Ok(Ok((kind, body, found))) => {
            let took = began.elapsed().as_secs_f64() * 1e3;
            let from = from.unwrap_or(found);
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

/// Artifact `id`'s DZI file or a tile, as the rest of the path asks: a 404 for a path that is
/// neither, an artifact that isn't a finished pyramid or image, or a tile past the edge; a 400
/// for a look that isn't one.
async fn serve(
    State(zoom): State<Zoom>,
    Path((id, rest)): Path<(String, String)>,
    query: Result<Query<LookQuery>, QueryRejection>,
) -> Response {
    let began = Instant::now();
    match read(&rest, query) {
        Ok((wanted, look)) => {
            answered(began, None, move || artifact(&zoom, &id, wanted, look)).await
        }
        Err(why) => why.into_response(),
    }
}

/// The DZI file or a tile of dataset `id`'s frame `index`, developed if it isn't kept, and
/// refused as an artifact's is; a frame has no labels.
async fn serve_frame(
    State(zoom): State<Zoom>,
    Path((id, index, rest)): Path<(String, String, String)>,
    query: Result<Query<LookQuery>, QueryRejection>,
) -> Response {
    let began = Instant::now();
    let (wanted, look) = match read(&rest, query) {
        Ok((Wanted::LabelsDzi | Wanted::LabelsTile(..), _)) => {
            return (StatusCode::NOT_FOUND, "a frame has no labels").into_response();
        }
        Ok(asked) => asked,
        Err(why) => return why.into_response(),
    };
    let Some(index) = number(&index).map(u64::from) else {
        let why = format!("{index:?} isn't a frame's number, from 0");
        return (StatusCode::NOT_FOUND, why).into_response();
    };
    // A dataset deleted has its frames left until they are dropped, but never served.
    if let Err(e) = zoom.store.dataset(&id) {
        return refused(e).into_response();
    }
    let of = format!("dataset {id}'s frame {index}");
    let Zoom {
        store, developer, ..
    } = zoom.clone();
    let key = (id.clone(), index);
    let frame = zoom.frames.get(key, move || {
        let rig = Darkroom {
            store: &store,
            calibrations: Some(developer.calibration.store()),
            registry: &developer.registry,
            compute: &developer.compute,
        };
        develop(rig, &id, index)
    });
    match frame.await {
        Ok((frame, kept)) => {
            let from = (!kept).then_some("developed");
            answered(began, from, move || {
                picture(&zoom, &*frame, &of, wanted, look)
            })
            .await
        }
        Err(e) => refused(e).into_response(),
    }
}

#[cfg(test)]
mod tests;
