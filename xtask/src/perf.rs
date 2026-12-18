//! `cargo xtask perf` (P1.21; the extension paths, P2.08b; Milestone 3's, P3.10; the app's,
//! P4.12b): Tetera against its budgets, plan §6.15.
//!
//! It runs the budget examples in release builds, with CUDA, each printing what it measured as
//! `perf: <key> <value> <unit>` lines; then the app's part, the release server serving the app's
//! build, measured from a browser by `npm run budgets` and `npm run latency`, which print the same
//! lines; reads the lines; judges each budget met, missed, or missed and explained; and writes
//! the milestone's [`BASELINE`], with the machine it ran on. It passes when every budget is met or
//! explained. `--app` runs the app's part alone, and writes no baseline.

use crate::app::{self, Cmd, Mode};
use crate::exec::{self, human, run_logged};
use crate::web;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;
use std::process::Command;

/// Which way a measurement is better.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Better {
    /// A time: at most the limit.
    Lower,
    /// A rate: at least the limit.
    Higher,
}

/// A budget of plan §6.15.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Budget {
    /// The `perf:` line's key that measures it.
    pub key: &'static str,
    /// What it is, as §6.15 says.
    pub what: &'static str,
    /// The budget.
    pub limit: f64,
    /// Its unit, as the line gives it.
    pub unit: &'static str,
    /// Which way is better.
    pub better: Better,
    /// Why a miss is accepted, when one is.
    pub explained: Option<&'static str>,
}

const fn budget(
    key: &'static str,
    what: &'static str,
    limit: f64,
    unit: &'static str,
    better: Better,
) -> Budget {
    Budget {
        key,
        what,
        limit,
        unit,
        better,
        explained: None,
    }
}

