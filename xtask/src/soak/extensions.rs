//! The soak's extensions (P2.08b): a live view through a Rust node and a Python node, an
//! extension's workflow in each cycle, and the Python worker killed now and then, which must be
//! back and serve again. From P3.10, each cycle also takes a raster scan, which `ext-stitch`
//! stitches.
//!
//! The extensions are the samples, packed by the extension kit and installed over HTTP on the
//! soak's own server, which is then started again. `--leak-node` takes a node that leaks on
//! purpose in the place of the Rust one: the soak must fail on the server's memory.

use super::{Limits, Load, exchange, get, invoke};
use crate::exec::{self, human, run_logged};
use serde_json::{Value, json};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::PoisonError;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The extensions' folders, from the repository's root: the Rust node's, the Python node's, the
/// workflow's and the stitch's.
const FOLDERS: [&str; 4] = [
    "extensions/samples/rust/ext-invert",
    "extensions/samples/python/ext-py-threshold",
    "extensions/samples/rust/ext-spiral-scan",
    "extensions/rust/ext-stitch",
];

/// The leaking node's, in the Rust node's place.
const LEAKING: &str = "extensions/fixtures/ext-fixture-leak";

/// The live recipe's name.
pub(super) const RECIPE: &str = "soak view";

/// How long a worker that was killed may take to be back, and serving.
pub(super) const BACK: Duration = Duration::from_secs(30);

/// How often the killed worker is looked for.
const LOOK: Duration = Duration::from_millis(100);

/// How often the worker is killed in a soak of `duration`: three times or more, and no more than
/// twice in a minute, as three failures in one are a Fault.
pub fn kill_every(duration: Duration) -> Duration {
    (duration / 4).clamp(Duration::from_secs(40), Duration::from_secs(120))
}

/// The folders to pack, the Rust node's one that leaks if `leak_node`.
pub fn folders(leak_node: bool) -> [&'static str; 4] {
    let [rust, python, workflow, stitch] = FOLDERS;
    [
        if leak_node { LEAKING } else { rust },
        python,
        workflow,
        stitch,
    ]
}

/// Packs the extensions into `dir`, by the extension kit: the packages.
pub(super) fn pack(root: &Path, dir: &Path, leak_node: bool) -> Result<Vec<PathBuf>, String> {
    let into = dir.join("packages");
    let mut kit = Command::new("cargo");
    kit.current_dir(root)
        .args([
            "run",
            "--quiet",
            "--locked",
            "-p",
            "tetera-kit",
            "--",
            "pack",
        ])
        .args(folders(leak_node))
        .arg("--into")
        .arg(&into);
    let log = dir.join("pack.log");
    let packed = run_logged(kit, &log, None).map_err(|e| e.to_string())?;
    if !packed.success {
        return Err(format!("the extensions won't pack: {}", log.display()));
    }
    packages_in(&into)
}

/// The packages in `folder`, its `.tetx` files, by name.
pub(super) fn packages_in(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let mut packages: Vec<PathBuf> = std::fs::read_dir(folder)
        .map_err(|e| format!("{}: {e}", folder.display()))?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|e| e == "tetx"))
        .collect();
    packages.sort();
    Ok(packages)
}

/// Installs `packages` on the server at `addr`: their extensions' IDs.
pub(super) fn install(addr: SocketAddr, packages: &[PathBuf]) -> Result<Vec<String>, String> {
    let install = |path: &PathBuf| {
        let package = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let kind = "application/octet-stream";
        // A Python extension's libraries may be downloaded.
        let within = Duration::from_secs(600);
        let done = exchange(addr, "POST", "/extensions/packages", kind, &package, within)?;
        let id = done["id"].as_str().map(str::to_string);
        id.ok_or_else(|| format!("{}: it wasn't installed: {done}", path.display()))
    };
    packages.iter().map(install).collect()
}

/// Whether the start of the server at `addr` loaded each of `ids`.
pub(super) fn loaded(addr: SocketAddr, ids: &[String]) -> Result<(), String> {
    let plan = get(addr, "/extensions/plan")?;
    let planned = plan.as_array().map(Vec::as_slice).unwrap_or_default();
    for id in ids {
        match planned.iter().find(|e| e["id"] == **id) {
            Some(e) if e["does"] == "load" => {}
            Some(e) => return Err(format!("{id} wasn't loaded: {}", e["why"])),
            None => return Err(format!("{id} isn't in the server's plan")),
        }
    }
    Ok(())
}

