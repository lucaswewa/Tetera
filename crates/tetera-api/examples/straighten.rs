//! Captures straightened (P5.06d, ADR-0047): the server on a loopback port, the virtual camera
//! vibrating as the real one does, ±0.6 µm along its rows and ±0.35 µm along its columns at
//! 50 Hz, a quarter turn apart, and a burst and a scan taken with `straighten`. For each: the
//! two datasets it made, how many frames were straightened, and how much of the ripple is left
//! of what the camera was given, told by each frame's own metadata. For frames of one field,
//! the images are measured too, without the straightener: strips of each registered against the
//! first frame's, in the raw and in the straightened, how far they move in all and at the
//! vibration's frequency.
//!
//! Run it with `cargo run --release -p tetera-api --features cuda --example straighten`;
//! `-- --smoke` runs a small sensor on the CPU, and fails unless every frame was straightened
//! and under a fifth of the ripple is left. `TETERA_TUCSEN=1` and `-- --camera` run it on the
//! MIChrome 20 instead, its exposure 1 ms, whatever is under it, the scan's stage a virtual one:
//! the real vibration, without a truth to measure it against.

use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tetera_api::instrument::{
    CameraDriver, CameraTable, Instrument, ObjectivesConfig, SensorSize, SimulatorConfig,
    StageTable, VibrationConfig,
};
use tetera_api::server::{Roots, build};
use tetera_core::frame::meta::{FrameMeta, Straightening};
use tetera_imaging::register::Correlator;
use tetera_store::{DatasetReader, Samples, Store};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let smoke = std::env::args().any(|a| a == "--smoke");
    let real = std::env::args().any(|a| a == "--camera");
    anyhow::ensure!(
        !real || tetera_tucsen::tests_enabled(),
        "--camera opens the MIChrome 20, which TETERA_TUCSEN=1 allows"
    );
    let vibration = VibrationConfig::default();
    let scratch = std::env::temp_dir().join(format!("tetera-straighten-{}", std::process::id()));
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
    let compute = instrument.compute().clone();
    println!(
        "The camera: {} ({} × {}), vibrating.",
        instrument.camera.capabilities().model,
        compute.sensor[0],
        compute.sensor[1]
    );
    let roots = Roots::make(scratch.join("data"), scratch.join("scratch"))?;
    let service = build(Arc::new(instrument), roots)?;
    let store = service.store().clone();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let serving = tokio::spawn(service.serve(listener, async move {
        let _ = stopped.await;
    }));
    invoke(addr, "/datasets/create_project", json!({"name": "Example"})).await?;
    if !real {
        // Where the default section is dense.
        let here = http(addr, "GET", "/stage/position", None).await?;
        let to = json!({"x": 5_000.0, "y": 8_000.0, "z": here["z"]});
        invoke(addr, "/stage/move_to", to).await?;
    }
    // As a slide is taken; the camera's, as the vibration was measured at.
    let exposure = if real { 1.0 } else { 25.0 };
    let count = if smoke { 12 } else { 24 };
    // Tiles of a few fields; or, the camera's field staying where it is, planes of one.
    let field = compute.sensor.map(|n| f64::from(n) * 2.4 / 20.0);
    let pattern = if real {
        json!({"kind": "z_around", "planes": 9, "step": 1.0})
    } else {
        json!({
            "kind": "snake", "overlap": 0.1,
            "x0": 5_000.0 - field[0] / 2.0, "x1": 5_000.0 + 1.3 * field[0],
            "y0": 8_000.0 - field[1] / 2.0, "y1": 8_000.0 + 1.3 * field[1],
        })
    };
    let truth = (!real).then(|| vibration.vibration());
    let mut failed = Vec::new();
    for (name, path, asked, one_field) in [
        (
            "burst",
            "/capture/capture",
            json!({"kind": {"kind": "burst", "count": count}}),
            true,
        ),
        ("scan", "/scan/scan", json!({ "pattern": pattern }), real),
    ] {
        let mut asked = asked;
        asked["project"] = "Example".into();
        asked["name"] = format!("a {name}").into();
        asked["exposure_ms"] = exposure.into();
        asked["straighten"] = true.into();
        let began = Instant::now();
        let job = finished(addr, invoke(addr, path, asked).await?).await?;
        let result = &job["result"];
        let s = &result["straightened"];
        println!(
            "\nA {name}, in {:.1} s: {} frames in \"{}\", {} straightened, {} left as they came; the raw in \"{}\".",
            began.elapsed().as_secs_f64(),
            result["dataset"]["frames"],
            result["dataset"]["name"].as_str().unwrap_or_default(),
            s["moved"],
            s["left"],
            s["raw"]["name"].as_str().unwrap_or_default(),
        );
        let ids = [&result["dataset"]["id"], &s["raw"]["id"]].map(|v| v.as_str().unwrap_or(""));
        let (straight, raw) = (store.read(ids[0])?, store.read(ids[1])?);
        let under = told(&straight, truth);
        if s["left"] != 0 || under.is_some_and(|left| left >= 0.2 || left.is_nan()) {
            failed.push(name);
        }
        if one_field {
            measured(&store, ids[0], &straight, &raw)?;
        }
    }
    let _ = stop.send(());
    serving.await??;
    let _ = std::fs::remove_dir_all(&scratch);
    if smoke {
        anyhow::ensure!(
            failed.is_empty(),
            "{failed:?}: a frame left as it came, or a fifth of the ripple or more"
        );
        println!("\nsmoke: ok");
    }
    Ok(())
}

