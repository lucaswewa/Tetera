use crate::depth::{Peaks, confidence_of, gaussian_peak, rounded, weight};
use crate::focus::{fixed, luma, modified_laplacian, sum_modified_laplacian, unfixed, window_sum};
use crate::workflow::{DepthMap, Device, LEAST, Params, spacing, spread, stack};
use serde_json::json;
use tetera_ext_sdk::Workflow;
use tetera_ext_sdk::instrument::{DatasetAbout, Geometry, Objective, Place, Position};

/// Numbers from 0 to 1 that look random, from `seed`.
fn noise(seed: u64, n: usize) -> Vec<f32> {
    let mut state = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
    (0..n)
        .map(|_| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 40) as f32 / (1u64 << 24) as f32
        })
        .collect()
}

#[test]
fn luma_weighs_the_channels_as_rec_709_does() {
    let got = luma(&[255, 255, 255, 255, 0, 0, 0, 255, 0, 0, 0, 255, 0, 0, 0]);
    let want = [1.0, 0.2126, 0.7152, 0.0722, 0.0];
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() < 1e-6, "{got:?}");
    }
}

#[test]
fn the_modified_laplacian_adds_both_second_differences_as_magnitudes() {
    // Stripes down: 2 across everywhere inside, and nothing down.
    let (width, height) = (6, 4);
    let stripes: Vec<f32> = (0..width * height)
        .map(|i| (i % width % 2) as f32)
        .collect();
    let ml = modified_laplacian(&stripes, width, 1);
    for y in 0..height {
        for x in 1..width - 1 {
            assert_eq!(ml[y * width + x], 2.0, "({x}, {y})");
        }
        // At the edges the missing neighbour repeats the edge's: |0 − 0 − 1| and |2 − 0 − 1|.
        assert_eq!(ml[y * width], 1.0);
        assert_eq!(ml[y * width + width - 1], 1.0);
    }
    // The same stripes across, which a sum of signed differences would also find: the two
    // directions are alike.
    let across: Vec<f32> = (0..width * width).map(|i| (i / width % 2) as f32).collect();
    let ml = modified_laplacian(&across, width, 1);
    assert_eq!(ml[2 * width + 2], 2.0);
    // A saddle, +1 across and −1 down: signed, the two would cancel.
    let saddle = [0.0, -1.0, 0.0, 1.0, 0.0, 1.0, 0.0, -1.0, 0.0];
    assert_eq!(modified_laplacian(&saddle, 3, 1)[4], 4.0);
}

#[test]
fn a_spacing_matched_to_the_detail_s_size_finds_more_of_it() {
    // Stripes two pixels wide: across one, the second difference spans a stripe's edge only;
    // across two, it spans the stripes either side.
    let (width, height) = (16, 3);
    let wide: Vec<f32> = (0..width * height)
        .map(|i| (i % width / 2 % 2) as f32)
        .collect();
    let near = modified_laplacian(&wide, width, 1);
    let apart = modified_laplacian(&wide, width, 2);
    for x in 2..width - 2 {
        assert_eq!(near[width + x], 1.0, "{x}");
        assert_eq!(apart[width + x], 2.0, "{x}");
    }
    // Past the edge, the edge's pixel: at x 1, three either side reaches x 0 and x 4.
    let ramp: Vec<f32> = (0..8).map(|x| x as f32).collect();
    let ml = modified_laplacian(&ramp, 8, 3);
    assert_eq!(ml[1], (2.0f32 - 0.0 - 4.0).abs());
    assert_eq!(ml[7], (14.0f32 - 4.0 - 7.0).abs());
    // A spacing past the whole frame takes its edges.
    assert_eq!(
        modified_laplacian(&ramp, 8, 50)[3],
        (6.0f32 - 0.0 - 7.0).abs()
    );
}