/// Plan §6.15's budgets, and the keys that measure them.
pub const BUDGETS: &[Budget] = &[
    Budget {
        explained: Some(
            "the RTX A2000 is slower than the RTX 3070 Ti, where P1.12c measured 40 ms or less; the camera still keeps its 14.49 fps, none dropped, as a frame has 69 ms. M5 tunes the budget, or the renderer",
        ),
        ..budget(
            "camera.gpu.mode0.8bit",
            "Virtual camera, full frame, GPU, still",
            40.0,
            "ms",
            Better::Lower,
        )
    },
    Budget {
        explained: Some(
            "at 1 mm/s at 20× each frame makes the tiles newly in view, about 150 (P1.12c), which took 74 ms on the RTX 3070 Ti and take longer on the RTX A2000, which then drops frames; at 100 µm/s a frame is within it, and at 250 µm/s the camera keeps its rate. Making tiles ahead of the jog is M5's",
        ),
        ..budget(
            "camera.gpu.jogging",
            "Virtual camera, full frame, GPU, jogging at 1 mm/s at 20×",
            40.0,
            "ms",
            Better::Lower,
        )
    },
    budget(
        "camera.cpu.mode0.8bit",
        "Virtual camera, CPU fallback, its 912 × 608 sensor",
        400.0,
        "ms",
        Better::Lower,
    ),
    budget(
        "isp.full.fused",
        "Fused ISP, 20 MP to a 1920 × 1280 preview, GPU",
        10.0,
        "ms",
        Better::Lower,
    ),
    budget(
        "jpeg.1920x1280.q80",
        "JPEG, 1920 × 1280, quality 80",
        10.0,
        "ms",
        Better::Lower,
    ),
    budget(
        "preview.quick.p95",
        "Preview, exposure end to its receipt, localhost, 95th percentile",
        100.0,
        "ms",
        Better::Lower,
    ),
    // The camera's 14.49 fps, within 2 % for the clocks' sampling.
    budget(
        "live.gpu.mode0.8bit",
        "Live view rate, full resolution, 8 bits: the camera's 14.49 fps",
        14.2,
        "fps",
        Better::Higher,
    ),
    budget(
        "live.gpu.mode1.8bit",
        "Live view rate, binned 2 × 2, 8 bits",
        30.0,
        "fps",
        Better::Higher,
    ),
    budget(
        "recorder.sustained",
        "Recorder, sustained to scratch: every frame of the camera's 289 MB/s kept",
        289.0,
        "MB/s",
        Better::Higher,
    ),
    budget(
        "autofocus.10x.median",
        "Autofocus at 10×, simulated, the median of 10",
        5.0,
        "s",
        Better::Lower,
    ),
    // The extension paths (P2.08b).
    budget(
        "rust.cpu.call",
        "A Rust node, its call alone, CPU",
        0.1,
        "ms",
        Better::Lower,
    ),
    budget(
        "rust.cpu.full",
        "A Rust node beyond its work, a full frame in 8 bits, CPU",
        20.0,
        "ms",
        Better::Lower,
    ),
    budget(
        "rust.gpu.call",
        "A Rust node, its call alone, GPU",
        0.5,
        "ms",
        Better::Lower,
    ),
    budget(
        "python.crossing.1920x1280",
        "To Python and back, 1920 × 1280 in 8 bits",
        3.0,
        "ms",
        Better::Lower,
    ),
    budget(
        "python.crossing.full",
        "To Python and back, a full frame in 8 bits",
        20.0,
        "ms",
        Better::Lower,
    ),
    budget(
        "live.mixed",
        "Live view through a Rust and a Python node, 1920 × 1280, binned 2 × 2",
        20.0,
        "fps",
        Better::Higher,
    ),
    // Milestone 3's paths (P3.10).
    budget(
        "stitch.tiles",
        "Stitching tiles of 5,472 × 3,648, each read through `raw-to-colour`: a 10 × 10 scan in 5.6 min",
        0.30,
        "tiles/s",
        Better::Higher,
    ),
    budget(
        "zoom.cold.median",
        "A deep-zoom tile the first time, the median",
        10.0,
        "ms",
        Better::Lower,
    ),
    budget(
        "zoom.kept.median",
        "A deep-zoom tile kept, the median",
        1.0,
        "ms",
        Better::Lower,
    ),
    budget(
        "depth.gpu.all",
        "Depth from focus, 21 full frames, GPU, from reading to keeping",
        15.0,
        "s",
        Better::Lower,
    ),
    budget(
        "depth.cpu.all",
        "Depth from focus, 21 full frames, CPU, from reading to keeping",
        30.0,
        "s",
        Better::Lower,
    ),
    budget(
        "nuclei.20x",
        "Nuclei found in a full frame at 20×, a batch through `raw-to-colour`",
        20.0,
        "s",
        Better::Lower,
    ),
    budget(
        "volume.brick.512",
        "A brick of 512³ colour voxels, the round trip",
        1_000.0,
        "ms",
        Better::Lower,
    ),
    // The app's (P4.12b, Q94), measured from a browser against the release server.
    Budget {
        explained: Some(
            "Vue's runtime with Vue Router, vue-i18n with its message compiler, as the strings are plain objects compiled as the app runs, and the shell's Reka UI and Floating UI: 128 kB. Precompiled strings would leave the compiler out, through a build plugin, a dependency the owner hasn't seen (P4.12b's notes)",
        ),
        ..budget(
            "app.entry.gzip",
            "The app: what the page loads first, gzipped",
            100.0,
            "kB",
            Better::Lower,
        )
    },
    budget(
        "app.chunk.largest.gzip",
        "The app: its largest chunk, gzipped",
        300.0,
        "kB",
        Better::Lower,
    ),
    budget(
        "app.total.gzip",
        "The app: the whole of it, gzipped",
        1_200.0,
        "kB",
        Better::Lower,
    ),
    budget(
        "app.control.first_frame",
        "The app: the first frame after opening the Control tab, the median of 5",
        2_000.0,
        "ms",
        Better::Lower,
    ),
    budget(
        "app.deepzoom.cold",
        "The app: a frame not seen before in deep zoom, sharp, the median of 20",
        150.0,
        "ms",
        Better::Lower,
    ),
    budget(
        "app.live.share",
        "The app: the live view's rate, the share of the camera's frames it draws",
        95.0,
        "%",
        Better::Higher,
    ),
    Budget {
        explained: Some(
            "after a capture the server's exposure to acknowledgement rises from about 42 ms to 65, the camera's settings as they were, and two frames unacknowledged carry about 43 a second of the camera's 53; its cause is followed in a task of its own (P4.12b's notes)",
        ),
        ..budget(
            "app.live.share.after_capture",
            "The app: the live view's rate after a burst of 20 is captured",
            95.0,
            "%",
            Better::Higher,
        )
    },
    budget(
        "app.exposure_to_paint.p95",
        "The app: exposure end to the page's paint, the 95th percentile",
        100.0,
        "ms",
        Better::Lower,
    ),
];

/// Whether `budget` is the app's, measured by its part.
pub fn is_apps(budget: &Budget) -> bool {
    budget.key.starts_with("app.")
}

/// The baseline this milestone writes: an earlier one's stays as it was.
pub const BASELINE: &str = "docs/performance/m4-baseline.md";

/// An example that measures budgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Run {
    /// Its package.
    pub package: &'static str,
    /// Its name.
    pub example: &'static str,
    /// Its arguments.
    pub args: &'static [&'static str],
}

/// The examples, each in release with its package's `cuda` feature.
pub const RUNS: &[Run] = &[
    Run {
        package: "tetera-sim",
        example: "virtual-camera",
        args: &[],
    },
    Run {
        package: "tetera-sim",
        example: "virtual-camera",
        args: &["--cpu"],
    },
    Run {
        package: "tetera-imaging",
        example: "isp",
        args: &[],
    },
    Run {
        package: "tetera-imaging",
        example: "demosaic",
        args: &[],
    },
    Run {
        package: "tetera-api",
        example: "preview-stream",
        args: &[],
    },
    Run {
        package: "tetera-acquire",
        example: "recorder",
        args: &[],
    },
    Run {
        package: "tetera-api",
        example: "autofocus",
        args: &["--perf"],
    },
    Run {
        package: "tetera-api",
        example: "ext-nodes",
        args: &["--perf"],
    },
    Run {
        package: "tetera-api",
        example: "mixed-recipe",
        args: &[],
    },
    Run {
        package: "tetera-api",
        example: "stitch",
        args: &[],
    },
    Run {
        package: "tetera-api",
        example: "deep-zoom",
        args: &[],
    },
    Run {
        package: "tetera-api",
        example: "depth",
        args: &["--gpu"],
    },
    Run {
        package: "tetera-api",
        example: "nuclei",
        args: &[],
    },
    Run {
        package: "tetera-api",
        example: "volume-routes",
        args: &[],
    },
];

