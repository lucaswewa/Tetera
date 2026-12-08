//! `ext-histo`'s own tests: the grid, the tiles placed in the overview, the glass and the
//! density, the level, the distances and the closing, the holes and specks at their sizes'
//! edges, the regions, and the parameters; the focus map's in `focus`, and the scan's in
//! `scan`.

mod focus;
mod scan;

use crate::grid::{MOST_TILES, Rect, Tile, tiles};
use crate::overview::{self, Overview, densities, encoded, glass, linear};
use crate::tissue::{
    BINS, Part, close as close_by, distances, fill_holes, level, otsu, parts, regions,
    remove_specks,
};
use crate::{OverviewParams, find};
use serde_json::json;

fn close(a: f64, b: f64, by: f64) -> bool {
    (a - b).abs() <= by
}

#[test]
fn the_tiles_cover_the_rectangle_with_at_least_the_overlap_row_by_row() {
    let rect = Rect::new(1_000.0, 500.0, 0.0, 0.0);
    assert_eq!((rect.x, rect.y), ([0.0, 1_000.0], [0.0, 500.0]));
    let found = tiles(rect, [300.0, 200.0], 0.1).unwrap();
    // Across: 4 tiles, 233.3 µm apart, sharing 22 % of 300; down: 3, 150 apart.
    assert_eq!(found.len(), 12);
    let xs: Vec<f64> = found[..4].iter().map(|t| t.at[0]).collect();
    assert!(
        close(xs[0], 150.0, 1e-9) && close(xs[3], 850.0, 1e-9),
        "{xs:?}"
    );
    let pitch = xs[1] - xs[0];
    assert!(
        pitch <= 300.0 * 0.9 && close(pitch, 700.0 / 3.0, 1e-9),
        "{pitch}"
    );
    let ys: Vec<f64> = [0, 4, 8].iter().map(|&i| found[i].at[1]).collect();
    assert_eq!(ys, [100.0, 250.0, 400.0]);
    // Every other row backwards, so the stage never goes back across.
    let cols: Vec<usize> = found.iter().map(|t| t.col).collect();
    assert_eq!(cols, [0, 1, 2, 3, 3, 2, 1, 0, 0, 1, 2, 3]);
    let first = found[4];
    assert_eq!((first.row, first.col), (1, 3));
    assert!(
        close(first.at[0], 850.0, 1e-9) && first.at[1] == 250.0,
        "{first:?}"
    );
    // No overlap asked: the fewest that cover it.
    assert_eq!(tiles(rect, [500.0, 250.0], 0.0).unwrap().len(), 4);
}

#[test]
fn the_tiles_are_counted_and_placed_from_the_rectangles_own_corner() {
    // 300 × 200 µm from (1,000, 2,000), a field of 100 × 80 sharing at least a tenth. Across,
    // steps of at most 90 over 200: 4 tiles, 66.7 apart. Down, of at most 72 over 120: 3, 60
    // apart.
    let rect = Rect::new(1_300.0, 2_200.0, 1_000.0, 2_000.0);
    assert_eq!(rect.size(), [300.0, 200.0]);
    let found = tiles(rect, [100.0, 80.0], 0.1).unwrap();
    assert_eq!(found.len(), 12);
    let xs: Vec<f64> = found[..4].iter().map(|t| t.at[0]).collect();
    let pitch = 200.0 / 3.0;
    for (i, x) in xs.iter().enumerate() {
        assert!(close(*x, 1_050.0 + pitch * i as f64, 1e-9), "{xs:?}");
    }
    let ys: Vec<f64> = [0, 4, 8].iter().map(|&i| found[i].at[1]).collect();
    assert_eq!(ys, [2_040.0, 2_100.0, 2_160.0]);
    // Sharing at least a half: steps of at most 50 across, 5 tiles; of 40 down, 4.
    assert_eq!(tiles(rect, [100.0, 80.0], 0.5).unwrap().len(), 5 * 4);
}

#[test]
fn a_rectangle_narrower_than_a_field_takes_one_tile_across_its_middle() {
    let found = tiles(Rect::new(0.0, 0.0, 100.0, 900.0), [300.0, 200.0], 0.05).unwrap();
    assert!(found.iter().all(|t| t.at[0] == 50.0 && t.col == 0));
    assert_eq!(found.len(), 5);
    let one = tiles(Rect::new(0.0, 0.0, 300.0, 200.0), [300.0, 200.0], 0.05).unwrap();
    assert_eq!(
        one,
        [Tile {
            row: 0,
            col: 0,
            at: [150.0, 100.0]
        }]
    );
}

