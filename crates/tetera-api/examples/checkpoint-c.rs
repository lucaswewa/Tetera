//! Checkpoint C's demo (P1.18c): calibrate 10× through the `calibration` Thing, autofocus,
//! and run a 5 × 5 scan, its dataset's pixel the calibrated one; over HTTP, as a client
//! would.
//!
//! - **Against the installed service:** `cargo run --release -p tetera-api --example
//!   checkpoint-c -- --url 127.0.0.1:8310`. It changes the instrument as a user would: the
//!   objective, the exposure, the slide, and a new calibration version and dataset.
//! - **On its own,** on the GPU: `cargo run --release -p tetera-api --features cuda
//!   --example checkpoint-c`; `-- --smoke` takes a small sensor on the CPU.

use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tetera_api::instrument::{Instrument, ObjectivesConfig, SensorSize, SimulatorConfig};
use tetera_api::{Roots, build};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let smoke = args.iter().any(|a| a == "--smoke");
    let url = args
        .iter()
        .position(|a| a == "--url")
        .and_then(|i| args.get(i + 1))
        .cloned();
    let began = Instant::now();
    let mut local = None;
    let addr: SocketAddr = match &url {
        Some(url) => url
            .trim_start_matches("http://")
            .trim_end_matches('/')
            .parse()?,
        None => {
            let simulator = SimulatorConfig {
                gpu: !smoke,
                sensor: if smoke {
                    SensorSize::Small
                } else {
                    SensorSize::Auto
                },
                ..SimulatorConfig::default()
            };
            let instrument = Arc::new(Instrument::new(&simulator, &ObjectivesConfig::default())?);
            let root =
                std::env::temp_dir().join(format!("tetera-checkpoint-c-{}", std::process::id()));
            let service = build(
                instrument,
                Roots::make(root.join("data"), root.join("scratch"))?,
            )?;
            let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
            let addr = listener.local_addr()?;
            let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
            let serving = tokio::spawn(service.serve(listener, async move {
                let _ = stopped.await;
            }));
            local = Some((stop, serving, root));
            addr
        }
    };
    let compute = get(addr, "/system/compute").await?;
    println!(
        "Tetera at {addr}: the camera on the {} ({} × {}).",
        compute["backend"].as_str().unwrap_or("?"),
        compute["sensor"][0],
        compute["sensor"][1]
    );

    // Calibrate 10×: the exposure first, then each routine, its slide loaded first.
    put(addr, "/objective/fitted", json!("10x")).await?;
    put(addr, "/camera/exposure", json!(5.0)).await?;
    let truths = get(addr, "/simulation/truths").await?;
    let ten = truths["objectives"]
        .as_array()
        .and_then(|o| o.iter().find(|o| o["name"] == "10x"))
        .cloned()
        .unwrap_or_default();
    println!("\nCalibrating 10× through the `calibration` Thing:");
    let frames = if smoke { 2 } else { 16 };
    let dark = job(addr, "/calibration/dark", json!({ "frames": frames })).await?;
    for r in dark["result"].as_array().into_iter().flatten() {
        println!(
            "  the dark, mode {} at {} bits: a level of {:.2}, {} hot pixels.",
            r["config"]["mode"],
            r["config"]["bit_depth"],
            r["mean"].as_f64().unwrap_or(0.0),
            r["hot"].as_array().map_or(0, Vec::len)
        );
    }
    invoke(addr, "/simulation/unload", json!({})).await?;
    let flat = job(addr, "/calibration/flat", json!({ "frames": frames })).await?;
    let worst = |v: &Value| {
        v.as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_f64)
            .fold(0.0, f64::max)
            * 100.0
    };
    println!(
        "  the flat: the blank field's worst cell {:.2} % off its mean, {:.2} % before.",
        worst(&flat["result"]["uniformity"]["corrected"]),
        worst(&flat["result"]["uniformity"]["uncorrected"])
    );
    invoke(addr, "/simulation/load", json!({"seed": 7})).await?;
    let focus = job(addr, "/autofocus/autofocus", json!({"measure": "brenner"})).await?;
    let size = job(addr, "/calibration/pixel_size", json!({})).await?;
    let pixel = size["result"]["pixel_um"].as_f64().unwrap_or(0.0);
    let truth = ten["pixel_um"].as_f64().unwrap_or(0.0);
    println!(
        "  focused at {:.2} µm; the pixel {pixel:.5} µm, {:+.3} % off the truth; the angle {:.3}°, against {}°.",
        focus["focus"]["z"].as_f64().unwrap_or(0.0),
        (pixel / truth - 1.0) * 100.0,
        size["result"]["angle_deg"].as_f64().unwrap_or(0.0),
        truths["truths"]["mounting_angle_deg"]
    );
    invoke(
        addr,
        "/simulation/load_target",
        json!({"kind": "colour_chart"}),
    )
    .await?;
    let measured = if smoke { json!(40.0) } else { Value::Null };
    let colour = job(
        addr,
        "/calibration/colour",
        json!({ "measured_um": measured }),
    )
    .await?;
    println!(
        "  the colour: ΔE00 {:.2} with the CCM, {:.2} with white balance alone.",
        colour["result"]["ccm_error"]["mean"]
            .as_f64()
            .unwrap_or(0.0),
        colour["result"]["white_balance_error"]["mean"]
            .as_f64()
            .unwrap_or(0.0)
    );
    let current = get(addr, "/calibration/current").await?;
    println!(
        "  10×'s current calibration: version {}, its darks {}, its flat {}, its geometry {}, its colour {}.",
        current["version"],
        current["darks"].as_array().map_or(0, Vec::len),
        yes(&current["flat"]),
        yes(&current["geometry"]),
        yes(&current["colour"])
    );

    // Autofocus, then a 5 × 5 scan, centred where its 6 mm fit the stage's travel.
    invoke(addr, "/simulation/load", json!({"seed": 7})).await?;
    if !smoke {
        let here = get(addr, "/stage/position").await?;
        let z = here["z"].as_f64().unwrap_or(1_000.0);
        invoke(addr, "/stage/move_to", json!({"x": 8_000.0, "y": 6_000.0, "z": z})).await?;
    }
    let focus = job(addr, "/autofocus/autofocus", json!({"measure": "brenner"})).await?;
    let here = get(addr, "/stage/position").await?;
    let (cx, cy) = (
        here["x"].as_f64().unwrap_or(0.0),
        here["y"].as_f64().unwrap_or(0.0),
    );
    let (w, h) = (
        compute["sensor"][0].as_f64().unwrap_or(0.0) * pixel,
        compute["sensor"][1].as_f64().unwrap_or(0.0) * pixel,
    );
    let n = if smoke { 2.0 } else { 5.0 };
    let (sw, sh) = (w + (n - 1.0) * 0.9 * w, h + (n - 1.0) * 0.9 * h);
    let project = "Checkpoint C";
    if invoke(addr, "/datasets/create_project", json!({ "name": project }))
        .await
        .is_err()
    {
        // There already, from a run before.
    }
    let scan = job(
        addr,
        "/scan/scan",
        json!({
            "project": project,
            "name": format!("5 × 5 at 10×, {}", compute["backend"].as_str().unwrap_or("?")),
            "pattern": {"kind": "snake", "x0": cx - sw / 2.0, "y0": cy - sh / 2.0,
                        "x1": cx + sw / 2.0, "y1": cy + sh / 2.0, "overlap": 0.1},
        }),
    )
    .await?;
    let id = scan["dataset"]["id"]
        .as_str()
        .unwrap_or_default()
        .to_string();
    let dataset = invoke(addr, "/datasets/get", json!({ "id": id })).await?;
    let spec = &dataset["metadata"]["spec"];
    println!(
        "\nAutofocus at {:.2} µm, then a {n} × {n} scan: {} tiles in {:.1} s, dataset {id}; its pixel {:.5} µm, the calibrated one {pixel:.5}; its calibration version {}.",
        focus["focus"]["z"].as_f64().unwrap_or(0.0),
        scan["tiles"].as_array().map_or(0, Vec::len),
        scan["seconds"].as_f64().unwrap_or(0.0),
        spec["pixel_size_um"].as_f64().unwrap_or(0.0),
        spec["instrument"]["instrument"]["calibration"]["version"]
    );
    anyhow::ensure!(
        (spec["pixel_size_um"].as_f64().unwrap_or(0.0) - pixel).abs() < 1e-9,
        "the dataset's pixel isn't the calibrated one"
    );
    println!("\nDone in {:.0} s.", began.elapsed().as_secs_f64());
    if let Some((stop, serving, root)) = local {
        let _ = stop.send(());
        serving.await??;
        let _ = std::fs::remove_dir_all(&root);
    }
    if smoke {
        println!("\nsmoke: ok");
    }
    Ok(())
}

