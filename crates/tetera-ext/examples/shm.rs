//! A frame to a Python worker and back (P2.04b, ADR-0028): a worker is started and welcomed;
//! a 20 MP raw frame goes to it through shared memory, its node inverts the frame, and the
//! result comes back and is checked. The time of each trip is printed, and how much of it was
//! the node's own work. Then a node that the worker can't run fails, and the next one runs.
//!
//! Run it with `cargo run --release -p tetera-ext --example shm`; it needs uv. `-- --smoke`
//! takes a small frame, and runs only with `TETERA_PYTHON=1`.

use std::time::{Duration, Instant};
use tetera_core::{Error, Result};
use tetera_ext::Data;
use tetera_ext::worker::Channel;

#[allow(
    dead_code,
    reason = "the example takes what it needs of tetera-shm's helper"
)]
#[path = "../../tetera-shm/src/tests/python.rs"]
mod python;

fn main() -> Result<()> {
    let smoke = std::env::args().any(|a| a == "--smoke");
    if smoke && !python::enabled() {
        println!("Python skipped: set TETERA_PYTHON=1 to run it");
        return Ok(());
    }
    let failed = |e: &dyn std::fmt::Display| Error::internal(e.to_string());
    let (width, height, trips) = if smoke {
        (64, 48, 2)
    } else {
        (5_472, 3_648, 5)
    };

    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/shm.py");
    let start = Instant::now();
    let (mut child, mut channel) =
        Channel::spawn(python::python([script])).map_err(|e| failed(&e))?;
    // The first start may have to make uv's environment.
    channel
        .set_timeout(Some(Duration::from_secs(60)))
        .map_err(|e| failed(&e))?;
    let hello = channel.welcome().map_err(|e| failed(&e))?;
    println!(
        "A worker: Python {}, SDK {}, started in {:.0} ms",
        hello.python,
        hello.sdk,
        start.elapsed().as_secs_f64() * 1e3
    );

    let sites: Vec<u16> = (0..width * height).map(|i| (i % 4_096) as u16).collect();
    let inverted: Vec<u16> = sites.iter().map(|v| 4_095 - v).collect();
    let frame = [Data::Raw {
        width,
        height,
        bayer: 0,
        bits: 12,
        sites,
    }];
    println!("A raw frame of {width} × {height} to it and back:");
    for trip in 1..=trips {
        let start = Instant::now();
        let made = channel
            .run("invert", serde_json::json!({}), &frame)
            .map_err(|e| failed(&e))?;
        let whole = start.elapsed().as_secs_f64() * 1e3;
        let [Data::Raw { sites, .. }, Data::Scalar(work)] = &made[..] else {
            return Err(Error::internal("not a frame and a number"));
        };
        if *sites != inverted {
            return Err(Error::internal("the samples aren't what they should be"));
        }
        println!("  trip {trip}: {whole:.1} ms, {work:.1} ms of it the node's own work");
    }

    match channel.run("invert", serde_json::json!({}), &[Data::Scalar(1.0)]) {
        Ok(_) => return Err(Error::internal("a number was inverted as a frame")),
        Err(why) => println!("A number instead of a frame: refused, {why}"),
    }
    channel
        .run("invert", serde_json::json!({}), &frame)
        .map_err(|e| failed(&e))?;
    println!("And the next frame was served");
    drop(channel);
    let status = child.wait().map_err(|e| failed(&e))?;
    println!("The channel closed, the worker ended: {status}");
    Ok(())
}
