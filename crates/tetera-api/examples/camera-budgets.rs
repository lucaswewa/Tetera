//! The real camera's budgets (P5.06a, plan §6.15): the MIChrome 20 through Tucsen's SDK, beside
//! the virtual stage, over this PC's USB link, as `cargo xtask perf --camera` measures them.
//!
//! - **The recorder:** mode 0 at 8 bits, the most frames a second and the most bytes, every frame
//!   onto the scratch disk through the recorder, a byte a sample, for 10 minutes. Each segment
//!   is deleted once the next is begun, so the disk holds two of them, not the run's 90 GB.
//!   Before it, the mode streams for 10 s, as a session's first stream in mode 0 drops frames
//!   for its first seconds (P5.01b).
//! - **The preview,** in modes 0 and 1 at 8 bits, its stream to a client that acknowledges each
//!   frame at once, as a page that keeps up does: each frame's time from its exposure's end,
//!   estimated, to its receipt; that less the readout, from the frame's arrival; and the share
//!   of the camera's frames the client got.
//!
//! - **Three pages at once** in mode 0 (P5.06b), asking all the camera's frames, three a second
//!   and one: each one's share of what it asked, or of the camera's rate if less; each
//!   session's stages; and the frames copied to the GPU once for all three.
//!
//! The camera's rate is the one this link gives: the SDK lengthens each row for the link it
//! measures at the open, and every mode carries about 130 MB/s since 2026-12-17 (P5.03a″).
//!
//! Run it with `TETERA_TUCSEN=1 cargo run --release -p tetera-api --features cuda --example
//! camera-budgets`; `-- --smoke` records for 20 s and previews each mode for 5 s. Without
//! `TETERA_TUCSEN=1` it opens no camera, and says so.

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tetera_acquire::protocol::Header;
use tetera_acquire::{FrameBus, Recorder, RecorderOptions};
use tetera_api::instrument::{
    CameraDriver, CameraTable, Instrument, ObjectivesConfig, SimulatorConfig, StageTable,
};
use tetera_api::server::{Options, Roots, build_from};
use tetera_core::{Clock, Frame, SystemClock};
use tetera_hal::camera::{Camera, CameraConfig, CameraEvent, DropReason};
use tetera_tucsen::capabilities::ROWS_A_FRAME;
use tokio_tungstenite::tungstenite::Message;

/// The exposure throughout, ms: far shorter than a readout, so the readout sets the rate.
const EXPOSURE_MS: f64 = 0.5;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let smoke = std::env::args().any(|a| a == "--smoke");
    if !tetera_tucsen::tests_enabled() {
        println!("No camera asked for (TETERA_TUCSEN=1 asks): nothing measured.");
        if smoke {
            println!("\nsmoke: ok");
        }
        return Ok(());
    }
    let (recording, previewing) = if smoke {
        (Duration::from_secs(20), Duration::from_secs(5))
    } else {
        (Duration::from_secs(600), Duration::from_secs(60))
    };
    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/camera-budgets");
    let _ = std::fs::remove_dir_all(&out);
    let opened = Instant::now();
    let instrument = Arc::new(Instrument::open(
        &CameraTable {
            driver: CameraDriver::Tucsen,
            ..CameraTable::default()
        },
        &StageTable::default(),
        &out.join("data/settings/tucsen"),
        &SimulatorConfig {
            gpu: cfg!(feature = "cuda"),
            ..SimulatorConfig::default()
        },
        &ObjectivesConfig::default(),
    )?);
    let camera = instrument.camera.clone();
    let model = camera.capabilities().model;
    println!(
        "The camera \"{model}\", opened in {:.1} s; the preview on the {}.",
        opened.elapsed().as_secs_f64(),
        instrument.compute().backend
    );
    record(camera.as_ref(), &out.join("scratch/log"), recording)?;
    preview(instrument, &out, previewing).await?;
    let _ = std::fs::remove_dir_all(&out);
    if smoke {
        println!("\nsmoke: ok");
    }
    Ok(())
}

