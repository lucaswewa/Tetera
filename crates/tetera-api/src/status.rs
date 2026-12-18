//! The `status` Thing (P1.20a, plan §6.14): each subsystem's health with its reasons, and the
//! roll-up, the worst of them: OK, Degraded or Fault. A thread of its own reads the instrument
//! each second and says when the roll-up, or a subsystem's level, changes.
//!
//! - **The camera:** streaming without a frame for [`STALL`], a fault; more than a tenth of
//!   its frames dropped since the last look, degraded. While a hardware job holds it (a
//!   capture, a scan, autofocus, a calibration), its silence is the job's, and the job's own
//!   time-outs judge it (P2.00). Disconnected, a fault, saying since when and why, until its
//!   driver says it is back; its silence is timed again from then (P5.03c″).
//! - **The stage:** in alarm, a fault, until it is homed; no reading, a fault.
//! - **The GPU:** on the CPU when the configuration asked for the GPU, degraded; from
//!   `nvidia-smi`, its temperature, degraded from [`GPU_WARM_C`], a fault from [`GPU_HOT_C`],
//!   and its memory nearly full, degraded.
//! - **The disks,** the data root's and the scratch root's: free space below [`DISK_LOW`] or
//!   a twentieth, degraded; below [`DISK_FULL`] or a hundredth, a fault.
//! - **The jobs:** one failed in the last hour, or one that has made no progress for
//!   [`STUCK`], degraded.
//! - **WSL:** the wall clock drifted past a second from Tetera's, degraded; memory below a
//!   tenth, degraded, below a thirtieth, a fault.
//! - **The extensions:** one that failed to load at this start, degraded, with why (P2.01c).

use crate::camera::{CameraThing, Disconnection, FrameCount};
use crate::host::{self, Disk, Memory};
use crate::instrument::{Compute, Instrument};
use crate::server::Roots;
use anyhow::Context;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::mpsc::{RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use teta_wot::prelude::*;
use tetera_core::{Clock, SystemClock, UtcTime};
use tetera_hal::stage::{StageReading, StageState};
use tetera_jobs::{Job, JobKind, JobService, JobState};

/// How long a streaming camera may go without a frame before it is a fault.
pub const STALL: Duration = Duration::from_secs(2);
/// How long a running job may go without progress before it is said to be stuck.
pub const STUCK: Duration = Duration::from_secs(600);
/// How long ago a failed job still degrades the jobs' health.
pub const FAILED_LATELY: Duration = Duration::from_secs(3_600);
/// A disk's free space below which it is degraded, bytes.
pub const DISK_LOW: u64 = 10 << 30;
/// A disk's free space below which it is a fault, bytes.
pub const DISK_FULL: u64 = 1 << 30;
/// The GPU's temperature from which it is degraded, °C.
pub const GPU_WARM_C: f64 = 85.0;
/// The GPU's temperature from which it is a fault, °C.
pub const GPU_HOT_C: f64 = 95.0;
/// How often the status is read.
pub const EVERY: Duration = Duration::from_secs(1);
/// How often `nvidia-smi` is asked, in reads.
const GPU_EVERY: u32 = 5;

/// A health: fine, worse, or failing; ordered, so the worst is the greatest.
#[derive(
    Debug,
    Clone,
    Copy,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Serialize,
    Deserialize,
    JsonSchema,
)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    /// Fine.
    #[default]
    Ok,
    /// Working, worse than it should.
    Degraded,
    /// Failing.
    Fault,
}

/// A subsystem's health.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Subsystem {
    /// Its name: `camera`, `stage`, `gpu`, `disks`, `jobs`, `wsl` or `extensions`.
    pub name: String,
    /// Its level: the worst of its reasons'.
    pub level: Level,
    /// Why it is at its level, or what it is doing when OK.
    pub reasons: Vec<String>,
}

impl Subsystem {
    /// Subsystem `name`, OK until told otherwise.
    fn new(name: &str) -> Self {
        Self {
            name: name.into(),
            ..Self::default()
        }
    }