#[test]
fn the_sum_modified_laplacian_of_a_point_is_8_at_it() {
    let width = 7;
    let mut point = vec![0.0f32; width * width];
    point[3 * width + 3] = 1.0;
    let ml = modified_laplacian(&point, width, 1);
    assert_eq!(ml[3 * width + 3], 4.0);
    assert_eq!(ml[3 * width + 2], 1.0);
    assert_eq!(ml[2 * width + 3], 1.0);
    assert_eq!(ml[2 * width + 2], 0.0);
    let sml = sum_modified_laplacian(&point, width, 1, 1);
    assert_eq!(sml[3 * width + 3], 8.0);
    assert_eq!(sml[2 * width + 2], 6.0);
    assert_eq!(sml[0], 0.0);
    // The whole frame's window holds all of it.
    assert_eq!(sum_modified_laplacian(&point, width, 1, 10)[0], 8.0);
}

#[test]
fn the_window_sum_is_the_sum_over_the_window_cut_to_the_frame() {
    for (width, height, radius) in [
        (1, 1, 0),
        (5, 3, 1),
        (13, 9, 2),
        (70, 5, 4),
        (130, 3, 1),
        (4, 4, 9),
        // Taller than a band of rows, and than two with a window across their seams.
        (7, 150, 3),
        (3, 200, 70),
    ] {
        let values = noise((width * height + radius) as u64, width * height);
        let got = window_sum(&values, width, radius);
        let columns = |x: usize| x.saturating_sub(radius)..=(x + radius).min(width - 1);
        let rows = |y: usize| y.saturating_sub(radius)..=(y + radius).min(height - 1);
        // Each row's sum by hand, in fixed point, as a float.
        let across =
            |x: usize, y: usize| unfixed(columns(x).map(|xx| fixed(values[y * width + xx])).sum());
        for y in 0..height {
            for x in 0..width {
                let mut near = 0.0f64;
                for yy in rows(y) {
                    for xx in columns(x) {
                        near += f64::from(values[yy * width + xx]);
                    }
                }
                let exact = unfixed(rows(y).map(|yy| fixed(across(x, yy))).sum());
                let g = got[y * width + x];
                assert_eq!(g, exact, "{width} × {height}, r {radius}, ({x}, {y})");
                assert!(
                    (f64::from(g) - near).abs() < 1e-4,
                    "{width} × {height}, r {radius}, ({x}, {y}): {g} for {near}"
                );
            }
        }
    }
}

#[test]
fn the_window_s_fixed_point_is_2_to_the_minus_40() {
    assert_eq!(fixed(1.0), 1 << 40);
    assert_eq!(fixed(0.0), 0);
    assert_eq!(fixed(2f32.powi(-40)), 1);
    assert_eq!(fixed(0.75 * 2f32.powi(-40)), 0, "under a unit, dropped");
    assert_eq!(fixed(f32::MIN_POSITIVE), 0);
    assert_eq!(fixed(4.0), 1 << 42);
    assert_eq!(unfixed(1 << 40), 1.0);
    assert_eq!(unfixed(3), 3.0 * 2f32.powi(-40));
    // A float of 2⁻¹⁷ or more comes back as it was.
    for v in noise(5, 1_000) {
        let v = 4.0 * v + 2f32.powi(-17);
        assert_eq!(unfixed(fixed(v)), v, "{v}");
    }
    // The nearest float: 2⁴⁰ + 1 units is 1 to 24 bits.
    assert_eq!(unfixed((1 << 40) + 1), 1.0);
    // The most a window holds: 4 at each of 201 × 201 pixels.
    assert_eq!(unfixed(201 * 201 * fixed(4.0)), 161_604.0);
}

/// A Gaussian of `sigma` planes peaking at `mu`, at plane `k`.
fn bell(k: f64, mu: f64, sigma: f64) -> f32 {
    (100.0 * (-(k - mu).powi(2) / (2.0 * sigma * sigma)).exp()) as f32
}