/// A measurement: its value and unit.
#[derive(Debug, Clone, PartialEq)]
pub struct Measured {
    /// The value.
    pub value: f64,
    /// Its unit.
    pub unit: String,
}

/// The `perf:` lines in `text`, by key; a later line for a key replaces an earlier one, and
/// a line that isn't one is passed over.
pub fn parse(text: &str) -> BTreeMap<String, Measured> {
    let mut found = BTreeMap::new();
    for line in text.lines() {
        let Some(rest) = line.trim().strip_prefix("perf:") else {
            continue;
        };
        let parts: Vec<&str> = rest.split_whitespace().collect();
        if let [key, value, unit] = parts[..]
            && let Ok(value) = value.parse::<f64>()
            && value.is_finite()
        {
            found.insert(
                key.to_string(),
                Measured {
                    value,
                    unit: unit.to_string(),
                },
            );
        }
    }
    found
}

/// A budget judged.
#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    /// Within it.
    Met,
    /// Outside it.
    Missed,
    /// Outside it, and why that is accepted.
    Explained(&'static str),
    /// Not measured, and why.
    Unmeasured(String),
}

impl Verdict {
    /// Whether it lets the task pass.
    pub fn passes(&self) -> bool {
        matches!(self, Self::Met | Self::Explained(_))
    }
}

/// `budget` judged by `measured`, a value on its limit within it.
pub fn judge(budget: &Budget, measured: Option<&Measured>) -> Verdict {
    let Some(m) = measured else {
        return Verdict::Unmeasured(format!("no `perf: {}` line", budget.key));
    };
    if m.unit != budget.unit {
        return Verdict::Unmeasured(format!("measured in {}, not {}", m.unit, budget.unit));
    }
    let within = match budget.better {
        Better::Lower => m.value <= budget.limit,
        Better::Higher => m.value >= budget.limit,
    };
    match (within, budget.explained) {
        (true, _) => Verdict::Met,
        (false, Some(why)) => Verdict::Explained(why),
        (false, None) => Verdict::Missed,
    }
}

/// The machine a baseline was measured on.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Machine {
    /// The commit measured.
    pub commit: String,
    /// The day, UTC.
    pub date: String,
    /// The CPU, and how many WSL has.
    pub cpu: String,
    /// WSL's memory.
    pub memory: String,
    /// The GPU, its driver and memory.
    pub gpu: String,
    /// The kernel.
    pub kernel: String,
}

impl Machine {
    /// This machine, now.
    pub fn here(root: &Path) -> Self {
        let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
        let cpuinfo = read("/proc/cpuinfo");
        let model = cpuinfo
            .lines()
            .find_map(|l| l.strip_prefix("model name"))
            .and_then(|l| l.split_once(':'))
            .map_or("unknown", |(_, m)| m.trim())
            .to_string();
        let cpus = cpuinfo
            .lines()
            .filter(|l| l.starts_with("processor"))
            .count();
        let memory = crate::doctor::meminfo_total_kb(&read("/proc/meminfo"))
            .map_or("unknown".into(), |kb| {
                format!("{:.1} GiB", kb as f64 / 1_048_576.0)
            });
        let gpu = exec::output(
            "nvidia-smi",
            &[
                "--query-gpu=name,driver_version,memory.total",
                "--format=csv,noheader",
            ],
            None,
        )
        .map_or("none".into(), |g| gpu_line(&g));
        Self {
            commit: exec::output("git", &["rev-parse", "--short", "HEAD"], Some(root))
                .unwrap_or_default(),
            date: exec::output("date", &["-u", "+%Y-%m-%d"], None).unwrap_or_default(),
            cpu: format!("{model}, {cpus} CPUs in WSL"),
            memory,
            gpu,
            kernel: exec::output("uname", &["-r"], None).unwrap_or_default(),
        }
    }
}

/// `nvidia-smi`'s name, driver and memory as the baseline shows them.
pub fn gpu_line(csv: &str) -> String {
    match csv.trim().split(", ").collect::<Vec<_>>()[..] {
        [name, driver, memory] => format!("{name}, driver {driver}, {memory}"),
        _ => csv.trim().to_string(),
    }
}

