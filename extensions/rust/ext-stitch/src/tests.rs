//! The stitching's tests, on synthetic tiles.

use crate::synthetic::{GLASS, Grid, Random, Scene};
use crate::*;

/// A slide of tissue all over.
fn tissue() -> Scene {
    Scene::new([700.0, 500.0], 3.0, &mut Random::new(7))
}

/// A slide of glass alone.
fn glass() -> Scene {
    Scene::new([700.0, 500.0], 0.0, &mut Random::new(7))
}

/// Two tiles of `size` from `scene`, with noise of 0.02: the first truly at (100, 100), the
/// second `truth` from it. The stage says the second is `stage` from the first.
fn two(
    scene: &Scene,
    size: [usize; 2],
    truth: [f64; 2],
    stage: [f64; 2],
    seed: u64,
) -> (Tile, Tile) {
    let at = [100.0, 100.0];
    let mut random = Random::new(seed);
    let first = Tile {
        picture: scene.tile(at, size, 0.02, &mut random),
        expected: at,
    };
    let second = Tile {
        picture: scene.tile(
            [at[0] + truth[0], at[1] + truth[1]],
            size,
            0.02,
            &mut random,
        ),
        expected: [at[0] + stage[0], at[1] + stage[1]],
    };
    (first, second)
}

/// How far `found` is from `truth`, along the worse axis.
fn off(found: [f64; 2], truth: [f64; 2]) -> f64 {
    (found[0] - truth[0]).abs().max((found[1] - truth[1]).abs())
}

/// The most a shift over tissue may be off, in pixels: the phase's aim.
const WITHIN: f64 = 0.25;

#[test]
fn a_whole_shift_is_found_and_kept() {
    // Side by side, overlapping by 64 pixels: the stage 3 pixels off across, 2 down.
    let truth = [159.0, -2.0];
    let (a, b) = two(&tissue(), [220, 160], truth, [156.0, 0.0], 1);
    let s = shift(&a, &b, &Options::default()).expect("a shift");
    assert!(
        off(s.shift, truth) < WITHIN,
        "{:?} against {truth:?}",
        s.shift
    );
    assert!(s.kept && s.confidence > 0.5, "{s:?}");
}

#[test]
fn a_fraction_of_a_pixel_is_found_with_noise() {
    // Across and down, each a different fraction; side by side, and one above the other.
    let scene = tissue();
    for (k, f) in [0.1, 0.25, 0.4, 0.5, 0.6, 0.75, 0.9]
        .into_iter()
        .enumerate()
    {
        for (stage, truth) in [
            ([156.0, 0.0], [159.0 + f, -2.0 - f / 2.0]),
            ([0.0, 96.0], [-3.0 + f / 2.0, 93.0 - f]),
        ] {
            let (a, b) = two(&scene, [220, 160], truth, stage, k as u64);
            let s = shift(&a, &b, &Options::default()).expect("a shift");
            assert!(
                off(s.shift, truth) < WITHIN,
                "{:?} against {truth:?}",
                s.shift
            );
            assert!(s.kept, "{s:?}");
        }
    }
}

#[test]
fn a_shift_past_the_radius_is_not_found() {
    // The stage is 20 pixels off across.
    let truth = [160.0, 3.0];
    let (a, b) = two(&tissue(), [200, 120], truth, [140.0, 0.0], 2);
    let near = Options {
        radius: 10.0,
        ..Options::default()
    };
    let s = shift(&a, &b, &near).expect("a shift");
    assert!(
        off(s.shift, truth) > 1.0,
        "{:?} found past the radius",
        s.shift
    );
    assert!(!s.kept, "{s:?}");
    let far = Options {
        radius: 25.0,
        ..Options::default()
    };
    let s = shift(&a, &b, &far).expect("a shift");
    assert!(
        off(s.shift, truth) < WITHIN && s.kept,
        "{s:?} against {truth:?}"
    );
}

