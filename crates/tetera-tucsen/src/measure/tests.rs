use super::*;

/// Arrivals every `period` seconds, `n` of them, with the frames at `missing` left out.
fn arrivals(period: f64, n: usize, missing: &[usize]) -> Vec<f64> {
    (0..n)
        .filter(|i| !missing.contains(i))
        .map(|i| i as f64 * period)
        .collect()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn steady_frames_have_their_rate_and_no_gaps() {
    let i = intervals(&arrivals(0.02, 101, &[])).unwrap();
    assert_eq!(i.frames, 101);
    assert!(close(i.seconds, 2.0) && close(i.rate, 50.0), "{i:?}");
    assert!(close(i.median_ms, 20.0) && close(i.p99_ms, 20.0) && close(i.max_ms, 20.0));
    assert_eq!((i.gaps, i.missed), (0, 0));
}

#[test]
fn a_dropped_frame_is_a_gap_and_a_run_of_them_counts_each() {
    // One frame missing at 10, three in a row from 50.
    let i = intervals(&arrivals(0.02, 101, &[10, 50, 51, 52])).unwrap();
    assert_eq!(i.frames, 97);
    assert_eq!((i.gaps, i.missed), (2, 4), "{i:?}");
    assert!(close(i.max_ms, 80.0), "{i:?}");
    assert!(close(i.median_ms, 20.0));
}

#[test]
fn an_interval_at_the_gaps_edge_isnt_one_and_just_over_is() {
    let mut at = vec![0.0, 1.0, 2.0, 3.0, 4.5];
    let i = intervals(&at).unwrap();
    assert_eq!(i.gaps, 0, "1.5 medians is not over 1.5: {i:?}");
    at[4] = 4.51;
    let i = intervals(&at).unwrap();
    assert_eq!((i.gaps, i.missed), (1, 1), "{i:?}");
}

#[test]
fn the_median_and_99th_percentile_are_the_intervals_by_rank() {
    // Intervals of 1 to 100 ms, shuffled by their order of arrival.
    let mut t = 0.0;
    let mut at = vec![t];
    for k in (1..=100).rev() {
        t += f64::from(k) / 1e3;
        at.push(t);
    }
    let i = intervals(&at).unwrap();
    assert!(
        close(i.median_ms, 50.5),
        "an even count's two middles averaged: {i:?}"
    );
    assert!(close(i.p99_ms, 99.0), "{i:?}");
    assert!(close(i.max_ms, 100.0), "{i:?}");
    assert!(close(i.rate, 100.0 / t), "{i:?}");
}

#[test]
fn fewer_than_two_frames_have_no_intervals() {
    assert_eq!(intervals(&[]), None);
    assert_eq!(intervals(&[1.0]), None);
    let same = intervals(&[1.0, 1.0]).unwrap();
    assert_eq!(same.rate, 0.0, "no time between them, no rate");
}

/// A raw frame of RGGB cells, red, green and blue at the values given, `bytes` a sample.
fn mosaic(width: usize, height: usize, bytes: usize, [r, g, b]: [u16; 3]) -> Vec<u8> {
    let mut data = Vec::with_capacity(width * height * bytes);
    for y in 0..height {
        for x in 0..width {
            let v = match (y % 2, x % 2) {
                (0, 0) => r,
                (1, 1) => b,
                _ => g,
            };
            if bytes == 2 {
                data.extend_from_slice(&v.to_le_bytes());
            } else {
                data.push(v as u8);
            }
        }
    }
    data
}

#[test]
fn each_colours_sites_are_read_where_its_mosaic_puts_them() {
    let data = mosaic(8, 6, 1, [200, 120, 40]);
    let s = sites(&data, 8, 6, 1, Mosaic::Rggb, 1);
    assert_eq!((s.red, s.green, s.blue), (200.0, 120.0, 40.0));
    let s = sites(&data, 8, 6, 1, Mosaic::Bggr, 1);
    assert_eq!((s.red, s.blue), (40.0, 200.0));
    let wide = mosaic(8, 6, 2, [60_000, 30_000, 2_000]);
    let s = sites(&wide, 8, 6, 2, Mosaic::Rggb, 2);
    assert_eq!((s.red, s.green, s.blue), (60_000.0, 30_000.0, 2_000.0));
    let odd = mosaic(7, 5, 1, [9, 8, 7]);
    assert_eq!(
        sites(&odd, 7, 5, 1, Mosaic::Rggb, 1).green,
        8.0,
        "a frame's odd edge is left"
    );
}

#[test]
fn a_frame_without_its_green_is_broken_and_a_whole_one_is_not() {
    let whole = mosaic(16, 16, 1, [180, 175, 170]);
    let greenless = mosaic(16, 16, 1, [180, 0, 170]);
    let blue = mosaic(16, 16, 1, [60, 70, 150]);
    let check = |data: &[u8]| broken(sites(data, 16, 16, 1, Mosaic::Rggb, 1), 255.0);
    assert!(check(&greenless));
    assert!(!check(&whole));
    assert!(
        !check(&blue),
        "a blue square's green is low, but not missing"
    );
    let wide = mosaic(16, 16, 2, [40_000, 1_500, 38_000]);
    assert!(broken(sites(&wide, 16, 16, 2, Mosaic::Rggb, 1), 65_535.0));
}

#[test]
fn a_dark_frame_isnt_called_broken() {
    let dark = mosaic(16, 16, 1, [3, 0, 2]);
    assert!(!broken(sites(&dark, 16, 16, 1, Mosaic::Rggb, 1), 255.0));
    let at_the_edge = Sites {
        red: 30.0,
        green: 7.4,
        blue: 30.0,
    };
    assert!(broken(at_the_edge, 255.0), "a quarter of 30 is 7.5");
    assert!((green_share(at_the_edge, 255.0).unwrap() - 7.4 / 30.0).abs() < 1e-12);
    assert_eq!(
        green_share(sites(&dark, 16, 16, 1, Mosaic::Rggb, 1), 255.0),
        None
    );
    assert!(!broken(
        Sites {
            green: 7.5,
            ..at_the_edge
        },
        255.0
    ));
}

#[test]
fn a_checkerboards_edges_are_found_between_samples() {
    // Dark to 4.4, bright to 9.6, dark again: crossings at 4.5 and 9.5 of 19.
    let profile: Vec<f64> = (0..20)
        .map(|i| if (5..10).contains(&i) { 300.0 } else { 100.0 })
        .collect();
    let at = crossings(&profile);
    assert_eq!(at.len(), 2, "{at:?}");
    assert!(
        close(at[0], 4.5 / 19.0) && close(at[1], 9.5 / 19.0),
        "{at:?}"
    );
    assert!(
        crossings(&[5.0; 10]).is_empty(),
        "a flat profile has no edges"
    );
    assert!(crossings(&[1.0]).is_empty());
}

#[test]
fn an_rgb_frames_profiles_run_where_they_are_asked() {
    // 12 × 8, bright right of column 6 and below row 3.
    let (w, h) = (12, 8);
    let mut rgb = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let v = if x >= 6 && y >= 3 { 250 } else { 10 };
            rgb.extend_from_slice(&[v, v, v]);
        }
    }
    let (across, down) = profiles(super::rgb(&rgb, w), w, h, 0.5, 2);
    assert_eq!((across.len(), down.len()), (w, h));
    assert_eq!(crossings(&across).len(), 1);
    assert_eq!(crossings(&down).len(), 1);
    assert!(close(crossings(&across)[0], 5.5 / 11.0));
    assert!(close(crossings(&down)[0], 2.5 / 7.0));
    // A quarter of the way down, row 2, is dark all across; a quarter of the way along,
    // column 3, is dark all down.
    let (across, down) = profiles(super::rgb(&rgb, w), w, h, 0.25, 0);
    assert!(crossings(&across).is_empty() && crossings(&down).is_empty());
    let (across, _) = profiles(super::rgb(&rgb, w), w, h, 0.75, 0);
    assert_eq!(crossings(&across).len(), 1, "row 5 is bright from column 6");
}