/// Prints what each frame of `straight` says was done with it; and, against `truth`, the
/// simulator's, how much of the ripple is left, rms over all their rows, of the whole.
fn told(straight: &DatasetReader, truth: Option<tetera_sim::Vibration>) -> Option<f64> {
    let rows = straight.metadata().spec.height;
    let (mut left, mut whole) = (0.0, 0.0);
    for (i, meta) in straight.metadata().frames.iter().enumerate() {
        let ripple = match meta.straightened {
            Some(Straightening::Moved(ripple)) => ripple,
            other => {
                println!("  frame {i}: {other:?}");
                continue;
            }
        };
        let [x, y] = ripple.amplitude();
        let line = meta.line_time.unwrap_or_default();
        let mut said = format!("{x:.2} × {y:.2} px at {:.2} Hz", ripple.frequency);
        if let Some(vibration) = truth {
            let (mut off, mut all) = (0.0, 0.0);
            for row in 0..rows {
                let at = meta.midpoint().as_duration() + line * row;
                // 2.4 µm sites at 20×, as true as the defaults' truths have it.
                let given = vibration
                    .at(at.as_secs_f64())
                    .map(|um| um * 20.0 * 1.006 / 2.4);
                let found = ripple.at(line, f64::from(row));
                off += (0..2).map(|a| (found[a] - given[a]).powi(2)).sum::<f64>();
                all += given.iter().map(|g| g * g).sum::<f64>();
            }
            said += &format!(", {:.0} % left", 100.0 * (off / all).sqrt());
            left += off;
            whole += all;
        }
        println!("  frame {i}: {said}");
    }
    truth.map(|_| {
        let share = (left / whole).sqrt();
        println!("  {:.1} % of the ripple is left, rms", 100.0 * share);
        share
    })
}

/// Prints how far strips of the frames of `straight` and of `raw`, all of one field, move
/// against their first frame's: in all, and at the vibration's frequency.
fn measured(
    store: &Store,
    id: &str,
    straight: &DatasetReader,
    raw: &DatasetReader,
) -> anyhow::Result<()> {
    let frames = &straight.metadata().frames;
    let Some((line, frequency)) = frames.iter().find_map(|m| match m.straightened {
        Some(Straightening::Moved(r)) => Some((m.line_time?.as_secs_f64(), r.frequency)),
        _ => None,
    }) else {
        return Ok(());
    };
    // Five strips or more to a cycle, each a dozen of the grey's rows or more.
    let rows = ((1.0 / (5.0 * frequency * line)) as usize / 2).max(12);
    let mut said = Vec::new();
    for read in [raw, straight] {
        let (all, at) = moving(read, frames, rows, line * frequency)?;
        said.push((all, at));
    }
    let ([r, s], [rf, sf]) = ([said[0].0, said[1].0], [said[0].1, said[1].1]);
    println!(
        "  strips against the first frame's: {r:.2} px rms in the raw, {s:.2} straightened, {:.0} %; at {frequency:.1} Hz {rf:.2} and {sf:.2}, {:.1} %",
        100.0 * s / r,
        100.0 * sf / rf
    );
    let about = store.about(id)?;
    println!("  the dataset names its raw: {:?}", about.raw);
    Ok(())
}