#[test]
fn the_gaussian_through_three_points_finds_a_gaussian_s_peak() {
    for (mu, sigma) in [(4.3, 1.0), (3.7, 2.0), (4.0, 0.7), (4.49, 3.0), (3.51, 1.5)] {
        let got = gaussian_peak(
            bell(3.0, mu, sigma),
            bell(4.0, mu, sigma),
            bell(5.0, mu, sigma),
        );
        assert!((got - (mu - 4.0)).abs() < 1e-5, "μ {mu}, σ {sigma}: {got}");
    }
    // Symmetric, flat, or all 0: the middle itself.
    assert_eq!(gaussian_peak(2.0, 5.0, 2.0), 0.0);
    assert_eq!(gaussian_peak(3.0, 3.0, 3.0), 0.0);
    assert_eq!(gaussian_peak(0.0, 0.0, 0.0), 0.0);
    // A neighbour of 0 is the smallest float's: the peak leans away from it, within half a plane.
    let leaning = gaussian_peak(0.0, 5.0, 4.0);
    assert!(leaning > 0.0 && leaning <= 0.5, "{leaning}");
    assert_eq!(gaussian_peak(0.0, 5.0, 0.0), 0.0);
    // Bending up: no peak to find.
    assert_eq!(gaussian_peak(4.0, 1.0, 4.0), 0.0);
    // A middle below a neighbour, which a peak never has, is held to half a plane.
    assert_eq!(gaussian_peak(1.0, 2.0, 2.5), 0.5);
    assert_eq!(gaussian_peak(2.5, 2.0, 1.0), -0.5);
}

/// Pixels' measures along a stack, one row a plane, through [`Peaks`], in black.
fn peaks(curves: &[Vec<f32>]) -> Peaks {
    let black = vec![vec![0; 3 * curves[0].len()]; curves.len()];
    coloured(curves, &black)
}

/// Pixels' measures along a stack, one row a plane, and their colours, through [`Peaks`].
fn coloured(curves: &[Vec<f32>], colours: &[Vec<u8>]) -> Peaks {
    let pixels = curves[0].len();
    let mut peaks = Peaks::new(pixels);
    for (k, (plane, rgb)) in curves.iter().zip(colours).enumerate() {
        assert_eq!(peaks.planes(), k as u32);
        let before = k.checked_sub(1);
        peaks.add(
            plane,
            rgb,
            before.map(|b| (curves[b].as_slice(), colours[b].as_slice())),
        );
    }
    peaks
}

/// P3.06a's picture all in focus, made in a second pass: every plane, `colours`, blended in
/// turn by its weight at each pixel's plane, `plane`.
fn blended(colours: &[Vec<u8>], plane: &[f32]) -> Vec<u8> {
    let mut sums = vec![0.0f32; 3 * plane.len()];
    for (k, rgb) in colours.iter().enumerate() {
        for (p, &at) in plane.iter().enumerate() {
            let w = weight(k, at);
            if w > 0.0 {
                for c in 0..3 {
                    sums[3 * p + c] += w * f32::from(rgb[3 * p + c]);
                }
            }
        }
    }
    sums.into_iter().map(rounded).collect()
}

#[test]
fn the_planes_one_at_a_time_give_what_the_whole_curve_does() {
    let (planes, pixels) = (9, 400);
    let mut curves: Vec<Vec<f32>> = (0..planes).map(|k| noise(k as u64 + 7, pixels)).collect();
    // Some ties, at the peak and below it.
    for p in (0..pixels).step_by(17) {
        curves[3][p] = 2.0;
        curves[5][p] = 2.0;
    }
    let z: Vec<f64> = (0..planes)
        .map(|k| 10.0 + 1.5 * k as f64 + 0.01 * (k * k) as f64)
        .collect();
    let depths = peaks(&curves).depths(&z, 0.0);
    for p in 0..pixels {
        let curve: Vec<f32> = curves.iter().map(|c| c[p]).collect();
        // The first of the largest.
        let m = (0..planes).fold(0, |m, k| if curve[k] > curve[m] { k } else { m });
        let floor = curve.iter().copied().fold(f32::INFINITY, f32::min);
        let confidence = (1.0 - f64::from(floor) / f64::from(curve[m])) as f32;
        assert!(
            (depths.confidence[p] - confidence).abs() < 1e-5,
            "pixel {p}"
        );
        if m == 0 || m == planes - 1 {
            assert!(depths.depth_um[p].is_nan(), "pixel {p}");
            assert_eq!(depths.plane[p], m as f32);
            continue;
        }
        let refined = gaussian_peak(curve[m - 1], curve[m], curve[m + 1]);
        let step = if refined > 0.0 {
            z[m + 1] - z[m]
        } else {
            z[m] - z[m - 1]
        };
        let want = z[m] + refined * step;
        assert!(
            (f64::from(depths.depth_um[p]) - want).abs() < 1e-4,
            "pixel {p}: {} for {want}",
            depths.depth_um[p]
        );
        assert!(
            (f64::from(depths.plane[p]) - (m as f64 + refined)).abs() < 1e-5,
            "pixel {p}"
        );
    }
}