#[test]
fn crossings_that_chatter_about_the_level_are_one_edge() {
    // An edge at 50 of 200, noisy: the profile crosses three times within a sample or two.
    let mut profile: Vec<f64> = (0..200)
        .map(|i| if i < 50 { 100.0 } else { 300.0 })
        .collect();
    profile[50] = 190.0;
    profile[51] = 210.0;
    profile[52] = 195.0;
    profile[53] = 205.0;
    let at = crossings(&profile);
    assert_eq!(at.len(), 1, "{at:?}");
    assert!((at[0] - 51.5 / 199.0).abs() < 0.01, "{at:?}");
    // Two edges further apart than MERGE stay two.
    let two: Vec<f64> = (0..200)
        .map(|i| if (50..90).contains(&i) { 300.0 } else { 100.0 })
        .collect();
    assert_eq!(crossings(&two).len(), 2);
}

#[test]
fn a_fields_shift_is_the_median_distance_to_the_nearest_edge_on_its_line() {
    let reference = vec![vec![0.30, 0.75], vec![0.50]];
    assert_eq!(shift(&reference, &reference), Some(0.0));
    // The same field, one odd edge: the median ignores it.
    let odd = vec![vec![0.301, 0.749, 0.10], vec![0.502]];
    let d = shift(&odd, &reference).unwrap();
    assert!((d - 0.0015).abs() < 1e-12, "{d}");
    // A centre crop of half: an edge at 0.30 moves to (0.30 - 0.25) / 0.5 = 0.10, and one at
    // the centre stays, so the median is half the moved one's distance.
    let cropped = vec![vec![0.10], vec![0.50]];
    assert!(shift(&cropped, &reference).unwrap() > 0.09);
    // Edges on one line are matched only against that line's.
    let swapped = vec![vec![0.50], vec![0.30, 0.75]];
    assert!(shift(&swapped, &reference).unwrap() > 0.15);
    assert_eq!(shift(&[vec![]], &reference), None);
    assert_eq!(shift(&reference, &[vec![], vec![]]), None);
}

