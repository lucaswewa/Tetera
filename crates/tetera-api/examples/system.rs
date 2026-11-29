//! The instrument's system (P1.20a), over HTTP on a loopback port:
//!
//! - **the health,** each subsystem's and the roll-up, as the `status` Thing reads them;
//! - **a fault injected:** the camera's stream stalls, and the camera and the roll-up become a
//!   fault, said by a `changed` event; cleared, it gives frames again;
//! - **the stage in alarm,** until it is homed.
//!
//! Run it with `cargo run --release -p tetera-api --features cuda --example system`;
//! `-- --smoke` takes a tiny sensor on the CPU.

use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tetera_api::instrument::{Instrument, ObjectivesConfig, SensorSize, SimulatorConfig};
use tetera_api::server::{Roots, build};

type Fallible<T> = Result<T, Box<dyn std::error::Error>>;

fn main() -> Fallible<()> {
    let smoke = std::env::args().any(|a| a == "--smoke");
    let simulator = SimulatorConfig {
        gpu: !smoke,
        sensor: if smoke {
            SensorSize::Tiny
        } else {
            SensorSize::Auto
        },
        ..SimulatorConfig::default()
    };
    let instrument = Arc::new(Instrument::new(&simulator, &ObjectivesConfig::default())?);
    let root = std::env::temp_dir().join(format!("tetera-system-{}", std::process::id()));
    let service = build(
        instrument.clone(),
        Roots::make(root.join("data"), root.join("scratch"))?,
    )?;
    let runtime = tokio::runtime::Runtime::new()?;
    let listener = runtime.block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))?;
    let addr = listener.local_addr()?;
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let serving = runtime.spawn(service.serve(listener, async {
        let _ = stopped.await;
    }));
    println!(
        "Tetera at {addr}, the camera on the {}.",
        instrument.compute().backend
    );

    // The health, once each subsystem has been read.
    let first = until(addr, "each subsystem read", |s| {
        s["subsystems"].as_array().is_some_and(|v| v.len() == 6)
    })?;
    show("The health", &first);

    // The camera streams, then stalls.
    invoke(addr, "/camera/start_streaming", json!({}))?;
    let streaming = until(addr, "the camera streaming", |s| {
        of(s, "camera")["reasons"][0] == "streaming"
    })?;
    println!(
        "\nStreaming: the camera {}, {}.",
        of(&streaming, "camera")["level"],
        of(&streaming, "camera")["reasons"]
    );
    let stalled_at = Instant::now();
    invoke(
        addr,
        "/simulation/inject",
        json!({ "imperfection": "camera_stall" }),
    )?;
    let stalled = until(addr, "the camera a fault", |s| {
        of(s, "camera")["level"] == "fault"
    })?;
    println!(
        "\nThe camera's stream stalled: a fault {:.1} s later.",
        stalled_at.elapsed().as_secs_f64()
    );
    show("The health", &stalled);
    invoke(addr, "/simulation/clear", json!({}))?;
    // Frames again: no longer a fault, though on the CPU it may drop some.
    let cleared = until(addr, "the camera giving frames again", |s| {
        of(s, "camera")["level"] != "fault" && of(s, "camera")["reasons"][0] == "streaming"
    })?;
    println!(
        "\nCleared: the camera {}, {}; the roll-up {}.",
        of(&cleared, "camera")["level"],
        of(&cleared, "camera")["reasons"],
        cleared["level"]
    );

    // The stage in alarm, until it is homed.
    invoke(
        addr,
        "/simulation/inject",
        json!({ "imperfection": "stage_alarm" }),
    )?;
    let alarm = until(addr, "the stage a fault", |s| {
        of(s, "stage")["level"] == "fault"
    })?;
    println!(
        "The stage in alarm: {}, the roll-up {}.",
        of(&alarm, "stage")["reasons"][0],
        alarm["level"]
    );
    invoke(addr, "/stage/home", json!({}))?;
    let homed = until(addr, "the stage well again", |s| {
        of(s, "stage")["level"] == "ok"
    })?;
    println!(
        "Homed: the stage {}, the roll-up {}.",
        of(&homed, "stage")["reasons"][0],
        homed["level"]
    );
    invoke(addr, "/camera/stop_streaming", json!({}))?;

    let _ = stop.send(());
    runtime.block_on(serving)??;
    drop(runtime);
    std::fs::remove_dir_all(&root)?;
    if smoke {
        println!("\nsmoke: ok");
    }
    Ok(())
}

/// Each subsystem of `status`, and the roll-up.
fn show(title: &str, status: &Value) {
    println!("{title}: {}.", status["level"]);
    for s in status["subsystems"].as_array().into_iter().flatten() {
        let reasons: Vec<&str> = s["reasons"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        println!(
            "  {:<8} {:<9} {}",
            s["name"].as_str().unwrap_or_default(),
            s["level"].as_str().unwrap_or_default(),
            reasons.join("; ")
        );
    }
}

/// Subsystem `name` of `status`.
fn of<'a>(status: &'a Value, name: &str) -> &'a Value {
    status["subsystems"]
        .as_array()
        .and_then(|s| s.iter().find(|s| s["name"] == name))
        .unwrap_or(&Value::Null)
}

/// The status, once `done` says so, within 30 s.
fn until(addr: SocketAddr, what: &str, done: impl Fn(&Value) -> bool) -> Fallible<Value> {
    let began = Instant::now();
    loop {
        let status = http(addr, "GET", "/status/status", None)?;
        if done(&status) {
            return Ok(status);
        }
        if began.elapsed() > Duration::from_secs(30) {
            return Err(format!("the status never came to {what}: {status}").into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Invokes the action at `path` with `body`, and follows its invocation to its end: its output.
fn invoke(addr: SocketAddr, path: &str, body: Value) -> Fallible<Value> {
    let started = http(addr, "POST", path, Some(&body))?;
    let href = started["href"]
        .as_str()
        .unwrap_or_default()
        .replace(&format!("http://{addr}"), "");
    loop {
        let now = http(addr, "GET", &href, None)?;
        match now["status"].as_str() {
            Some("pending" | "running") => std::thread::sleep(Duration::from_millis(10)),
            Some("completed") => return Ok(now["output"].clone()),
            _ => return Err(format!("{path}: {now}").into()),
        }
    }
}

/// `method path`, with a JSON `body` if given, over a plain socket: the answer's JSON.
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