    /// Notes `reason`, at `level`: the subsystem's level the worst of them.
    fn says(&mut self, level: Level, reason: impl Into<String>) {
        self.level = self.level.max(level);
        self.reasons.push(reason.into());
    }
}

/// The instrument's health: each subsystem's, and the worst of them.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Status {
    /// The roll-up: the worst subsystem's level.
    pub level: Level,
    /// Each subsystem's health.
    pub subsystems: Vec<Subsystem>,
    /// When it was read.
    pub at: UtcTime,
}

impl Status {
    /// The roll-up of `subsystems`, read at `at`: the worst of their levels.
    pub fn of(subsystems: Vec<Subsystem>, at: UtcTime) -> Self {
        let level = subsystems.iter().map(|s| s.level).max().unwrap_or_default();
        Self {
            level,
            subsystems,
            at,
        }
    }

    /// Each level, the roll-up's and each subsystem's: what a change is said on.
    fn levels(&self) -> (Level, Vec<(String, Level)>) {
        (
            self.level,
            self.subsystems
                .iter()
                .map(|s| (s.name.clone(), s.level))
                .collect(),
        )
    }
}

fn gib(bytes: u64) -> f64 {
    bytes as f64 / f64::from(1u32 << 30)
}

/// What the camera did since the last look: how long it has gone without a frame while
/// streaming, and the frames it delivered and dropped.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Seen {
    /// How long without a frame, while streaming.
    pub silent: Option<Duration>,
    /// Frames delivered since the last look.
    pub delivered: u64,
    /// Frames dropped since the last look.
    pub dropped: u64,
}

/// The camera's health: streaming, and what it did since the last look, `seen`; or held by
/// the hardware job `held`, whose wait for each frame has a time-out of its own.
pub fn camera(streaming: bool, seen: Seen, held: Option<&str>) -> Subsystem {
    let mut s = Subsystem::new("camera");
    if let Some(job) = held {
        // The job stops the live stream, or waits between frames as long as a move, an
        // autofocus or a pause takes, and its frames go to its own sink, not the one counted.
        s.reasons.push(format!("held by `{job}`"));
        return s;
    }
    if !streaming {
        s.reasons.push("not streaming".into());
        return s;
    }
    match seen.silent {
        Some(d) if d >= STALL => s.says(
            Level::Fault,
            format!("streaming, but no frame for {:.1} s", d.as_secs_f64()),
        ),
        _ => s.reasons.push("streaming".into()),
    }
    let (dropped, all) = (seen.dropped, seen.dropped + seen.delivered);
    if dropped * 10 > all {
        s.says(
            Level::Degraded,
            format!("{dropped} of {all} frames dropped since the last look"),
        );
    }
    s
}

/// The camera's health while it is disconnected, `gone`, read at `now`: a fault, saying since
/// when, how long, and why, until its driver says it is back (P5.03c″).
pub fn disconnected(gone: &Disconnection, now: UtcTime) -> Subsystem {
    let mut s = Subsystem::new("camera");
    let since =
        UtcTime::from_unix_nanos(gone.since.unix_nanos().div_euclid(1_000_000_000) * 1_000_000_000);
    let secs = now.nanos_since(gone.since).max(0) / 1_000_000_000;
    s.says(
        Level::Fault,
        format!("disconnected since {since}, {secs} s ago: {}", gone.why),
    );
    s
}

/// The stage's health, from its `reading`.
pub fn stage(reading: tetera_core::Result<StageReading>) -> Subsystem {
    let mut s = Subsystem::new("stage");
    match reading {
        Ok(r) if r.state == StageState::Alarm => {
            s.says(Level::Fault, "in alarm: home it to clear it");
        }
        Ok(r) => s.reasons.push(format!("{:?}", r.state).to_lowercase()),
        Err(e) => s.says(Level::Fault, format!("no reading: {e}")),
    }
    s
}

