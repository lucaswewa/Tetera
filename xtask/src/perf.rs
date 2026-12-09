//! `cargo xtask perf` (P1.21; the extension paths, P2.08b; Milestone 3's, P3.10): Tetera against
//! its budgets, plan §6.15.
//!
//! It runs the budget examples in release builds, with CUDA, each printing what it measured as
//! `perf: <key> <value> <unit>` lines; reads the lines; judges each budget met, missed, or
//! missed and explained; and writes the milestone's [`BASELINE`], with the machine it ran on. It passes when every budget is met or explained.

use crate::exec::{self, human, run_logged};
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
];

/// The baseline this milestone writes: an earlier one's stays as it was.
pub const BASELINE: &str = "docs/performance/m3-baseline.md";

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
    let _ = writeln!(s, "# Milestone 3's performance baseline\n");
    let _ = writeln!(
        s,
        "Plan §6.15's budgets, measured by `cargo xtask perf` (P3.10): each budget example in release, with CUDA. Written by the task; run it again to measure again.\n"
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

/// Runs the examples, judges the budgets, and writes the baseline into `root`'s
/// [`BASELINE`]: whether every budget was met or explained.
pub fn run(root: &Path) -> Result<bool, String> {
    let logs = root.join("target/perf");
    std::fs::create_dir_all(&logs).map_err(|e| format!("{}: {e}", logs.display()))?;
    let mut all = BTreeMap::new();
    for (n, r) in RUNS.iter().enumerate() {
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
    let results: Vec<_> = BUDGETS
        .iter()
        .map(|b| {
            let m = all.get(b.key).cloned();
            let v = judge(b, m.as_ref());
            (*b, m, v)
        })
        .collect();
    let page = render(&Machine::here(root), &results, &all);
    let out = root.join(BASELINE);
    if let Some(dir) = out.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(&out, &page).map_err(|e| format!("{}: {e}", out.display()))?;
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
    println!("\nWrote {}", out.display());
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
        assert_eq!(BUDGETS.len(), 23);
        let mut keys: Vec<_> = BUDGETS.iter().map(|b| b.key).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), BUDGETS.len(), "each its own key");
        assert!(BUDGETS.iter().all(|b| b.limit > 0.0));
        // A time has a most, and a rate a least.
        for b in BUDGETS {
            let time = ["ms", "s"].contains(&b.unit);
            assert_eq!(b.better == Better::Lower, time, "{}", b.key);
        }
        // Explained only where the baseline found a miss it accounts for: the camera on this
        // GPU, still and jogging.
        let explained: Vec<_> = BUDGETS
            .iter()
            .filter(|b| b.explained.is_some())
            .map(|b| b.key)
            .collect();
        assert_eq!(explained, ["camera.gpu.mode0.8bit", "camera.gpu.jogging"]);
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        for r in RUNS {
            let path = root.join(format!("crates/{}/examples/{}.rs", r.package, r.example));
            assert!(path.is_file(), "{}", path.display());
        }
        // Each budget's family is printed by an example: `camera.`, `live.`, `isp.`, ….
        let printed: String = RUNS
            .iter()
            .map(|r| {
                std::fs::read_to_string(
                    root.join(format!("crates/{}/examples/{}.rs", r.package, r.example)),
                )
                .unwrap()
            })
            .collect();
        for b in BUDGETS {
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
        let m3 = &BUDGETS[16..];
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
            page.starts_with("# Milestone 3's performance baseline\n"),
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
