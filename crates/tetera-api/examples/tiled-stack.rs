//! Tiled z-stack (P3.05b): `ext-zstack`'s `zstack.tiled` on the virtual instrument, a z-stack at
//! every tile of a grid, each about its own focus, the focus tracked from tile to tile.
//!
//! 1. `ext-zstack` is installed, and 20× fitted, on a section tilted 5 µm a mm in x and 3 in y
//!    about the simulator's start.
//! 2. A 4 × 4 grid of 11-plane stacks half a depth of field apart, at 10 % overlap, 2 mm along x
//!    from the start, at the nearest y, up or down, where the grid is mostly tissue. Its first
//!    autofocus searches about the start's focus, and finds the tilt's 10 µm.
//! 3. Each tile's true focus, the section's middle at its middle, read over HTTP (P3.05a′),
//!    against its stack as its frames record it: within the stack's middle third. Beside it,
//!    where it would have been in a stack about the first tile's focus, as one autofocus for
//!    the whole grid would have put each.
//! 4. How many autofocus runs it took: fewer than one a tile.
//!
//! Run it with `cargo run --release -p tetera-api --features cuda --example tiled-stack`, for the
//! MIChrome 20's 5,472 × 3,648 on the GPU. `-- --smoke` takes 3 × 2 tiles of 5 planes on a
//! 96 × 72 sensor on the CPU, its tiles too small for the tilt to show.

use serde_json::{Value, json};
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;
use tetera_api::instrument::{
    Instrument, ObjectivesConfig, Sample, SensorSize, SimulatorConfig, SurfaceTruth,
};
use tetera_hal::objective::ObjectiveMount;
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

/// The simulator's start, µm: the section tilts about it, its middle in focus there at 1,002.
const START: [f64; 3] = [5_800.0, 6_100.0, 1_002.0];
/// The section's tilt, µm a mm, in x and in y.
const TILT: [f64; 2] = [5.0, 3.0];
/// How far along x from the start the grid's first tile is, µm.
const ALONG: f64 = 2_000.0;
/// How much of the grid is to be tissue: the section has holes, and is 60 to 85 % tissue over
/// any grid's 2.4 × 1.6 mm.
const MOSTLY: f64 = 0.75;

fn main() -> Fallible<()> {
    let smoke = std::env::args().any(|a| a == "--smoke");
    let simulator = SimulatorConfig {
        gpu: !smoke,
        sensor: if smoke {
            SensorSize::Tiny
        } else {
            SensorSize::Auto
        },
        // The smoke run's clock ten times as fast, as `autofocus`'s.
        clock_rate: if smoke { 10.0 } else { 1.0 },
        start: START,
        sample: Some(Sample {
            surface: Some(SurfaceTruth {
                tilt_um_per_mm: TILT,
                ..SurfaceTruth::FLAT
            }),
            ..Sample::default()
        }),
        ..SimulatorConfig::default()
    };
    let instrument = Arc::new(Instrument::new(&simulator, &ObjectivesConfig::default())?);
    instrument.objectives.fit(Some("20x"))?;
    let root = std::env::temp_dir().join(format!("tetera-tiled-stack-{}", std::process::id()));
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
    let server = stitched::serve_with(runtime, instrument, root, &["ext-zstack"])?;
    let result = stacks(server.addr, instrument, smoke);
    let stopped = server.stop(runtime);
    result.and(stopped)
}

