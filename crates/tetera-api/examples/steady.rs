//! The live view steadied (P5.06c): the server on a loopback port, the virtual camera vibrating
//! as the real one does, ±0.6 µm along its rows and ±0.35 µm along its columns at 50 Hz, a
//! quarter turn apart, and two pages of the preview at once, one steadied and one not. In the
//! live mode, binned 2 × 2, and then in mode 0, each page decodes every frame it gets and
//! registers three strips of it, top, middle and bottom, against the frame before: the shake
//! it sees, as the rms of their shifts. The steadied page says too when its frames came
//! straight, and what the steadier measured against what the camera was given; the server's
//! sessions, the steadier's time.
//!
//! Run it with `cargo run --release -p tetera-api --features cuda --example steady`; `-- --smoke`
//! runs a small sensor on the CPU briefly, and fails unless each mode's steadied shake is under
//! a fifth of the raw. `TETERA_TUCSEN=1` and `-- --camera` run it on the MIChrome 20 instead, its
//! exposure 1 ms, as the vibration was measured at (P5.06c), whatever is under it: the real
//! vibration, without a truth to measure it against.

use futures_util::{SinkExt, StreamExt};
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tetera_acquire::protocol::Header;
use tetera_api::instrument::{
    CameraDriver, CameraTable, Instrument, ObjectivesConfig, SensorSize, SimulatorConfig,
    StageTable, VibrationConfig,
};
use tetera_api::server::{Roots, build};
use tetera_imaging::register::{Plane, phase_correlate};
use tetera_imaging::steady::State;
use tokio_tungstenite::tungstenite::Message;

/// What a page got.
struct Got {
    frames: usize,
    seconds: f64,
    /// Each pair of frames' strips' shifts, preview pixels, x and y.
    shifts: Vec<[f64; 2]>,
    /// From the first frame to the first straightened one, and frames.
    straight: Option<(f64, usize)>,
    /// What the steadier said of the last frame.
    last: Option<tetera_imaging::steady::Measure>,
    /// The preview's size over the frame's.
    scale: f64,
}