/// The baseline, as Markdown: the machine, each budget and its verdict, and every line read.
pub fn render(
    machine: &Machine,
    results: &[(Budget, Option<Measured>, Verdict)],
    all: &BTreeMap<String, Measured>,
) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "# Milestone 4's performance baseline\n");
    let _ = writeln!(
        s,
        "Plan §6.15's budgets, measured by `cargo xtask perf` (P4.12b): each budget example in release, with CUDA, and the app's against the release server in Chromium. Written by the task; run it again to measure again.\n"
    );
    let _ = writeln!(s, "| Measured on | |\n|---|---|");
    for (k, v) in [
        ("Commit", &machine.commit),
        ("Day", &machine.date),
        ("CPU", &machine.cpu),
        ("Memory", &machine.memory),
        ("GPU", &machine.gpu),
        ("Kernel", &machine.kernel),
    ] {
        let _ = writeln!(s, "| {k} | {v} |");
    }
    let _ = writeln!(s, "\n## The budgets\n");
    let _ = writeln!(s, "| What | Budget | Measured | |\n|---|---|---|---|");
    for (b, m, v) in results {
        let sign = match b.better {
            Better::Lower => "≤",
            Better::Higher => "≥",
        };
        let measured = m.as_ref().map_or("—".to_string(), |m| {
            format!("{} {}", number(m.value), m.unit)
        });
        let verdict = match v {
            Verdict::Met => "met".to_string(),
            Verdict::Missed => "**missed**".to_string(),
            Verdict::Explained(why) => format!("missed: {why}"),
            Verdict::Unmeasured(why) => format!("**not measured:** {why}"),
        };
        let _ = writeln!(
            s,
            "| {} | {sign} {} {} | {measured} | {verdict} |",
            b.what,
            number(b.limit),
            b.unit
        );
    }
    let _ = writeln!(s, "\n## Every measurement\n");
    let _ = writeln!(
        s,
        "Each `perf:` line the examples printed, the budgets' among them.\n"
    );
    let _ = writeln!(s, "| Key | Measured |\n|---|---|");
    for (k, m) in all {
        let _ = writeln!(s, "| `{k}` | {} {} |", number(m.value), m.unit);
    }
    let _ = writeln!(s, "\n## The examples\n");
    for r in RUNS {
        let _ = writeln!(
            s,
            "- `cargo run --release -p {} --features cuda --example {}{}`",
            r.package,
            r.example,
            if r.args.is_empty() {
                String::new()
            } else {
                format!(" -- {}", r.args.join(" "))
            }
        );
    }
    s
}

/// A number as the baseline shows it: three figures, at least.
fn number(v: f64) -> String {
    if v >= 100.0 {
        format!("{v:.0}")
    } else if v >= 10.0 {
        format!("{v:.1}")
    } else if v >= 0.1 || v <= 0.0 {
        format!("{v:.2}")
    } else {
        format!("{v:.4}")
    }
}

/// What `cargo xtask perf` was asked: whether the app's part alone.
pub fn parse_args(args: &[String]) -> Result<bool, String> {
    match args {
        [] => Ok(false),
        [one] if one == "--app" => Ok(true),
        _ => Err(format!(
            "usage: cargo xtask perf [--app], not {}",
            args.join(" ")
        )),
    }
}