/// The camera configured for `mode` at 8 bits, the exposure short and the gain the least.
fn configure(camera: &dyn Camera, mode: u32) -> anyhow::Result<CameraConfig> {
    let config = CameraConfig {
        mode,
        bit_depth: 8,
        exposure: Duration::from_secs_f64(EXPOSURE_MS / 1e3),
        gain: 0.0,
        roi: None,
        ..camera.config()
    };
    camera.configure(&config)?;
    Ok(camera.config())
}

/// Mode 0 into the recorder for `span`, each finished segment deleted as the next begins; what
/// it kept, against what the camera made.
fn record(camera: &dyn Camera, dir: &Path, span: Duration) -> anyhow::Result<()> {
    let config = configure(camera, 0)?;
    let layout = camera.capabilities().layout(&config)?;
    let mode = &camera.capabilities().modes[0];
    let rate = mode.fps(8);
    // The session's first stream in mode 0 drops frames for a few seconds (P5.01b).
    camera.start(Arc::new(|frame: Frame| drop(frame)))?;
    std::thread::sleep(Duration::from_secs(10));
    camera.stop()?;
    let sensor_mb = f64::from(layout.width) * f64::from(layout.height) / 1e6;
    println!(
        "\nThe recorder: mode 0, {} × {} at 8 bits, {sensor_mb:.1} MB a frame as the log keeps it; the readout's {rate:.2} fps on this link, {:.0} MB/s, for {:.0} s.",
        layout.width,
        layout.height,
        rate * sensor_mb,
        span.as_secs_f64()
    );
    let bus = FrameBus::new();
    let recorder = Recorder::start(
        &bus,
        dir,
        layout.format,
        layout.width,
        layout.height,
        RecorderOptions::default(),
    )?;
    let events = camera.subscribe();
    let started = Instant::now();
    camera.start(bus.clone())?;
    let mut said = 0;
    let mut deleted = 0;
    // The driver's drops, by their reason, and when each was heard, to the half second.
    let mut dropped = std::collections::BTreeMap::<String, u64>::new();
    let mut when = Vec::new();
    let mut hear = |at: f64| {
        for event in events.try_iter() {
            if let CameraEvent::Dropped { count, reason } = event {
                *dropped.entry(format!("{reason:?}")).or_default() += count;
                when.push(format!("{count} {reason:?} by {at:.1} s"));
            }
        }
    };
    while started.elapsed() < span {
        std::thread::sleep(Duration::from_millis(500));
        hear(started.elapsed().as_secs_f64());
        deleted += finished(dir)?;
        let minute = started.elapsed().as_secs() / 60;
        if minute > said {
            said = minute;
            println!(
                "  {minute} min: {} frames published, {deleted} segments done with",
                bus.published()
            );
        }
    }
    camera.stop()?;
    let seconds = started.elapsed().as_secs_f64();
    hear(seconds);
    if !when.is_empty() {
        println!("  the driver's drops: {}.", when.join(", "));
    }
    let why = if dropped.is_empty() {
        "none".to_string()
    } else {
        dropped
            .iter()
            .map(|(reason, n)| format!("{n} {reason}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let published = bus.published();
    let stats = recorder.stop()?;
    let made = stats.frames + stats.missing;
    let kept = 100.0 * stats.frames as f64 / made.max(1) as f64;
    let rate = stats.frames as f64 / seconds;
    println!(
        "  kept {} of the {made} frames the camera made ({published} published), {:.2} fps: {:.0} MB/s of the sensor's, {:.0} MB/s written; {} missing, the driver's drops {why}; the camera held {} times; {} segments deleted as it went.",
        stats.frames,
        rate,
        rate * sensor_mb,
        stats.rate() / 1e6,
        stats.missing,
        stats.waits,
        deleted + finished(dir)?
    );
    for reason in [
        DropReason::NoBuffer,
        DropReason::Missed,
        DropReason::Broken,
        DropReason::Malformed,
    ] {
        let name = format!("{reason:?}");
        println!(
            "perf: camera.tucsen.recorder.dropped.{} {} frames",
            name.to_lowercase(),
            dropped.get(&name).copied().unwrap_or(0)
        );
    }
    // `cargo xtask perf --camera` reads them. The sensor's data, the budget's, is the rate
    // the recorder kept up with when it kept every frame, the camera never held.
    let kept_up = stats.missing == 0 && stats.waits == 0 && stats.frames == published;
    println!("perf: camera.tucsen.recorder.kept {kept:.2} %");
    println!(
        "perf: camera.tucsen.recorder.sustained {:.1} MB/s",
        if kept_up { rate * sensor_mb } else { 0.0 }
    );
    println!(
        "perf: camera.tucsen.recorder.written {:.1} MB/s",
        stats.rate() / 1e6
    );
    println!("perf: camera.tucsen.recorder.rate {rate:.3} fps");
    Ok(())
}

/// Deletes each segment of the log in `dir` but the last two, the one being written and the
/// one before, which is closed as the next opens. How many.
fn finished(dir: &Path) -> anyhow::Result<usize> {
    let mut segments: Vec<_> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("segment-") && n.ends_with(".bin"))
        })
        .collect();
    segments.sort();
    let done = segments.len().saturating_sub(2);
    for path in &segments[..done] {
        std::fs::remove_file(path)?;
    }
    Ok(done)
}