/// What `nvidia-smi` says of the GPU now.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct GpuNow {
    /// Its temperature, °C.
    pub temperature_c: f64,
    /// Its memory in use, MiB.
    pub used_mib: f64,
    /// Its memory, MiB.
    pub total_mib: f64,
}

/// The first GPU's line of `nvidia-smi --query-gpu=temperature.gpu,memory.used,memory.total
/// --format=csv,noheader,nounits`: its temperature, and its memory in use and in all.
pub fn parse_nvidia_smi(text: &str) -> Option<GpuNow> {
    let line = text.lines().next()?;
    let mut v = line.split(',').map(|f| f.trim().parse::<f64>().ok());
    Some(GpuNow {
        temperature_c: v.next()??,
        used_mib: v.next()??,
        total_mib: v.next()??,
    })
}

/// What `nvidia-smi` says of the GPU, if it is there and answers.
fn nvidia_smi() -> Option<GpuNow> {
    let out = std::process::Command::new("nvidia-smi")
        .args([
            "--query-gpu=temperature.gpu,memory.used,memory.total",
            "--format=csv,noheader,nounits",
        ])
        .output()
        .ok()?;
    out.status.success().then_some(())?;
    parse_nvidia_smi(&String::from_utf8_lossy(&out.stdout))
}

/// The GPU's health: where the camera renders, or, when it `renders` nothing as a camera that
/// isn't virtual doesn't, where the previews are made (P5.01a); whether the configuration
/// asked for the GPU, and what `nvidia-smi` says.
pub fn gpu(compute: &Compute, renders: bool, wanted: bool, now: Option<GpuNow>) -> Subsystem {
    let mut s = Subsystem::new("gpu");
    if compute.backend == "cuda" {
        let what = if renders {
            "the camera renders"
        } else {
            "the previews are made"
        };
        s.reasons.push(format!(
            "{what} on {}",
            compute.device.as_deref().unwrap_or("the GPU")
        ));
    } else {
        let why = compute.reason.as_deref().unwrap_or("no reason given");
        if wanted {
            s.says(
                Level::Degraded,
                format!("on the CPU, though the GPU was asked for: {why}"),
            );
        } else {
            s.reasons.push(format!("on the CPU: {why}"));
        }
    }
    match now {
        Some(g) => {
            let t = g.temperature_c;
            if t >= GPU_HOT_C {
                s.says(Level::Fault, format!("{t:.0} °C, hot"));
            } else if t >= GPU_WARM_C {
                s.says(Level::Degraded, format!("{t:.0} °C, warm"));
            } else {
                s.reasons.push(format!("{t:.0} °C"));
            }
            let share = g.used_mib / g.total_mib.max(1.0);
            let used = format!("{:.0} of {:.0} MiB in use", g.used_mib, g.total_mib);
            if share >= 0.95 {
                s.says(Level::Degraded, format!("memory nearly full: {used}"));
            } else {
                s.reasons.push(used);
            }
        }
        None if compute.backend == "cuda" => s.reasons.push("nvidia-smi doesn't answer".into()),
        None => {}
    }
    s
}

/// The disks' health: each one's free space against its thresholds.
pub fn disks(disks: &[Disk]) -> Subsystem {
    let mut s = Subsystem::new("disks");
    for d in disks {
        let share = d.free as f64 / d.total.max(1) as f64;
        let free = format!(
            "{}, {}: {:.1} GiB free of {:.1}",
            d.role,
            d.path,
            gib(d.free),
            gib(d.total)
        );
        if d.free < DISK_FULL || share < 0.01 {
            s.says(Level::Fault, format!("{free}, nearly full"));
        } else if d.free < DISK_LOW || share < 0.05 {
            s.says(Level::Degraded, format!("{free}, low"));
        } else {
            s.reasons.push(free);
        }
    }
    if disks.is_empty() {
        s.says(Level::Degraded, "neither disk can be read");
    }
    s
}