impl Got {
    /// The rms of the strips' shifts along x and y.
    fn shake(&self) -> [f64; 2] {
        if self.shifts.is_empty() {
            return [f64::NAN; 2];
        }
        let n = self.shifts.len() as f64;
        [0, 1].map(|a| (self.shifts.iter().map(|s| s[a] * s[a]).sum::<f64>() / n).sqrt())
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let smoke = std::env::args().any(|a| a == "--smoke");
    let real = std::env::args().any(|a| a == "--camera");
    anyhow::ensure!(
        !real || tetera_tucsen::tests_enabled(),
        "--camera opens the MIChrome 20, which TETERA_TUCSEN=1 allows"
    );
    let vibration = VibrationConfig::default();
    let scratch = std::env::temp_dir().join(format!("tetera-steady-{}", std::process::id()));
    let simulator = SimulatorConfig {
        gpu: if real { cfg!(feature = "cuda") } else { !smoke },
        sensor: if smoke && !real {
            SensorSize::Small
        } else {
            SensorSize::Auto
        },
        vibration: (!real).then_some(vibration),
        ..SimulatorConfig::default()
    };
    let instrument = if real {
        Instrument::open(
            &CameraTable {
                driver: CameraDriver::Tucsen,
                ..CameraTable::default()
            },
            &StageTable::default(),
            &scratch.join("data/settings/tucsen"),
            &simulator,
            &ObjectivesConfig::default(),
        )?
    } else {
        Instrument::new(&simulator, &ObjectivesConfig::default())?
    };
    let camera = instrument.camera.clone();
    let compute = instrument.compute().clone();
    let roots = Roots::make(scratch.join("data"), scratch.join("scratch"))?;
    let service = build(Arc::new(instrument), roots)?;
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let serving = tokio::spawn(service.serve(listener, async move {
        let _ = stopped.await;
    }));
    if real {
        println!(
            "The server at {addr}; the camera \"{}\", the preview on the {}.",
            camera.capabilities().model,
            compute.backend
        );
        http(addr, "PUT", "/camera/exposure", Some(json!(1.0))).await?;
    } else {
        println!(
            "The server at {addr}; the camera renders on the {} ({} × {}), vibrating {:?} µm at {} Hz.",
            compute.backend,
            compute.sensor[0],
            compute.sensor[1],
            vibration.amplitude_um,
            vibration.frequency_hz
        );
        // A field all tissue, the nearest the start, for the strips to register against: the
        // start's has glass at its edge.
        let field = compute.sensor.map(|n| f64::from(n) * 2.4 / 20.0);
        let here = http(addr, "GET", "/stage/position", None).await?;
        let start = [&here["x"], &here["y"], &here["z"]].map(|v| v.as_f64().unwrap_or(0.0));
        let [x, y] = tissue(addr, [start[0], start[1]], field).await?;
        invoke(
            addr,
            "/stage/move_to",
            json!({ "x": x, "y": y, "z": start[2] }),
        )
        .await?;
        println!(
            "The stage moved to ({x:.0}, {y:.0}) µm, a field of {:.0} × {:.0} µm all tissue.",
            field[0], field[1]
        );
    }
    let viewport = if smoke { (1_280, 853) } else { (1_600, 1_100) };
    let mut failed = Vec::new();
    for (mode, seconds) in [
        (1u32, if smoke { 3.0 } else { 8.0 }),
        (0, if smoke { 5.0 } else { 12.0 }),
    ] {
        http(addr, "PUT", "/camera/bit_depth", Some(json!(8))).await?;
        http(addr, "PUT", "/camera/mode", Some(json!(mode))).await?;
        let layout = camera.capabilities().layout(&camera.config())?;
        // The sensor's sites are 2.4 µm, binned in the mode.
        let pixel = 2.4 * f64::from(compute.sensor[0]) / f64::from(layout.width);
        // The objective is 20×, as true as nominal in the defaults' truths but for 0.6 %.
        let truth = (!real).then(|| vibration.amplitude_um.map(|um| um * 20.0 * 1.006 / pixel));
        invoke(addr, "/camera/start_streaming", json!({})).await?;
        let steadied = tokio::spawn(client(addr, true, viewport, layout.width, seconds));
        let raw = tokio::spawn(client(addr, false, viewport, layout.width, seconds));
        tokio::time::sleep(Duration::from_secs_f64(seconds * 0.8)).await;
        let sessions = http(addr, "GET", "/preview/sessions", None).await?;
        let (steadied, raw) = (steadied.await??, raw.await??);
        invoke(addr, "/camera/stop_streaming", json!({})).await?;
        let given = truth.map_or_else(
            || "the real one".to_string(),
            |t| {
                format!(
                    "{:.2} × {:.2} frame pixels at {} Hz",
                    t[0], t[1], vibration.frequency_hz
                )
            },
        );
        println!(
            "\nMode {mode}, {} × {}, previewed at {:.0} %; the vibration {given}:",
            layout.width,
            layout.height,
            raw.scale * 100.0,
        );
        for (name, got) in [("raw", &raw), ("steadied", &steadied)] {
            let [x, y] = got.shake().map(|v| v.abs());
            println!(
                "  {name}: {} frames in {:.1} s; frame to frame, the strips moved {x:.2} px along x and {y:.2} along y, rms",
                got.frames, got.seconds
            );
        }
        match steadied.straight {
            Some((s, n)) => println!("  straight after {s:.2} s, its {}th frame", n + 1),
            None => println!("  never straightened"),
        }
        if let Some(m) = steadied.last {
            println!(
                "  measured: {:?}, {:.2} × {:.2} frame pixels at {:.2} Hz",
                m.state, m.amplitude[0], m.amplitude[1], m.frequency
            );
        }
        for s in sessions.as_array().into_iter().flatten() {
            let steady = s["params"]["steady"].as_bool() == Some(true);
            println!(
                "  the {} session: {} previews, steadying {:.2} ms of {:.2} ms a frame",
                if steady { "steadied" } else { "raw" },
                s["stats"]["previews"],
                s["stats"]["mean"]["steady"].as_f64().unwrap_or(f64::NAN),
                s["stats"]["mean"]["total"].as_f64().unwrap_or(f64::NAN)
            );
            if steady {
                println!(
                    "perf: steady.mode{mode}.ms {:.3} ms",
                    s["stats"]["mean"]["steady"].as_f64().unwrap_or(f64::NAN)
                );
            }
        }
        let (r, s) = (raw.shake(), steadied.shake());
        let (r, s) = (r[0].hypot(r[1]), s[0].hypot(s[1]));
        println!("  the shake steadied to {:.0} % of the raw", 100.0 * s / r);
        // A shake not measured, NaN, fails too.
        let under = s < r / 5.0;
        if steadied.straight.is_none() || !under {
            failed.push(mode);
        }
    }
    let _ = stop.send(());
    serving.await??;
    let _ = std::fs::remove_dir_all(&scratch);
    if smoke {
        anyhow::ensure!(
            failed.is_empty(),
            "modes {failed:?}: never straight, or steadied to a fifth of the raw or more"
        );
        println!("\nsmoke: ok");
    }
    Ok(())
}

/// A page, steadied or not, `viewport` device pixels, for `seconds`, acknowledging each frame
/// at once; its frames' shake measured once it has done, after its first straight frame if
/// steadied, so the measuring doesn't slow it and its link isn't lowered. A pair of frames of
/// two sizes, as a lowered link makes, isn't measured.
async fn client(
    addr: SocketAddr,
    steady: bool,
    (width, height): (u32, u32),
    across: u32,
    seconds: f64,
) -> anyhow::Result<Got> {
    let (mut socket, _) =
        tokio_tungstenite::connect_async(format!("ws://{addr}/preview/stream")).await?;
    let state = json!({"width": width, "height": height, "quality": 92, "steady": steady});
    socket.send(Message::text(state.to_string())).await?;
    let started = Instant::now();
    let mut got = Got {
        frames: 0,
        seconds,
        shifts: Vec::new(),
        straight: None,
        last: None,
        scale: 1.0,
    };
    let mut kept = Vec::new();
    let mut first = None;
    while started.elapsed().as_secs_f64() < seconds {
        let Ok(Some(message)) = tokio::time::timeout(Duration::from_secs(10), socket.next()).await
        else {
            anyhow::bail!("no frame within 10 s");
        };
        let Message::Binary(bytes) = message? else {
            continue;
        };
        let (header, jpeg) = Header::parse(&bytes)?;
        let mut ack = state.clone();
        ack["ack"] = header.seq.into();
        socket.send(Message::text(ack.to_string())).await?;
        let at = *first.get_or_insert(Instant::now());
        got.scale = f64::from(header.width) / f64::from(across);
        got.last = header.steady;
        let measuring = !steady
            || got.straight.is_some()
            || header.steady.is_some_and(|m| m.state == State::Straight);
        if steady && got.straight.is_none() && measuring {
            got.straight = Some((at.elapsed().as_secs_f64(), got.frames));
        }
        got.frames += 1;
        if measuring {
            kept.push(jpeg.to_vec());
        }
    }
    got.seconds = started.elapsed().as_secs_f64();
    socket.close(None).await?;
    got.shifts = tokio::task::spawn_blocking(move || -> anyhow::Result<Vec<[f64; 2]>> {
        let mut shifts = Vec::new();
        let mut before: Option<[Plane; 3]> = None;
        for jpeg in &kept {
            let strips = strips(&tetera_imaging::jpeg::decode_rgb(jpeg)?)?;
            if let Some(was) = before
                .as_ref()
                .filter(|w| w[0].width == strips[0].width && w[0].height == strips[0].height)
            {
                for (a, b) in was.iter().zip(&strips) {
                    shifts.push(phase_correlate(a, b)?.shift);
                }
            }
            before = Some(strips);
        }
        Ok(shifts)
    })
    .await??;
    Ok(got)
}

/// The image's grey, in three strips of a quarter of its height, at its top, middle and bottom,
/// a sixteenth in from its edges.
fn strips(image: &tetera_imaging::Image<u8>) -> anyhow::Result<[Plane; 3]> {
    let (w, h) = (image.width() as usize, image.height() as usize);
    let data = image.data();
    let (inset, tall) = (w / 16, h / 4);
    let across = w - 2 * inset;
    let strip = |top: usize| {
        let values = (top..top + tall)
            .flat_map(|y| {
                data[3 * (y * w + inset)..3 * (y * w + inset + across)]
                    .as_chunks::<3>()
                    .0
                    .iter()
                    .map(|p| (f32::from(p[0]) + 2.0 * f32::from(p[1]) + f32::from(p[2])) / 4.0)
            })
            .collect();
        Plane::new(across, tall, values)
    };
    Ok([
        strip(h / 16)?,
        strip((h - tall) / 2)?,
        strip(h - h / 16 - tall)?,
    ])
}

/// The middle of the field `field` µm nearest `start`, on square rings a field apart, whose
/// ground truth is tissue all through, on a grid of some 30 points along its longer side.
async fn tissue(addr: SocketAddr, start: [f64; 2], field: [f64; 2]) -> anyhow::Result<[f64; 2]> {
    let apart = field[0].max(field[1]);
    for ring in 0i32..=20 {
        for i in -ring..=ring {
            for j in -ring..=ring {
                if i.abs().max(j.abs()) != ring {
                    continue;
                }
                let at = [
                    start[0] + apart * f64::from(i),
                    start[1] + apart * f64::from(j),
                ];
                let region = json!({
                    "x": [at[0] - field[0] / 2.0, at[0] + field[0] / 2.0],
                    "y": [at[1] - field[1] / 2.0, at[1] + field[1] / 2.0],
                });
                let truth = invoke(
                    addr,
                    "/simulation/ground_truth",
                    json!({ "region": region, "step": apart / 30.0, "nuclei": false }),
                )
                .await?;
                let mask: Vec<f64> = truth["tissue"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_f64)
                    .collect();
                if !mask.is_empty() && mask.iter().all(|t| *t > 0.99) {
                    return Ok(at);
                }
            }
        }
    }
    anyhow::bail!("no field within 20 of the start is all tissue")
}

/// Action `path` invoked with `body`, waited for: its output.
async fn invoke(addr: SocketAddr, path: &str, body: Value) -> anyhow::Result<Value> {
    let started = http(addr, "POST", path, Some(body)).await?;
    let href = started["href"]
        .as_str()
        .unwrap_or_default()
        .replace(&format!("http://{addr}"), "");
    loop {
        let now = http(addr, "GET", &href, None).await?;
        match now["status"].as_str() {
            Some("pending" | "running") => tokio::time::sleep(Duration::from_millis(10)).await,
            Some("completed") => return Ok(now["output"].clone()),
            _ => anyhow::bail!("{path}: {now}"),
        }
    }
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
