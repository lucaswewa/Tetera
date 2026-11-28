//! Calibration targets and the simulator's truths (P1.18a, ADR-0023), at 10× on the virtual
//! instrument, each against what the simulator truly does:
//!
//! - **the truths:** the true pixel at 10× and the camera's rotation;
//! - **a stage micrometer** in a full frame: its lines' period and angle, measured along two
//!   rows, and the pixel and the rotation they give;
//! - **the colour chart:** each patch as the camera sees it, white-balanced on its brightest
//!   grey, against its reference: the sensor's crosstalk greys the colours, for the CCM;
//! - **dark frames:** 16 with the light off, each pixel's mean against its fixed pattern, and
//!   the hot pixels found.
//!
//! Run it with `cargo run --release -p tetera-api --features cuda --example calibration-targets`;
//! `-- --smoke` takes a tiny sensor on the CPU.

use std::time::Duration;
use tetera_api::instrument::{
    Instrument, ObjectivesConfig, SensorSize, SimulatorConfig, TargetKind,
};
use tetera_core::frame::meta::LightState;
use tetera_hal::Stage;
use tetera_hal::camera::{Camera, CameraConfig};
use tetera_hal::illumination::Illumination;
use tetera_hal::objective::ObjectiveMount;
use tetera_sim::Target;
use tetera_sim::light::CHANNEL;
use tetera_sim::noise::Seed;
use tetera_sim::sensor::{FixedPattern, SensorModel, bayer, fixed_at};
use tetera_sim::targets::{CHART, CHART_COLUMNS, CHART_ROWS};

