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
