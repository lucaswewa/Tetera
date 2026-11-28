//! The least squares: the solver; the camera's similarity from moves, its sign, scale and
//! what isn't a similarity; the CCM and the root-polynomial fit on synthetic patches.

use super::*;

#[test]
fn the_solver_solves_and_refuses_what_it_cant() {
    let a = vec![
        vec![0.0, 2.0, 1.0],
        vec![1.0, 1.0, 0.0],
        vec![3.0, 0.0, 1.0],
    ];
    // x = (1, 2, 3): 0 + 4 + 3, 1 + 2, 3 + 3.
    let x = solve(a, vec![7.0, 3.0, 6.0]).unwrap();
    for (got, want) in x.iter().zip([1.0, 2.0, 3.0]) {
        assert!((got - want).abs() < 1e-12, "{x:?}");
    }
    let singular = vec![vec![1.0, 2.0], vec![2.0, 4.0]];
    assert!(solve(singular, vec![1.0, 2.0]).is_err());
    assert!(
        solve(vec![vec![0.0; 2]; 2], vec![0.0; 2]).is_err(),
        "nothing"
    );
    assert!(
        solve(vec![vec![1.0, 0.0]], vec![1.0, 0.0]).is_err(),
        "not square"
    );
    assert!(solve(vec![vec![f64::NAN]], vec![1.0]).is_err());
}

#[test]
fn a_linear_fit_recovers_its_map_and_takes_the_least_squares() {
    // y = M x, M 2 × 3, from five inputs.
    let m = [[1.0, -2.0, 0.5], [0.25, 3.0, -1.0]];
    let xs: Vec<Vec<f64>> = [
        [1.0, 0.0, 0.0],
        [0.0, 1.0, 0.0],
        [0.0, 0.0, 1.0],
        [1.0, 2.0, 3.0],
        [-1.0, 0.5, 2.0],
    ]
    .iter()
    .map(|x| x.to_vec())
    .collect();
    let ys: Vec<Vec<f64>> = xs
        .iter()
        .map(|x| {
            m.iter()
                .map(|r| r.iter().zip(x).map(|(a, b)| a * b).sum())
                .collect()
        })
        .collect();
    let fitted = linear_fit(&xs, &ys).unwrap();
    for (r, row) in fitted.iter().enumerate() {
        for (k, v) in row.iter().enumerate() {
            assert!((v - m[r][k]).abs() < 1e-12, "{fitted:?}");
        }
    }
    // One unknown, three measurements: their mean.
    let mean = linear_fit(
        &[vec![1.0], vec![1.0], vec![1.0]],
        &[vec![1.0], vec![2.0], vec![6.0]],
    )
    .unwrap();
    assert!((mean[0][0] - 3.0).abs() < 1e-12);
    assert!(linear_fit(&[], &[]).is_err());
    assert!(
        linear_fit(&[vec![1.0]], &[vec![1.0], vec![2.0]]).is_err(),
        "unpaired"
    );
    assert!(
        linear_fit(&[vec![1.0], vec![1.0, 2.0]], &[vec![1.0], vec![2.0]]).is_err(),
        "two sizes"
    );
    assert!(
        linear_fit(&[vec![1.0, 0.0]], &[vec![1.0]]).is_err(),
        "too few"
    );
}

/// The moves P1.18b's routine makes, d µm each way, and the shifts a camera of pixel `p` µm
/// at `angle` makes of them: `s = −R(−θ) Δ / p`.
fn moves(d: f64, p: f64, angle: f64) -> Vec<([f64; 2], [f64; 2])> {
    let (c, s) = (angle.cos(), angle.sin());
    [[d, 0.0], [-d, 0.0], [0.0, d], [0.0, -d]]
        .into_iter()
        .map(|m| {
            let shift = [-(c * m[0] + s * m[1]) / p, -(-s * m[0] + c * m[1]) / p];
            (m, shift)
        })
        .collect()
}

