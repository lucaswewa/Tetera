//! Raster and position scans (P3.04b): `ext-scans`' two workflows on the virtual instrument,
//! beside the stock snake.
//!
//! 1. `ext-scans` and `ext-stitch` are installed, and 10× calibrated, as `stitch` does.
//! 2. The stock snake takes 5 × 5 tiles over the section at 10 % overlap, focused at the first;
//!    then `scans.raster` takes the same rectangle the same way, every row along +x.
//! 3. A tile's time along a row, from one frame's exposure to the next's: each scan's median,
//!    and the raster's return to each row's start.
//! 4. The stage's error at each tile, where it said it was against where it truly was, as the
//!    frames record it. The snake takes its rows both ways, so its x is short by half the
//!    backlash one way or the other; the raster's, always the same way.
//! 5. Both are stitched, and each tile on tissue checked against its truth: within a pixel.
//! 6. Ten places on tissue are written to a CSV file, or read from `--places <file>`, and
//!    `scans.positions` takes each, autofocused. Two are given a z out of focus. Each frame must
//!    be in focus: within half the depth of field of the simulator's true focus, the section's
//!    middle where the frame was taken, on its tilted and bowed surface (P3.05a), so that the
//!    depth of field holds it. The true focus is read over HTTP, the simulation's ground truth
//!    (P3.05a′).
//!
//! Run it with `cargo run --release -p tetera-api --features cuda --example scans`, for tiles of
//! the MIChrome 20's 5,472 × 3,648 on the GPU. `-- --smoke` takes 2 × 2 tiles and three places,
//! of 912 × 608 on the CPU, none of them focused: the simulator starts in focus, and three
//! autofocuses on the CPU in a debug build take longer than a gate's smoke run is given. Its
//! tiles' times are printed but not compared, two along a row each being too few.

use serde_json::{Value, json};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;
use tetera_api::instrument::{Instrument, Sample, SimulatorConfig};
use tetera_hal::ObjectiveMount;
use tetera_workflows::depth_of_field;

#[allow(
    dead_code,
    reason = "the example takes what it needs of the loader's library builder"
)]
#[path = "../../tetera-ext/src/tests/libraries.rs"]
mod libraries;

#[allow(dead_code, reason = "each example takes what it needs of the helpers")]
#[path = "http/mod.rs"]
mod http;
use http::{Fallible, focus, invoke};

#[allow(dead_code, reason = "each example takes what it needs of the helpers")]
#[path = "stitched/mod.rs"]
mod stitched;
use stitched::Rectangle;

