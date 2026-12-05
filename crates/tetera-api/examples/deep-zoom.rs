//! Deep zoom (P3.03a): a stitched scan served a tile at a time, in Deep Zoom's format.
//!
//! 1. A 5 × 5 snake is scanned over the section at 10× and stitched into one picture, as the
//!    example `stitch` does: a pyramid in 8-bit colour.
//! 2. Its DZI file, `/api/v1/zoom/{id}/image.dzi`, is fetched and printed.
//! 3. Tiles of each of Deep Zoom's levels, from a single pixel to the whole mosaic, are fetched
//!    from `…/image_files/{level}/{col}_{row}.jpg`: every tile of a small level, and the corners,
//!    edges and an even spread of a large one. Each is checked against the mosaic's pixels, as
//!    the store keeps them; a level the pyramid lacks, below its coarsest, against its colour.
//! 4. Each tile's time is printed, as the server's `Server-Timing` gives it and as the round
//!    trip took: the median must be 10 ms or less in a release build.
//!
//! Run it with `cargo run --release -p tetera-api --features cuda --example deep-zoom`. Without
//! CUDA the tiles are 912 × 608. `-- --smoke` stitches 2 × 2 tiles of 912 × 608 on the CPU, and
//! only prints the times, as it isn't optimised.

use serde_json::json;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use tetera_api::instrument::Instrument;
use tetera_api::zoom::{dzi_path, tile_path};
use zarrs::array::{Array, ArraySubset};
use zarrs::filesystem::FilesystemStore;

#[allow(
    dead_code,
    reason = "the example takes what it needs of the loader's library builder"
)]
#[path = "../../tetera-ext/src/tests/libraries.rs"]
mod libraries;

#[allow(dead_code, reason = "each example takes what it needs of the helpers")]
#[path = "http/mod.rs"]
mod http;
use http::{Fallible, invoke};

#[path = "stitched/mod.rs"]
mod stitched;

/// The most tiles fetched of a level, across and down.
const SPREAD: u32 = 8;