#[test]
fn a_gaussian_curve_s_depth_is_its_peak_along_the_planes_own_z() {
    // 11 planes 2 µm apart from 10 µm, peaks at planes 4.3, 6.8 and 5.
    let mus = [4.3, 6.8, 5.0];
    let curves: Vec<Vec<f32>> = (0..11)
        .map(|k| mus.iter().map(|&mu| bell(f64::from(k), mu, 1.2)).collect())
        .collect();
    let z: Vec<f64> = (0..11).map(|k| 10.0 + 2.0 * f64::from(k)).collect();
    let depths = peaks(&curves).depths(&z, LEAST);
    for (p, mu) in mus.iter().enumerate() {
        let want = 10.0 + 2.0 * mu;
        assert!(
            (f64::from(depths.depth_um[p]) - want).abs() < 1e-4,
            "{}",
            depths.depth_um[p]
        );
        assert!((f64::from(depths.plane[p]) - mu).abs() < 1e-5);
    }
    assert_eq!(depths.marked(), 0);
}

#[test]
fn an_uneven_step_turns_the_refinement_into_micrometres_by_the_step_on_its_side() {
    // Planes at 0, 1, 3 and 6 µm; the peak at plane 2, leaning up by a quarter and down by one.
    let up = [
        bell(1.0, 2.25, 1.0),
        bell(2.0, 2.25, 1.0),
        bell(3.0, 2.25, 1.0),
    ];
    let down = [
        bell(1.0, 1.75, 1.0),
        bell(2.0, 1.75, 1.0),
        bell(3.0, 1.75, 1.0),
    ];
    let curves = vec![
        vec![0.0, 0.0],
        vec![up[0], down[0]],
        vec![up[1], down[1]],
        vec![up[2], down[2]],
        vec![0.0, 0.0],
    ];
    let depths = peaks(&curves).depths(&[0.0, 1.0, 3.0, 6.0, 10.0], 0.0);
    assert!(
        (depths.depth_um[0] - 3.75).abs() < 1e-4,
        "{:?}",
        depths.depth_um
    );
    assert!(
        (depths.depth_um[1] - 2.5).abs() < 1e-4,
        "{:?}",
        depths.depth_um
    );
}

#[test]
fn a_peak_at_either_end_or_one_too_low_is_marked() {
    // Rising to the last plane, falling from the first, a peak whose floor is a quarter of it,
    // a curve of 0s, and a peak whose floor is a ninth of it.
    let curves: Vec<Vec<f32>> = (0..5)
        .map(|k| {
            let k = k as f32;
            let middle = if k == 2.0 { 8.0 } else { 2.0 };
            let sure = [1.0, 3.0, 9.0, 3.0, 1.0][k as usize];
            vec![1.0 + k, 5.0 - k, middle, 0.0, sure]
        })
        .collect();
    let falling = peaks(&[vec![3.0, 2.0], vec![2.0, 1.0], vec![1.0, 0.5]]);
    assert_eq!(falling.at_edge(), 2, "both peak at the first plane");
    let peaks = peaks(&curves);
    assert_eq!(
        peaks.at_edge(),
        2 + 1,
        "a curve of 0s peaks at its first plane"
    );
    let z = [0.0, 1.0, 2.0, 3.0, 4.0];
    let depths = peaks.depths(&z, 0.76);
    assert!(
        depths.depth_um[..4].iter().all(|d| d.is_nan()),
        "{:?}",
        depths.depth_um
    );
    assert_eq!(depths.depth_um[4], 2.0);
    assert_eq!(depths.marked(), 4);
    assert_eq!(depths.plane, [4.0, 0.0, 2.0, 0.0, 2.0]);
    // Its confidence: 8 over a floor of 2, three quarters of it above.
    assert_eq!(depths.confidence[2], 0.75);
    assert_eq!(depths.confidence[0], 0.8, "5 over a floor of 1");
    assert_eq!(depths.confidence[3], 0.0, "no measure, no confidence");
    // At exactly its confidence it is kept.
    let kept = peaks.depths(&z, 0.75);
    assert_eq!(kept.depth_um[2], 2.0, "{:?}", kept.depth_um);
    assert_eq!(kept.marked(), 3);
}

