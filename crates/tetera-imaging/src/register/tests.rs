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
    // Too narrow, or too short: 8 each way at the least.
    for (w, h) in [(7, 64), (64, 7), (4, 4)] {
        let p = Plane::new(w, h, vec![1.0; w * h]).unwrap();
        let refused = phase_correlate(&p, &p).unwrap_err();
        assert!(refused.message().contains("too small"), "{w} × {h}");
    }
    let least = Plane::new(8, 8, vec![1.0; 64]).unwrap();
    assert!(phase_correlate(&least, &least).is_ok());
    // A flat field has no phase to correlate: no shift, and no clear peak.
    let flat = phase_correlate(&a, &a).unwrap();
    assert_eq!((flat.shift, flat.peak), ([0.0, 0.0], 0.0));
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
    let plane = Plane::new(14, 14, (0..14 * 14).map(|v| v as f32).collect()).unwrap();
    let centre = plane.central(4).unwrap();
    assert_eq!((centre.width, centre.height), (12, 12));
    assert_eq!(centre.values[0], 15.0, "from (1, 1)");
    assert_eq!(centre.values[12], 29.0, "from (1, 2)");
    let short = Plane::new(14, 13, vec![0.0; 14 * 13]).unwrap();
    let refused = short.central(14).unwrap_err();
    assert!(refused.message().contains("central region"), "{refused}");
}

#[test]
fn the_next_highest_is_beyond_the_peaks_reach_either_way_round() {
    // A 16 × 12 surface of 1s, its peak 10 at (1, 1); 9 within its reach across the left
    // edge, at (14, 1), and 8 at (4, 4), within it both ways; 5 at (5, 1), beyond it along x.
    let (w, h) = (16, 12);
    let mut surface = vec![1.0f32; w * h];
    surface[w + 1] = 10.0;
    surface[w + 14] = 9.0;
    surface[4 * w + 4] = 8.0;
    surface[w + 5] = 5.0;
    assert_eq!(next_highest(&surface, w, 1, 1), 5.0);
    // 6 beyond it along y, at (1, 5): the higher.
    surface[5 * w + 1] = 6.0;
    assert_eq!(next_highest(&surface, w, 1, 1), 6.0);
    // Within its reach down across the top edge, at (2, 10): not counted.
    surface[10 * w + 2] = 7.0;
    assert_eq!(next_highest(&surface, w, 1, 1), 6.0);
    assert_eq!(h, surface.len() / w);
    // Past the middle, the other way.
    assert_eq!(
        (wrapped(3, 8), wrapped(4, 8), wrapped(5, 8)),
        (3.0, 4.0, -3.0)
    );
}

#[test]
fn the_window_falls_evenly_to_its_edges_and_the_spectrum_to_a_quarter_cycle() {
    let w = hann(4, 1);
    assert!(
        (w[0] - w[3]).abs() < 1e-7 && (w[1] - w[2]).abs() < 1e-7,
        "{w:?}"
    );
    assert!(
        (w[0] - 0.146_446_6).abs() < 1e-6 && (w[1] - 0.853_553_4).abs() < 1e-6,
        "{w:?}"
    );
    let s = spectral(16);
    // Frequencies 0, 1/16, 2/16, 3/16, 4/16 and their negatives, in the transform's order.
    assert_eq!(s[0], 1.0);
    assert!((s[1] - s[15]).abs() < 1e-7 && (s[2] - s[14]).abs() < 1e-7);
    assert!((s[2] - 0.5).abs() < 1e-6, "{s:?}");
    assert_eq!((s[4], s[8], s[12]), (0.0, 0.0, 0.0));
}

