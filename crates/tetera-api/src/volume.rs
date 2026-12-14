//! Volumes over HTTP (P3.07a′, ADR-0033): any volume, as slices and boxes of voxels that VTK.js
//! can draw.
//!
//! - **`/api/v1/volume/{artifact}/meta`:** its levels, channels, samples and voxel size, in
//!   JSON ([`Meta`]).
//! - **`…/slice`:** a slice along `axis`, `x`, `y` or `z`, at `at`, of level `level`, 0 by
//!   default, `at` in the level's voxels ([`SliceQuery`]).
//! - **`…/brick`:** a box of the finest level's voxels, `x`, `y` and `z` its corner, 0 by
//!   default, and `w`, `h` and `d` its size, to the volume's far side by default; cut at the
//!   volume's edge, and served at the finest level that holds it in `voxels` or fewer, 256³ by
//!   default and 512³ at most ([`BrickQuery`]).
//! - **Slices and bricks are binary:** a header of 64 bytes ([`Header`]), then the voxels, x
//!   first, then y, then z, a voxel's channels together. They are 8-bit by default, through a
//!   look, `black`, `white` and `gamma`, as deep zoom's; with `raw=true`, the volume's own
//!   samples, little-endian.
//! - **An artifact is found by its ID alone.** A 404 for what isn't a finished volume; a 400
//!   for a query that isn't one, or a slice or box that isn't in the volume.
//! - **An image of one channel is a volume of one plane** (P4.10c″): a depth map's heights, as
//!   they are with `raw=true`, its plane's depth not known. One in colour is a 404.
//!
//! The voxels are read a plane at a time, the planes in parallel, each into its place in the
//! answer: a brick holds no more than its answer and a plane a thread. Each answer's
//! `Server-Timing` says how long it took.
//!
//! **Bricks are made [`BRICKS_AT_ONCE`] at a time** (P4.10c): two of 512³ in colour hold 806 MB.
//! Beyond that, a brick waits its turn; one given up while it waits is never made.

use crate::zoom::look::{Look, LookQuery};
use rayon::prelude::*;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;
use teta_wot::http::axum::Router;
use teta_wot::http::axum::extract::rejection::QueryRejection;
use teta_wot::http::axum::extract::{Path, Query, State};
use teta_wot::http::axum::http::{StatusCode, header};
use teta_wot::http::axum::response::{IntoResponse, Response};
use teta_wot::http::axum::routing::get;
use tetera_core::{Error, ErrorKind, Result};
use tetera_store::artifact::kinds::{SampleType, VolumeLevel};
use tetera_store::{Pixels, Store, VolumeReader};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};

/// The routes, by what follows the artifact's ID.
pub const META: &str = "/api/v1/volume/{artifact}/meta";
/// A slice.
pub const SLICE: &str = "/api/v1/volume/{artifact}/slice";
/// A brick.
pub const BRICK: &str = "/api/v1/volume/{artifact}/brick";

/// A brick's voxels by default: 256³.
pub const VOXELS: u64 = 1 << 24;
/// A brick's voxels at most: 512³.
pub const MOST_VOXELS: u64 = 1 << 27;

/// Bricks made at once (P4.10c): beyond them, a brick waits its turn.
pub const BRICKS_AT_ONCE: usize = 2;

/// The header's first four bytes.
pub const MAGIC: [u8; 4] = *b"TVOL";
/// The header's version.
pub const VERSION: u16 = 1;
/// The header's length, bytes.
pub const HEADER: usize = 64;

/// The path of volume `artifact`'s `route`: `meta`, `slice` or `brick`.
pub fn volume_path(artifact: &str, route: &str) -> String {
    format!("/api/v1/volume/{artifact}/{route}")
}

/// What a volume is, as `meta` gives it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Meta {
    /// Its ID.
    pub id: String,
    /// Its channels: 1 or 3.
    pub channels: u8,
    /// Its samples' type.
    pub sample: SampleType,
    /// A voxel's side at the finest level, µm, if it is known.
    pub pixel_size_um: Option<f64>,
    /// A voxel's depth at the finest level, µm, if it is known.
    pub z_step_um: Option<f64>,
    /// Its levels, the finest first: each one's size, and its scale against the finest.
    pub levels: Vec<VolumeLevel>,
}