#[test]
fn glass_is_dropped_and_a_blank_overlap_has_no_shift() {
    for (stage, truth) in [([156.0, 0.0], [159.0, -2.0]), ([0.0, 96.0], [-3.0, 93.0])] {
        let (a, b) = two(&glass(), [220, 160], truth, stage, 3);
        let s = shift(&a, &b, &Options::default()).expect("noise has detail");
        assert!(!s.kept && s.confidence < 0.2, "{s:?}");
    }
    // Without noise, glass shows nothing at all.
    let blank = |expected| Tile {
        picture: glass().tile([0.0, 0.0], [160, 120], 0.0, &mut Random::new(1)),
        expected,
    };
    assert_eq!(
        shift(
            &blank([0.0, 0.0]),
            &blank([120.0, 0.0]),
            &Options::default()
        ),
        None
    );
}

#[test]
fn a_large_overlap_is_binned_first() {
    // 600 pixels down, searched first at 300: still to a fraction of a pixel.
    let scene = Scene::new([500.0, 900.0], 3.0, &mut Random::new(5));
    let binned = |radius: f64| Options {
        radius,
        longest: 300,
        ..Options::default()
    };
    let truth = [124.3, 6.6];
    let (a, b) = two(&scene, [160, 600], truth, [120.0, 0.0], 4);
    let s = shift(&a, &b, &binned(64.0)).expect("a shift");
    assert!(
        off(s.shift, truth) < WITHIN && s.kept,
        "{s:?} against {truth:?}"
    );
    // 12.6 pixels down is past a radius of 5, binned or not; it is within one of 64.
    let truth = [124.3, 12.6];
    let (a, b) = two(&scene, [160, 600], truth, [120.0, 0.0], 4);
    let s = shift(&a, &b, &binned(5.0)).expect("a shift");
    assert!(
        off(s.shift, truth) > 1.0 && !s.kept,
        "{s:?} found past the radius"
    );
    let s = shift(&a, &b, &binned(64.0)).expect("a shift");
    assert!(
        off(s.shift, truth) < WITHIN && s.kept,
        "{s:?} against {truth:?}"
    );
}

#[test]
fn an_overlap_too_small_has_no_shift() {
    let scene = tissue();
    let options = Options::default();
    let across = |overlap: f64| {
        let stage = [100.0 - overlap, 0.0];
        let (a, b) = two(&scene, [100, 80], stage, stage, 1);
        shift(&a, &b, &options)
    };
    assert_eq!(across(15.0), None);
    assert!(across(16.0).is_some());
    let down = |overlap: f64| {
        let stage = [0.0, 80.0 - overlap];
        let (a, b) = two(&scene, [100, 80], stage, stage, 1);
        shift(&a, &b, &options)
    };
    assert_eq!(down(15.0), None);
    assert!(down(16.0).is_some());
}

#[test]
fn the_pairs_are_neighbours_along_a_side() {
    // 3 × 3 tiles of 100 × 80, overlapping by 10 %, each a little off.
    let frames: Vec<Frame> = (0..9)
        .map(|k| Frame {
            expected: [
                (k % 3) as f64 * 90.0 + (k % 2) as f64,
                (k / 3) as f64 * 72.0 - (k % 4) as f64,
            ],
            size: [100, 80],
        })
        .collect();
    let found: Vec<(usize, usize)> = pairs(&frames)
        .into_iter()
        .map(|p| (p.first, p.second))
        .collect();
    let across = [(0, 1), (1, 2), (3, 4), (4, 5), (6, 7), (7, 8)];
    let down = [(0, 3), (1, 4), (2, 5), (3, 6), (4, 7), (5, 8)];
    let mut expected: Vec<(usize, usize)> = across.into_iter().chain(down).collect();
    expected.sort();
    assert_eq!(found, expected);

    let frame = |x: f64, y: f64| Frame {
        expected: [x, y],
        size: [100, 80],
    };
    let is_pair = |a: Frame, b: Frame| !pairs(&[a, b]).is_empty();
    // Only at a corner.
    assert!(!is_pair(frame(0.0, 0.0), frame(90.0, 72.0)));
    // Along a side, by half the tile and by less.
    assert!(is_pair(frame(0.0, 0.0), frame(90.0, 40.0)));
    assert!(!is_pair(frame(0.0, 0.0), frame(90.0, 40.5)));
    assert!(is_pair(frame(0.0, 0.0), frame(50.0, 75.0)));
    assert!(!is_pair(frame(0.0, 0.0), frame(50.5, 75.0)));
    // Touching, without overlapping; and far apart.
    assert!(!is_pair(frame(0.0, 0.0), frame(100.0, 0.0)));
    assert!(!is_pair(frame(0.0, 0.0), frame(0.0, 80.0)));
    assert!(!is_pair(frame(0.0, 0.0), frame(500.0, 0.0)));
    // Tiles of two sizes: half of the smaller.
    let small = Frame {
        expected: [90.0, 20.0],
        size: [50, 40],
    };
    assert!(is_pair(frame(0.0, 0.0), small));
}