#[test]
fn a_raw_frames_brightness_is_its_cells_whatever_the_site() {
    // An RGGB mosaic, bright from column 4, and twice as bright from row 2: each cell's sum,
    // the same at its four sites.
    let (w, h) = (8, 4);
    let mut data = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let base: u16 = if x >= 4 { 1_000 } else { 100 } * if y >= 2 { 2 } else { 1 };
            let site = [3, 2, 2, 1][(y % 2) * 2 + x % 2];
            data.extend_from_slice(&(base * site).to_le_bytes());
        }
    }
    let value = super::raw(&data, w, 2);
    assert_eq!(value(0, 0), 800.0);
    assert_eq!(
        (value(1, 1), value(5, 2), value(5, 1)),
        (800.0, 16_000.0, 8_000.0)
    );
    let (across, _) = profiles(value, w, h, 0.5, 2);
    let at = crossings(&across);
    assert_eq!(at.len(), 1);
    assert!(close(at[0], 3.5 / 7.0), "{at:?}");
    let bytes: Vec<u8> = data
        .chunks(2)
        .map(|c| (u16::from_le_bytes([c[0], c[1]]) / 100) as u8)
        .collect();
    assert_eq!(super::raw(&bytes, w, 1)(6, 3), 160.0);
}

#[test]
fn every_row_of_cells_counts_when_the_stride_is_one_and_every_strideth_otherwise() {
    // 16 × 16, RGGB; the cells of the bottom half twice as bright as the top's.
    let (w, h) = (16, 16);
    let top = mosaic(w, h / 2, 2, [100, 60, 20]);
    let bottom = mosaic(w, h / 2, 2, [200, 120, 40]);
    let data = [top, bottom].concat();
    let s = sites(&data, w, h, 2, Mosaic::Rggb, 1);
    assert_eq!((s.red, s.green, s.blue), (150.0, 90.0, 30.0));
    // A stride of 3: cell rows 0, 3 and 6 of 8, two of the top half's and one of the bottom's.
    let s = sites(&data, w, h, 2, Mosaic::Rggb, 3);
    assert!(close(s.red, 400.0 / 3.0), "{s:?}");
    // The columns count too: the right half's red sites brighter.
    let mut wide = Vec::new();
    for y in 0..4 {
        for x in 0..8 {
            let red = (y % 2, x % 2) == (0, 0);
            wide.push(if !red {
                0
            } else if x < 4 {
                10
            } else {
                30
            });
        }
    }
    assert_eq!(sites(&wide, 8, 4, 1, Mosaic::Rggb, 1).red, 20.0);
}

