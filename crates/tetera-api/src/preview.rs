//! The `preview` Thing (ADR-0019): the defaults a client's preview starts from, the sessions
//! open, the live statistics, and the stream: a WebSocket of frames for each client, each a
//! header and a JPEG, paced by the client's acknowledgements and lowered on a slow link.

use crate::camera::CameraThing;
use crate::instrument::Instrument;
use anyhow::Context;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Instant;
use teta_wot::http::Subscriber;
use teta_wot::prelude::*;
use tetera_acquire::protocol::{AckWindow, ClientState, Header, LinkControl};
use tetera_acquire::stats::FASTEST;
use tetera_acquire::{
    LiveStatistics, LiveStats, Preview, PreviewParams, Session, SessionStats, StatsParams,
};
use tetera_core::{Clock, Error, Rect};
use tokio::sync::Notify;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// An open session, as `sessions` shows it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct SessionInfo {
    /// Its number, from 1 since the server started.
    pub id: u64,
    /// What it makes.
    pub params: PreviewParams,
    /// The slow link's step: 0 at its best, up to 4 (ADR-0019).
    pub link_step: usize,
    /// What its session has done.
    pub stats: SessionStats,
    /// Frames sent.
    pub sent: u64,
    /// Frames the socket hadn't taken yet, replaced by newer ones.
    pub dropped: u64,
    /// Frames sent and not yet acknowledged.
    pub in_flight: usize,
    /// From the last acknowledged frame's exposure's end to its acknowledgement, ms: an
    /// upper bound on the time to the client's paint.
    pub latency: Option<f64>,
}

/// What the live statistics are worked out over, in the frame's pixels: each `null` for the
/// server's own. Written whole: what it leaves out is `null`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct StatisticsRegion {
    /// The region whose statistics are worked out; the whole frame when `null`.
    pub roi: Option<Rect>,
    /// The row the row profile runs along; the middle when `null`.
    pub row: Option<u32>,
    /// The column the column profile runs down; the middle when `null`.
    pub column: Option<u32>,
}

impl StatisticsRegion {
    /// Why it doesn't fit a `width` × `height` frame, if it doesn't.
    fn misfit(&self, width: u32, height: u32) -> Option<String> {
        let frame = Rect::new(0, 0, width, height);
        if let Some(roi) = self.roi
            && (roi.is_empty() || !frame.contains_rect(&roi))
        {
            return Some(format!(
                "the region {roi:?} isn't inside the {width} × {height} frame, or is empty"
            ));
        }
        match (self.row, self.column) {
            (Some(row), _) if row >= height => {
                Some(format!("row {row} is past the frame's {height} rows"))
            }
            (_, Some(column)) if column >= width => Some(format!(
                "column {column} is past the frame's {width} columns"
            )),
            _ => None,
        }
    }

    /// What the live statistics take for it.
    fn params(&self) -> StatsParams {
        StatsParams {
            mask: STATISTICS_MASK,
            roi: self.roi,
            row: self.row,
            column: self.column,
            ..StatsParams::default()
        }
    }
}

/// The live preview.
#[derive(Thing)]
pub struct PreviewThing {
    /// What a client's preview starts from, and takes for what its state leaves out: the
    /// viewport, the region, the quality and the most frames a second. The white balance is
    /// the camera's.
    #[setting(default = PreviewParams::default())]
    defaults: Prop<PreviewParams>,
    /// The live statistics of the camera's latest frame, up to 10 a second while it streams:
    /// a histogram for each colour, the saturation mask (48 × 32), profiles through a row and
    /// a column, a region's statistics, and a focus value. `statistics_region` sets the row,
    /// the column and the region, and each set says which they are of.
    #[property(readonly, default = None)]
    statistics: Prop<Option<LiveStatistics>>,
    region: Mutex<StatisticsRegion>,
    instrument: OnceLock<Arc<Instrument>>,
    camera: OnceLock<Arc<CameraThing>>,
    open: Mutex<BTreeMap<u64, SessionInfo>>,
    next: AtomicU64,
    live: Mutex<Option<LiveStats>>,
}

/// The live statistics' mask: 48 × 32 cells, small enough to read 10 times a second.
pub const STATISTICS_MASK: [u32; 2] = [48, 32];