#[test]
fn too_many_tiles_or_no_field_are_refused() {
    let side = (MOST_TILES as f64).sqrt().ceil() * 100.0 + 100.0;
    let e = tiles(Rect::new(0.0, 0.0, side, side), [100.0, 100.0], 0.0).unwrap_err();
    assert!(e.contains(&format!("more than {MOST_TILES}")), "{e}");
    // Exactly the most: 50 × 50 tiles of 100 µm over 5,000, none shared.
    let most = tiles(Rect::new(0.0, 0.0, 5_000.0, 5_000.0), [100.0, 100.0], 0.0).unwrap();
    assert_eq!(most.len(), MOST_TILES);
    for field in [[0.0, 100.0], [100.0, f64::NAN]] {
        let e = tiles(Rect::new(0.0, 0.0, 10.0, 10.0), field, 0.0).unwrap_err();
        assert!(e.contains("can't cover"), "{e}");
    }
}

#[test]
fn srgbs_curve_and_its_inverse_meet_at_every_sample() {
    for v in 0..=255_u8 {
        assert_eq!(encoded(linear(v)), v);
    }
    assert_eq!((encoded(-1.0), encoded(2.0)), (0, 255));
}

/// A frame `w` × `h` of white, but for `dark`, a list of its pixels that are black.
fn frame(w: usize, h: usize, dark: &[(usize, usize)]) -> Vec<Vec<u8>> {
    let mut rows = vec![vec![255_u8; w * 3]; h];
    for &(x, y) in dark {
        rows[y][x * 3..x * 3 + 3].fill(0);
    }
    rows
}

fn add(o: &mut Overview, rows: &[Vec<u8>], at: [f64; 2], to_stage: [[f64; 2]; 2]) {
    let size = [(rows[0].len() / 3) as u32, rows.len() as u32];
    o.add(rows.iter().map(Vec::as_slice), size, at, to_stage);
}

/// The mean light of `o`'s pixel at `col`, `row`, in red, or none.
fn red(o: &Overview, col: usize, row: usize) -> Option<f64> {
    o.light()[row * o.size[0] + col].map(|p| p[0])
}

#[test]
fn a_pixels_middle_is_on_the_stage_from_the_overviews_own_corner() {
    let o = Overview::new(Rect::new(1_100.0, 560.0, 1_000.0, 500.0), 10.0).unwrap();
    assert_eq!(o.size, [10, 6]);
    assert_eq!(o.middle(0), [1_005.0, 505.0]);
    assert_eq!(o.middle(13), [1_035.0, 515.0]);
    assert_eq!(o.middle(59), [1_095.0, 555.0]);
}

#[test]
fn a_tiles_pixels_land_where_the_stage_and_the_geometry_put_them() {
    let rect = Rect::new(0.0, 0.0, 100.0, 100.0);
    let mut o = Overview::new(rect, 10.0).unwrap();
    assert_eq!(o.size, [10, 10]);
    // 4 × 4 pixels of 5 µm about (30, 50): from x 20 to 40, y 40 to 60. Its first pixel
    // black, at (22.5, 42.5), in the overview's pixel (2, 4) with three white ones.
    add(
        &mut o,
        &frame(4, 4, &[(0, 0)]),
        [30.0, 50.0],
        [[5.0, 0.0], [0.0, 5.0]],
    );
    assert_eq!(red(&o, 2, 4), Some(0.75));
    for (c, r) in [(3, 4), (2, 5), (3, 5)] {
        assert_eq!(red(&o, c, r), Some(1.0), "{c}, {r}");
    }
    assert_eq!(red(&o, 1, 4), None, "no frame reached it");
    assert_eq!(o.light().iter().flatten().count(), 4);
    // Turned a quarter: a pixel's columns go down the stage's y, its rows back along x. The
    // first pixel, (−1.5, −1.5) from the middle, lies at (30 + 7.5, 50 − 7.5).
    let mut turned = Overview::new(rect, 10.0).unwrap();
    add(
        &mut turned,
        &frame(4, 4, &[(0, 0)]),
        [30.0, 50.0],
        [[0.0, -5.0], [5.0, 0.0]],
    );
    assert_eq!(red(&turned, 3, 4), Some(0.75));
    assert_eq!(red(&turned, 2, 4), Some(1.0));
    assert_eq!(
        turned.light().iter().flatten().count(),
        4,
        "x 20 to 40, y 40 to 60"
    );
}

#[test]
fn a_tile_is_placed_from_the_overviews_own_corner_and_what_falls_before_it_left_out() {
    // 100 × 100 µm from (1,000, 2,000), its pixel 10 µm.
    let rect = Rect::new(1_000.0, 2_000.0, 1_100.0, 2_100.0);
    let mut o = Overview::new(rect, 10.0).unwrap();
    // 4 × 4 pixels, 5 µm across and 10 down, about (1,030, 2,050): its columns at x 1,022.5
    // to 1,037.5, in the overview's columns 2 and 3; its rows at y 2,035 to 2,065, each in a
    // row of its own, 3 to 6. Its first pixel black, with one white one in (2, 3).
    add(
        &mut o,
        &frame(4, 4, &[(0, 0)]),
        [1_030.0, 2_050.0],
        [[5.0, 0.0], [0.0, 10.0]],
    );
    assert_eq!(red(&o, 2, 3), Some(0.5));
    for (c, r) in [(2, 4), (3, 3), (2, 6), (3, 6)] {
        assert_eq!(red(&o, c, r), Some(1.0), "{c}, {r}");
    }
    assert_eq!(o.light().iter().flatten().count(), 8);
    // The same about (1,000, 2,050): its first two columns fall before the overview's first,
    // and are left out, not piled into it; its black pixel among them.
    let mut before = Overview::new(rect, 10.0).unwrap();
    add(
        &mut before,
        &frame(4, 4, &[(0, 0)]),
        [1_000.0, 2_050.0],
        [[5.0, 0.0], [0.0, 10.0]],
    );
    assert_eq!(red(&before, 0, 3), Some(1.0));
    assert_eq!(before.light().iter().flatten().count(), 4);
}

