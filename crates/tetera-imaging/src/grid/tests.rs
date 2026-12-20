//! The grid's diagonals on made-up checkerboards: at angles, with noise and blur, and the
//! refusals.

use super::*;

/// A checkerboard of side `side` pixels, turned `angle_deg` from +x towards +y, over `w` × `h`:
/// each pixel the mean of 4 × 4 points in it, its edges softened over `soft` pixels (0 for
/// sharp), 1000 ± 400, and `noise` of it at random.
fn board(w: usize, h: usize, side: f64, angle_deg: f64, soft: f64, noise: f64) -> Plane {
    let (c, s) = (angle_deg.to_radians().cos(), angle_deg.to_radians().sin());
    let wave = |t: f64| {
        let v = (std::f64::consts::PI * t / side).sin();
        if soft > 0.0 {
            (v * side / (std::f64::consts::PI * soft)).tanh()
        } else {
            v.signum()
        }
    };
    let mut values = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let mut sum = 0.0;
            for j in 0..4 {
                for i in 0..4 {
                    let (px, py) = (
                        x as f64 + (i as f64 + 0.5) / 4.0,
                        y as f64 + (j as f64 + 0.5) / 4.0,
                    );
                    // The board's own axes: the plane's turned back by its angle.
                    let (bx, by) = (px * c + py * s, -px * s + py * c);
                    sum += wave(bx + 0.3) * wave(by + 0.7);
                }
            }
            let mut z = (y as u64) << 32 | x as u64;
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^= z >> 31;
            let random = (z >> 11) as f64 / (1u64 << 53) as f64 * 2.0 - 1.0;
            values.push((1_000.0 + 400.0 * sum / 16.0 + 400.0 * noise * random) as f32);
        }
    }
    Plane::new(w, h, values).unwrap()
}

#[test]
fn a_boards_diagonals_are_at_root_two_sides_and_at_right_angles_however_it_is_turned() {
    for side in [5.3, 9.7, 14.2] {
        for angle in [0.0, 7.0, 20.0, 33.0, 45.0, -12.0] {
            let g = grid(&board(256, 192, side, angle, 0.0, 0.0)).unwrap();
            for d in g.diagonals {
                let error = d.period / (2f64.sqrt() * side) - 1.0;
                assert!(
                    error.abs() < 1e-3,
                    "side {side}, {angle}°: {d:?}, {error:+.5}"
                );
                assert!(d.strength > 1e3, "{d:?}");
            }
            assert!(
                (g.between_deg() - 90.0).abs() < 0.1,
                "{side}, {angle}°: {g:?}"
            );
            // A quarter turn is the same board.
            let off = (g.board_angle_deg() - angle + 45.0).rem_euclid(90.0) - 45.0;
            assert!(
                off.abs() < 0.1,
                "side {side}, {angle}°: {}",
                g.board_angle_deg()
            );
        }
    }
}

#[test]
fn noise_and_blur_leave_the_periods_within_a_thousandth() {
    for (soft, noise) in [(1.5, 0.0), (0.0, 0.5), (2.5, 1.0)] {
        let g = grid(&board(320, 240, 8.4, 11.0, soft, noise)).unwrap();
        for d in g.diagonals {
            let error = d.period / (2f64.sqrt() * 8.4) - 1.0;
            assert!(
                error.abs() < 1e-3,
                "soft {soft}, noise {noise}: {d:?}, {error:+.5}"
            );
        }
        assert!((g.between_deg() - 90.0).abs() < 0.1, "{g:?}");
    }
}

#[test]
fn a_board_stretched_along_one_edge_has_diagonals_of_its_own_periods() {
    // Squares 2 % longer along x: the diagonals no longer at right angles, nor quite equal.
    let w = 256;
    let h = 192;
    let plain = board(w, h, 10.0, 0.0, 0.0, 0.0);
    let stretched: Vec<f32> = (0..w * h)
        .map(|k| {
            let (x, y) = ((k % w) as f64 / 1.02, (k / w) as f64);
            plain.values[y as usize * w + (x as usize).min(w - 1)]
        })
        .collect();
    let g = grid(&Plane::new(w, h, stretched).unwrap()).unwrap();
    assert!((g.between_deg() - 90.0).abs() > 0.5, "{g:?}");
}

