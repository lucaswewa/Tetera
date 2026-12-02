//! A frame shared with Python (P2.04a, ADR-0028): a 20 MP frame of 12 bits copied into a
//! segment; a Python script that maps it as a NumPy array, read-only, and inverts it into
//! another segment, in place; and the result read back and checked, with the time each takes.
//!
//! Run it with `cargo run --release -p tetera-shm --example segment`; it needs uv. `-- --smoke`
//! takes a small frame, and runs Python only with `TETERA_PYTHON=1`.

use std::time::Instant;
use tetera_core::{Error, Result};
use tetera_shm::Segment;

#[path = "../src/tests/python.rs"]
mod python;

/// What `work` gives, and how long it took, ms.
fn timed<T>(work: impl FnOnce() -> Result<T>) -> Result<(T, f64)> {
    let start = Instant::now();
    let done = work()?;
    Ok((done, start.elapsed().as_secs_f64() * 1e3))
}

fn main() -> Result<()> {
    let smoke = std::env::args().any(|a| a == "--smoke");
    let (width, height) = if smoke { (640, 480) } else { (5_472, 3_648) };
    let frame: Vec<u16> = (0..width * height).map(|i| (i % 4_096) as u16).collect();
    let bytes = frame.len() * 2;
    println!("A frame of {width} × {height}, 12 bits in 16: {bytes} bytes");

    let (mut given, ms) = timed(|| Segment::create(bytes))?;
    let made = Segment::create(bytes)?;
    println!("  segment {} made in {ms:.1} ms", given.name());
    let ((), write) = timed(|| given.write(0, &frame))?;
    println!("  written in {write:.1} ms");

    if smoke && !python::enabled() {
        let mut back = vec![0_u16; frame.len()];
        let ((), read) = timed(|| given.read(0, &mut back))?;
        println!("  read back in {read:.1} ms; Python skipped: set TETERA_PYTHON=1 to run it");
        return same(&back, &frame);
    }

    let script = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/segment.py");
    let (h, w) = (height.to_string(), width.to_string());
    let (said, whole) = timed(|| {
        let args = [script, given.name(), made.name(), &h, &w];
        python::printed(&mut python::python(args)).map_err(Error::internal)
    })?;
    println!("  inverted by NumPy in {said} ms ({whole:.0} ms with Python's own start)");
    let mut back = vec![0_u16; frame.len()];
    let ((), read) = timed(|| made.read(0, &mut back))?;
    println!("  read back in {read:.1} ms");
    let inverted: Vec<u16> = frame.iter().map(|v| 4_095 - v).collect();
    same(&back, &inverted)?;
    let python: f64 = said
        .parse()
        .map_err(|_| Error::internal(format!("Python said `{said}`, not a time")))?;
    println!(
        "Every sample is right. In and out of the segments: {:.1} ms; the work: {python} ms",
        write + read
    );
    Ok(())
}

/// Whether `got` is what was `expected`.
fn same(got: &[u16], expected: &[u16]) -> Result<()> {
    if got == expected {
        Ok(())
    } else {
        Err(Error::internal("the samples aren't what they should be"))
    }
}