/// Saves the live recipe: the Rust node, or the one that leaks, then the Python node.
pub(super) fn save_recipe(addr: SocketAddr, leak_node: bool, limits: Limits) -> Result<(), String> {
    let rust = if leak_node {
        "fixture.leak"
    } else {
        "samples.invert"
    };
    let recipe = json!({
        "name": RECIPE,
        "inputs": { "image": { "kind": "image", "channels": 3, "sample": "u8" } },
        "nodes": [
            { "id": "rust", "node": rust, "inputs": { "image": "image" } },
            { "id": "python", "node": "samples.threshold", "params": { "level": 100 },
              "inputs": { "image": "rust.image" } }
        ],
        "outputs": { "image": "python.image" }
    });
    let body = json!({ "recipe": recipe });
    invoke(addr, "/pipeline/save_recipe", body, limits).map(drop)
}

/// Runs the extension's workflow: the datasets it made go to `made`.
pub(super) fn workflow(
    addr: SocketAddr,
    n: u64,
    made: &mut Vec<String>,
    limits: Limits,
) -> Result<(), String> {
    let name = format!("spiral {n}");
    let parameters = json!({ "project": "soak", "name": name, "frames": 3 });
    let body = json!({ "workflow": "samples.spiral_scan", "parameters": parameters });
    let ran = super::job(addr, "/workflows/run", body, limits)?;
    made.extend(made_by(&ran));
    Ok(())
}

/// The datasets a workflow's run made, by `ran`, its job's result.
fn made_by(ran: &Value) -> impl Iterator<Item = String> + '_ {
    let datasets = ran["datasets"].as_array().map(Vec::as_slice);
    datasets
        .unwrap_or_default()
        .iter()
        .filter_map(|d| d["id"].as_str().map(String::from))
}

/// Where the raster scan is centred, µm: on the section, where the example `stitch` scans.
pub const RASTER_AT: [f64; 2] = [8_000.0, 6_000.0];

/// The corners of a raster of 2 × 2 tiles at 10 % overlap centred on `centre`, for a field of
/// `field` µm: x0, y0, x1, y1. Two tiles cover a field and nine tenths of another.
pub fn two_by_two(centre: [f64; 2], field: [f64; 2]) -> [f64; 4] {
    let [hx, hy] = field.map(|f| 0.95 * f);
    [
        centre[0] - hx,
        centre[1] - hy,
        centre[0] + hx,
        centre[1] + hy,
    ]
}

/// A raster scan of 2 × 2 tiles at [`RASTER_AT`], then `ext-stitch`'s `stitch.mosaic` over it,
/// within `limits.stitch`: the scan's dataset goes to `made`. The stitch makes no dataset of its
/// own: its mosaic and tables are artifacts of the scan's, deleted with it.
pub(super) fn stitch(
    addr: SocketAddr,
    n: u64,
    made: &mut Vec<String>,
    limits: Limits,
) -> Result<(), String> {
    // The field of view, from a plan where the stage is: nothing moves.
    let here = json!({ "kind": "z_around", "planes": 1, "step": 1.0 });
    let plan = invoke(addr, "/scan/preview", json!({ "pattern": here }), limits)?;
    let field: [f64; 2] = serde_json::from_value(plan["field"].clone())
        .map_err(|e| format!("the plan's field, {}: {e}", plan["field"]))?;
    let [x0, y0, x1, y1] = two_by_two(RASTER_AT, field);
    let pattern =
        json!({ "kind": "snake", "x0": x0, "y0": y0, "x1": x1, "y1": y1, "overlap": 0.1 });
    let body = json!({ "project": "soak", "name": format!("raster {n}"), "pattern": pattern });
    let scanned = super::job(addr, "/scan/scan", body, limits)?;
    let dataset = scanned["dataset"]["id"]
        .as_str()
        .ok_or("the raster scan made no dataset")?
        .to_string();
    made.push(dataset.clone());
    let body = json!({ "workflow": "stitch.mosaic", "parameters": { "dataset": dataset } });
    let within = Limits {
        job: limits.stitch,
        ..limits
    };
    super::job(addr, "/workflows/run", body, within)?;
    Ok(())
}

/// The processes of server `pid`'s Python workers.
pub(super) fn workers(pid: u32) -> Vec<u32> {
    let parent = format!("PPid:\t{pid}");
    let of_server = |p: &u32| {
        let read = |name: &str| std::fs::read(format!("/proc/{p}/{name}")).unwrap_or_default();
        let cmdline = read("cmdline");
        let status = String::from_utf8_lossy(&read("status")).into_owned();
        cmdline
            .split(|b| *b == 0)
            .any(|a| a == b"tetera_ext.worker")
            && status.lines().any(|l| l == parent)
    };
    std::fs::read_dir("/proc")
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| entry.file_name().to_str()?.parse().ok())
        .filter(of_server)
        .collect()
}

