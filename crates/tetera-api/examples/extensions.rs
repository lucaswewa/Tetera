//! The `extensions` Thing (P2.01c, ADR-0025): a package uploaded to a server as `curl` would,
//! and one for a newer extension API refused; the server started again and the extension
//! planned to load, the status saying so; then the extension removed, and two more starts.
//!
//! Run it with `cargo run --release -p tetera-api --example extensions`; `-- --smoke` runs it
//! on a tiny sensor, without the GPU.

use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tetera_api::extensions::PACKAGES;
use tetera_api::instrument::{Instrument, ObjectivesConfig, SensorSize, SimulatorConfig};
use tetera_api::server::{Options, Roots, build_from};
use tetera_ext::Writer;

#[allow(
    dead_code,
    reason = "the example takes what it needs of the loader's library builder"
)]
#[path = "../../tetera-ext/src/tests/libraries.rs"]
mod libraries;

type Fallible<T> = Result<T, Box<dyn std::error::Error>>;

const ID: &str = "org.example.invert";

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
    let root = std::env::temp_dir().join(format!("tetera-extensions-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let runtime = tokio::runtime::Runtime::new()?;
    let result = run(&runtime, &instrument, &root);
    let _ = std::fs::remove_dir_all(&root);
    result
}

fn run(
    runtime: &tokio::runtime::Runtime,
    instrument: &Arc<Instrument>,
    root: &Path,
) -> Fallible<()> {
    let package = package_for("^1")?;

    let server = Server::start(runtime, instrument, root, 1)?;
    let (status, done) = upload(server.addr, &package)?;
    println!(
        "  POST {PACKAGES}, {} bytes: {status}, {} {} installed, SHA-256 {}…",
        package.len(),
        done["id"].as_str().unwrap_or_default(),
        done["version"].as_str().unwrap_or_default(),
        &done["sha256"].as_str().unwrap_or_default()[..12]
    );
    ensure(status == 200, "the upload failed")?;
    println!(
        "  this start's plan: {}",
        get(server.addr, "/extensions/plan")?
    );
    println!(
        "  waiting for the next start: {}",
        get(server.addr, "/extensions/pending")?
    );
    let (status, refused) = upload(server.addr, &package_for("^2")?)?;
    println!(
        "  a package for the extension API ^2: {status}, {}",
        refused["error"]
    );
    ensure(status == 422, "the newer package wasn't refused")?;
    server.stop(runtime)?;

    let server = Server::start(runtime, instrument, root, 2)?;
    let plan = get(server.addr, "/extensions/plan")?;
    println!("  this start's plan: {plan}");
    ensure(
        plan[0]["does"] == "load",
        "the extension isn't planned to load",
    )?;
    let health = extensions_health(server.addr)?;
    println!(
        "  the status's extensions: {}, {}",
        health["level"], health["reasons"]
    );
    let installed = get(server.addr, "/extensions/installed")?;
    println!(
        "  installed: {} {}, gives {}, asks for {}",
        installed[0]["id"].as_str().unwrap_or_default(),
        installed[0]["state"]["version"]
            .as_str()
            .unwrap_or_default(),
        installed[0]["about"]["nodes"],
        installed[0]["about"]["permissions"]
    );
    let removed = invoke(server.addr, "/extensions/remove", json!({ "id": ID }))?;
    println!("  POST /extensions/remove: {removed}");
    println!(
        "  waiting for the next start: {}",
        get(server.addr, "/extensions/pending")?
    );
    server.stop(runtime)?;

    let server = Server::start(runtime, instrument, root, 3)?;
    println!(
        "  this start's plan: {}",
        get(server.addr, "/extensions/plan")?
    );
    server.stop(runtime)?;
    let server = Server::start(runtime, instrument, root, 4)?;
    let installed = get(server.addr, "/extensions/installed")?;
    println!("  installed: {installed}");
    ensure(installed == json!([]), "the extension is still installed")?;
    server.stop(runtime)
}

/// A package of `org.example.invert` for the extension API `api`, its library `ext-hello`'s,
/// built by cargo the first time.
fn package_for(api: &str) -> Fallible<Vec<u8>> {
    let manifest = format!(
        r#"id = "{ID}"
name = "Invert"
publisher = "Example"
version = "0.1.0"
license = "MIT"
description = "Inverts an image's samples."
extension-api = "{api}"
kind = "rust"
permissions = ["gpu"]

[provides]
nodes = ["hello.greet"]

[rust]
library = "lib/libinvert.so"
"#
    );
    let library = std::fs::read(libraries::library("ext-hello"))?;
    let mut writer = Writer::new();
    writer
        .file("manifest.toml", manifest.as_bytes())?
        .file("lib/libinvert.so", &library)?;
    Ok(writer.finish()?)
}

/// A server on `root`'s roots, on a loopback port the system picks.
struct Server {
    addr: SocketAddr,
    stop: tokio::sync::oneshot::Sender<()>,
    serving: tokio::task::JoinHandle<tetera_core::Result<()>>,
}

impl Server {
    fn start(
        runtime: &tokio::runtime::Runtime,
        instrument: &Arc<Instrument>,
        root: &Path,
        n: u32,
    ) -> Fallible<Self> {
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
        println!("Start {n}, on {addr}:");
        Ok(Self {
            addr,
            stop,
            serving,
        })
    }

    fn stop(self, runtime: &tokio::runtime::Runtime) -> Fallible<()> {
        let _ = self.stop.send(());
        runtime.block_on(self.serving)??;
        Ok(())
    }
}

/// The status's `extensions` subsystem, once the status has read it, within 30 s.
fn extensions_health(addr: SocketAddr) -> Fallible<Value> {
    for _ in 0..3_000 {
        let status = get(addr, "/status/status")?;
        if let Some(found) = status["subsystems"]
            .as_array()
            .and_then(|v| v.iter().find(|s| s["name"] == "extensions"))
        {
            return Ok(found.clone());
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Err("the status never read the extensions".into())
}

/// `POST /extensions/packages` with `package`, as `curl --data-binary @package.tetx` would:
/// the status and the answer.
fn upload(addr: SocketAddr, package: &[u8]) -> Fallible<(u16, Value)> {
    let head = format!(
        "POST {PACKAGES} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        package.len()
    );
    exchange(addr, &[head.as_bytes(), package].concat())
}

fn get(addr: SocketAddr, path: &str) -> Fallible<Value> {
    let head = format!("GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n");
    let (status, answer) = exchange(addr, head.as_bytes())?;
    ensure(status == 200, &format!("GET {path}: {status} {answer}"))?;
    Ok(answer)
}

/// Invokes `path` with `body`, and waits for the invocation to end: its output.
fn invoke(addr: SocketAddr, path: &str, body: Value) -> Fallible<Value> {
    let body = body.to_string();
    let head = format!(
        "POST {path} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let (_, started) = exchange(addr, head.as_bytes())?;
    let href = started["href"]
        .as_str()
        .unwrap_or_default()
        .replace(&format!("http://{addr}"), "");
    loop {
        let now = get(addr, &href)?;
        match now["status"].as_str() {
            Some("pending" | "running") => std::thread::sleep(Duration::from_millis(10)),
            Some("completed") => return Ok(now["output"].clone()),
            _ => return Err(format!("{path}: {now}").into()),
        }
    }
}

/// Sends `request` over a plain socket: the answer's status and JSON.
fn exchange(addr: SocketAddr, request: &[u8]) -> Fallible<(u16, Value)> {
    let mut s = std::net::TcpStream::connect(addr)?;
    s.write_all(request)?;
    let mut answer = Vec::new();
    s.read_to_end(&mut answer)?;
    let end = answer
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .map_or(answer.len(), |at| at + 4);
    let head = String::from_utf8_lossy(&answer[..end]);
    let status = head
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    Ok((
        status,
        serde_json::from_slice(&answer[end..]).unwrap_or(Value::Null),
    ))
}

fn ensure(ok: bool, what: &str) -> Fallible<()> {
    if ok { Ok(()) } else { Err(what.into()) }
}