#[test]
fn a_plane_is_windowed_less_its_mean() {
    let flat = Plane::new(4, 4, vec![5.0; 16]).unwrap();
    assert!(windowed(&flat, &hann(4, 4)).iter().all(|c| c.norm() == 0.0));
    let ramp = Plane::new(4, 1, vec![1.0, 2.0, 3.0, 4.0]).unwrap();
    let w = hann(4, 1);
    for (k, c) in windowed(&ramp, &w).iter().enumerate() {
        let want = (k as f32 - 1.5) * w[k];
        assert!((c.re - want).abs() < 1e-6 && c.im == 0.0, "{k}: {c}");
    }
}

#[test]
fn the_second_pass_is_over_the_overlap_where_there_is_room_for_it() {
    // The first's columns and rows the second shows too, its content moved back or on.
    assert_eq!(overlap(64, 48, [-5, 2]), Some([(5, 64), (0, 46)]));
    assert_eq!(overlap(64, 48, [5, -2]), Some([(0, 59), (2, 48)]));
    // An overlap under 8 across, or down: no second pass.
    assert_eq!(overlap(12, 64, [-5, 2]), None);
    assert_eq!(overlap(64, 12, [2, -5]), None);
    assert_eq!(overlap(13, 64, [-5, 0]), Some([(5, 13), (0, 64)]));
}

#[test]
fn a_correlator_finds_what_phase_correlation_does_on_its_thread_and_again() {
    // Bands as the steadier registers them: wide and short, and one tall and narrow.
    for (w, h, shift) in [
        (256, 24, [1.3, -0.4]),
        (96, 12, [-2.6, 0.7]),
        (40, 64, [0.2, 3.1]),
    ] {
        let first = texture(w, h, [0.0, 0.0], 3, 0.01);
        let second = texture(w, h, shift, 3, 0.01);
        let whole = phase_correlate(&first, &second).unwrap();
        let mut correlator = Correlator::new(w, h).unwrap();
        assert_eq!(correlator.size(), (w, h));
        // Its plans kept: the same answer the second time.
        for _ in 0..2 {
            let c = correlator.correlate(&first.values, &second.values).unwrap();
            for axis in 0..2 {
                assert!(
                    (c.shift[axis] - whole.shift[axis]).abs() < 1e-4,
                    "{w} × {h}: {c:?} against {whole:?}"
                );
            }
            assert!((c.ratio - whole.ratio).abs() < 1e-3 * whole.ratio, "{c:?}");
            assert!(
                (c.peak - whole.peak).abs() < 1e-3 * whole.peak.abs(),
                "{c:?}"
            );
        }
        // The first's spectrum kept, and the same answer against it, twice (P5.06c).
        let spectrum = correlator.spectrum(&first.values).unwrap();
        for _ in 0..2 {
            let c = correlator
                .correlate_spectrum(&spectrum, &second.values)
                .unwrap();
            let again = correlator.correlate(&first.values, &second.values).unwrap();
            assert_eq!(c, again, "{w} × {h}");
        }
    }
    // Too small, or planes or a spectrum of another size, refused.
    assert!(Correlator::new(7, 40).is_err());
    let mut c = Correlator::new(16, 16).unwrap();
    assert!(c.correlate(&[0.0; 256], &[0.0; 255]).is_err());
    assert!(c.correlate(&[0.0; 255], &[0.0; 256]).is_err());
    assert!(c.spectrum(&[0.0; 255]).is_err());
    let other = Correlator::new(16, 18)
        .unwrap()
        .spectrum(&[0.0; 288])
        .unwrap();
    assert!(c.correlate_spectrum(&other, &[0.0; 256]).is_err());
    let own = c.spectrum(&[0.0; 256]).unwrap();
    assert!(c.correlate_spectrum(&own, &[0.0; 255]).is_err());
    assert_eq!(format!("{own:?}"), "Spectrum(16 × 16)");
    // A flat field: no shift, and a surface of none, not of NaN.
    let flat = c.correlate(&[1.0; 256], &[1.0; 256]).unwrap();
    assert_eq!(flat.shift, [0.0, 0.0]);
    assert_eq!(flat.peak, 0.0);
}
