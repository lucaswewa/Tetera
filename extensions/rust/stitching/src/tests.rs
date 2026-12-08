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

#[test]
fn a_pairs_windows_give_the_same_shift_as_its_whole_tiles() {
    let grid = Grid {
        columns: 3,
        rows: 3,
        size: [384, 288],
        overlap: 0.25,
        stage_error: 5.0,
        tissue: 0.9,
        seed: 4,
        ..Grid::default()
    };
    let scan = grid.scan();
    // Binned first in tiles of more than 128, as larger tiles are past 1,024.
    for (radius, longest) in [(64.0, 1024), (64.0, 128), (400.0, 1024)] {
        let options = Options {
            radius,
            longest,
            ..Options::default()
        };
        let found = shifts(&scan.tiles, &options);
        assert_eq!(found.len(), 12);
        for (pair, whole) in found {
            let (a, b) = (&scan.tiles[pair.first], &scan.tiles[pair.second]);
            let [wa, wb] = windows(&a.frame(), &b.frame(), &options);
            let cut = |tile: &Tile, w: Window| Tile {
                picture: tile.picture.cut(w.at, w.size),
                expected: [0, 1].map(|k| tile.expected[k] + w.at[k] as f64),
            };
            let (whole, cut) = (
                whole.expect("a shift"),
                shift(&cut(a, wa), &cut(b, wb), &options).expect("a shift"),
            );
            let moved = [0, 1].map(|k| cut.shift[k] - wb.at[k] as f64 + wa.at[k] as f64);
            assert!(
                off(moved, whole.shift) < 1e-9,
                "{pair:?} at {radius}, {longest}"
            );
            assert_eq!(cut.confidence, whole.confidence);
            if radius == 64.0 {
                // Along the overlap, a window is it and the reach about it, not the tile.
                let across = pair.second == pair.first + 1 && pair.first / 3 == pair.second / 3;
                let k = usize::from(!across);
                for w in [wa, wb] {
                    assert!(w.size[k] < [384, 288][k] * 2 / 3, "{w:?} of {pair:?}");
                    assert_eq!(w.size[1 - k], [384, 288][1 - k], "{w:?} of {pair:?}");
                }
            }
        }
    }
}

#[test]
fn a_window_is_the_overlap_widened_by_the_searchs_reach() {
    // Tiles of 300 × 200, searched first in bins of 3 across and 2 down: the search reaches
    // the radius, two bins, a pixel for each of the two rounds, and one more past the overlap.
    // So 20 + 6 + 2 + 1 = 29 across, and 20 + 4 + 2 + 1 = 27 down.
    let options = Options {
        radius: 19.5,
        longest: 100,
        ..Options::default()
    };
    let frame = |x: f64, y: f64| Frame {
        expected: [x, y],
        size: [300, 200],
    };
    let first = frame(1_000.0, 1_000.0);
    let window = |at: [usize; 2], size: [usize; 2]| Window { at, size };
    for (second, want) in [
        // To the right by 240, and 3 down: the first's last 60 across and 29 more.
        (
            frame(1_240.0, 1_003.0),
            [window([211, 0], [89, 200]), window([0, 0], [89, 200])],
        ),
        // To the left, as a snake's row goes back, and 4 up.
        (
            frame(760.0, 996.0),
            [window([0, 0], [89, 200]), window([211, 0], [89, 200])],
        ),
        // Below by 160, and 5 to the right: the first's last 40 down and 27 more.
        (
            frame(1_005.0, 1_160.0),
            [window([0, 133], [300, 67]), window([0, 0], [300, 67])],
        ),
        // Above, a fraction rounded: by −160.4, so −160.
        (
            frame(1_000.0, 839.6),
            [window([0, 0], [300, 67]), window([0, 133], [300, 67])],
        ),
    ] {
        assert_eq!(windows(&first, &second, &options), want, "{second:?}");
    }
    // A radius as large as a tile: the whole of each.
    let wide = Options {
        radius: 300.0,
        ..options
    };
    let whole = window([0, 0], [300, 200]);
    assert_eq!(windows(&first, &frame(1_240.0, 1_003.0), &wide), [whole; 2]);
}

