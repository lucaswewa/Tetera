//! The instrument's system (P1.20a), over HTTP on a loopback port:
//!
//! - **the health,** each subsystem's and the roll-up, as the `status` Thing reads them;
//! - **a fault injected:** the camera's stream stalls, and the camera and the roll-up become a
//!   fault, said by a `changed` event; cleared, it gives frames again;
//! - **the stage in alarm,** until it is homed;
//! - **the logs** (P1.20b): the tail, each new record as a server-sent event, while the
//!   settings' log filter changes at once; a search; the log's files, one downloaded;
//! - **the settings kept across a restart:** the server stopped and started again on the same
//!   roots, the filter in force from the start;
//! - **power** (P1.20c): a dry-run reboot, requested, then confirmed with its token; the token
//!   refused a second time; and a reboot that isn't a dry run refused by the example's server,
//!   as only `tetera-server` acts.
//!
//! Run it with `cargo run --release -p tetera-api --features cuda --example system`;
//! `-- --smoke` takes a tiny sensor on the CPU.

use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tetera_api::instrument::{Instrument, ObjectivesConfig, SensorSize, SimulatorConfig};
use tetera_api::server::{Options, Roots, build_from};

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
    // The process's logging, as the server's: the ring, and files in the data root's `logs`.
    let logs = tetera_log::init(&tetera_log::LogConfig {
        stderr: tetera_log::Toggle::Off,
        file: Some(tetera_log::FileConfig {
            dir: root.join("data").join("logs"),
            ..tetera_log::FileConfig::default()
        }),
        ..tetera_log::LogConfig::default()
    })?;
    let runtime = tokio::runtime::Runtime::new()?;
    let (addr, stop, serving) = start(&runtime, &instrument, &root, &logs)?;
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

    // The logs: the tail, as the settings' filter changes at once.
    let (ready, subscribed) = std::sync::mpsc::channel();
    let tail = std::thread::spawn(move || {
        follow(addr, "/logs/record", &ready, |e| {
            e["record"]["level"] == "debug" && e["record"]["target"] == "tetera_api::example"
        })
        .map_err(|e| e.to_string())
    });
    subscribed.recv_timeout(Duration::from_secs(30))?;
    let set = invoke(
        addr,
        "/settings/set_log_filter",
        json!({ "filter": "info,tetera_api=debug" }),
    )?;
    println!(
        "\nThe log filter set to {}, in force at once.",
        set["log_filter"]
    );
    tracing::info!(target: "tetera_api::example", "a record of the example's own");
    tracing::debug!(target: "tetera_api::example", "and one at debug, which the new filter lets in");
    let tailed = tail.join().map_err(|_| "the tail panicked")??;
    println!("The tail, as the records came:");
    for e in &tailed {
        println!(
            "  #{} {} {}: {}",
            e["seq"],
            e["record"]["level"].as_str().unwrap_or_default(),
            e["record"]["target"].as_str().unwrap_or_default(),
            e["record"]["message"].as_str().unwrap_or_default()
        );
    }
    let found = invoke(
        addr,
        "/logs/search",
        json!({ "level": "info", "text": "status", "limit": 3 }),
    )?;
    println!(
        "A search for `status` at info and above: {} records, the newest \"{}\".",
        found.as_array().map_or(0, Vec::len),
        found[found.as_array().map_or(0, Vec::len).saturating_sub(1)]["record"]["message"]
            .as_str()
            .unwrap_or_default()
    );
    let files = http(addr, "GET", "/logs/files", None)?;
    let first = files[0]["name"].as_str().unwrap_or_default().to_string();
    let bytes = raw(addr, &format!("/api/v1/logs/files/{first}"))?;
    println!(
        "The log's files: {}; {first} downloaded, {} bytes of JSON lines.",
        files,
        bytes.len()
    );

    // The settings, kept across a restart.
    let _ = stop.send(());
    runtime.block_on(serving)??;
    logs.set_filter("info")?;
    let (addr, stop, serving) = start(&runtime, &instrument, &root, &logs)?;
    let view = http(addr, "GET", "/settings/settings", None)?;
    println!(
        "\nStarted again at {addr}: the settings in {}, the filter {} in force from the start.",
        view["file"], view["log_filter"]
    );

    // Power: a dry-run reboot, in two steps.
    let actions = http(addr, "GET", "/power/actions", None)?;
    println!(
        "\nThe power actions, each confirmed within {} s:",
        actions["confirm_within_s"]
    );
    for a in actions["actions"].as_array().into_iter().flatten() {
        println!(
            "  {:<16} {}",
            a["action"].as_str().unwrap_or_default(),
            a["commands"][0].as_str().unwrap_or_default()
        );
    }
    let asked = invoke(
        addr,
        "/power/request",
        json!({ "action": "reboot", "dry_run": true }),
    )?;
    println!(
        "A dry-run reboot requested: token {}…, expiring at {}.",
        &asked["token"].as_str().unwrap_or_default()[..8],
        asked["expires"].as_str().unwrap_or_default()
    );
    let token = asked["token"].clone();
    let done = invoke(addr, "/power/confirm", json!({ "token": token }))?;
    let logged = invoke(
        addr,
        "/logs/search",
        json!({ "text": "a dry run", "limit": 1 }),
    )?;
    println!(
        "Confirmed: a dry run, {}, so nothing ran. The log: \"{}\", {}",
        done["dry_run"],
        logged[0]["record"]["message"].as_str().unwrap_or_default(),
        logged[0]["record"]["fields"]["command"]
    );
    let again = invocation(addr, "/power/confirm", json!({ "token": token }))?;
    println!(
        "Its token again: {}",
        again["error"]["detail"].as_str().unwrap_or_default()
    );
    let asked = invoke(addr, "/power/request", json!({ "action": "reboot" }))?;
    let refused = invocation(addr, "/power/confirm", json!({ "token": asked["token"] }))?;
    println!(
        "A real reboot, confirmed here: {}",
        refused["error"]["detail"].as_str().unwrap_or_default()
    );
    if done["dry_run"] != true || refused["status"] != "error" {
        return Err("power acted".into());
    }
    let _ = stop.send(());
    runtime.block_on(serving)??;
    drop(runtime);
    std::fs::remove_dir_all(&root)?;
    if smoke {
        println!("\nsmoke: ok");
    }
    Ok(())
}