/// How far the strips of `read`'s frames, `rows` of the grey tall, move against its first
/// frame's, sensor pixels, rms, each frame's mean left out: in all; and as a sine of `cycles` a
/// sensor row.
fn moving(
    read: &DatasetReader,
    frames: &[FrameMeta],
    rows: usize,
    cycles: f64,
) -> anyhow::Result<(f64, f64)> {
    let spec = &read.metadata().spec;
    let (w, h) = (spec.width as usize / 2, spec.height as usize / 2);
    let grey = |i: u64| -> anyhow::Result<Vec<f32>> {
        let sites: Vec<f32> = match read.read(i)? {
            Samples::U8(s) => s.iter().map(|&v| f32::from(v)).collect(),
            Samples::U16(s) => s.iter().map(|&v| f32::from(v)).collect(),
        };
        let site = |x: usize, y: usize| sites[y * 2 * w + x];
        Ok((0..w * h)
            .map(|p| {
                let (x, y) = (2 * (p % w), 2 * (p / w));
                site(x, y) + site(x + 1, y) + site(x, y + 1) + site(x + 1, y + 1)
            })
            .collect())
    };
    let first = grey(0)?;
    let mut correlator = Correlator::new(w, rows)?;
    let (mut all, mut sine, mut n) = (0.0, 0.0, 0usize);
    for i in 1..frames.len() as u64 {
        let frame = grey(i)?;
        let mut shifts = Vec::new();
        for k in 0..h / rows {
            let strip = k * rows * w..(k + 1) * rows * w;
            let c = correlator.correlate(&first[strip.clone()], &frame[strip])?;
            // One with too little in it to register says anything.
            if c.shift.iter().all(|s| s.abs() < 10.0) {
                let middle = (2 * k * rows + rows) as f64;
                shifts.push((middle, c.shift.map(|s| 2.0 * s)));
            }
        }
        if shifts.len() < 6 {
            continue;
        }
        for axis in 0..2 {
            let of: Vec<(f64, f64)> = shifts.iter().map(|(y, s)| (*y, s[axis])).collect();
            let mean = of.iter().map(|(_, s)| s).sum::<f64>() / of.len() as f64;
            all += of.iter().map(|(_, s)| (s - mean).powi(2)).sum::<f64>() / of.len() as f64;
            // The sine's part and the cosine's, over many cycles, each by its own mean.
            let part = |f: fn(f64) -> f64| {
                let sum = of
                    .iter()
                    .map(|(y, s)| (s - mean) * f(std::f64::consts::TAU * cycles * y))
                    .sum::<f64>();
                2.0 * sum / of.len() as f64
            };
            sine += (part(f64::sin).powi(2) + part(f64::cos).powi(2)) / 2.0;
        }
        n += 1;
    }
    anyhow::ensure!(n > 0, "no frame's strips registered");
    Ok(((all / n as f64).sqrt(), (sine / n as f64).sqrt()))
}

/// `job` followed to its end: an error if it didn't succeed.
async fn finished(addr: SocketAddr, job: Value) -> anyhow::Result<Value> {
    loop {
        let now = invoke(addr, "/jobs/get", json!({ "id": job["id"] })).await?;
        match now["state"].as_str() {
            Some("succeeded") => return Ok(now),
            Some("failed" | "cancelled") => anyhow::bail!("the job ended {now}"),
            _ => tokio::time::sleep(Duration::from_millis(50)).await,
        }
    }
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