/// The memory of `pids`, MiB: none when there are none.
pub(super) fn memory(pids: &[u32]) -> Option<f64> {
    let each = pids.iter().filter_map(|p| {
        let status = std::fs::read_to_string(format!("/proc/{p}/status")).ok()?;
        let line = status.lines().find_map(|l| l.strip_prefix("VmRSS:"))?;
        line.split_whitespace().next()?.parse::<f64>().ok()
    });
    each.reduce(|a, b| a + b).map(|kib| kib / 1_024.0)
}

/// The shared memory in `folder` that process `pid` made, MiB.
pub(super) fn shared(folder: &Path, pid: u32) -> f64 {
    let mine = format!("tetera-{pid}-");
    let each = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().starts_with(&mine))
        .filter_map(|entry| entry.metadata().ok());
    each.map(|m| m.len()).sum::<u64>() as f64 / 1_048_576.0
}

/// Whether `pid` is one process's number: 0, and numbers that read as negative ones, mean many
/// processes to `kill`, and 1 is the system's.
pub(super) fn is_one(pid: u32) -> bool {
    pid > 1 && i32::try_from(pid).is_ok()
}

/// Kills process `pid`, and only it.
fn kill(pid: u32) {
    if is_one(pid) {
        exec::output("kill", &["-KILL", &pid.to_string()], None);
    }
}

/// Kills the workers that `workers` finds, each `every`, until `halt`. Each time, one must be
/// back within `back`, and a frame must come through it.
pub(super) fn kills(
    load: &Load,
    halt: &AtomicBool,
    every: Duration,
    back: Duration,
    workers: &dyn Fn() -> Vec<u32>,
) {
    // Waits until `until` is so, for up to `time`: whether it was, or none once halted. The
    // halt is looked at first, each time, so a wait that ends at once still sees it.
    let wait = |time: Duration, until: &dyn Fn() -> bool| {
        let began = Instant::now();
        loop {
            if halt.load(Ordering::Relaxed) {
                return None;
            }
            if until() {
                return Some(true);
            }
            if began.elapsed() >= time {
                return Some(false);
            }
            std::thread::sleep(LOOK.min(time));
        }
    };
    while wait(every, &|| false).is_some() {
        let killed = workers();
        for pid in &killed {
            kill(*pid);
        }
        load.kills.fetch_add(1, Ordering::Relaxed);
        let another = || workers().iter().any(|p| !killed.contains(p));
        let mut served = if killed.is_empty() {
            Some(false)
        } else {
            wait(back, &another)
        };
        if served == Some(true) {
            // Two, as the first may have been made before.
            let enough = load.through.load(Ordering::Relaxed) + 2;
            served = wait(back, &|| load.through.load(Ordering::Relaxed) >= enough);
        }
        match served {
            // Halted before it could be seen: it doesn't count.
            None => drop(load.kills.fetch_sub(1, Ordering::Relaxed)),
            Some(true) => drop(load.served.fetch_add(1, Ordering::Relaxed)),
            Some(false) => {
                let why = if killed.is_empty() {
                    "no worker was running".to_string()
                } else {
                    format!("it wasn't back and serving within {}", human(back))
                };
                let mut first = load.unserved.lock().unwrap_or_else(PoisonError::into_inner);
                first.get_or_insert(why);
            }
        }
    }
}

/// What the extensions did, said.
pub(super) fn said(load: &Load) -> String {
    let count = |n: &std::sync::atomic::AtomicU64| n.load(Ordering::Relaxed);
    let mut said = format!(
        "- **The extensions:** {} frames came through a Rust and a Python node. The Python worker was killed {} times, and served again {} times.",
        count(&load.through),
        count(&load.kills),
        count(&load.served)
    );
    let unserved = load.unserved.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(why) = &*unserved {
        said += &format!(" **The first time it didn't:** {why}.");
    }
    said
}

/// Whether frames came through the extensions, and the worker was killed, and served again each
/// time.
pub(super) fn passes(load: &Load) -> bool {
    let kills = load.kills.load(Ordering::Relaxed);
    load.through.load(Ordering::Relaxed) > 0
        && kills > 0
        && load.served.load(Ordering::Relaxed) == kills
}

#[cfg(test)]
mod tests;