/// The app's part's configuration: `shipped`, the instrument's as `cargo xtask app` runs it, the
/// simulator and all, but on port 0, its data in `dir`, the objectives' catalogue found from
/// anywhere in the workspace at `root`, and power as dry runs. Each of the four must be there to
/// change, or a change to the shipped file would go unseen.
pub fn app_config(shipped: &str, root: &Path, dir: &Path) -> Result<String, String> {
    let catalogue = root.join("configs/objectives.toml").display().to_string();
    let data = dir.join("data").display().to_string();
    let mut wanted = [
        ("server", "port", "0".to_string(), false),
        ("data", "root", format!("{data:?}"), false),
        ("objectives", "catalogue", format!("{catalogue:?}"), false),
        ("power", "dry_run", "true".to_string(), false),
    ];
    let mut section = "";
    let mut out = String::new();
    for line in shipped.lines() {
        let trimmed = line.trim();
        if let Some(name) = trimmed.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            section = name;
        }
        let key = trimmed.split_once('=').map(|(key, _)| key.trim());
        match wanted
            .iter_mut()
            .find(|(s, k, ..)| *s == section && Some(*k) == key)
        {
            Some((_, key, value, done)) => {
                out.push_str(&format!("{key} = {value}\n"));
                *done = true;
            }
            None => {
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    match wanted.iter().find(|(.., done)| !done) {
        Some((section, key, ..)) => {
            Err(format!("the shipped configuration has no {section}.{key}"))
        }
        None => Ok(out),
    }
}

/// The app's measures against the server at `address`, in the workspace at `root`: the latency's
/// over 200 frames, and the budgets' script. Each is run against a server just started: the
/// latency compares the page's clock with the server's mapping to UTC, which WSL's clock steps
/// move as the minutes pass (R11), and refuses a verdict when they disagree; and after the
/// latency's session the budgets' preview was slower, as after a capture (P4.12b's notes).
pub fn app_measures(root: &Path, address: &str) -> Vec<Cmd> {
    let web = root.join(web::DIR);
    let url = format!("http://{address}");
    vec![
        Cmd::new(web::npm(), &["run", "latency", "--", &url, "200"], &web),
        Cmd::new(web::npm(), &["run", "budgets", "--", &url], &web),
    ]
}

/// The app's part (P4.12b): the app and the release server built; for each of
/// [`app_measures`], the server started on a port of its own, its data in a scratch folder, the
/// measure run against it and logged in `logs`, and the server stopped. What they measured.
fn app_part(root: &Path, logs: &Path) -> Result<BTreeMap<String, Measured>, String> {
    let install = web::ci_needed(&root.join(web::DIR))?.is_some();
    for (n, cmd) in app::builds(root, Mode::Serve, install)
        .into_iter()
        .enumerate()
    {
        println!("perf: {cmd}");
        let log = logs.join(format!("app-build-{n}.log"));
        let outcome = run_logged(cmd.command(), &log, None).map_err(|e| format!("{cmd}: {e}"))?;
        if !outcome.success {
            return Err(format!("{cmd} failed: {}", log.display()));
        }
        if cmd.args == ["ci"] {
            web::record_lock(&root.join(web::DIR))?;
        }
    }
    let dir = std::env::temp_dir().join(format!("tetera-perf-app-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let config = dir.join("tetera.toml");
    let shipped = std::fs::read_to_string(root.join("configs/tetera.toml"))
        .map_err(|e| format!("configs/tetera.toml: {e}"))?;
    std::fs::write(&config, app_config(&shipped, root, &dir)?).map_err(|e| e.to_string())?;
    let opts = app::Options {
        mode: Mode::Serve,
        port: None,
        config: None,
    };
    let mut found = BTreeMap::new();
    // Each script against a server of its own, just started: the latency's clocks agree only
    // so, and one script's session can slow the next's preview (P4.12b's notes).
    for n in 0..app_measures(root, "").len() {
        let (mut server, address) = app::start(&app::server(root, &opts, &config), false)?;
        let cmd = app_measures(root, &address).swap_remove(n);
        println!("perf: {cmd}");
        let log = logs.join(format!("app-{n}-{}.log", cmd.args[1]));
        let outcome = run_logged(
            cmd.command(),
            &log,
            Some(std::time::Duration::from_secs(900)),
        );
        let text = std::fs::read_to_string(&log).unwrap_or_default();
        let measured = parse(&text);
        println!(
            "  {} in {}: {} measurements, {}",
            if outcome.as_ref().is_ok_and(|o| o.success) {
                "ran"
            } else {
                "FAILED"
            },
            outcome.map_or("—".into(), |o| human(o.elapsed)),
            measured.len(),
            log.display()
        );
        found.extend(measured);
        if !app::stop(&mut server).is_some_and(|s| s.success()) {
            return Err(format!("the server at {address} didn't stop cleanly"));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    Ok(found)
}

/// Runs the examples and the app's part, or the app's alone when `app_only`; judges the budgets
/// measured; and, unless the app's part ran alone, writes the baseline into `root`'s
/// [`BASELINE`]: whether every budget was met or explained.
pub fn run(root: &Path, app_only: bool) -> Result<bool, String> {
    let logs = root.join("target/perf");
    std::fs::create_dir_all(&logs).map_err(|e| format!("{}: {e}", logs.display()))?;
    let mut all = BTreeMap::new();
    let examples = if app_only { &[][..] } else { RUNS };
    for (n, r) in examples.iter().enumerate() {
        let log = logs.join(format!("{n}-{}.log", r.example));
        let mut cmd = Command::new("cargo");
        cmd.current_dir(root).args([
            "run",
            "--locked",
            "--release",
            "-p",
            r.package,
            "--features",
            "cuda",
            "--example",
            r.example,
        ]);
        if !r.args.is_empty() {
            cmd.arg("--").args(r.args);
        }
        println!("perf: {} {}", r.example, r.args.join(" "));
        let outcome = run_logged(cmd, &log, Some(std::time::Duration::from_secs(1_800)))
            .map_err(|e| format!("{}: {e}", r.example))?;
        let text = std::fs::read_to_string(&log).unwrap_or_default();
        let found = parse(&text);
        println!(
            "  {} in {}: {} measurements, {}",
            if outcome.success { "ran" } else { "FAILED" },
            human(outcome.elapsed),
            found.len(),
            log.display()
        );
        all.extend(found);
    }
    all.extend(app_part(root, &logs)?);
    let results: Vec<_> = BUDGETS
        .iter()
        .filter(|b| !app_only || is_apps(b))
        .map(|b| {
            let m = all.get(b.key).cloned();
            let v = judge(b, m.as_ref());
            (*b, m, v)
        })
        .collect();
    if !app_only {
        let page = render(&Machine::here(root), &results, &all);
        let out = root.join(BASELINE);
        if let Some(dir) = out.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        std::fs::write(&out, &page).map_err(|e| format!("{}: {e}", out.display()))?;
    }
    println!();
    for (b, m, v) in &results {
        let measured = m
            .as_ref()
            .map_or("—".into(), |m| format!("{} {}", number(m.value), m.unit));
        let said = match v {
            Verdict::Met => "met",
            Verdict::Missed => "MISSED",
            Verdict::Explained(_) => "explained",
            Verdict::Unmeasured(_) => "UNMEASURED",
        };
        println!("  {said:<11} {:<22} {measured}", b.key);
    }
    if !app_only {
        println!("\nWrote {BASELINE}");
    }
    Ok(results.iter().all(|(_, _, v)| v.passes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn m(value: f64, unit: &str) -> Measured {
        Measured {
            value,
            unit: unit.into(),
        }
    }

    #[test]
    fn the_apps_budgets_are_q94s_each_measured_by_its_part() {
        let apps: Vec<_> = BUDGETS.iter().filter(|b| is_apps(b)).collect();
        let limits: Vec<_> = apps.iter().map(|b| (b.key, b.limit, b.unit)).collect();
        assert_eq!(
            limits,
            [
                ("app.entry.gzip", 100.0, "kB"),
                ("app.chunk.largest.gzip", 300.0, "kB"),
                ("app.total.gzip", 1_200.0, "kB"),
                ("app.control.first_frame", 2_000.0, "ms"),
                ("app.deepzoom.cold", 150.0, "ms"),
                ("app.live.share", 95.0, "%"),
                ("app.live.share.after_capture", 95.0, "%"),
                ("app.exposure_to_paint.p95", 100.0, "ms"),
            ]
        );
        // A share drawn is better higher; the rest, lower.
        let share = apps.iter().find(|b| b.key == "app.live.share").unwrap();
        assert_eq!(judge(share, Some(&m(95.0, "%"))), Verdict::Met);
        assert_eq!(judge(share, Some(&m(94.9, "%"))), Verdict::Missed);
        let largest = apps
            .iter()
            .find(|b| b.key == "app.chunk.largest.gzip")
            .unwrap();
        assert_eq!(judge(largest, Some(&m(300.1, "kB"))), Verdict::Missed);
        let explained: Vec<_> = apps
            .iter()
            .filter(|b| b.explained.is_some())
            .map(|b| b.key)
            .collect();
        assert_eq!(
            explained,
            ["app.entry.gzip", "app.live.share.after_capture"]
        );
        assert!(!BUDGETS.iter().any(|b| !is_apps(b) && b.key.contains("app")));
        assert_eq!(BASELINE, "docs/performance/m4-baseline.md");
    }

    #[test]
    fn the_apps_part_runs_alone_when_asked() {
        let given =
            |args: &[&str]| parse_args(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>());
        assert_eq!(given(&[]), Ok(false));
        assert_eq!(given(&["--app"]), Ok(true));
        assert!(given(&["--apps"]).is_err());
        assert!(given(&["--app", "--app"]).is_err());
    }

    #[test]
    fn the_apps_part_measures_the_release_server_on_a_port_of_its_own() {
        let shipped = "# The instrument.\n[server]\naddress = \"127.0.0.1\"\nport = 8310\n\
                       [data]\nroot = \".tetera\"\n[simulator]\ngpu = true\nport = 9\n\
                       [objectives]\ncatalogue = \"objectives.toml\"\n[power]\n  dry_run = false\n";
        let config = app_config(shipped, Path::new("/w"), Path::new("/tmp/p")).unwrap();
        assert_eq!(
            config,
            "# The instrument.\n[server]\naddress = \"127.0.0.1\"\nport = 0\n[data]\n\
             root = \"/tmp/p/data\"\n[simulator]\ngpu = true\nport = 9\n[objectives]\n\
             catalogue = \"/w/configs/objectives.toml\"\n[power]\ndry_run = true\n"
        );
        // Each of the four must be there.
        let without = shipped.replace("dry_run = false\n", "");
        assert_eq!(
            app_config(&without, Path::new("/w"), Path::new("/tmp/p")),
            Err("the shipped configuration has no power.dry_run".into())
        );
        // The file shipped has them.
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let real = std::fs::read_to_string(root.join("configs/tetera.toml")).unwrap();
        let made = app_config(&real, &root, Path::new("/tmp/p")).unwrap();
        assert!(made.contains("[simulator.truths]") && made.contains("dry_run = true"));
        let shown: Vec<String> = app_measures(Path::new("/w"), "127.0.0.1:41234")
            .iter()
            .map(|cmd| format!("{} in {}", cmd.args.join(" "), cmd.dir.display()))
            .collect();
        assert_eq!(
            shown,
            [
                "run latency -- http://127.0.0.1:41234 200 in /w/web",
                "run budgets -- http://127.0.0.1:41234 in /w/web",
            ]
        );
    }

    #[test]
    fn the_lines_are_read_and_the_rest_passed_over() {
        let text = "Backend: cuda\nperf: isp.full.fused 4.05 ms\n  perf: jpeg.1920x1280.q80 3.4 ms\n\
                    perf: broken\nperf: nan.value NaN ms\nperf: words two words three\n\
                    perf: isp.full.fused 4.5 ms\nperformance: 3 ms\n";
        let found = parse(text);
        assert_eq!(found.len(), 2, "{found:?}");
        assert_eq!(found["isp.full.fused"], m(4.5, "ms"), "the later line");
        assert_eq!(found["jpeg.1920x1280.q80"], m(3.4, "ms"));
    }

    #[test]
    fn a_budget_is_met_on_its_limit_and_missed_past_it() {
        let time = budget("t", "a time", 10.0, "ms", Better::Lower);
        assert_eq!(judge(&time, Some(&m(9.99, "ms"))), Verdict::Met);
        assert_eq!(judge(&time, Some(&m(10.0, "ms"))), Verdict::Met);
        assert_eq!(judge(&time, Some(&m(10.01, "ms"))), Verdict::Missed);
        let rate = budget("r", "a rate", 30.0, "fps", Better::Higher);
        assert_eq!(judge(&rate, Some(&m(30.0, "fps"))), Verdict::Met);
        assert_eq!(judge(&rate, Some(&m(29.9, "fps"))), Verdict::Missed);
        assert_eq!(judge(&rate, Some(&m(53.1, "fps"))), Verdict::Met);
        // Explained, or not measured.
        let known = Budget {
            explained: Some("the disk"),
            ..rate
        };
        assert_eq!(
            judge(&known, Some(&m(20.0, "fps"))),
            Verdict::Explained("the disk")
        );
        assert_eq!(judge(&known, Some(&m(31.0, "fps"))), Verdict::Met);
        assert!(matches!(judge(&rate, None), Verdict::Unmeasured(w) if w.contains("perf: r")));
        assert!(matches!(
            judge(&time, Some(&m(3.0, "s"))),
            Verdict::Unmeasured(w) if w.contains("in s, not ms")
        ));
        assert!(Verdict::Met.passes() && Verdict::Explained("x").passes());
        assert!(!Verdict::Missed.passes() && !Verdict::Unmeasured(String::new()).passes());
    }

    #[test]
    fn every_budget_of_plan_6_15_has_a_key_an_example_prints() {
        assert_eq!(BUDGETS.len(), 31);
        let mut keys: Vec<_> = BUDGETS.iter().map(|b| b.key).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), BUDGETS.len(), "each its own key");
        assert!(BUDGETS.iter().all(|b| b.limit > 0.0));
        // A time or a size has a most, and a rate or a share a least.
        for b in BUDGETS {
            let most = ["ms", "s", "kB"].contains(&b.unit);
            assert_eq!(b.better == Better::Lower, most, "{}", b.key);
        }
        // Explained only where the baseline found a miss it accounts for: the camera on this
        // GPU, still and jogging.
        let explained: Vec<_> = BUDGETS
            .iter()
            .filter(|b| b.explained.is_some())
            .map(|b| b.key)
            .collect();
        assert_eq!(
            explained,
            [
                "camera.gpu.mode0.8bit",
                "camera.gpu.jogging",
                "app.entry.gzip",
                "app.live.share.after_capture"
            ]
        );
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        for r in RUNS {
            let path = root.join(format!("crates/{}/examples/{}.rs", r.package, r.example));
            assert!(path.is_file(), "{}", path.display());
        }
        // Each budget's family is printed by an example: `camera.`, `live.`, `isp.`, …; and each
        // of the app's by its part's scripts, whole.
        let printed: String = RUNS
            .iter()
            .map(|r| {
                std::fs::read_to_string(
                    root.join(format!("crates/{}/examples/{}.rs", r.package, r.example)),
                )
                .unwrap()
            })
            .collect();
        let scripts: String = ["budgets", "latency"]
            .iter()
            .map(|s| std::fs::read_to_string(root.join(format!("web/e2e/{s}.ts"))).unwrap())
            .collect();
        for b in BUDGETS.iter().filter(|b| is_apps(b)) {
            assert!(
                scripts.contains(&format!("'{}'", b.key))
                    || scripts.contains(&format!("perf: {} ", b.key)),
                "{}: no script of the app's prints it",
                b.key
            );
        }
        for b in BUDGETS.iter().filter(|b| !is_apps(b)) {
            let family = b.key.split('.').next().unwrap();
            assert!(
                printed.contains(&format!("perf: {family}.")),
                "{}: no example prints `perf: {family}.`",
                b.key
            );
        }
    }

    #[test]
    fn milestone_3s_budgets_judge_the_lines_its_examples_print() {
        // As the examples print them, at the times P3.02e, P3.03a′, P3.06b, P3.08 and P3.07a′
        // measured.
        let text = "perf: stitch.tiles 0.369 tiles/s\nperf: zoom.cold.median 1.050 ms\n\
                    perf: zoom.kept.median 0.0700 ms\nperf: depth.gpu.all 12.20 s\n\
                    perf: depth.gpu.computing 0.720 s\nperf: depth.cpu.all 13.10 s\n\
                    perf: depth.cpu.computing 1.560 s\nperf: nuclei.20x 12.60 s\n\
                    perf: nuclei.50x 10.90 s\nperf: volume.brick.512 227.0 ms\n\
                    perf: volume.brick.512.server 65.0 ms\n";
        let found = parse(text);
        assert_eq!(found.len(), 11, "{found:?}");
        let m3 = &BUDGETS[16..23];
        let keys: Vec<_> = m3.iter().map(|b| b.key).collect();
        assert_eq!(
            keys,
            [
                "stitch.tiles",
                "zoom.cold.median",
                "zoom.kept.median",
                "depth.gpu.all",
                "depth.cpu.all",
                "nuclei.20x",
                "volume.brick.512"
            ]
        );
        for b in m3 {
            assert_eq!(judge(b, found.get(b.key)), Verdict::Met, "{}", b.key);
        }
        // A 10 × 10 scan stitched in more than 5.6 min misses; a brick in a second is within.
        assert_eq!(judge(&m3[0], Some(&m(0.30, "tiles/s"))), Verdict::Met);
        assert_eq!(judge(&m3[0], Some(&m(0.299, "tiles/s"))), Verdict::Missed);
        assert_eq!(judge(&m3[6], Some(&m(1_000.0, "ms"))), Verdict::Met);
        assert_eq!(judge(&m3[6], Some(&m(1_000.5, "ms"))), Verdict::Missed);
        // The computing alone, 50×, and the brick's time on the server are kept, not judged.
        for key in [
            "depth.gpu.computing",
            "nuclei.50x",
            "volume.brick.512.server",
        ] {
            assert!(found.contains_key(key) && BUDGETS.iter().all(|b| b.key != key));
        }
    }

    #[test]
    fn a_number_shows_three_figures_and_a_small_one_isnt_lost() {
        for (v, shown) in [
            (289.4, "289"),
            (41.04, "41.0"),
            (4.981, "4.98"),
            (0.1, "0.10"),
            (0.0405, "0.0405"),
            (0.0008, "0.0008"),
            (0.0, "0.00"),
        ] {
            assert_eq!(number(v), shown);
        }
    }

    #[test]
    fn the_baseline_is_the_one_the_page_on_performance_names() {
        let page = include_str!("../../docs/performance/README.md");
        let file = BASELINE.strip_prefix("docs/performance/").unwrap();
        let link = format!("writes [the milestone's baseline]({file})");
        assert!(page.contains(&link), "{link}");
    }

    #[test]
    fn the_gpu_is_named_with_its_driver() {
        assert_eq!(
            gpu_line("NVIDIA RTX A2000 12GB, 621.40, 12282 MiB\n"),
            "NVIDIA RTX A2000 12GB, driver 621.40, 12282 MiB"
        );
        assert_eq!(gpu_line("something else"), "something else");
    }

    #[test]
    fn the_baseline_shows_the_machine_each_budget_and_every_line() {
        let machine = Machine {
            commit: "abc1234".into(),
            gpu: "NVIDIA RTX A2000 12GB, 591.44, 12282 MiB".into(),
            ..Machine::default()
        };
        let time = budget("isp.full.fused", "Fused ISP", 10.0, "ms", Better::Lower);
        let rate = Budget {
            explained: Some("the system disk, not a scratch disk"),
            ..budget("recorder.rate", "Recorder", 289.0, "MB/s", Better::Higher)
        };
        let all = BTreeMap::from([
            ("isp.full.fused".to_string(), m(4.05, "ms")),
            ("recorder.rate".to_string(), m(250.0, "MB/s")),
            ("isp.binned.fused".to_string(), m(6.49, "ms")),
        ]);
        let results = vec![
            (time, Some(m(4.05, "ms")), Verdict::Met),
            (
                rate,
                Some(m(250.0, "MB/s")),
                judge(&rate, Some(&m(250.0, "MB/s"))),
            ),
            (
                budget("x", "Unseen", 1.0, "s", Better::Lower),
                None,
                Verdict::Unmeasured("no `perf: x` line".into()),
            ),
        ];
        let page = render(&machine, &results, &all);
        assert!(
            page.starts_with("# Milestone 4's performance baseline\n"),
            "{page}"
        );
        assert!(page.contains("| Commit | abc1234 |"), "{page}");
        assert!(page.contains("| GPU | NVIDIA RTX A2000 12GB"), "{page}");
        assert!(
            page.contains("| Fused ISP | ≤ 10.0 ms | 4.05 ms | met |"),
            "{page}"
        );
        assert!(
            page.contains(
                "| Recorder | ≥ 289 MB/s | 250 MB/s | missed: the system disk, not a scratch disk |"
            ),
            "{page}"
        );
        assert!(page.contains("| Unseen | ≤ 1.00 s | — | **not measured:** no `perf: x` line |"));
        assert!(page.contains("| `isp.binned.fused` | 6.49 ms |"), "{page}");
        assert!(page.contains("--example autofocus -- --perf"), "{page}");
    }
}