/// What comes before a slice's or a brick's voxels: 64 bytes, little-endian.
///
/// | Bytes | What |
/// |---|---|
/// | 0–3 | `TVOL` |
/// | 4–5 | the version, 1 |
/// | 6 | the samples: 0 for 8 bits, 1 for 16, 2 for 32-bit floats |
/// | 7 | the channels, 1 or 3 |
/// | 8–11 | the level |
/// | 12–23 | the voxels' width, height and depth |
/// | 24–35 | where they are in the level: its x, y and z |
/// | 36–47 | the level's scale against the finest, along x, y and z |
/// | 48–59 | a voxel's width, height and depth at the level, µm, as 32-bit floats; 0 where it isn't known |
/// | 60–63 | 0 |
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Header {
    /// The samples' type.
    pub sample: SampleType,
    /// The channels.
    pub channels: u8,
    /// The level.
    pub level: u32,
    /// The voxels' width, height and depth.
    pub size: [u32; 3],
    /// Where they are in the level.
    pub at: [u32; 3],
    /// The level's scale against the finest.
    pub scale: [u32; 3],
    /// A voxel's width, height and depth at the level, µm; 0 where it isn't known.
    pub voxel_um: [f32; 3],
}

impl Header {
    /// Its 64 bytes.
    pub fn to_bytes(&self) -> [u8; HEADER] {
        let mut bytes = [0; HEADER];
        bytes[..4].copy_from_slice(&MAGIC);
        bytes[4..6].copy_from_slice(&VERSION.to_le_bytes());
        bytes[6] = match self.sample {
            SampleType::U8 => 0,
            SampleType::U16 => 1,
            SampleType::F32 => 2,
        };
        bytes[7] = self.channels;
        bytes[8..12].copy_from_slice(&self.level.to_le_bytes());
        let words = self.size.iter().chain(&self.at).chain(&self.scale);
        for (k, word) in words.enumerate() {
            bytes[12 + 4 * k..][..4].copy_from_slice(&word.to_le_bytes());
        }
        for (k, um) in self.voxel_um.iter().enumerate() {
            bytes[48 + 4 * k..][..4].copy_from_slice(&um.to_le_bytes());
        }
        bytes
    }

    /// From the first 64 of `bytes`: refused unless they begin with `TVOL` and version 1.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self> {
        let refused = |why: &str| Error::invalid_argument(format!("not a volume's header: {why}"));
        let bytes = bytes
            .get(..HEADER)
            .ok_or_else(|| refused("fewer than 64 bytes"))?;
        if bytes[..4] != MAGIC {
            return Err(refused("it doesn't begin with TVOL"));
        }
        let version = u16::from_le_bytes([bytes[4], bytes[5]]);
        if version != VERSION {
            return Err(refused(&format!("version {version}, not {VERSION}")));
        }
        let sample = match bytes[6] {
            0 => SampleType::U8,
            1 => SampleType::U16,
            2 => SampleType::F32,
            n => return Err(refused(&format!("samples of code {n}"))),
        };
        let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap_or_default());
        let words = |from: usize| [0, 1, 2].map(|k| word(from + 4 * k));
        Ok(Self {
            sample,
            channels: bytes[7],
            level: word(8),
            size: words(12),
            at: words(24),
            scale: words(36),
            voxel_um: words(48).map(f32::from_bits),
        })
    }
}

/// An axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum Axis {
    /// Across.
    X,
    /// Down.
    Y,
    /// Deep.
    Z,
}

impl Axis {
    /// Its name: `x`, `y` or `z`.
    pub fn name(self) -> &'static str {
        match self {
            Self::X => "x",
            Self::Y => "y",
            Self::Z => "z",
        }
    }
}

/// A slice's query.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SliceQuery {
    /// The axis it is across.
    pub axis: Axis,
    /// Where along it, in the level's voxels.
    pub at: u32,
    /// The level: 0, the finest, by default.
    #[serde(default)]
    pub level: u32,
    /// The volume's own samples, not 8 bits through the look.
    #[serde(default)]
    pub raw: bool,
    /// The look's black.
    pub black: Option<f64>,
    /// The look's white.
    pub white: Option<f64>,
    /// The look's γ.
    pub gamma: Option<f64>,
}

