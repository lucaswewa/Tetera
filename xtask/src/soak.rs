//! `cargo xtask soak` (P1.21): the virtual instrument under load, for an hour or as long as
//! asked, watched for anything that grows.
//!
//! - **The server** is the release build of `tetera-server`, with CUDA, on a data root and a
//!   port of its own, its power actions dry runs.
//! - **The load:** a master dark first; then two preview clients reading the MJPEG stream
//!   throughout, one through extensions' nodes, and a loop of a capture, a batch over it, a
//!   z-scan, and an extension's workflow, each a job, their datasets then deleted. The Python
//!   worker is killed now and then (`soak/extensions.rs`, P2.08b).
//! - **The watch,** every `every`: the server's memory (`VmRSS`), its threads and open
//!   handles, the GPU's memory in use, the disk the data and scratch roots take, the Python
//!   workers' memory, and the shared memory. And each
//!   [`STATUS_EVERY`], the server's status: a Fault in any subsystem fails the soak (P2.00).
//! - **The verdict:** after a warm-up, a sixth of the run and at least a minute, each series'
//!   trend is the Theil–Sen slope, the median of the slopes between every two samples (Theil
//!   1950; Sen 1968), which a sawtooth or a few spikes don't move as they move a least-squares
//!   line. A series grows when its slope is past its limit an hour, and the lower end of the
//!   slope's 95 % confidence interval, from the ranks of the slopes (Sen 1968; Gilbert 1987,
//!   ch. 16), is above zero: a short run's swings, a cycle's frames held and let go, aren't
//!   growth. Growth fails the soak; so does the server stopping, a cycle failing, a preview
//!   getting nothing, a killed worker that doesn't serve again, or the status reading a Fault.
//!
//! `--leak` builds the server with its `soak-leak` feature, which leaks a mebibyte a second on
//! purpose, and `--leak-node` takes an extension whose node leaks: the soak must fail on the
//! server's memory. `--leak-vram`, its `soak-leak-vram` feature, leaks a mebibyte of the GPU's
//! memory a second: it must fail on the VRAM (P5.06b).
//!
//! `--camera` soaks the real camera beside the virtual stage instead (`soak/camera.rs`, P5.06b).
//! Either way the GPU's clocks are sampled with the rest, and said, with how often each power
//! state was seen: the driver lowers them between bursts of work, as Windows' power settings,
//! the owner's, say (Q106); `cargo xtask doctor` reports the last soak's.

use crate::exec::{self, human, run_logged};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

mod camera;
mod extensions;

/// What a soak runs.
#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    /// How long.
    pub duration: Duration,
    /// How often the server is sampled.
    pub every: Duration,
    /// Whether the server leaks on purpose.
    pub leak: bool,
    /// Whether an extension's node leaks on purpose.
    pub leak_node: bool,
    /// Whether the server leaks the GPU's memory on purpose.
    pub leak_vram: bool,
    /// Whether the real camera is soaked, beside the virtual stage.
    pub camera: bool,
    /// On the camera, how long the live view runs alone after each cycle.
    pub live: Duration,
    /// How often the Python worker is killed.
    pub kill_every: Duration,
    /// The least warm-up, however short the run.
    pub least_warmup: Duration,
    /// How long it waits for what it asks.
    pub limits: Limits,
}

/// How long the soak waits for what it asks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Limits {
    /// For the server to serve.
    pub ready: Duration,
    /// For a job to end.
    pub job: Duration,
    /// For an invocation to end.
    pub invocation: Duration,
    /// For a stitch of 2 × 2 tiles to end, which takes some 15 s.
    pub stitch: Duration,
}

impl Default for Limits {
    /// 3 min for the server, 10 min for a job, 2 min for an invocation and for a stitch.
    fn default() -> Self {
        Self {
            ready: Duration::from_secs(180),
            job: Duration::from_secs(600),
            invocation: Duration::from_secs(120),
            stitch: Duration::from_secs(120),
        }
    }
}

impl Default for Options {
    /// An hour, sampled every 10 s, without a leak.
    fn default() -> Self {
        Self {
            duration: Duration::from_secs(3_600),
            every: Duration::from_secs(10),
            leak: false,
            leak_node: false,
            leak_vram: false,
            camera: false,
            live: camera::LIVE,
            kill_every: extensions::kill_every(Duration::from_secs(3_600)),
            least_warmup: Duration::from_secs(60),
            limits: Limits::default(),
        }
    }
}

/// Reads `--hours`, `--minutes`, `--every` (seconds), `--leak`, `--leak-node`, `--leak-vram` and
/// `--camera`.
pub fn parse(args: &[String]) -> Result<Options, String> {
    let mut opts = Options::default();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let mut number = || -> Result<f64, String> {
            let v = args.next().ok_or(format!("{arg} needs a value"))?;
            v.parse::<f64>()
                .ok()
                .filter(|n| n.is_finite() && *n > 0.0)
                .ok_or(format!("{arg} takes a positive number, not `{v}`"))
        };
        match arg.as_str() {
            "--hours" => opts.duration = Duration::from_secs_f64(number()? * 3_600.0),
            "--minutes" => opts.duration = Duration::from_secs_f64(number()? * 60.0),
            "--every" => opts.every = Duration::from_secs_f64(number()?),
            "--leak" => opts.leak = true,
            "--leak-node" => opts.leak_node = true,
            "--leak-vram" => opts.leak_vram = true,
            "--camera" => opts.camera = true,
            other => return Err(format!("soak doesn't take `{other}`")),
        }
    }
    if opts.every * 8 > opts.duration {
        return Err(format!(
            "a soak of {} sampled every {} has too few samples for a trend",
            human(opts.duration),
            human(opts.every)
        ));
    }
    if opts.camera && opts.leak_node {
        return Err(
            "`--leak-node` leaks through an extension, which `--camera` doesn't take".into(),
        );
    }
    opts.kill_every = extensions::kill_every(opts.duration);
    Ok(opts)
}

/// A series the soak watches, and how much it may grow.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Watched {
    /// Its name.
    pub name: &'static str,
    /// Its unit.
    pub unit: &'static str,
    /// The most it may grow in an hour.
    pub per_hour: f64,
}

/// How many series are watched.
pub const SERIES: usize = 7;

/// The series, and their limits.
pub const WATCHED: [Watched; SERIES] = [
    Watched {
        name: "memory",
        unit: "MiB",
        per_hour: 64.0,
    },
    Watched {
        name: "VRAM",
        unit: "MiB",
        per_hour: 64.0,
    },
    Watched {
        name: "handles",
        unit: "",
        per_hour: 8.0,
    },
    Watched {
        name: "threads",
        unit: "",
        per_hour: 4.0,
    },
    Watched {
        name: "disk",
        unit: "MiB",
        per_hour: 256.0,
    },
    Watched {
        name: "workers",
        unit: "MiB",
        per_hour: 64.0,
    },
    Watched {
        name: "shared",
        unit: "MiB",
        per_hour: 64.0,
    },
];

/// One look at the server: seconds since the soak began, then each [`WATCHED`] series'
/// value, or none if it couldn't be read.
#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    /// Seconds since the soak began.
    pub t: f64,
    /// Each series' value, in [`WATCHED`]'s order.
    pub values: [Option<f64>; SERIES],
}

/// The slopes between every two of `points` with different x, sorted.
fn slopes(points: &[(f64, f64)]) -> Vec<f64> {
    let mut slopes = Vec::with_capacity(points.len() * points.len() / 2);
    for (i, a) in points.iter().enumerate() {
        for b in &points[i + 1..] {
            if b.0 != a.0 {
                slopes.push((b.1 - a.1) / (b.0 - a.0));
            }
        }
    }
    slopes.sort_by(f64::total_cmp);
    slopes
}

/// The Theil–Sen slope of `points`: the median of the slopes between every two with different
/// x. None for fewer than two such.
pub fn theil_sen(points: &[(f64, f64)]) -> Option<f64> {
    median(&slopes(points))
}

fn median(sorted: &[f64]) -> Option<f64> {
    let n = sorted.len();
    match n {
        0 => None,
        _ if n % 2 == 1 => Some(sorted[n / 2]),
        _ => Some((sorted[n / 2 - 1] + sorted[n / 2]) / 2.0),
    }
}

/// The Theil–Sen slope of `points` and its 95 % confidence interval: the median slope, and
/// the slopes at the ranks (N ∓ C) / 2 of the N sorted, C = 1.96 √(n (n − 1) (2n + 5) / 18)
/// for n points (Sen 1968; Gilbert 1987, ch. 16). None for fewer than two points apart.
pub fn theil_sen_interval(points: &[(f64, f64)]) -> Option<(f64, f64, f64)> {
    let slopes = slopes(points);
    let slope = median(&slopes)?;
    let (n, big_n) = (points.len() as f64, slopes.len() as f64);
    let c = 1.96 * (n * (n - 1.0) * (2.0 * n + 5.0) / 18.0).sqrt();
    // Ranks from 1, as Gilbert counts them: the lower the M1-th, the upper the (M2 + 1)-th.
    let at = |rank: f64| slopes[(rank.round().clamp(1.0, big_n) as usize) - 1];
    Some((at((big_n - c) / 2.0), slope, at((big_n + c) / 2.0 + 1.0)))
}

/// A series judged.
#[derive(Debug, Clone, PartialEq)]
pub enum Trend {
    /// Within its limit: its slope an hour.
    Flat(f64),
    /// Past it: its slope an hour.
    Grows(f64),
    /// Too few samples after the warm-up to say.
    TooFew(usize),
}

impl Trend {
    /// Whether it lets the soak pass.
    pub fn passes(&self) -> bool {
        matches!(self, Self::Flat(_))
    }
}

/// When the warm-up ends, s: a sixth of `duration`, and at least `least`.
pub fn warmed(duration: Duration, least: Duration) -> f64 {
    (duration.as_secs_f64() / 6.0).max(least.as_secs_f64())
}

/// `series`, points of seconds and a value, judged against `per_hour` from `from` seconds on:
/// growth when its slope is past `per_hour` and surely above zero.
pub fn trend(series: &[(f64, f64)], from: f64, per_hour: f64) -> Trend {
    let after: Vec<(f64, f64)> = series.iter().copied().filter(|p| p.0 >= from).collect();
    if after.len() < 6 {
        return Trend::TooFew(after.len());
    }
    match theil_sen_interval(&after) {
        Some((lower, slope, _)) if slope * 3_600.0 > per_hour && lower > 0.0 => {
            Trend::Grows(slope * 3_600.0)
        }
        Some((_, slope, _)) => Trend::Flat(slope * 3_600.0),
        None => Trend::TooFew(after.len()),
    }
}

/// What the load did.
#[derive(Debug, Default)]
pub struct Load {
    /// Cycles of capture, batch and scan finished.
    pub cycles: AtomicU64,
    /// Cycles that failed.
    pub failed: AtomicU64,
    /// JPEGs the preview client got.
    pub frames: AtomicU64,
    /// JPEGs the preview client through the extensions got.
    pub through: AtomicU64,
    /// Times the Python worker was killed, and times it served again.
    pub kills: AtomicU64,
    /// See [`Load::kills`].
    pub served: AtomicU64,
    /// Why it first didn't.
    pub unserved: Mutex<Option<String>>,
    /// Times a client connected again.
    pub reconnects: AtomicU64,
    /// The first failure, said.
    pub first_failure: std::sync::Mutex<Option<String>>,
    /// Times the status was read.
    pub status_reads: AtomicU64,
    /// Each subsystem the status read at Fault: how many times, and its first reasons.
    pub faults: Mutex<BTreeMap<String, (u64, String)>>,
    /// JPEGs each of the camera's pages got (P5.06b).
    pub pages: [AtomicU64; 3],
    /// The camera's windows of the live view alone.
    pub windows: Mutex<Vec<camera::Window>>,
}

/// How often the soak reads the server's status, which reads itself each second.
pub const STATUS_EVERY: Duration = Duration::from_secs(1);

