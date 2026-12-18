//! A rig of a camera that isn't the simulator's beside the virtual stage (P5.01a), over HTTP
//! on a loopback port:
//!
//! - **the devices,** each by its driver, and the clock, at real time;
//! - **the Things** the server serves, the simulation among them, as the stage is virtual;
//! - **the simulation's actions,** each tried: the stage's faults shown, and homed away; the
//!   sample, the targets, the ground truth, the truths and the camera's stall refused, each
//!   saying why;
//! - **a frame snapped** from the camera: its size and format;
//! - **a burst captured,** its dataset's metadata naming the devices;
//! - with the MIChrome 20, **the camera unplugged while it streams,** by `usbipd detach`, and
//!   attached again by the task that attaches it: the status's camera line as it goes and
//!   comes back (P5.03c″).
//!
//! The camera is `tetera-hal`'s fake, a moving test pattern whatever the stage does; with
//! `--tucsen`, the MIChrome 20, through Tucsen's SDK, opened as `[camera] driver = "tucsen"`
//! opens it (P5.03c″).
//!
//! Run it with `cargo run --release -p tetera-api --example rig`; `-- --smoke` does the same,
//! on the MIChrome 20 with `TETERA_TUCSEN=1`.

use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tetera_api::instrument::{
    CameraDriver, CameraTable, Devices, Instrument, ObjectivesConfig, SimulatorConfig, StageTable,
};
use tetera_api::server::{Options, Roots, THINGS, build_from};

type Fallible<T> = Result<T, Box<dyn std::error::Error>>;

