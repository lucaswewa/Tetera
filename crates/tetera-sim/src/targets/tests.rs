//! The targets: the error function; the micrometer's lines, the chart's patches and the
//! checkerboard's squares, sharp and blurred; their light; and the micrometer's lines where
//! the true pixel and the mount's angle put them.

use super::*;
use crate::optics::{Sensor, bare_field};

#[test]
fn the_error_function_is_good_to_two_parts_in_ten_million() {
    for (x, want) in [
        (0.0f32, 0.0f32),
        (0.5, 0.520_499_9),
        (1.0, 0.842_700_8),
        (2.0, 0.995_322_3),
        (3.0, 0.999_977_9),
    ] {
        assert!((erf(x) - want).abs() < 2e-7, "erf({x}) = {}", erf(x));
        assert!((erf(-x) + want).abs() < 2e-7, "erf(-{x})");
    }
    assert!((phi(0.0) - 0.5).abs() < 1e-7);
    assert!((phi(1.959_964) - 0.975).abs() < 1e-6);
}

fn micrometer() -> Target {
    Target::Micrometer {
        centre: (2_000.0, 3_000.0),
    }
}

fn chart() -> Target {
    Target::ColourChart {
        centre: (2_000.0, 3_000.0),
    }
}

#[test]
fn the_micrometers_lines_are_dark_and_the_glass_between_clear() {
    let m = micrometer();
    let sharp = 0.01;
    let at = |dx: f64, dy: f64, s: f32| m.transmittance(2_000.0 + dx, 3_000.0 + dy, s)[0];
    assert!((at(0.0, 5.0, sharp) - 0.05).abs() < 1e-6, "on a line");
    assert!(
        (at(30.0, 5.0, sharp) - 0.05).abs() < 1e-6,
        "on another, 30 µm on"
    );
    assert!((at(5.0, 5.0, sharp) - 1.0).abs() < 1e-6, "between");
    assert!(
        (at(0.0, 0.0, sharp) - 0.0025).abs() < 1e-6,
        "where two cross"
    );
    assert!(
        (at(0.5, 5.0, sharp) - 0.525).abs() < 1e-3,
        "at a line's edge, half"
    );
    assert!(
        (at(1_200.0, 5.0, sharp) - 1.0).abs() < 1e-6,
        "beyond the grid"
    );
    assert!((at(-1_200.0, 0.0, sharp) - 1.0).abs() < 1e-6);
    // Blurred by 1 µm: the line's middle sees 0.95 of Φ(0.5) − Φ(−0.5) less, and the lines
    // across it, 5 µm away, a few millionths.
    let blurred = 1.0 - 0.95 * (phi(0.5) - phi(-0.5));
    assert!((at(0.0, 5.0, 1.0) - blurred).abs() < 1e-5);
    assert!(
        (at(0.3, 5.0, 1.0) - at(-0.3, 5.0, 1.0)).abs() < 1e-6,
        "symmetric"
    );
    assert_eq!(
        m.transmittance(2_000.0, 3_005.0, sharp),
        [at(0.0, 5.0, sharp); 3],
        "grey"
    );
}

#[test]
fn the_charts_patches_are_their_values_and_the_glass_around_clear() {
    let c = chart();
    for j in 0..CHART_ROWS {
        for i in 0..CHART_COLUMNS {
            let (x, y) = Target::patch_centre(c.centre(), i, j);
            let t = c.transmittance(x, y, 0.5);
            let want = CHART[j * CHART_COLUMNS + i];
            for k in 0..3 {
                assert!((t[k] - want[k]).abs() < 1e-6, "patch ({i}, {j}): {t:?}");
            }
            // 70 µm from the middle, still within it; 90 µm, in the gap.
            assert!((c.transmittance(x + 70.0, y, 0.5)[1] - want[1]).abs() < 1e-6);
            assert!((c.transmittance(x, y - 90.0, 0.5)[0] - 1.0).abs() < 1e-6);
        }
    }
    assert_eq!(
        Target::patch_centre(c.centre(), 0, 0),
        (2_000.0 - 450.0, 3_000.0 - 270.0)
    );
    assert_eq!(
        c.transmittance(5_000.0, 3_000.0, 0.5),
        [1.0; 3],
        "off the chart"
    );
    // A patch's edge, blurred: half its value's way from the glass.
    let (x, y) = Target::patch_centre(c.centre(), 0, 3);
    let edge = c.transmittance(x - 75.0, y, 2.0)[0];
    assert!((edge - (1.0 + (0.90 - 1.0) * 0.5)).abs() < 1e-4, "{edge}");
}

