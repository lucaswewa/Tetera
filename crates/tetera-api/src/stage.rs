//! The `stage` Thing: where the stage is and what it is doing, kept current while it moves,
//! so clients can watch it; moves that end when the stage is still, and stop it if cancelled;
//! jogs, a halt, and homing.
//!
//! A jog is held by the page that asked for it: asked for again, the same, within its hold, it
//! goes on; not, the Thing stops it, so a page that goes mid-jog never leaves the stage running
//! (Q84).
//! While a hardware job runs, moves, jogs and homing are refused, naming the job; a halt and
//! a jog's end never are (Q85, ADR-0041). A halt cancels the hardware jobs, as their next step
//! would move the stage again (P4.07b″).

use crate::error;
use crate::instrument::Instrument;
use anyhow::Context;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, Weak};
use std::time::Duration;
use teta_wot::prelude::*;
use tetera_core::{Error, StagePos, Um};
use tetera_hal::stage::{Axis, Stage, StageCapabilities, StageEvent, StageReading, StageState};
use tetera_jobs::JobService;
use tokio::task::JoinHandle;
use tokio::time::Instant;

/// How often the stage is read to keep its properties current.
pub const WATCH: Duration = Duration::from_millis(10);

/// The longest a move, a jog's end or homing may take before its action gives up.
pub const LONGEST: Duration = Duration::from_secs(300);

/// The shortest and longest a jog may be held unrenewed, ms.
pub const HOLDS_MS: (u64, u64) = (50, 10_000);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// A jog under way, held by the page that asked for it: stopped unless asked for again before
/// `until`.
#[derive(Debug, Clone, Copy)]
struct Held {
    axis: Axis,
    /// Its speed, µm/s, below zero going back.
    speed: f64,
    until: Instant,
    /// Which jog it is, for its watchdog to know it from a later one.
    nth: u64,
}

/// The motorised stage.
#[derive(Thing)]
pub struct StageThing {
    /// Where the stage is, µm.
    #[property(readonly, default = StagePos::default())]
    position: Prop<StagePos>,
    /// What it is doing: idle, moving, jogging, homing, or in alarm.
    #[property(readonly, default = StageState::Idle)]
    state: Prop<StageState>,
    /// Whether it is moving: a move, a jog or homing.
    #[property(readonly, default = false)]
    moving: Prop<bool>,
    /// The speed of a move that names none, µm/s.
    #[setting(default = 5_000.0, gt = 0, le = 100_000)]
    speed: Prop<f64>,
    /// Why the stage is in alarm, as it said, while it is; `null` when it isn't.
    #[property(readonly, default = None)]
    alarm: Prop<Option<String>>,
    /// The last failure the stage told of since it last moved, for an alarm's reason.
    failed: Mutex<Option<String>>,
    stage: OnceLock<Arc<dyn Stage>>,
    watcher: Mutex<Option<JoinHandle<()>>>,
    /// The jobs, for a move during a hardware job to be refused.
    jobs: OnceLock<Arc<JobService>>,
    /// The jog under way, if one is held.
    held: Arc<Mutex<Option<Held>>>,
    /// Jogs started, to number them.
    jogs: AtomicU64,
    /// One jog asked for at a time, so a renewal and a start don't cross.
    jogging: tokio::sync::Mutex<()>,
}

impl StageThing {
    fn stage(&self) -> Result<Arc<dyn Stage>, ActionError> {
        self.stage
            .get()
            .cloned()
            .ok_or_else(|| ActionError::handled("the stage hasn't started"))
    }

    /// Refused, naming it, while a hardware job holds the stage.
    fn free(&self) -> Result<(), ActionError> {
        match self
            .jobs
            .get()
            .and_then(|jobs| crate::jobs::holding(jobs, "stage", "move it"))
        {
            Some(busy) => Err(error::action(busy)),
            None => Ok(()),
        }
    }

    /// The properties set from `reading`, if they changed.
    fn show(&self, reading: &StageReading) {
        if self.position.get() != reading.position {
            let _ = self.position.set(reading.position);
        }
        if !reading.state.is_still() {
            lock(&self.failed).take();
        }
        let alarm = (reading.state == StageState::Alarm).then(|| self.reason());
        if self.alarm.get() != alarm {
            let _ = self.alarm.set(alarm);
        }
        if self.state.get() != reading.state {
            let _ = self.state.set(reading.state);
            let _ = self.moving.set(!reading.state.is_still());
        }
    }

    /// Why the stage is in alarm: what it last said went wrong.
    fn reason(&self) -> String {
        lock(&self.failed)
            .clone()
            .unwrap_or_else(|| "the stage didn't say why".into())
    }