#[test]
fn the_confidence_is_how_far_the_peak_rises_above_its_floor() {
    assert_eq!(confidence_of(8.0, 2.0), 0.75);
    assert_eq!(confidence_of(3.0, 3.0), 0.0, "flat");
    assert_eq!(confidence_of(5.0, 0.0), 1.0, "a floor of nothing");
    assert_eq!(confidence_of(0.0, 0.0), 0.0, "nothing at all");
}

#[test]
fn the_spacing_is_lambda_over_na_in_pixels() {
    let mut about = dataset(&[(0.0, 0.0, 0.0)], &[], None);
    assert_eq!(spacing(&about), 1, "no objective");
    let objective = |na| Objective {
        name: "20x".into(),
        magnification: 20.0,
        numerical_aperture: na,
    };
    // 20×, NA 0.42, 0.12 µm pixels: 1.31 µm, 10.9 pixels.
    about.objective = Some(objective(0.42));
    about.pixel_size_um = 0.12;
    assert_eq!(spacing(&about), 11);
    // 10×, NA 0.28, 0.24 µm: 8.2.
    about.objective = Some(objective(0.28));
    about.pixel_size_um = 0.24;
    assert_eq!(spacing(&about), 8);
    // Held from 1 to 50.
    about.pixel_size_um = 0.01;
    assert_eq!(spacing(&about), 50);
    about.pixel_size_um = 100.0;
    assert_eq!(spacing(&about), 1);
    about.pixel_size_um = 0.0;
    assert_eq!(spacing(&about), 1, "a pixel of nothing");
}

#[test]
fn each_plane_weighs_by_how_near_it_is_to_the_pixel_s_depth() {
    assert!((weight(4, 4.3) - 0.7).abs() < 1e-6);
    assert!((weight(5, 4.3) - 0.3).abs() < 1e-6);
    assert_eq!(weight(3, 4.3), 0.0);
    assert_eq!(weight(6, 4.3), 0.0);
    assert_eq!(weight(4, 4.0), 1.0);
    assert_eq!(weight(5, 4.0), 0.0);
    assert_eq!(weight(0, 0.0), 1.0);
    // The two planes' weights make one.
    for p in [0.0f32, 0.1, 2.5, 7.99] {
        let sum: f32 = (0..10).map(|k| weight(k, p)).sum();
        assert!((sum - 1.0).abs() < 1e-6, "{p}");
    }
    // Two pixels, peaking at planes 4 and 0, the first sharpest at 4.3.
    let curves: Vec<Vec<f32>> = (0..7)
        .map(|k| vec![10.0 - (k as f32 - 4.0).abs(), 10.0 - k as f32])
        .collect();
    let colours: Vec<Vec<u8>> = (0..7)
        .map(|k| vec![10 * k as u8, 200, 255, 9, 99, 250])
        .collect();
    let peaks = coloured(&curves, &colours);
    assert_eq!(peaks.picture(&[4.3, 0.0]), [43, 200, 255, 9, 99, 250]);
    assert_eq!(rounded(-3.0), 0);
    assert_eq!(rounded(255.6), 255);
    assert_eq!(rounded(0.5), 1);
    assert_eq!(rounded(254.49), 254);
}

