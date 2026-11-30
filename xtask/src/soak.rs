//! `cargo xtask soak` (P1.21): the virtual instrument under load, for an hour or as long as
//! asked, watched for anything that grows.
//!
//! - **The server** is the release build of `tetera-server`, with CUDA, on a data root and a
//!   port of its own, its power actions dry runs.
//! - **The load:** a master dark first; then a preview client reading the MJPEG stream
//!   throughout, and a loop of a capture, a batch over it, and a z-scan, each a job, their
//!   datasets then deleted.
//! - **The watch,** every `every`: the server's memory (`VmRSS`), its threads and open
//!   handles, the GPU's memory in use, and the disk the data and scratch roots take.
//! - **The verdict:** after a warm-up, a sixth of the run and at least a minute, each series'
//!   trend is the Theil–Sen slope, the median of the slopes between every two samples (Theil
//!   1950; Sen 1968), which a sawtooth or a few spikes don't move as they move a least-squares
//!   line. A series grows when its slope is past its limit an hour, and the lower end of the
//!   slope's 95 % confidence interval, from the ranks of the slopes (Sen 1968; Gilbert 1987,
//!   ch. 16), is above zero: a short run's swings, a cycle's frames held and let go, aren't
//!   growth. Growth fails the soak; so does the server stopping, a cycle failing, or the
//!   preview getting nothing.
//!
//! `--leak` builds the server with its `soak-leak` feature, which leaks a mebibyte a second on
//! purpose: the soak must fail on its memory.

use crate::exec::{self, human, run_logged};
use serde_json::{Value, json};
use std::fmt::Write as _;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// What a soak runs.
#[derive(Debug, Clone, PartialEq)]
pub struct Options {
    /// How long.
    pub duration: Duration,
    /// How often the server is sampled.
    pub every: Duration,
    /// Whether the server leaks on purpose.
    pub leak: bool,
}

impl Default for Options {
    /// An hour, sampled every 10 s, without a leak.
    fn default() -> Self {
        Self {
            duration: Duration::from_secs(3_600),
            every: Duration::from_secs(10),
            leak: false,
        }
    }
}

/// Reads `--hours`, `--minutes`, `--every` (seconds) and `--leak`.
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

/// The series, and their limits.
pub const WATCHED: [Watched; 5] = [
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
];