#[test]
fn a_targets_field_is_the_light_through_it() {
    let fov = FieldOfView {
        centre: Target::patch_centre(chart().centre(), 1, 1),
        optics: Optics {
            sensor: Sensor {
                width: 40,
                height: 30,
                pixel: 2.4,
            },
            ..Optics::new(10.0, 0.28, 0.0).unwrap()
        },
    };
    let light = Light::default();
    let s = sigma(&fov.optics, 0.0);
    let field = target_field(&chart(), &fov, &light, s);
    let bare = bare_field(&fov, &light);
    for (k, (lit, glass)) in field.rgb.iter().zip(&bare.rgb).enumerate() {
        let (x, y) = fov.position((k % 40) as f64, (k / 40) as f64);
        let t = chart().transmittance(x, y, s);
        for c in 0..3 {
            assert!((lit[c] - glass[c] * t[c]).abs() <= 1e-4 * glass[c], "{k}");
        }
    }
    // The point's blur and the pixel's own width: at focus at 10×, the Airy disc's 0.41 µm
    // and 0.24 / √12.
    let p: f64 = 0.24;
    let airy = 0.21 * 0.55 / 0.28;
    assert!((f64::from(s) - (airy * airy + p * p / 12.0).sqrt()).abs() < 1e-6);
    assert!(sigma(&fov.optics, 10.0) > 1.0, "out of focus, broad");
}

/// The centres of the dark runs along `line`, a transmittance a sample, by the centroid of
/// their darkness, in samples. A run the line's ends cut has none.
fn dark_centres(line: &[f32]) -> Vec<f64> {
    let mut centres = Vec::new();
    let mut run: Vec<(usize, f64)> = Vec::new();
    for (k, &t) in line.iter().enumerate() {
        if t < 0.9 {
            run.push((k, f64::from(1.0 - t)));
        } else if !run.is_empty() {
            if run[0].0 > 0 {
                let w: f64 = run.iter().map(|(_, d)| d).sum();
                centres.push(run.iter().map(|(k, d)| *k as f64 * d).sum::<f64>() / w);
            }
            run.clear();
        }
    }
    centres
}

#[test]
fn the_micrometers_lines_fall_where_the_true_pixel_and_the_angle_put_them() {
    // 10× at its true magnification, 0.988 of the nominal; the mount at 0.6°.
    let (w, h) = (400u32, 300u32);
    let angle = 0.6f64.to_radians();
    let optics = Optics {
        sensor: Sensor {
            width: w,
            height: h,
            pixel: 2.4,
        },
        ..Optics::new(10.0 * 0.988, 0.28, angle).unwrap()
    };
    let p = optics.pixel();
    assert!((p - 0.242_915).abs() < 1e-6);
    // The middle row and column 5 µm from the lines along them, which the angle brings half
    // a micrometre nearer at most across the frame.
    let target = micrometer();
    let (tx, ty) = target.centre();
    let fov = FieldOfView {
        centre: (tx + 5.0, ty + 5.0),
        optics,
    };
    let s = sigma(&optics, 0.0);
    let field = target_field(&target, &fov, &Light::default(), s);
    let bare = bare_field(&fov, &Light::default());
    let t = |col: u32, row: u32| {
        let k = (row * w + col) as usize;
        field.rgb[k][1] / bare.rgb[k][1]
    };
    let (sin, cos) = angle.sin_cos();
    let offset = |k: u32, n: u32| (f64::from(k) + 0.5 - f64::from(n) / 2.0) * p;
    // Along the middle row and 82 pixels, about 20 µm, either side, where the angle moves
    // each line most of a pixel: the lines x = tx + 10 k, where cx + u cos − v sin falls on
    // one.
    for row in [h / 2 - 82, h / 2, h / 2 + 82] {
        let v = offset(row, h);
        let along: Vec<f32> = (0..w).map(|c| t(c, row)).collect();
        let found = dark_centres(&along);
        assert!(found.len() >= 8, "{found:?}");
        for c in &found {
            let x = fov.centre.0 + offset(c.round() as u32, w) * cos - v * sin;
            let k = ((x - tx) / 10.0).round();
            let u = (tx + 10.0 * k - fov.centre.0 + v * sin) / cos;
            let want = u / p - 0.5 + f64::from(w) / 2.0;
            assert!(
                (c - want).abs() < 0.1,
                "row {row}: a line at {c}, not {want}"
            );
        }
    }
    // Down the middle column and either side: the lines y = ty + 10 k, where
    // cy + u sin + v cos falls on one.
    for col in [w / 2 - 82, w / 2, w / 2 + 82] {
        let u = offset(col, w);
        let down: Vec<f32> = (0..h).map(|r| t(col, r)).collect();
        let found = dark_centres(&down);
        assert!(found.len() >= 6, "{found:?}");
        for r in &found {
            let y = fov.centre.1 + u * sin + offset(r.round() as u32, h) * cos;
            let k = ((y - ty) / 10.0).round();
            let v = (ty + 10.0 * k - fov.centre.1 - u * sin) / cos;
            let want = v / p - 0.5 + f64::from(h) / 2.0;
            assert!(
                (r - want).abs() < 0.1,
                "column {col}: a line at {r}, not {want}"
            );
        }
    }
}

