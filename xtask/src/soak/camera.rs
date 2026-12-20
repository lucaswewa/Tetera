//! The soak on the real camera (P5.06b), `cargo xtask soak --camera`: the MIChrome 20 through
//! Tucsen's SDK beside the virtual stage, as `configs/instrument.toml` has them, in mode 0 at 8
//! bits, its most frames a second and its most bytes.
//!
//! - **The live view** goes to three pages at once throughout, each asking its own rate, all
//!   the camera's frames, three a second, and one: [`PAGES`].
//! - **The load:** a loop of a capture, a burst through the recorder, and a z-scan on the
//!   virtual stage, each a job, their datasets then deleted; after each, [`LIVE`] of the live
//!   view alone.
//! - **The pages' share,** measured in those windows against the camera's own count of its
//!   frames: none may fall below [`SHARE`] of what it asked, or of the camera's rate if less.
//!
//! What the virtual soak does that needs the simulator or the owner's hands, it leaves out: the
//! master dark and flat, which need the lamp off and the sample out; the batch, whose recipes
//! all take the dark; and the extensions' workflow and stitch, which a field that never moves
//! under the camera can't give.

use super::{Limits, Load, get, http, invoke, job};
use crate::exec::human;
use serde_json::json;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::PoisonError;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// The rate each page asks, a second: none, all the camera's frames.
pub const PAGES: [Option<f64>; 3] = [None, Some(3.0), Some(1.0)];

/// The least share of its rate a page may get.
pub const SHARE: f64 = 0.8;

/// How long the live view runs alone after each cycle.
pub const LIVE: Duration = Duration::from_secs(60);

/// The frames a burst takes.
pub const BURST: u32 = 20;

/// The MJPEG stream's query for a page asking `asked`.
pub fn query(asked: Option<f64>) -> String {
    asked.map_or(String::new(), |r| format!("&max_rate={r}"))
}

/// The soak's configuration: the instrument's, `shipped`, as `cargo xtask perf --camera` changes
/// it, its data in `dir`, on `port`.
pub fn config(shipped: &str, root: &Path, dir: &Path, port: u16) -> Result<String, String> {
    let text = crate::perf::camera_config(shipped, root, dir)?;
    let mut section = "";
    let mut out = String::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if let Some(name) = trimmed.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            section = name;
        }
        if section == "server" && trimmed.split_once('=').map(|(k, _)| k.trim()) == Some("port") {
            out.push_str(&format!("port = {port}\n"));
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    Ok(out)
}

/// The camera set as the perf's mode 0 is, streaming, and the soak's project made.
pub(super) fn prepare(addr: SocketAddr, limits: Limits) -> Result<(), String> {
    for (path, value) in crate::perf::camera_settings(0) {
        let value: serde_json::Value =
            serde_json::from_str(&value).map_err(|e| format!("{path}: {e}"))?;
        http(addr, "PUT", path, Some(&value))?;
        let now = get(addr, path)?;
        if now.as_f64() != value.as_f64() {
            return Err(format!("{path} is {now}, not {value}"));
        }
    }
    invoke(addr, "/camera/start_streaming", json!({}), limits)?;
    let _ = invoke(
        addr,
        "/datasets/create_project",
        json!({ "name": "soak" }),
        limits,
    );
    Ok(())
}

/// A cycle's work on the camera, each dataset it makes put in `made`.
pub(super) fn work(
    addr: SocketAddr,
    n: u64,
    made: &mut Vec<String>,
    limits: Limits,
) -> Result<(), String> {
    for (name, kind) in [
        ("capture", json!({ "kind": "single" })),
        ("burst", json!({ "kind": "burst", "count": BURST })),
    ] {
        let captured = job(
            addr,
            "/capture/capture",
            json!({ "project": "soak", "name": format!("{name} {n}"), "kind": kind }),
            limits,
        )?;
        made.extend(captured["dataset"]["id"].as_str().map(String::from));
    }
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
    Ok(())
}

/// A window of the live view alone: the frames each page got, the camera's, and how long.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Window {
    /// The frames each of [`PAGES`] got.
    pub pages: [u64; 3],
    /// The frames the camera gave.
    pub camera: u64,
    /// Its length, seconds.
    pub seconds: f64,
}

/// The frames the camera's stream has delivered since it started.
fn delivered(addr: SocketAddr) -> Option<u64> {
    get(addr, "/camera/frames").ok()?["delivered"].as_u64()
}