#[test]
fn overlapping_tiles_are_averaged_and_pixels_beyond_the_overview_left_out() {
    let mut o = Overview::new(Rect::new(0.0, 0.0, 20.0, 10.0), 10.0).unwrap();
    // A black tile and a white one over the same pixel: half the light.
    add(
        &mut o,
        &frame(2, 2, &[(0, 0), (1, 0), (0, 1), (1, 1)]),
        [5.0, 5.0],
        [[5.0, 0.0], [0.0, 5.0]],
    );
    add(
        &mut o,
        &frame(2, 2, &[]),
        [5.0, 5.0],
        [[5.0, 0.0], [0.0, 5.0]],
    );
    assert_eq!(red(&o, 0, 0), Some(0.5));
    // Half a tile beyond each edge, and one wholly beyond: only what falls within counts.
    add(
        &mut o,
        &frame(4, 2, &[]),
        [20.0, 5.0],
        [[5.0, 0.0], [0.0, 5.0]],
    );
    add(
        &mut o,
        &frame(2, 2, &[]),
        [-50.0, -50.0],
        [[5.0, 0.0], [0.0, 5.0]],
    );
    assert_eq!(red(&o, 1, 0), Some(1.0));
    assert_eq!(o.light().iter().flatten().count(), 2);
}

#[test]
fn the_glass_is_the_99th_percentile_and_the_density_is_against_it() {
    // 101 pixels from dark to bright: the 99th percentile is the 100th, 0.99.
    let light: Vec<Option<[f64; 3]>> = (0..=100)
        .map(|i| Some([f64::from(i) / 100.0, 0.5, 0.25]))
        .chain([None])
        .collect();
    let g = glass(&light).unwrap();
    assert_eq!(g, [0.99, 0.5, 0.25]);
    // The glass's own light, a tenth of it, none, more than it, and nothing reached.
    let pixels = [
        Some(g),
        Some(g.map(|v| v / 10.0)),
        Some([0.0; 3]),
        Some([1.0; 3]),
        None,
    ];
    let d = densities(&pixels, g);
    for (found, wanted) in d.iter().zip([0.0, 1.0, 3.0, 0.0, 0.0]) {
        assert!(close(f64::from(*found), wanted, 1e-6), "{d:?}");
    }
    assert_eq!(d[0].to_bits(), 0.0_f32.to_bits(), "not −0");
    // The glass white in the picture, and white where nothing reached.
    let picture = overview::picture(&pixels, g);
    assert_eq!(&picture[..3], &[255; 3]);
    assert_eq!(&picture[12..], &[255; 3]);
    assert_eq!(picture[6], 0);
    // Nothing reached, or too dark for glass: refused.
    assert!(glass(&[None]).unwrap_err().contains("no frame"));
    let e = glass(&[Some([0.5, 0.0, 0.5])]).unwrap_err();
    assert!(e.contains("too dark for glass"), "{e}");
    let least = overview::LEAST_LIGHT;
    assert_eq!(
        glass(&[Some([least; 3])]),
        Ok([least; 3]),
        "as dark as glass may be"
    );
}

#[test]
fn otsus_level_splits_two_classes_and_never_falls_below_its_floor() {
    // Glass about 0.02 and tissue about 0.4, three to one.
    let mut values: Vec<f32> = (0..300)
        .map(|i| 0.01 + 0.02 * (i % 3) as f32 / 2.0)
        .collect();
    values.extend((0..100).map(|i| 0.35 + 0.1 * (i % 5) as f32 / 4.0));
    let at = otsu(&values);
    assert!(at > 0.03 && at < 0.35, "{at}");
    assert_eq!(values.iter().filter(|&&v| v > at).count(), 100);
    assert_eq!(level(&values, 0.5), 0.5, "the floor");
    // Glass alone: Otsu splits its noise, but the floor finds nothing.
    let glass: Vec<f32> = (0..300).map(|i| 0.002 * (i % 10) as f32).collect();
    assert!(otsu(&glass) < 0.02);
    let floor = level(&glass, 0.05);
    assert!(glass.iter().all(|&v| v <= floor));
    // One value, or nothing at all: nothing above.
    assert_eq!(otsu(&[0.3; 10]), 0.3);
    assert_eq!(otsu(&[0.0; 10]), 0.0);
    assert_eq!(otsu(&[]), 0.0);
}