#[test]
fn one_pass_s_picture_is_the_blend_of_every_plane_bit_for_bit() {
    let (planes, pixels) = (9, 600);
    let mut curves: Vec<Vec<f32>> = (0..planes).map(|k| noise(k as u64 + 3, pixels)).collect();
    // Peaks at every plane, the ends too, and ties.
    for p in 0..pixels {
        curves[p % planes][p] += 1.0;
    }
    for p in (0..pixels).step_by(13) {
        curves[2][p] = 5.0;
        curves[6][p] = 5.0;
    }
    let colours: Vec<Vec<u8>> = (0..planes)
        .map(|k| {
            noise(k as u64 + 40, 3 * pixels)
                .into_iter()
                .map(|v| (v * 255.0) as u8)
                .collect()
        })
        .collect();
    let peaks = coloured(&curves, &colours);
    // Marked and not, and planes rounded to the peak's, or between it and either side.
    for least in [0.0, 0.5] {
        let z: Vec<f64> = (0..planes).map(|k| k as f64).collect();
        let depths = peaks.depths(&z, least);
        assert!(depths.marked() > 0 || least == 0.0);
        assert_eq!(
            peaks.picture(&depths.plane),
            blended(&colours, &depths.plane),
            "least {least}"
        );
    }
    // A pixel's plane anywhere within half a plane of its peak's.
    let plane: Vec<f32> = (0..pixels)
        .map(|p| {
            let m = (0..planes).fold(0, |m, k| if curves[k][p] > curves[m][p] { k } else { m });
            m as f32 + noise(p as u64, 1)[0] - 0.5
        })
        .map(|p| p.clamp(0.0, (planes - 1) as f32))
        .collect();
    assert_eq!(peaks.picture(&plane), blended(&colours, &plane));
}

/// A `size` × `size` picture in colour: a checkerboard of `cell` pixels in the left half if
/// `left`, in the right half if not, and mid grey elsewhere; or grey everywhere if `None`.
fn half(size: usize, cell: usize, left: Option<bool>) -> Vec<u8> {
    let mut rgb = Vec::with_capacity(size * size * 3);
    for y in 0..size {
        for x in 0..size {
            let textured = left.is_some_and(|l| (x < size / 2) == l);
            let v = if textured {
                if (x / cell + y / cell).is_multiple_of(2) {
                    40
                } else {
                    220
                }
            } else {
                128
            };
            rgb.extend_from_slice(&[v, v / 2, 255 - v]);
        }
    }
    rgb
}

#[test]
fn each_half_s_depth_and_picture_come_from_its_sharp_plane() {
    let (size, radius) = (32, 2);
    let planes = [
        half(size, 3, None),
        half(size, 3, Some(true)),
        half(size, 3, Some(false)),
        half(size, 3, None),
    ];
    let measures: Vec<Vec<f32>> = planes
        .iter()
        .map(|plane| sum_modified_laplacian(&luma(plane), size, 1, radius))
        .collect();
    let peaks = coloured(&measures, &planes);
    let depths = peaks.depths(&[5.0, 6.0, 7.0, 8.0], LEAST);
    let focused = peaks.picture(&depths.plane);
    // Away from the seam, by more than the window and the Laplacian's reach.
    let reach = radius + 2;
    for y in 0..size {
        for x in (0..size / 2 - reach).chain(size / 2 + reach..size) {
            let p = y * size + x;
            let (want, from) = if x < size / 2 {
                (6.0, &planes[1])
            } else {
                (7.0, &planes[2])
            };
            assert_eq!(depths.depth_um[p], want, "({x}, {y})");
            assert_eq!(
                &focused[3 * p..3 * p + 3],
                &from[3 * p..3 * p + 3],
                "({x}, {y})"
            );
            // The planes either side have no detail: the floor is 0.
            assert_eq!(depths.confidence[p], 1.0, "({x}, {y})");
        }
    }
}