#[test]
fn a_ruling_of_lines_has_one_strong_diagonal_only() {
    // Lines along y every 12 pixels: power along x only; the second peak is the noise's.
    let (w, h) = (256, 192);
    let values: Vec<f32> = (0..w * h)
        .map(|k| if (k % w) % 12 < 6 { 1_400.0 } else { 600.0 })
        .collect();
    let g = grid(&Plane::new(w, h, values).unwrap()).unwrap();
    assert!(g.diagonals[0].strength > 1e3, "{g:?}");
    assert!(
        g.diagonals[1].strength < 1e3 * 1e-3 * g.diagonals[0].strength,
        "{g:?}"
    );
}

#[test]
fn a_boards_contrast_is_its_variation_over_its_shading_and_an_even_planes_none() {
    // ±400 over 1000, sharp: 0.4 of its level, near enough, its pixels at the edges less.
    let g = grid(&board(256, 192, 9.7, 7.0, 0.0, 0.0)).unwrap();
    assert!(g.contrast > 0.35 && g.contrast < 0.4, "{}", g.contrast);
    // Shaded across the field, the same.
    let plain = board(256, 192, 9.7, 7.0, 0.0, 0.0);
    let shaded: Vec<f32> = (0..256 * 192)
        .map(|k| {
            let (x, y) = ((k % 256) as f32 / 256.0, (k / 256) as f32 / 192.0);
            plain.values[k] * (1.0 - 0.3 * (x - 0.5).powi(2) - 0.2 * (y - 0.4).powi(2))
        })
        .collect();
    let s = grid(&Plane::new(256, 192, shaded).unwrap()).unwrap();
    assert!((s.contrast / g.contrast - 1.0).abs() < 0.01, "{s:?}");
    // Saturated, or shaded alone: none to speak of.
    let even = grid(&Plane::new(64, 48, vec![255.0; 64 * 48]).unwrap()).unwrap();
    assert!(even.contrast < 1e-6, "{even:?}");
    let shading: Vec<f32> = (0..64 * 48)
        .map(|k| 900.0 + 0.5 * (k % 64) as f32 - 0.02 * ((k / 64) as f32).powi(2))
        .collect();
    let smooth = grid(&Plane::new(64, 48, shading).unwrap()).unwrap();
    assert!(smooth.contrast < 1e-6, "{smooth:?}");
}

#[test]
fn levelling_a_board_of_few_squares_or_no_light_stays_a_share_of_the_level() {
    // Two squares across, dark ones at a twentieth: the polynomial following them dips under
    // a tenth of the mean, and is divided by that tenth, not subtracted in counts (the camera,
    // P5.04b's manual test).
    let (w, h) = (128, 96);
    let values: Vec<f32> = (0..w * h)
        .map(|k| {
            let (x, y) = (k % w, k / w);
            if (x * 2 / w + y * 2 / h) % 2 == 0 {
                40_000.0
            } else {
                2_000.0
            }
        })
        .collect();
    let plane = Plane::new(w, h, values).unwrap();
    let level = levelled(&plane).unwrap();
    let most = level.values.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    assert!(most < 1.0 / GRID_FLOOR as f32, "{most}");
    let g = grid(&plane).unwrap();
    assert!(g.contrast < 2.0, "{g:?}");
    // No light: none.
    let dark = levelled(&Plane::new(32, 32, vec![0.0; 1024]).unwrap()).unwrap();
    assert!(dark.values.iter().all(|v| *v == 0.0));
    let g = grid(&Plane::new(32, 32, vec![0.0; 1024]).unwrap()).unwrap();
    assert_eq!(g.contrast, 0.0);
}

/// A grid of two made-up diagonals at `a` and `b` degrees.
fn at(a: f64, b: f64) -> Grid {
    let diagonal = |angle_deg: f64| Diagonal {
        frequency: [0.0; 2],
        period: 10.0,
        angle_deg,
        strength: 1.0,
    };
    Grid {
        diagonals: [diagonal(a), diagonal(b)],
        contrast: 0.4,
    }
}

