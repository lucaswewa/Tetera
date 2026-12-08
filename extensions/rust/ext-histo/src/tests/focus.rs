//! The focus map's own tests (P3.09a′): the surface's kind by its points, its fit exact on
//! planes and quadratics and orthogonal to its terms, singular fits, the worst point dropped
//! and no more, and the points over the tissue, past the inset and spread farthest first.

use super::{mask, scattered};
use crate::focus::{Kind, PLANE, QUADRATIC, Surface, depths, fit, fit_dropping, points};
use crate::{FocusMap, FocusPoint};

/// A quadratic about (3,000, 2,000) µm: 40 µm, tilted 2 and −1 µm a mm, bowed.
const BOWED: Surface = Surface {
    kind: Kind::Quadratic,
    centre: [3_000.0, 2_000.0],
    coefficients: [40.0, 2.0, -1.0, -0.3, 0.1, -0.2],
};

/// `n` points scattered over 8 × 6 mm from the origin, on `surface`, each lifted by `noise`
/// times a number from −1 to 1.
fn on(surface: &Surface, n: usize, noise: f64, seed: u64) -> Vec<[f64; 3]> {
    let mut x = seed.max(1);
    let mut next = || {
        // xorshift64 (Marsaglia, 2003).
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 11) as f64 / (1_u64 << 53) as f64
    };
    (0..n)
        .map(|_| {
            let (px, py) = (next() * 8_000.0, next() * 6_000.0);
            [px, py, surface.at(px, py) + noise * (2.0 * next() - 1.0)]
        })
        .collect()
}

/// The largest difference between `a` and `b` over 8 × 6 mm, on a grid 250 µm apart.
fn apart(a: &Surface, b: &Surface) -> f64 {
    let mut most: f64 = 0.0;
    for i in 0..=32 {
        for j in 0..=24 {
            let (x, y) = (f64::from(i) * 250.0, f64::from(j) * 250.0);
            most = most.max((a.at(x, y) - b.at(x, y)).abs());
        }
    }
    most
}

#[test]
fn a_surface_is_flat_for_few_points_a_plane_for_some_and_a_quadratic_for_many() {
    let kinds: Vec<Kind> = (0..12).map(Kind::for_points).collect();
    assert_eq!(&kinds[..PLANE], [Kind::Flat; 3]);
    assert_eq!(&kinds[PLANE..QUADRATIC], [Kind::Plane; 7]);
    assert_eq!(&kinds[QUADRATIC..], [Kind::Quadratic; 2]);
    assert_eq!(
        [Kind::Flat, Kind::Plane, Kind::Quadratic].map(Kind::unknowns),
        [1, 3, 6]
    );
    assert_eq!(
        [Kind::Flat, Kind::Plane, Kind::Quadratic].map(Kind::name),
        ["flat", "plane", "quadratic"]
    );
    assert_eq!(fit(&[]), None);
    // One point, and two: flat at their mean, about their middle.
    let one = fit(&[[100.0, 200.0, 7.0]]).unwrap();
    assert_eq!(
        (one.kind, one.centre, one.coefficients),
        (Kind::Flat, [100.0, 200.0], [7.0, 0.0, 0.0, 0.0, 0.0, 0.0])
    );
    let two = fit(&[[0.0, 0.0, 4.0], [2_000.0, 0.0, 8.0]]).unwrap();
    assert_eq!((two.kind, two.at(5_000.0, 9_000.0)), (Kind::Flat, 6.0));
    // Nine on the bowed surface: a plane, which can't follow its bow.
    let nine = fit(&on(&BOWED, 9, 0.0, 3)).unwrap();
    assert_eq!(nine.kind, Kind::Plane);
    assert_eq!(nine.coefficients[3..], [0.0; 3]);
    assert!(apart(&nine, &BOWED) > 1.0);
}

#[test]
fn a_plane_and_a_quadratic_are_fitted_exactly_through_points_on_them() {
    let plane = Surface {
        kind: Kind::Plane,
        centre: [1_000.0, -500.0],
        coefficients: [12.5, 3.0, -2.0, 0.0, 0.0, 0.0],
    };
    let found = fit(&on(&plane, 5, 0.0, 7)).unwrap();
    assert_eq!(found.kind, Kind::Plane);
    assert!(apart(&found, &plane) < 1e-9, "{found:?}");
    let points = on(&BOWED, 12, 0.0, 11);
    let found = fit(&points).unwrap();
    assert_eq!(found.kind, Kind::Quadratic);
    assert!(apart(&found, &BOWED) < 1e-9, "{found:?}");
    // About its points' mean, in mm: its coefficients are the bowed surface's moved there.
    let n = points.len() as f64;
    let mean = [0, 1].map(|k| points.iter().map(|p| p[k]).sum::<f64>() / n);
    assert_eq!(found.centre, mean);
    let [u, v] = [0, 1].map(|k| (mean[k] - BOWED.centre[k]) / 1e3);
    let [_, b, c, d, e, f] = BOWED.coefficients;
    let wanted = [
        BOWED.at(mean[0], mean[1]),
        b + 2.0 * d * u + e * v,
        c + e * u + 2.0 * f * v,
        d,
        e,
        f,
    ];
    for (got, want) in found.coefficients.iter().zip(wanted) {
        assert!((got - want).abs() < 1e-9, "{:?}", found.coefficients);
    }
}