/// One look at the server: seconds since the soak began, then each [`WATCHED`] series'
/// value, or none if it couldn't be read.
#[derive(Debug, Clone, PartialEq)]
pub struct Sample {
    /// Seconds since the soak began.
    pub t: f64,
    /// Each series' value, in [`WATCHED`]'s order.
    pub values: [Option<f64>; 5],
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

/// The samples after the warm-up: a sixth of `duration`, and at least a minute.
pub fn warmed(duration: Duration) -> f64 {
    (duration.as_secs_f64() / 6.0).max(60.0)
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
    /// Times it connected again.
    pub reconnects: AtomicU64,
    /// The first failure, said.
    pub first_failure: std::sync::Mutex<Option<String>>,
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
        if opts.leak {
            ", the server leaking on purpose (`--leak`)"
        } else {
            ""
        }
    );
    let _ = writeln!(
        s,
        "- **The load:** {} cycles of a capture, a batch and a z-scan, {} failed; the preview client got {} frames, and connected again {} times.",
        load.cycles.load(Ordering::Relaxed),
        load.failed.load(Ordering::Relaxed),
        load.frames.load(Ordering::Relaxed),
        load.reconnects.load(Ordering::Relaxed)
    );
    if let Some(first) = load.first_failure.lock().ok().and_then(|f| f.clone()) {
        let _ = writeln!(s, "- **The first failure:** {first}");
    }
    if let Some(why) = stopped {
        let _ = writeln!(s, "- **The server stopped:** {why}");
    }
    let _ = writeln!(
        s,
        "- **The warm-up:** the first {}, not judged.\n",
        human(Duration::from_secs_f64(warmed(opts.duration)))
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
    // The server, built for release with CUDA, and the leak if asked.
    let mut build = Command::new("cargo");
    build
        .current_dir(root)
        .args(["build", "--locked", "--release", "-p", "tetera-server"]);
    if opts.leak {
        build.args(["--features", "soak-leak"]);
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
    std::fs::write(
        &config,
        format!(
            "[server]\nport = {port}\n[objectives]\ncatalogue = {:?}\n[power]\ndry_run = true\n",
            root.join("configs/objectives.toml").display().to_string()
        ),
    )
    .map_err(|e| e.to_string())?;
    let log = std::fs::File::create(dir.join("server.log")).map_err(|e| e.to_string())?;
    let mut server = Command::new(root.join("target/release/tetera-server"))
        .args(["--config", &config.display().to_string()])
        .args(["--data-root", &data.display().to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::from(log.try_clone().map_err(|e| e.to_string())?))
        .stderr(Stdio::from(log))
        .spawn()
        .map_err(|e| format!("the server won't start: {e}"))?;
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let outcome = soak(&dir, opts, addr, &mut server);
    stop(&mut server);
    let passed = outcome?;
    println!(
        "\nsoak: {}; {}",
        if passed { "pass" } else { "FAIL" },
        dir.join("summary.md").display()
    );
    Ok(passed)
}

/// The soak itself, the server at `addr` started.
fn soak(dir: &Path, opts: &Options, addr: SocketAddr, server: &mut Child) -> Result<bool, String> {
    let ready = Instant::now();
    while get(addr, "/system/version").is_err() {
        if ready.elapsed() > Duration::from_secs(180) {
            return Err("the server wasn't serving within 3 min".into());
        }
        if let Ok(Some(status)) = server.try_wait() {
            return Err(format!("the server stopped at its start: {status}"));
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    invoke(addr, "/camera/start_streaming", json!({}))?;
    let _ = invoke(addr, "/datasets/create_project", json!({ "name": "soak" }));
    // A master dark, as the batch's recipe takes one, and the soak's data root has none.
    job(addr, "/calibration/dark", json!({ "frames": 4 }))
        .map_err(|e| format!("the master dark: {e}"))?;
    let pid = server.id();
    let load = Arc::new(Load::default());
    let halt = Arc::new(AtomicBool::new(false));
    let preview = {
        let (load, halt) = (load.clone(), halt.clone());
        std::thread::spawn(move || watch_preview(addr, &load, &halt))
    };
    let work = {
        let (load, halt) = (load.clone(), halt.clone());
        std::thread::spawn(move || cycles(addr, &load, &halt))
    };
    let began = Instant::now();
    let mut samples = Vec::new();
    let mut csv = String::from("t_s,memory_mib,vram_mib,handles,threads,disk_mib\n");
    let mut stopped = None;
    let roots = [dir.join("data")];
    loop {
        let t = began.elapsed().as_secs_f64();
        let sample = Sample {
            t,
            values: look(pid, &roots),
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
    let _ = work.join();
    let _ = preview.join();
    let from = warmed(opts.duration);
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
    let page = render(
        opts,
        began.elapsed(),
        &load,
        stopped.as_deref(),
        &samples,
        &trends,
    );
    std::fs::write(dir.join("summary.md"), &page).map_err(|e| e.to_string())?;
    print!("\n{page}");
    Ok(stopped.is_none()
        && trends.iter().all(|(_, t)| t.passes())
        && load.failed.load(Ordering::Relaxed) == 0
        && load.cycles.load(Ordering::Relaxed) > 0
        && load.frames.load(Ordering::Relaxed) > 0)
}

/// Stops the server: SIGTERM, then a kill after 30 s.
fn stop(server: &mut Child) {
    let _ = Command::new("kill")
        .args(["-TERM", &server.id().to_string()])
        .status();
    let asked = Instant::now();
    while asked.elapsed() < Duration::from_secs(30) {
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

/// The server's memory, VRAM, handles, threads and disk, now.
fn look(pid: u32, roots: &[PathBuf]) -> [Option<f64>; 5] {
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
    let own = apps.lines().find_map(|l| {
        let (p, mib) = l.split_once(',')?;
        (p.trim() == pid.to_string()).then(|| mib.trim().parse().ok())?
    });
    own.or_else(|| {
        exec::output(
            "nvidia-smi",
            &["--query-gpu=memory.used", "--format=csv,noheader,nounits"],
            None,
        )?
        .lines()
        .next()?
        .trim()
        .parse()
        .ok()
    })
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

/// Reads the preview's MJPEG stream until `halt`, counting its JPEGs, connecting again when
/// it ends or stalls.
fn watch_preview(addr: SocketAddr, load: &Load, halt: &AtomicBool) {
    let marker = b"image/jpeg";
    while !halt.load(Ordering::Relaxed) {
        let Ok(mut s) = TcpStream::connect(addr) else {
            std::thread::sleep(Duration::from_secs(1));
            continue;
        };
        let _ = s.set_read_timeout(Some(Duration::from_secs(10)));
        let asked = write!(
            s,
            "GET /api/v1/preview/mjpeg?width=960&height=640 HTTP/1.1\r\nHost: {addr}\r\n\r\n"
        );
        let mut buf = vec![0u8; 1 << 16];
        let mut tail: Vec<u8> = Vec::new();
        while asked.is_ok() && !halt.load(Ordering::Relaxed) {
            match s.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    // A part's header may straddle two reads: look in the last few bytes too.
                    tail.extend_from_slice(&buf[..n]);
                    load.frames
                        .fetch_add(count(&tail, marker) as u64, Ordering::Relaxed);
                    let keep = tail.len().saturating_sub(marker.len() - 1);
                    tail.drain(..keep);
                }
            }
        }
        if !halt.load(Ordering::Relaxed) {
            load.reconnects.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// How many times `needle` is in `hay`, not overlapping.
pub fn count(hay: &[u8], needle: &[u8]) -> usize {
    let mut n = 0;
    let mut at = 0;
    while at + needle.len() <= hay.len() {
        if &hay[at..at + needle.len()] == needle {
            n += 1;
            at += needle.len();
        } else {
            at += 1;
        }
    }
    n
}

/// Capture, batch and scan, then delete what they made, until `halt`.
fn cycles(addr: SocketAddr, load: &Load, halt: &AtomicBool) {
    let mut n = 0u64;
    while !halt.load(Ordering::Relaxed) {
        n += 1;
        match cycle(addr, n) {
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

fn cycle(addr: SocketAddr, n: u64) -> Result<(), String> {
    let mut made = Vec::new();
    let done = work(addr, n, &mut made);
    // What it made, deleted whether it finished or not, so a failure leaves nothing to grow.
    let deleted = made
        .iter()
        .try_for_each(|id| invoke(addr, "/datasets/delete", json!({ "id": id })).map(drop));
    done.and(deleted)
}

/// A cycle's work, each dataset it makes put in `made`.
fn work(addr: SocketAddr, n: u64, made: &mut Vec<String>) -> Result<(), String> {
    let captured = job(
        addr,
        "/capture/capture",
        json!({ "project": "soak", "name": format!("capture {n}"), "kind": { "kind": "single" } }),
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
    )?;
    let scanned = job(
        addr,
        "/scan/scan",
        json!({
            "project": "soak",
            "name": format!("scan {n}"),
            "pattern": { "kind": "z_around", "planes": 3, "step": 1.0 },
        }),
    )?;
    made.extend(scanned["dataset"]["id"].as_str().map(String::from));
    Ok(())
}

/// Invokes `path` with `body` and follows the job it answers with to its end: its result.
fn job(addr: SocketAddr, path: &str, body: Value) -> Result<Value, String> {
    let queued = invoke(addr, path, body)?;
    let id = queued["id"]
        .as_str()
        .ok_or(format!("{path} answered with no job: {queued}"))?
        .to_string();
    let asked = Instant::now();
    loop {
        let now = invoke(addr, "/jobs/get", json!({ "id": id }))?;
        match now["state"].as_str() {
            Some("succeeded") => return Ok(now["result"].clone()),
            Some("failed" | "cancelled") => {
                return Err(format!(
                    "{path}: the job ended {}: {}",
                    now["state"], now["error"]
                ));
            }
            _ if asked.elapsed() > Duration::from_secs(600) => {
                return Err(format!("{path}: the job didn't end within 10 min"));
            }
            _ => std::thread::sleep(Duration::from_millis(200)),
        }
    }
}

/// Invokes `path` with `body`, and follows the invocation to its end: its output.
fn invoke(addr: SocketAddr, path: &str, body: Value) -> Result<Value, String> {
    let started = http(addr, "POST", path, Some(&body))?;
    let href = started["href"]
        .as_str()
        .ok_or(format!("{path}: {started}"))?
        .replace(&format!("http://{addr}"), "");
    let asked = Instant::now();
    loop {
        let now = http(addr, "GET", &href, None)?;
        match now["status"].as_str() {
            Some("completed") => return Ok(now["output"].clone()),
            Some("pending" | "running") if asked.elapsed() < Duration::from_secs(120) => {
                std::thread::sleep(Duration::from_millis(50));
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
    let mut s =
        TcpStream::connect_timeout(&addr, Duration::from_secs(10)).map_err(|e| e.to_string())?;
    s.set_read_timeout(Some(Duration::from_secs(60)))
        .map_err(|e| e.to_string())?;
    let body = body.map(Value::to_string).unwrap_or_default();
    write!(
        s,
        "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
        body.len()
    )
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
        let [memory, _, handles, threads, disk] =
            look(std::process::id(), std::slice::from_ref(&dir));
        let memory = memory.unwrap();
        assert!((1.0..100_000.0).contains(&memory), "{memory} MiB");
        assert!(handles.unwrap() >= 3.0 && threads.unwrap() >= 1.0);
        assert_eq!(disk, Some(4.0));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn growth_is_found_and_what_doesnt_grow_isnt() {
        let hour = 3_600.0;
        // An hour every 10 s: 360 samples, the first 10 min the warm-up.
        let from = warmed(Duration::from_secs(3_600));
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
        let from = warmed(Duration::from_secs(180));
        assert!(
            trend(&three, from, 64.0).passes(),
            "{:?}",
            trend(&three, from, 64.0)
        );
        // The same swings with `--leak`'s mebibyte a second, over 5 min: growth.
        let leaking = series(61, 5.0, |t| swings(t) + t);
        let from = warmed(Duration::from_secs(300));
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
        let from = warmed(Duration::from_secs(300));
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
        assert_eq!((o.duration.as_secs(), o.leak), (300, true));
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
                ],
            },
            Sample {
                t: 300.0,
                values: [Some(1_300.0), None, Some(40.0), Some(30.0), Some(1.0)],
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
    }
}