#[test]
fn a_frame_just_too_dark_to_tell_has_no_green_share() {
    let full = 255.0;
    let edge = DARK * full;
    let dark = Sites {
        red: edge,
        green: 0.0,
        blue: edge,
    };
    assert_eq!(green_share(dark, full), None, "at the edge, too dark");
    assert!(!broken(dark, full));
    let lit = Sites {
        red: edge * 1.01,
        blue: edge * 1.01,
        ..dark
    };
    assert_eq!(green_share(lit, full), Some(0.0));
}

#[test]
fn the_shortest_profiles_have_their_crossing_or_none() {
    assert!(crossings(&[]).is_empty());
    assert_eq!(crossings(&[100.0, 300.0]), vec![0.5]);
}

#[test]
fn an_rgb_pixels_brightness_is_its_three_samples_summed() {
    let data = [10, 20, 30, 1, 2, 4];
    assert_eq!(super::rgb(&data, 2)(0, 0), 60.0);
    assert_eq!(super::rgb(&data, 2)(1, 0), 7.0);
}

#[test]
fn a_profile_is_its_bands_mean() {
    // 6 × 9, each pixel's brightness its row's number: a band of 2 about row 4 is rows 3 to 5.
    let value = |_x: usize, y: usize| y as f64;
    let (across, down) = profiles(value, 6, 9, 0.5, 2);
    assert_eq!(across, vec![4.0; 6]);
    assert_eq!(down, (0..9).map(|y| y as f64).collect::<Vec<_>>());
    let (across, _) = profiles(value, 6, 9, 0.25, 4);
    assert_eq!(across, vec![2.0; 6], "rows 0 to 4");
    let (across, _) = profiles(value, 6, 9, 1.0, 4);
    assert_eq!(
        across,
        vec![7.0; 6],
        "rows 6 to 8, the band cut at the edge"
    );
    let (_, down) = profiles(|x: usize, _y: usize| x as f64, 6, 9, 0.0, 2);
    assert_eq!(down, vec![0.5; 9], "columns 0 and 1");
}

#[test]
fn a_tally_rates_the_camera_by_its_frames_numbers_and_counts_drops_by_reason() {
    let mut tally = Tally::default();
    assert_eq!((tally.rate(), tally.seconds()), (None, 0.0));
    let frame = |seq: u64, end_ms: u64| tetera_core::FrameMeta {
        seq,
        exposure_end: tetera_core::Timestamp::from_duration(std::time::Duration::from_millis(
            end_ms,
        )),
        ..Default::default()
    };
    tally.frame(&frame(10, 1_000));
    assert_eq!(tally.rate(), None, "one frame has no rate");
    // Frames 11 and 12 lost, broken and missed; 13 delivered, 30 ms after 10.
    for (count, reason) in [
        (1, DropReason::Broken),
        (1, DropReason::Missed),
        (2, DropReason::NoBuffer),
        (3, DropReason::Malformed),
        (4, DropReason::Missed),
    ] {
        tally.event(&CameraEvent::Dropped { count, reason });
    }
    tally.event(&CameraEvent::Started);
    tally.event(&CameraEvent::Error {
        kind: tetera_core::ErrorKind::Hardware,
        message: "gone".into(),
    });
    tally.frame(&frame(13, 1_030));
    assert_eq!(tally.frames, 2);
    assert!((tally.rate().unwrap() - 100.0).abs() < 1e-9);
    assert!((tally.seconds() - 0.03).abs() < 1e-12);
    assert_eq!(
        (
            tally.gaps,
            tally.missed,
            tally.broken,
            tally.no_buffer,
            tally.malformed
        ),
        (2, 5, 1, 2, 3)
    );
    assert_eq!(tally.errors, ["gone"]);
    assert_eq!(tally.ends, [1.0, 1.03]);
    // No rate from frames of one number, or of one time.
    for (a, b) in [((10, 1_000), (10, 1_030)), ((10, 1_000), (11, 1_000))] {
        let mut tally = Tally::default();
        tally.frame(&frame(a.0, a.1));
        tally.frame(&frame(b.0, b.1));
        assert_eq!(tally.rate(), None, "{a:?}, {b:?}");
    }
}
