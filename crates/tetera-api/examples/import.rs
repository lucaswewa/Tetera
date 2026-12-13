//! Import (P4.08c): pictures uploaded to `POST /api/v1/uploads`, each made a dataset by
//! `datasets.import`.
//!
//! With files given, each is uploaded and imported into a project, `imports`, and the dataset
//! described: its frames, their size and format, and the pixels' size, said or not known.
//!
//! Without, what export writes is read back:
//!
//! 1. A frame of the simulated slide is captured, raw, from the whole MIChrome 20's sensor.
//! 2. It is exported as a PNG, a TIFF and an OME-TIFF, each downloaded, uploaded and imported.
//!    Each upload's time and rate and each import's time are printed.
//! 3. Each dataset made is exported again as the same format, and its pixels compared with the
//!    first export's: they must be the same, sample for sample. The TIFFs keep the pixels'
//!    size; the PNG doesn't say it.
//! 4. The frame's thumbnail, a colour JPEG, is imported as well.
//!
//! Run it with `cargo run --release -p tetera-api --example import -- [file …]`. `-- --smoke`
//! captures from a sensor of 912 × 608.

use serde_json::{Value, json};
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use tetera_api::instrument::{Instrument, ObjectivesConfig, SensorSize, SimulatorConfig};
use tetera_api::uploads::UPLOADS;
use tetera_store::Samples;
use tetera_store::export::{png, tiff};

#[allow(dead_code, reason = "each example takes what it needs of the helpers")]
#[path = "http/mod.rs"]
mod http;
use http::{Fallible, Server, download, exchange, invoke, wait_job};

/// The project the pictures are imported into.
const PROJECT: &str = "imports";