/// Otsu's level the long way: at each edge between bins, the two classes' sizes and means
/// counted afresh; the first edge that most separates them.
fn otsu_by_search(values: &[f32]) -> f32 {
    let most = values.iter().copied().fold(0.0_f32, f32::max);
    let width = most / BINS as f32;
    let bin = |v: f32| ((v / width) as usize).min(BINS - 1);
    let mut best = (f64::NEG_INFINITY, BINS - 1);
    for edge in 1..BINS {
        let (below, above): (Vec<usize>, Vec<usize>) =
            values.iter().map(|&v| bin(v)).partition(|&b| b < edge);
        if below.is_empty() || above.is_empty() {
            continue;
        }
        let mean = |c: &[usize]| c.iter().sum::<usize>() as f64 / c.len() as f64;
        let (w0, w1) = (below.len() as f64, above.len() as f64);
        let between = w0 * w1 * (mean(&below) - mean(&above)).powi(2);
        if between > best.0 {
            best = (between, edge - 1);
        }
    }
    (best.1 + 1) as f32 * width
}

#[test]
fn otsus_level_is_the_long_ways_on_classes_near_and_far() {
    // Three classes of 500, 120 and 300 about 0.02, 0.15 and 0.4, and two that overlap.
    let mut x = 0x2545_f491_4f6c_dd1d_u64;
    let mut noise = move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x >> 40) as f32 / (1_u64 << 24) as f32 - 0.5
    };
    let mut three: Vec<f32> = Vec::new();
    for (n, mean, spread) in [(500, 0.02, 0.02), (120, 0.15, 0.05), (300, 0.4, 0.1)] {
        three.extend((0..n).map(|_| (mean + spread * noise()).max(0.0)));
    }
    let overlap: Vec<f32> = (0..400)
        .map(|i| if i % 4 == 0 { 0.3 } else { 0.2 } + 0.2 * noise())
        .collect();
    // Two values a bin apart: they split, though their classes' separation is 1.
    let two = [254.5 / 256.0, 1.0];
    for values in [&three[..], &overlap[..], &two[..]] {
        assert_eq!(otsu(values), otsu_by_search(values), "{:?}", &values[..2]);
    }
    assert_eq!(otsu(&two), 255.0 / 256.0);
}

/// A mask from rows of `#` and `.`.
fn mask(rows: &[&str]) -> (Vec<bool>, [usize; 2]) {
    let size = [rows[0].len(), rows.len()];
    (
        rows.iter()
            .flat_map(|r| r.chars().map(|c| c == '#'))
            .collect(),
        size,
    )
}

fn shown(m: &[bool], [w, _]: [usize; 2]) -> Vec<String> {
    m.chunks(w)
        .map(|r| r.iter().map(|&t| if t { '#' } else { '.' }).collect())
        .collect()
}

/// A mask `width` × `height` of pseudo-random pixels, about `share` of them tissue.
fn scattered([width, height]: [usize; 2], share: f64, seed: u64) -> Vec<bool> {
    let mut x = seed.max(1);
    (0..width * height)
        .map(|_| {
            // xorshift64 (Marsaglia, 2003).
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 11) as f64 / (1_u64 << 53) as f64 <= share
        })
        .collect()
}

#[test]
fn the_distances_are_the_nearest_pixels_squared_as_a_search_finds_them() {
    for (size, share, seed) in [([23, 17], 0.1, 1), ([1, 9], 0.3, 2), ([31, 4], 0.02, 3)] {
        let m = scattered(size, share, seed);
        for of in [true, false] {
            let found = distances(&m, size, of);
            for (i, &d) in found.iter().enumerate() {
                let (c, r) = ((i % size[0]) as f64, (i / size[0]) as f64);
                let nearest = (0..m.len())
                    .filter(|&j| m[j] == of)
                    .map(|j| {
                        let (cj, rj) = ((j % size[0]) as f64, (j / size[0]) as f64);
                        (c - cj).powi(2) + (r - rj).powi(2)
                    })
                    .fold(f64::INFINITY, f64::min);
                let far = (size[0] * size[0] + size[1] * size[1]) as f64;
                if nearest.is_finite() {
                    assert_eq!(d, nearest, "{size:?} {of} at {i}");
                } else {
                    assert!(d > far, "{size:?} {of} at {i}: none, {d}");
                }
            }
        }
    }
    // None to be near: every distance more than any on the mask.
    let none = distances(&[false; 12], [4, 3], true);
    assert!(none.iter().all(|&d| d > 25.0), "{none:?}");
}

/// `mask` closed by a disc of `radius` the long way, on glass that goes on beyond its edge.
fn closed_by_search(mask: &[bool], [width, height]: [usize; 2], radius: f64) -> Vec<bool> {
    let r2 = radius * radius;
    let reach = radius.floor() as isize;
    let disc: Vec<(isize, isize)> = (-reach..=reach)
        .flat_map(|dy| (-reach..=reach).map(move |dx| (dx, dy)))
        .filter(|&(dx, dy)| (dx * dx + dy * dy) as f64 <= r2)
        .collect();
    let (w, h) = (width as isize, height as isize);
    let tissue = |c: isize, r: isize| {
        (0..w).contains(&c) && (0..h).contains(&r) && mask[(r * w + c) as usize]
    };
    let dilated = |c: isize, r: isize| disc.iter().any(|&(dx, dy)| tissue(c + dx, r + dy));
    (0..h)
        .flat_map(|r| (0..w).map(move |c| (c, r)))
        .map(|(c, r)| disc.iter().all(|&(dx, dy)| dilated(c + dx, r + dy)))
        .collect()
}

