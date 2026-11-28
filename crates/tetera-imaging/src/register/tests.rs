//! Phase correlation on known shifts with noise, whole and fractional, either way; a clear
//! peak for the same scene and none for another; and the green image and its central region.

use super::*;
use crate::image::MosaicLayout;
use tetera_core::frame::format::BayerPattern;

/// A uniform draw in [0, 1) from `state`, a 64-bit LCG's.
fn next(state: &mut u64) -> f64 {
    *state = state
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    (*state >> 11) as f64 / (1u64 << 53) as f64
}

/// A texture of blobs, as cells are, `w` × `h`, its content moved by `shift` pixels, with
/// noise of σ `noise` of its background, from `seed`; the blobs reach 100 pixels beyond it.
fn texture(w: usize, h: usize, shift: [f64; 2], seed: u64, noise: f64) -> Plane {
    let mut state = seed;
    let blobs: Vec<[f64; 4]> = (0..400)
        .map(|_| {
            [
                next(&mut state) * (w as f64 + 200.0) - 100.0,
                next(&mut state) * (h as f64 + 200.0) - 100.0,
                1.5 + 4.0 * next(&mut state),
                25.0 + 50.0 * next(&mut state),
            ]
        })
        .collect();
    // Each frame's noise its own, as a camera's is.
    let mut grain = seed ^ 0x5eed ^ shift[0].to_bits() ^ shift[1].to_bits().rotate_left(17);
    let values = (0..w * h)
        .map(|k| {
            let x = (k % w) as f64 + 0.5 - shift[0];
            let y = (k / w) as f64 + 0.5 - shift[1];
            let v: f64 = blobs
                .iter()
                .map(|[bx, by, r, a]| {
                    a * (-((x - bx).powi(2) + (y - by).powi(2)) / (2.0 * r * r)).exp()
                })
                .sum();
            // Two uniform draws' sum, near enough a Gaussian of σ √(1/6).
            let n = (next(&mut grain) + next(&mut grain) - 1.0) * 6f64.sqrt();
            (100.0 + v + 100.0 * noise * n) as f32
        })
        .collect();
    Plane::new(w, h, values).unwrap()
}

#[test]
fn a_known_shift_is_found_to_a_twentieth_of_a_pixel_either_way() {
    let (w, h) = (256, 192);
    let first = texture(w, h, [0.0, 0.0], 3, 0.01);
    for shift in [
        [0.0, 0.0],
        [12.3, -7.6],
        [-40.25, 31.5],
        [100.0, 0.4],
        [-3.75, -60.1],
        [0.5, 0.5],
    ] {
        let second = texture(w, h, shift, 3, 0.01);
        let c = register(&first, &second).unwrap();
        let error = [c.shift[0] - shift[0], c.shift[1] - shift[1]];
        assert!(
            error[0].abs() < 0.05 && error[1].abs() < 0.05,
            "{shift:?}: found {:?}",
            c.shift
        );
        // One pass alone: to a fraction, pulled by what only one plane shows.
        let once = phase_correlate(&first, &second).unwrap();
        assert!(
            (once.shift[0] - shift[0]).abs() < 0.3 && (once.shift[1] - shift[1]).abs() < 0.3,
            "{shift:?}: one pass {:?}",
            once.shift
        );
        // Clear even with a third of each plane the other's not: 2.5 at the least here.
        assert!(
            c.ratio > 2.0,
            "{shift:?}: a peak {} against {}",
            c.peak,
            c.ratio
        );
    }
}

#[test]
fn another_scene_has_no_clear_peak() {
    let (w, h) = (128, 128);
    let one = texture(w, h, [0.0, 0.0], 5, 0.01);
    let same = texture(w, h, [7.0, -3.0], 5, 0.01);
    let other = texture(w, h, [0.0, 0.0], 6, 0.01);
    let clear = phase_correlate(&one, &same).unwrap();
    let none = phase_correlate(&one, &other).unwrap();
    assert!(clear.ratio > 10.0 && none.ratio < 1.5, "{clear:?} {none:?}");
    assert!(clear.peak > 3.0 * none.peak);
}

#[test]
fn planes_are_checked_and_registered_only_alike() {
    assert!(Plane::new(2, 2, vec![0.0; 3]).is_err());
    assert!(Plane::new(0, 0, vec![]).is_err());
    let a = Plane::new(16, 16, vec![1.0; 256]).unwrap();
    let b = Plane::new(16, 8, vec![1.0; 128]).unwrap();
    assert!(phase_correlate(&a, &b).is_err(), "two sizes");
    let tiny = Plane::new(4, 4, vec![1.0; 16]).unwrap();
    assert!(phase_correlate(&tiny, &tiny).is_err(), "too small");
    // A flat field has no phase to correlate: no shift, and no clear peak.
    let flat = phase_correlate(&a, &a).unwrap();
    assert_eq!(flat.shift, [0.0, 0.0]);
}

#[test]
fn the_green_image_is_each_tiles_two_greens_mean_and_its_centre_whole_multiples() {
    // A 6 × 4 RGGB mosaic: each site its column plus ten times its row.
    let layout = MosaicLayout {
        width: 6,
        height: 4,
        pattern: BayerPattern::Rggb,
        significant_bits: 12,
    };
    let sites: Vec<u16> = (0..24).map(|k| (k % 6 + 10 * (k / 6)) as u16).collect();
    let mosaic = Mosaic::new(layout, sites.clone()).unwrap();
    let green = Plane::green(&mosaic).unwrap();
    assert_eq!((green.width, green.height), (3, 2));
    // Tile (0, 0)'s greens: (1, 0) and (0, 1), 1 and 10.
    assert_eq!(green.values, vec![5.5, 7.5, 9.5, 25.5, 27.5, 29.5]);
    // GRBG: its greens at (0, 0) and (1, 1), 0 and 11.
    let grbg = Mosaic::new(
        MosaicLayout {
            pattern: BayerPattern::Grbg,
            ..layout
        },
        sites,
    )
    .unwrap();
    assert_eq!(Plane::green(&grbg).unwrap().values[0], 5.5);
    let plane = Plane::new(10, 7, (0..70).map(|v| v as f32).collect()).unwrap();
    let centre = plane.central(4).unwrap();
    assert_eq!((centre.width, centre.height), (8, 4));
    assert_eq!(centre.values[0], 11.0, "from (1, 1)");
    assert_eq!(centre.values[8], 21.0);
    assert!(plane.central(8).is_err());
}