/// The jobs' health: those `failed` lately, and those `stuck`, each with how long it has made
/// no progress; and how many are `active`.
pub fn jobs(active: usize, failed: &[Job], stuck: &[(String, Duration)]) -> Subsystem {
    let mut s = Subsystem::new("jobs");
    s.reasons.push(format!("{active} queued or running"));
    for j in failed {
        let why = j.error.as_deref().unwrap_or("no reason given");
        s.says(
            Level::Degraded,
            format!("`{}` failed lately: {why}", j.name),
        );
    }
    for (name, d) in stuck {
        s.says(
            Level::Degraded,
            format!(
                "`{name}` has made no progress for {:.0} min",
                d.as_secs_f64() / 60.0
            ),
        );
    }
    s
}

/// The extensions' health, from this start's load plan (P2.01c): Degraded by each extension
/// that failed to load, and by each worker that failed too often in the last minute (P2.04e),
/// with why; OK otherwise, saying how many loaded, and which workers are running.
pub fn extensions(
    plan: &tetera_ext::Plan,
    workers: &[tetera_ext::worker::WorkerState],
) -> Subsystem {
    let mut s = Subsystem::new("extensions");
    for p in &plan.extensions {
        if let tetera_ext::Outcome::Failed(why) = &p.outcome {
            let version = p.state.as_ref().map_or("", |s| s.version.as_str());
            s.says(
                Level::Degraded,
                format!("`{}` {version} failed to load: {why}", p.id),
            );
        }
    }
    if s.reasons.is_empty() {
        s.reasons.push(match plan.loading().count() {
            1 => "1 loaded".to_owned(),
            n => format!("{n} loaded"),
        });
    }
    for worker in workers {
        let id = &worker.id;
        if worker.failures >= tetera_ext::worker::TOO_MANY {
            // The first line says what happened; the rest is what Python printed.
            let last = worker.last.as_deref().unwrap_or_default();
            let why = last.lines().next().unwrap_or_default();
            let n = worker.failures;
            s.says(
                Level::Degraded,
                format!("`{id}`: its worker failed {n} times in a minute, last as {why}"),
            );
        } else if let Some(pid) = worker.pid {
            s.reasons
                .push(format!("`{id}`: its worker is running, process {pid}"));
        }
    }
    s
}

/// WSL's health: the host's `memory`, and how far the wall clock has drifted from Tetera's,
/// `drift_nanos`.
pub fn wsl(memory: Option<Memory>, drift_nanos: i64) -> Subsystem {
    let mut s = Subsystem::new("wsl");
    match memory {
        Some(m) => {
            let share = m.available as f64 / m.total.max(1) as f64;
            let left = format!("{:.1} GiB of {:.1} free", gib(m.available), gib(m.total));
            if share < 1.0 / 30.0 {
                s.says(Level::Fault, format!("memory nearly gone: {left}"));
            } else if share < 0.1 {
                s.says(Level::Degraded, format!("memory low: {left}"));
            } else {
                s.reasons.push(left);
            }
        }
        None => s.says(Level::Degraded, "the memory can't be read"),
    }
    if tetera_core::time::drift_exceeds_limit(drift_nanos) {
        s.says(
            Level::Degraded,
            format!(
                "the wall clock has drifted {:+.1} s from Tetera's: times in records may be off",
                drift_nanos as f64 / 1e9
            ),
        );
    }
    s
}

/// What the status remembers from one read to the next: when the camera last gave a frame,
/// and when each running job last made progress.
#[derive(Debug, Default)]
pub struct Watch {
    /// The camera's count at its last change, and when.
    camera: Option<(FrameCount, Instant)>,
    /// Each running job's progress at its last change, and when.
    jobs: HashMap<String, (f64, Instant)>,
}