#[test]
fn a_colours_grey_weighs_green_twice_in_its_window() {
    use crate::mosaic::Colour;
    // 4 × 3: at (x, y), red 10x, green 20y + 1 and blue 40.
    let samples = (0..3u8)
        .flat_map(|y| (0..4u8).flat_map(move |x| [10 * x, 20 * y + 1, 40]))
        .collect();
    let colour = Colour::new(4, 3, samples).unwrap();
    assert_eq!((colour.size(), colour.bytes()), ([4, 3], 36));
    let grey = colour.grey(Window {
        at: [1, 1],
        size: [3, 2],
    });
    assert_eq!((grey.width(), grey.height()), (3, 2));
    let want: Vec<f32> = [(1, 1), (2, 1), (3, 1), (1, 2), (2, 2), (3, 2)]
        .map(|(x, y): (u8, u8)| (f32::from(10 * x) + 2.0 * f32::from(20 * y + 1) + 40.0) / 4.0)
        .to_vec();
    assert_eq!(grey.values(), want);
    assert!(Colour::new(4, 3, vec![0; 35]).is_err());
    assert!(Colour::new(0, 3, Vec::new()).is_err());
}

#[test]
fn the_stage_puts_each_tile_where_the_geometry_says() {
    use tetera_ext_sdk::instrument::{DatasetAbout, Geometry, Place, Position};
    let (cos, sin) = (30f64.to_radians().cos(), 30f64.to_radians().sin());
    let m = [[0.5 * cos, -0.5 * sin], [0.5 * sin, 0.5 * cos]];
    let at = |dx: f64, dy: f64| Place {
        position: Some(Position {
            x: 100.0 + m[0][0] * dx + m[0][1] * dy,
            y: 200.0 + m[1][0] * dx + m[1][1] * dy,
            z: 5.0,
        }),
        time_ms: 0.0,
        name: None,
    };
    let mut about = DatasetAbout {
        id: "d".into(),
        name: "scan".into(),
        frames: 3,
        width: 160,
        height: 120,
        bayer: None,
        bits: 12,
        pixel_size_um: 0.5,
        objective: None,
        each: vec![at(0.0, 0.0), at(150.0, 0.0), at(-20.0, 90.0)],
        geometry: Geometry {
            pixel_size_um: 0.5,
            width: 160,
            height: 120,
            angle_deg: 30.0,
            camera_to_stage: m,
            calibration: None,
        },
        plan: None,
    };
    let frames = crate::workflow::expected(&about).unwrap();
    let want = [[0.0, 0.0], [150.0, 0.0], [-20.0, 90.0]];
    for (frame, want) in frames.iter().zip(want) {
        assert!(off(frame.expected, want) < 1e-9, "{frame:?}");
        assert_eq!(frame.size, [160, 120]);
    }
    let why = |about: &DatasetAbout| match crate::workflow::expected(about) {
        Err(tetera_ext_sdk::Stop::Failed(why)) => why,
        other => panic!("{other:?}"),
    };
    about.each[2].position.as_mut().unwrap().y = f64::NAN;
    assert_eq!(why(&about), "tile 2 has no stage position");
    about.each[2].position = None;
    assert_eq!(why(&about), "tile 2 has no stage position");
    about.geometry.camera_to_stage = [[0.5, 1.0], [0.25, 0.5]];
    assert!(why(&about).contains("can't be undone"), "{}", why(&about));
    about.frames = 0;
    assert_eq!(why(&about), "dataset d has no tiles to stitch");
    // Tiles with no rows, or no columns, are none either.
    about.frames = 3;
    for size in [[160, 0], [0, 120]] {
        [about.width, about.height] = size;
        assert_eq!(why(&about), "dataset d has no tiles to stitch", "{size:?}");
    }
}

#[test]
fn feathering_weighs_a_pixel_by_its_distance_to_its_tiles_edge() {
    use crate::mosaic::weight;
    let size = [10, 6];
    assert_eq!(weight(0.0, 0.0, size), 0.5, "a corner");
    assert_eq!(weight(9.0, 3.0, size), 0.5, "the right edge");
    assert_eq!(weight(4.0, 5.0, size), 0.5, "the bottom edge");
    assert_eq!(
        weight(4.5, 2.5, size),
        3.0,
        "the middle: half the shorter side"
    );
    assert_eq!(weight(1.0, 2.5, size), 1.5, "nearer the left than the top");
    assert_eq!(weight(0.25, 2.5, size), 0.75, "between pixels");
    assert_eq!(weight(-0.75, 2.5, size), 0.0, "past the edge");
}