#[test]
fn the_fits_misses_are_orthogonal_to_each_of_its_terms() {
    // Least squares' own mark: the misses sum to 0 against 1, u, v, u², u·v and v².
    for (n, kind) in [(4, Kind::Plane), (9, Kind::Plane), (15, Kind::Quadratic)] {
        let points = on(&BOWED, n, 3.0, n as u64);
        let found = fit(&points).unwrap();
        assert_eq!(found.kind, kind);
        for term in 0..kind.unknowns() {
            let sum: f64 = points
                .iter()
                .map(|p| {
                    let (u, v) = (
                        (p[0] - found.centre[0]) / 1e3,
                        (p[1] - found.centre[1]) / 1e3,
                    );
                    let t = [1.0, u, v, u * u, u * v, v * v][term];
                    t * (p[2] - found.at(p[0], p[1]))
                })
                .sum();
            assert!(sum.abs() < 1e-8, "{n} points, term {term}: {sum}");
        }
    }
}

#[test]
fn a_singular_fit_falls_back_to_the_next_simpler_surface() {
    // Four points along a line: no plane through them, so flat at their mean.
    let line: Vec<[f64; 3]> = (0..4)
        .map(|i| [f64::from(i) * 1_000.0, 500.0, f64::from(i)])
        .collect();
    let found = fit(&line).unwrap();
    assert_eq!((found.kind, found.coefficients[0]), (Kind::Flat, 1.5));
    // Four within 10 nm of a line count as on it: the plane's last pivot, 3.2 × 10⁻¹⁰, is
    // under 10⁻¹⁰ of its largest diagonal, 125.
    let near: Vec<[f64; 3]> = (0..4)
        .map(|i| {
            let x = f64::from(i) * 5_000.0;
            [x, if i % 2 == 0 { 0.01 } else { -0.01 }, x / 1e3]
        })
        .collect();
    assert_eq!(fit(&near).unwrap().kind, Kind::Flat);
    // Twelve on a circle: u² + v² is the same at each, so no quadratic; a plane.
    let tilted = |x: f64, y: f64| 10.0 + 2.0 * x / 1e3 - y / 1e3;
    let circle: Vec<[f64; 3]> = (0..12)
        .map(|i| {
            let a = f64::from(i) * std::f64::consts::TAU / 12.0;
            let (x, y) = (2_000.0 * a.cos(), 2_000.0 * a.sin());
            [x, y, tilted(x, y)]
        })
        .collect();
    let found = fit(&circle).unwrap();
    assert_eq!(found.kind, Kind::Plane);
    assert!((found.at(3_000.0, -1_000.0) - tilted(3_000.0, -1_000.0)).abs() < 1e-9);
}

#[test]
fn the_worst_points_are_dropped_while_they_miss_by_more_than_the_most_and_no_more() {
    // Fourteen on the bowed surface within 0.2 µm, two of them focused on dust and a fold.
    let mut points = on(&BOWED, 14, 0.2, 5);
    points[3][2] += 30.0;
    points[9][2] -= 15.0;
    let (surface, used) = fit_dropping(&points, 4.0);
    let dropped: Vec<usize> = (0..14).filter(|&i| !used[i]).collect();
    assert_eq!(dropped, [3, 9]);
    let good: Vec<[f64; 3]> = (0..14).filter(|&i| used[i]).map(|i| points[i]).collect();
    assert_eq!(surface, fit(&good));
    assert_eq!(surface.unwrap().kind, Kind::Quadratic);
    assert!(apart(&surface.unwrap(), &BOWED) < 1.0, "{surface:?}");
    // Kept, they would pull it far off.
    let (all, _) = fit_dropping(&points, 100.0);
    assert!(apart(&all.unwrap(), &BOWED) > 5.0);
    // On the surface within the most, none is dropped.
    let (_, used) = fit_dropping(&on(&BOWED, 14, 1.0, 9), 4.0);
    assert!(used.iter().all(|&u| u));
}

