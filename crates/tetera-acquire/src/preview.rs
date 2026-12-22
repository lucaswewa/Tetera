//! A preview session (P1.14a): the newest frame from the bus, cropped to its region, binned
//! and resized to its viewport, demosaicked and coloured by a live recipe (fused into one
//! kernel on the GPU), then encoded as a JPEG. Its parameters change mid-stream; a slow
//! link's hook lowers its quality or size on top of them (P1.14b); each stage is timed. No
//! transport yet: each preview goes to a callback.
//!
//! **Its calibration** (P1.18c, ADR-0023): from a source it asks each frame, the fitted
//! objective's current set. The master dark its `DarkLibrary` selects for the frame, if one
//! matches, is taken away; then the flat, if its layout matches and a dark was; and the
//! set's white balance and colour matrix take the place of the session's white balance.
//! The masters are cropped and binned as the frame is, so the chain still fuses.

use crate::bus::{FrameBus, Latest};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use tetera_compute::Compute;
use tetera_core::frame::meta::FrameMeta;
use tetera_core::{Error, Frame, Rect, Result};
use tetera_imaging::bayer::{BinMode, bin};
use tetera_imaging::jpeg::JpegEncoder;
use tetera_imaging::steady::{Measure, Shown, Steadier};
use tetera_imaging::{DarkLibrary, Image, Mosaic, MosaicLayout};
use tetera_pipeline::node::Context;
use tetera_pipeline::port::{PortType, Value};
use tetera_pipeline::{Plan, Recipe, Registry};

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What a preview session makes. Its schema holds the viewport, the quality and the rate to what
/// [`check`](Self::check) takes, so the preview's defaults refuse what a session can't make
/// (P4.11a′).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct PreviewParams {
    /// The viewport's width: the widest preview, pixels. The preview keeps the frame's shape
    /// within the viewport.
    #[schemars(range(min = 16, max = 8_192))]
    pub width: u32,
    /// The viewport's height.
    #[schemars(range(min = 16, max = 8_192))]
    pub height: u32,
    /// The region of the frame shown, in its pixels; the whole frame when `None`.
    pub roi: Option<Rect>,
    /// The JPEG's quality, 1 to 100.
    #[schemars(range(min = 1, max = 100))]
    pub quality: u8,
    /// The most previews a second; the camera's own rate when it is slower.
    #[schemars(extend("exclusiveMinimum" = 0))]
    pub max_rate: f64,
    /// Red's, green's and blue's gains.
    pub white_balance: [f64; 3],
    /// A recipe, by its name, run on each preview's image before it is encoded: its one input
    /// the 8-bit image, its one output the 8-bit image shown (P2.03a). The session's recipe
    /// source finds it; with none, a preview with a recipe fails.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recipe: Option<String>,
    /// Each preview's image steadied against the microscope's vibration, and straightened,
    /// after the recipe and before it is encoded (P5.06c).
    pub steady: bool,
}

impl Default for PreviewParams {
    /// A 1920 × 1280 viewport, quality 80, up to 60 a second, no white balance, steadied.
    fn default() -> Self {
        Self {
            width: 1_920,
            height: 1_280,
            roi: None,
            quality: 80,
            max_rate: 60.0,
            white_balance: [1.0; 3],
            recipe: None,
            steady: true,
        }
    }
}

impl PreviewParams {
    /// Whether a session can make it.
    pub fn check(&self) -> Result<()> {
        if !(16..=8_192).contains(&self.width)
            || !(16..=8_192).contains(&self.height)
            || !(1..=100).contains(&self.quality)
            || !(self.max_rate.is_finite() && self.max_rate > 0.0)
            || self
                .white_balance
                .iter()
                .any(|g| !(g.is_finite() && *g > 0.0))
            || self.roi.is_some_and(|r| r.width < 16 || r.height < 16)
        {
            return Err(Error::invalid_argument(format!(
                "a preview of {self:?}: a viewport of 16 to 8,192 pixels each way, a quality of 1 to 100, \
                 a rate and gains above zero, a region of 16 pixels or more each way"
            )));
        }
        Ok(())
    }
}

/// A calibration for the live preview (P1.18c): a set, read.
#[derive(Debug, Clone, PartialEq)]
pub struct LiveCalibration {
    /// Which set: its objective and version, such as `10x v4`. A new name, a new set.
    pub name: String,
    /// Its master darks.
    pub darks: DarkLibrary,
    /// Its master flat, less its dark.
    pub flat: Option<Mosaic>,
    /// Its white balance and colour matrix, in place of the session's white balance.
    pub colour: Option<([f64; 3], [[f64; 3]; 3])>,
}

/// Where a session finds its calibration, asked each frame: none, none applied.
pub type CalibrationSource = Arc<dyn Fn() -> Option<Arc<LiveCalibration>> + Send + Sync>;

/// Where a session finds the recipe its parameters name, to run on each preview's image
/// (P2.03a): the recipe, or why there is none.
pub type RecipeSource = Arc<dyn Fn(&str) -> Result<Recipe> + Send + Sync>;

/// No colour matrix.
pub const IDENTITY: [[f64; 3]; 3] = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// What the live recipe corrects: the dark and the flat, each given as an input when taken,
/// and the colour.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corrections {
    /// A master dark taken away, from the recipe's input `dark`.
    pub dark: bool,
    /// A master flat applied, from its input `flat`.
    pub flat: bool,
    /// Red's, green's and blue's gains.
    pub white_balance: [f64; 3],
    /// The colour matrix to linear sRGB.
    pub matrix: [[f64; 3]; 3],
}

/// A slow link's hook, on top of the parameters: a cap on the quality, and a scale on the
/// viewport.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Link {
    /// The most quality the link takes, if it caps it.
    pub quality: Option<u8>,
    /// The viewport's scale, above 0 and at most 1.
    pub scale: f64,
}

impl Default for Link {
    /// No cap, the whole viewport.
    fn default() -> Self {
        Self {
            quality: None,
            scale: 1.0,
        }
    }
}

/// How long each stage took, for one preview.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct StageTimes {
    /// The frame to a mosaic, cropped: ms. On the GPU, the whole frame's copy there, once a
    /// frame for every session that shares its uploads (P5.06b).
    pub convert: f64,
    /// The live recipe: binned, demosaicked, resized and coloured, with its copies: ms.
    pub isp: f64,
    /// The image steadied, or 0 when it isn't asked for: ms (P5.06c).
    #[serde(default)]
    pub steady: f64,
    /// The JPEG: ms.
    pub jpeg: f64,
    /// All of it, the frame taken to the JPEG made: ms.
    pub total: f64,
}

/// A preview.
#[derive(Debug, Clone)]
pub struct Preview {
    /// The frame's metadata.
    pub meta: FrameMeta,
    /// The preview's width, pixels.
    pub width: u32,
    /// Its height.
    pub height: u32,
    /// The quality it was encoded at.
    pub quality: u8,
    /// The region of the frame it was made from, and the whole frame's size (P4.05b).
    pub shown: crate::protocol::Shown,
    /// The JPEG.
    pub jpeg: Vec<u8>,
    /// What the steadier measured of it, and did (P5.06c).
    pub steady: Measure,
    /// How long each stage took.
    pub times: StageTimes,
}

/// What a session has done.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SessionStats {
    /// Previews made.
    pub previews: u64,
    /// Frames replaced by newer ones before the session took them: while it worked, or
    /// waited to keep to its maximum rate.
    pub replaced: u64,
    /// Frames that failed, and why the last did.
    pub failed: u64,
    /// Previews a second over the last second.
    pub rate: f64,
    /// Each stage's mean time over the last second.
    pub mean: StageTimes,
}

/// The newest frame's mosaic on the GPU, shared by the sessions on one [`Compute`] that preview
/// it, so each frame is copied there once however many pages watch (P5.06b): from a pinned
/// pool, straight from the frame's buffer. It keeps one frame's mosaic until the next.
#[derive(Default)]
pub struct Uploads {
    #[cfg(feature = "cuda")]
    newest: Mutex<Option<((u64, tetera_core::Timestamp), Value)>>,
    made: std::sync::atomic::AtomicU64,
    shared: std::sync::atomic::AtomicU64,
}