#[test]
fn closing_fills_gaps_and_bays_narrower_than_its_disc_and_loses_no_tissue() {
    let closed = |rows: &[&str], radius: f64| {
        let (mut m, size) = mask(rows);
        close_by(&mut m, size, radius);
        shown(&m, size)
    };
    // A disc of 1.5 is 3 × 3. A gap of 2 is closed; one of 3 isn't. Each block is a pixel
    // from the edge, and stays one: beyond it is glass.
    let gaps = [
        ".............",
        ".##..##...##.",
        ".##..##...##.",
        ".##..##...##.",
        ".............",
    ];
    assert_eq!(
        closed(&gaps, 1.5),
        [
            ".............",
            ".######...##.",
            ".######...##.",
            ".######...##.",
            ".............",
        ]
    );
    // A bay 2 wide is filled; one 3 wide isn't.
    let narrow = [
        "........", ".##..##.", ".##..##.", ".######.", ".######.", "........",
    ];
    assert_eq!(
        closed(&narrow, 1.5),
        [
            "........", ".######.", ".######.", ".######.", ".######.", "........",
        ]
    );
    let wide = [
        ".........",
        ".##...##.",
        ".##...##.",
        ".#######.",
        ".........",
    ];
    assert_eq!(closed(&wide, 1.5), wide);
    assert_eq!(closed(&narrow, 0.0), narrow, "no disc, no change");
    assert_eq!(
        closed(&["...."; 3], 3.0),
        ["...."; 3],
        "no tissue, none made"
    );
    // Against the long way, at radii whole and not, on masks scattered thin and thick: the
    // same, and every pixel of tissue kept.
    for (n, radius) in [1.0, 1.5, 2.5, 3.2, 6.0].into_iter().enumerate() {
        for (share, seed) in [(0.05, 7), (0.3, 11), (0.6, 13)] {
            let size = [29, 21];
            let m = scattered(size, share, seed + n as u64);
            let mut fast = m.clone();
            close_by(&mut fast, size, radius);
            assert_eq!(
                shown(&fast, size),
                shown(&closed_by_search(&m, size, radius), size),
                "radius {radius}, share {share}"
            );
            assert!(m.iter().zip(&fast).all(|(&a, &b)| !a || b), "tissue lost");
        }
    }
}

#[test]
fn holes_are_filled_up_to_their_size_4_connected_and_not_at_the_edge() {
    let rows = [
        "########..",
        "#..###.#..",
        "#..##.##..",
        "########..",
        "#.#######.",
        "##########",
        "..........",
    ];
    let (m, size) = mask(&rows);
    // A hole of 4; a diagonal pair, 4-connected two holes of 1; and a hole of 1. The glass at
    // the right and the bottom touches the edge, so is no hole at any size.
    let filled = |most: f64| {
        let mut m = m.clone();
        fill_holes(&mut m, size, most);
        shown(&m, size)
    };
    let all = [
        "########..",
        "########..",
        "########..",
        "########..",
        "#########.",
        "##########",
        "..........",
    ];
    assert_eq!(filled(4.0), all);
    assert_eq!(filled(100.0), all);
    let small = [
        "########..",
        "#..#####..",
        "#..#####..",
        "########..",
        "#########.",
        "##########",
        "..........",
    ];
    assert_eq!(filled(3.0), small);
    assert_eq!(filled(1.0), small, "the diagonal pair are two holes of 1");
    assert_eq!(filled(0.0), rows);
}

#[test]
fn specks_smaller_than_their_size_are_removed_8_connected() {
    let rows = ["#.....##", ".#....##", "........", "...#...."];
    let (m, size) = mask(&rows);
    // The diagonal pair is one part of 2, 8-connected: removed below 3, kept at 2.
    let mut below3 = m.clone();
    remove_specks(&mut below3, size, 3.0);
    assert_eq!(
        shown(&below3, size),
        ["......##", "......##", "........", "........"]
    );
    let mut below2 = m.clone();
    remove_specks(&mut below2, size, 2.0);
    assert_eq!(
        shown(&below2, size),
        ["#.....##", ".#....##", "........", "........"]
    );
    let mut kept = m.clone();
    remove_specks(&mut kept, size, 1.0);
    assert_eq!(kept, m);
}