#[test]
fn the_similarity_from_moves_is_the_cameras_pixel_and_angle() {
    let angle = 0.6f64.to_radians();
    let fit = similarity(&moves(220.0, 0.486, angle)).unwrap();
    assert!((fit.pixel - 0.486).abs() < 1e-12, "{fit:?}");
    assert!((fit.angle - angle).abs() < 1e-12, "{fit:?}");
    assert!(
        fit.residual < 1e-9 && fit.anisotropy.abs() < 1e-12,
        "{fit:?}"
    );
    // The other way round, the other sign; and a quarter turn.
    let back = similarity(&moves(220.0, 0.486, -angle)).unwrap();
    assert!((back.angle + angle).abs() < 1e-12, "{back:?}");
    let quarter = similarity(&moves(100.0, 1.0, std::f64::consts::FRAC_PI_2)).unwrap();
    assert!((quarter.angle - std::f64::consts::FRAC_PI_2).abs() < 1e-12);
    // Moving +x by 100 µm at no angle moves the image 100 / p pixels to the left.
    let plain = similarity(&moves(100.0, 0.5, 0.0)).unwrap();
    assert!((plain.matrix[0][0] + 2.0).abs() < 1e-12 && plain.matrix[1][0].abs() < 1e-12);
    // Shifts off by a pixel here and there: the residual says so.
    let mut noisy = moves(220.0, 0.486, angle);
    noisy[0].1[0] += 1.0;
    noisy[3].1[1] -= 1.0;
    let fit = similarity(&noisy).unwrap();
    assert!(fit.residual > 0.3 && fit.residual < 1.0, "{fit:?}");
    assert!((fit.pixel / 0.486 - 1.0).abs() < 2e-3 && (fit.angle - angle).abs() < 2e-3);
    // An x axis stretched by 1 %: no longer a similarity.
    let stretched: Vec<_> = moves(220.0, 0.486, 0.0)
        .into_iter()
        .map(|(m, s)| (m, if m[0] != 0.0 { [s[0] * 1.01, s[1]] } else { s }))
        .collect();
    let fit = similarity(&stretched).unwrap();
    assert!((fit.anisotropy - 0.01 / 1.005).abs() < 1e-9, "{fit:?}");
    // Moves along one axis only fix nothing of the other; an image that didn't move, no pixel.
    let along_x: Vec<_> = moves(220.0, 0.486, angle).into_iter().take(2).collect();
    assert!(similarity(&along_x).is_err());
    let still: Vec<_> = moves(220.0, 0.486, angle)
        .into_iter()
        .map(|(m, _)| (m, [0.0, 0.0]))
        .collect();
    assert!(similarity(&still).is_err());
}

/// Colours as a camera sees the references: through `m`.
fn seen(m: &[[f64; 3]; 3], references: &[[f64; 3]]) -> Vec<[f64; 3]> {
    references.iter().map(|t| apply(m, *t)).collect()
}

fn references() -> Vec<[f64; 3]> {
    (0..24)
        .map(|k| {
            let v = |s: u32| 0.05 + 0.9 * f64::from((k * s + 7) % 24) / 23.0;
            [v(5), v(11), v(17)]
        })
        .collect()
}

#[test]
fn the_ccm_undoes_a_linear_camera_and_the_root_polynomial_its_brightness_too() {
    let camera = [[0.82, 0.15, 0.03], [0.08, 0.84, 0.08], [0.03, 0.17, 0.80]];
    let t = references();
    let n = seen(&camera, &t);
    let m = ccm(&n, &t).unwrap();
    for (c, r) in n.iter().zip(&t) {
        let back = apply(&m, *c);
        for k in 0..3 {
            assert!((back[k] - r[k]).abs() < 1e-9, "{back:?} {r:?}");
        }
    }
    // The root-polynomial fit of a linear camera is linear too.
    let rp = RootPolynomial::fit(&n, &t).unwrap();
    for (c, r) in n.iter().zip(&t) {
        let back = rp.apply(*c);
        for k in 0..3 {
            assert!((back[k] - r[k]).abs() < 1e-6, "{back:?} {r:?}");
        }
    }
    // Its terms scale with the colour, so a brighter light's patches come out as bright.
    let scaled = rp.apply(n[3].map(|v| 2.0 * v));
    for k in 0..3 {
        assert!((scaled[k] - 2.0 * t[3][k]).abs() < 1e-6);
    }
    assert_eq!(
        RootPolynomial::terms([4.0, 1.0, 9.0]),
        [4.0, 1.0, 9.0, 2.0, 3.0, 6.0]
    );
    assert_eq!(
        RootPolynomial::terms([-1.0, 4.0, 1.0])[3],
        0.0,
        "below zero, none"
    );
    // A camera that isn't linear: the root-polynomial fit is closer than the CCM.
    let bent: Vec<[f64; 3]> = n
        .iter()
        .map(|c| [c[0], (c[1] * c[0]).sqrt(), c[2]])
        .collect();
    let error = |f: &dyn Fn([f64; 3]) -> [f64; 3]| -> f64 {
        bent.iter()
            .zip(&t)
            .map(|(c, r)| (0..3).map(|k| (f(*c)[k] - r[k]).powi(2)).sum::<f64>())
            .sum()
    };
    let (m, rp) = (
        ccm(&bent, &t).unwrap(),
        RootPolynomial::fit(&bent, &t).unwrap(),
    );
    assert!(error(&|c| rp.apply(c)) < 0.5 * error(&|c| apply(&m, c)));
    assert!(ccm(&n[..2], &t[..2]).is_err(), "two patches fix no matrix");
}