fn main() -> Fallible<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let smoke = args.iter().any(|a| a == "--smoke");
    let files: Vec<PathBuf> = args
        .iter()
        .filter(|a| !a.starts_with("--"))
        .map(PathBuf::from)
        .collect();
    let simulator = SimulatorConfig {
        gpu: false,
        sensor: if smoke {
            SensorSize::Small
        } else {
            SensorSize::Full
        },
        ..SimulatorConfig::default()
    };
    let instrument = Arc::new(Instrument::new(&simulator, &ObjectivesConfig::default())?);
    let root = std::env::temp_dir().join(format!("tetera-import-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let runtime = tokio::runtime::Runtime::new()?;
    let result = run(&runtime, &instrument, &root, &files);
    let _ = std::fs::remove_dir_all(&root);
    result?;
    if smoke {
        println!("\nsmoke: ok");
    }
    Ok(())
}

fn run(
    runtime: &tokio::runtime::Runtime,
    instrument: &Arc<Instrument>,
    root: &Path,
    files: &[PathBuf],
) -> Fallible<()> {
    let server = Server::start(runtime, instrument, root)?;
    let addr = server.addr;
    invoke(addr, "/datasets/create_project", json!({ "name": PROJECT }))?;
    if files.is_empty() {
        read_back(addr, root)?;
    } else {
        for file in files {
            let name = file
                .file_name()
                .ok_or("a file's name")?
                .to_string_lossy()
                .into_owned();
            let id = import(addr, &name, &std::fs::read(file)?)?;
            describe(addr, &id)?;
        }
    }
    server.stop(runtime)
}

/// Uploads `bytes` as `name`, and imports them into [`PROJECT`]: the dataset's id. The
/// upload's time and rate, and the import's time, are printed.
fn import(addr: SocketAddr, name: &str, bytes: &[u8]) -> Fallible<String> {
    let query: String = name
        .bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                char::from(b).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect();
    let head = format!(
        "POST {UPLOADS}?name={query} HTTP/1.1\r\nHost: {addr}\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        bytes.len()
    );
    let started = Instant::now();
    let (status, up) = exchange(addr, &[head.as_bytes(), bytes].concat())?;
    if status != 201 {
        return Err(format!("{name}: {status} {up}").into());
    }
    let uploaded = started.elapsed().as_secs_f64();
    let started = Instant::now();
    let job = invoke(
        addr,
        "/datasets/import",
        json!({ "project": PROJECT, "upload": up["id"] }),
    )?;
    let job = wait_job(addr, job["id"].as_str().ok_or("a job's id")?)?;
    if job["state"] != "succeeded" {
        return Err(format!("{name}: {}", job["error"]).into());
    }
    println!(
        "{name}: {} bytes uploaded in {:.0} ms, {:.0} MB/s; imported in {:.0} ms",
        bytes.len(),
        uploaded * 1e3,
        bytes.len() as f64 / uploaded / 1e6,
        started.elapsed().as_secs_f64() * 1e3
    );
    Ok(job["result"]["dataset"]
        .as_str()
        .ok_or("a dataset's id")?
        .to_owned())
}

/// Prints what dataset `id` holds: its details.
fn describe(addr: SocketAddr, id: &str) -> Fallible<Value> {
    let got = invoke(addr, "/datasets/get", json!({ "id": id }))?;
    let spec = &got["metadata"]["spec"];
    let unknown = spec["instrument"]["import"]["pixel_size_known"] == false;
    println!(
        "  {} frames of {} × {}, {}, {} µm a pixel{}",
        got["info"]["frames"],
        spec["width"],
        spec["height"],
        spec["format"],
        spec["pixel_size_um"],
        if unknown { ", not known" } else { "" }
    );
    Ok(got)
}

/// Dataset `id` exported as `format`: the file's bytes.
fn export(addr: SocketAddr, id: &str, format: &str) -> Fallible<Vec<u8>> {
    let job = invoke(
        addr,
        "/datasets/export",
        json!({ "id": id, "format": format }),
    )?;
    let job = wait_job(addr, job["id"].as_str().ok_or("a job's id")?)?;
    if job["state"] != "succeeded" {
        return Err(format!("export {format}: {}", job["error"]).into());
    }
    download(addr, job["result"]["download"].as_str().ok_or("a path")?)
}

/// The samples of each frame of `bytes`, a file of `format`, written in `root` to be read.
fn pixels(format: &str, bytes: &[u8], root: &Path) -> Fallible<Vec<Samples>> {
    if format == "png" {
        return Ok(vec![png::decode(bytes)?.samples]);
    }
    let path = root.join("read.tif");
    std::fs::write(&path, bytes)?;
    let mut r = tiff::TiffReader::open(&path)?;
    Ok((0..r.pages.len())
        .map(|i| r.read(i))
        .collect::<tetera_core::Result<_>>()?)
}

/// What export writes, imported, and exported again: the same pixels.
fn read_back(addr: SocketAddr, root: &Path) -> Fallible<()> {
    invoke(addr, "/camera/start_streaming", json!({}))?;
    let one = json!({ "project": PROJECT, "name": "a frame", "kind": { "kind": "single" } });
    let started = invoke(addr, "/capture/capture", one)?;
    let captured = wait_job(addr, started["id"].as_str().ok_or("a job's id")?)?;
    invoke(addr, "/camera/stop_streaming", json!({}))?;
    let source = captured["result"]["dataset"]["id"]
        .as_str()
        .ok_or("the capture's dataset")?
        .to_owned();
    println!("Captured:");
    let got = describe(addr, &source)?;
    for (format, file) in [
        ("png", "frame.png"),
        ("tiff", "frame.tif"),
        ("ome_tiff", "image.ome.tif"),
    ] {
        let first = export(addr, &source, format)?;
        let id = import(addr, file, &first)?;
        describe(addr, &id)?;
        let again = export(addr, &id, format)?;
        if pixels(format, &first, root)? != pixels(format, &again, root)? {
            return Err(format!("{file}: other pixels, exported again").into());
        }
        println!("  exported again: the same pixels");
    }
    let thumbnail = download(addr, got["thumbnail"].as_str().ok_or("a thumbnail")?)?;
    let id = import(addr, "thumbnail.jpg", &thumbnail)?;
    describe(addr, &id)?;
    Ok(())
}