/// The grid's stacks, each tile's checked against its truth.
fn stacks(addr: SocketAddr, instrument: &Instrument, smoke: bool) -> Fallible<()> {
    let o = instrument.objectives.fitted().ok_or("no objective")?;
    let d = depth_of_field(
        o.magnification,
        o.numerical_aperture,
        instrument.sensor_pixel_um(),
    );
    let sensor = instrument.compute().sensor;
    let pixel = instrument.sensor_pixel_um() / o.magnification;
    let field = [f64::from(sensor[0]) * pixel, f64::from(sensor[1]) * pixel];
    let (tiles, planes): ([u32; 2], u32) = if smoke { ([3, 2], 5) } else { ([4, 4], 11) };
    let extent = [0, 1].map(|i| field[i] * (1.0 + 0.9 * f64::from(tiles[i] - 1)));
    // The grid from its first tile's corner: mostly tissue.
    let x = START[0] + ALONG;
    let corner = |y: f64| [x - field[0] / 2.0, y - field[1] / 2.0];
    let (y, share) = nearest(|y| tissue(addr, corner(y), extent))?;
    println!(
        "\nA {} × {} grid of {planes}-plane stacks at 10 % overlap, its tiles {:.0} × {:.0} µm, its first at ({x}, {y}) µm, {:.0} % of it tissue. The section tilts {} µm a mm in x and {} in y; the depth of field is {d:.2} µm.",
        tiles[0],
        tiles[1],
        field[0],
        field[1],
        100.0 * share,
        TILT[0],
        TILT[1],
    );

    invoke(
        addr,
        "/datasets/create_project",
        json!({ "name": "Example" }),
    )?;
    let began = Instant::now();
    let asked = json!({
        "project": "Example", "name": "a tiled stack",
        "x": x, "y": y, "tiles": tiles, "planes": planes,
    });
    let result = stitched::workflow(addr, "zstack.tiled", asked)?;
    let took = began.elapsed().as_secs_f64();
    let dataset = result["dataset"].as_str().ok_or("no dataset")?;
    let z_step = result["z_step_um"].as_f64().ok_or("no step")?;
    let foci = result["foci"].as_array().ok_or("no foci")?;
    let runs = result["autofocus_runs"].as_u64().ok_or("no runs")?;
    let count = (tiles[0] * tiles[1]) as usize;
    let n = planes as usize;
    let taken = frames(addr, dataset)?;
    if foci.len() != count || taken.len() != count * n {
        return Err(format!(
            "{} foci and {} frames, for {count} tiles of {n}",
            foci.len(),
            taken.len()
        )
        .into());
    }
    println!(
        "Taken in {took:.1} s: {} frames, the planes {z_step:.2} µm apart, with {runs} autofocus runs for {count} tiles.",
        taken.len()
    );
    for unfocused in result["unfocused"].as_array().into_iter().flatten() {
        println!("  No focus at {}: {}", unfocused["tile"], unfocused["why"]);
    }

    // Each tile's true focus in its stack: 0 at its lowest plane, 1 at its highest.
    println!(
        "\nEach tile: how its focus was had, predicted or by autofocus, and where its true focus is in its stack, from 0 at its lowest plane to 1 at its highest; then in a stack about the first tile's focus."
    );
    let half = z_step * (n - 1) as f64 / 2.0;
    let first = foci[0]["focus"].as_f64().ok_or("no first focus")?;
    let third = 1.0 / 3.0..=2.0 / 3.0;
    let (mut outside, mut outside_first) = (Vec::new(), 0);
    for (t, f) in foci.iter().enumerate() {
        let name = f["tile"].as_str().ok_or("a tile without its name")?;
        let stack = &taken[t * n..(t + 1) * n];
        let wide = planes.to_string().len();
        let named = (0..n).all(|k| stack[k].name == format!("{name} z{:0wide$}", k + 1));
        if !named {
            return Err(format!("tile {name}'s frames named {}…", stack[0].name).into());
        }
        let (lowest, highest) = (stack[0].truth[2], stack[n - 1].truth[2]);
        let middle = stack[n / 2].truth;
        let truth = focus(addr, middle[0], middle[1])?;
        let place = (truth - lowest) / (highest - lowest);
        let place_first = (truth - (first - half)) / (2.0 * half);
        if !third.contains(&place) {
            outside.push(name.to_owned());
        }
        if !third.contains(&place_first) {
            outside_first += 1;
        }
        let how = match f["searches"].as_u64().unwrap_or(0) {
            0 => "predicted        ",
            1 => "1 autofocus run  ",
            _ => "2: short, stock  ",
        };
        println!(
            "  {name}  {how}  its true focus {truth:8.2} µm, at {place:4.2} of its stack; {place_first:5.2} of the first's",
        );
    }
    println!(
        "Each stack's true focus within its middle third: {} of {count}. About the first tile's focus, {} of {count} would have been.",
        count - outside.len(),
        count - outside_first
    );
    if !outside.is_empty() {
        return Err(format!("tiles {outside:?}' true focus outside their middle third").into());
    }
    if runs >= count as u64 {
        return Err(format!("{runs} autofocus runs for {count} tiles").into());
    }
    Ok(())
}

/// A frame as its dataset records it.
struct Taken {
    name: String,
    /// Where the stage truly was, µm.
    truth: [f64; 3],
}

/// Dataset `id`'s frames, as its metadata records them.
fn frames(addr: SocketAddr, id: &str) -> Fallible<Vec<Taken>> {
    let got = invoke(addr, "/datasets/get", json!({ "id": id }))?;
    let metadata = &got["metadata"];
    let each = metadata["frames"]
        .as_array()
        .ok_or("the dataset's frames")?;
    let names = metadata["names"].as_array().ok_or("the frames' names")?;
    each.iter()
        .zip(names)
        .map(|(frame, name)| {
            let p = &frame["truth"];
            match (p["x"].as_f64(), p["y"].as_f64(), p["z"].as_f64()) {
                (Some(x), Some(y), Some(z)) => Ok(Taken {
                    name: name.as_str().unwrap_or_default().to_owned(),
                    truth: [x, y, z],
                }),
                _ => Err(format!("a frame without its truth: {frame}").into()),
            }
        })
        .collect()
}

/// How much of the rectangle `size` µm from `corner` is tissue: the ground truth's mask, its
/// mean on a grid of some 100 points along its longer side.
fn tissue(addr: SocketAddr, corner: [f64; 2], size: [f64; 2]) -> Fallible<f64> {
    let region = json!({
        "x": [corner[0], corner[0] + size[0]],
        "y": [corner[1], corner[1] + size[1]],
    });
    let step = size[0].max(size[1]) / 100.0;
    let truth = invoke(
        addr,
        "/simulation/ground_truth",
        json!({ "region": region, "step": step, "nuclei": false }),
    )?;
    let mask: Vec<f64> = truth["tissue"]
        .as_array()
        .ok_or_else(|| format!("no mask: {truth}"))?
        .iter()
        .filter_map(Value::as_f64)
        .collect();
    Ok(mask.iter().sum::<f64>() / mask.len().max(1) as f64)
}

/// The y nearest the start's, up or down in steps of 100 µm within 3 mm, whose `share` is at
/// least [`MOSTLY`]: the y, and its share.
fn nearest(share: impl Fn(f64) -> Fallible<f64>) -> Fallible<(f64, f64)> {
    for k in 0..=30 {
        for y in [
            START[1] + 100.0 * f64::from(k),
            START[1] - 100.0 * f64::from(k),
        ] {
            let s = share(y)?;
            if s >= MOSTLY {
                return Ok((y, s));
            }
        }
    }
    Err("no grid's place within 3 mm is mostly tissue".into())
}