fn yes(v: &Value) -> &'static str {
    if v.is_null() { "none" } else { "measured" }
}

/// Runs the action at `path` as a job, and follows it to its end: its result.
async fn job(addr: SocketAddr, path: &str, body: Value) -> anyhow::Result<Value> {
    let job = invoke(addr, path, body).await?;
    let id = job["id"].as_str().unwrap_or_default().to_string();
    loop {
        let now = invoke(addr, "/jobs/get", json!({ "id": id })).await?;
        match now["state"].as_str() {
            Some("succeeded") => return Ok(now["result"].clone()),
            Some("failed" | "cancelled") => anyhow::bail!("{path}: {now}"),
            _ => tokio::time::sleep(Duration::from_millis(50)).await,
        }
    }
}

/// Invokes the action at `path` with `body`, and follows its invocation to its end: its output.
async fn invoke(addr: SocketAddr, path: &str, body: Value) -> anyhow::Result<Value> {
    let started: Value = serde_json::from_slice(&http(addr, "POST", path, Some(&body)).await?)?;
    let href = started["href"]
        .as_str()
        .unwrap_or_default()
        .replace(&format!("http://{addr}"), "");
    loop {
        let now: Value = serde_json::from_slice(&http(addr, "GET", &href, None).await?)?;
        match now["status"].as_str() {
            Some("pending" | "running") => tokio::time::sleep(Duration::from_millis(10)).await,
            Some("completed") => return Ok(now["output"].clone()),
            _ => anyhow::bail!("{path}: {now}"),
        }
    }
}