/// The subsystems of `status`, as the `status` Thing gives it, that are at Fault: each name,
/// with its reasons.
pub fn faults_in(status: &Value) -> Vec<(String, String)> {
    status["subsystems"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|s| s["level"] == "fault")
        .map(|s| {
            let reasons: Vec<&str> = s["reasons"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            (
                s["name"].as_str().unwrap_or("?").to_string(),
                reasons.join("; "),
            )
        })
        .collect()
}

impl Load {
    /// One read of the status, `status`: counted, and each subsystem at Fault noted.
    pub fn read_status(&self, status: &Value) {
        self.status_reads.fetch_add(1, Ordering::Relaxed);
        let mut faults = self.faults.lock().unwrap_or_else(PoisonError::into_inner);
        for (name, why) in faults_in(status) {
            faults.entry(name).or_insert((0, why)).0 += 1;
        }
    }

    /// What the status read, said.
    fn said_status(&self) -> String {
        let reads = self.status_reads.load(Ordering::Relaxed);
        let faults = self.faults.lock().unwrap_or_else(PoisonError::into_inner);
        if faults.is_empty() {
            return format!("- **The status:** read {reads} times, never at Fault.");
        }
        let each: Vec<String> = faults
            .iter()
            .map(|(name, (n, why))| {
                let times = if *n == 1 {
                    "once".into()
                } else {
                    format!("{n} times")
                };
                format!("{name} {times}, first \"{why}\"")
            })
            .collect();
        format!(
            "- **The status read a Fault,** of {reads} reads: {}.",
            each.join("; ")
        )
    }
}

/// The soak's report, as Markdown.
pub fn render(
    opts: &Options,
    elapsed: Duration,
    load: &Load,
    stopped: Option<&str>,
    samples: &[Sample],
    trends: &[(Watched, Trend)],
) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "# Soak\n");
    let _ = writeln!(
        s,
        "- **Ran** {} of {}, sampled every {}{}.",
        human(elapsed),
        human(opts.duration),
        human(opts.every),
        match (opts.leak, opts.leak_node, opts.leak_vram) {
            (true, ..) => ", the server leaking on purpose (`--leak`)",
            (_, true, _) => ", an extension's node leaking on purpose (`--leak-node`)",
            (.., true) => ", the server leaking the GPU's memory on purpose (`--leak-vram`)",
            _ => "",
        }
    );
    if opts.camera {
        let _ = writeln!(
            s,
            "- **The load,** on the real camera beside the virtual stage: {} cycles of a capture, a burst of {} and a z-scan, each followed by {} of the live view alone, {} failed; the pages got {} frames, and connected again {} times.",
            load.cycles.load(Ordering::Relaxed),
            camera::BURST,
            human(opts.live),
            load.failed.load(Ordering::Relaxed),
            load.pages
                .iter()
                .map(|p| p.load(Ordering::Relaxed).to_string())
                .collect::<Vec<_>>()
                .join(", "),
            load.reconnects.load(Ordering::Relaxed)
        );
    } else {
        let _ = writeln!(
            s,
            "- **The load:** {} cycles of a capture, a batch, a z-scan, an extension's workflow, and a raster scan of 2 × 2 tiles stitched, {} failed; the preview client got {} frames, and the clients connected again {} times.",
            load.cycles.load(Ordering::Relaxed),
            load.failed.load(Ordering::Relaxed),
            load.frames.load(Ordering::Relaxed),
            load.reconnects.load(Ordering::Relaxed)
        );
    }
    if let Some(first) = load.first_failure.lock().ok().and_then(|f| f.clone()) {
        let _ = writeln!(s, "- **The first failure:** {first}");
    }
    let _ = writeln!(
        s,
        "{}",
        if opts.camera {
            camera::said(load)
        } else {
            extensions::said(load)
        }
    );
    let _ = writeln!(s, "{}", load.said_status());
    if let Some(why) = stopped {
        let _ = writeln!(s, "- **The server stopped:** {why}");
    }
    let _ = writeln!(
        s,
        "- **The warm-up:** the first {}, not judged.\n",
        human(Duration::from_secs_f64(warmed(
            opts.duration,
            opts.least_warmup
        )))
    );
    let _ = writeln!(
        s,
        "| Series | First | Last | Least | Most | Slope an hour | Limit | |\n|---|---|---|---|---|---|---|---|"
    );
    for (i, (w, t)) in trends.iter().enumerate() {
        let values: Vec<f64> = samples.iter().filter_map(|x| x.values[i]).collect();
        let show = |v: Option<f64>| v.map_or("—".into(), |v| format!("{v:.1} {}", w.unit));
        let least = values.iter().copied().reduce(f64::min);
        let most = values.iter().copied().reduce(f64::max);
        let (slope, verdict) = match t {
            Trend::Flat(v) => (format!("{v:+.1}"), "flat".to_string()),
            Trend::Grows(v) => (format!("{v:+.1}"), "**grows**".to_string()),
            Trend::TooFew(n) => ("—".into(), format!("**{n} samples, too few**")),
        };
        let _ = writeln!(
            s,
            "| {} | {} | {} | {} | {} | {slope} | {} {} | {verdict} |",
            w.name,
            show(values.first().copied()),
            show(values.last().copied()),
            show(least),
            show(most),
            w.per_hour,
            w.unit
        );
    }
    s
}

/// Runs a soak from `root` as `opts` says: whether nothing grew, the server ran throughout,
/// every cycle succeeded and the preview got frames.
pub fn run(root: &Path, opts: &Options) -> Result<bool, String> {
    let stamp = exec::output("date", &["-u", "+%Y%m%d-%H%M%S"], None).unwrap_or_default();
    let dir = root.join("target/soak").join(&stamp);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    println!("soak: {} into {}", human(opts.duration), dir.display());
    // The server, built for release with CUDA, and the leaks if asked.
    let mut build = Command::new("cargo");
    build
        .current_dir(root)
        .args(["build", "--locked", "--release", "-p", "tetera-server"]);
    let leaks: Vec<&str> = [(opts.leak, "soak-leak"), (opts.leak_vram, "soak-leak-vram")]
        .into_iter()
        .filter_map(|(on, feature)| on.then_some(feature))
        .collect();
    if !leaks.is_empty() {
        build.args(["--features", &leaks.join(",")]);
    }
    let built = run_logged(build, &dir.join("build.log"), None).map_err(|e| e.to_string())?;
    if !built.success {
        return Err(format!(
            "the server won't build: {}",
            dir.join("build.log").display()
        ));
    }
    let port = free_port()?;
    let data = dir.join("data");
    let config = dir.join("soak.toml");
    let text = if opts.camera {
        let shipped = std::fs::read_to_string(root.join("configs/instrument.toml"))
            .map_err(|e| format!("configs/instrument.toml: {e}"))?;
        camera::config(&shipped, root, &dir, port)?
    } else {
        format!(
            "[server]\nport = {port}\n[objectives]\ncatalogue = {:?}\n[power]\ndry_run = true\n",
            root.join("configs/objectives.toml").display().to_string()
        )
    };
    std::fs::write(&config, text).map_err(|e| e.to_string())?;
    let start = |log: &str| {
        let log = std::fs::File::create(dir.join(log)).map_err(|e| e.to_string())?;
        server_command(root, &config, &data)
            .stdin(Stdio::null())
            .stdout(Stdio::from(log.try_clone().map_err(|e| e.to_string())?))
            .stderr(Stdio::from(log))
            .spawn()
            .map_err(|e| format!("the server won't start: {e}"))
    };
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    // The extensions are installed on one start, and loaded by the next; none on the camera.
    let installed = if opts.camera {
        None
    } else {
        let packages = extensions::pack(root, &dir, opts.leak_node)?;
        let mut server = start("install.log")?;
        let installed = ready(addr, &mut server, opts.limits.ready)
            .and_then(|()| extensions::install(addr, &packages));
        stop(&mut server, STOP);
        Some(installed?)
    };
    let mut server = start("server.log")?;
    let roots = [data];
    // On the camera there are no workers, and none's memory is nothing.
    let looked = |pid| {
        let mut values = look(pid, &roots);
        if opts.camera {
            values[5] = values[5].or(Some(0.0));
        }
        values
    };
    let watch = Watch {
        look: &looked,
        workers: &extensions::workers,
    };
    let outcome = ready(addr, &mut server, opts.limits.ready)
        .and_then(|()| {
            installed
                .as_ref()
                .map_or(Ok(()), |i| extensions::loaded(addr, i))
        })
        .and_then(|()| soak(&dir, opts, addr, &mut server, &watch));
    stop(&mut server, STOP);
    let passed = outcome?;
    println!(
        "\nsoak: {}; {}",
        if passed { "pass" } else { "FAIL" },
        dir.join("summary.md").display()
    );
    Ok(passed)
}

/// How long the server may take to stop.
const STOP: Duration = Duration::from_secs(30);

/// The camera's exposure through the soak, ms.
const EXPOSURE_MS: f64 = 5.0;

/// glibc's mmap threshold for the soak's server, bytes. By default glibc raises it, up to
/// 32 MiB, to the size of each large block freed, and keeps freed blocks below it in its heaps
/// (mallopt(3), `M_MMAP_THRESHOLD`). Under the stitch's buffers the server's memory rose some
/// 250 MiB within 30 to 50 minutes, to a level it then kept, which an hour can't tell from a leak
/// beginning (P3.10). Fixed, every freed block of a mebibyte or more is handed back, and the
/// memory follows what the server holds; a leak, never freed, still shows.
const MMAP_THRESHOLD: &str = "1048576";

/// The soak's server: the release build, with `config` and `data`, and glibc's
/// [`MMAP_THRESHOLD`].
fn server_command(root: &Path, config: &Path, data: &Path) -> Command {
    let mut server = Command::new(root.join("target/release/tetera-server"));
    server
        .args(["--config", &config.display().to_string()])
        .args(["--data-root", &data.display().to_string()])
        .env("MALLOC_MMAP_THRESHOLD_", MMAP_THRESHOLD);
    server
}

/// How a server is watched, by its process's number.
struct Watch<'a> {
    /// What a look at it finds: each [`WATCHED`] series' value.
    look: &'a dyn Fn(u32) -> [Option<f64>; SERIES],
    /// Its Python workers.
    workers: &'a (dyn Fn(u32) -> Vec<u32> + Sync),
}