fn main() -> Result<(), Box<dyn std::error::Error>> {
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
    let instrument = Instrument::new(&simulator, &ObjectivesConfig::default())?;
    instrument.objectives.fit(Some("10x"))?;
    let compute = instrument.compute().clone();
    let (w, h) = (compute.sensor[0] as usize, compute.sensor[1] as usize);
    let report = instrument.truths();
    let ten = report
        .objectives
        .iter()
        .find(|o| o.name == "10x")
        .ok_or("no 10x in the catalogue")?;
    let angle = report.truths.mounting_angle_deg;
    println!(
        "The virtual instrument: the camera on the {} ({w} × {h}), at 10×.",
        compute.backend
    );
    println!(
        "The truths: at 10×, truly {:.2}×, a pixel of {:.5} µm, not {:.5}; the camera at {angle}°.",
        ten.magnification,
        ten.pixel_um,
        instrument.sensor_pixel_um() / ten.nominal
    );
    // Whole frames, 12 bits.
    let camera = instrument.camera.as_ref();
    camera.configure(&CameraConfig {
        mode: 0,
        bit_depth: 12,
        ..camera.config()
    })?;
    let snap = || camera.snap(Duration::from_secs(30));
    let counts = |frame: &tetera_core::Frame| -> Vec<u16> {
        let layout = frame.layout();
        frame
            .data()
            .chunks(layout.stride)
            .take(layout.height as usize)
            .flat_map(|r| {
                r[..2 * layout.width as usize]
                    .chunks(2)
                    .map(|b| u16::from_le_bytes([b[0], b[1]]))
            })
            .collect()
    };

    // The micrometer, under the objective.
    instrument.load_target(TargetKind::Micrometer, None)?;
    let raw = counts(&snap()?);
    let (r1, r2) = (h / 2 - h * 5 / 36, h / 2 + h * 5 / 36);
    // A line's run is a micrometre and its blur wide: a longer one is where the row lies
    // along a line across it, which the angle brings it to.
    let widest = (3.0 / ten.pixel_um).ceil() as usize;
    let (a, b) = (lines(&raw, w, r1, widest), lines(&raw, w, r2, widest));
    if a.len() >= 3 && b.len() >= 3 {
        let period = fit_period(&a);
        let mut shifts: Vec<f64> = b
            .iter()
            .map(|c| {
                let near = a
                    .iter()
                    .min_by(|x, y| (*x - c).abs().total_cmp(&(*y - c).abs()));
                c - near.copied().unwrap_or(*c)
            })
            .collect();
        shifts.sort_by(f64::total_cmp);
        let shift = shifts[shifts.len() / 2];
        let theta = (shift / (r2 - r1) as f64).atan();
        let pixel = 10.0 / (period * theta.cos());
        println!(
            "\nThe micrometer: {} lines along a row, {period:.3} pixels apart, {shift:.2} pixels further on {} rows down.",
            a.len(),
            r2 - r1
        );
        println!(
            "  The pixel they give, {pixel:.5} µm, {:+.3} % off the truth; the angle, {:.3}°, {:+.3}° off it.",
            (pixel / ten.pixel_um - 1.0) * 100.0,
            theta.to_degrees(),
            theta.to_degrees() - angle
        );
    } else {
        println!(
            "\nThe micrometer: {} and {} lines, too few to measure on this sensor.",
            a.len(),
            b.len()
        );
    }

    // The colour chart, under the objective: each patch at the true pixel and angle.
    let chart = instrument.load_target(TargetKind::ColourChart, None)?;
    let raw = counts(&snap()?);
    let here = instrument.stage.reading()?.position;
    let (sin, cos) = angle.to_radians().sin_cos();
    let black = f64::from(SensorModel::default().black_level);
    let patch = |i: usize, j: usize| -> Option<[f64; 3]> {
        let (x, y) = Target::patch_centre((chart.centre[0], chart.centre[1]), i, j);
        let (dx, dy) = (
            (x - here.x.um()) / ten.pixel_um,
            (y - here.y.um()) / ten.pixel_um,
        );
        let (col, row) = (
            dx * cos + dy * sin + w as f64 / 2.0 - 0.5,
            -dx * sin + dy * cos + h as f64 / 2.0 - 0.5,
        );
        let half = 50.0 / ten.pixel_um;
        let (mut sum, mut n) = ([0.0f64; 3], [0.0f64; 3]);
        for r in (row - half).max(0.0) as usize..((row + half) as usize).min(h) {
            for c in (col - half).max(0.0) as usize..((col + half) as usize).min(w) {
                let k = bayer(c as u32, r as u32);
                sum[k] += f64::from(raw[r * w + c]) - black;
                n[k] += 1.0;
            }
        }
        (n.iter().all(|&n| n > 0.0)).then(|| std::array::from_fn(|k| sum[k] / n[k]))
    };
    let white = patch(0, 3);
    if let Some(white) = white {
        let gains = [white[1] / white[0], 1.0, white[1] / white[2]];
        println!(
            "\nThe chart, white-balanced on its 0.90 grey, uncorrected for shading: each patch's colour as the camera sees it, against its reference."
        );
        let mut chroma = (0.0, 0.0);
        for j in 0..CHART_ROWS {
            let mut line = String::new();
            for i in 0..CHART_COLUMNS {
                let t = CHART[j * CHART_COLUMNS + i];
                if let Some(c) = patch(i, j) {
                    let n: [f64; 3] = std::array::from_fn(|k| c[k] * gains[k] * 0.9 / white[1]);
                    line += &format!(
                        "  ({:.2} {:.2} {:.2})←({:.2} {:.2} {:.2})",
                        n[0], n[1], n[2], t[0], t[1], t[2]
                    );
                    let spread = |v: [f64; 3]| {
                        v.iter().copied().fold(f64::MIN, f64::max)
                            - v.iter().copied().fold(f64::MAX, f64::min)
                    };
                    if j < 3 {
                        chroma.0 += spread(n);
                        chroma.1 += spread(t.map(f64::from));
                    }
                } else {
                    line += "  (off the frame)";
                }
            }
            println!("{line}");
        }
        println!(
            "  The colours' spread of red, green and blue, seen against the reference: {:.0} %, the crosstalk's greying.",
            chroma.0 / chroma.1 * 100.0
        );
    } else {
        println!("\nThe chart: its grey is off this sensor's frame.");
    }

    // Dark frames, the light off.
    instrument.load(Default::default())?;
    let lit = instrument.light.state(CHANNEL)?;
    instrument
        .light
        .set(CHANNEL, LightState { on: false, ..lit })?;
    let n = if smoke { 4 } else { 16 };
    let mut sum = vec![0.0f64; w * h];
    for _ in 0..n {
        for (s, v) in sum.iter_mut().zip(counts(&snap()?)) {
            *s += f64::from(v);
        }
    }
    instrument.light.set(CHANNEL, lit)?;
    let t = &report.truths;
    let pattern = FixedPattern {
        offset: t.offset_e as f32,
        response: t.response as f32,
        hot_fraction: t.hot_fraction as f32,
        hot_dark_current: t.hot_dark_current as f32,
    };
    let model = SensorModel::default();
    let ms = camera.config().exposure.as_secs_f64() * 1e3;
    let seed = Seed::new(simulator.noise_seed);
    let mut residual = 0.0;
    let mut truly_hot = Vec::new();
    let means: Vec<f64> = sum.iter().map(|s| s / f64::from(n)).collect();
    for (k, mean) in means.iter().enumerate() {
        let (col, row) = ((k % w) as u32, (k / w) as u32);
        let (offset, _, hot) = fixed_at(&pattern, seed, col, row, 1);
        let electrons =
            f64::from(offset) + (f64::from(model.dark_current) + f64::from(hot)) * ms * 1e-3;
        let want = black + electrons / f64::from(model.electrons_per_count);
        residual += (mean - want).powi(2);
        if hot > 0.0 {
            truly_hot.push(k);
        }
    }
    let mut sorted = means.clone();
    sorted.sort_by(f64::total_cmp);
    let quartile = |q: f64| sorted[((sorted.len() - 1) as f64 * q) as usize];
    let median = quartile(0.5);
    let sigma = (quartile(0.75) - quartile(0.25)) / 1.349;
    let found: Vec<usize> = (0..means.len())
        .filter(|&k| means[k] > median + 10.0 * sigma)
        .collect();
    let caught = truly_hot.iter().filter(|k| found.contains(k)).count();
    println!(
        "\nDark frames, {n} with the light off at {ms:.0} ms: each pixel's mean within {:.3} counts rms of its truth, against {:.3} for the read noise alone;",
        (residual / means.len() as f64).sqrt(),
        f64::from(model.read_noise) / f64::from(model.electrons_per_count) / f64::from(n).sqrt()
    );
    println!(
        "  their spread, {sigma:.2} counts, the offsets' {:.2}; {} hot pixels found, {caught} of the {} truly hot among them.",
        t.offset_e / f64::from(model.electrons_per_count),
        found.len(),
        truly_hot.len()
    );
    if smoke {
        println!("\nsmoke: ok");
    }
    Ok(())
}