impl Watch {
    /// The camera at `now`, streaming and having counted `count`, and `held` by a job: what it
    /// did since the last look. A hold forgets the last frame, so that the camera's silence
    /// is timed again from the hold's end, while the live view starts again.
    pub fn camera(&mut self, now: Instant, streaming: bool, count: FrameCount, held: bool) -> Seen {
        if !streaming || held {
            self.camera = None;
            return Seen::default();
        }
        match self.camera {
            Some((last, since)) if last.delivered == count.delivered => Seen {
                silent: Some(now.saturating_duration_since(since)),
                delivered: 0,
                dropped: count.dropped.saturating_sub(last.dropped),
            },
            Some((last, _)) => {
                self.camera = Some((count, now));
                Seen {
                    silent: Some(Duration::ZERO),
                    delivered: count.delivered.saturating_sub(last.delivered),
                    dropped: count.dropped.saturating_sub(last.dropped),
                }
            }
            None => {
                self.camera = Some((count, now));
                Seen {
                    silent: Some(Duration::ZERO),
                    ..Seen::default()
                }
            }
        }
    }

    /// The running jobs at `now`: each one that has made no progress for [`STUCK`], and how
    /// long. Jobs that ended are forgotten.
    pub fn jobs(&mut self, now: Instant, active: &[Job]) -> Vec<(String, Duration)> {
        let running: Vec<&Job> = active
            .iter()
            .filter(|j| j.state == JobState::Running)
            .collect();
        self.jobs
            .retain(|id, _| running.iter().any(|j| &j.id == id));
        let mut stuck = Vec::new();
        for j in running {
            let seen = self.jobs.entry(j.id.clone()).or_insert((j.progress, now));
            if seen.0 != j.progress {
                *seen = (j.progress, now);
            }
            let still = now.saturating_duration_since(seen.1);
            if still >= STUCK {
                stuck.push((j.name.clone(), still));
            }
        }
        stuck
    }
}

/// Of the `active` jobs, the hardware job running, which holds the camera: its name. Hardware
/// jobs run one at a time (ADR-0020), and each of them uses the camera.
pub fn holder(active: &[Job]) -> Option<&str> {
    active
        .iter()
        .find(|j| j.kind == JobKind::Hardware && j.state == JobState::Running)
        .map(|j| j.name.as_str())
}

/// Of `recent` jobs, those that failed within [`FAILED_LATELY`] of `now`.
pub fn failed_lately(recent: Vec<Job>, now: UtcTime) -> Vec<Job> {
    let since = now.unix_nanos() - FAILED_LATELY.as_nanos() as i64;
    recent
        .into_iter()
        .filter(|j| {
            j.state == JobState::Failed && j.finished.is_some_and(|f| f.unix_nanos() >= since)
        })
        .collect()
}

/// Whether read `n`, of a camera rendering on `backend`, asks `nvidia-smi`: every
/// `GPU_EVERY`th, from the first, and only with CUDA.
pub fn asks_gpu(n: u32, backend: &str) -> bool {
    backend == "cuda" && n.is_multiple_of(GPU_EVERY)
}

/// What the status reads, found when the Thing starts.
#[derive(Clone)]
struct Parts {
    instrument: Arc<Instrument>,
    roots: Arc<Roots>,
    jobs: Arc<JobService>,
    extensions: Arc<tetera_ext::Extensions>,
    camera: Weak<CameraThing>,
}

/// One read: each subsystem's health, `gpu_now` the last `nvidia-smi` said.
fn read(parts: &Parts, watch: &mut Watch, clock: &SystemClock, gpu_now: Option<GpuNow>) -> Status {
    let now = Instant::now();
    let at = UtcTime::now();
    let thing = parts.camera.upgrade();
    let (streaming, count) = thing.as_ref().map(|c| c.counted()).unwrap_or_default();
    let gone = thing.and_then(|c| c.disconnection());
    let instrument = &parts.instrument;
    let active = parts.jobs.active();
    let held = holder(&active);
    // Gone, as held, its last frame forgotten: its silence is timed again once it is back.
    let seen = watch.camera(now, streaming, count, held.is_some() || gone.is_some());
    let stuck = watch.jobs(now, &active);
    let failed = failed_lately(parts.jobs.recent(50).unwrap_or_default(), UtcTime::now());
    let roots = &parts.roots;
    let found: Vec<Disk> = [("data", &roots.data), ("scratch", &roots.scratch)]
        .into_iter()
        .filter_map(|(role, path)| host::disk(role, path))
        .collect();
    Status::of(
        vec![
            match &gone {
                Some(gone) => disconnected(gone, at),
                None => camera(streaming, seen, held),
            },
            stage(tetera_hal::Stage::reading(instrument.stage.as_ref())),
            gpu(
                instrument.compute(),
                instrument.virtual_camera().is_some(),
                instrument.gpu_wanted(),
                gpu_now,
            ),
            disks(&found),
            jobs(active.len(), &failed, &stuck),
            wsl(host::memory(), clock.drift()),
            extensions(parts.extensions.plan(), &parts.extensions.workers()),
        ],
        at,
    )
}