    /// Keeps the stage's failures, on a thread of its own, for an alarm to say why: the
    /// watcher shows it with the alarm, within its period, whichever comes first.
    fn follow(me: Weak<Self>, stage: &Arc<dyn Stage>) -> anyhow::Result<()> {
        let events = stage.subscribe();
        std::thread::Builder::new()
            .name("stage events".into())
            .spawn(move || {
                while let Ok(event) = events.recv() {
                    let Some(thing) = me.upgrade() else {
                        return;
                    };
                    if let StageEvent::Error { message, .. } = event {
                        *lock(&thing.failed) = Some(message);
                    }
                }
            })?;
        Ok(())
    }

    /// Runs `start` on the stage, then waits until it is still: its reading then. A
    /// cancellation stops the stage.
    async fn until_still(
        &self,
        ctx: &ActionCtx,
        start: impl FnOnce(&dyn Stage) -> tetera_core::Result<()> + Send + 'static,
    ) -> Result<StageReading, ActionError> {
        let stage = self.stage()?;
        let moving = stage.clone();
        let mut done = tokio::task::spawn_blocking(move || {
            start(&*moving)?;
            moving.wait(LONGEST)
        });
        let reading = tokio::select! {
            finished = &mut done => finished.map_err(anyhow::Error::from)?,
            _ = ctx.cancelled() => {
                let stopping = stage.clone();
                tokio::task::spawn_blocking(move || stopping.stop())
                    .await
                    .map_err(anyhow::Error::from)?
                    .map_err(error::action)?;
                let _ = done.await;
                return Err(error::action(Error::cancelled(
                    "the move was cancelled, and the stage stopped",
                )));
            }
        }
        .map_err(error::action)?;
        self.show(&reading);
        Ok(reading)
    }
}

/// Stops jog `nth` once it has gone unrenewed past its hold, unless it ended first.
async fn watch_jog(held: Arc<Mutex<Option<Held>>>, stage: Arc<dyn Stage>, nth: u64) {
    loop {
        let until = match *lock(&held) {
            Some(h) if h.nth == nth => h.until,
            _ => return,
        };
        tokio::time::sleep_until(until).await;
        // Renewed meanwhile, it is watched to its new hold; ended, or another, left alone.
        let lapsed = {
            let mut now = lock(&held);
            match *now {
                Some(h) if h.nth == nth && Instant::now() >= h.until => now.take(),
                _ => None,
            }
        };
        if let Some(h) = lapsed {
            tracing::warn!(
                axis = ?h.axis,
                "a jog wasn't asked for again within its hold, so it was stopped"
            );
            if let Ok(Err(e)) = tokio::task::spawn_blocking(move || stage.stop_jog()).await {
                tracing::error!(error = %e, "the jog couldn't be stopped");
            }
            return;
        }
    }
}

#[cfg(test)]
impl StageThing {
    /// The position its property shows.
    pub(crate) fn shown_position(&self) -> StagePos {
        self.position.get()
    }
}

#[thing_impl]
impl StageThing {
    /// Finds the stage, shows where it is, and keeps its properties current.
    #[on_start]
    async fn start(&self, ctx: ThingCtx) -> anyhow::Result<()> {
        let server = ctx.server();
        let instrument = server
            .service::<Instrument>()
            .context("the server has no instrument")?;
        let stage: Arc<dyn Stage> = instrument.stage.clone();
        let me = server
            .thing_ref::<StageThing>(ctx.name())
            .context("the stage Thing isn't on the server")?;
        let me = Arc::clone(ThingRef::thing(&me));
        // Subscribed before the first reading, so no failure falls between them.
        Self::follow(Arc::downgrade(&me), &stage)?;
        self.show(&stage.reading().map_err(anyhow::Error::new)?);
        let _ = self.stage.set(stage.clone());
        if let Some(jobs) = server.service::<JobService>() {
            let _ = self.jobs.set(jobs);
        }
        let watcher = tokio::spawn(async move {
            let mut tick = tokio::time::interval(WATCH);
            loop {
                tick.tick().await;
                if let Ok(reading) = stage.reading() {
                    me.show(&reading);
                }
            }
        });
        *self.watcher.lock().unwrap_or_else(PoisonError::into_inner) = Some(watcher);
        Ok(())
    }

    /// Stops keeping its properties current.
    #[on_stop]
    async fn stop_watching(&self) {
        if let Some(watcher) = self
            .watcher
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
        {
            watcher.abort();
        }
    }

    /// What the stage can do: its axes, their travel and fastest speeds, its resolution.
    #[property]
    async fn capabilities(&self) -> Result<StageCapabilities, PropertyError> {
        self.stage
            .get()
            .map(|s| s.capabilities())
            .ok_or_else(|| PropertyError::failed(anyhow::anyhow!("not started")))
    }