/// The server on a loopback port, and its preview's stream in modes 0 and 1 for `span` each.
async fn preview(instrument: Arc<Instrument>, out: &Path, span: Duration) -> anyhow::Result<()> {
    let uploads = instrument.uploads.clone();
    let service = build_from(
        instrument,
        Roots::make(out.join("data"), out.join("scratch"))?,
        Options::default(),
    )?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let serving = tokio::spawn(service.serve(listener, async {
        let _ = stopped.await;
    }));
    for mode in [0u32, 1] {
        http(addr, "PUT", "/camera/bit_depth", Some(json!(8))).await?;
        http(addr, "PUT", "/camera/mode", Some(json!(mode))).await?;
        http(addr, "PUT", "/camera/exposure", Some(json!(EXPOSURE_MS))).await?;
        http(addr, "PUT", "/camera/gain", Some(json!(0.0))).await?;
        http(addr, "POST", "/camera/start_streaming", None).await?;
        // Its first frames, while the stream settles, aren't counted.
        tokio::time::sleep(Duration::from_secs(2)).await;
        let before = http(addr, "GET", "/camera/frames", None).await?;
        // Midway, the session's stages, each the mean over the last second.
        let stages = async {
            tokio::time::sleep(span / 2).await;
            http(addr, "GET", "/preview/sessions", None).await
        };
        let (got, stages) = tokio::join!(client(addr, span, None), stages);
        let (got, stages) = (got?, stages?);
        let mean = &stages[0]["stats"]["mean"];
        let after = http(addr, "GET", "/camera/frames", None).await?;
        let last = http(addr, "GET", "/camera/last_frame", None).await?;
        http(addr, "POST", "/camera/stop_streaming", None).await?;
        let delivered = after["delivered"].as_u64().unwrap_or(0) as f64
            - before["delivered"].as_u64().unwrap_or(0) as f64;
        let readout = last["line_time"].as_f64().unwrap_or(0.0) * ROWS_A_FRAME;
        let size = format!("{} × {}", last["roi"]["width"], last["roi"]["height"]);
        let rate = delivered / got.seconds;
        let share = 100.0 * got.frames as f64 / delivered.max(1.0);
        let mut l = got.latencies.clone();
        l.sort_by(f64::total_cmp);
        let at = |q: f64| {
            l.get(((l.len() as f64 - 1.0) * q).round() as usize)
                .copied()
                .unwrap_or(f64::NAN)
        };
        println!(
            "\nThe preview in mode {mode}, {size} at 8 bits: the camera {rate:.2} fps, {:.0} ms a readout; the client got {} frames in {:.1} s, {share:.1} % of the camera's; exposure end to receipt {:.0} ms median, {:.0} ms at the 95th percentile, {:.0} ms the most; from the frame's arrival, {:.0} and {:.0} ms; its times estimated: {}.",
            readout,
            got.frames,
            got.seconds,
            at(0.5),
            at(0.95),
            at(1.0),
            at(0.5) - readout,
            at(0.95) - readout,
            last["times_estimated"]
        );
        let stage = |name: &str| mean[name].as_f64().unwrap_or(f64::NAN);
        println!(
            "Its session's stages, the mean over a second midway: the frame to a mosaic {:.1} ms, the ISP {:.1} ms, the JPEG {:.1} ms, {:.1} ms in all.",
            stage("convert"),
            stage("isp"),
            stage("jpeg"),
            stage("total")
        );
        let key = format!("camera.tucsen.preview.mode{mode}");
        for name in ["convert", "isp", "jpeg", "total"] {
            println!("perf: {key}.stage.{name} {:.3} ms", stage(name));
        }
        println!("perf: {key}.median {:.3} ms", at(0.5));
        println!("perf: {key}.p95 {:.3} ms", at(0.95));
        println!("perf: {key}.after_readout.p95 {:.3} ms", at(0.95) - readout);
        println!("perf: {key}.share {share:.2} %");
        println!("perf: camera.tucsen.rate.mode{mode}.8bit {rate:.3} fps");
    }
    pages(addr, &uploads, span).await?;
    let _ = stop.send(());
    serving.await??;
    Ok(())
}