/// The newest preview not yet sent, between a session's thread and its socket.
#[derive(Default)]
pub(crate) struct Slot {
    preview: Mutex<Option<Preview>>,
    pub(crate) ready: Notify,
    /// Previews replaced before they were sent: held back by the window.
    held: AtomicU64,
}

impl Slot {
    pub(crate) fn put(&self, preview: Preview) {
        if lock(&self.preview).replace(preview).is_some() {
            self.held.fetch_add(1, Ordering::Relaxed);
        }
        self.ready.notify_one();
    }

    pub(crate) fn take(&self) -> Option<Preview> {
        lock(&self.preview).take()
    }
}

impl PreviewThing {
    /// The defaults, with the camera's white balance.
    pub(crate) fn defaults(&self) -> PreviewParams {
        let mut defaults = self.defaults.get();
        if let Some(camera) = self.camera.get() {
            defaults.white_balance = camera.gains();
        }
        defaults
    }

    /// One client's stream, until it leaves or the server stops.
    async fn serve(&self, subscriber: &mut Subscriber<ClientState>) -> anyhow::Result<()> {
        let instrument = self.instrument.get().context("not started")?.clone();
        let wanted = |state: &ClientState| {
            let defaults = self.defaults();
            state.params(&defaults).unwrap_or(defaults)
        };
        let slot = Arc::new(Slot::default());
        let into = slot.clone();
        let session = Session::start_with(
            &instrument.bus,
            instrument.previews.clone(),
            instrument.registry(),
            wanted(&subscriber.params()),
            move |p| into.put(p),
        )?;
        session.share_uploads(instrument.uploads.clone());
        session.set_calibration(Some(instrument.calibration_source()));
        session.set_recipes(Some(instrument.recipe_source()));
        let id = self.next.fetch_add(1, Ordering::Relaxed) + 1;
        let clock = instrument.clock.clone();
        let mut window = AckWindow::default();
        let mut link = LinkControl::new(Instant::now());
        let mut held = 0;
        let mut exposures = BTreeMap::new();
        let mut latency = None;
        let result = loop {
            tokio::select! {
                changed = subscriber.changed() => {
                    if !changed {
                        break Ok(());
                    }
                    let state = subscriber.params();
                    if let Some(seq) = state.ack {
                        window.ack(seq, Instant::now());
                        if let Some(end) = exposures.remove(&seq) {
                            let since = clock.now().saturating_since(end);
                            latency = Some(since.as_secs_f64() * 1e3);
                        }
                        exposures.retain(|s, _| *s > seq);
                    }
                }
                () = slot.ready.notified() => {}
            }
            let params = wanted(&subscriber.params());
            if params != session.params()
                && let Err(e) = session.set_params(params)
            {
                break Err(e.into());
            }
            let now = Instant::now();
            let replaced = slot.held.load(Ordering::Relaxed);
            for _ in held..replaced {
                link.record(now, true);
            }
            held = replaced;
            if window.open()
                && let Some(p) = slot.take()
                && window.is_new(p.meta.seq)
            {
                // Both times through the clock's one mapping to UTC (ADR-0006), so their
                // difference is the monotonic clock's, whatever the wall clock does.
                let end = clock.utc(p.meta.exposure_end);
                let header = Header {
                    seq: p.meta.seq,
                    exposure_start: p.meta.exposure_start,
                    exposure_end: p.meta.exposure_end,
                    exposure_end_utc_us: end.unix_nanos() / 1_000,
                    sent_utc_us: clock.utc(clock.now()).unix_nanos() / 1_000,
                    width: p.width,
                    height: p.height,
                    quality: p.quality,
                    lowered: link.step() > 0,
                    latency_us: latency.map(|ms| (ms * 1e3) as u32),
                    shown: Some(p.shown),
                    steady: Some(p.steady),
                };
                if !subscriber.send(header.message(&p.jpeg)) {
                    break Ok(());
                }
                window.sent(p.meta.seq, now);
                exposures.insert(p.meta.seq, p.meta.exposure_end);
                link.record(now, false);
            }
            if let Err(e) = session.set_link(link.link()) {
                break Err(e.into());
            }
            lock(&self.open).insert(
                id,
                SessionInfo {
                    id,
                    params: session.params(),
                    link_step: link.step(),
                    stats: session.stats(),
                    sent: subscriber.sent(),
                    dropped: subscriber.dropped(),
                    in_flight: window.in_flight(),
                    latency,
                },
            );
        };
        lock(&self.open).remove(&id);
        tokio::task::spawn_blocking(move || session.stop()).await?;
        result
    }
}