#[test]
fn the_micrometers_grid_ends_at_its_last_lines_and_the_chart_at_its_patches() {
    let sharp = 0.01;
    let t = |kind, rx: f32, ry: f32| transmittance(kind, rx, ry, sharp);
    // The last lines, 1 mm from the centre each way, dark across.
    for (rx, ry) in [
        (1_000.0, 5.0),
        (-1_000.0, 5.0),
        (5.0, 1_000.0),
        (5.0, -1_000.0),
    ] {
        assert!((t(0, rx, ry)[0] - 0.05).abs() < 1e-6, "({rx}, {ry})");
    }
    // Their outer edges half seen; beyond, clear glass, along either axis.
    assert!((t(0, 1_000.5, 5.0)[0] - 0.525).abs() < 1e-3);
    assert!((t(0, 5.0, 1_000.5)[0] - 0.525).abs() < 1e-3);
    for (rx, ry) in [
        (1_200.0, 0.0),
        (0.0, 1_200.0),
        (0.0, -1_200.0),
        (1_000.6, 5.0),
        (5.0, 1_000.6),
    ] {
        assert_eq!(t(0, rx, ry), [1.0; 3], "({rx}, {ry})");
    }
    // The chart: clear glass beyond its outer patches, level with a row of them or a column.
    for (rx, ry) in [(600.0, 90.0), (-600.0, 90.0), (90.0, 420.0), (90.0, -420.0)] {
        assert_eq!(t(1, rx, ry), [1.0; 3], "({rx}, {ry})");
    }
}

#[test]
fn the_checkerboards_squares_alternate_and_blur_to_their_mean() {
    let board = Target::Checkerboard {
        centre: (2_000.0, 3_000.0),
    };
    let side = f64::from(CHECKERBOARD_SIDE);
    let at = |i: f64, j: f64, sigma: f32| {
        board.transmittance(
            2_000.0 + (i + 0.5) * side,
            3_000.0 + (j + 0.5) * side,
            sigma,
        )[0]
    };
    // A square's middle, sharp: its corner at the board's centre, (0, 0) clear.
    for (i, j, want) in [
        (0.0, 0.0, 1.0),
        (1.0, 0.0, CHECKERBOARD_DARK),
        (0.0, -1.0, CHECKERBOARD_DARK),
        (-1.0, -1.0, 1.0),
        (-3.0, 2.0, CHECKERBOARD_DARK),
        (7.0, -5.0, 1.0),
    ] {
        let t = at(i, j, 0.3);
        assert!((t - want).abs() < 1e-4, "square ({i}, {j}): {t}");
    }
    // An edge's middle is the two squares' mean, whatever the blur.
    for sigma in [0.3f32, 2.0, 6.0] {
        let edge = board.transmittance(2_000.0 + side, 3_000.0 + 0.5 * side, sigma)[0];
        let mean = (1.0 + CHECKERBOARD_DARK) / 2.0;
        assert!((edge - mean).abs() < 1e-4, "σ {sigma}: {edge}");
    }
    // A blur of half a square: at a square's middle, each axis's wave is Φ(1) − Φ(−1) of it,
    // less 2 (Φ(3) − Φ(1)) of its neighbours', plus 2 (Φ(5) − Φ(3)) of theirs, 0.371; the
    // board's 0.525 + 0.475 × 0.371². Of twice its side, barely a trace.
    let soft = at(0.0, 0.0, 5.0);
    assert!((soft - 0.590).abs() < 1e-3, "{soft}");
    let mean = (1.0 + CHECKERBOARD_DARK) / 2.0;
    for (i, j) in [(0.0, 0.0), (1.0, 0.0), (4.0, 4.0)] {
        let t = at(i, j, 20.0);
        assert!((t - mean).abs() < 1e-3, "σ 20 at ({i}, {j}): {t}");
    }
    // Beyond its 6 × 6 mm, clear glass.
    let half = f64::from(CHECKERBOARD_HALF);
    assert_eq!(
        board.transmittance(2_000.0 + half + 1.0, 3_000.0, 0.3),
        [1.0; 3]
    );
    assert_eq!(
        board.transmittance(2_000.0, 3_000.0 - half - 1.0, 0.3),
        [1.0; 3]
    );
    assert_eq!(board.kind(), 2);
    assert_eq!(board.centre(), (2_000.0, 3_000.0));
}