impl Uploads {
    /// Frames copied to the GPU, and copies taken again by another session.
    pub fn counts(&self) -> (u64, u64) {
        (
            self.made.load(Ordering::Relaxed),
            self.shared.load(Ordering::Relaxed),
        )
    }

    /// `frame`'s whole mosaic on `gpu`: the copy another session made of it, if it was the
    /// last copied, else a new one. Sessions asking meanwhile wait for it, rather than copy
    /// the frame again.
    #[cfg(feature = "cuda")]
    fn mosaic(&self, gpu: &tetera_compute::CudaBackend, frame: &Frame) -> Result<Value> {
        use tetera_imaging::DeviceMosaic;
        use tetera_pipeline::port::OnDevice;
        let key = (frame.meta().seq, frame.meta().exposure_end);
        let mut newest = lock(&self.newest);
        if let Some((k, value)) = newest.as_ref()
            && *k == key
        {
            self.shared.fetch_add(1, Ordering::Relaxed);
            return Ok(value.clone());
        }
        // The last frame's let go first, so two are never held at once.
        *newest = None;
        let value = Value::DeviceRaw(OnDevice::new(DeviceMosaic::upload_frame(gpu, frame)?));
        *newest = Some((key, value.clone()));
        self.made.fetch_add(1, Ordering::Relaxed);
        Ok(value)
    }
}

struct Shared {
    params: Mutex<(PreviewParams, Link)>,
    uploads: Mutex<Arc<Uploads>>,
    calibration: Mutex<Option<CalibrationSource>>,
    recipes: Mutex<Option<RecipeSource>>,
    stats: Mutex<(SessionStats, VecDeque<(Instant, StageTimes)>)>,
    error: Mutex<Option<String>>,
    stop: AtomicBool,
}

/// A preview session.
pub struct Session {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("params", &self.params())
            .field("stats", &self.stats())
            .finish_non_exhaustive()
    }
}

/// The preview's size: the region's shape, as large as fits the viewport scaled by `scale`,
/// at least 16 pixels each way.
pub fn fit(region: (u32, u32), viewport: (u32, u32), scale: f64) -> (u32, u32) {
    let (vw, vh) = (
        ((f64::from(viewport.0) * scale) as u32).max(16),
        ((f64::from(viewport.1) * scale) as u32).max(16),
    );
    let aspect = f64::from(region.0) / f64::from(region.1);
    let (w, h) = if f64::from(vw) / f64::from(vh) > aspect {
        ((f64::from(vh) * aspect).round() as u32, vh)
    } else {
        (vw, (f64::from(vw) / aspect).round() as u32)
    };
    (w.clamp(16, region.0.max(16)), h.clamp(16, region.1.max(16)))
}

/// The largest binning, 1 to 4, that leaves the region at least the preview's size.
pub fn binning(region: (u32, u32), preview: (u32, u32)) -> u32 {
    (1..=4)
        .rev()
        .find(|b| region.0 / b >= preview.0 && region.1 / b >= preview.1)
        .unwrap_or(1)
}

/// The live recipe for a mosaic of `raw`, black at `black`, to a `size` preview balanced by
/// `white_balance`: `[bin →] demosaic → resize → colour`, the chain the pipeline fuses.
pub fn recipe(raw: &MosaicLayout, black: u16, size: (u32, u32), white_balance: [f64; 3]) -> Recipe {
    calibrated_recipe(
        raw,
        black,
        size,
        &Corrections {
            dark: false,
            flat: false,
            white_balance,
            matrix: IDENTITY,
        },
    )
}

/// The live recipe with `corrections`: `[bin →] [dark →] [flat →] demosaic → resize →
/// colour`, the chain the pipeline fuses; its masters binned as the frame is. With the dark
/// taken away, black is 0.
pub fn calibrated_recipe(
    raw: &MosaicLayout,
    black: u16,
    size: (u32, u32),
    corrections: &Corrections,
) -> Recipe {
    let full = ((1u32 << raw.significant_bits) - 1) as u16;
    let factor = binning((raw.width, raw.height), size);
    let mut nodes = Vec::new();
    let mut source = "raw".to_string();
    if factor > 1 {
        nodes.push(serde_json::json!({
            "id": "binned", "node": "tetera.bin",
            "params": {"factor": factor, "mode": "mean"},
            "inputs": {"raw": source},
        }));
        source = "binned.raw".into();
    }
    let mut inputs = serde_json::json!({"raw": {"kind": "raw"}});
    if corrections.dark {
        nodes.push(serde_json::json!({
            "id": "less_dark", "node": "tetera.dark",
            "inputs": {"raw": source, "dark": "dark"},
        }));
        inputs["dark"] = serde_json::json!({"kind": "raw"});
        source = "less_dark.raw".into();
    }
    if corrections.flat {
        nodes.push(serde_json::json!({
            "id": "even", "node": "tetera.flat",
            "inputs": {"raw": source, "flat": "flat"},
        }));
        inputs["flat"] = serde_json::json!({"kind": "raw"});
        source = "even.raw".into();
    }
    nodes.push(serde_json::json!({
        "id": "rgb", "node": "tetera.demosaic",
        "params": {"method": "malvar_he_cutler"},
        "inputs": {"raw": source},
    }));
    nodes.push(serde_json::json!({
        "id": "small", "node": "tetera.resize",
        "params": {"width": size.0, "height": size.1},
        "inputs": {"image": "rgb.image"},
    }));
    let black = black.min(full - 1);
    let level = if corrections.dark {
        serde_json::json!({"black": 0, "white": full - black})
    } else {
        serde_json::json!({"black": black, "white": full})
    };
    nodes.push(serde_json::json!({
        "id": "colour", "node": "tetera.colour",
        "params": {
            "white_balance": corrections.white_balance,
            "matrix": corrections.matrix,
            "levels": [level, level, level],
            "curve": "srgb",
        },
        "inputs": {"image": "small.image"},
    }));
    let json = serde_json::json!({
        "name": "live preview",
        "summary": "A raw frame to a preview: binned, less its dark, flattened, demosaicked, resized and coloured.",
        "inputs": inputs,
        "nodes": nodes,
        "outputs": {"image": "colour.image"},
    });
    Recipe::from_json(&json.to_string()).expect("the live recipe is well formed")
}

/// What the plan is made for: when any of it changes, it is made again, its masters with it.
#[derive(Debug, Clone, PartialEq)]
struct Made {
    raw: MosaicLayout,
    black: u16,
    size: (u32, u32),
    corrections: Corrections,
    /// The calibration's name, and its dark's place in its library, if one was taken.
    calibration: Option<(String, Option<usize>)>,
}

/// A plan, what it was made for, and its masters' inputs.
type Planned = (Made, Plan, Vec<(String, Value)>);

impl Session {
    /// A session on `bus`'s frames, making previews as `params` says on `compute`, each handed
    /// to `deliver` on the session's thread, its recipes planned against the stock nodes.
    pub fn start(
        bus: &FrameBus,
        compute: Arc<Compute>,
        params: PreviewParams,
        deliver: impl FnMut(Preview) + Send + 'static,
    ) -> Result<Self> {
        Self::start_with(bus, compute, Arc::new(Registry::stock()), params, deliver)
    }

    /// The same, its recipes planned against `registry`: the server's, the stock nodes and the
    /// extensions' (P2.03a).
    pub fn start_with(
        bus: &FrameBus,
        compute: Arc<Compute>,
        registry: Arc<Registry>,
        params: PreviewParams,
        deliver: impl FnMut(Preview) + Send + 'static,
    ) -> Result<Self> {
        params.check()?;
        let latest = bus.latest();
        let shared = Arc::new(Shared {
            params: Mutex::new((params, Link::default())),
            uploads: Mutex::default(),
            calibration: Mutex::new(None),
            recipes: Mutex::new(None),
            stats: Mutex::new((SessionStats::default(), VecDeque::new())),
            error: Mutex::new(None),
            stop: AtomicBool::new(false),
        });
        let running = shared.clone();
        let thread = std::thread::Builder::new()
            .name("preview session".into())
            .spawn(move || run(&running, &latest, &compute, &registry, deliver))
            .map_err(|e| Error::internal(format!("the preview session won't start: {e}")))?;
        Ok(Self {
            shared,
            thread: Some(thread),
        })
    }