    /// Moves to (`x`, `y`, `z`) µm at `speed` µm/s, or at the stage's `speed`, and ends when
    /// the stage is still there: its reading then. Cancelling it stops the stage.
    #[action(global_lock = false)]
    async fn move_to(
        &self,
        ctx: ActionCtx,
        x: f64,
        y: f64,
        z: f64,
        #[param(default)] speed: Option<f64>,
    ) -> Result<StageReading, ActionError> {
        self.free()?;
        let speed = Some(speed.unwrap_or_else(|| self.speed.get()));
        let target = StagePos::new(Um(x), Um(y), Um(z));
        self.until_still(&ctx, move |s| s.move_to(target, speed))
            .await
    }

    /// Moves by (`dx`, `dy`, `dz`) µm from where the stage is, as `move_to` does.
    #[action(global_lock = false)]
    async fn move_by(
        &self,
        ctx: ActionCtx,
        #[param(default = 0.0)] dx: f64,
        #[param(default = 0.0)] dy: f64,
        #[param(default = 0.0)] dz: f64,
        #[param(default)] speed: Option<f64>,
    ) -> Result<StageReading, ActionError> {
        self.free()?;
        let speed = Some(speed.unwrap_or_else(|| self.speed.get()));
        let delta = StagePos::new(Um(dx), Um(dy), Um(dz));
        self.until_still(&ctx, move |s| s.move_by(delta, speed))
            .await
    }

    /// Starts moving along `axis` at `speed` µm/s, below zero to go back, until `stop_jog`,
    /// `halt`, the end of the travel, or `hold_ms` without being asked for again. Asked for
    /// again along the same axis at the same speed while it jogs, it goes on, held anew; any
    /// other jog is refused until it stops. It ends once the jog has started.
    #[action(global_lock = false)]
    async fn jog(
        &self,
        axis: Axis,
        speed: f64,
        #[param(default = 500)] hold_ms: u64,
    ) -> Result<(), ActionError> {
        let stage = self.stage()?;
        self.free()?;
        let (least, most) = HOLDS_MS;
        if !(least..=most).contains(&hold_ms) {
            return Err(error::action(Error::invalid_argument(format!(
                "a jog is held {least} to {most} ms, not {hold_ms}"
            ))));
        }
        let until = Instant::now() + Duration::from_millis(hold_ms);
        let _one = self.jogging.lock().await;
        {
            let mut held = lock(&self.held);
            if let Some(h) = held.as_mut()
                && h.axis == axis
                && h.speed == speed
                && stage
                    .reading()
                    .is_ok_and(|r| r.state == StageState::Jogging)
            {
                h.until = until;
                return Ok(());
            }
        }
        let starting = stage.clone();
        tokio::task::spawn_blocking(move || starting.jog(axis, speed))
            .await
            .map_err(anyhow::Error::from)?
            .map_err(error::action)?;
        let nth = self.jogs.fetch_add(1, Ordering::Relaxed);
        *lock(&self.held) = Some(Held {
            axis,
            speed,
            until,
            nth,
        });
        tokio::spawn(watch_jog(self.held.clone(), stage, nth));
        Ok(())
    }

    /// Ends a jog, and ends when the stage is still: its reading then. Never refused.
    #[action(global_lock = false)]
    async fn stop_jog(&self, ctx: ActionCtx) -> Result<StageReading, ActionError> {
        lock(&self.held).take();
        self.until_still(&ctx, |s| s.stop_jog()).await
    }

    /// Stops whatever the stage is doing: its reading once it is still. Never refused.
    ///
    /// The hardware jobs, the one running and those waiting, are cancelled, as their next step
    /// would move it again. (`stop` is the Thing's own, for the server to stop it.)
    #[action(global_lock = false)]
    async fn halt(&self, ctx: ActionCtx) -> Result<StageReading, ActionError> {
        lock(&self.held).take();
        // At once, beside the stop: neither waits for the other, and the watch goes on whatever
        // becomes of this call.
        if let Some(jobs) = self.jobs.get().cloned() {
            let stage = self.stage()?;
            tokio::task::spawn_blocking(move || end_jobs(&jobs, &*stage));
        }
        self.until_still(&ctx, |s| s.stop()).await
    }

    /// Homes the stage, which clears an alarm, and ends when it is home: its reading then.
    #[action(global_lock = false)]
    async fn home(&self, ctx: ActionCtx) -> Result<StageReading, ActionError> {
        self.free()?;
        self.until_still(&ctx, |s| s.home()).await
    }
}

/// Cancels the hardware jobs, and until they have ended, stops any move that one starts before it
/// hears of it.
fn end_jobs(jobs: &JobService, stage: &dyn Stage) {
    let cancelled = jobs.cancel_hardware();
    let since = Instant::now();
    while since.elapsed() < LONGEST && jobs.active().iter().any(|j| cancelled.contains(&j.id)) {
        if stage.reading().is_ok_and(|r| !r.state.is_still())
            && let Err(e) = stage.stop()
        {
            tracing::warn!("a halted job's move wasn't stopped: {e}");
        }
        std::thread::sleep(WATCH);
    }
}

#[cfg(test)]
mod tests;