#[test]
fn a_bands_tiles_are_those_over_its_rows() {
    use crate::mosaic::Layout;
    // Moved so that the mosaic starts at (0, 0), by whole pixels.
    let places = [[-3.5, 10.0], [86.5, 10.5], [-3.5, 89.5], [86.5, 90.0]];
    let layout = Layout::new(&places, [100, 100]).unwrap();
    assert_eq!(
        layout.places,
        [[0.5, 0.0], [90.5, 0.5], [0.5, 79.5], [90.5, 80.0]]
    );
    assert_eq!(layout.size, [190, 180]);
    let rows: Vec<_> = (0..4).map(|i| layout.rows(i)).collect();
    assert_eq!(rows, [0..100, 1..100, 80..179, 80..180]);
    for (band, over) in [
        (0..1, vec![0]),
        (0..80, vec![0, 1]),
        (79..81, vec![0, 1, 2, 3]),
        (100..180, vec![2, 3]),
        (179..180, vec![3]),
        (180..200, vec![]),
    ] {
        assert_eq!(layout.over(&band), over, "{band:?}");
    }
    assert!(Layout::new(&[], [10, 10]).is_err());
    assert!(Layout::new(&[[f64::NAN, 0.0]], [10, 10]).is_err());
    // A band's rows, if not asked: whole chunks within 256 MiB, at least one.
    use crate::workflow::band_rows;
    assert_eq!(band_rows(1_000, None), 16_384);
    assert_eq!(band_rows(100_000, None), 512);
    assert_eq!(band_rows(100_000, Some(7)), 7);
}

#[test]
fn a_tile_a_hair_under_a_whole_pixel_reaches_no_pixel_past_its_own() {
    use crate::mosaic::{Band, Colour, Layout};
    // 108 less an ulp: its tile of 120 × 80 covers from 108 to 226 whole, but the sum of its
    // place and 119 rounds to 227, as it did in the histo scan's test (P3.09b′).
    let at = 108f64.next_down();
    assert_eq!(at + 119.0, 227.0);
    let layout = Layout::new(&[[0.0, 0.0], [at, at]], [120, 80]).unwrap();
    assert_eq!(layout.size, [227, 187]);
    assert_eq!(layout.rows(1), 108..187);
    // A band wider and taller than the tile reaches: it covers its own pixels, and no more.
    let tile = Colour::new(120, 80, vec![200; 120 * 80 * 3]).unwrap();
    let mut band = Band::new(100..190, 230);
    band.add(&tile, [at, at]);
    for (k, p) in band.pixels(0..230).chunks(3).enumerate() {
        let (x, y) = (k % 230, 100 + k / 230);
        let over = (108..227).contains(&x) && (108..187).contains(&y);
        assert_eq!(p[0], if over { 200 } else { 0 }, "at ({x}, {y})");
    }
}

#[test]
fn a_bands_regions_are_as_wide_as_a_region_may_be() {
    use crate::workflow::regions;
    use tetera_ext_sdk::artifact::MAX_REGION_BYTES;
    for (width, rows, many) in [(100_000, 512, 3), (10, 512, 1), (5, 30_000_000, 5)] {
        let cut: Vec<_> = regions(width, rows).collect();
        assert_eq!(cut.len(), many, "{width} × {rows}");
        // From the left to the right edge, each where the last ended.
        assert_eq!((cut[0].start, cut[many - 1].end), (0, width));
        assert!(cut.windows(2).all(|w| w[0].end == w[1].start));
        // Each fits, and the first is as wide as fits, or a column.
        let bytes = |columns: u32| columns as usize * rows * 3;
        assert!(
            cut.iter()
                .all(|c| c.len() == 1 || bytes(c.len() as u32) <= MAX_REGION_BYTES)
        );
        let first = cut[0].len() as u32;
        assert!(first == width || first == 1 || bytes(first + 1) > MAX_REGION_BYTES);
    }
}