fn main() -> Fallible<()> {
    let smoke = std::env::args().any(|a| a == "--smoke");
    let instrument = stitched::instrument(smoke)?;
    let root = std::env::temp_dir().join(format!("tetera-deep-zoom-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let runtime = tokio::runtime::Runtime::new()?;
    let result = run(&runtime, &instrument, &root, smoke);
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
    smoke: bool,
) -> Fallible<()> {
    let server = stitched::serve(runtime, instrument, root)?;
    let addr = server.addr;
    stitched::calibrate(addr, smoke)?;
    let dataset = stitched::scan(addr, instrument, smoke)?;
    let began = Instant::now();
    let stitched = stitched::stitch(addr, &dataset)?;
    let id = stitched["mosaic"].as_str().ok_or("no mosaic")?.to_owned();
    println!(
        "Stitched in {:.1} s: the mosaic, artifact {id}.",
        began.elapsed().as_secs_f64()
    );

    // The DZI file, and the pyramid's own levels, as the dataset lists it.
    let (dzi, _, _) = fetch(addr, &dzi_path(&id))?;
    let dzi = String::from_utf8(dzi)?;
    println!("\nGET {}\n{dzi}", dzi_path(&id));
    let listed = invoke(addr, "/datasets/artifacts", json!({ "id": dataset }))?;
    let about = listed
        .as_array()
        .and_then(|l| l.iter().find(|a| a["info"]["id"] == id.as_str()))
        .ok_or("the mosaic isn't listed")?["info"]["about"]
        .clone();
    let kept: Vec<[u32; 2]> = serde_json::from_value(about["levels"].clone())?;
    let size = kept[0];
    let expected = format!(r#"<Size Width="{}" Height="{}"/>"#, size[0], size[1]);
    if !dzi.contains(&expected) {
        return Err(format!("the DZI file doesn't say {expected}").into());
    }
    let image = find(&root.join("data"), &id)?.join("image.ome.zarr");
    let store = Arc::new(FilesystemStore::new(&image)?);
    // The levels the pyramid lacks, below its coarsest: each the one above halved.
    let coarsest = kept.len() - 1;
    let mut made = vec![(
        kept[coarsest],
        read(&store, coarsest, [0, 0], kept[coarsest])?,
    )];
    while made.last().is_some_and(|(size, _)| *size != [1, 1]) {
        let (size, samples) = made.last().ok_or("a level")?;
        made.push(halved(*size, samples));
    }

    // Each level's tiles, from a pixel up.
    let top = size[0].max(size[1]).next_power_of_two().trailing_zeros();
    println!(
        "Deep Zoom's levels 0 to {top}; the pyramid has {} of them.",
        kept.len()
    );
    println!(
        "  level   size            tiles      fetched   off at most   server ms   round trip ms"
    );
    let mut server_ms = Vec::new();
    for level in 0..=top {
        let k = (top - level) as usize;
        let side = size.map(|s| s.div_ceil(1 << (top - level)));
        let tiles = side.map(|s| s.div_ceil(256));
        let pick = |n: u32| -> Vec<u32> {
            let mut picked: Vec<u32> = (0..SPREAD.min(n))
                .map(|i| i * (n - 1) / (SPREAD.min(n) - 1).max(1))
                .collect();
            picked.dedup();
            picked
        };
        let (mut times, mut trips, mut worst) = (Vec::new(), Vec::new(), 0.0f64);
        for row in pick(tiles[1]) {
            for col in pick(tiles[0]) {
                let path = tile_path(&id, level, [col, row]);
                let (jpeg, timing, trip) = fetch(addr, &path)?;
                let decoded = tetera_imaging::jpeg::decode_rgb(&jpeg)?;
                let at = [col * 256, row * 256];
                let want = [0, 1].map(|i| 256.min(side[i] - at[i]));
                if [decoded.width(), decoded.height()] != want {
                    return Err(
                        format!("{path}: {} × {}", decoded.width(), decoded.height()).into(),
                    );
                }
                let samples = match kept.get(k) {
                    Some(_) => read(&store, k, at, want)?,
                    None => made[k - coarsest].1.clone(),
                };
                // JPEG at quality 85 is off by about 3 on the section's fine detail; a tile out
                // of place, by tens. A tile of a few pixels loses its colour's detail to JPEG's
                // halved chroma, and a little of its colour: it is checked by its colour on
                // average.
                let (off, most) = match want[0].min(want[1]) >= 64 {
                    true => (difference(decoded.data(), &samples), 6.0),
                    false => {
                        let colours = mean(&samples).into_iter().zip(mean(decoded.data()));
                        (colours.map(|(a, b)| (a - b).abs()).fold(0.0, f64::max), 8.0)
                    }
                };
                if off > most {
                    return Err(format!("{path}: off by {off:.1} on average").into());
                }
                worst = worst.max(off);
                times.push(timing.ok_or("no Server-Timing")?);
                trips.push(trip);
            }
        }
        println!(
            "  {level:>5}   {:>6} × {:<6}  {:>4} × {:<4}  {:>7}   {worst:>11.1}   {:>9.2}   {:>13.2}{}",
            side[0],
            side[1],
            tiles[0],
            tiles[1],
            times.len(),
            median(&mut times.clone()),
            median(&mut trips),
            if k < kept.len() {
                ""
            } else {
                "   made by averaging"
            }
        );
        server_ms.extend(times);
    }
    let cold = median(&mut server_ms);
    println!(
        "\n{} tiles, each read from the pyramid: the median {cold:.2} ms on the server.",
        server_ms.len()
    );
    if !smoke && cold > 10.0 {
        return Err(format!("a cold tile's median is {cold:.2} ms: more than 10").into());
    }
    server.stop(runtime)
}

/// `GET path`: its body, the server's time from `Server-Timing`, ms, and the round trip's, ms.
fn fetch(addr: std::net::SocketAddr, path: &str) -> Fallible<(Vec<u8>, Option<f64>, f64)> {
    let began = Instant::now();
    let mut s = std::net::TcpStream::connect(addr)?;
    write!(
        s,
        "GET {path} HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n"
    )?;
    let mut answer = Vec::new();
    s.read_to_end(&mut answer)?;
    let trip = began.elapsed().as_secs_f64() * 1e3;
    let end = answer
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or("an answer")?;
    let head = String::from_utf8_lossy(&answer[..end]);
    if !head.starts_with("HTTP/1.1 200") {
        return Err(format!("{path}: {head}").into());
    }
    let timing = head
        .lines()
        .find_map(|l| {
            l.to_ascii_lowercase()
                .strip_prefix("server-timing:")
                .map(str::to_owned)
        })
        .and_then(|t| t.split("dur=").nth(1)?.trim().parse().ok());
    Ok((answer[end + 4..].to_vec(), timing, trip))
}

/// `size` pixels at `at` of the pyramid's level `level`: interleaved, as a JPEG decodes.
fn read(
    store: &Arc<FilesystemStore>,
    level: usize,
    at: [u32; 2],
    size: [u32; 2],
) -> Fallible<Vec<u8>> {
    let array = Array::open(store.clone(), &format!("/{level}"))?;
    let [x, y, w, h] = [at[0], at[1], size[0], size[1]].map(u64::from);
    let planes: Vec<u8> =
        array.retrieve_array_subset(&ArraySubset::new_with_ranges(&[0..3, y..y + h, x..x + w]))?;
    let n = (w * h) as usize;
    Ok((0..n)
        .flat_map(|i| [0, 1, 2].map(|c| planes[c * n + i]))
        .collect())
}

/// A colour picture of `size`, interleaved, halved: each pixel the mean of the two by two it
/// halves, or of fewer at an odd edge, rounded. Its size, and its samples.
fn halved(size: [u32; 2], samples: &[u8]) -> ([u32; 2], Vec<u8>) {
    let [w, h] = size.map(|s| s as usize);
    let half = size.map(|s| s.div_ceil(2));
    let mut out = Vec::new();
    for y in 0..h.div_ceil(2) {
        for x in 0..w.div_ceil(2) {
            for c in 0..3 {
                let (mut sum, mut n) = (0.0, 0.0);
                for yy in 2 * y..(2 * y + 2).min(h) {
                    for xx in 2 * x..(2 * x + 2).min(w) {
                        sum += f64::from(samples[(yy * w + xx) * 3 + c]);
                        n += 1.0;
                    }
                }
                out.push((sum / n).round() as u8);
            }
        }
    }
    (half, out)
}

/// The mean absolute difference of two pictures' samples.
fn difference(a: &[u8], b: &[u8]) -> f64 {
    a.iter()
        .zip(b)
        .map(|(&a, &b)| f64::from(a.abs_diff(b)))
        .sum::<f64>()
        / a.len() as f64
}

/// The mean of each of a colour picture's channels.
fn mean(samples: &[u8]) -> [f64; 3] {
    let n = (samples.len() / 3) as f64;
    [0, 1, 2].map(|c| {
        samples
            .iter()
            .skip(c)
            .step_by(3)
            .map(|&v| f64::from(v))
            .sum::<f64>()
            / n
    })
}

/// The median of `values`, NaN for none.
fn median(values: &mut [f64]) -> f64 {
    if values.is_empty() {
        return f64::NAN;
    }
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

/// The folder named `name` under `dir`.
fn find(dir: &Path, name: &str) -> Fallible<PathBuf> {
    for path in std::fs::read_dir(dir)?.flatten().map(|e| e.path()) {
        if path.file_name() == Some(name.as_ref()) {
            return Ok(path);
        }
        if path.is_dir()
            && let Ok(found) = find(&path, name)
        {
            return Ok(found);
        }
    }
    Err(format!("no folder {name} in {}", dir.display()).into())
}