/// `span` of the live view alone, measured: none if `halt` came first, the camera couldn't be
/// read, or its stream started again meanwhile.
pub(super) fn live(
    addr: SocketAddr,
    load: &Load,
    halt: &AtomicBool,
    span: Duration,
) -> Option<Window> {
    let pages = || load.pages.each_ref().map(|p| p.load(Ordering::Relaxed));
    let (camera, before, began) = (delivered(addr)?, pages(), Instant::now());
    while began.elapsed() < span {
        if halt.load(Ordering::Relaxed) {
            return None;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let (after, now, seconds) = (pages(), delivered(addr)?, began.elapsed().as_secs_f64());
    (now >= camera).then(|| Window {
        pages: std::array::from_fn(|i| after[i] - before[i]),
        camera: now - camera,
        seconds,
    })
}

/// Over `windows`: each page's rate, and the least it should have had: [`SHARE`] of what it
/// asked, or of the camera's rate if less. None without a window.
pub fn shares(windows: &[Window]) -> Option<[(f64, f64); 3]> {
    let seconds: f64 = windows.iter().map(|w| w.seconds).sum();
    if seconds <= 0.0 {
        return None;
    }
    let camera = windows.iter().map(|w| w.camera).sum::<u64>() as f64 / seconds;
    Some(std::array::from_fn(|i| {
        let got = windows.iter().map(|w| w.pages[i]).sum::<u64>() as f64 / seconds;
        let asked = PAGES[i].map_or(camera, |r| r.min(camera));
        (got, SHARE * asked)
    }))
}

/// Whether every page had its share in `windows`, and there was one: a page at its share
/// exactly has it, whatever the rounding.
pub fn fair(windows: &[Window]) -> bool {
    shares(windows).is_some_and(|s| s.iter().all(|(got, least)| got + 1e-9 >= *least))
}

/// What the pages got, said.
pub(super) fn said(load: &Load) -> String {
    let windows = load.windows.lock().unwrap_or_else(PoisonError::into_inner);
    let Some(shares) = shares(&windows) else {
        return "- **The pages:** **no window of the live view alone was measured.**".into();
    };
    let seconds: f64 = windows.iter().map(|w| w.seconds).sum();
    let camera = windows.iter().map(|w| w.camera).sum::<u64>() as f64 / seconds;
    let each: Vec<String> = PAGES
        .iter()
        .zip(shares)
        .map(|(asked, (got, least))| {
            let asked = asked.map_or("all".to_string(), |r| format!("{r}"));
            let verdict = if got + 1e-9 >= least {
                ""
            } else {
                ", **short**"
            };
            format!("asking {asked}, {got:.2} (at least {least:.2}{verdict})")
        })
        .collect();
    format!(
        "- **The pages,** over {} windows of the live view alone, {}: the camera gave {camera:.2} frames a second; the page {}.",
        windows.len(),
        human(Duration::from_secs_f64(seconds)),
        each.join("; the page ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(pages: [u64; 3], camera: u64, seconds: f64) -> Window {
        Window {
            pages,
            camera,
            seconds,
        }
    }

    #[test]
    fn each_page_is_held_to_its_rate_or_the_cameras_if_less() {
        // The camera at 7 a second for two minutes; the pages at 6.9, 2.9 and 1.
        let fine = [
            window([414, 174, 60], 420, 60.0),
            window([414, 174, 60], 420, 60.0),
        ];
        let s = shares(&fine).unwrap();
        assert!((s[0].0 - 6.9).abs() < 1e-9 && (s[0].1 - 5.6).abs() < 1e-9);
        assert!((s[1].1 - 2.4).abs() < 1e-9 && (s[2].1 - 0.8).abs() < 1e-9);
        assert!(fair(&fine));
        // A page starved below its share, however the others do.
        let starved = [window([414, 120, 60], 420, 60.0)];
        assert!(!fair(&starved), "2 of 3 a second");
        // A camera slower than a page asks: the page held to the camera's rate.
        let slow = [window([120, 120, 60], 120, 60.0)];
        let s = shares(&slow).unwrap();
        assert!((s[1].1 - 1.6).abs() < 1e-9, "{s:?}");
        assert!(fair(&slow));
        // Just at its share passes; just under doesn't.
        assert!(fair(&[window([336, 144, 48], 420, 60.0)]));
        assert!(!fair(&[window([336, 144, 47], 420, 60.0)]));
        // No window: nothing measured, which doesn't pass.
        assert_eq!(shares(&[]), None);
        assert!(!fair(&[]));
    }

    #[test]
    fn the_pages_are_said_against_the_cameras_rate() {
        // The camera at 10 a second for 5 s; each page exactly at its share.
        let load = Load::default();
        load.windows
            .lock()
            .unwrap()
            .push(window([40, 12, 4], 50, 5.0));
        let said = said(&load);
        assert!(
            said.contains("the camera gave 10.00 frames a second"),
            "{said}"
        );
        assert!(said.contains("asking all, 8.00 (at least 8.00)"), "{said}");
        assert!(said.contains("asking 3, 2.40 (at least 2.40)"), "{said}");
        assert!(said.contains("asking 1, 0.80 (at least 0.80)"), "{said}");
        assert!(!said.contains("short"), "at its share exactly: {said}");
        // One frame fewer to the page asking 3, and it is short.
        load.windows.lock().unwrap()[0].pages[1] = 11;
        let said = super::said(&load);
        assert!(
            said.contains("asking 3, 2.20 (at least 2.40, **short**)"),
            "{said}"
        );
        // No window measured.
        load.windows.lock().unwrap().clear();
        assert!(super::said(&load).contains("no window"));
    }

    #[test]
    fn the_pages_ask_their_rates_in_the_query() {
        assert_eq!(query(None), "");
        assert_eq!(query(Some(3.0)), "&max_rate=3");
        assert_eq!(query(Some(0.5)), "&max_rate=0.5");
    }

    #[test]
    fn the_configuration_is_the_instruments_on_the_soaks_port() {
        let shipped =
            "[server]\nport = 8310\n[camera]\ndriver = \"tucsen\"\n[stage]\ndriver = \"virtual\"\n";
        let text = config(shipped, Path::new("/w"), Path::new("/tmp/s"), 41_234).unwrap();
        assert!(text.contains("[server]\nport = 41234\n"), "{text}");
        assert!(
            !text.contains("port = 0") && !text.contains("8310"),
            "{text}"
        );
        assert!(text.contains("driver = \"tucsen\""), "{text}");
        assert!(text.contains("dry_run = true"), "{text}");
        // A port elsewhere is left alone.
        let other = config(
            "[server]\nport = 8310\n[proxy]\nport = 9\n",
            Path::new("/w"),
            Path::new("/tmp/s"),
            5,
        )
        .unwrap();
        assert!(
            other.contains("port = 5\n") && other.contains("[proxy]\nport = 9"),
            "{other}"
        );
    }
}