#[test]
fn the_diagonals_are_within_90_of_each_other_and_the_board_within_45_of_the_rows() {
    assert_eq!(at(10.0, 100.0).between_deg(), 90.0);
    // 160° apart one way, 20 the other.
    assert_eq!(at(10.0, 170.0).between_deg(), 20.0);
    assert_eq!(at(170.0, 10.0).between_deg(), 20.0);
    assert_eq!(at(30.0, 60.0).between_deg(), 30.0);
    // The first diagonal less 45°, a quarter turn the same board.
    assert_eq!(at(75.0, 165.0).board_angle_deg(), 30.0);
    assert_eq!(at(105.0, 15.0).board_angle_deg(), -30.0);
    assert_eq!(at(45.0, 135.0).board_angle_deg(), 0.0);
    assert_eq!(at(5.0, 95.0).board_angle_deg(), -40.0);
    assert_eq!(at(175.0, 85.0).board_angle_deg(), 40.0);
}

#[test]
fn a_bin_is_near_a_peaks_within_2_along_each_axis_either_way_round_the_spectrum() {
    let (w, h) = (64, 48);
    assert!(near((10, 10), (10, 10), w, h));
    assert!(near((12, 8), (10, 10), w, h));
    assert!(near((8, 12), (10, 10), w, h));
    assert!(!near((13, 10), (10, 10), w, h));
    assert!(!near((10, 7), (10, 10), w, h));
    // Round the edges: bin 63 is 1 from bin 0 along x, bin 46 2 from it along y.
    assert!(near((63, 46), (0, 0), w, h));
    assert!(near((1, 1), (63, 47), w, h));
    assert!(!near((60, 0), (0, 0), w, h));
    assert!(!near((0, 45), (0, 0), w, h));
}

#[test]
fn a_ruling_at_an_angle_has_its_second_peak_at_least_45_degrees_away() {
    // The ruling's own bins either side of its peak are the strongest after it.
    let (w, h) = (256, 192);
    let (c, s) = 30f64.to_radians().sin_cos();
    let values: Vec<f32> = (0..w * h)
        .map(|k| {
            let t = (k % w) as f64 * s + (k / w) as f64 * c;
            if t.rem_euclid(12.0) < 6.0 {
                1_400.0
            } else {
                600.0
            }
        })
        .collect();
    let g = grid(&Plane::new(w, h, values).unwrap()).unwrap();
    assert!((g.diagonals[0].angle_deg - 30.0).abs() < 0.5, "{g:?}");
    assert!(g.between_deg() >= 45.0, "{g:?}");
}

/// Noise of `sigma` of the level at each pixel, independent, or blurred by a Gaussian of
/// `blur` pixels and scaled by `gain`, round the plane's edges.
fn noise(w: usize, h: usize, sigma: f64, blur: f64, gain: f64) -> Vec<f64> {
    let mut values: Vec<f64> = (0..w * h)
        .map(|k| {
            // Box–Muller from two of a splitmix's draws.
            let draw = |n: u64| {
                let mut z = n.wrapping_mul(0x9e37_79b9_7f4a_7c15);
                z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
                z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
                z ^= z >> 31;
                ((z >> 11) as f64 + 0.5) / (1u64 << 53) as f64
            };
            let (a, b) = (draw(2 * k as u64 + 1), draw(2 * k as u64 + 2));
            sigma * (-2.0 * a.ln()).sqrt() * (std::f64::consts::TAU * b).cos()
        })
        .collect();
    if blur > 0.0 {
        let reach = (4.0 * blur).ceil() as i64;
        let kernel: Vec<f64> = (-reach..=reach)
            .map(|d| (-(d * d) as f64 / (2.0 * blur * blur)).exp())
            .collect();
        let total: f64 = kernel.iter().sum();
        let along = |values: &[f64], step: (i64, i64)| -> Vec<f64> {
            (0..w * h)
                .map(|k| {
                    let (x, y) = ((k % w) as i64, (k / w) as i64);
                    (-reach..=reach)
                        .zip(&kernel)
                        .map(|(d, g)| {
                            let xx = (x + d * step.0).rem_euclid(w as i64) as usize;
                            let yy = (y + d * step.1).rem_euclid(h as i64) as usize;
                            g * values[yy * w + xx]
                        })
                        .sum::<f64>()
                        / total
                })
                .collect()
        };
        values = along(&along(&values, (1, 0)), (0, 1))
            .into_iter()
            .map(|v| v * gain)
            .collect();
    }
    values
}