#[test]
fn a_band_blends_its_tiles_feathered_between_their_pixels() {
    use crate::mosaic::{Band, Colour, Layout};
    // A ramp across, 10 a pixel in red; flat green and blue, 100 and 200.
    let ramp = |w: usize, h: usize| {
        let samples = (0..h)
            .flat_map(|_| (0..w).flat_map(|u| [10 * u as u8, 100, 200]))
            .collect();
        Colour::new(w, h, samples).unwrap()
    };
    // Between its pixels, a quarter of the way: as the ramp a quarter back.
    let layout = Layout::new(&[[0.25, 0.0]], [12, 3]).unwrap();
    let mut band = Band::new(0..3, layout.size[0]);
    band.add(&ramp(12, 3), layout.places[0]);
    let pixels = band.pixels(0..layout.size[0]);
    assert_eq!(layout.size, [12, 3]);
    let first: Vec<u8> = pixels[..36].chunks(3).map(|p| p[0]).collect();
    assert_eq!(first, [0, 8, 18, 28, 38, 48, 58, 68, 78, 88, 98, 108]);
    for row in pixels.chunks(36) {
        assert_eq!(&row[..3], [0, 0, 0], "black where no tile reaches");
        assert!(row[3..].chunks(3).all(|p| p[1..] == [100, 200]), "{row:?}");
    }
    // Two flat tiles overlapping: each alone, then from one to the other, feathered.
    let flat = |v: u8| Colour::new(10, 9, vec![v; 270]).unwrap();
    let mut band = Band::new(4..5, 17);
    band.add(&flat(40), [0.0, 0.0]);
    band.add(&flat(240), [7.0, 0.0]);
    let row: Vec<u8> = band.pixels(0..17).chunks(3).map(|p| p[0]).collect();
    assert_eq!(&row[..7], [40; 7]);
    assert_eq!(&row[10..], [240; 7]);
    // At 7, 8 and 9: the first's weights 2.5, 1.5, 0.5 against the second's 0.5, 1.5, 2.5.
    assert_eq!(&row[7..10], [73, 140, 207]);
    assert_eq!(band.pixels(7..9), [73, 73, 73, 140, 140, 140]);
    assert_eq!(band.rows(), 4..5);
    assert!(Colour::new(2, 2, vec![0; 11]).is_err());
    assert!(Colour::new(0, 2, Vec::new()).is_err());
    // A ramp down, 12 a row in red, placed 2¼ rows down in a band past its bottom: each row
    // between the tile's two around it, and black above it, below it and past its right edge.
    let rows = (0..5u8)
        .flat_map(|v| (0..4).flat_map(move |_| [12 * v, 100, 200]))
        .collect();
    let tall = Colour::new(4, 5, rows).unwrap();
    let mut band = Band::new(0..10, 6);
    band.add(&tall, [0.0, 2.25]);
    let column: Vec<u8> = band.pixels(1..2).chunks(3).map(|p| p[0]).collect();
    assert_eq!(column, [0, 0, 0, 9, 21, 33, 45, 0, 0, 0]);
    assert!(band.pixels(4..6).iter().all(|v| *v == 0), "past its edge");
    // A slope both ways, 10 a pixel across and 40 down in red, placed 2½ across and 1¼ down:
    // between its four pixels around each, a slope is read exactly.
    let slope = (0..4u8)
        .flat_map(|v| (0..6u8).flat_map(move |u| [10 * u + 40 * v, 100, 200]))
        .collect();
    let slope = Colour::new(6, 4, slope).unwrap();
    let mut band = Band::new(0..8, 10);
    band.add(&slope, [2.5, 1.25]);
    let red: Vec<u8> = band.pixels(0..10).chunks(3).map(|p| p[0]).collect();
    for (k, got) in red.into_iter().enumerate() {
        let (x, y) = ((k % 10) as f64, (k / 10) as f64);
        let over = (3.0..8.0).contains(&x) && (2.0..5.0).contains(&y);
        let want = if over {
            10.0 * (x - 2.5) + 40.0 * (y - 1.25)
        } else {
            0.0
        };
        assert_eq!(f64::from(got), want, "at ({x}, {y})");
    }
}