#[test]
fn over_a_scan_tissue_is_found_and_glass_dropped() {
    let grid = Grid {
        columns: 4,
        rows: 4,
        size: [384, 288],
        overlap: 0.25,
        stage_error: 5.0,
        tissue: 0.5,
        seed: 3,
        ..Grid::default()
    };
    let scan = grid.scan();
    let found = shifts(&scan.tiles, &Options::default());
    assert_eq!(found.len(), 24);
    let (mut over_tissue, mut over_glass) = (0, 0);
    for (pair, shift) in found {
        let truth = scan.true_shift(pair);
        let tissue = scan.tissue_between(pair);
        let kept = shift.filter(|s| s.kept);
        if tissue >= 0.25 {
            over_tissue += 1;
            let s = kept.unwrap_or_else(|| panic!("{pair:?}, over tissue, was dropped"));
            assert!(
                off(s.shift, truth) < WITHIN,
                "{pair:?}: {s:?} against {truth:?}"
            );
        } else if tissue == 0.0 {
            over_glass += 1;
            assert!(kept.is_none(), "{pair:?}, over glass, was kept: {shift:?}");
        }
    }
    assert!(
        over_tissue >= 4 && over_glass >= 4,
        "{over_tissue} over tissue, {over_glass} over glass"
    );
}

#[test]
fn over_a_scan_tiles_on_tissue_are_placed_and_a_wrong_pair_is_dropped() {
    let grid = Grid {
        columns: 4,
        rows: 4,
        size: [384, 288],
        overlap: 0.25,
        stage_error: 5.0,
        tissue: 0.5,
        seed: 3,
        ..Grid::default()
    };
    let scan = grid.scan();
    let options = Options::default();
    let mut found = shifts(&scan.tiles, &options);
    // A pair over tissue alone, made 15 pixels wrong across.
    let wrong = found
        .iter()
        .position(|(pair, s)| s.is_some_and(|s| s.kept) && scan.tissue_between(*pair) == 1.0)
        .expect("a pair over tissue");
    found[wrong].1.as_mut().expect("a shift").shift[0] += 15.0;
    let frames: Vec<Frame> = scan.tiles.iter().map(Tile::frame).collect();
    let placed = solve(&frames, &found, &options);
    assert!(
        matches!(placed.ties[wrong].fate, Fate::Missed { .. }),
        "{:?}",
        placed.ties[wrong]
    );

    let tissue = scan.tissue_by_tile(found.iter().map(|(pair, _)| *pair));
    let on_tissue: Vec<usize> = (0..16).filter(|&k| tissue[k] >= 0.25).collect();
    let on_glass: Vec<usize> = (0..16).filter(|&k| tissue[k] == 0.0).collect();
    assert!(on_tissue.len() >= 4 && !on_glass.is_empty(), "{tissue:?}");
    // The mosaic's common shift: the stage's average error over the tiles on tissue.
    let common = [0, 1].map(|k| {
        on_tissue
            .iter()
            .map(|&t| placed.places[t][k] - scan.truth[t][k])
            .sum::<f64>()
            / on_tissue.len() as f64
    });
    for &t in &on_tissue {
        let error = [0, 1].map(|k| placed.places[t][k] - scan.truth[t][k] - common[k]);
        assert!(error[0].hypot(error[1]) < 0.5, "tile {t}: {error:?}");
    }
    for &t in &on_glass {
        assert_eq!(placed.places[t], scan.tiles[t].expected, "tile {t}");
    }
    assert_eq!(place(&scan.tiles, &options).places.len(), 16);
}