#[test]
fn the_params_have_their_defaults_and_are_checked() {
    let p: Params = serde_json::from_value(json!({ "dataset": "d" })).unwrap();
    assert_eq!((p.spacing, p.window_radius), (None, None));
    assert_eq!(p.min_confidence, LEAST);
    assert_eq!(
        (p.recipe.as_str(), p.tile.as_deref()),
        ("raw-to-colour", None)
    );
    assert_eq!(p.device, Device::Auto);
    assert!(DepthMap.check(&p).is_ok());
    for (named, device) in [
        ("auto", Device::Auto),
        ("cpu", Device::Cpu),
        ("gpu", Device::Gpu),
    ] {
        let p: Params = serde_json::from_value(json!({ "dataset": "d", "device": named })).unwrap();
        assert_eq!(p.device, device);
    }
    let err = serde_json::from_value::<Params>(json!({ "dataset": "d", "device": "GPU" }));
    assert!(
        err.unwrap_err()
            .to_string()
            .contains("unknown variant `GPU`")
    );
    assert!(serde_json::from_value::<Params>(json!({ "dataset": "d", "radius": 3 })).is_err());
    for (bad, why) in [
        (
            json!({ "dataset": "d", "window_radius": 0 }),
            "from 1 to 100",
        ),
        (
            json!({ "dataset": "d", "window_radius": 101 }),
            "from 1 to 100",
        ),
        (json!({ "dataset": "d", "spacing": 0 }), "from 1 to 50"),
        (json!({ "dataset": "d", "spacing": 51 }), "from 1 to 50"),
        (
            json!({ "dataset": "d", "min_confidence": -0.1 }),
            "from 0 to 1",
        ),
        (
            json!({ "dataset": "d", "min_confidence": 1.01 }),
            "from 0 to 1",
        ),
        (json!({ "dataset": "d", "tile": " " }), "blank"),
    ] {
        let p: Params = serde_json::from_value(bad).unwrap();
        let err = DepthMap.check(&p).unwrap_err();
        assert!(err.contains(why), "{err}");
    }
    let mut p: Params = serde_json::from_value(
        json!({ "dataset": "d", "window_radius": 100, "spacing": 50, "min_confidence": 1.0 }),
    )
    .unwrap();
    assert!(DepthMap.check(&p).is_ok());
    p.min_confidence = 0.0;
    assert!(DepthMap.check(&p).is_ok());
    p.min_confidence = f64::NAN;
    assert!(DepthMap.check(&p).is_err());
}

/// A dataset of frames at `places`, `(x, y, z)` µm, named `names`, with `plan`.
fn dataset(
    places: &[(f64, f64, f64)],
    names: &[&str],
    plan: Option<serde_json::Value>,
) -> DatasetAbout {
    let each = places
        .iter()
        .enumerate()
        .map(|(i, &(x, y, z))| Place {
            position: Some(Position { x, y, z }),
            time_ms: i as f64,
            name: names.get(i).map(|n| (*n).to_owned()),
        })
        .collect();
    DatasetAbout {
        id: "d".into(),
        name: "stack".into(),
        frames: places.len() as u64,
        width: 8,
        height: 6,
        bayer: Some("RGGB".into()),
        bits: 12,
        pixel_size_um: 0.5,
        objective: None,
        each,
        geometry: Geometry {
            pixel_size_um: 0.5,
            width: 8,
            height: 6,
            angle_deg: 0.0,
            camera_to_stage: [[0.5, 0.0], [0.0, 0.5]],
            calibration: None,
        },
        plan,
    }
}

#[test]
fn a_stack_is_every_frame_from_the_lowest() {
    let about = dataset(
        &[
            (1.0, 2.0, 7.0),
            (1.0, 2.0, 5.0),
            (1.5, 2.5, 9.0),
            (1.0, 2.0, 6.0),
        ],
        &[],
        Some(json!({ "kind": "z_around" })),
    );
    let got = stack(&about, None).unwrap();
    assert_eq!(got.frames, [1, 3, 0, 2]);
    assert_eq!(got.z, [5.0, 6.0, 7.0, 9.0]);
    assert_eq!(got.tile, None);
}