fn main() -> Fallible<()> {
    let args: Vec<String> = std::env::args().collect();
    let smoke = args.iter().any(|a| a == "--smoke");
    let places = match args.iter().position(|a| a == "--places") {
        Some(i) => Some(args.get(i + 1).ok_or("--places takes a CSV file")?.clone()),
        None => None,
    };
    let instrument = stitched::instrument(smoke)?;
    let root = std::env::temp_dir().join(format!("tetera-scans-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let runtime = tokio::runtime::Runtime::new()?;
    let result = run(&runtime, &instrument, &root, smoke, places.as_deref());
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
    places: Option<&str>,
) -> Fallible<()> {
    let server = stitched::serve_with(runtime, instrument, root, &["ext-stitch", "ext-scans"])?;
    let addr = server.addr;
    stitched::calibrate(addr, smoke)?;

    // The snake, then the raster over the same rectangle.
    let rectangle = Rectangle::new(instrument, smoke)?;
    let snake = stitched::scan_over(addr, &rectangle, smoke)?;
    let [x0, y0, x1, y1] = rectangle.corners;
    let autofocus = if smoke { "never" } else { "first" };
    let asked = json!({
        "project": "Example", "name": "a raster",
        "x0": x0, "y0": y0, "x1": x1, "y1": y1, "overlap": 0.1,
        "autofocus": { "at": autofocus },
    });
    let began = Instant::now();
    let rastered = stitched::workflow(addr, "scans.raster", asked)?;
    let raster = rastered["dataset"]
        .as_str()
        .ok_or("the raster made no dataset")?;
    println!(
        "Rastered {} tiles in {:.1} s, each row along +x from its start.",
        rastered["grid"],
        began.elapsed().as_secs_f64()
    );
    let (snaked, rastered) = (frames(addr, &snake)?, frames(addr, raster)?);
    let n = rectangle.tiles as usize;
    let tiles = n * n;
    if snaked.len() != tiles || rastered.len() != tiles {
        return Err(format!(
            "{} and {} frames, not {tiles}",
            snaked.len(),
            rastered.len()
        )
        .into());
    }
    if rastered[0].name != "r1c1" || rastered[tiles - 1].name != format!("r{n}c{n}") {
        return Err(format!(
            "the raster's tiles named {} … {}",
            rastered[0].name,
            rastered[tiles - 1].name
        )
        .into());
    }

    // A tile's time along a row, and the raster's returns.
    let apart = |frames: &[Taken], returns: bool| {
        let mut ms: Vec<f64> = (1..frames.len())
            .filter(|i| (i % n == 0) == returns)
            .map(|i| (frames[i].start_ns - frames[i - 1].start_ns) as f64 / 1e6)
            .collect();
        median(&mut ms)
    };
    let (snake_tile, raster_tile) = (apart(&snaked, false), apart(&rastered, false));
    println!(
        "\nA tile along a row, from one frame's exposure to the next's, the median: the snake's {snake_tile:.0} ms, the raster's {raster_tile:.0} ms. The raster's return to a row's start: {:.0} ms.",
        apart(&rastered, true)
    );
    // The smoke run's two tiles along a row each are too few to compare: each tile waits for
    // the live stream's next frame, a step of some 140 ms on its clock.
    if !smoke && raster_tile > 1.1 * snake_tile {
        return Err(format!(
            "the raster's tile took {raster_tile:.0} ms, the snake's {snake_tile:.0}"
        )
        .into());
    }

    // The stage's error at each tile.
    println!(
        "\nThe stage's error at each tile, where it said it was less where it truly was, µm: the mean, and σ."
    );
    let mut spreads = [0.0; 2];
    for (k, (what, frames)) in [("the snake ", &snaked), ("the raster", &rastered)]
        .into_iter()
        .enumerate()
    {
        let [x, y] = [0, 1].map(|axis| {
            let errors: Vec<f64> = frames
                .iter()
                .map(|f| f.position[axis] - f.truth[axis])
                .collect();
            spread(&errors)
        });
        println!(
            "  {what}: x {:+.2} ± {:.2}, y {:+.2} ± {:.2}",
            x[0], x[1], y[0], y[1]
        );
        spreads[k] = x[1];
    }
    if spreads[1] > spreads[0] / 2.0 {
        return Err(format!(
            "the raster's x spread by {:.2} µm, the snake's by {:.2}",
            spreads[1], spreads[0]
        )
        .into());
    }

    // Both stitched.
    let mut on_tissue = Vec::new();
    for (what, dataset) in [("snake", snake.as_str()), ("raster", raster)] {
        let stitched = stitched::stitch(addr, dataset)?;
        let placed = stitched::placed(addr, instrument, dataset, &stitched)?;
        let [worst, stage_worst] = placed.worst();
        println!(
            "\nThe {what} stitched: of its pairs, {} used, {} unsure, {} missed. Its {} tiles on tissue are within {worst:.2} pixel of their truths, and {stage_worst:.2} where the stage put them.",
            stitched["used"],
            stitched["unsure"],
            stitched["missed"],
            placed.on_tissue.len()
        );
        if placed.on_tissue.len() < 2 || worst > 1.0 {
            return Err(format!(
                "the {what}: {} tiles on tissue, the worst {worst} pixels off",
                placed.on_tissue.len()
            )
            .into());
        }
        on_tissue = placed.on_tissue;
    }

    // Places on tissue, autofocused but in the smoke run. The true focus is the section's
    // middle where each is, on its surface (P3.05a): the ground truth's (P3.05a′).
    let middle =
        SimulatorConfig::default().section_z + f64::from(Sample::default().thickness) / 2.0;
    let d = depth(instrument)?;
    let csv = match places {
        Some(file) => std::fs::read_to_string(file)?,
        None => {
            let wanted = if smoke { 3 } else { 10 };
            let file = root.join("places.csv");
            let written = write_places(&rastered, &on_tissue, rectangle.field, wanted, |x, y| {
                Ok(focus(addr, x, y)? + 2.0 * d)
            })?;
            std::fs::write(&file, &written)?;
            println!(
                "\n{wanted} places on the raster's tissue, written to {}:\n{written}",
                file.display()
            );
            written
        }
    };
    let list = read_places(&csv)?;
    let asked =
        json!({ "project": "Example", "name": "places", "places": list, "autofocus": !smoke });
    let began = Instant::now();
    let ended = stitched::workflow(addr, "scans.positions", asked)?;
    let at = frames(addr, ended["dataset"].as_str().ok_or("no dataset")?)?;
    let truths = at
        .iter()
        .map(|t| focus(addr, t.truth[0], t.truth[1]))
        .collect::<Fallible<Vec<f64>>>()?;
    let how = if smoke {
        "none focused, each at the start's z".to_string()
    } else {
        format!("each autofocused: {} found", ended["focused"])
    };
    println!(
        "Took {} places in {:.1} s, {how}. The true focus is the section's middle, {middle} µm at the start and {:.2} to {:.2} µm here; the depth of field {d:.2} µm.",
        at.len(),
        began.elapsed().as_secs_f64(),
        truths.iter().copied().fold(f64::INFINITY, f64::min),
        truths.iter().copied().fold(f64::NEG_INFINITY, f64::max),
    );
    for missed in ended["unfocused"].as_array().into_iter().flatten() {
        println!("  No focus at {}: {}", missed["at"], missed["why"]);
    }
    println!("  place        x µm      y µm      z µm   from the focus");
    let mut worst: f64 = 0.0;
    for ((taken, asked), truth) in at.iter().zip(&list).zip(&truths) {
        let off = taken.truth[2] - truth;
        worst = worst.max(off.abs() / d);
        println!(
            "  {:<8} {:>9.1} {:>9.1} {:>9.2}   {off:+.2} µm, {:+.2} d{}",
            taken.name,
            taken.position[0],
            taken.position[1],
            taken.position[2],
            off / d,
            if asked["z"].is_number() {
                "   given a z out of focus"
            } else {
                ""
            }
        );
        if taken.name != asked["name"] {
            return Err(
                format!("a frame named {:?} for place {}", taken.name, asked["name"]).into(),
            );
        }
    }
    if at.len() != list.len() || worst > 0.5 {
        return Err(format!(
            "{} frames of {} places, the worst {worst:.2} depths of field from the focus",
            at.len(),
            list.len()
        )
        .into());
    }
    server.stop(runtime)
}

/// A frame of a dataset: its name, when its exposure started, ns, and where the stage said it
/// was and truly was, µm.
struct Taken {
    name: String,
    start_ns: u64,
    position: [f64; 3],
    truth: [f64; 3],
}

/// Dataset `id`'s frames, as its metadata records them.
fn frames(addr: std::net::SocketAddr, id: &str) -> Fallible<Vec<Taken>> {
    let got = invoke(addr, "/datasets/get", json!({ "id": id }))?;
    let metadata = &got["metadata"];
    let each = metadata["frames"]
        .as_array()
        .ok_or("the dataset's frames")?;
    let names = metadata["names"].as_array();
    let xyz = |frame: &Value, what: &str| -> Fallible<[f64; 3]> {
        let p = &frame[what];
        match (p["x"].as_f64(), p["y"].as_f64(), p["z"].as_f64()) {
            (Some(x), Some(y), Some(z)) => Ok([x, y, z]),
            _ => Err(format!("a frame without its {what}: {frame}").into()),
        }
    };
    each.iter()
        .enumerate()
        .map(|(i, frame)| {
            Ok(Taken {
                name: names
                    .and_then(|n| n[i].as_str())
                    .unwrap_or_default()
                    .to_owned(),
                start_ns: frame["exposure_start"]
                    .as_u64()
                    .ok_or("no exposure's start")?,
                position: xyz(frame, "position")?,
                truth: xyz(frame, "truth")?,
            })
        })
        .collect()
}

/// The median of `values`.
fn median(values: &mut [f64]) -> f64 {
    values.sort_by(f64::total_cmp);
    values.get(values.len() / 2).copied().unwrap_or(f64::NAN)
}

/// The mean of `values`, and their σ.
fn spread(values: &[f64]) -> [f64; 2] {
    let n = values.len() as f64;
    let mean = values.iter().sum::<f64>() / n;
    let var = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n;
    [mean, var.sqrt()]
}

/// The fitted objective's depth of field, µm.
fn depth(instrument: &Instrument) -> Fallible<f64> {
    let o = instrument.objectives.fitted().ok_or("no objective")?;
    Ok(depth_of_field(
        o.magnification,
        o.numerical_aperture,
        instrument.sensor_pixel_um(),
    ))
}

/// A CSV of `wanted` places, spread over the tiles on tissue of `tiles`, each a tenth of the
/// `field` right of and above its tile's middle. Every fourth is given z `off`, out of focus;
/// the rest none, to be taken at the last focus.
fn write_places(
    tiles: &[Taken],
    on_tissue: &[usize],
    field: [f64; 2],
    wanted: usize,
    off: impl Fn(f64, f64) -> Fallible<f64>,
) -> Fallible<String> {
    let count = wanted.min(on_tissue.len());
    if count < wanted.min(3) {
        return Err(format!("{} tiles on tissue, for {wanted} places", on_tissue.len()).into());
    }
    let mut csv = String::from("name,x,y,z\n");
    for k in 0..count {
        let tile = &tiles[on_tissue[k * on_tissue.len() / count]];
        let (x, y) = (
            tile.position[0] + field[0] / 10.0,
            tile.position[1] + field[1] / 10.0,
        );
        let z = if k % 4 == 3 {
            format!("{:.2}", off(x, y)?)
        } else {
            String::new()
        };
        csv += &format!("spot {},{x:.1},{y:.1},{z}\n", k + 1);
    }
    Ok(csv)
}

/// The places of a CSV of `name,x,y,z`, a header first, z left empty for none.
fn read_places(csv: &str) -> Fallible<Vec<Value>> {
    let mut places = Vec::new();
    for (k, line) in csv.lines().enumerate().skip(1) {
        if line.trim().is_empty() {
            continue;
        }
        let cells: Vec<&str> = line.split(',').map(str::trim).collect();
        let number = |i: usize| -> Fallible<f64> {
            let cell = cells
                .get(i)
                .ok_or_else(|| format!("line {}: {line:?}, not name,x,y,z", k + 1))?;
            Ok(cell.parse()?)
        };
        let mut place = json!({ "name": cells[0], "x": number(1)?, "y": number(2)? });
        if cells.get(3).is_some_and(|z| !z.is_empty()) {
            place["z"] = json!(number(3)?);
        }
        places.push(place);
    }
    Ok(places)
}