    /// Its parameters.
    pub fn params(&self) -> PreviewParams {
        lock(&self.shared.params).0.clone()
    }

    /// Changes its parameters, from the next frame.
    pub fn set_params(&self, params: PreviewParams) -> Result<()> {
        params.check()?;
        lock(&self.shared.params).0 = params;
        Ok(())
    }

    /// Shares `uploads` with the other sessions on its [`Compute`], from the next frame: each
    /// frame copied to the GPU once for them all (P5.06b). Unshared, it copies its own.
    pub fn share_uploads(&self, uploads: Arc<Uploads>) {
        *lock(&self.shared.uploads) = uploads;
    }

    /// Sets where it finds its calibration, from the next frame: none, none applied.
    pub fn set_calibration(&self, source: Option<CalibrationSource>) {
        *lock(&self.shared.calibration) = source;
    }

    /// Sets where it finds the recipe its parameters name, from the next frame (P2.03a).
    pub fn set_recipes(&self, source: Option<RecipeSource>) {
        *lock(&self.shared.recipes) = source;
    }

    /// Sets the slow link's hook, from the next frame.
    pub fn set_link(&self, link: Link) -> Result<()> {
        if !(link.scale > 0.0 && link.scale <= 1.0)
            || link.quality.is_some_and(|q| !(1..=100).contains(&q))
        {
            return Err(Error::invalid_argument(format!(
                "a link's scale is above 0 and at most 1, and its quality 1 to 100: {link:?}"
            )));
        }
        lock(&self.shared.params).1 = link;
        Ok(())
    }

    /// What it has done.
    pub fn stats(&self) -> SessionStats {
        lock(&self.shared.stats).0
    }

    /// Why its last frame failed, if one did.
    pub fn last_error(&self) -> Option<String> {
        lock(&self.shared.error).clone()
    }

    /// Stops: nothing more is delivered once it returns.
    pub fn stop(mut self) {
        self.halt();
    }

    fn halt(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        self.halt();
    }
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1e3
}

/// The last second's previews, with one whose stages took `times` made at `now`: the rate,
/// previews a second, and each stage's mean time.
fn window(
    recent: &mut VecDeque<(Instant, StageTimes)>,
    now: Instant,
    times: StageTimes,
) -> (f64, StageTimes) {
    recent.push_back((now, times));
    while recent
        .front()
        .is_some_and(|(t, _)| now - *t > Duration::from_secs(1))
    {
        recent.pop_front();
    }
    let n = recent.len() as f64;
    let mean = |f: fn(&StageTimes) -> f64| recent.iter().map(|(_, t)| f(t)).sum::<f64>() / n;
    let means = StageTimes {
        convert: mean(|t| t.convert),
        isp: mean(|t| t.isp),
        steady: mean(|t| t.steady),
        jpeg: mean(|t| t.jpeg),
        total: mean(|t| t.total),
    };
    let span = recent
        .front()
        .map_or(0.0, |(t, _)| (now - *t).as_secs_f64());
    (if span > 0.0 { (n - 1.0) / span } else { 0.0 }, means)
}

/// The session's thread: the newest frame, at most at the maximum rate, to a preview.
fn run(
    shared: &Shared,
    latest: &Latest,
    compute: &Compute,
    registry: &Registry,
    mut deliver: impl FnMut(Preview),
) {
    let mut plan: Option<Planned> = None;
    let mut after: Option<(String, Plan)> = None;
    let mut encoder: Option<JpegEncoder> = None;
    let mut steadier = Steadier::new();
    let mut last: Option<Instant> = None;
    while !shared.stop.load(Ordering::Acquire) {
        // Keeping to the maximum rate: wait, then take the newest frame, so the frames that
        // came meanwhile give way to it, and the last one is never lost.
        let rate = lock(&shared.params).0.max_rate;
        if let Some(t) = last {
            let wait = Duration::from_secs_f64(1.0 / rate).saturating_sub(t.elapsed());
            if !wait.is_zero() {
                std::thread::sleep(wait.min(Duration::from_millis(20)));
                continue;
            }
        }
        let Some(frame) = latest.recv(Duration::from_millis(20)) else {
            continue;
        };
        let (params, link) = lock(&shared.params).clone();
        let calibration = lock(&shared.calibration)
            .clone()
            .and_then(|source| source());
        let recipes = lock(&shared.recipes).clone();
        let uploads = lock(&shared.uploads).clone();
        last = Some(Instant::now());
        let made = recipe_after(&params, recipes.as_ref(), registry, &mut after).and_then(|()| {
            preview(
                &frame,
                &params,
                &link,
                calibration.as_deref(),
                &uploads,
                compute,
                registry,
                &mut plan,
                after.as_mut().map(|(_, p)| p),
                &mut encoder,
                &mut steadier,
            )
        });
        match made {
            Ok(made) => {
                drop(frame);
                {
                    let mut stats = lock(&shared.stats);
                    let (rate, mean) = window(&mut stats.1, Instant::now(), made.times);
                    stats.0.previews += 1;
                    stats.0.replaced = latest.replaced();
                    stats.0.mean = mean;
                    stats.0.rate = rate;
                }
                deliver(made);
            }
            Err(e) => {
                lock(&shared.stats).0.failed += 1;
                *lock(&shared.error) = Some(e.to_string());
            }
        }
    }
}

/// The recipe the parameters name, found and planned when it changes: none if they name none.
fn recipe_after(
    params: &PreviewParams,
    recipes: Option<&RecipeSource>,
    registry: &Registry,
    after: &mut Option<(String, Plan)>,
) -> Result<()> {
    let wanted = params.recipe.as_deref();
    if after.as_ref().map(|(name, _)| name.as_str()) == wanted {
        return Ok(());
    }
    *after = None;
    let Some(name) = wanted else {
        return Ok(());
    };
    let source = recipes.ok_or_else(|| {
        Error::invalid_argument(format!("recipe `{name}`: this preview has no recipes"))
    })?;
    let recipe = source(name)?;
    let plan = Plan::new(&recipe, registry)?;
    let one_image = |mut ports: Vec<(&str, &PortType)>| {
        ports.len() == 1 && matches!(ports.pop(), Some((_, PortType::Image { .. })))
    };
    if !one_image(plan.inputs().collect()) || !one_image(plan.outputs().collect()) {
        return Err(Error::invalid_argument(format!(
            "recipe `{name}` runs on a preview's image only with one image in and one out"
        )));
    }
    *after = Some((name.to_owned(), plan));
    Ok(())
}

/// The preview's image, through the recipe after the live one.
fn run_after(plan: &mut Plan, compute: &Compute, image: Image<u8>) -> Result<Image<u8>> {
    let input = plan
        .inputs()
        .next()
        .map(|(name, _)| name.to_owned())
        .expect("one input, checked");
    let mut outputs = plan.run(
        &Context { compute },
        BTreeMap::from([(input, Value::U8(image))]),
    )?;
    match outputs.pop_first() {
        Some((_, Value::U8(image))) => Ok(image),
        other => Err(Error::invalid_argument(format!(
            "recipe `{}` gave {:?}, not an 8-bit image",
            plan.name(),
            other.map(|(_, v)| v.port_type())
        ))),
    }
}

/// `frame`'s mosaic, cropped to `roi`, with its whole layout and its own: its whole mosaic on
/// the GPU, shared through `uploads`, when the live recipe runs there; else on the host.
fn mosaic(
    frame: &Frame,
    roi: Option<Rect>,
    uploads: &Uploads,
    compute: &Compute,
) -> Result<(Value, MosaicLayout, MosaicLayout)> {
    #[cfg(feature = "cuda")]
    if let (Some(gpu), None) = (compute.cuda(), roi) {
        let value = uploads.mosaic(gpu, frame)?;
        let Value::DeviceRaw(m) = &value else {
            unreachable!("a mosaic on the device")
        };
        let layout = *m.layout();
        return Ok((value, layout, layout));
    }
    let _ = (uploads, compute);
    let mut mosaic = Mosaic::from_frame(frame)?;
    let whole = *mosaic.layout();
    if let Some(roi) = roi {
        mosaic = mosaic.crop(roi)?;
    }
    let raw = *mosaic.layout();
    Ok((Value::Raw(mosaic), whole, raw))
}