/// A brick's query: its box in the finest level's voxels.
#[derive(Debug, Default, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BrickQuery {
    /// Its corner's x: 0 by default.
    #[serde(default)]
    pub x: u32,
    /// Its corner's y.
    #[serde(default)]
    pub y: u32,
    /// Its corner's z.
    #[serde(default)]
    pub z: u32,
    /// Its width: to the volume's far side by default.
    pub w: Option<u32>,
    /// Its height.
    pub h: Option<u32>,
    /// Its depth.
    pub d: Option<u32>,
    /// The most voxels it may be served in: 256³ by default, 512³ at most.
    pub voxels: Option<u64>,
    /// The volume's own samples, not 8 bits through the look.
    #[serde(default)]
    pub raw: bool,
    /// The look's black.
    pub black: Option<f64>,
    /// The look's white.
    pub white: Option<f64>,
    /// The look's γ.
    pub gamma: Option<f64>,
}

/// The box of `size` at `at` in the finest level's voxels, cut at the edge of a volume of
/// `whole`: none if nothing of it is in the volume. A side not given goes to the far side.
pub fn cut(at: [u32; 3], size: [Option<u32>; 3], whole: [u32; 3]) -> Option<([u32; 3], [u32; 3])> {
    let mut cut = [0; 3];
    for i in 0..3 {
        // Nothing left past the edge, or nothing asked for, is none.
        let room = whole[i].checked_sub(at[i])?;
        cut[i] = size[i].unwrap_or(room).min(room);
        if cut[i] == 0 {
            return None;
        }
    }
    Some((at, cut))
}

/// The finest of `levels` that holds the box of `size` at `at`, in the finest level's voxels,
/// in `voxels` or fewer: its index, and the box in its own voxels, each end rounded out.
pub fn level_for(
    levels: &[VolumeLevel],
    at: [u32; 3],
    size: [u32; 3],
    voxels: u64,
) -> Option<(usize, [u32; 3], [u32; 3])> {
    levels.iter().enumerate().find_map(|(k, level)| {
        let mut from = [0; 3];
        let mut to = [0; 3];
        for i in 0..3 {
            let scale = level.scale[i];
            from[i] = at[i] / scale;
            to[i] = (at[i] + size[i]).div_ceil(scale).min(level.size[i]);
        }
        let boxed = [0, 1, 2].map(|i| to[i] - from[i]);
        let n: u64 = boxed.iter().map(|&n| u64::from(n)).product();
        (n <= voxels).then_some((k, from, boxed))
    })
}

/// How samples are shown: through a look, to 8 bits, every value of an integer type looked up,
/// or as they are.
enum Shown {
    /// 8 bits: the look, and for integers each value shown.
    Look(Look, Vec<u8>),
    /// As they are.
    Raw,
}

impl Shown {
    fn new(raw: bool, look: LookQuery, sample: SampleType) -> Result<Self> {
        let look = Look::new(look, sample)?;
        if raw {
            return Ok(Self::Raw);
        }
        let table = match sample {
            SampleType::U8 => look.table_u8(),
            SampleType::U16 => look.table_u16(),
            SampleType::F32 => Vec::new(),
        };
        Ok(Self::Look(look, table))
    }

    /// The samples' type it gives for a volume's `sample`.
    fn sample(&self, sample: SampleType) -> SampleType {
        match self {
            Self::Look(..) => SampleType::U8,
            Self::Raw => sample,
        }
    }

    /// `voxels`, shown, into `out`, which fits them.
    fn write(&self, voxels: &Pixels, out: &mut [u8]) {
        match (self, voxels) {
            (Self::Raw, Pixels::U8(v)) => out.copy_from_slice(v),
            (Self::Raw, Pixels::U16(v)) => {
                for (o, s) in out.as_chunks_mut::<2>().0.iter_mut().zip(v) {
                    *o = s.to_le_bytes();
                }
            }
            (Self::Raw, Pixels::F32(v)) => {
                for (o, s) in out.as_chunks_mut::<4>().0.iter_mut().zip(v) {
                    *o = s.to_le_bytes();
                }
            }
            (Self::Look(_, table), Pixels::U8(v)) => {
                for (o, &s) in out.iter_mut().zip(v) {
                    *o = table[usize::from(s)];
                }
            }
            (Self::Look(_, table), Pixels::U16(v)) => {
                for (o, &s) in out.iter_mut().zip(v) {
                    *o = table[usize::from(s)];
                }
            }
            (Self::Look(look, _), Pixels::F32(v)) => {
                for (o, &s) in out.iter_mut().zip(v) {
                    *o = look.show(f64::from(s));
                }
            }
        }
    }
}