#[test]
fn a_point_is_dropped_only_past_the_most_and_while_more_than_three_are_used() {
    // A square 2 mm across, flat at 0, and its middle at 2: left out, the middle misses the
    // corners' plane by exactly 2, and each corner the plane of the rest by 4/3.
    let five = [
        [-1_000.0, -1_000.0, 0.0],
        [1_000.0, -1_000.0, 0.0],
        [1_000.0, 1_000.0, 0.0],
        [-1_000.0, 1_000.0, 0.0],
        [0.0, 0.0, 2.0],
    ];
    let (_, used) = fit_dropping(&five, 2.0);
    assert_eq!(used, [true; 5], "missing by the most is kept");
    let (surface, used) = fit_dropping(&five, 1.999);
    assert_eq!(used, [true, true, true, true, false]);
    assert_eq!(surface.unwrap().coefficients, [0.0; 6]);
    // Four, one off: one dropped, and with three left no more, however far they are.
    let mut four = five;
    four[2][2] = 1.0;
    let (surface, used) = fit_dropping(&four[..4], 0.0);
    assert_eq!(used.iter().filter(|&&u| !u).count(), 1, "{used:?}");
    assert_eq!(surface.unwrap().kind, Kind::Plane);
    let (_, used) = fit_dropping(&four[1..4], 0.0);
    assert_eq!(used, [true; 3]);
    let (surface, used) = fit_dropping(&[], 1.0);
    assert_eq!((surface, used), (None, Vec::new()));
    // Four along a line, so flat: each misses the mean of the other three by exactly 4, and
    // the first of them goes.
    let line = [
        [0.0, 0.0, 0.0],
        [1_000.0, 0.0, 0.0],
        [2_000.0, 0.0, 6.0],
        [3_000.0, 0.0, 6.0],
    ];
    let (surface, used) = fit_dropping(&line, 3.9);
    assert_eq!(used, [false, true, true, true]);
    assert_eq!(surface.unwrap().coefficients[0], 4.0);
}

#[test]
fn a_maps_points_without_a_focus_are_skipped_and_it_is_flat_at_the_z_without_any() {
    let point = |x: f64, y: f64, z: Option<f64>| FocusPoint {
        at: [x, y],
        z,
        why: z.is_none().then(|| "no peak".to_owned()),
        used: false,
    };
    let none = FocusMap::new(vec![point(0.0, 0.0, None)], 55.0, 8.0);
    assert_eq!(none.surface, Surface::flat(55.0));
    assert_eq!(none.counts(), [0, 0, 1, 0]);
    assert_eq!(none.rms(), None);
    let mut on_plane: Vec<FocusPoint> = [
        [0.0, 0.0],
        [2_000.0, 0.0],
        [0.0, 2_000.0],
        [2_000.0, 2_000.0],
        [1_000.0, 1_000.0],
        [1_000.0, 0.0],
    ]
    .iter()
    .map(|&[x, y]| point(x, y, Some(10.0 + x / 1e3)))
    .collect();
    on_plane.insert(2, point(500.0, 500.0, None));
    on_plane[4].z = Some(40.0);
    let map = FocusMap::new(on_plane, 0.0, 8.0);
    let used: Vec<bool> = map.points.iter().map(|p| p.used).collect();
    assert_eq!(used, [true, true, false, true, false, true, true]);
    assert_eq!(map.counts(), [6, 5, 1, 1]);
    assert_eq!(map.surface.kind, Kind::Plane);
    assert!((map.surface.at(3_000.0, 7_000.0) - 13.0).abs() < 1e-9);
    assert!(map.rms().unwrap() < 1e-9);
    // Four at a square's corners, ±1 at alternate ones: a plane flat at 0, each missing it by
    // 1, none dropped.
    let square: Vec<FocusPoint> = [
        [-1e3, -1e3, 1.0],
        [1e3, -1e3, -1.0],
        [1e3, 1e3, 1.0],
        [-1e3, 1e3, -1.0],
    ]
    .iter()
    .map(|&[x, y, z]| point(x, y, Some(z)))
    .collect();
    let map = FocusMap::new(square, 0.0, 100.0);
    assert_eq!(map.counts(), [4, 4, 0, 0]);
    assert_eq!(map.rms(), Some(1.0));
    assert_eq!(
        map.said(),
        "a plane focus map through 4 of 4 points, 0 skipped and 0 dropped, missing them by 1.00 µm root mean square"
    );
    assert_eq!(
        none.said(),
        "a flat focus map through 0 of 1 points, 1 skipped and 0 dropped, missing them by nothing root mean square"
    );
}