/// The micrometer's lines along row `row` of `raw`, `w` wide: the centres of its dark runs no
/// wider than `widest`, each pixel against its colour's mean along the row, by the centroid
/// of their darkness.
fn lines(raw: &[u16], w: usize, row: usize, widest: usize) -> Vec<f64> {
    let line = &raw[row * w..(row + 1) * w];
    let mean = |colour: usize| {
        let v: Vec<f64> = (0..w)
            .filter(|&c| bayer(c as u32, row as u32) == colour)
            .map(|c| f64::from(line[c]))
            .collect();
        v.iter().sum::<f64>() / v.len().max(1) as f64
    };
    let means = [mean(0), mean(1), mean(2)];
    let mut centres = Vec::new();
    let mut run: Vec<(usize, f64)> = Vec::new();
    for c in 0..w {
        let t = f64::from(line[c]) / means[bayer(c as u32, row as u32)].max(1.0);
        if t < 0.75 {
            run.push((c, 1.0 - t));
        } else if !run.is_empty() {
            if run[0].0 > 0 && run.len() <= widest {
                let total: f64 = run.iter().map(|(_, d)| d).sum();
                centres.push(run.iter().map(|(k, d)| *k as f64 * d).sum::<f64>() / total);
            }
            run.clear();
        }
    }
    centres
}

/// The spacing of `centres`, by least squares on each one's place in the grid.
fn fit_period(centres: &[f64]) -> f64 {
    let mut gaps: Vec<f64> = centres.windows(2).map(|p| p[1] - p[0]).collect();
    gaps.sort_by(f64::total_cmp);
    let rough = gaps[gaps.len() / 2];
    let k: Vec<f64> = centres
        .iter()
        .map(|c| ((c - centres[0]) / rough).round())
        .collect();
    let n = k.len() as f64;
    let (mk, mc) = (k.iter().sum::<f64>() / n, centres.iter().sum::<f64>() / n);
    let cov: f64 = k
        .iter()
        .zip(centres)
        .map(|(k, c)| (k - mk) * (c - mc))
        .sum();
    let var: f64 = k.iter().map(|k| (k - mk).powi(2)).sum();
    cov / var
}