#[thing_impl]
impl PreviewThing {
    /// Finds the instrument and the camera Thing, and starts the live statistics.
    #[on_start]
    async fn start(&self, ctx: ThingCtx) -> anyhow::Result<()> {
        let server = ctx.server();
        let instrument = server
            .service::<Instrument>()
            .context("the server has no instrument")?;
        let camera = server
            .thing_ref::<CameraThing>("camera")
            .context("the server has no camera Thing")?;
        let _ = self.camera.set(Arc::clone(ThingRef::thing(&camera)));
        let me = server
            .thing_ref::<PreviewThing>(ctx.name())
            .context("the preview Thing isn't on the server")?;
        let me = Arc::downgrade(ThingRef::thing(&me));
        // Under the region's lock, as a write sets both.
        let region = lock(&self.region);
        let live = LiveStats::start(&instrument.bus, FASTEST, region.params(), move |worked| {
            if let (Ok(s), Some(me)) = (worked, me.upgrade()) {
                let _ = me.statistics.set(Some(s));
            }
        })?;
        *lock(&self.live) = Some(live);
        drop(region);
        let _ = self.instrument.set(instrument);
        Ok(())
    }

    /// Stops the live statistics.
    #[on_stop]
    async fn stop_statistics(&self) {
        let live = lock(&self.live).take();
        if let Some(live) = live {
            let _ = tokio::task::spawn_blocking(move || live.stop()).await;
        }
    }

    /// The previews open: each one's parameters and link, the frames sent, dropped and in
    /// flight, and its latency.
    #[property]
    async fn sessions(&self) -> Result<Vec<SessionInfo>, PropertyError> {
        Ok(lock(&self.open).values().cloned().collect())
    }

    /// What the live statistics are worked out over: the region, and the row and column of
    /// the profiles, in the frame's pixels.
    #[property]
    async fn statistics_region(&self) -> Result<StatisticsRegion, PropertyError> {
        Ok(lock(&self.region).clone())
    }

    /// Sets what the live statistics are worked out over, from the next frame: refused unless
    /// the region is inside the camera's frame and not empty, and the row and column are in it.
    #[setter(statistics_region)]
    async fn set_statistics_region(&self, value: StatisticsRegion) -> Result<(), PropertyError> {
        let camera = self
            .camera
            .get()
            .ok_or_else(|| PropertyError::failed(anyhow::anyhow!("not started")))?;
        let (width, height) = camera.frame_size()?;
        if let Some(why) = value.misfit(width, height) {
            let json = serde_json::to_value(&value).unwrap_or_default();
            return Err(crate::error::property(
                Error::invalid_argument(why),
                Some(&json),
            ));
        }
        // Under the region's lock, so the property and what is worked out agree.
        let mut region = lock(&self.region);
        if let Some(live) = lock(&self.live).as_ref() {
            live.set_params(value.params());
        }
        *region = value;
        Ok(())
    }

    /// The live preview: a WebSocket of frames, each a 96-byte header and a JPEG (ADR-0019).
    /// The client sends its whole state as JSON, `{"width", "height", "roi", "quality",
    /// "max_rate", "ack"}`, when it changes and once it has painted each frame, by its
    /// sequence number; no more than two frames go unacknowledged.
    #[binary_stream]
    async fn stream(&self, mut subscriber: Subscriber<ClientState>) {
        if let Err(e) = self.serve(&mut subscriber).await {
            tracing::warn!("a preview stream failed: {e:#}");
        }
    }
}

#[cfg(test)]
impl PreviewThing {
    /// The frame the live statistics were last worked out from.
    pub(crate) fn statistics_seq(&self) -> Option<u64> {
        self.statistics.get().map(|s| s.seq)
    }

    /// Whether the live statistics' thread runs.
    pub(crate) fn statistics_running(&self) -> bool {
        lock(&self.live).is_some()
    }
}

#[cfg(test)]
mod tests;