/// The rate each of three pages asks at once, a second: none, all the camera's frames.
const PAGES: [Option<f64>; 3] = [None, Some(3.0), Some(1.0)];

/// Three pages at once in mode 0 for `span` (P5.06b): each one's frames against what it asked,
/// or the camera's rate if less; each session's stages; and the frames `uploads` copied to the
/// GPU once for all three.
async fn pages(
    addr: SocketAddr,
    uploads: &tetera_acquire::preview::Uploads,
    span: Duration,
) -> anyhow::Result<()> {
    for (path, value) in [
        ("/camera/bit_depth", json!(8)),
        ("/camera/mode", json!(0)),
        ("/camera/exposure", json!(EXPOSURE_MS)),
        ("/camera/gain", json!(0.0)),
    ] {
        http(addr, "PUT", path, Some(value)).await?;
    }
    http(addr, "POST", "/camera/start_streaming", None).await?;
    tokio::time::sleep(Duration::from_secs(2)).await;
    let before = http(addr, "GET", "/camera/frames", None).await?;
    let copied = uploads.counts();
    let stages = async {
        tokio::time::sleep(span / 2).await;
        http(addr, "GET", "/preview/sessions", None).await
    };
    let (a, b, c, stages) = tokio::join!(
        client(addr, span, PAGES[0]),
        client(addr, span, PAGES[1]),
        client(addr, span, PAGES[2]),
        stages
    );
    let (got, stages) = ([a?, b?, c?], stages?);
    let after = http(addr, "GET", "/camera/frames", None).await?;
    let (made, shared) = uploads.counts();
    http(addr, "POST", "/camera/stop_streaming", None).await?;
    let delivered = after["delivered"].as_u64().unwrap_or(0) as f64
        - before["delivered"].as_u64().unwrap_or(0) as f64;
    let camera = delivered / got[0].seconds;
    let isp: Vec<String> = stages
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .map(|s| {
            format!(
                "{:.1}",
                s["stats"]["mean"]["isp"].as_f64().unwrap_or(f64::NAN)
            )
        })
        .collect();
    let each: Vec<String> = PAGES
        .iter()
        .zip(&got)
        .map(|(asked, got)| {
            let rate = got.frames as f64 / got.seconds;
            let wanted = asked.map_or(camera, |r| r.min(camera));
            let name = asked.map_or("all".to_string(), |r| format!("{r}"));
            println!(
                "perf: camera.tucsen.preview.pages.share.{name} {:.2} %",
                100.0 * rate / wanted
            );
            format!(
                "asking {name}, {rate:.2} fps ({:.0} %)",
                100.0 * rate / wanted
            )
        })
        .collect();
    println!(
        "\nThree pages at once in mode 0: the camera {camera:.2} fps; the page {}. Each session's ISP {} ms, the mean over a second midway; the frames copied to the GPU {}, taken again by another session {}.",
        each.join("; the page "),
        isp.join(", "),
        made - copied.0,
        shared - copied.1
    );
    Ok(())
}