#[test]
fn parts_are_labelled_with_their_boxes_4_or_8_connected() {
    let (m, size) = mask(&["#..#", ".#.#", "...#"]);
    let (labels, eight) = parts(&m, size, true, true);
    assert_eq!(eight.len(), 2);
    assert_eq!(
        eight[0],
        Part {
            pixels: 2,
            cols: [0, 2],
            rows: [0, 2]
        }
    );
    assert_eq!(
        eight[1],
        Part {
            pixels: 3,
            cols: [3, 4],
            rows: [0, 3]
        }
    );
    assert_eq!(labels, [1, 0, 0, 2, 0, 1, 0, 2, 0, 0, 0, 2]);
    let (_, four) = parts(&m, size, true, false);
    assert_eq!(four.len(), 3);
    assert!(
        eight[1].at_edge(size)
            && !Part {
                pixels: 1,
                cols: [1, 2],
                rows: [1, 2]
            }
            .at_edge(size)
    );
    let (_, glass) = parts(&m, size, false, false);
    assert_eq!(glass.iter().map(|p| p.pixels).sum::<usize>(), 7);
}

#[test]
fn a_part_is_at_the_edge_when_it_touches_any_one_of_the_four() {
    let size = [10, 8];
    for (cols, rows, at) in [
        ([0, 2], [3, 5], true),
        ([3, 5], [0, 2], true),
        ([8, 10], [3, 5], true),
        ([3, 5], [6, 8], true),
        ([1, 9], [1, 7], false),
    ] {
        let part = Part {
            pixels: 4,
            cols,
            rows,
        };
        assert_eq!(part.at_edge(size), at, "{cols:?}, {rows:?}");
    }
}

/// The parts of `mask` the other way: every pair of neighbours that are both `of` joined, by
/// union and find; each part's pixels and box, in the order of its first pixel.
fn parts_by_union(mask: &[bool], [w, h]: [usize; 2], of: bool, eight: bool) -> Vec<Part> {
    let mut root: Vec<usize> = (0..mask.len()).collect();
    fn find(root: &mut [usize], mut i: usize) -> usize {
        while root[i] != i {
            root[i] = root[root[i]];
            i = root[i];
        }
        i
    }
    let mut join = |a: usize, b: usize| {
        let (ra, rb) = (find(&mut root, a), find(&mut root, b));
        root[ra.max(rb)] = ra.min(rb);
    };
    for r in 0..h {
        for c in 0..w {
            let i = r * w + c;
            if mask[i] != of {
                continue;
            }
            let mut ahead = vec![(c + 1 < w).then(|| i + 1), (r + 1 < h).then(|| i + w)];
            if eight {
                ahead.push((c + 1 < w && r + 1 < h).then(|| i + w + 1));
                ahead.push((c > 0 && r + 1 < h).then(|| i + w - 1));
            }
            for j in ahead.into_iter().flatten() {
                if mask[j] == of {
                    join(i, j);
                }
            }
        }
    }
    let mut found: Vec<(usize, Part)> = Vec::new();
    for (i, &m) in mask.iter().enumerate() {
        if m != of {
            continue;
        }
        let (c, r, top) = (i % w, i / w, find(&mut root, i));
        match found.iter_mut().find(|(t, _)| *t == top) {
            Some((_, p)) => {
                p.pixels += 1;
                p.cols = [p.cols[0].min(c), p.cols[1].max(c + 1)];
                p.rows = [p.rows[0].min(r), p.rows[1].max(r + 1)];
            }
            None => found.push((
                top,
                Part {
                    pixels: 1,
                    cols: [c, c + 1],
                    rows: [r, r + 1],
                },
            )),
        }
    }
    found.into_iter().map(|(_, p)| p).collect()
}

#[test]
fn parts_are_the_same_found_by_union_on_masks_thin_and_thick() {
    for (n, share) in [0.2, 0.45, 0.6, 0.8].into_iter().enumerate() {
        let size = [23, 19];
        let m = scattered(size, share, 31 + n as u64);
        for (of, eight) in [(true, true), (true, false), (false, true), (false, false)] {
            let (labels, found) = parts(&m, size, of, eight);
            assert_eq!(
                found,
                parts_by_union(&m, size, of, eight),
                "{share} {of} {eight}"
            );
            for (i, &l) in labels.iter().enumerate() {
                assert_eq!(l == 0, m[i] != of, "{share} {of} {eight} at {i}");
            }
        }
    }
}