#[test]
fn a_scan_is_the_same_for_one_seed() {
    let grid = Grid {
        columns: 2,
        rows: 2,
        size: [64, 48],
        ..Grid::default()
    };
    let (one, again) = (grid.scan(), grid.scan());
    assert_eq!(one.tiles, again.tiles);
    assert_eq!(one.truth, again.truth);
    let other = Grid { seed: 2, ..grid }.scan();
    assert_ne!(one.truth, other.truth);
    // Where the stage says, a step apart; where they truly are, near it.
    assert_eq!(grid.step(), [58.0, 43.0]);
    let step = one.tiles[1].expected[0] - one.tiles[0].expected[0];
    assert_eq!(step, 58.0);
    for (tile, truth) in one.tiles.iter().zip(&one.truth) {
        assert!(off(tile.expected, *truth) < 6.0 * grid.stage_error);
    }
}

#[test]
fn the_slide_is_glass_with_tissue_in_its_middle() {
    let scene = Scene::new([400.0, 300.0], 0.5, &mut Random::new(1));
    assert_eq!(scene.size(), [400.0, 300.0]);
    // Outside the slide, and far from the tissue: glass.
    assert_eq!(scene.at(-5.0, 10.0), GLASS);
    assert_eq!(scene.at(2.0, 2.0), GLASS);
    // In the tissue, darker.
    let mean = (0..400)
        .map(|k| scene.at(150.0 + (k % 20) as f64 * 5.0, 120.0 + (k / 20) as f64 * 3.0))
        .sum::<f32>()
        / 400.0;
    assert!(mean < GLASS - 0.05, "{mean}");
    assert_eq!(scene.tissue_in([180.0, 130.0], [40.0, 40.0]), 1.0);
    assert_eq!(scene.tissue_in([0.0, 0.0], [40.0, 40.0]), 0.0);
    let half = scene.tissue_in([200.0, 0.0], [200.0, 300.0]);
    assert!((half - 0.196).abs() < 0.02, "{half}");
}

#[test]
fn random_numbers_are_spread_as_they_should_be() {
    let mut random = Random::new(9);
    let n = 20_000;
    let normal: Vec<f64> = (0..n).map(|_| random.normal()).collect();
    let mean = normal.iter().sum::<f64>() / n as f64;
    let spread = (normal.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n as f64).sqrt();
    assert!(
        mean.abs() < 0.03 && (spread - 1.0).abs() < 0.03,
        "{mean} {spread}"
    );
    let uniform: Vec<f64> = (0..n).map(|_| random.between(2.0, 4.0)).collect();
    assert!(uniform.iter().all(|v| (2.0..4.0).contains(v)));
    let mean = uniform.iter().sum::<f64>() / n as f64;
    assert!((mean - 3.0).abs() < 0.03, "{mean}");
}

#[test]
fn a_picture_holds_a_value_for_each_pixel() {
    assert!(Picture::new(0, 3, vec![]).is_err());
    assert!(Picture::new(2, 2, vec![0.0; 3]).is_err());
    let p = Picture::new(3, 2, vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0]).expect("six values");
    assert_eq!((p.width(), p.height(), p.at(2, 1)), (3, 2, 6.0));
    assert_eq!(p.values().len(), 6);
}

#[test]
fn a_picture_is_cut_binned_and_moved() {
    // 0 1 2 3
    // 4 5 6 7
    // 8 9 10 11
    let p = Picture::new(4, 3, (0..12).map(|v| v as f32).collect()).expect("twelve values");
    assert_eq!(p.cut([1, 1], [2, 2]).values(), [5.0, 6.0, 9.0, 10.0]);
    // In 2 × 1 blocks; and 2 × 2, the last row dropped.
    assert_eq!(p.binned([2, 1]).values(), [0.5, 2.5, 4.5, 6.5, 8.5, 10.5]);
    assert_eq!(p.binned([2, 2]).values(), [2.5, 4.5]);
    assert_eq!(p.binned([1, 1]), p);
    // Half a pixel across: between each two; past the edge, the edge repeated.
    let moved = p.moved([0.5, 0.0]);
    assert_eq!(&moved.values()[..4], [0.5, 1.5, 2.5, 3.0]);
    // A pixel down and back across.
    assert_eq!(&p.moved([-1.0, 1.0]).values()[..4], [4.0, 4.0, 5.0, 6.0]);
    assert_eq!(&p.moved([0.25, 0.5]).values()[..2], [2.25, 3.25]);
}