/// Waits until the server at `addr`, started as `server`, serves, for up to `within`.
fn ready(addr: SocketAddr, server: &mut Child, within: Duration) -> Result<(), String> {
    let began = Instant::now();
    while get(addr, "/system/version").is_err() {
        if began.elapsed() > within {
            return Err(format!(
                "the server wasn't serving within {}",
                human(within)
            ));
        }
        if let Ok(Some(status)) = server.try_wait() {
            return Err(format!("the server stopped at its start: {status}"));
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    Ok(())
}

/// The soak itself, the server at `addr` started as `server`, watched as `watch` says.
fn soak(
    dir: &Path,
    opts: &Options,
    addr: SocketAddr,
    server: &mut Child,
    watch: &Watch<'_>,
) -> Result<bool, String> {
    ready(addr, server, opts.limits.ready)?;
    let limits = opts.limits;
    if opts.camera {
        camera::prepare(addr, limits)?;
    } else {
        prepare(addr, opts.leak_node, limits)?;
    }
    let pid = server.id();
    let load = Load::default();
    let halt = AtomicBool::new(false);
    let began = Instant::now();
    let mut samples = Vec::new();
    let mut csv =
        String::from("t_s,memory_mib,vram_mib,handles,threads,disk_mib,workers_mib,shared_mib\n");
    let mut gpu = Vec::new();
    let mut gpu_csv = String::from("t_s,clock_mhz,clock_max_mhz,memory_mhz,memory_max_mhz,state\n");
    let mut stopped = None;
    std::thread::scope(|scope| {
        let (load, halt, find) = (&load, &halt, watch.workers);
        if opts.camera {
            for (page, asked) in load.pages.iter().zip(camera::PAGES) {
                let query = camera::query(asked);
                scope.spawn(move || watch_preview(addr, &query, page, load, halt));
            }
        } else {
            scope.spawn(move || watch_preview(addr, "", &load.frames, load, halt));
            let through = format!("&recipe={}", extensions::RECIPE.replace(' ', "%20"));
            scope.spawn(move || watch_preview(addr, &through, &load.through, load, halt));
            scope.spawn(move || {
                let workers = || find(pid);
                extensions::kills(load, halt, opts.kill_every, extensions::BACK, &workers);
            });
        }
        let live = opts.camera.then_some(opts.live);
        scope.spawn(move || cycles(addr, load, halt, limits, live));
        scope.spawn(move || watch_status(addr, load, halt));
        loop {
            let t = began.elapsed().as_secs_f64();
            let sample = Sample {
                t,
                values: (watch.look)(pid),
            };
            let _ = writeln!(
                csv,
                "{t:.1},{}",
                sample
                    .values
                    .iter()
                    .map(|v| v.map_or(String::new(), |v| format!("{v:.2}")))
                    .collect::<Vec<_>>()
                    .join(",")
            );
            samples.push(sample);
            let _ = std::fs::write(dir.join("samples.csv"), &csv);
            if let Some(c) = clocks() {
                let _ = writeln!(
                    gpu_csv,
                    "{t:.1},{},{},{},{},{}",
                    c.graphics, c.graphics_max, c.memory, c.memory_max, c.state
                );
                let _ = std::fs::write(dir.join("gpu.csv"), &gpu_csv);
                gpu.push(c);
            }
            if let Ok(Some(status)) = server.try_wait() {
                stopped = Some(format!("after {}: {status}", human(began.elapsed())));
                break;
            }
            if began.elapsed() >= opts.duration {
                break;
            }
            let next = opts
                .every
                .saturating_sub(Duration::from_secs_f64(began.elapsed().as_secs_f64() - t));
            std::thread::sleep(next.min(opts.duration.saturating_sub(began.elapsed())));
        }
        halt.store(true, Ordering::Relaxed);
    });
    let from = warmed(opts.duration, opts.least_warmup);
    let trends: Vec<(Watched, Trend)> = WATCHED
        .iter()
        .enumerate()
        .map(|(i, w)| {
            let series: Vec<(f64, f64)> = samples
                .iter()
                .filter_map(|s| s.values[i].map(|v| (s.t, v)))
                .collect();
            (*w, trend(&series, from, w.per_hour))
        })
        .collect();
    let clocks = Clocks::summarise(&gpu);
    if let Some(c) = &clocks {
        let kept = c.json(
            opts.camera,
            dir.file_name().and_then(|n| n.to_str()).unwrap_or(""),
        );
        let _ = std::fs::write(dir.join(GPU_JSON), kept.to_string());
    }
    let page = render(
        opts,
        began.elapsed(),
        &load,
        stopped.as_deref(),
        &samples,
        &trends,
    ) + &Clocks::said(clocks.as_ref());
    std::fs::write(dir.join("summary.md"), &page).map_err(|e| e.to_string())?;
    print!("\n{page}");
    let previews = if opts.camera {
        load.pages.iter().all(|p| p.load(Ordering::Relaxed) > 0)
            && camera::fair(&load.windows.lock().unwrap_or_else(PoisonError::into_inner))
    } else {
        load.frames.load(Ordering::Relaxed) > 0 && extensions::passes(&load)
    };
    Ok(stopped.is_none()
        && trends.iter().all(|(_, t)| t.passes())
        && load.failed.load(Ordering::Relaxed) == 0
        && load.cycles.load(Ordering::Relaxed) > 0
        && previews
        && load
            .faults
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_empty())
}

/// The virtual instrument made ready: its exposure, its stream, the soak's project, a master
/// dark and flat, the stage where the raster scans, and the extensions' recipe saved.
fn prepare(addr: SocketAddr, leak_node: bool, limits: Limits) -> Result<(), String> {
    // The exposure the examples calibrate at: the camera's own puts the bare slide past the
    // 80 % of full scale that a flat may reach (P5.04a). Read back, as a refused write answers
    // too.
    http(addr, "PUT", "/camera/exposure", Some(&json!(EXPOSURE_MS)))?;
    let exposure = get(addr, "/camera/exposure")?;
    if exposure.as_f64() != Some(EXPOSURE_MS) {
        return Err(format!(
            "the camera's exposure is {exposure}, not {EXPOSURE_MS} ms"
        ));
    }
    invoke(addr, "/camera/start_streaming", json!({}), limits)?;
    let _ = invoke(
        addr,
        "/datasets/create_project",
        json!({ "name": "soak" }),
        limits,
    );
    // A master dark, as the batch's recipe takes one, and the soak's data root has none.
    job(addr, "/calibration/dark", json!({ "frames": 4 }), limits)
        .map_err(|e| format!("the master dark: {e}"))?;
    // A master flat on the bare slide, as `raw-to-colour` takes one, which the stitch reads its
    // tiles through; then the sample put back as it was.
    let sample = get(addr, "/simulation/sample")?;
    invoke(addr, "/simulation/unload", json!({}), limits)?;
    let flat = job(addr, "/calibration/flat", json!({ "frames": 4 }), limits);
    invoke(addr, "/simulation/load", sample, limits)?;
    flat.map_err(|e| format!("the master flat: {e}"))?;
    // The stage put where the cycles' raster scans, so that no cycle's first tile is taken after
    // a move of millimetres: the simulator renders a frame exposed during such a move, the field
    // swept across it, in some 14 s, past the 10 s a scan waits for its frame (P4.12b).
    let z = get(addr, "/stage/position")?["z"].clone();
    let [x, y] = extensions::RASTER_AT;
    invoke(
        addr,
        "/stage/move_to",
        json!({ "x": x, "y": y, "z": z }),
        limits,
    )
    .map_err(|e| format!("the stage to the raster's place: {e}"))?;
    extensions::save_recipe(addr, leak_node, limits)
}

/// Stops the server: SIGTERM, then a kill after `grace`.
fn stop(server: &mut Child, grace: Duration) {
    let _ = Command::new("kill")
        .args(["-TERM", &server.id().to_string()])
        .status();
    let asked = Instant::now();
    while asked.elapsed() < grace {
        if let Ok(Some(_)) = server.try_wait() {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = server.kill();
    let _ = server.wait();
}

/// A loopback port the system picks.
fn free_port() -> Result<u16, String> {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    Ok(listener.local_addr().map_err(|e| e.to_string())?.port())
}

/// The file in a soak's folder that keeps its GPU's clocks, for `cargo xtask doctor`.
pub const GPU_JSON: &str = "gpu.json";

/// What `nvidia-smi` is asked of the GPU's clocks.
pub const CLOCKS_QUERY: &str =
    "--query-gpu=clocks.gr,clocks.max.gr,clocks.mem,clocks.max.mem,pstate";

/// The GPU's clocks and its power state, as `nvidia-smi` gives them: MHz.
#[derive(Debug, Clone, PartialEq)]
pub struct Clocks {
    /// The graphics clock.
    pub graphics: f64,
    /// The most it may be.
    pub graphics_max: f64,
    /// The memory's clock.
    pub memory: f64,
    /// The most it may be.
    pub memory_max: f64,
    /// The power state, `P0` the highest, `P8` idle.
    pub state: String,
}

/// The clocks now, if `nvidia-smi` says.
pub fn clocks() -> Option<Clocks> {
    let text = exec::output(
        "nvidia-smi",
        &[CLOCKS_QUERY, "--format=csv,noheader,nounits"],
        None,
    )?;
    Clocks::parse(&text)
}

/// The clocks over a soak: each clock's median and the most it may be, and the share of the
/// samples in each power state, highest first.
#[derive(Debug, Clone, PartialEq)]
pub struct ClockSummary {
    /// The graphics clock's median, and its most.
    pub graphics: (f64, f64),
    /// The memory clock's median, and its most.
    pub memory: (f64, f64),
    /// Each power state seen, and the share of the samples in it.
    pub states: Vec<(String, f64)>,
    /// The samples.
    pub samples: usize,
}

impl Clocks {
    /// The first line of `nvidia-smi`'s answer to [`CLOCKS_QUERY`], without units.
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.lines().next()?.split(',').map(str::trim);
        let mut number = || parts.next()?.parse::<f64>().ok().filter(|v| v.is_finite());
        let (graphics, graphics_max, memory, memory_max) =
            (number()?, number()?, number()?, number()?);
        let state = parts.next()?.to_string();
        state.starts_with('P').then_some(Self {
            graphics,
            graphics_max,
            memory,
            memory_max,
            state,
        })
    }

    /// `samples` summed up: none without one.
    pub fn summarise(samples: &[Clocks]) -> Option<ClockSummary> {
        let median_of = |get: fn(&Clocks) -> f64| {
            let mut v: Vec<f64> = samples.iter().map(get).collect();
            v.sort_by(f64::total_cmp);
            median(&v)
        };
        let most = |get: fn(&Clocks) -> f64| samples.iter().map(get).reduce(f64::max);
        let mut states: BTreeMap<u32, (String, usize)> = BTreeMap::new();
        for c in samples {
            let rank = c.state[1..].parse().unwrap_or(u32::MAX);
            states.entry(rank).or_insert((c.state.clone(), 0)).1 += 1;
        }
        Some(ClockSummary {
            graphics: (median_of(|c| c.graphics)?, most(|c| c.graphics_max)?),
            memory: (median_of(|c| c.memory)?, most(|c| c.memory_max)?),
            states: states
                .into_values()
                .map(|(name, n)| (name, n as f64 / samples.len() as f64))
                .collect(),
            samples: samples.len(),
        })
    }

    /// The clocks over the soak, said.
    pub fn said(summary: Option<&ClockSummary>) -> String {
        let Some(c) = summary else {
            return "\n- **The GPU's clocks:** not read: `nvidia-smi` didn't answer.\n".into();
        };
        format!(
            "\n- **The GPU's clocks,** {} samples: the graphics clock a median {:.0} of {:.0} MHz, the memory's {:.0} of {:.0}; {}. The driver lowers them between bursts of work, as Windows' power settings, the owner's, say (Q106).\n",
            c.samples,
            c.graphics.0,
            c.graphics.1,
            c.memory.0,
            c.memory.1,
            c.states_said()
        )
    }
}

impl ClockSummary {
    /// Its power states, said: `P2 61 %, P8 39 %`.
    pub fn states_said(&self) -> String {
        self.states
            .iter()
            .map(|(name, share)| format!("{name} {:.0} %", share * 100.0))
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// It as [`GPU_JSON`] keeps it, from the soak `stamp`, on the camera or not.
    pub fn json(&self, camera: bool, stamp: &str) -> Value {
        json!({
            "soak": stamp,
            "camera": camera,
            "samples": self.samples,
            "graphics_mhz": self.graphics.0,
            "graphics_max_mhz": self.graphics.1,
            "memory_mhz": self.memory.0,
            "memory_max_mhz": self.memory.1,
            "states": self.states_said(),
        })
    }
}

/// The server's memory, VRAM, handles, threads and disk, now.
fn look(pid: u32, roots: &[PathBuf]) -> [Option<f64>; SERIES] {
    let status = std::fs::read_to_string(format!("/proc/{pid}/status")).unwrap_or_default();
    let field = |name: &str| {
        status
            .lines()
            .find_map(|l| l.strip_prefix(name))
            .and_then(|v| v.split_whitespace().next())
            .and_then(|v| v.parse::<f64>().ok())
    };
    let handles = std::fs::read_dir(format!("/proc/{pid}/fd"))
        .ok()
        .map(|d| d.count() as f64);
    let disk = roots.iter().map(|r| size(r)).sum::<u64>() as f64 / 1_048_576.0;
    [
        field("VmRSS:").map(|kib| kib / 1_024.0),
        vram(pid),
        handles,
        field("Threads:"),
        Some(disk),
        extensions::memory(&extensions::workers(pid)),
        Some(extensions::shared(Path::new("/dev/shm"), pid)),
    ]
}

/// The GPU memory the server uses, MiB: its own where `nvidia-smi` says, as WSL's doesn't,
/// else the GPU's in all.
fn vram(pid: u32) -> Option<f64> {
    let apps = exec::output(
        "nvidia-smi",
        &[
            "--query-compute-apps=pid,used_memory",
            "--format=csv,noheader,nounits",
        ],
        None,
    )
    .unwrap_or_default();
    own_vram(&apps, pid).or_else(|| {
        first_number(&exec::output(
            "nvidia-smi",
            &["--query-gpu=memory.used", "--format=csv,noheader,nounits"],
            None,
        )?)
    })
}

/// `pid`'s memory in `nvidia-smi`'s list of compute processes, `pid, MiB` lines.
pub fn own_vram(apps: &str, pid: u32) -> Option<f64> {
    apps.lines().find_map(|l| {
        let (p, mib) = l.split_once(',')?;
        (p.trim() == pid.to_string()).then(|| mib.trim().parse().ok())?
    })
}

/// The number on `text`'s first line.
pub fn first_number(text: &str) -> Option<f64> {
    text.lines().next()?.trim().parse().ok()
}

/// The bytes the files under `path` hold.
fn size(path: &Path) -> u64 {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return 0;
    };
    if meta.is_dir() {
        std::fs::read_dir(path)
            .map(|d| d.flatten().map(|e| size(&e.path())).sum())
            .unwrap_or(0)
    } else {
        meta.len()
    }
}

/// Reads the preview's MJPEG stream, with `query` too, until `halt`, its JPEGs counted in
/// `frames`, connecting again when it ends or stalls.
fn watch_preview(
    addr: SocketAddr,
    query: &str,
    frames: &AtomicU64,
    load: &Load,
    halt: &AtomicBool,
) {
    let marker = b"image/jpeg";
    while !halt.load(Ordering::Relaxed) {
        let Ok(mut s) = TcpStream::connect_timeout(&addr, Duration::from_secs(5)) else {
            std::thread::sleep(Duration::from_secs(1));
            continue;
        };
        let _ = s.set_read_timeout(Some(Duration::from_secs(10)));
        let asked = write!(
            s,
            "GET /api/v1/preview/mjpeg?width=960&height=640{query} HTTP/1.1\r\nHost: {addr}\r\n\r\n"
        );
        let mut buf = vec![0u8; 1 << 16];
        let mut tail: Vec<u8> = Vec::new();
        while asked.is_ok() && !halt.load(Ordering::Relaxed) {
            match s.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    frames.fetch_add(
                        tally(&mut tail, &buf[..n], marker) as u64,
                        Ordering::Relaxed,
                    );
                }
            }
        }
        if !halt.load(Ordering::Relaxed) {
            load.reconnects.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// The server's status, read each [`STATUS_EVERY`] into `load` until `halt`: a read that fails
/// is left out, as the cycles' own requests say when the server is gone.
fn watch_status(addr: SocketAddr, load: &Load, halt: &AtomicBool) {
    while !halt.load(Ordering::Relaxed) {
        let began = Instant::now();
        if let Ok(status) = get(addr, "/status/status") {
            load.read_status(&status);
        }
        while began.elapsed() < STATUS_EVERY && !halt.load(Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

/// The `marker`s a stream's next `chunk` completes, `tail` holding what came before it that
/// could begin one: a part's header may straddle two reads.
pub fn tally(tail: &mut Vec<u8>, chunk: &[u8], marker: &[u8]) -> usize {
    tail.extend_from_slice(chunk);
    let n = count(tail, marker);
    let keep = tail.len().saturating_sub(marker.len() - 1);
    tail.drain(..keep);
    n
}

/// How many times `needle`, which can't overlap itself, is in `hay`.
pub fn count(hay: &[u8], needle: &[u8]) -> usize {
    if needle.is_empty() {
        return 0;
    }
    hay.windows(needle.len()).filter(|w| *w == needle).count()
}

/// Capture, batch, scan and workflow, then delete what they made, until `halt`. On the camera,
/// capture, burst and scan, each cycle followed by `live` of the live view alone, measured.
fn cycles(
    addr: SocketAddr,
    load: &Load,
    halt: &AtomicBool,
    limits: Limits,
    live: Option<Duration>,
) {
    let mut n = 0u64;
    while !halt.load(Ordering::Relaxed) {
        n += 1;
        let done = cycle(addr, n, limits, live.is_some());
        if let Some(span) = live
            && let Some(w) = camera::live(addr, load, halt, span)
        {
            load.windows
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .push(w);
        }
        match done {
            Ok(()) => {
                load.cycles.fetch_add(1, Ordering::Relaxed);
            }
            Err(e) => {
                load.failed.fetch_add(1, Ordering::Relaxed);
                if let Ok(mut first) = load.first_failure.lock()
                    && first.is_none()
                {
                    *first = Some(format!("cycle {n}: {e}"));
                }
                std::thread::sleep(Duration::from_secs(5));
            }
        }
    }
}

fn cycle(addr: SocketAddr, n: u64, limits: Limits, camera: bool) -> Result<(), String> {
    let mut made = Vec::new();
    let done = if camera {
        camera::work(addr, n, &mut made, limits)
    } else {
        work(addr, n, &mut made, limits)
    };
    // What it made, deleted whether it finished or not, so a failure leaves nothing to grow.
    let deleted = made
        .iter()
        .try_for_each(|id| invoke(addr, "/datasets/delete", json!({ "id": id }), limits).map(drop));
    done.and(deleted)
}

/// A cycle's work, each dataset it makes put in `made`.
fn work(addr: SocketAddr, n: u64, made: &mut Vec<String>, limits: Limits) -> Result<(), String> {
    let captured = job(
        addr,
        "/capture/capture",
        json!({ "project": "soak", "name": format!("capture {n}"), "kind": { "kind": "single" } }),
        limits,
    )?;
    let dataset = captured["dataset"]["id"]
        .as_str()
        .ok_or("the capture made no dataset")?
        .to_string();
    made.push(dataset.clone());
    // A stock recipe that takes a raw frame, its dark the soak's.
    job(
        addr,
        "/pipeline/run",
        json!({ "dataset": dataset, "recipe": "denoise and colour" }),
        limits,
    )?;
    let scanned = job(
        addr,
        "/scan/scan",
        json!({
            "project": "soak",
            "name": format!("scan {n}"),
            "pattern": { "kind": "z_around", "planes": 3, "step": 1.0 },
        }),
        limits,
    )?;
    made.extend(scanned["dataset"]["id"].as_str().map(String::from));
    extensions::workflow(addr, n, made, limits)?;
    extensions::stitch(addr, n, made, limits)
}

/// Invokes `path` with `body` and follows the job it answers with to its end, within
/// `limits.job`: its result. A job past its limit is cancelled, so that the next cycle's doesn't
/// wait behind it.
fn job(addr: SocketAddr, path: &str, body: Value, limits: Limits) -> Result<Value, String> {
    let queued = invoke(addr, path, body, limits)?;
    let id = queued["id"]
        .as_str()
        .ok_or(format!("{path} answered with no job: {queued}"))?
        .to_string();
    let asked = Instant::now();
    loop {
        let now = invoke(addr, "/jobs/get", json!({ "id": id }), limits)?;
        match now["state"].as_str() {
            Some("succeeded") => return Ok(now["result"].clone()),
            Some("failed" | "cancelled") => {
                return Err(format!(
                    "{path}: the job ended {}: {}",
                    now["state"], now["error"]
                ));
            }
            _ if asked.elapsed() > limits.job => {
                let cancelled = invoke(addr, "/jobs/cancel", json!({ "id": id }), limits)
                    .map_or_else(|e| format!("not cancelled: {e}"), |_| "cancelled".into());
                return Err(format!(
                    "{path}: the job didn't end within {}; {cancelled}",
                    human(limits.job)
                ));
            }
            _ => std::thread::sleep(Duration::from_millis(200)),
        }
    }
}

/// Invokes `path` with `body`, and follows the invocation to its end, within
/// `limits.invocation`: its output.
fn invoke(addr: SocketAddr, path: &str, body: Value, limits: Limits) -> Result<Value, String> {
    let started = http(addr, "POST", path, Some(&body))?;
    let href = started["href"]
        .as_str()
        .ok_or(format!("{path}: {started}"))?
        .replace(&format!("http://{addr}"), "");
    let asked = Instant::now();
    loop {
        let now = http(addr, "GET", &href, None)?;
        let status = now["status"].as_str().unwrap_or_default();
        match status {
            "completed" => return Ok(now["output"].clone()),
            "pending" | "running" if asked.elapsed() < limits.invocation => {
                std::thread::sleep(Duration::from_millis(50));
            }
            "pending" | "running" => {
                return Err(format!(
                    "{path}: still {status} after {}",
                    human(limits.invocation)
                ));
            }
            _ => return Err(format!("{path}: {}", now["error"])),
        }
    }
}

fn get(addr: SocketAddr, path: &str) -> Result<Value, String> {
    http(addr, "GET", path, None)
}

/// `method path` with a JSON `body`, if given, over a connection of its own: the answer's
/// JSON.
fn http(addr: SocketAddr, method: &str, path: &str, body: Option<&Value>) -> Result<Value, String> {
    let body = body.map(Value::to_string).unwrap_or_default();
    let within = Duration::from_secs(60);
    exchange(
        addr,
        method,
        path,
        "application/json",
        body.as_bytes(),
        within,
    )
}

/// `method path` with a `body` of `kind`, over a connection of its own, waited for up to
/// `within`: the answer's JSON.
fn exchange(
    addr: SocketAddr,
    method: &str,
    path: &str,
    kind: &str,
    body: &[u8],
    within: Duration,
) -> Result<Value, String> {
    let mut s =
        TcpStream::connect_timeout(&addr, Duration::from_secs(10)).map_err(|e| e.to_string())?;
    s.set_read_timeout(Some(within))
        .map_err(|e| e.to_string())?;
    let head = format!(
        "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n\r\n",
        body.len()
    );
    s.write_all(&[head.as_bytes(), body].concat())
        .map_err(|e| e.to_string())?;
    let mut answer = Vec::new();
    s.read_to_end(&mut answer).map_err(|e| e.to_string())?;
    let (head, rest) = split_head(&answer).ok_or("an answer without a head")?;
    let chunked = head
        .to_ascii_lowercase()
        .contains("transfer-encoding: chunked");
    let content = if chunked {
        dechunk(rest)
    } else {
        rest.to_vec()
    };
    if content.is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_slice(&content).map_err(|e| format!("{method} {path}: {e}: {head}"))
}

/// An HTTP answer's head, as text, and its body.
pub fn split_head(answer: &[u8]) -> Option<(String, &[u8])> {
    let end = answer.windows(4).position(|w| w == b"\r\n\r\n")?;
    Some((
        String::from_utf8_lossy(&answer[..end]).into_owned(),
        &answer[end + 4..],
    ))
}

/// A chunked body's content.
pub fn dechunk(mut body: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    while let Some(line) = body.windows(2).position(|w| w == b"\r\n") {
        let size = std::str::from_utf8(&body[..line])
            .ok()
            .and_then(|s| usize::from_str_radix(s.split(';').next()?.trim(), 16).ok());
        let Some(size) = size.filter(|&n| n > 0) else {
            break;
        };
        let start = line + 2;
        let Some(chunk) = body.get(start..start + size) else {
            break;
        };
        out.extend_from_slice(chunk);
        body = body.get(start + size + 2..).unwrap_or_default();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    const MINUTE: Duration = Duration::from_secs(60);

    /// `n` samples `every` seconds apart, each `f` of its time.
    fn series(n: usize, every: f64, f: impl Fn(f64) -> f64) -> Vec<(f64, f64)> {
        (0..n)
            .map(|i| (i as f64 * every, f(i as f64 * every)))
            .collect()
    }

    /// Noise without a dependency: a fixed sequence, within ±1.
    fn noise(t: f64) -> f64 {
        ((t * 12.9898).sin() * 43_758.545).fract()
    }

    #[test]
    fn the_theil_sen_slope_is_the_median_of_the_pairs() {
        assert_eq!(theil_sen(&[(0.0, 1.0), (1.0, 3.0)]), Some(2.0));
        // One wild point doesn't move it, as it moves a least-squares line.
        let mut line = series(11, 1.0, |t| 5.0 + 0.5 * t);
        line[5].1 = 1_000.0;
        assert!((theil_sen(&line).unwrap() - 0.5).abs() < 1e-9);
        assert_eq!(theil_sen(&[(1.0, 2.0)]), None);
        assert_eq!(theil_sen(&[(1.0, 2.0), (1.0, 5.0)]), None, "no two x apart");
        // Three slopes: the middle one.
        assert_eq!(theil_sen(&[(0.0, 0.0), (1.0, 1.0), (2.0, 4.0)]), Some(2.0));
        // Six: 1, 1, 5/3, 2, 2, 3, the middle two's mean.
        let six = [(0.0, 0.0), (1.0, 1.0), (2.0, 4.0), (3.0, 5.0)];
        assert!((theil_sen(&six).unwrap() - 11.0 / 6.0).abs() < 1e-12);
    }

    #[test]
    fn the_interval_is_at_the_ranks_sen_gives() {
        // y = t² for t = 0 to 9: the slopes are i + j for i < j, 45 of them; C = 21.91, so the
        // bounds are the 12th and the 34th: 6 and 12, about the median, 9 (worked by hand and
        // checked apart from this code).
        let squares = series(10, 1.0, |t| t * t);
        assert_eq!(theil_sen_interval(&squares), Some((6.0, 9.0, 12.0)));
        // y = t³: the slopes i² + ij + j² repeat less, so the ranks show: the 12th and the
        // 34th are 36 and 109, about the median, 67.
        let cubes = series(10, 1.0, |t| t * t * t);
        assert_eq!(theil_sen_interval(&cubes), Some((36.0, 67.0, 109.0)));
    }

    #[test]
    fn the_trends_edges() {
        // Six samples after the warm-up are enough to judge.
        let six = series(12, 12.0, |t| t);
        assert!(matches!(trend(&six, 70.0, 64.0), Trend::Grows(_)));
        // On the limit is within it: a slope of 2⁻⁷ a second, exactly 28.125 an hour.
        let on = series(100, 10.0, |t| t / 128.0);
        assert_eq!(trend(&on, 0.0, 28.125), Trend::Flat(28.125));
        assert!(matches!(trend(&on, 0.0, 28.0), Trend::Grows(s) if s == 28.125));
        // A single step, a cache allocated once, isn't sure growth: half the slopes are 0.
        let step = series(10, 60.0, |t| if t < 300.0 { 500.0 } else { 1_500.0 });
        assert!(matches!(trend(&step, 0.0, 64.0), Trend::Flat(s) if s > 64.0));
        // A flat verdict says its slope an hour.
        let within = series(360, 10.0, |t| 100.0 + 60.0 * t / 3_600.0);
        assert!(matches!(trend(&within, 600.0, 64.0), Trend::Flat(s) if (s - 60.0).abs() < 1e-6));
    }

    #[test]
    fn the_watch_reads_a_process_and_a_folder() {
        let dir = std::env::temp_dir().join(format!("xtask-soak-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("a/b")).unwrap();
        std::fs::write(dir.join("one"), vec![0u8; 1_048_576]).unwrap();
        std::fs::write(dir.join("a/b/two"), vec![0u8; 3 * 1_048_576]).unwrap();
        assert_eq!(size(&dir), 4 * 1_048_576);
        assert_eq!(size(&dir.join("nothing")), 0);
        // This test's own process: some memory, threads and handles; the folder's 4 MiB.
        let rss = || -> f64 {
            std::fs::read_to_string("/proc/self/status")
                .unwrap()
                .lines()
                .find_map(|l| l.strip_prefix("VmRSS:"))
                .and_then(|v| v.split_whitespace().next()?.parse::<f64>().ok())
                .unwrap()
                / 1_024.0
        };
        let before = rss();
        let [memory, _, handles, threads, disk, ..] =
            look(std::process::id(), std::slice::from_ref(&dir));
        let after = rss();
        let memory = memory.unwrap();
        // As `/proc` has it, in KiB, read apart before and after: the tests beside this one
        // change the process's memory as it runs, so within half and twice those.
        assert!(
            (before / 2.0..after.max(before) * 2.0).contains(&memory),
            "{memory} MiB, against {before} and {after} MiB"
        );
        assert!(handles.unwrap() >= 3.0 && threads.unwrap() >= 1.0);
        assert_eq!(disk, Some(4.0));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn growth_is_found_and_what_doesnt_grow_isnt() {
        let hour = 3_600.0;
        // An hour every 10 s: 360 samples, the first 10 min the warm-up.
        let from = warmed(Duration::from_secs(3_600), MINUTE);
        assert_eq!(from, 600.0);
        // Flat, with noise of ±20 MiB: flat.
        let flat = series(360, 10.0, |t| 1_500.0 + 20.0 * noise(t));
        assert!(matches!(trend(&flat, from, 64.0), Trend::Flat(s) if s.abs() < 20.0));
        // A leak of 100 MiB an hour under the same noise: found.
        let leak = series(360, 10.0, |t| 1_500.0 + 100.0 * t / hour + 20.0 * noise(t));
        assert!(matches!(trend(&leak, from, 64.0), Trend::Grows(s) if (s - 100.0).abs() < 15.0));
        // A warm-up's climb of 800 MiB, then flat: the warm-up isn't judged.
        let warming = series(360, 10.0, |t| {
            700.0 + 800.0 * (t / from).min(1.0) + 5.0 * noise(t)
        });
        assert!(
            trend(&warming, from, 64.0).passes(),
            "{:?}",
            trend(&warming, from, 64.0)
        );
        // A sawtooth, a cache filling and emptied every 5 min: flat.
        let saw = series(360, 10.0, |t| 1_000.0 + 300.0 * ((t % 300.0) / 300.0));
        assert!(
            trend(&saw, from, 64.0).passes(),
            "{:?}",
            trend(&saw, from, 64.0)
        );
        // Spikes, a tenth of the samples twice as high: flat.
        let spikes = series(360, 10.0, |t| {
            if (t as u64 / 10).is_multiple_of(10) {
                3_000.0
            } else {
                1_500.0
            }
        });
        assert!(trend(&spikes, from, 64.0).passes());
        // A slow leak just within, and just past: 60 and 70 an hour.
        let within = series(360, 10.0, |t| 100.0 + 60.0 * t / hour);
        assert!(trend(&within, from, 64.0).passes());
        let past = series(360, 10.0, |t| 100.0 + 70.0 * t / hour);
        assert!(!trend(&past, from, 64.0).passes());
        // A shrinking series isn't growth.
        let freed = series(360, 10.0, |t| 2_000.0 - 500.0 * t / hour);
        assert!(trend(&freed, from, 64.0).passes());
        // Too few after the warm-up to say: not a pass.
        let short = series(65, 10.0, |_| 1.0);
        assert_eq!(trend(&short, from, 64.0), Trend::TooFew(5));
        assert!(!Trend::TooFew(5).passes());
    }

    #[test]
    fn the_interval_holds_the_slope_and_narrows_with_more_samples() {
        let few = series(20, 10.0, |t| 2.0 * t + 50.0 * noise(t));
        let many = series(300, 10.0, |t| 2.0 * t + 50.0 * noise(t));
        let (l1, s1, u1) = theil_sen_interval(&few).unwrap();
        let (l2, s2, u2) = theil_sen_interval(&many).unwrap();
        assert!(l1 <= s1 && s1 <= u1 && l2 <= s2 && s2 <= u2);
        assert!(u2 - l2 < (u1 - l1) / 5.0, "[{l1}, {u1}] then [{l2}, {u2}]");
        assert!((s2 - 2.0).abs() < 0.05, "{s2}");
        assert!(l2 <= 2.0 && 2.0 <= u2);
        // A line without noise: the interval is the slope.
        let (l, s, u) = theil_sen_interval(&series(10, 1.0, |t| 3.0 * t)).unwrap();
        assert_eq!((l, s, u), (3.0, 3.0, 3.0));
        assert_eq!(theil_sen_interval(&[(0.0, 1.0)]), None);
    }

    #[test]
    fn a_short_runs_swings_arent_growth_but_a_leak_under_them_is() {
        // As a 3 min soak sampled every 5 s saw: memory swinging between 460 and 800 MiB as
        // each cycle's frames are held and let go, 24 samples after the warm-up, no trend.
        let swings = |t: f64| 630.0 + 170.0 * (t / 17.0).sin() + 40.0 * noise(t);
        let three = series(37, 5.0, swings);
        let from = warmed(Duration::from_secs(180), MINUTE);
        assert!(
            trend(&three, from, 64.0).passes(),
            "{:?}",
            trend(&three, from, 64.0)
        );
        // The same swings with `--leak`'s mebibyte a second, over 5 min: growth.
        let leaking = series(61, 5.0, |t| swings(t) + t);
        let from = warmed(Duration::from_secs(300), MINUTE);
        assert!(
            matches!(trend(&leaking, from, 64.0), Trend::Grows(s) if s > 1_800.0),
            "{:?}",
            trend(&leaking, from, 64.0)
        );
    }

    #[test]
    fn the_injected_leak_is_found_in_five_minutes() {
        // `--leak`'s mebibyte a second, over 5 min sampled every 10 s, on a noisy base.
        let leak = series(30, 10.0, |t| 1_200.0 + t / 1.0 + 30.0 * noise(t));
        let from = warmed(Duration::from_secs(300), MINUTE);
        assert_eq!(from, 60.0);
        assert!(matches!(trend(&leak, from, 64.0), Trend::Grows(s) if s > 3_000.0));
    }

    #[test]
    fn the_options_are_read_and_a_soak_too_short_to_judge_refused() {
        let args = |s: &str| s.split_whitespace().map(String::from).collect::<Vec<_>>();
        assert_eq!(parse(&[]).unwrap(), Options::default());
        let o = parse(&args("--hours 2 --every 30")).unwrap();
        assert_eq!(
            (o.duration.as_secs(), o.every.as_secs(), o.leak),
            (7_200, 30, false)
        );
        let o = parse(&args("--minutes 5 --leak")).unwrap();
        assert_eq!(
            (o.duration.as_secs(), o.leak, o.leak_node),
            (300, true, false)
        );
        assert_eq!(o.kill_every, Duration::from_secs(75));
        let o = parse(&args("--minutes 5 --leak-node")).unwrap();
        assert_eq!((o.leak, o.leak_node), (false, true));
        let o = parse(&args("--minutes 5 --camera --leak-vram")).unwrap();
        assert_eq!(
            (o.camera, o.leak_vram, o.leak, o.leak_node, o.live),
            (true, true, false, false, camera::LIVE)
        );
        assert!(!Options::default().camera && !Options::default().leak_vram);
        let e = parse(&args("--camera --leak-node")).unwrap_err();
        assert!(e.contains("`--camera` doesn't take"), "{e}");
        // Eight samples' worth is enough.
        assert!(parse(&args("--minutes 1 --every 7.5")).is_ok());
        for (bad, says) in [
            ("--hours", "needs a value"),
            ("--hours -1", "positive number"),
            ("--hours 0", "positive number"),
            ("--minutes x", "positive number"),
            ("--days 1", "doesn't take `--days`"),
            ("--minutes 1 --every 10", "too few samples"),
        ] {
            let e = parse(&args(bad)).unwrap_err();
            assert!(e.contains(says), "{bad}: {e}");
        }
    }

    #[test]
    fn the_answers_and_the_stream_are_read() {
        let answer = b"HTTP/1.1 200 OK\r\ntransfer-encoding: chunked\r\n\r\n4\r\n{\"a\"\r\n3\r\n:1}\r\n0\r\n\r\n";
        let (head, body) = split_head(answer).unwrap();
        assert!(head.starts_with("HTTP/1.1 200"));
        assert_eq!(dechunk(body), b"{\"a\":1}");
        assert_eq!(dechunk(b"5\r\nab"), b"", "a chunk cut short");
        assert!(split_head(b"HTTP/1.1 200 OK\r\n").is_none());
        assert_eq!(count(b"..image/jpeg..image/jpeg", b"image/jpeg"), 2);
        assert_eq!(count(b"image/jpe", b"image/jpeg"), 0);
        assert_eq!(count(b"image/jpeg", b"image/jpeg"), 1);
        assert_eq!(count(&[b'x'; 40], b"image/jpeg"), 0);
    }

    #[test]
    fn the_report_shows_each_series_and_its_verdict() {
        let opts = Options {
            duration: Duration::from_secs(300),
            leak: true,
            ..Options::default()
        };
        let load = Load::default();
        load.cycles.store(12, Ordering::Relaxed);
        load.frames.store(4_000, Ordering::Relaxed);
        let samples = vec![
            Sample {
                t: 0.0,
                values: [
                    Some(1_000.0),
                    Some(900.0),
                    Some(40.0),
                    Some(30.0),
                    Some(1.0),
                    Some(60.0),
                    Some(20.0),
                ],
            },
            Sample {
                t: 300.0,
                values: [
                    Some(1_300.0),
                    None,
                    Some(40.0),
                    Some(30.0),
                    Some(1.0),
                    None,
                    Some(20.0),
                ],
            },
        ];
        let trends: Vec<(Watched, Trend)> = WATCHED
            .iter()
            .zip([
                Trend::Grows(3_600.0),
                Trend::Flat(0.0),
                Trend::Flat(0.0),
                Trend::Flat(0.0),
                Trend::TooFew(3),
                Trend::Flat(0.0),
                Trend::Flat(0.0),
            ])
            .map(|(w, t)| (*w, t))
            .collect();
        let page = render(
            &opts,
            Duration::from_secs(300),
            &load,
            Some("after 4 min: signal 9"),
            &samples,
            &trends,
        );
        assert!(page.contains("the server leaking on purpose"), "{page}");
        assert!(page.contains("12 cycles"), "{page}");
        assert!(page.contains("4000 frames"), "{page}");
        assert!(page.contains("The server stopped:** after 4 min"), "{page}");
        assert!(
            page.contains("| memory | 1000.0 MiB | 1300.0 MiB | 1000.0 MiB | 1300.0 MiB | +3600.0 | 64 MiB | **grows** |"),
            "{page}"
        );
        assert!(page.contains("| VRAM | 900.0 MiB | 900.0 MiB |"), "{page}");
        assert!(page.contains("**3 samples, too few**"), "{page}");
        // A node that leaks on purpose is said too, and no leak isn't.
        let node = Options {
            leak_node: true,
            ..Options::default()
        };
        let time = Duration::from_secs(300);
        let page = render(&node, time, &load, None, &samples, &trends);
        assert!(page.contains("node leaking on purpose"), "{page}");
        let vram = Options {
            leak_vram: true,
            ..Options::default()
        };
        let page = render(&vram, time, &load, None, &samples, &trends);
        assert!(
            page.contains("leaking the GPU's memory on purpose (`--leak-vram`)"),
            "{page}"
        );
        let page = render(&Options::default(), time, &load, None, &samples, &trends);
        assert!(!page.contains("on purpose"), "{page}");
    }

    /// What the fake server does: its batches fail, it has no preview, it begins listening
    /// only after `late`, its jobs or its invocations take that long to end, its stitch never
    /// ends, or it refuses the exposure.
    #[derive(Clone, Copy, Default)]
    pub(super) struct Behaves {
        batches_fail: bool,
        endless_stitch: bool,
        exposure_refused: bool,
        faulty: bool,
        no_preview: bool,
        /// The camera's page asking a frame a second gets one in ten.
        starved_page: bool,
        late: Option<Duration>,
        slow_jobs: Option<Duration>,
        slow_invocations: Option<Duration>,
    }

    /// A stand-in for the server on a loopback port: invocations that are pending once, then
    /// completed in a chunked answer; jobs running once, then ended; an MJPEG stream; and
    /// every request kept, as `METHOD path body`.
    pub(super) struct Fake {
        pub(in crate::soak) addr: SocketAddr,
        log: Arc<std::sync::Mutex<Vec<String>>>,
    }

    impl Fake {
        pub(in crate::soak) fn start(behaves: Behaves) -> Self {
            let log = Arc::new(std::sync::Mutex::new(Vec::new()));
            let state = Arc::new(std::sync::Mutex::new(FakeState::default()));
            let (l, st) = (log.clone(), state.clone());
            // Listening before it returns, on a port the system picks, unless it is to begin
            // late. A late one must refuse connections until it begins, so its port is chosen
            // ahead and bound later, and another process could take it between the two.
            let (early, addr) = match behaves.late {
                None => {
                    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
                    let addr = listener.local_addr().unwrap();
                    (Some(listener), addr)
                }
                Some(_) => (
                    None,
                    SocketAddr::from(([127, 0, 0, 1], free_port().unwrap())),
                ),
            };
            std::thread::spawn(move || {
                let listener = early.unwrap_or_else(|| {
                    std::thread::sleep(behaves.late.unwrap_or_default());
                    std::net::TcpListener::bind(addr).unwrap()
                });
                for stream in listener.incoming().flatten() {
                    let (l, st) = (l.clone(), st.clone());
                    std::thread::spawn(move || answer(stream, addr, behaves, &l, &st));
                }
            });
            Self { addr, log }
        }

        fn requests(&self) -> Vec<String> {
            self.log.lock().unwrap().clone()
        }

        pub(in crate::soak) fn posted(&self, path: &str) -> Vec<String> {
            self.requests()
                .into_iter()
                .filter(|r| r.starts_with(&format!("POST {path} ")))
                .collect()
        }
    }

    #[derive(Default)]
    struct FakeState {
        next: u64,
        /// Each invocation's output, whether it has been asked for once, and when it began.
        invocations: std::collections::HashMap<String, (Value, bool, Instant)>,
        /// Each job's result, failure, whether it has been asked for once, and when it began.
        jobs: std::collections::HashMap<String, (Value, Option<String>, bool, Instant)>,
        /// The jobs that never end, until cancelled.
        endless: std::collections::HashSet<String>,
        /// The camera's exposure, as last put.
        exposure: Option<Value>,
        /// The camera's other settings, as last put.
        settings: std::collections::HashMap<String, Value>,
        /// When the camera's stream began, delivering 100 frames a second.
        streaming: Option<Instant>,
    }

    fn answer(
        mut s: TcpStream,
        addr: SocketAddr,
        behaves: Behaves,
        log: &std::sync::Mutex<Vec<String>>,
        state: &std::sync::Mutex<FakeState>,
    ) {
        let mut head = Vec::new();
        let mut byte = [0u8; 1];
        while !head.ends_with(b"\r\n\r\n") && s.read_exact(&mut byte).is_ok() {
            head.push(byte[0]);
        }
        let head = String::from_utf8_lossy(&head).into_owned();
        let mut words = head.split_whitespace();
        let (method, path) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
        let length = head
            .lines()
            .find_map(|l| {
                l.to_ascii_lowercase()
                    .strip_prefix("content-length:")
                    .map(|v| v.trim().to_string())
            })
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        let mut body = vec![0u8; length];
        let _ = s.read_exact(&mut body);
        let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        log.lock().unwrap().push(format!("{method} {path} {body}"));
        let reply = |s: &mut TcpStream, status: &str, json: &Value| {
            let text = json.to_string();
            let _ = write!(
                s,
                "HTTP/1.1 {status}\r\nContent-Length: {}\r\n\r\n{text}",
                text.len()
            );
        };
        if path.starts_with("/api/v1/preview/mjpeg") {
            if behaves.no_preview {
                reply(&mut s, "404 Not Found", &json!("no preview"));
                return;
            }
            let _ = write!(
                s,
                "HTTP/1.1 200 OK\r\nContent-Type: multipart/x-mixed-replace; boundary=f\r\n\r\n"
            );
            // For 8 s at most, so a reader that won't stop can't hang its test: a part every
            // 5 ms, but every 10 s to a page asking one a second if it is to starve.
            let every = if behaves.starved_page && path.contains("max_rate=1") {
                Duration::from_secs(10)
            } else {
                Duration::from_millis(5)
            };
            let began = Instant::now();
            while began.elapsed() < Duration::from_secs(8)
                && write!(
                    s,
                    "--f\r\nContent-Type: image/jpeg\r\nContent-Length: 4\r\n\r\nJPEG\r\n"
                )
                .is_ok()
            {
                std::thread::sleep(
                    every.min(Duration::from_secs(8).saturating_sub(began.elapsed())),
                );
            }
            return;
        }
        let mut st = state.lock().unwrap();
        if method == "GET" && path == "/system/version" {
            reply(&mut s, "200 OK", &json!("0.1.0"));
        } else if method == "GET" && path == "/status/status" {
            let camera = if behaves.faulty {
                json!({ "name": "camera", "level": "fault",
                        "reasons": ["streaming, but no frame for 2.0 s"] })
            } else {
                json!({ "name": "camera", "level": "ok", "reasons": ["streaming"] })
            };
            let level = camera["level"].clone();
            let stage = json!({ "name": "stage", "level": "ok", "reasons": ["idle"] });
            reply(
                &mut s,
                "200 OK",
                &json!({ "level": level, "subsystems": [camera, stage] }),
            );
        } else if path == "/camera/exposure" {
            if method == "PUT" && behaves.exposure_refused {
                reply(&mut s, "422 No", &json!({ "error": "no such exposure" }));
            } else if method == "PUT" {
                st.exposure = Some(body);
                reply(&mut s, "200 OK", &Value::Null);
            } else {
                reply(
                    &mut s,
                    "200 OK",
                    &st.exposure.clone().unwrap_or(json!(20.0)),
                );
            }
        } else if method == "GET" && path == "/camera/frames" {
            let delivered = st
                .streaming
                .map_or(0, |t| t.elapsed().as_millis() as u64 / 10);
            reply(
                &mut s,
                "200 OK",
                &json!({ "delivered": delivered, "dropped": 0 }),
            );
        } else if let Some(name) = path.strip_prefix("/camera/")
            && (method == "PUT" || method == "GET")
            && ["bit_depth", "mode", "gain"].contains(&name)
        {
            if method == "PUT" {
                st.settings.insert(name.to_string(), body);
                reply(&mut s, "200 OK", &Value::Null);
            } else {
                let now = st.settings.get(name).cloned().unwrap_or(json!(-1));
                reply(&mut s, "200 OK", &now);
            }
        } else if method == "GET" && path == "/simulation/sample" {
            reply(
                &mut s,
                "200 OK",
                &json!({ "seed": 3, "thickness": 4.0, "folds": false }),
            );
        } else if method == "GET" && path == "/stage/position" {
            reply(
                &mut s,
                "200 OK",
                &json!({ "x": 2000.0, "y": 2000.0, "z": 1002.0 }),
            );
        } else if method == "GET" && path == "/extensions/plan" {
            let plan = json!([
                { "id": "org.example.a", "does": "load" },
                { "id": "org.example.b", "does": "failed", "why": "its library is gone" }
            ]);
            reply(&mut s, "200 OK", &plan);
        } else if method == "POST" && path == "/extensions/packages" {
            // It takes a package of three bytes, and no other.
            match length {
                3 => reply(&mut s, "200 OK", &json!({ "id": "org.example.a" })),
                _ => reply(
                    &mut s,
                    "422 No",
                    &json!({ "error": "the package is refused" }),
                ),
            }
        } else if method == "POST" {
            if path == "/camera/start_streaming" {
                st.streaming.get_or_insert_with(Instant::now);
            }
            st.next += 1;
            let n = st.next;
            let job = |kind: &str| format!("{kind}-job-{n}");
            let output = match path {
                "/capture/capture" => {
                    let id = job("capture");
                    st.jobs.insert(
                        id.clone(),
                        (
                            json!({ "dataset": { "id": format!("captured-{n}") } }),
                            None,
                            false,
                            Instant::now(),
                        ),
                    );
                    json!({ "id": id })
                }
                "/pipeline/run" => {
                    let id = job("batch");
                    let failure = behaves.batches_fail.then(|| "the batch broke".to_string());
                    st.jobs
                        .insert(id.clone(), (json!({}), failure, false, Instant::now()));
                    json!({ "id": id })
                }
                "/scan/scan" => {
                    let id = job("scan");
                    st.jobs.insert(
                        id.clone(),
                        (
                            json!({ "dataset": { "id": format!("scanned-{n}") } }),
                            None,
                            false,
                            Instant::now(),
                        ),
                    );
                    json!({ "id": id })
                }
                "/workflows/run" => {
                    let id = job("workflow");
                    // The spiral makes a dataset; the stitch, as a compute workflow, none: its
                    // mosaic is artifacts of the dataset it read.
                    let stitch = body["workflow"] == "stitch.mosaic";
                    let made = if stitch {
                        json!({ "datasets": [] })
                    } else {
                        json!({ "datasets": [{ "id": format!("spiral-{n}") }] })
                    };
                    st.jobs
                        .insert(id.clone(), (made, None, false, Instant::now()));
                    if stitch && behaves.endless_stitch {
                        st.endless.insert(id.clone());
                    }
                    json!({ "id": id })
                }
                "/calibration/dark" | "/calibration/flat" => {
                    let id = job("calibration");
                    st.jobs
                        .insert(id.clone(), (json!({}), None, false, Instant::now()));
                    json!({ "id": id })
                }
                // A 10× field's plan: where the stage is, nothing moved.
                "/scan/preview" => json!({ "field": [1_000.0, 800.0], "grid": [1, 1] }),
                "/jobs/cancel" => {
                    let id = body["id"].as_str().unwrap_or_default();
                    if st.endless.remove(id)
                        && let Some(job) = st.jobs.get_mut(id)
                    {
                        // Ended so, the next time it is asked for.
                        (job.1, job.2) = (Some("cancelled".into()), true);
                    }
                    Value::Null
                }
                "/jobs/get" if st.endless.contains(body["id"].as_str().unwrap_or_default()) => {
                    json!({ "id": body["id"], "state": "running" })
                }
                "/jobs/get" => {
                    let id = body["id"].as_str().unwrap_or_default().to_string();
                    match st.jobs.get_mut(&id) {
                        // Running when first asked, and until `slow` has passed.
                        Some((_, _, asked, began))
                            if !*asked
                                || began.elapsed() < behaves.slow_jobs.unwrap_or_default() =>
                        {
                            *asked = true;
                            json!({ "id": id, "state": "running" })
                        }
                        Some((result, Some(why), _, _)) => {
                            json!({ "id": id, "state": "failed", "error": why, "result": result })
                        }
                        Some((result, None, _, _)) => {
                            json!({ "id": id, "state": "succeeded", "result": result })
                        }
                        None => json!({ "id": id, "state": "failed", "error": "no such job" }),
                    }
                }
                _ => Value::Null,
            };
            let inv = format!("inv-{n}");
            st.invocations
                .insert(inv.clone(), (output, false, Instant::now()));
            reply(
                &mut s,
                "201 Created",
                &json!({ "href": format!("http://{addr}/action_invocations/{inv}") }),
            );
        } else if let Some(inv) = path.strip_prefix("/action_invocations/") {
            match st.invocations.get_mut(inv) {
                // Pending when first asked, and until the slow invocations' time has passed.
                Some((_, asked, began))
                    if !*asked
                        || began.elapsed() < behaves.slow_invocations.unwrap_or_default() =>
                {
                    *asked = true;
                    reply(&mut s, "200 OK", &json!({ "status": "pending" }));
                }
                Some((output, _, _)) => {
                    // Chunked, as teta-wot's answers can be.
                    let text = json!({ "status": "completed", "output": output }).to_string();
                    let (a, b) = text.split_at(text.len() / 2);
                    let _ = write!(
                        s,
                        "HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n{:x}\r\n{a}\r\n{:x}\r\n{b}\r\n0\r\n\r\n",
                        a.len(),
                        b.len()
                    );
                }
                None => reply(&mut s, "404 Not Found", &json!({ "status": "gone" })),
            }
        } else {
            reply(&mut s, "404 Not Found", &json!(null));
        }
    }

    /// A test's limits: seconds, not minutes.
    pub(super) const LIMITS: Limits = Limits {
        ready: Duration::from_secs(10),
        job: Duration::from_secs(10),
        invocation: Duration::from_secs(10),
        stitch: Duration::from_secs(10),
    };

    fn quick() -> Options {
        Options {
            duration: Duration::from_secs(3),
            every: Duration::from_millis(100),
            leak: false,
            leak_node: false,
            leak_vram: false,
            camera: false,
            live: Duration::from_millis(400),
            kill_every: Duration::from_millis(700),
            least_warmup: Duration::from_millis(500),
            limits: LIMITS,
        }
    }

    pub(super) fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("xtask-soak-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    pub(super) fn sleeper() -> Child {
        Command::new("sleep").arg("60").spawn().unwrap()
    }

    /// A worker that is started again each time it is looked for and has ended.
    pub(super) struct Worker(Mutex<Child>);

    impl Worker {
        pub(in crate::soak) fn new() -> Self {
            Self(Mutex::new(sleeper()))
        }

        pub(in crate::soak) fn find(&self) -> Vec<u32> {
            let mut child = self.0.lock().unwrap();
            if child.try_wait().unwrap().is_some() {
                *child = sleeper();
            }
            vec![child.id()]
        }
    }

    impl Drop for Worker {
        fn drop(&mut self) {
            let child = self.0.get_mut().unwrap();
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    /// The soak in `dir` of the server at `addr`, started as `server`, each look at it `look`'s,
    /// and its worker one that comes back.
    fn soaked(
        dir: &Path,
        addr: SocketAddr,
        server: &mut Child,
        look: &dyn Fn(u32) -> [Option<f64>; SERIES],
    ) -> Result<bool, String> {
        let worker = Worker::new();
        let watch = Watch {
            look,
            workers: &|_| worker.find(),
        };
        soak(dir, &quick(), addr, server, &watch)
    }

    fn signal(server: &mut Child) -> Option<i32> {
        use std::os::unix::process::ExitStatusExt;
        server.try_wait().ok().flatten().and_then(|s| s.signal())
    }

    #[test]
    fn a_cycle_captures_runs_a_batch_scans_and_deletes_what_it_made() {
        let fake = Fake::start(Behaves::default());
        assert_eq!(get(fake.addr, "/system/version").unwrap(), json!("0.1.0"));
        cycle(fake.addr, 7, LIMITS, false).unwrap();
        let capture = fake.posted("/capture/capture");
        assert_eq!(capture.len(), 1);
        assert!(
            capture[0].contains(r#""name":"capture 7""#)
                && capture[0].contains(r#""kind":"single""#),
            "{capture:?}"
        );
        let batch = &fake.posted("/pipeline/run")[0];
        assert!(
            batch.contains(r#""dataset":"captured-1""#)
                && batch.contains(r#""recipe":"denoise and colour""#),
            "{batch}"
        );
        let scan = &fake.posted("/scan/scan")[0];
        assert!(
            scan.contains(r#""name":"scan 7""#)
                && scan.contains(r#""kind":"z_around""#)
                && scan.contains(r#""planes":3"#),
            "{scan}"
        );
        let deleted = fake.posted("/datasets/delete");
        // Four datasets, the raster's last, its mosaic with it.
        assert_eq!(deleted.len(), 4, "{deleted:?}");
        assert!(
            deleted[0].contains("captured-1")
                && deleted[1].contains("scanned-")
                && deleted[2].contains("spiral-")
                && deleted[3].contains("scanned-"),
            "{deleted:?}"
        );
        let workflows = fake.posted("/workflows/run");
        assert!(
            workflows[0].contains(r#""workflow":"samples.spiral_scan""#)
                && workflows[0].contains(r#""name":"spiral 7""#)
                && workflows[0].contains(r#""project":"soak""#),
            "{workflows:?}"
        );
        // A raster of 2 × 2 tiles about the example's place, for the plan's field of 1,000 ×
        // 800 µm; and the stitch of the dataset it made.
        // Bodies are compared as JSON: the workspace's build keeps their keys' order, and
        // xtask's alone sorts them.
        let body = |request: &str| -> Value {
            serde_json::from_str(request.splitn(3, ' ').nth(2).unwrap()).unwrap()
        };
        let raster = body(&fake.posted("/scan/scan")[1]);
        assert_eq!(
            raster,
            json!({
                "project": "soak",
                "name": "raster 7",
                "pattern": {
                    "kind": "snake",
                    "x0": 7050.0, "x1": 8950.0, "y0": 5240.0, "y1": 6760.0,
                    "overlap": 0.1,
                },
            })
        );
        let id = |request: &str| body(request)["id"].as_str().unwrap().to_string();
        let stitched = format!(r#""parameters":{{"dataset":"{}"}}"#, id(&deleted[3]));
        assert!(
            workflows[1].contains(r#""workflow":"stitch.mosaic""#)
                && workflows[1].contains(&stitched),
            "{workflows:?}"
        );
        assert!(fake.posted("/jobs/cancel").is_empty(), "nothing given up");
    }

    #[test]
    fn a_stitch_that_never_ends_is_given_up_within_its_limit_cancelled_and_its_scan_deleted() {
        let fake = Fake::start(Behaves {
            endless_stitch: true,
            ..Behaves::default()
        });
        let limits = Limits {
            stitch: Duration::from_secs(1),
            ..LIMITS
        };
        let asked = Instant::now();
        let e = cycle(fake.addr, 4, limits, false).unwrap_err();
        assert!(
            e.contains("/workflows/run: the job didn't end within 1.0 s; cancelled"),
            "{e}"
        );
        // Within the stitch's limit, not a job's.
        assert!(asked.elapsed() < LIMITS.job, "{:?}", asked.elapsed());
        let cancelled = fake.posted("/jobs/cancel");
        assert_eq!(cancelled.len(), 1, "{cancelled:?}");
        assert!(cancelled[0].contains("workflow-job-"), "{cancelled:?}");
        // The cancelled job ended so.
        let id = cancelled[0].split('"').nth(3).unwrap();
        let ended = invoke(fake.addr, "/jobs/get", json!({ "id": id }), LIMITS).unwrap();
        assert_eq!(ended["state"], "failed", "{ended}");
        // What the cycle made is deleted, the raster's scan last.
        let deleted = fake.posted("/datasets/delete");
        assert_eq!(deleted.len(), 4, "{deleted:?}");
        assert!(deleted[3].contains("scanned-"), "{deleted:?}");
    }

    #[test]
    fn a_cycle_that_fails_still_deletes_what_it_made() {
        let fake = Fake::start(Behaves {
            batches_fail: true,
            ..Behaves::default()
        });
        let e = cycle(fake.addr, 3, LIMITS, false).unwrap_err();
        assert!(
            e.contains("/pipeline/run") && e.contains("the batch broke"),
            "{e}"
        );
        let deleted = fake.posted("/datasets/delete");
        assert_eq!(deleted.len(), 1, "the capture's: {deleted:?}");
        assert!(deleted[0].contains("captured-1"));
        assert!(
            fake.posted("/scan/scan").is_empty(),
            "no scan after the failure"
        );
    }

    #[test]
    fn the_cycles_are_counted_named_and_their_first_failure_kept() {
        let fake = Fake::start(Behaves::default());
        let (load, halt) = (Load::default(), AtomicBool::new(false));
        std::thread::scope(|scope| {
            scope.spawn(|| cycles(fake.addr, &load, &halt, LIMITS, None));
            let began = Instant::now();
            while load.cycles.load(Ordering::Relaxed) < 2
                && began.elapsed() < Duration::from_secs(30)
            {
                std::thread::sleep(Duration::from_millis(20));
            }
            halt.store(true, Ordering::Relaxed);
        });
        assert!(load.cycles.load(Ordering::Relaxed) >= 2);
        assert_eq!(load.failed.load(Ordering::Relaxed), 0);
        let names: Vec<_> = fake.posted("/capture/capture");
        assert!(
            names[0].contains("capture 1") && names[1].contains("capture 2"),
            "{names:?}"
        );
        // Failing: counted, and the first said.
        let failing = Fake::start(Behaves {
            batches_fail: true,
            ..Behaves::default()
        });
        let (load, halt) = (Load::default(), AtomicBool::new(false));
        std::thread::scope(|scope| {
            scope.spawn(|| cycles(failing.addr, &load, &halt, LIMITS, None));
            let began = Instant::now();
            while load.failed.load(Ordering::Relaxed) < 1
                && began.elapsed() < Duration::from_secs(30)
            {
                std::thread::sleep(Duration::from_millis(20));
            }
            halt.store(true, Ordering::Relaxed);
        });
        assert_eq!(load.cycles.load(Ordering::Relaxed), 0);
        assert_eq!(load.failed.load(Ordering::Relaxed), 1);
        let first = load.first_failure.lock().unwrap().clone().unwrap();
        assert!(first.starts_with("cycle 1: /pipeline/run"), "{first}");
    }

    #[test]
    fn the_soak_drives_the_server_and_judges_what_it_samples() {
        // The fake listens only after 400 ms, as a server takes a while to start.
        let fake = Fake::start(Behaves {
            late: Some(Duration::from_millis(400)),
            ..Behaves::default()
        });
        let dir = scratch("flat");
        let mut server = sleeper();
        let flat = |_: u32| {
            [
                Some(500.0),
                Some(1_000.0),
                Some(30.0),
                Some(20.0),
                Some(1.0),
                Some(60.0),
                Some(20.0),
            ]
        };
        let began = Instant::now();
        let passed = soaked(&dir, fake.addr, &mut server, &flat).unwrap();
        // Its 3 s, the 400 ms wait and the master dark, and a cycle's end: no reader left on.
        assert!(
            began.elapsed() < Duration::from_secs(7),
            "{:?}",
            began.elapsed()
        );
        assert!(
            passed,
            "{}",
            std::fs::read_to_string(dir.join("summary.md")).unwrap()
        );
        // First the camera's exposure, read back; then the camera, the project and a master
        // dark; then the cycles.
        let requests = fake.requests();
        let at = |r: &str| requests.iter().position(|q| q.starts_with(r)).unwrap();
        assert!(
            at("PUT /camera/exposure 5.0") < at("GET /camera/exposure")
                && at("GET /camera/exposure") < at("POST /camera/start_streaming"),
            "{requests:?}"
        );
        let posted: Vec<String> = fake
            .requests()
            .into_iter()
            .filter(|r| r.starts_with("POST") && !r.contains("/jobs/get"))
            .collect();
        assert!(
            posted[0].starts_with("POST /camera/start_streaming"),
            "{posted:?}"
        );
        assert!(
            posted[1].starts_with("POST /datasets/create_project")
                && posted[1].contains(r#""name":"soak""#)
        );
        assert!(
            posted[2].starts_with("POST /calibration/dark") && posted[2].contains(r#""frames":4"#)
        );
        // A master flat with the sample off the stage, then the sample put back as it was.
        assert!(
            posted[3].starts_with("POST /simulation/unload")
                && posted[4].starts_with("POST /calibration/flat")
                && posted[4].contains(r#""frames":4"#),
            "{posted:?}"
        );
        // As JSON: the workspace's build keeps the keys' order, and xtask's alone sorts them.
        let (load, sample) = posted[5].split_at(posted[5].find('{').unwrap());
        assert_eq!(load, "POST /simulation/load ");
        assert_eq!(
            serde_json::from_str::<Value>(sample).unwrap(),
            json!({ "seed": 3, "thickness": 4.0, "folds": false })
        );
        // The stage to the raster's place, at the height it was, before the cycles.
        let (moved, to) = posted[6].split_at(posted[6].find('{').unwrap());
        assert_eq!(moved, "POST /stage/move_to ");
        assert_eq!(
            serde_json::from_str::<Value>(to).unwrap(),
            json!({ "x": 8000.0, "y": 6000.0, "z": 1002.0 })
        );
        assert!(
            posted[7].starts_with("POST /pipeline/save_recipe"),
            "{posted:?}"
        );
        assert!(posted[8].starts_with("POST /capture/capture"), "{posted:?}");
        // Sampled every 100 ms for 3 s, into the CSV; the report says what the load did.
        let csv = std::fs::read_to_string(dir.join("samples.csv")).unwrap();
        let rows = csv.lines().count() - 1;
        assert!((20..=40).contains(&rows), "{rows} samples");
        assert!(
            csv.lines()
                .nth(1)
                .unwrap()
                .ends_with(",500.00,1000.00,30.00,20.00,1.00,60.00,20.00"),
            "{csv}"
        );
        let page = std::fs::read_to_string(dir.join("summary.md")).unwrap();
        assert!(
            page.contains("0 failed") && page.contains("connected again 0 times"),
            "{page}"
        );
        assert!(!page.contains("got 0 frames"), "{page}");
        assert!(page.contains("never at Fault"), "{page}");
        // The worker, killed every 0.7 s, was back each time, and the recipe was looked through.
        let load = page.lines().find(|l| l.contains("The extensions")).unwrap();
        let numbers: Vec<u64> = load
            .split(' ')
            .filter_map(|word| word.parse().ok())
            .collect();
        assert!(
            matches!(numbers[..], [frames, kills, served] if frames > 0 && kills > 1 && kills == served),
            "{load}"
        );
        assert!(
            fake.requests()
                .iter()
                .any(|r| r.contains("&recipe=soak%20view")),
            "no view through the recipe"
        );
        let reads = fake
            .requests()
            .iter()
            .filter(|r| r.starts_with("GET /status/status"))
            .count();
        assert!(
            (2..=5).contains(&reads),
            "{reads} reads of the status in 3 s"
        );
        stop(&mut server, Duration::from_secs(5));
        // The status at Fault: the soak fails, saying which subsystem and why.
        let faulty = Fake::start(Behaves {
            faulty: true,
            ..Behaves::default()
        });
        let dir = scratch("faulty");
        let mut server = sleeper();
        let passed = soaked(&dir, faulty.addr, &mut server, &flat).unwrap();
        let page = std::fs::read_to_string(dir.join("summary.md")).unwrap();
        assert!(
            !passed
                && page.contains("The status read a Fault")
                && page.contains("camera")
                && page.contains("no frame for 2.0 s")
                && !page.contains("stage"),
            "{page}"
        );
        stop(&mut server, Duration::from_secs(5));
        // Growing: found, and the soak fails.
        let growing_fake = Fake::start(Behaves::default());
        let began = Instant::now();
        let growing = move |_: u32| {
            let t = began.elapsed().as_secs_f64();
            [
                Some(500.0 + 100.0 * t),
                Some(1_000.0),
                Some(30.0),
                Some(20.0),
                Some(1.0),
                Some(60.0),
                Some(20.0),
            ]
        };
        let dir = scratch("growing");
        let mut server = sleeper();
        let passed = soaked(&dir, growing_fake.addr, &mut server, &growing).unwrap();
        let page = std::fs::read_to_string(dir.join("summary.md")).unwrap();
        assert!(!passed && page.contains("**grows**"), "{page}");
        stop(&mut server, Duration::from_secs(5));
        // No worker to kill: the soak fails, though nothing grew.
        let orphan = Fake::start(Behaves::default());
        let dir = scratch("orphan");
        let mut server = sleeper();
        let watch = Watch {
            look: &flat,
            workers: &|_| Vec::new(),
        };
        let passed = soak(&dir, &quick(), orphan.addr, &mut server, &watch).unwrap();
        let page = std::fs::read_to_string(dir.join("summary.md")).unwrap();
        assert!(!passed && page.contains("no worker was running"), "{page}");
        stop(&mut server, Duration::from_secs(5));
        // No preview: the soak fails, though nothing grew.
        let blind = Fake::start(Behaves {
            no_preview: true,
            ..Behaves::default()
        });
        let dir = scratch("blind");
        let mut server = sleeper();
        let passed = soaked(&dir, blind.addr, &mut server, &flat).unwrap();
        let page = std::fs::read_to_string(dir.join("summary.md")).unwrap();
        assert!(!passed && page.contains("got 0 frames"), "{page}");
        stop(&mut server, Duration::from_secs(5));
    }

    /// The camera's soak in `dir` of the fake that `behaves` so: whether it passed, its
    /// summary, and every request.
    fn camera_soaked(name: &str, behaves: Behaves) -> (bool, String, Vec<String>) {
        let fake = Fake::start(behaves);
        let dir = scratch(name);
        let mut server = sleeper();
        let flat = |_: u32| {
            [
                Some(500.0),
                Some(1_000.0),
                Some(30.0),
                Some(20.0),
                Some(1.0),
                Some(0.0),
                Some(0.0),
            ]
        };
        let opts = Options {
            camera: true,
            ..quick()
        };
        let watch = Watch {
            look: &flat,
            workers: &|_| Vec::new(),
        };
        let passed = soak(&dir, &opts, fake.addr, &mut server, &watch).unwrap();
        let _ = server.kill();
        let _ = server.wait();
        let summary = std::fs::read_to_string(dir.join("summary.md")).unwrap();
        (passed, summary, fake.requests())
    }

    #[test]
    fn the_cameras_soak_sets_it_streams_three_pages_and_cycles_without_the_simulator() {
        let (passed, summary, requests) = camera_soaked("camera", Behaves::default());
        assert!(passed, "{summary}");
        let at = |r: &str| {
            requests
                .iter()
                .position(|q| q.starts_with(r))
                .unwrap_or_else(|| panic!("{r}: {requests:?}"))
        };
        // Mode 0 at 8 bits, each setting read back, before the stream.
        for put in [
            "PUT /camera/bit_depth 8",
            "PUT /camera/mode 0",
            "PUT /camera/exposure 0.5",
            "PUT /camera/gain 0",
        ] {
            assert!(at(put) < at("POST /camera/start_streaming"), "{put}");
        }
        assert!(at("GET /camera/mode") < at("POST /camera/start_streaming"));
        // Three pages, each its own rate.
        for query in ["width=960&height=640 ", "max_rate=3 ", "max_rate=1 "] {
            assert!(
                requests
                    .iter()
                    .any(|r| r.starts_with("GET /api/v1/preview/mjpeg") && r.contains(query)),
                "{query}: {requests:?}"
            );
        }
        // A capture, a burst and a scan, each deleted; nothing the simulator or the owner's
        // hands would give.
        assert!(requests.iter().any(|r| r.starts_with("POST /capture/capture")
            && r.contains(r#""kind":"single""#)));
        assert!(
            requests
                .iter()
                .any(|r| r.starts_with("POST /capture/capture")
                    && r.contains(r#""kind":"burst""#)
                    && r.contains(r#""count":20"#))
        );
        assert!(requests.iter().any(|r| r.starts_with("POST /scan/scan")));
        assert!(
            requests
                .iter()
                .any(|r| r.starts_with("POST /datasets/delete"))
        );
        for never in [
            "/calibration/",
            "/simulation/",
            "/pipeline/run",
            "/workflows/run",
            "/stage/move_to",
            "/extensions/",
        ] {
            assert!(
                !requests.iter().any(|r| r.contains(never)),
                "{never}: {requests:?}"
            );
        }
        // The pages' share measured in the live view alone, and said, with the GPU's clocks.
        assert!(
            summary.contains("on the real camera beside the virtual stage"),
            "{summary}"
        );
        assert!(summary.contains("- **The pages,** over "), "{summary}");
        assert!(!summary.contains("**short**"), "{summary}");
        // The camera's own count over each window: the stand-in's 100 frames a second.
        let camera: f64 = summary
            .split("the camera gave ")
            .nth(1)
            .and_then(|rest| rest.split(' ').next())
            .and_then(|n| n.parse().ok())
            .unwrap_or_else(|| panic!("{summary}"));
        assert!((80.0..=110.0).contains(&camera), "{camera}: {summary}");
        assert!(summary.contains("The GPU's clocks"), "{summary}");
        assert!(!summary.contains("The extensions"), "{summary}");
    }

    #[test]
    fn a_page_starved_of_its_share_fails_the_cameras_soak() {
        // Broken on purpose: the page asking a frame a second gets one in ten.
        let (passed, summary, _) = camera_soaked(
            "starved",
            Behaves {
                starved_page: true,
                ..Behaves::default()
            },
        );
        assert!(!passed, "{summary}");
        assert!(
            summary.contains("asking 1, 0.") && summary.contains("**short**"),
            "{summary}"
        );
    }

    #[test]
    fn the_gpus_clocks_are_read_from_it_where_there_is_one() {
        if std::env::var_os("TETERA_CUDA").is_none_or(|v| v != "1") {
            eprintln!("skipped: set TETERA_CUDA=1 to read the GPU's clocks");
            return;
        }
        let now = clocks().expect("nvidia-smi's clocks");
        assert!(now.graphics_max > 0.0 && now.memory_max > 0.0, "{now:?}");
        assert!(now.graphics <= now.graphics_max * 1.1, "{now:?}");
        assert!(now.state.starts_with('P'), "{now:?}");
    }

    #[test]
    fn the_gpus_clocks_are_read_summed_up_and_kept() {
        let c = Clocks::parse("780, 2100, 5701, 10501, P2\n").unwrap();
        assert_eq!(
            c,
            Clocks {
                graphics: 780.0,
                graphics_max: 2_100.0,
                memory: 5_701.0,
                memory_max: 10_501.0,
                state: "P2".into(),
            }
        );
        for wrong in [
            "",
            "780, 2100, 5701, P2",
            "780, 2100, 5701, 10501, idle",
            "[N/A], 2100, 1, 2, P0",
        ] {
            assert_eq!(Clocks::parse(wrong), None, "{wrong}");
        }
        let at = |g: f64, state: &str| Clocks {
            graphics: g,
            memory: g * 2.0,
            state: state.into(),
            ..c.clone()
        };
        let samples = [
            at(510.0, "P5"),
            at(780.0, "P2"),
            at(210.0, "P8"),
            at(780.0, "P2"),
        ];
        let sum = Clocks::summarise(&samples).unwrap();
        assert_eq!(sum.graphics, (645.0, 2_100.0), "the median of four");
        assert_eq!(sum.memory.0, 1_290.0);
        assert_eq!(
            sum.states_said(),
            "P2 50 %, P5 25 %, P8 25 %",
            "highest first"
        );
        assert_eq!(Clocks::summarise(&[]), None);
        let said = Clocks::said(Some(&sum));
        assert!(
            said.contains("4 samples: the graphics clock a median 645 of 2100 MHz"),
            "{said}"
        );
        assert!(said.contains("Q106"), "{said}");
        assert!(Clocks::said(None).contains("not read"));
        let kept = sum.json(true, "20261220-120000");
        assert_eq!(kept["soak"], "20261220-120000");
        assert_eq!(kept["camera"], true);
        assert_eq!(kept["graphics_mhz"], 645.0);
        assert_eq!(kept["states"], "P2 50 %, P5 25 %, P8 25 %");
    }

    #[test]
    fn a_server_that_stops_ends_the_soak_and_fails_it() {
        let fake = Fake::start(Behaves::default());
        let dir = scratch("stopped");
        let mut server = Command::new("sh").args(["-c", "sleep 1"]).spawn().unwrap();
        let flat = |_: u32| [Some(1.0); SERIES];
        let passed = soaked(&dir, fake.addr, &mut server, &flat).unwrap();
        let page = std::fs::read_to_string(dir.join("summary.md")).unwrap();
        assert!(
            !passed && page.contains("The server stopped:** after"),
            "{page}"
        );
        // One that stops before it serves: said at once.
        let never = SocketAddr::from(([127, 0, 0, 1], free_port().unwrap()));
        let mut gone = Command::new("true").spawn().unwrap();
        let e = soaked(&dir, never, &mut gone, &flat).unwrap_err();
        assert!(e.contains("stopped at its start"), "{e}");
    }

    #[test]
    fn a_job_or_an_invocation_that_takes_too_long_is_given_up() {
        let short = Limits {
            job: Duration::from_secs(1),
            invocation: Duration::from_secs(1),
            ..LIMITS
        };
        // A job that ends after 3 s: given up after its 1 s.
        let slow = Fake::start(Behaves {
            slow_jobs: Some(Duration::from_secs(3)),
            ..Behaves::default()
        });
        let asked = Instant::now();
        let e = job(slow.addr, "/calibration/dark", json!({}), short).unwrap_err();
        assert!(e.contains("didn't end within 1.0 s; cancelled"), "{e}");
        let cancelled = slow.posted("/jobs/cancel");
        assert!(
            cancelled.len() == 1 && cancelled[0].contains(r#""id":"calibration-job-1""#),
            "{cancelled:?}"
        );
        assert!(
            asked.elapsed() < Duration::from_millis(2_500),
            "{:?}",
            asked.elapsed()
        );
        // Given time, it ends.
        assert!(job(slow.addr, "/calibration/dark", json!({}), LIMITS).is_ok());
        // An invocation pending for 3 s: the same.
        let pending = Fake::start(Behaves {
            slow_invocations: Some(Duration::from_secs(3)),
            ..Behaves::default()
        });
        let asked = Instant::now();
        let e = invoke(pending.addr, "/camera/start_streaming", json!({}), short).unwrap_err();
        assert!(e.contains("still pending after 1.0 s"), "{e}");
        assert!(
            asked.elapsed() < Duration::from_millis(2_500),
            "{:?}",
            asked.elapsed()
        );
        assert!(invoke(pending.addr, "/camera/start_streaming", json!({}), LIMITS).is_ok());
    }

    #[test]
    fn the_soaks_server_hands_freed_blocks_back() {
        let server = server_command(Path::new("/r"), Path::new("/s.toml"), Path::new("/d"));
        assert_eq!(server.get_program(), "/r/target/release/tetera-server");
        let args: Vec<_> = server.get_args().collect();
        assert_eq!(args, ["--config", "/s.toml", "--data-root", "/d"]);
        let envs: Vec<_> = server.get_envs().collect();
        assert_eq!(
            envs,
            [(
                std::ffi::OsStr::new("MALLOC_MMAP_THRESHOLD_"),
                Some(std::ffi::OsStr::new("1048576"))
            )]
        );
    }

    #[test]
    fn a_soak_whose_exposure_isnt_taken_stops_at_its_start() {
        let fake = Fake::start(Behaves {
            exposure_refused: true,
            ..Behaves::default()
        });
        let (dir, mut server) = (scratch("exposure"), sleeper());
        let e = soaked(&dir, fake.addr, &mut server, &|_| [None; SERIES]).unwrap_err();
        assert!(e.contains("the camera's exposure is 20.0, not 5 ms"), "{e}");
        assert!(
            fake.posted("/calibration/dark").is_empty(),
            "nothing after it"
        );
        let _ = server.kill();
        let _ = server.wait();
    }

    #[test]
    fn a_server_that_never_serves_is_given_up() {
        let nobody = SocketAddr::from(([127, 0, 0, 1], free_port().unwrap()));
        let mut server = Command::new("sleep").arg("4").spawn().unwrap();
        let opts = Options {
            limits: Limits {
                ready: Duration::from_secs(1),
                ..LIMITS
            },
            ..quick()
        };
        let asked = Instant::now();
        let watch = Watch {
            look: &|_| [None; SERIES],
            workers: &|_| Vec::new(),
        };
        let e = soak(&scratch("never"), &opts, nobody, &mut server, &watch).unwrap_err();
        assert!(e.contains("wasn't serving within 1.0 s"), "{e}");
        assert!(
            asked.elapsed() < Duration::from_secs(3),
            "{:?}",
            asked.elapsed()
        );
        stop(&mut server, Duration::from_secs(5));
    }

    #[test]
    fn a_server_is_stopped_gracefully_or_killed_after_its_grace() {
        let mut polite = sleeper();
        stop(&mut polite, Duration::from_secs(5));
        assert_eq!(signal(&mut polite), Some(15), "SIGTERM was enough");
        let mut deaf = Command::new("sh")
            .args(["-c", "trap '' TERM; exec sleep 60"])
            .spawn()
            .unwrap();
        // Let the shell set its trap before it is asked.
        std::thread::sleep(Duration::from_millis(200));
        let asked = Instant::now();
        stop(&mut deaf, Duration::from_millis(400));
        assert!(asked.elapsed() >= Duration::from_millis(400));
        assert_eq!(signal(&mut deaf), Some(9), "killed after its grace");
    }

    #[test]
    fn a_free_port_is_free_and_the_gpus_memory_is_read() {
        let port = free_port().unwrap();
        assert!(port > 0);
        // Free as it is given: another server on port 0 may take one before it is bound again,
        // as the gates' do, so one of five will do.
        let bound = (0..5).any(|_| {
            let port = free_port().unwrap();
            std::net::TcpListener::bind(("127.0.0.1", port)).is_ok()
        });
        assert!(bound, "none of five free ports could be bound");
        assert_eq!(own_vram("123, 456\n789, 1000\n", 789), Some(1_000.0));
        assert_eq!(own_vram("123, 456\n", 789), None);
        assert_eq!(own_vram("", 1), None);
        assert_eq!(first_number("2104\n3000\n"), Some(2_104.0));
        assert_eq!(first_number("No devices"), None);
    }

    #[test]
    fn the_streams_markers_are_tallied_across_reads_once_each() {
        let marker = b"image/jpeg";
        let mut tail = Vec::new();
        assert_eq!(tally(&mut tail, b"--f\r\nContent-Type: ima", marker), 0);
        assert_eq!(
            tally(&mut tail, b"ge/jpeg\r\n\r\nJPEG", marker),
            1,
            "split across two reads"
        );
        // One that ends a read exactly isn't counted again by the next.
        assert_eq!(
            tally(&mut tail, b"--f\r\nContent-Type: image/jpeg", marker),
            1
        );
        assert_eq!(tally(&mut tail, b"\r\n\r\nJPEG", marker), 0);
        assert!(tail.len() < marker.len());
        assert_eq!(count(b"", b""), 0);
    }

    #[test]
    fn the_status_counts_each_subsystem_at_fault_with_its_first_reasons() {
        let load = Load::default();
        let at = |camera: &str, stage: &str| {
            json!({ "level": "fault", "subsystems": [
                { "name": "camera", "level": camera, "reasons": ["streaming, but no frame", "held"] },
                { "name": "stage", "level": stage, "reasons": ["in alarm"] },
            ] })
        };
        assert_eq!(
            faults_in(&at("fault", "ok")),
            [(
                "camera".to_string(),
                "streaming, but no frame; held".to_string()
            )]
        );
        assert!(faults_in(&json!({ "level": "ok" })).is_empty());
        assert_eq!(
            load.said_status(),
            "- **The status:** read 0 times, never at Fault."
        );
        load.read_status(&at("ok", "degraded"));
        load.read_status(&at("fault", "ok"));
        load.read_status(&at("fault", "fault"));
        let said = load.said_status();
        assert_eq!(
            said,
            "- **The status read a Fault,** of 3 reads: camera 2 times, first \"streaming, but no frame; held\"; stage once, first \"in alarm\"."
        );
    }
}