#[test]
fn regions_are_boxes_grown_by_the_margin_and_merged_where_they_meet() {
    let part = |cols, rows, pixels| Part { pixels, cols, rows };
    let within = Rect::new(0.0, 0.0, 1_000.0, 1_000.0);
    let found = regions(
        &[
            part([10, 20], [10, 20], 80),
            // 5 pixels right of the first: 50 µm apart, within two margins of 30.
            part([25, 30], [12, 18], 20),
            // Far below: a region of its own, grown beyond the rectangle's edge and kept in.
            part([0, 5], [95, 100], 25),
        ],
        [0.0, 0.0],
        10.0,
        30.0,
        within,
    );
    assert_eq!(found.len(), 2, "{found:?}");
    assert_eq!(
        found[0].rect,
        Rect {
            x: [70.0, 330.0],
            y: [70.0, 230.0]
        }
    );
    assert_eq!(found[0].tissue_um2, 100.0 * 100.0);
    assert_eq!(
        found[1].rect,
        Rect {
            x: [0.0, 80.0],
            y: [920.0, 1_000.0]
        }
    );
    // With no margin, the two above don't meet.
    assert_eq!(
        regions(
            &[part([10, 20], [10, 20], 80), part([25, 30], [12, 18], 20)],
            [0.0, 0.0],
            10.0,
            0.0,
            within
        )
        .len(),
        2
    );
    // Three in a row, each touching the next once grown: one.
    let chain = [
        part([0, 10], [0, 1], 10),
        part([20, 30], [0, 1], 10),
        part([40, 50], [0, 1], 10),
    ];
    let one = regions(&chain, [0.0, 0.0], 1.0, 5.0, within);
    assert_eq!(one.len(), 1, "{one:?}");
    assert_eq!(one[0].rect.x, [0.0, 55.0]);
}

fn params(more: serde_json::Value) -> OverviewParams {
    let mut p = json!({ "project": "p", "name": "overview", "x0": 0.0, "y0": 0.0, "x1": 1_000.0, "y1": 800.0 });
    p.as_object_mut()
        .unwrap()
        .extend(more.as_object().unwrap().clone());
    serde_json::from_value(p).unwrap()
}

#[test]
fn its_parameters_default_and_are_refused_out_of_range() {
    let p = params(json!({}));
    assert_eq!(
        (p.binning, p.overlap, p.pixel_um, p.least),
        (2, 0.05, 10.0, 0.05)
    );
    assert_eq!(
        (p.close_um, p.holes_um2, p.smallest_um2, p.margin_um),
        (50.0, 100_000.0, 10_000.0, 100.0)
    );
    assert_eq!((p.z, p.exposure_ms, p.settle_ms), (None, None, None));
    assert_eq!(
        (p.focus_points, p.focus_inset_um, p.focus_range),
        (16, 100.0, None)
    );
    p.check().unwrap();
    params(json!({ "focus_points": 100, "focus_inset_um": 5_000.0, "focus_range": 20.0 }))
        .check()
        .unwrap();
    params(json!({ "exposure_ms": 10.0, "settle_ms": 0.0, "close_um": 500.0 }))
        .check()
        .unwrap();
    for (more, said) in [
        (json!({ "binning": 0 }), "binning is 1 to 8"),
        (json!({ "binning": 9 }), "binning is 1 to 8"),
        (json!({ "overlap": 0.6 }), "overlap is 0 to 0.5"),
        (json!({ "pixel_um": 0.5 }), "pixel is 1 to 100"),
        (json!({ "least": -0.1 }), "least density is 0 to 3"),
        (json!({ "close_um": 600.0 }), "closing's radius is 0 to 500"),
        (json!({ "holes_um2": -1.0 }), "holes' size"),
        (json!({ "smallest_um2": 2e8 }), "smallest part's size"),
        (json!({ "margin_um": 6_000.0 }), "margin is 0 to 5000"),
        (json!({ "exposure_ms": 0.0 }), "exposure is more than 0 ms"),
        (json!({ "settle_ms": -1.0 }), "settle is 0 ms or more"),
        (json!({ "focus_points": 101 }), "focus points are 0 to 100"),
        (
            json!({ "focus_inset_um": -1.0 }),
            "focus points' inset is 0 to 5000",
        ),
        (
            json!({ "focus_inset_um": 5_001.0 }),
            "focus points' inset is 0 to 5000",
        ),
        (
            json!({ "focus_range": 0.0 }),
            "focus range is more than 0 and at most 20",
        ),
        (
            json!({ "focus_range": 20.5 }),
            "focus range is more than 0 and at most 20",
        ),
        (json!({ "x1": 0.0 }), "it has no area"),
        (
            json!({ "x1": 100_000.0, "y1": 75_000.0, "pixel_um": 10.0 }),
            "a larger pixel",
        ),
    ] {
        let e = params(more.clone()).check().unwrap_err();
        assert!(e.contains(said), "{more}: {e}");
    }
    let e = serde_json::from_value::<OverviewParams>(json!({ "project": "p" })).unwrap_err();
    assert!(e.to_string().contains("missing field"), "{e}");
}