/// The instrument's health.
#[derive(Thing)]
pub struct StatusThing {
    /// Each subsystem's health, and the roll-up, the worst of them: read each second.
    #[property(readonly, default = Status::default())]
    status: Prop<Status>,
    /// The status, each time its roll-up or a subsystem's level changes.
    #[event]
    changed: Event<Status>,
    /// Its reading thread, and what stops it.
    reader: Mutex<Option<(Sender<()>, JoinHandle<()>)>>,
    me: OnceLock<Weak<StatusThing>>,
}

#[thing_impl]
impl StatusThing {
    /// Finds the instrument, the roots, the job service and the camera, and starts reading.
    #[on_start]
    async fn start_reading(&self, ctx: ThingCtx) -> anyhow::Result<()> {
        let server = ctx.server();
        let camera = server
            .thing_ref::<CameraThing>(crate::server::CAMERA)
            .context("the camera Thing isn't on the server")?;
        let me = server
            .thing_ref::<StatusThing>(ctx.name())
            .context("the status Thing isn't on the server")?;
        let parts = Parts {
            instrument: server
                .service::<Instrument>()
                .context("the server has no instrument")?,
            roots: server
                .service::<Roots>()
                .context("the server has no roots")?,
            jobs: server
                .service::<JobService>()
                .context("the server has no job service")?,
            extensions: server
                .service::<tetera_ext::Extensions>()
                .context("the server has no extensions")?,
            camera: Arc::downgrade(ThingRef::thing(&camera)),
        };
        let me = Arc::downgrade(ThingRef::thing(&me));
        let _ = self.me.set(me.clone());
        let (stop, stopped) = std::sync::mpsc::channel::<()>();
        let thread = std::thread::Builder::new()
            .name("status".into())
            .spawn(move || {
                let (clock, mut watch, mut gpu_now) = (SystemClock::new(), Watch::default(), None);
                let mut said: Option<(Level, Vec<(String, Level)>)> = None;
                for n in 0u32.. {
                    if asks_gpu(n, &parts.instrument.compute().backend) {
                        gpu_now = nvidia_smi();
                    }
                    let status = read(&parts, &mut watch, &clock, gpu_now);
                    let Some(thing) = me.upgrade() else { break };
                    let levels = status.levels();
                    let _ = thing.status.set(status.clone());
                    if said.as_ref() != Some(&levels) {
                        tracing::info!(level = ?status.level, "the status is {:?}", status.level);
                        thing.changed.emit(status);
                        said = Some(levels);
                    }
                    drop(thing);
                    // A second, or until told to stop, or its sender gone.
                    if stopped.recv_timeout(EVERY) != Err(RecvTimeoutError::Timeout) {
                        break;
                    }
                }
            })
            .context("the status Thing's thread won't start")?;
        *self.reader.lock().unwrap_or_else(PoisonError::into_inner) = Some((stop, thread));
        Ok(())
    }

    /// Stops reading.
    #[on_stop]
    async fn stop_reading(&self) {
        let reader = self
            .reader
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        if let Some((stop, thread)) = reader {
            let _ = stop.send(());
            let _ = tokio::task::spawn_blocking(move || thread.join()).await;
        }
    }
}

#[cfg(test)]
mod tests;