/// What the client got.
struct Got {
    frames: usize,
    seconds: f64,
    /// From each frame's exposure's end to its receipt, ms, the clocks' disagreement taken out.
    latencies: Vec<f64>,
}

/// A client of the preview's stream that acknowledges each frame as it comes, for `span`, at
/// `max_rate` a second at most, if asked.
async fn client(addr: SocketAddr, span: Duration, max_rate: Option<f64>) -> anyhow::Result<Got> {
    let (mut socket, _) =
        tokio_tungstenite::connect_async(format!("ws://{addr}/preview/stream")).await?;
    let mut state = json!({"width": 1_280, "height": 853, "quality": 80});
    if let Some(rate) = max_rate {
        state["max_rate"] = rate.into();
    }
    socket.send(Message::text(state.to_string())).await?;
    // As `preview-stream`'s: the server's times on its clock's mapping to UTC, the receipts on
    // this one's, each mapped once; the least gap between a receipt and its sending is their
    // disagreement, and the shortest trip, a fraction of a millisecond here (ADR-0019).
    let receipts = SystemClock::new();
    let mut times = Vec::new();
    let started = Instant::now();
    while started.elapsed() < span {
        let Ok(Some(message)) = tokio::time::timeout(Duration::from_secs(5), socket.next()).await
        else {
            anyhow::bail!("no frame within 5 s");
        };
        let Message::Binary(bytes) = message? else {
            continue;
        };
        let (header, _jpeg) = Header::parse(&bytes)?;
        let now = receipts.utc(receipts.now()).unix_nanos() / 1_000;
        times.push((now, header.sent_utc_us, header.exposure_end_utc_us));
        let mut ack = state.clone();
        ack["ack"] = header.seq.into();
        socket.send(Message::text(ack.to_string())).await?;
    }
    let seconds = started.elapsed().as_secs_f64();
    socket.close(None).await?;
    let offset = times.iter().map(|(r, s, _)| r - s).min().unwrap_or(0);
    Ok(Got {
        frames: times.len(),
        seconds,
        latencies: times
            .iter()
            .map(|(received, _, end)| (received - offset - end) as f64 / 1e3)
            .collect(),
    })
}

/// `method path`, with `body` as JSON, over a plain socket: the answer's body as JSON, or null.
async fn http(
    addr: SocketAddr,
    method: &str,
    path: &str,
    body: Option<Value>,
) -> anyhow::Result<Value> {
    let body = body.map(|b| b.to_string()).unwrap_or_default();
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let path = path.to_string();
    tokio::task::spawn_blocking(move || {
        let mut s = std::net::TcpStream::connect(addr)?;
        s.write_all(request.as_bytes())?;
        let mut answer = String::new();
        s.read_to_string(&mut answer)?;
        let (head, body) = answer.split_once("\r\n\r\n").unwrap_or((&answer, ""));
        anyhow::ensure!(head.starts_with("HTTP/1.1 2"), "{path}: {head}\n{body}");
        Ok(serde_json::from_str(body).unwrap_or(Value::Null))
    })
    .await?
}