#[test]
fn the_tissue_of_an_overview_is_found_with_its_hole_filled_and_its_speck_gone() {
    // 400 × 300 µm at 10 µm: glass, a block of tissue of 150 × 100 µm with a hole of one
    // pixel, and a speck of one pixel far from it, all drawn as one frame of 10 µm pixels.
    let rect = Rect::new(0.0, 0.0, 400.0, 300.0);
    let mut o = Overview::new(rect, 10.0).unwrap();
    let mut rows = frame(40, 30, &[]);
    let stain = |rows: &mut Vec<Vec<u8>>, x: usize, y: usize| {
        rows[y][x * 3..x * 3 + 3].copy_from_slice(&[150, 90, 160])
    };
    for y in 5..15 {
        for x in 5..20 {
            if (x, y) != (10, 10) {
                stain(&mut rows, x, y);
            }
        }
    }
    stain(&mut rows, 35, 25);
    add(&mut o, &rows, [200.0, 150.0], [[10.0, 0.0], [0.0, 10.0]]);
    let p = params(json!({
        "close_um": 0.0, "holes_um2": 100.0, "smallest_um2": 200.0, "margin_um": 20.0,
    }));
    let found = find(&o, &p, rect).unwrap();
    // Glass and stain, nothing between: Otsu's first edge, below the floor.
    assert_eq!(found.level, 0.05);
    let tissue: Vec<usize> = (0..found.mask.len()).filter(|&i| found.mask[i]).collect();
    assert_eq!(
        tissue.len(),
        150,
        "the block with its hole filled, no speck"
    );
    assert!(found.mask[10 * 40 + 10] && !found.mask[25 * 40 + 35]);
    assert!(close(found.share, 150.0 / 1_200.0, 1e-12));
    assert_eq!(found.regions.len(), 1);
    assert_eq!(
        found.regions[0].rect,
        Rect {
            x: [30.0, 220.0],
            y: [30.0, 170.0]
        }
    );
    assert_eq!(found.regions[0].tissue_um2, 15_000.0);
    assert_eq!(found.glass, [1.0; 3]);
    assert_eq!(found.picture.len(), 1_200 * 3);
}

#[test]
fn the_tissue_is_closed_by_its_disc_before_its_holes_are_filled() {
    // 300 × 200 µm at 10 µm: two blocks of tissue 50 µm square, 20 µm apart.
    let rect = Rect::new(0.0, 0.0, 300.0, 200.0);
    let mut o = Overview::new(rect, 10.0).unwrap();
    let mut rows = frame(30, 20, &[]);
    for row in &mut rows[5..10] {
        for x in (5..10).chain(12..17) {
            row[x * 3..x * 3 + 3].copy_from_slice(&[150, 90, 160]);
        }
    }
    add(&mut o, &rows, [150.0, 100.0], [[10.0, 0.0], [0.0, 10.0]]);
    let gap = |close_um: f64| {
        let p = params(json!({ "close_um": close_um, "smallest_um2": 0.0, "margin_um": 0.0 }));
        let found = find(&o, &p, rect).unwrap();
        let tissue = found.mask.iter().filter(|&&m| m).count();
        (
            (10..12).all(|x| found.mask[7 * 30 + x]),
            tissue,
            found.regions.len(),
        )
    };
    // A disc of 1.5 pixels is 3 × 3: the gap of 2 closed, 5 rows of it.
    assert_eq!(gap(15.0), (true, 60, 1));
    assert_eq!(gap(0.0), (false, 50, 2));
    assert_eq!(
        gap(9.0),
        (false, 50, 2),
        "a disc of 0.9 pixels is the pixel alone"
    );
}

#[test]
fn the_tissues_sizes_are_through_the_pixels_area_and_its_level_is_glass() {
    // 200 × 200 µm at 10 µm: a block of 8 × 8 pixels with a hole of 2, and a speck of 3.
    let rect = Rect::new(0.0, 0.0, 200.0, 200.0);
    let mut o = Overview::new(rect, 10.0).unwrap();
    let mut rows = frame(20, 20, &[]);
    let stain = |rows: &mut Vec<Vec<u8>>, x: usize, y: usize| {
        rows[y][x * 3..x * 3 + 3].copy_from_slice(&[150, 90, 160])
    };
    for y in 2..10 {
        for x in 2..10 {
            if y != 5 || !(5..7).contains(&x) {
                stain(&mut rows, x, y);
            }
        }
    }
    for x in 14..17 {
        stain(&mut rows, x, 15);
    }
    add(&mut o, &rows, [100.0, 100.0], [[10.0, 0.0], [0.0, 10.0]]);
    let found = |more: serde_json::Value| {
        let mut p = json!({ "close_um": 0.0, "margin_um": 0.0 });
        p.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        find(&o, &params(p), rect).unwrap()
    };
    let count = |f: &crate::Found| f.mask.iter().filter(|&&m| m).count();
    // A pixel is 100 µm²: a hole of 2 is 200, a speck of 3 is 300.
    let kept = found(json!({ "holes_um2": 100.0, "smallest_um2": 300.0 }));
    assert_eq!(count(&kept), 62 + 3, "the hole left, the speck kept");
    let gone = found(json!({ "holes_um2": 200.0, "smallest_um2": 301.0 }));
    assert_eq!(count(&gone), 64, "the hole filled, the speck removed");
    // The stain's own density as the floor: the level is it, and a pixel at the level is glass.
    let d = densities(&o.light(), kept.glass)[2 * 20 + 2];
    let at = found(json!({ "least": f64::from(d), "smallest_um2": 0.0 }));
    assert_eq!(at.level, d);
    assert_eq!(count(&at), 0);
    let below = found(json!({ "least": f64::from(d) * 0.999, "smallest_um2": 0.0 }));
    assert_eq!(count(&below), 64 + 3);
}