/// Level `level`'s box of `size` at `at`, of `volume`, shown as `shown` says, after its header:
/// a plane at a time, the planes in parallel.
fn answer_with(
    volume: &VolumeReader,
    level: usize,
    at: [u32; 3],
    size: [u32; 3],
    shown: &Shown,
) -> Result<Vec<u8>> {
    let VolumeLevel { scale, .. } = volume.levels()[level];
    let sample = shown.sample(volume.sample());
    let um =
        |known: Option<f64>, scale: u32| known.map_or(0.0, |um| (um * f64::from(scale)) as f32);
    let header = Header {
        sample,
        channels: volume.channels(),
        level: level as u32,
        size,
        at,
        scale,
        voxel_um: [
            um(volume.pixel_size_um(), scale[0]),
            um(volume.pixel_size_um(), scale[1]),
            um(volume.z_step_um(), scale[2]),
        ],
    };
    let plane = size[0] as usize
        * size[1] as usize
        * usize::from(volume.channels())
        * sample.bytes() as usize;
    let mut out = vec![0; HEADER + plane * size[2] as usize];
    out[..HEADER].copy_from_slice(&header.to_bytes());
    out[HEADER..]
        .par_chunks_mut(plane)
        .enumerate()
        .try_for_each(|(k, out)| {
            let z = at[2] + k as u32;
            let brick = volume.read(level, [at[0], at[1], z], [size[0], size[1], 1])?;
            shown.write(&brick.voxels, out);
            Ok::<_, Error>(())
        })?;
    Ok(out)
}

/// What the routes reach.
#[derive(Debug, Clone)]
struct Volumes {
    store: Arc<Store>,
    turns: Arc<Turns>,
}

/// The turns to make a brick: so many at once, and how many wait for one.
#[derive(Debug)]
struct Turns {
    permits: Arc<Semaphore>,
    waiting: AtomicUsize,
}

impl Turns {
    fn new(at_once: usize) -> Self {
        Self {
            permits: Arc::new(Semaphore::new(at_once)),
            waiting: AtomicUsize::new(0),
        }
    }

    /// A turn: at once while fewer than the limit are being made, else once one ends. Given up
    /// while it waits, it is no longer counted, and never taken.
    async fn take(&self) -> OwnedSemaphorePermit {
        /// One waiting, counted until it has its turn or is given up.
        struct Waiting<'a>(&'a AtomicUsize);
        impl Drop for Waiting<'_> {
            fn drop(&mut self) {
                self.0.fetch_sub(1, Ordering::SeqCst);
            }
        }
        self.waiting.fetch_add(1, Ordering::SeqCst);
        let _waiting = Waiting(&self.waiting);
        // The semaphore is never closed, so a turn always comes.
        let permit = self.permits.clone().acquire_owned().await;
        permit.expect("the turns are never closed")
    }

    /// How many wait for a turn.
    #[cfg(test)]
    fn waiting(&self) -> usize {
        self.waiting.load(Ordering::SeqCst)
    }
}

/// The routes, for `ThingServerBuilder::merge`.
pub(crate) fn routes(store: Arc<Store>) -> Router {
    let turns = Arc::new(Turns::new(BRICKS_AT_ONCE));
    Router::new()
        .route(META, get(meta))
        .route(SLICE, get(slice))
        .route(BRICK, get(brick))
        .with_state(Volumes { store, turns })
}

/// Why a route refuses: its status and its reason.
type Refused = (StatusCode, String);

/// Volume `artifact`, or a 404 for what isn't a finished volume.
fn open(volumes: &Volumes, artifact: &str) -> std::result::Result<VolumeReader, Refused> {
    volumes.store.volume(artifact).map_err(|e| match e.kind() {
        ErrorKind::NotFound | ErrorKind::InvalidArgument => (StatusCode::NOT_FOUND, e.to_string()),
        _ => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    })
}

/// A refusal for what was asked: a 400.
fn bad(e: Error) -> Refused {
    match e.kind() {
        ErrorKind::InvalidArgument => (StatusCode::BAD_REQUEST, e.to_string()),
        _ => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

async fn meta(State(volumes): State<Volumes>, Path(artifact): Path<String>) -> Response {
    let began = Instant::now();
    let answer = move || {
        let volume = open(&volumes, &artifact)?;
        let meta = Meta {
            id: volume.id().to_owned(),
            channels: volume.channels(),
            sample: volume.sample(),
            pixel_size_um: volume.pixel_size_um(),
            z_step_um: volume.z_step_um(),
            levels: volume.levels().to_vec(),
        };
        serde_json::to_vec(&meta)
            .map(|json| ("application/json", json))
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))
    };
    respond(began, "meta", tokio::task::spawn_blocking(answer).await)
}