#[test]
fn a_tiled_stack_s_tile_is_its_frames_named_for_it() {
    let places: Vec<(f64, f64, f64)> = (0..9)
        .map(|f| (100.0 * f64::from(f / 3), 0.0, f64::from(f % 3)))
        .collect();
    let names = [
        "r1c1 z1", "r1c1 z2", "r1c1 z3", "r1c10 z1", "r1c10 z2", "r1c10 z3", "r1c1 z1x", "r1c2 z2",
        "r1c2 z3",
    ];
    let about = dataset(
        &places,
        &names,
        Some(json!({ "kind": "tiled_stack", "planes": 3 })),
    );
    let got = stack(&about, Some("r1c10")).unwrap();
    assert_eq!((got.frames, got.z), (vec![3, 4, 5], vec![0.0, 1.0, 2.0]));
    assert_eq!(got.tile.as_deref(), Some("r1c10"));
    assert_eq!(stack(&about, Some("r1c1")).unwrap().frames, [0, 1, 2]);
    let err = stack(&about, None).unwrap_err();
    assert!(
        err.contains("tiled z-stack") && err.contains("\"r1c1\""),
        "{err}"
    );
    let err = stack(&about, Some("r9c9")).unwrap_err();
    assert!(err.contains("no frames of a tile named \"r9c9\""), "{err}");
    // Its plane named twice over too few planes.
    let err = stack(&about, Some("r1c2")).unwrap_err();
    assert!(err.contains("a stack of 2 planes"), "{err}");
}

#[test]
fn a_stack_is_at_one_place_with_its_planes_at_different_heights() {
    let err = stack(
        &dataset(&[(0.0, 0.0, 0.0), (0.0, 0.0, 1.0)], &[], None),
        None,
    )
    .unwrap_err();
    assert!(err.contains("from 3 to 1000"), "{err}");
    let moved = [(0.0, 0.0, 0.0), (0.72, 0.72, 1.0), (0.0, 0.0, 2.0)];
    let err = stack(&dataset(&moved, &[], None), None).unwrap_err();
    assert!(
        err.contains("frame 1") && err.contains("at one place"),
        "{err}"
    );
    let near = [(0.0, 0.0, 0.0), (0.7, 0.7, 1.0), (0.0, 0.0, 2.0)];
    assert!(stack(&dataset(&near, &[], None), None).is_ok());
    // At exactly the micrometre across, still one place.
    let just = [(0.0, 0.0, 0.0), (1.0, 0.0, 1.0), (0.0, 0.0, 2.0)];
    assert!(stack(&dataset(&just, &[], None), None).is_ok());
    let twice = [(0.0, 0.0, 0.0), (0.0, 0.0, 1.0), (0.0, 0.0, 1.0)];
    let err = stack(&dataset(&twice, &[], None), None).unwrap_err();
    assert!(err.contains("both at z 1"), "{err}");
    // A picometre apart, two heights.
    let close = [(0.0, 0.0, 0.0), (0.0, 0.0, 1e-6), (0.0, 0.0, 1.0)];
    assert!(stack(&dataset(&close, &[], None), None).is_ok());
    let mut about = dataset(
        &[(0.0, 0.0, 0.0), (0.0, 0.0, 1.0), (0.0, 0.0, 2.0)],
        &[],
        None,
    );
    about.each[2].position = None;
    let err = stack(&about, None).unwrap_err();
    assert!(
        err.contains("frame 2 of dataset d has no stage position"),
        "{err}"
    );
    about.each[2].position = Some(Position {
        x: 0.0,
        y: 0.0,
        z: f64::NAN,
    });
    assert!(stack(&about, None).is_err());
    let many: Vec<(f64, f64, f64)> = (0..1001).map(|k| (0.0, 0.0, f64::from(k))).collect();
    let err = stack(&dataset(&many, &[], None), None).unwrap_err();
    assert!(err.contains("a stack of 1001 planes"), "{err}");
    assert_eq!(
        stack(&dataset(&many[..1000], &[], None), None)
            .unwrap()
            .frames
            .len(),
        1000
    );
}

#[test]
fn the_spread_leaves_out_the_marked_depths() {
    assert_eq!(
        spread(&[f32::NAN, 3.0, 1.0, 2.0]),
        (Some(1.0), Some(2.0), Some(3.0))
    );
    assert_eq!(
        spread(&[4.0, 1.0, 3.0, 2.0, f32::NAN]),
        (Some(1.0), Some(2.5), Some(4.0))
    );
    assert_eq!(spread(&[7.0]), (Some(7.0), Some(7.0), Some(7.0)));
    assert_eq!(spread(&[f32::NAN, f32::NAN]), (None, None, None));
    assert_eq!(spread(&[]), (None, None, None));
}