/// Each pixel's squared distance to the nearest glass, beyond the edge too, the long way.
fn depths_by_search(mask: &[bool], [w, h]: [usize; 2]) -> Vec<f64> {
    (0..mask.len())
        .map(|i| {
            if !mask[i] {
                return 0.0;
            }
            let (c, r) = ((i % w) as f64, (i / w) as f64);
            let edge = [c + 1.0, w as f64 - c, r + 1.0, h as f64 - r]
                .into_iter()
                .fold(f64::INFINITY, f64::min);
            (0..mask.len())
                .filter(|&j| !mask[j])
                .map(|j| {
                    let (dc, dr) = ((j % w) as f64 - c, (j / w) as f64 - r);
                    dc * dc + dr * dr
                })
                .fold(edge * edge, f64::min)
        })
        .collect()
}

/// The points the long way: every distance searched, the first of the best taken.
fn points_by_search(mask: &[bool], [w, h]: [usize; 2], count: usize, inset: f64) -> Vec<usize> {
    let depth = depths_by_search(mask, [w, h]);
    let mut eligible: Vec<usize> = (0..mask.len())
        .filter(|&i| mask[i] && depth[i] >= inset * inset)
        .collect();
    if eligible.is_empty() {
        eligible = (0..mask.len()).filter(|&i| mask[i]).collect();
    }
    let d2 = |a: usize, b: usize| {
        let (dx, dy) = (
            (a % w) as f64 - (b % w) as f64,
            (a / w) as f64 - (b / w) as f64,
        );
        dx * dx + dy * dy
    };
    let mut taken: Vec<usize> = Vec::new();
    while taken.len() < count.min(eligible.len()) {
        let mut best: Option<(usize, f64)> = None;
        for &e in eligible.iter().filter(|e| !taken.contains(e)) {
            let score = if taken.is_empty() {
                depth[e]
            } else {
                taken
                    .iter()
                    .map(|&t| d2(e, t))
                    .fold(f64::INFINITY, f64::min)
            };
            if best.is_none_or(|(_, s)| score > s) {
                best = Some((e, score));
            }
        }
        taken.push(best.unwrap().0);
    }
    taken
}

#[test]
fn the_depths_are_to_the_nearest_glass_or_the_edge_as_a_search_finds_them() {
    let (m, size) = mask(&[
        "##########",
        "##########",
        "####.#####",
        "##########",
        "#########.",
        "##########",
    ]);
    let d = depths(&m, size);
    assert_eq!(d, depths_by_search(&m, size));
    assert_eq!((d[0], d[4 * 10 + 9], d[10 + 4]), (1.0, 0.0, 1.0));
    for seed in 1..=4 {
        let size = [17, 11];
        let m = scattered(size, 0.9, seed);
        assert_eq!(depths(&m, size), depths_by_search(&m, size), "seed {seed}");
    }
}

#[test]
fn the_points_lie_over_the_tissue_past_the_inset_the_deepest_first_then_the_farthest() {
    let (m, size) = mask(&[
        "....................",
        ".##########.........",
        ".##########.........",
        ".##########....###..",
        ".##########....###..",
        ".##########....###..",
        ".##########.........",
        "....................",
    ]);
    // Past an inset of 2.5: the big block's middle two rows, 3 from its glass, and not the
    // small block's middle, 2 from its own.
    let found = points(&m, size, 4, 2.5);
    assert_eq!(found, points_by_search(&m, size, 4, 2.5));
    let depth = depths(&m, size);
    assert!(found.iter().all(|&i| m[i] && depth[i] >= 6.25), "{found:?}");
    assert_eq!(
        found[..3],
        [3 * 20 + 3, 4 * 20 + 8, 3 * 20 + 6],
        "the deepest, the first of them; the farthest from it; the farthest from both"
    );
    // Past an inset of 2, the small block's middle too, the farthest from the first.
    let found = points(&m, size, 3, 2.0);
    assert_eq!(found[..2], [3 * 20 + 3, 4 * 20 + 16], "{found:?}");
    // As many as there are, and none without tissue.
    assert_eq!(points(&m, size, 100, 3.0).len(), 2 * 6);
    assert_eq!(points(&m, size, 0, 2.0), Vec::<usize>::new());
    assert_eq!(points(&[false; 12], [4, 3], 5, 0.0), Vec::<usize>::new());
    for seed in 1..=4 {
        let size = [23, 15];
        let m = scattered(size, 0.85, seed);
        for inset in [0.0, 1.5, 2.0, 2.5, 3.0] {
            assert_eq!(
                points(&m, size, 9, inset),
                points_by_search(&m, size, 9, inset),
                "seed {seed}, inset {inset}"
            );
        }
    }
}

#[test]
fn a_tissue_thinner_than_the_inset_takes_any_of_its_pixels() {
    let (m, size) = mask(&["......", ".####.", "......"]);
    let found = points(&m, size, 3, 5.0);
    assert_eq!(found, [7, 10, 8]);
    assert_eq!(found, points_by_search(&m, size, 3, 5.0));
}