#[test]
fn a_diagonals_strength_is_its_power_over_the_spectrums_at_its_own_radius() {
    // Sides of 8 pixels, square to the rows: each diagonal 0.4 × 8/π² of the level at bins
    // (32, 24) of 512 × 384. Under a Hann window its power over white noise's median is
    // A² w h / (9 ln 2 σ²).
    let (w, h, sigma) = (512, 384, 0.05f64);
    let plain = board(w, h, 8.0, 0.0, 0.0, 0.0);
    let with = |n: Vec<f64>| {
        let values = plain
            .values
            .iter()
            .zip(n)
            .map(|(v, n)| v + (1_000.0 * n) as f32)
            .collect();
        grid(&Plane::new(w, h, values).unwrap()).unwrap()
    };
    let amplitude = 0.4 * 8.0 / std::f64::consts::PI.powi(2);
    let expected =
        amplitude.powi(2) * (w * h) as f64 / (9.0 * std::f64::consts::LN_2 * sigma.powi(2));
    let white = with(noise(w, h, sigma, 0.0, 1.0));
    for d in white.diagonals {
        assert!(
            (d.strength / expected - 1.0).abs() < 0.25,
            "{d:?}, {expected:.0}"
        );
    }
    // Blurred over 3 pixels, its power falls 50-fold from the ring's inside to its outside,
    // and is the white noise's at the diagonals' radius: nearly the same strength.
    let radius = 2f64.sqrt() / 16.0;
    let gain = (2.0 * (std::f64::consts::PI * 3.0 * radius).powi(2)).exp();
    let coloured = with(noise(w, h, sigma, 3.0, gain));
    for (c, d) in coloured.diagonals.iter().zip(white.diagonals) {
        let ratio = c.strength / d.strength;
        assert!(ratio > 0.5 && ratio < 2.0, "{c:?} against {d:?}");
    }
}

#[test]
fn levelling_takes_away_any_shading_of_the_fourth_degree() {
    let (w, h) = (96, 64);
    let values: Vec<f32> = (0..w * h)
        .map(|k| {
            let (x, y) = ((k % w) as f64 / w as f64, (k / w) as f64 / h as f64);
            (1_000.0 + 300.0 * x - 200.0 * y + 150.0 * x * y - 400.0 * x.powi(3)
                + 250.0 * (x * y).powi(2)
                - 100.0 * x.powi(3) * y
                + 300.0 * y.powi(4)) as f32
        })
        .collect();
    let level = levelled(&Plane::new(w, h, values).unwrap()).unwrap();
    let most = level.values.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    assert!(most < 1e-5, "{most}");
}

#[test]
fn a_ripple_slower_than_the_centres_reach_is_not_a_diagonal() {
    // Two cycles across the shorter side, at 0.3 of the level, over a board of ±0.1 of it:
    // more than the board, and more than the fourth degree takes away.
    let (w, h) = (512, 384);
    let plain = board(w, h, 9.7, 7.0, 0.0, 0.0);
    let values: Vec<f32> = plain
        .values
        .iter()
        .enumerate()
        .map(|(k, v)| {
            let y = (k / w) as f64 / h as f64;
            let ripple = 300.0 * (std::f64::consts::TAU * 2.0 * y).cos();
            (1_000.0 + 0.25 * (f64::from(*v) - 1_000.0) + ripple) as f32
        })
        .collect();
    let g = grid(&Plane::new(w, h, values).unwrap()).unwrap();
    for d in g.diagonals {
        let error = d.period / (2f64.sqrt() * 9.7) - 1.0;
        assert!(error.abs() < 0.01, "{d:?}");
    }
}

#[test]
fn a_plane_too_small_is_refused() {
    let small = Plane::new(15, 40, vec![0.0; 600]).unwrap();
    assert!(
        grid(&small)
            .unwrap_err()
            .message()
            .contains("at least 16 × 16")
    );
    assert!(grid(&Plane::new(16, 16, vec![1.0; 256]).unwrap()).is_ok());
}