fn main() -> Fallible<()> {
    // The same either way: the fake camera is small, and nothing renders.
    let smoke = std::env::args().any(|a| a == "--smoke");
    let tucsen =
        std::env::args().any(|a| a == "--tucsen") || (smoke && tetera_tucsen::tests_enabled());
    let camera = CameraTable {
        driver: if tucsen {
            CameraDriver::Tucsen
        } else {
            CameraDriver::Fake
        },
        ..CameraTable::default()
    };
    let devices = Devices {
        camera: camera.driver,
        ..Devices::default()
    };
    let root = std::env::temp_dir().join(format!("tetera-rig-{}", std::process::id()));
    // Where Tucsen's SDK keeps the camera's profile: in the server, the settings folder's.
    let profile = root.join("data/settings/tucsen");
    let open = |simulator: &SimulatorConfig| {
        Instrument::open(
            &camera,
            &StageTable::default(),
            &profile,
            simulator,
            &ObjectivesConfig::default(),
        )
    };
    let simulator = SimulatorConfig {
        gpu: false,
        ..SimulatorConfig::default()
    };
    // A clock faster than real time, refused beside a camera that isn't virtual, before the
    // camera opens.
    let fast = SimulatorConfig {
        clock_rate: 10.0,
        ..simulator.clone()
    };
    match open(&fast) {
        Err(e) => println!("At ten times real time: refused, {e}."),
        Ok(_) => return Err("a fast clock beside a camera that isn't virtual was taken".into()),
    }
    let instrument = Arc::new(open(&simulator)?);
    let runtime = tokio::runtime::Runtime::new()?;
    let service = build_from(
        instrument.clone(),
        Roots::make(root.join("data"), root.join("scratch"))?,
        Options::default(),
    )?;
    let listener = runtime.block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))?;
    let addr = listener.local_addr()?;
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let serving = runtime.spawn(service.serve(listener, async {
        let _ = stopped.await;
    }));
    println!(
        "Tetera at {addr}: the camera `{}`, \"{}\"; the stage `{}`; the clock {:?}.",
        name(devices.camera),
        instrument.camera.capabilities().model,
        name(devices.stage),
        instrument.clock.rate(),
    );
    println!("\nThe Things: {}.", THINGS.join(", "));

    // The simulation's actions, each tried.
    let description = http(addr, "GET", "/simulation/", None)?;
    let actions: Vec<&str> = description["actions"]
        .as_object()
        .map(|a| a.keys().map(String::as_str).collect())
        .unwrap_or_default();
    println!("\nThe simulation's actions: {}.", actions.join(", "));
    for (path, body) in [
        ("/simulation/inject", json!({"imperfection": "stage_alarm"})),
        ("/stage/home", json!({})),
        (
            "/simulation/inject",
            json!({"imperfection": "camera_stall"}),
        ),
        ("/simulation/load", json!({"seed": 7})),
        ("/simulation/load_target", json!({"kind": "micrometer"})),
        (
            "/simulation/ground_truth",
            json!({"region": {"x": [0.0, 10.0], "y": [0.0, 10.0]}, "step": 5.0}),
        ),
        ("/simulation/unload", json!({})),
        ("/simulation/clear", json!({})),
    ] {
        let done = invocation(addr, path, body.clone())?;
        let said = match done["status"].as_str() {
            Some("completed") => "done".to_string(),
            _ => format!(
                "refused: {}",
                done["error"]["detail"].as_str().unwrap_or("?")
            ),
        };
        println!("  {path} {body}: {said}");
    }
    match http(addr, "GET", "/simulation/truths", None) {
        Ok(_) => return Err("the truths of a camera that isn't the simulator's were given".into()),
        Err(e) => {
            let body = e.to_string();
            let answer: Value = body
                .split("\r\n\r\n")
                .nth(1)
                .and_then(|b| serde_json::from_str(b).ok())
                .unwrap_or(Value::Null);
            println!(
                "  /simulation/truths: refused, {}",
                answer["detail"][0]["msg"].as_str().unwrap_or(&body)
            );
        }
    }

    // A frame snapped, and a burst captured.
    let frame = instrument.camera.snap(Duration::from_secs(10))?;
    println!(
        "\nA frame snapped: {} × {}, {:?}, sequence {}.",
        frame.layout().width,
        frame.layout().height,
        frame.layout().format,
        frame.meta().seq
    );
    invoke(addr, "/datasets/create_project", json!({"name": "rig"}))?;
    invoke(addr, "/camera/start_streaming", json!({}))?;
    let job = invoke(
        addr,
        "/capture/capture",
        json!({"project": "rig", "name": "a burst", "kind": {"kind": "burst", "count": 3}}),
    )?;
    let id = job["id"].as_str().unwrap_or_default().to_string();
    let ended = loop {
        let now = invoke(addr, "/jobs/get", json!({ "id": id }))?;
        if matches!(
            now["state"].as_str(),
            Some("succeeded" | "failed" | "cancelled")
        ) {
            break now;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    if ended["state"] != "succeeded" {
        return Err(format!("the burst: {ended}").into());
    }
    let dataset = &ended["result"]["dataset"];
    let got = invoke(addr, "/datasets/get", json!({ "id": dataset["id"] }))?;
    let spec = &got["metadata"]["spec"];
    println!(
        "A burst of {} frames, {} × {} at {} µm a pixel; the instrument simulated: {}, its devices {}.",
        spec["frames"],
        spec["width"],
        spec["height"],
        spec["pixel_size_um"],
        spec["instrument"]["instrument"]["simulated"],
        spec["instrument"]["instrument"]["devices"],
    );
    if tucsen {
        unplugged(addr)?;
    }
    invoke(addr, "/camera/stop_streaming", json!({}))?;

    let _ = stop.send(());
    runtime.block_on(serving)??;
    let _ = std::fs::remove_dir_all(&root);
    Ok(())
}

/// The MIChrome 20 unplugged while it streams, by `usbipd detach`, and attached again by the
/// task that attaches it (P5.01c): its device, and the status's camera line, as each changes,
/// each change's time from the detach; until it streams again.
fn unplugged(addr: SocketAddr) -> Fallible<()> {
    use tetera_tucsen::device;
    println!("\nThe camera unplugged while it streams:");
    let began = Instant::now();
    device::detach()?;
    let mut said = (String::new(), true);
    loop {
        let status = http(addr, "GET", "/status/status", None)?;
        let camera = status["subsystems"]
            .as_array()
            .and_then(|s| s.iter().find(|s| s["name"] == "camera"))
            .cloned()
            .unwrap_or(Value::Null);
        let level = camera["level"].as_str().unwrap_or("?").to_string();
        let plugged = device::plugged(Path::new(device::SYS)).is_some();
        if (level.as_str(), plugged) != (said.0.as_str(), said.1) {
            println!(
                "  {:5.2} s: its device {}; the camera {level}, {}",
                began.elapsed().as_secs_f64(),
                if plugged { "there" } else { "gone" },
                camera["reasons"][0].as_str().unwrap_or_default(),
            );
            let back = said.0 == "fault" && level == "ok";
            said = (level, plugged);
            if back {
                return Ok(());
            }
        }
        if began.elapsed() > Duration::from_secs(60) {
            return Err(format!("the camera not back within a minute: {camera}").into());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// A driver's name, as the configuration writes it.
fn name(driver: impl serde::Serialize) -> String {
    serde_json::to_value(driver)
        .ok()
        .and_then(|v| v.as_str().map(String::from))
        .unwrap_or_default()
}

/// Invokes `path` with `body`: its output, or an error saying why.
fn invoke(addr: SocketAddr, path: &str, body: Value) -> Fallible<Value> {
    let now = invocation(addr, path, body)?;
    match now["status"].as_str() {
        Some("completed") => Ok(now["output"].clone()),
        _ => Err(format!("{path}: {now}").into()),
    }
}

/// Invokes `path` with `body`, and waits for the invocation to end: its last state.
fn invocation(addr: SocketAddr, path: &str, body: Value) -> Fallible<Value> {
    let started = http(addr, "POST", path, Some(&body))?;
    let href = started["href"]
        .as_str()
        .unwrap_or_default()
        .replace(&format!("http://{addr}"), "");
    loop {
        let now = http(addr, "GET", &href, None)?;
        match now["status"].as_str() {
            Some("pending" | "running") => std::thread::sleep(Duration::from_millis(10)),
            _ => return Ok(now),
        }
    }
}

/// `method` on `path`, with `body`: the answer's JSON, or an error with the answer.
fn http(addr: SocketAddr, method: &str, path: &str, body: Option<&Value>) -> Fallible<Value> {
    let body = body.map(Value::to_string).unwrap_or_default();
    let mut s = std::net::TcpStream::connect(addr)?;
    write!(
        s,
        "{method} {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )?;
    let mut answer = Vec::new();
    s.read_to_end(&mut answer)?;
    let end = answer
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map_or(answer.len(), |at| at + 4);
    let head = String::from_utf8_lossy(&answer[..end]);
    if !head.starts_with("HTTP/1.1 2") {
        return Err(format!("{head}{}", String::from_utf8_lossy(&answer[end..])).into());
    }
    Ok(serde_json::from_slice(&answer[end..]).unwrap_or(Value::Null))
}