/// One frame to a preview.
#[allow(clippy::too_many_arguments)]
fn preview(
    frame: &Frame,
    params: &PreviewParams,
    link: &Link,
    calibration: Option<&LiveCalibration>,
    uploads: &Uploads,
    compute: &Compute,
    registry: &Registry,
    plan: &mut Option<Planned>,
    after: Option<&mut Plan>,
    encoder: &mut Option<JpegEncoder>,
    steadier: &mut Steadier,
) -> Result<Preview> {
    let start = Instant::now();
    let (input, whole, raw) = mosaic(frame, params.roi, uploads, compute)?;
    let convert = start.elapsed();
    // The set's dark for the frame, as its library selects; its flat after a dark alone.
    let dark = calibration.and_then(|c| {
        let chosen = c.darks.select(frame.meta(), &whole).ok()?;
        c.darks.darks().iter().position(|d| std::ptr::eq(d, chosen))
    });
    let flat = dark.is_some()
        && calibration
            .and_then(|c| c.flat.as_ref())
            .is_some_and(|f| f.layout() == &whole);
    let (white_balance, matrix) = calibration
        .and_then(|c| c.colour)
        .unwrap_or((params.white_balance, IDENTITY));
    let made = Made {
        raw,
        black: frame.meta().black_level,
        size: fit(
            (raw.width, raw.height),
            (params.width, params.height),
            link.scale,
        ),
        corrections: Corrections {
            dark: dark.is_some(),
            flat,
            white_balance,
            matrix,
        },
        calibration: calibration.map(|c| (c.name.clone(), dark)),
    };
    if plan.as_ref().is_none_or(|(m, _, _)| *m != made) {
        let recipe = calibrated_recipe(&made.raw, made.black, made.size, &made.corrections);
        let factor = binning((raw.width, raw.height), made.size);
        // A master cropped and binned as the frame is.
        let shaped = |master: &Mosaic| -> Result<Value> {
            let mut m = match params.roi {
                Some(roi) => master.crop(roi)?,
                None => master.clone(),
            };
            if factor > 1 {
                m = bin(compute, &m, factor, BinMode::Mean)?;
            }
            Ok(Value::Raw(m))
        };
        let mut masters = Vec::new();
        if let (Some(c), Some(i)) = (calibration, dark) {
            masters.push(("dark".to_string(), shaped(&c.darks.darks()[i].mosaic)?));
            if let Some(f) = c.flat.as_ref().filter(|_| flat) {
                masters.push(("flat".to_string(), shaped(f)?));
            }
        }
        *plan = Some((made.clone(), Plan::new(&recipe, registry)?, masters));
    }
    let (_, live, masters) = plan.as_mut().expect("the plan made above");
    let isp_start = Instant::now();
    let mut inputs = BTreeMap::from([("raw".to_string(), input)]);
    inputs.extend(masters.iter().cloned());
    let mut outputs = live.run(&Context { compute }, inputs)?;
    let mut image: Image<u8> = match outputs.remove("image") {
        Some(Value::U8(image)) => image,
        other => {
            return Err(Error::internal(format!(
                "the live recipe gave {:?}, not an 8-bit image",
                other.map(|v| v.port_type())
            )));
        }
    };
    if let Some(after) = after {
        image = run_after(after, compute, image)?;
    }
    let isp = isp_start.elapsed();
    // Steadied: its rows moved back against the vibration, where they were read in the frame's
    // region.
    let region = params
        .roi
        .unwrap_or(Rect::new(0, 0, whole.width, whole.height));
    let steady_start = Instant::now();
    let steady = if params.steady {
        let shown = Shown::of(
            region.y,
            (region.width, region.height),
            (image.width(), image.height()),
            frame.meta().line_time,
        );
        let steadied = steadier.steady(image, shown);
        image = steadied.image;
        steadied.measure
    } else {
        steadier.forget();
        Measure::default()
    };
    let steady_time = if params.steady {
        steady_start.elapsed()
    } else {
        Duration::ZERO
    };
    let quality = link
        .quality
        .map_or(params.quality, |q| q.min(params.quality));
    if encoder.as_ref().is_none_or(|e| e.quality() != quality) {
        *encoder = Some(JpegEncoder::new(quality)?);
    }
    let encoder = encoder.as_mut().expect("made above");
    let jpeg_start = Instant::now();
    let jpeg = encoder.encode(&image)?;
    let jpeg_time = jpeg_start.elapsed();
    Ok(Preview {
        meta: frame.meta().clone(),
        width: image.width(),
        height: image.height(),
        quality: encoder.quality(),
        shown: crate::protocol::Shown {
            frame: (whole.width, whole.height),
            region,
        },
        jpeg,
        steady,
        times: StageTimes {
            convert: ms(convert),
            isp: ms(isp),
            steady: ms(steady_time),
            jpeg: ms(jpeg_time),
            total: ms(start.elapsed()),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
    use tetera_core::frame::format::BayerPattern;
    use tetera_core::frame::pool::HostAllocator;
    use tetera_core::{FrameLayout, FramePool, PixelFormat, Timestamp};
    use tetera_imaging::steady::State;

    /// A pool of 256 × 192 RGGB frames in 12 bits.
    fn pool() -> FramePool {
        let format = PixelFormat::bayer16(BayerPattern::Rggb, 12).unwrap();
        let layout = FrameLayout::new(format, 256, 192).unwrap();
        FramePool::new(layout, 8, &HostAllocator).unwrap()
    }

    /// Frame `seq`: every site `value`, the black level 100.
    fn frame(pool: &FramePool, seq: u64, value: u16) -> Frame {
        let mut f = pool.take(Duration::from_secs(5)).unwrap();
        let stride = f.layout().stride;
        for row in f.data_mut().chunks_mut(stride) {
            for pair in row[..256 * 2].as_chunks_mut::<2>().0 {
                *pair = value.to_le_bytes();
            }
        }
        let meta = f.meta_mut();
        meta.seq = seq;
        meta.exposure_start = Timestamp(seq);
        meta.black_level = 100;
        f.freeze()
    }

    /// A session on `bus` on the CPU, its previews down a channel.
    fn session(bus: &FrameBus, params: PreviewParams) -> (Session, Receiver<Preview>) {
        let (tx, rx) = channel();
        let compute = Arc::new(Compute::cpu_only().unwrap());
        let s = Session::start(bus, compute, params, move |p| {
            let _ = tx.send(p);
        })
        .unwrap();
        (s, rx)
    }

    fn next(rx: &Receiver<Preview>) -> Preview {
        rx.recv_timeout(Duration::from_secs(10)).expect("a preview")
    }

    fn next_or(rx: &Receiver<Preview>, s: &Session) -> Preview {
        rx.recv_timeout(Duration::from_secs(10))
            .unwrap_or_else(|_| panic!("no preview: {:?}", s.last_error()))
    }

    #[test]
    fn a_preview_keeps_the_frames_shape_within_its_viewport_and_bins_down_to_it() {
        assert_eq!(fit((2_736, 1_824), (1_920, 1_280), 1.0), (1_920, 1_280));
        assert_eq!(fit((2_736, 1_824), (1_920, 1_920), 1.0), (1_920, 1_280));
        assert_eq!(fit((2_736, 1_824), (800, 400), 1.0), (600, 400));
        assert_eq!(fit((2_736, 1_824), (1_920, 1_280), 0.5), (960, 640));
        assert_eq!(
            fit((100, 50), (1_920, 1_280), 1.0),
            (100, 50),
            "never larger than the region"
        );
        assert_eq!(
            fit((5_000, 10), (64, 64), 1.0),
            (64, 16),
            "at least 16 each way"
        );
        assert_eq!(binning((2_736, 1_824), (1_920, 1_280)), 1);
        assert_eq!(binning((2_736, 1_824), (640, 427)), 4);
        assert_eq!(binning((2_736, 1_824), (960, 640)), 2);
        assert_eq!(binning((5_472, 3_648), (1_920, 1_280)), 2);
        // Each way on its own: a width that would bin by 4, a height that won't.
        assert_eq!(binning((2_000, 1_000), (500, 900)), 1);
        assert_eq!(binning((1_000, 2_000), (900, 500)), 1);
        assert_eq!(
            fit((2_736, 1_824), (1_920, 1_000), 0.5),
            (750, 500),
            "the height binds"
        );
        let raw = MosaicLayout {
            width: 2_736,
            height: 1_824,
            pattern: BayerPattern::Rggb,
            significant_bits: 8,
        };
        let r = recipe(&raw, 6, (640, 427), [1.5, 1.0, 2.0]);
        let json = r.to_json().replace([' ', '\n'], "");
        assert!(
            json.contains("tetera.bin") && json.contains("\"factor\":4"),
            "{json}"
        );
        assert!(
            json.contains("\"white\":255") && json.contains("\"black\":6"),
            "{json}"
        );
        assert!(
            !recipe(&raw, 6, (2_736, 1_824), [1.0; 3])
                .to_json()
                .contains("tetera.bin")
        );
    }

    #[test]
    fn a_session_makes_previews_of_its_viewports_size_and_times_each_stage() {
        let bus = FrameBus::new();
        let pool = pool();
        let (s, rx) = session(
            &bus,
            PreviewParams {
                width: 128,
                height: 128,
                ..PreviewParams::default()
            },
        );
        bus.publish(frame(&pool, 1, 2_000));
        let p = next(&rx);
        assert_eq!((p.width, p.height, p.meta.seq, p.quality), (128, 96, 1, 80));
        let decoded = tetera_imaging::jpeg::decode_rgb(&p.jpeg).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (128, 96));
        assert!(p.times.isp > 0.0 && p.times.jpeg > 0.0 && p.times.convert > 0.0);
        assert!(p.times.total >= p.times.isp + p.times.jpeg);
        assert!(
            p.times.total > 0.05 && p.times.total < 60_000.0,
            "milliseconds: {:?}",
            p.times
        );
        // An even grey: (2000 − 100) / (4095 − 100) of white in each colour, in sRGB.
        let level = (2_000.0 - 100.0) / (4_095.0 - 100.0);
        let srgb = 1.055 * f64::powf(level, 1.0 / 2.4) - 0.055;
        let mean =
            decoded.data().iter().map(|&v| f64::from(v)).sum::<f64>() / decoded.data().len() as f64;
        assert!(
            (mean - srgb * 255.0).abs() < 3.0,
            "{mean} against {}",
            srgb * 255.0
        );
        let stats = s.stats();
        assert_eq!((stats.previews, stats.failed), (1, 0));
        assert!(stats.mean.total > 0.0);
        assert!(format!("{s:?}").contains("Session"));
        assert_eq!(
            s.params(),
            PreviewParams {
                width: 128,
                height: 128,
                ..PreviewParams::default()
            }
        );
        s.stop();
        bus.publish(frame(&pool, 2, 2_000));
        assert!(
            matches!(
                rx.recv_timeout(Duration::from_millis(500)),
                Err(RecvTimeoutError::Disconnected)
            ),
            "nothing once stopped"
        );
    }

    /// A pool of 384 × 320 RGGB frames in 12 bits: room for a steadier's bands.
    fn taller() -> FramePool {
        let format = PixelFormat::bayer16(BayerPattern::Rggb, 12).unwrap();
        let layout = FrameLayout::new(format, 384, 320).unwrap();
        FramePool::new(layout, 8, &HostAllocator).unwrap()
    }

    /// A texture at (`u`, `v`), −1 to 1: value noise on a lattice of 3 sites, interpolated
    /// bilinearly, its spectrum broad as a sample's.
    fn texture(u: f64, v: f64) -> f64 {
        let hash = |i: i64, j: i64| {
            let mut h = (i as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15)
                ^ (j as u64).wrapping_mul(0xc2b2_ae3d_27d4_eb4f);
            h ^= h >> 29;
            h = h.wrapping_mul(0xbf58_476d_1ce4_e5b9);
            h ^= h >> 32;
            (h >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0
        };
        let (u, v) = (u / 3.0, v / 3.0);
        let (i, j) = (u.floor(), v.floor());
        let (fu, fv) = (u - i, v - j);
        let (i, j) = (i as i64, j as i64);
        let top = hash(i, j) + (hash(i + 1, j) - hash(i, j)) * fu;
        let bottom = hash(i, j + 1) + (hash(i + 1, j + 1) - hash(i, j + 1)) * fu;
        top + (bottom - top) * fv
    }

    /// Frame `seq` of `taller`'s, a texture vibrating along its rows as a rolling shutter reads
    /// them: `amplitude` sites along x and half of it along y, 2 cycles a frame, its phase a
    /// quarter turn on each frame; 50 µs a row. Or even, at 2,000, with no amplitude.
    fn vibrating(pool: &FramePool, seq: u64, amplitude: Option<f64>) -> Frame {
        let mut f = pool.take(Duration::from_secs(5)).unwrap();
        let stride = f.layout().stride;
        let tau = std::f64::consts::TAU;
        for (y, row) in f.data_mut().chunks_mut(stride).take(320).enumerate() {
            let phase = tau * (2.0 * (y as f64 + 0.5) / 320.0 + 0.27 * seq as f64);
            let a = amplitude.unwrap_or(0.0);
            let (dx, dy) = (a * phase.sin(), 0.5 * a * phase.cos());
            for (x, pair) in row[..384 * 2].as_chunks_mut::<2>().0.iter_mut().enumerate() {
                let t = amplitude.map_or(0.0, |_| texture(x as f64 - dx, y as f64 - dy));
                *pair = ((2_000.0 + 900.0 * t) as u16).to_le_bytes();
            }
        }
        let meta = f.meta_mut();
        meta.seq = seq;
        meta.exposure_start = Timestamp(seq);
        meta.black_level = 100;
        meta.line_time = Some(Duration::from_micros(50));
        f.freeze()
    }

    #[test]
    fn a_session_steadies_each_preview_unless_asked_not_to() {
        let bus = FrameBus::new();
        let pool = taller();
        let (s, rx) = session(&bus, PreviewParams::default());
        let mut states = Vec::new();
        let mut last = None;
        for seq in 1..=24 {
            bus.publish(vibrating(&pool, seq, Some(2.0)));
            let p = next_or(&rx, &s);
            states.push(p.steady.state);
            assert!(p.times.steady > 0.0, "{:?}", p.times);
            last = Some(p);
        }
        let p = last.unwrap();
        assert_eq!(p.steady.state, State::Straight, "{states:?}");
        // Its measure, in the frame's pixels; 2 cycles of 320 rows, 50 µs each.
        let [x, y] = p.steady.amplitude;
        assert!(
            (x - 2.0).abs() < 0.2 && (y - 1.0).abs() < 0.2,
            "{:?}",
            p.steady
        );
        // Under two cycles across the bands, their sine's frequency is known to a few percent,
        // and matters as little.
        let hz = 2.0 / 320.0 / 50e-6;
        assert!(
            (p.steady.frequency - hz).abs() < 0.03 * hz,
            "{:?}",
            p.steady
        );
        assert_eq!(states[0], State::Learning, "{states:?}");
        // Asked not to: off, and no time.
        s.set_params(PreviewParams {
            steady: false,
            ..PreviewParams::default()
        })
        .unwrap();
        let p = loop {
            bus.publish(vibrating(&pool, 30, Some(2.0)));
            let p = next_or(&rx, &s);
            if p.steady.state == State::Off {
                break p;
            }
        };
        assert_eq!((p.steady, p.times.steady), (Measure::default(), 0.0));
        // An even field: passed through, at once and after, never the reference.
        s.set_params(PreviewParams::default()).unwrap();
        let p = loop {
            bus.publish(vibrating(&pool, 40, None));
            let p = next_or(&rx, &s);
            if p.steady.state != State::Off {
                break p;
            }
        };
        assert_eq!(p.steady.state, State::Passed);
        bus.publish(vibrating(&pool, 41, None));
        assert_eq!(next_or(&rx, &s).steady.state, State::Passed);
    }

    /// A recipe after the live one: the preview's image cropped to 40 × 30.
    fn small() -> Recipe {
        Recipe::from_json(
            r#"{"name": "small",
                "inputs": {"image": {"kind": "image", "channels": 3, "sample": "u8"}},
                "nodes": [{"id": "small", "node": "tetera.crop", "params": {"x": 0, "y": 0, "width": 40, "height": 30},
                           "inputs": {"image": "image"}}],
                "outputs": {"image": "small.image"}}"#,
        )
        .unwrap()
    }

    #[test]
    fn a_recipe_the_parameters_name_runs_on_each_previews_image() {
        let bus = FrameBus::new();
        let pool = pool();
        let named = |name: &str| PreviewParams {
            width: 128,
            height: 128,
            recipe: Some(name.into()),
            ..PreviewParams::default()
        };
        let (s, rx) = session(&bus, named("small"));
        // No recipes: the frame fails, saying why.
        bus.publish(frame(&pool, 1, 2_000));
        let started = Instant::now();
        while s.last_error().is_none() {
            assert!(started.elapsed() < Duration::from_secs(10), "never failed");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(
            s.last_error().as_deref(),
            Some("recipe `small`: this preview has no recipes")
        );
        let source: RecipeSource = Arc::new(|name: &str| match name {
            "small" => Ok(small()),
            "two" => {
                let mut two = small();
                two.inputs.insert("other".into(), PortType::Scalar);
                Ok(two)
            }
            "both" => {
                // Two images in: the last of them an image, as one alone would be.
                let mut both = small();
                both.inputs.insert(
                    "zzz".into(),
                    PortType::image(3, tetera_pipeline::port::SampleType::U8),
                );
                Ok(both)
            }
            "table" => Recipe::from_json(
                r#"{"name": "table",
                    "inputs": {"image": {"kind": "image", "channels": 3, "sample": "u8"}},
                    "nodes": [{"id": "stats", "node": "tetera.statistics", "inputs": {"image": "image"}}],
                    "outputs": {"stats": "stats.table"}}"#,
            ),
            other => Err(Error::not_found(format!("no recipe `{other}`"))),
        });
        s.set_recipes(Some(source));
        bus.publish(frame(&pool, 2, 2_000));
        let p = next_or(&rx, &s);
        assert_eq!((p.width, p.height, p.meta.seq), (40, 30, 2));
        let decoded = tetera_imaging::jpeg::decode_rgb(&p.jpeg).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (40, 30));
        // Another name; none; one that takes two inputs.
        s.set_params(named("none")).unwrap();
        bus.publish(frame(&pool, 3, 2_000));
        let started = Instant::now();
        while s.last_error().as_deref() != Some("no recipe `none`") {
            assert!(
                started.elapsed() < Duration::from_secs(10),
                "{:?}",
                s.last_error()
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        for (seq, name) in [(10, "both"), (11, "table")] {
            s.set_params(named(name)).unwrap();
            *lock(&s.shared.error) = None;
            bus.publish(frame(&pool, seq, 2_000));
            let started = Instant::now();
            while s.last_error().is_none() {
                assert!(
                    started.elapsed() < Duration::from_secs(10),
                    "{name} never failed"
                );
                std::thread::sleep(Duration::from_millis(5));
            }
            let said = s.last_error().unwrap_or_default();
            assert!(said.contains("one image in and one out"), "{name}: {said}");
        }
        s.set_params(named("two")).unwrap();
        bus.publish(frame(&pool, 4, 2_000));
        let started = Instant::now();
        while !s
            .last_error()
            .is_some_and(|e| e.contains("one image in and one out"))
        {
            assert!(
                started.elapsed() < Duration::from_secs(10),
                "{:?}",
                s.last_error()
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        // No recipe again: the preview of the viewport's size.
        s.set_params(PreviewParams {
            width: 128,
            height: 128,
            ..PreviewParams::default()
        })
        .unwrap();
        bus.publish(frame(&pool, 5, 2_000));
        let p = next_or(&rx, &s);
        assert_eq!((p.width, p.height), (128, 96));
    }

    #[test]
    fn its_parameters_and_its_link_change_mid_stream() {
        let bus = FrameBus::new();
        let pool = pool();
        let (s, rx) = session(&bus, PreviewParams::default());
        bus.publish(frame(&pool, 1, 1_000));
        let whole = next_or(&rx, &s);
        assert_eq!(
            (whole.width, s.params().width),
            (256, 1_920),
            "the whole frame"
        );
        assert_eq!(
            whole.shown,
            crate::protocol::Shown {
                frame: (256, 192),
                region: Rect::new(0, 0, 256, 192),
            },
            "it says it shows the whole frame"
        );
        assert_eq!(s.last_error(), None, "none failed yet");
        s.set_params(PreviewParams {
            width: 64,
            height: 64,
            roi: Some(Rect::new(32, 16, 128, 64)),
            quality: 50,
            white_balance: [2.0, 1.0, 1.0],
            ..PreviewParams::default()
        })
        .unwrap();
        bus.publish(frame(&pool, 2, 1_000));
        let p = next_or(&rx, &s);
        assert_eq!(
            (p.width, p.height, p.quality),
            (64, 32, 50),
            "the region, fitted"
        );
        assert_eq!(
            (p.shown.frame, p.shown.region),
            ((256, 192), Rect::new(32, 16, 128, 64)),
            "it says which region it shows"
        );
        let decoded = tetera_imaging::jpeg::decode_rgb(&p.jpeg).unwrap();
        let red: f64 = decoded
            .data()
            .iter()
            .step_by(3)
            .map(|&v| f64::from(v))
            .sum();
        let green: f64 = decoded
            .data()
            .iter()
            .skip(1)
            .step_by(3)
            .map(|&v| f64::from(v))
            .sum();
        assert!(red > green * 1.2, "red's gain: {red} against {green}");
        s.set_link(Link {
            quality: Some(20),
            scale: 0.5,
        })
        .unwrap();
        bus.publish(frame(&pool, 3, 1_000));
        let p = next_or(&rx, &s);
        assert_eq!(
            (p.width, p.height, p.quality),
            (32, 16, 20),
            "the link's cap and scale"
        );
        for bad in [
            Link {
                quality: Some(0),
                scale: 1.0,
            },
            Link {
                quality: None,
                scale: 0.0,
            },
            Link {
                quality: None,
                scale: 1.5,
            },
        ] {
            assert!(s.set_link(bad).is_err(), "{bad:?}");
        }
        assert!(
            s.set_params(PreviewParams {
                roi: Some(Rect::new(250, 0, 64, 64)),
                ..PreviewParams::default()
            })
            .is_ok(),
            "checked against the frame when it comes"
        );
        bus.publish(frame(&pool, 4, 1_000));
        for _ in 0..200 {
            if s.stats().failed > 0 {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(s.stats().failed, 1, "a region outside the frame");
        assert!(s.last_error().is_some());
        drop(s);
        assert!(
            matches!(
                rx.recv_timeout(Duration::from_millis(500)),
                Err(RecvTimeoutError::Disconnected)
            ),
            "a session dropped stops"
        );
    }

    #[test]
    fn a_session_keeps_to_its_maximum_rate_and_bad_parameters_are_refused() {
        let bus = FrameBus::new();
        let pool = pool();
        let (s, rx) = session(
            &bus,
            PreviewParams {
                width: 64,
                height: 64,
                max_rate: 5.0,
                ..PreviewParams::default()
            },
        );
        for seq in 0..30 {
            bus.publish(frame(&pool, seq, 1_000));
            std::thread::sleep(Duration::from_millis(10));
        }
        // The last frame is shown, however soon after the one before it came.
        let mut made: Vec<Preview> = Vec::new();
        while made.last().is_none_or(|p| p.meta.seq < 29) {
            made.push(next(&rx));
        }
        assert!(
            made.len() <= 3,
            "at most 5 a second over 0.3 s: {}",
            made.len()
        );
        assert!(s.stats().replaced >= 25, "{:?}", s.stats());
        s.stop();
        for bad in [
            PreviewParams {
                width: 8,
                ..PreviewParams::default()
            },
            PreviewParams {
                quality: 0,
                ..PreviewParams::default()
            },
            PreviewParams {
                max_rate: 0.0,
                ..PreviewParams::default()
            },
            PreviewParams {
                white_balance: [1.0, f64::NAN, 1.0],
                ..PreviewParams::default()
            },
            PreviewParams {
                white_balance: [1.0, 0.0, 1.0],
                ..PreviewParams::default()
            },
            PreviewParams {
                white_balance: [f64::INFINITY, 1.0, 1.0],
                ..PreviewParams::default()
            },
            PreviewParams {
                roi: Some(Rect::new(0, 0, 8, 64)),
                ..PreviewParams::default()
            },
            PreviewParams {
                roi: Some(Rect::new(0, 0, 64, 8)),
                ..PreviewParams::default()
            },
        ] {
            assert!(bad.check().is_err(), "{bad:?}");
            assert!(
                Session::start(&bus, Arc::new(Compute::cpu_only().unwrap()), bad, |_| {}).is_err()
            );
        }
        assert!(
            PreviewParams {
                roi: Some(Rect::new(0, 0, 16, 16)),
                ..PreviewParams::default()
            }
            .check()
            .is_ok(),
            "a region of 16 × 16, the least"
        );
    }

    #[test]
    fn a_session_previews_each_frame_that_comes_slower_than_its_maximum_rate() {
        let bus = FrameBus::new();
        let pool = pool();
        let (s, rx) = session(
            &bus,
            PreviewParams {
                width: 64,
                height: 64,
                ..PreviewParams::default()
            },
        );
        for seq in 0..10 {
            bus.publish(frame(&pool, seq, 1_000));
            std::thread::sleep(Duration::from_millis(50));
        }
        let mut made: Vec<Preview> = Vec::new();
        while made.last().is_none_or(|p| p.meta.seq < 9) {
            made.push(next(&rx));
        }
        assert!(
            made.len() >= 6,
            "up to 60 a second, so most of 20 a second: {}",
            made.len()
        );
        s.stop();
    }

    #[test]
    fn the_rate_and_the_mean_times_are_over_the_last_second() {
        let t0 = Instant::now();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        let times = |total: f64| StageTimes {
            convert: total / 4.0,
            isp: total / 2.0,
            steady: total / 16.0,
            jpeg: total / 8.0,
            total,
        };
        let mut recent = VecDeque::new();
        assert_eq!(
            window(&mut recent, at(0), times(8.0)),
            (0.0, times(8.0)),
            "no rate from one"
        );
        assert_eq!(
            window(&mut recent, at(500), times(16.0)),
            (2.0, times(12.0))
        );
        // One made a second ago is still in the last second.
        assert_eq!(
            window(&mut recent, at(1_000), times(24.0)),
            (2.0, times(16.0))
        );
        let (rate, mean) = window(&mut recent, at(1_600), times(32.0));
        assert_eq!(recent.len(), 2, "those more than a second old let go");
        assert!((rate - 1.0 / 0.6).abs() < 1e-9, "{rate}");
        assert_eq!(mean, times(28.0));
    }

    /// A 256 × 192 RGGB master of 12 bits, every site `value`.
    fn master(value: u16) -> Mosaic {
        let layout = MosaicLayout {
            width: 256,
            height: 192,
            pattern: BayerPattern::Rggb,
            significant_bits: 12,
        };
        Mosaic::new(layout, vec![value; 256 * 192]).unwrap()
    }

    /// The pool's frames' master dark, at their exposure, gain and mode: every site `value`.
    fn dark(pool: &FramePool, value: u16) -> tetera_imaging::MasterDark {
        let f = frame(pool, 0, 0);
        tetera_imaging::MasterDark {
            exposure: f.meta().exposure,
            gain: f.meta().gain,
            mode: f.meta().mode,
            binning: f.meta().binning,
            mosaic: master(value),
        }
    }

    /// A preview's mean, red's, green's and blue's.
    fn means(p: &Preview) -> [f64; 3] {
        let decoded = tetera_imaging::jpeg::decode_rgb(&p.jpeg).unwrap();
        let data = decoded.data();
        let n = (data.len() / 3) as f64;
        [0, 1, 2].map(|c| {
            data.iter()
                .skip(c)
                .step_by(3)
                .map(|&v| f64::from(v))
                .sum::<f64>()
                / n
        })
    }

    #[test]
    fn a_calibrated_recipe_takes_the_dark_and_the_flat_after_binning_and_fuses_the_same() {
        let raw = MosaicLayout {
            width: 2_736,
            height: 1_824,
            pattern: BayerPattern::Rggb,
            significant_bits: 12,
        };
        let corrections = Corrections {
            dark: true,
            flat: true,
            white_balance: [1.5, 1.0, 2.0],
            matrix: [[1.2, -0.1, -0.1], [-0.1, 1.2, -0.1], [-0.1, -0.1, 1.2]],
        };
        let json = calibrated_recipe(&raw, 100, (640, 427), &corrections)
            .to_json()
            .replace([' ', '\n'], "");
        let at = |node: &str| json.find(node).unwrap_or_else(|| panic!("{node}: {json}"));
        assert!(at("tetera.bin") < at("tetera.dark") && at("tetera.dark") < at("tetera.flat"));
        assert!(at("tetera.flat") < at("tetera.demosaic"), "{json}");
        assert!(
            json.contains("\"black\":0") && json.contains("\"white\":3995"),
            "{json}"
        );
        assert!(json.contains("[1.2,-0.1,-0.1]"), "the matrix: {json}");
        // Neither: the recipe as before, its black the frame's.
        let plain = calibrated_recipe(
            &raw,
            100,
            (640, 427),
            &Corrections {
                dark: false,
                flat: false,
                ..corrections
            },
        )
        .to_json();
        assert!(!plain.contains("tetera.dark") && !plain.contains("tetera.flat"));
        // A black level above full scale held just under it.
        let small = MosaicLayout {
            significant_bits: 8,
            ..raw
        };
        let clamped = calibrated_recipe(
            &small,
            300,
            (640, 427),
            &Corrections {
                dark: false,
                flat: false,
                ..corrections
            },
        )
        .to_json()
        .replace([' ', '\n'], "");
        assert!(
            clamped.contains("\"black\":254") && clamped.contains("\"white\":255"),
            "{clamped}"
        );
        assert!(plain.replace([' ', '\n'], "").contains("\"black\":100"));
        assert_eq!(
            recipe(&raw, 100, (640, 427), [1.0; 3]).to_json(),
            calibrated_recipe(
                &raw,
                100,
                (640, 427),
                &Corrections {
                    dark: false,
                    flat: false,
                    white_balance: [1.0; 3],
                    matrix: IDENTITY,
                }
            )
            .to_json()
        );
    }

    #[test]
    fn a_session_takes_its_calibration_from_its_source_each_frame() {
        let bus = FrameBus::new();
        let pool = pool();
        let (s, rx) = session(
            &bus,
            PreviewParams {
                width: 128,
                height: 128,
                ..PreviewParams::default()
            },
        );
        // No source: a grey of (2000 − 100) of 3995.
        bus.publish(frame(&pool, 1, 2_000));
        let plain = means(&next_or(&rx, &s));
        // A dark of 1,000: (2000 − 1000) of (4095 − 100), darker.
        let current: Arc<Mutex<Option<Arc<LiveCalibration>>>> = Arc::new(Mutex::new(None));
        let source = current.clone();
        s.set_calibration(Some(Arc::new(move || lock(&source).clone())));
        let dark_only = Arc::new(LiveCalibration {
            name: "10x v1".into(),
            darks: DarkLibrary::new(vec![dark(&pool, 1_000)]),
            flat: None,
            colour: None,
        });
        *lock(&current) = Some(dark_only.clone());
        bus.publish(frame(&pool, 2, 2_000));
        let darker = means(&next_or(&rx, &s));
        let level = |v: f64| 255.0 * (1.055 * v.powf(1.0 / 2.4) - 0.055);
        for c in 0..3 {
            assert!(
                (plain[c] - level(1_900.0 / 3_995.0)).abs() < 3.0,
                "{plain:?}"
            );
            assert!(
                (darker[c] - level(1_000.0 / 3_995.0)).abs() < 3.0,
                "{darker:?}"
            );
        }
        // Its colour: red doubled by its white balance, in place of the session's.
        *lock(&current) = Some(Arc::new(LiveCalibration {
            name: "10x v2".into(),
            colour: Some(([2.0, 1.0, 1.0], IDENTITY)),
            ..(*dark_only).clone()
        }));
        bus.publish(frame(&pool, 3, 2_000));
        let red = means(&next_or(&rx, &s));
        assert!(red[0] > red[1] * 1.2, "{red:?}");
        // A dark for another exposure: left out, and the flat with it.
        let other = tetera_imaging::MasterDark {
            exposure: Duration::from_millis(500),
            ..dark(&pool, 1_000)
        };
        *lock(&current) = Some(Arc::new(LiveCalibration {
            name: "10x v3".into(),
            darks: DarkLibrary::new(vec![other]),
            flat: Some(master(1_000)),
            colour: None,
        }));
        bus.publish(frame(&pool, 4, 2_000));
        let unmatched = means(&next_or(&rx, &s));
        for c in 0..3 {
            assert!(
                (unmatched[c] - plain[c]).abs() < 2.0,
                "{unmatched:?} {plain:?}"
            );
        }
        // None from the source: as with none.
        *lock(&current) = None;
        bus.publish(frame(&pool, 5, 2_000));
        let none = means(&next_or(&rx, &s));
        assert!((none[0] - plain[0]).abs() < 2.0);
        s.stop();
    }

    #[test]
    fn a_flat_evens_a_frame_cropped_and_binned_as_the_frame_is() {
        let bus = FrameBus::new();
        let pool = pool();
        // The left half of the frame twice as bright as the right, and the flat the same: the
        // preview even. Cropped to a region straddling the halves, binned by 2.
        let uneven = |seq: u64| {
            let mut f = pool.take(Duration::from_secs(5)).unwrap();
            let stride = f.layout().stride;
            for row in f.data_mut().chunks_mut(stride) {
                for (x, pair) in row[..256 * 2].as_chunks_mut::<2>().0.iter_mut().enumerate() {
                    *pair = if x < 128 { 2_100u16 } else { 1_100 }.to_le_bytes();
                }
            }
            let meta = f.meta_mut();
            meta.seq = seq;
            meta.exposure_start = Timestamp(seq);
            meta.black_level = 100;
            f.freeze()
        };
        let (s, rx) = session(
            &bus,
            PreviewParams {
                width: 32,
                height: 32,
                roi: Some(Rect::new(64, 32, 128, 96)),
                ..PreviewParams::default()
            },
        );
        let layout = *master(0).layout();
        let flat = Mosaic::new(
            layout,
            (0..256 * 192)
                .map(|k| if k % 256 < 128 { 2_000 } else { 1_000 })
                .collect(),
        )
        .unwrap();
        let calibration = Arc::new(LiveCalibration {
            name: "10x v1".into(),
            darks: DarkLibrary::new(vec![dark(&pool, 100)]),
            flat: Some(flat),
            colour: None,
        });
        s.set_calibration(Some(Arc::new(move || Some(calibration.clone()))));
        bus.publish(uneven(1));
        let p = next_or(&rx, &s);
        let decoded = tetera_imaging::jpeg::decode_rgb(&p.jpeg).unwrap();
        let (w, h) = (decoded.width() as usize, decoded.height() as usize);
        let column = |x: usize| {
            (0..h)
                .map(|y| f64::from(decoded.data()[3 * (y * w + x) + 1]))
                .sum::<f64>()
                / h as f64
        };
        let (left, right) = (column(2), column(w - 3));
        assert!((left - right).abs() < 4.0, "even: {left} against {right}");
        s.stop();
    }
}

#[cfg(test)]
#[cfg(feature = "cuda")]
mod cuda_tests {
    use super::*;
    use std::sync::mpsc::channel;
    use tetera_core::frame::format::BayerPattern;
    use tetera_core::{FrameLayout, FramePool, PixelFormat};

    /// Frame `seq` of `pool`: bright when even, dark when odd.
    fn frame(pool: &FramePool, seq: u64) -> Frame {
        let value: u16 = if seq.is_multiple_of(2) { 3_000 } else { 300 };
        let mut f = pool.take(Duration::from_secs(5)).unwrap();
        let width = f.layout().width as usize;
        let stride = f.layout().stride;
        for row in f.data_mut().chunks_mut(stride) {
            for pair in row[..width * 2].as_chunks_mut::<2>().0 {
                *pair = value.to_le_bytes();
            }
        }
        f.meta_mut().seq = seq;
        f.meta_mut().black_level = 100;
        f.freeze()
    }

    #[test]
    fn sessions_sharing_uploads_copy_each_frame_to_the_gpu_once_and_each_previews_its_own() {
        if !tetera_compute::select::cuda_tests_enabled() {
            eprintln!("skipped: set TETERA_CUDA=1 to run CUDA tests");
            return;
        }
        let compute = Arc::new(Compute::detect().unwrap());
        let gpu = compute.cuda().expect("TETERA_CUDA=1 promises a GPU");
        let format = PixelFormat::bayer16(BayerPattern::Rggb, 12).unwrap();
        let layout = FrameLayout::new(format, 512, 384).unwrap();
        let pool = FramePool::new(layout, 8, &gpu.pinned_allocator()).unwrap();
        let bus = FrameBus::new();
        let uploads = Arc::new(Uploads::default());
        let (tx, rx) = channel();
        let sessions: Vec<Session> = (0..3)
            .map(|i| {
                let tx = tx.clone();
                let params = PreviewParams {
                    width: 128,
                    height: 128,
                    ..PreviewParams::default()
                };
                let s = Session::start(&bus, compute.clone(), params, move |p| {
                    let _ = tx.send((i, p));
                })
                .unwrap();
                s.share_uploads(uploads.clone());
                s
            })
            .collect();
        // Each frame published once all three have previewed the last, so each sees each.
        let mut seen = [0u64; 3];
        for seq in 1..=12 {
            bus.publish(frame(&pool, seq));
            let mut got = [false; 3];
            while got != [true; 3] {
                let (i, p) = rx
                    .recv_timeout(Duration::from_secs(10))
                    .unwrap_or_else(|_| panic!("no preview: {:?}", sessions[0].last_error()));
                if p.meta.seq != seq {
                    continue;
                }
                let decoded = tetera_imaging::jpeg::decode_rgb(&p.jpeg).unwrap();
                let mean = decoded.data().iter().map(|&v| f64::from(v)).sum::<f64>()
                    / decoded.data().len() as f64;
                assert_eq!(
                    mean > 128.0,
                    seq.is_multiple_of(2),
                    "session {i}'s preview of frame {seq}: its mean {mean:.0}"
                );
                got[i] = true;
                seen[i] += 1;
            }
        }
        assert_eq!(seen, [12; 3]);
        assert_eq!(
            uploads.counts(),
            (12, 24),
            "each frame copied once, and taken twice"
        );
        // Unshared, a session copies its own, and the shared copies are left alone.
        drop(sessions);
        let (tx, rx) = channel();
        let alone = Session::start(&bus, compute.clone(), PreviewParams::default(), move |p| {
            let _ = tx.send(p);
        })
        .unwrap();
        bus.publish(frame(&pool, 13));
        let p = rx.recv_timeout(Duration::from_secs(10)).expect("a preview");
        assert_eq!(p.meta.seq, 13);
        drop(alone);
        assert_eq!(uploads.counts(), (12, 24));
    }
}
