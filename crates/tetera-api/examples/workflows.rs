//! Workflows over HTTP (P2.06a″): `ext-spiral-scan` installed on a server and loaded at its next
//! start; its workflow in the catalogue; bad parameters refused; a run as a job, its progress
//! followed, into a dataset; then a run cancelled half-way, its frames kept. What it asks is
//! shown as `curl` would ask it.
//!
//! Run it with `cargo run --release -p tetera-api --example workflows`; `-- --smoke` runs it on
//! a tiny sensor, with fewer frames.

use serde_json::{Value, json};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tetera_api::instrument::{Instrument, ObjectivesConfig, SensorSize, SimulatorConfig};
use tetera_ext::Writer;

#[allow(
    dead_code,
    reason = "the example takes what it needs of the loader's library builder"
)]
#[path = "../../tetera-ext/src/tests/libraries.rs"]
mod libraries;

#[allow(
    dead_code,
    reason = "the example takes what it needs of what the examples share"
)]
#[path = "http/mod.rs"]
mod http;
use http::{Fallible, Server, get, invoke, upload, wait_job};

const WORKFLOW: &str = "samples.spiral_scan";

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
    let root = std::env::temp_dir().join(format!("tetera-workflows-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let runtime = tokio::runtime::Runtime::new()?;
    let result = run(&runtime, &instrument, &root, if smoke { 6 } else { 25 });
    let _ = std::fs::remove_dir_all(&root);
    result?;
    if smoke {
        println!("smoke: ok");
    }
    Ok(())
}

fn run(
    runtime: &tokio::runtime::Runtime,
    instrument: &Arc<Instrument>,
    root: &Path,
    frames: u64,
) -> Fallible<()> {
    let server = Server::start(runtime, instrument, root)?;
    let (status, done) = upload(server.addr, &package()?)?;
    println!("Installed {} {}: {status}", done["id"], done["version"]);
    server.stop(runtime)?;

    let server = Server::start(runtime, instrument, root)?;
    let addr = server.addr;
    println!("Started again on {addr}.");
    for workflow in get(addr, "/workflows/catalogue")?
        .as_array()
        .ok_or("no catalogue")?
    {
        println!(
            "  in the catalogue: {}, from {} {}: {}",
            workflow["id"],
            workflow["extension"]["id"],
            workflow["extension"]["version"],
            workflow["summary"]
        );
    }
    invoke(
        addr,
        "/datasets/create_project",
        json!({ "name": "spirals" }),
    )?;

    let refused = start(addr, "nothing", 0)
        .err()
        .ok_or("0 frames were taken")?;
    println!("  0 frames: refused, {}", why(&refused.to_string())?);

    println!(
        "A spiral of {frames} frames, as\n  curl -X POST http://{addr}/workflows/run -H 'Content-Type: application/json' \\\n    -d '{}'",
        body("a spiral", frames)
    );
    let id = start(addr, "a spiral", frames)?;
    let job = follow(addr, &id)?;
    if job["state"] != "succeeded" {
        return Err(format!("the spiral didn't succeed: {job}").into());
    }
    let dataset = &job["result"]["datasets"][0];
    println!(
        "  {}: dataset {}, {} frames, in {:.1} s",
        job["state"],
        dataset["id"],
        dataset["frames"],
        job["result"]["seconds"].as_f64().unwrap_or_default()
    );
    if dataset["frames"] != frames {
        return Err(format!("{frames} frames were asked for: {dataset}").into());
    }

    println!("The same, cancelled half-way:");
    let id = start(addr, "half a spiral", frames)?;
    let half = format!("frame {} of {frames}", frames / 2);
    wait(addr, &id, |job| job["message"] == half.as_str())?;
    let told = Instant::now();
    invoke(addr, "/jobs/cancel", json!({ "id": id }))?;
    let job = wait(addr, &id, |job| job["log"] != json!([]))?;
    let after = told.elapsed();
    println!(
        "  its frames kept {} ms after: {}",
        after.as_millis(),
        job["log"][0]["text"]
    );
    let job = wait_job(addr, &id)?;
    println!(
        "  {}, {} ms after, the camera put back",
        job["state"],
        told.elapsed().as_millis()
    );
    if job["state"] != "cancelled" || after > Duration::from_secs(1) {
        return Err(format!("the cancel took {after:?}: {job}").into());
    }
    server.stop(runtime)
}

/// The request for a spiral of `frames` frames.
fn body(name: &str, frames: u64) -> Value {
    json!({
        "workflow": WORKFLOW,
        "parameters": { "project": "spirals", "name": name, "frames": frames }
    })
}

/// Starts a spiral: its job's ID.
fn start(addr: SocketAddr, name: &str, frames: u64) -> Fallible<String> {
    let job = invoke(addr, "/workflows/run", body(name, frames))?;
    Ok(job["id"].as_str().ok_or("no job")?.to_owned())
}

/// Why a run was refused, from the invocation that `refused` says.
fn why(refused: &str) -> Fallible<String> {
    let json = refused.split_once(": ").ok_or("no invocation")?.1;
    let invocation: Value = serde_json::from_str(json)?;
    Ok(invocation["error"]["detail"].to_string())
}

/// Job `id`, once it is as `is` says, within a minute.
fn wait(addr: SocketAddr, id: &str, is: impl Fn(&Value) -> bool) -> Fallible<Value> {
    let until = Instant::now() + Duration::from_secs(60);
    while Instant::now() < until {
        let job = invoke(addr, "/jobs/get", json!({ "id": id }))?;
        if is(&job) {
            return Ok(job);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    Err(format!("job {id} isn't as it should be").into())
}

/// Job `id`, once it has ended, each tenth of its progress said.
fn follow(addr: SocketAddr, id: &str) -> Fallible<Value> {
    let mut said = -1;
    loop {
        let job = invoke(addr, "/jobs/get", json!({ "id": id }))?;
        let tenth = (job["progress"].as_f64().unwrap_or_default() * 10.0) as i64;
        if tenth > said && job["state"] == "running" {
            said = tenth;
            println!("  {:>3} %, {}", tenth * 10, job["message"]);
        }
        if job["state"] != "running" && job["state"] != "queued" {
            return Ok(job);
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// `ext-spiral-scan`'s package, built by cargo the first time.
fn package() -> Fallible<Vec<u8>> {
    let manifest = std::fs::read_to_string(
        libraries::workspace().join("extensions/samples/rust/ext-spiral-scan/manifest.toml"),
    )?;
    let library = std::fs::read(libraries::library("ext-spiral-scan"))?;
    let mut writer = Writer::new();
    writer
        .file("manifest.toml", manifest.as_bytes())?
        .file("lib/libext_spiral_scan.so", &library)?;
    Ok(writer.finish()?)
}