async fn get(addr: SocketAddr, path: &str) -> anyhow::Result<Value> {
    Ok(serde_json::from_slice(
        &http(addr, "GET", path, None).await?,
    )?)
}

async fn put(addr: SocketAddr, path: &str, body: Value) -> anyhow::Result<()> {
    http(addr, "PUT", path, Some(&body)).await.map(drop)
}

/// `method path`, with a JSON `body` if given, over a plain socket: the answer's body.
async fn http(
    addr: SocketAddr,
    method: &str,
    path: &str,
    body: Option<&Value>,
) -> anyhow::Result<Vec<u8>> {
    let body = body.map(Value::to_string).unwrap_or_default();
    let request = format!(
        "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    tokio::task::spawn_blocking(move || {
        let mut s = std::net::TcpStream::connect(addr)?;
        s.write_all(request.as_bytes())?;
        let mut answer = Vec::new();
        s.read_to_end(&mut answer)?;
        let end = answer
            .windows(4)
            .position(|w| w == b"\r\n\r\n")
            .map_or(answer.len(), |at| at + 4);
        let head = String::from_utf8_lossy(&answer[..end]).to_string();
        anyhow::ensure!(
            head.starts_with("HTTP/1.1 2"),
            "{head}{}",
            String::from_utf8_lossy(&answer[end..])
        );
        Ok(answer[end..].to_vec())
    })
    .await?
}