async fn slice(
    State(volumes): State<Volumes>,
    Path(artifact): Path<String>,
    query: std::result::Result<Query<SliceQuery>, QueryRejection>,
) -> Response {
    let began = Instant::now();
    let Ok(Query(q)) = query else {
        return (
            StatusCode::BAD_REQUEST,
            "a slice takes axis, x, y or z; at; and level, raw, black, white and gamma",
        )
            .into_response();
    };
    let answer = move || {
        let volume = open(&volumes, &artifact)?;
        let look = LookQuery {
            black: q.black,
            white: q.white,
            gamma: q.gamma,
        };
        let shown = Shown::new(q.raw, look, volume.sample()).map_err(bad)?;
        let level = q.level as usize;
        let Some(&VolumeLevel {
            size: [w, h, d], ..
        }) = volume.levels().get(level)
        else {
            return Err(bad(Error::invalid_argument(format!(
                "level {level} of a volume of {}",
                volume.levels().len()
            ))));
        };
        let (along, at, size) = match q.axis {
            Axis::X => (w, [q.at, 0, 0], [1, h, d]),
            Axis::Y => (h, [0, q.at, 0], [w, 1, d]),
            Axis::Z => (d, [0, 0, q.at], [w, h, 1]),
        };
        if q.at >= along {
            return Err(bad(Error::invalid_argument(format!(
                "a slice at {} along {} of level {level}'s {along}",
                q.at,
                q.axis.name()
            ))));
        }
        let body = answer_with(&volume, level, at, size, &shown).map_err(bad)?;
        Ok(("application/octet-stream", body))
    };
    respond(began, "read", tokio::task::spawn_blocking(answer).await)
}

async fn brick(
    State(volumes): State<Volumes>,
    Path(artifact): Path<String>,
    query: std::result::Result<Query<BrickQuery>, QueryRejection>,
) -> Response {
    let began = Instant::now();
    let turns = volumes.turns.clone();
    let Ok(Query(q)) = query else {
        return (
            StatusCode::BAD_REQUEST,
            "a brick takes x, y, z, w, h and d, voxels, and raw, black, white and gamma",
        )
            .into_response();
    };
    let answer = move || {
        let volume = open(&volumes, &artifact)?;
        let look = LookQuery {
            black: q.black,
            white: q.white,
            gamma: q.gamma,
        };
        let shown = Shown::new(q.raw, look, volume.sample()).map_err(bad)?;
        let voxels = q.voxels.unwrap_or(VOXELS);
        if voxels > MOST_VOXELS {
            return Err(bad(Error::invalid_argument(format!(
                "a brick of at most {MOST_VOXELS} voxels, not {voxels}"
            ))));
        }
        let whole = volume.levels()[0].size;
        let at = [q.x, q.y, q.z];
        let Some((at, size)) = cut(at, [q.w, q.h, q.d], whole) else {
            return Err(bad(Error::invalid_argument(format!(
                "a box at ({}, {}, {}) holds no voxels of a volume of {} × {} × {}",
                at[0], at[1], at[2], whole[0], whole[1], whole[2]
            ))));
        };
        let Some((level, at, size)) = level_for(volume.levels(), at, size, voxels) else {
            let coarsest = volume.levels().len() - 1;
            let need = level_for(&volume.levels()[coarsest..], at, size, u64::MAX)
                .map_or(0, |(_, _, n)| {
                    n.iter().map(|&n| u64::from(n)).product::<u64>()
                });
            return Err(bad(Error::invalid_argument(format!(
                "no level holds the box in {voxels} voxels: the coarsest needs {need}"
            ))));
        };
        let body = answer_with(&volume, level, at, size, &shown).map_err(bad)?;
        Ok(("application/octet-stream", body))
    };
    // Its turn, held until it is made: waited for here, so one given up is never made.
    let turn = turns.take().await;
    let made = tokio::task::spawn_blocking(move || {
        let _turn = turn;
        answer()
    });
    respond(began, "read", made.await)
}

/// The answer, its type and `Server-Timing`, `from` and how long since `began`; or why not.
fn respond(
    began: Instant,
    from: &str,
    answer: std::result::Result<
        std::result::Result<(&'static str, Vec<u8>), Refused>,
        tokio::task::JoinError,
    >,
) -> Response {
    match answer {
        Ok(Ok((kind, body))) => {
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