/// The server on `root`'s roots, its logs `logs`, on a loopback port the system picks: its
/// address, what stops it, and its task.
type Started = (
    SocketAddr,
    tokio::sync::oneshot::Sender<()>,
    tokio::task::JoinHandle<tetera_core::Result<()>>,
);

fn start(
    runtime: &tokio::runtime::Runtime,
    instrument: &Arc<Instrument>,
    root: &std::path::Path,
    logs: &tetera_log::LogHandle,
) -> Fallible<Started> {
    let service = build_from(
        instrument.clone(),
        Roots::make(root.join("data"), root.join("scratch"))?,
        Options {
            logs: logs.clone(),
            ..Options::default()
        },
    )?;
    let listener = runtime.block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))?;
    let addr = listener.local_addr()?;
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let serving = runtime.spawn(service.serve(listener, async {
        let _ = stopped.await;
    }));
    Ok((addr, stop, serving))
}

/// The events at `path`, as server-sent events over a plain socket, up to the first that is
/// `done`, each within 30 s; `ready` told once the stream has begun.
fn follow(
    addr: SocketAddr,
    path: &str,
    ready: &std::sync::mpsc::Sender<()>,
    done: impl Fn(&Value) -> bool,
) -> Fallible<Vec<Value>> {
    let mut s = std::net::TcpStream::connect(addr)?;
    s.set_read_timeout(Some(Duration::from_secs(30)))?;
    write!(
        s,
        "GET {path} HTTP/1.1\r\nHost: {addr}\r\nAccept: text/event-stream\r\n\r\n"
    )?;
    let mut reader = std::io::BufReader::new(s);
    let mut line = String::new();
    // The head, to its blank line.
    loop {
        line.clear();
        std::io::BufRead::read_line(&mut reader, &mut line)?;
        if line == "\r\n" {
            break;
        }
    }
    ready.send(())?;
    // Chunks, each its size in hex, then its bytes: the events' lines inside.
    let (mut text, mut events) = (String::new(), Vec::new());
    while !events.last().is_some_and(&done) {
        line.clear();
        std::io::BufRead::read_line(&mut reader, &mut line)?;
        let size = usize::from_str_radix(line.trim(), 16)?;
        let mut chunk = vec![0; size + 2];
        reader.read_exact(&mut chunk)?;
        text.push_str(&String::from_utf8_lossy(&chunk[..size]));
        while let Some(end) = text.find('\n') {
            let one: String = text.drain(..=end).collect();
            if let Some(data) = one.trim_end().strip_prefix("data:") {
                events.push(serde_json::from_str(data.trim())?);
            }
        }
    }
    Ok(events)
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
    let now = invocation(addr, path, body)?;
    match now["status"].as_str() {
        Some("completed") => Ok(now["output"].clone()),
        _ => Err(format!("{path}: {now}").into()),
    }
}

/// Invokes `path` with `body`: the invocation once it has ended, however it ended.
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

/// The file at `path`, downloaded.
fn raw(addr: SocketAddr, path: &str) -> Fallible<Vec<u8>> {
    let mut s = std::net::TcpStream::connect(addr)?;
    write!(
        s,
        "GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"
    )?;
    let mut answer = Vec::new();
    s.read_to_end(&mut answer)?;
    let end = answer
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map_or(answer.len(), |at| at + 4);
    Ok(answer[end..].to_vec())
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
