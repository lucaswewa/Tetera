//! P4.10a: a shape's measures on synthetic frames: areas exact, either way round; lengths;
//! intensities known; counts of known points; and what is beyond the frame left out.

use crate::annotations::measure::{Intensity, area, covered, inside, measure};
use crate::artifact::kinds::Shape;
use crate::{Pixels, Region};
use serde_json::json;

fn shape(at: serde_json::Value) -> Shape {
    serde_json::from_value(json!({ "at": at })).unwrap()
}

/// A frame 16 × 8 of two channels: the first `i + 100 j`, the second 7.
fn frame() -> Region {
    let (w, h) = (16u16, 8u16);
    let first = (0..h).flat_map(|j| (0..w).map(move |i| i + 100 * j));
    let second = std::iter::repeat_n(7, usize::from(w * h));
    Region {
        size: [16, 8],
        channels: 2,
        planes: Pixels::U16(first.chain(second).collect()),
    }
}

fn of(values: &[f64]) -> Intensity {
    let n = values.len() as f64;
    let mean = values.iter().sum::<f64>() / n;
    let variance = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n;
    Intensity {
        mean,
        std: variance.sqrt(),
        min: values.iter().copied().fold(f64::INFINITY, f64::min),
        max: values.iter().copied().fold(f64::NEG_INFINITY, f64::max),
    }
}

const CONSTANT: Intensity = Intensity {
    mean: 7.0,
    std: 0.0,
    min: 7.0,
    max: 7.0,
};

#[test]
fn a_boxs_area_is_right_to_a_pixel_and_its_intensity_known() {
    let m = measure(
        &shape(json!({ "shape": "box", "x": 2, "y": 1, "width": 3, "height": 2 })),
        &frame(),
        0.5,
        None,
    );
    assert_eq!((m.area_px, m.area_um2), (Some(6.0), Some(1.5)));
    assert_eq!((m.length_px, m.length_um), (Some(10.0), Some(5.0)));
    assert_eq!((m.pixels, m.count), (6, None));
    let values = [102.0, 103.0, 104.0, 202.0, 203.0, 204.0];
    assert_eq!(m.intensity, [of(&values), CONSTANT]);
}

#[test]
fn a_polygons_area_is_the_shoelace_formulas_either_way_round() {
    // A right triangle, anticlockwise and clockwise; and an L, concave.
    for points in [
        json!([[0, 0], [8, 0], [0, 6]]),
        json!([[0, 0], [0, 6], [8, 0]]),
    ] {
        let m = measure(
            &shape(json!({ "shape": "polygon", "points": points })),
            &frame(),
            2.0,
            None,
        );
        assert_eq!((m.area_px, m.area_um2), (Some(24.0), Some(96.0)));
        assert_eq!(m.length_px, Some(24.0));
        assert_eq!(m.length_um, Some(48.0));
    }
    let ell = [
        [0.0, 0.0],
        [4.0, 0.0],
        [4.0, 1.0],
        [1.0, 1.0],
        [1.0, 3.0],
        [0.0, 3.0],
    ];
    assert_eq!(area(&ell), 6.0);
    let mut back = ell;
    back.reverse();
    assert_eq!(area(&back), 6.0);
    // Its pixels, by their centres: the L's six.
    let m = measure(
        &shape(json!({ "shape": "polygon", "points": ell })),
        &frame(),
        1.0,
        None,
    );
    assert_eq!(m.pixels, 6);
    assert_eq!(m.intensity[0], of(&[0.0, 1.0, 2.0, 3.0, 100.0, 200.0]));
}

#[test]
fn a_lines_length_and_the_pixels_it_passes() {
    let m = measure(
        &shape(json!({ "shape": "line", "points": [[0.5, 2.5], [5.5, 2.5], [5.5, 4.5]] })),
        &frame(),
        0.25,
        Some(&[[3.0, 2.5]]),
    );
    assert_eq!((m.length_px, m.length_um), (Some(7.0), Some(1.75)));
    assert_eq!((m.area_px, m.area_um2, m.count), (None, None, None));
    assert_eq!(m.pixels, 8);
    let values = [200.0, 201.0, 202.0, 203.0, 204.0, 205.0, 305.0, 405.0];
    assert_eq!(m.intensity, [of(&values), CONSTANT]);
    // A diagonal: a sample a pixel along it.
    let m = measure(
        &shape(json!({ "shape": "line", "points": [[0.5, 0.5], [3.5, 3.5]] })),
        &frame(),
        1.0,
        None,
    );
    assert_eq!(m.pixels, 4);
    assert!((m.length_px.unwrap() - 18f64.sqrt()).abs() < 1e-12);
}

#[test]
fn a_point_is_its_pixel_alone() {
    let m = measure(
        &shape(json!({ "shape": "point", "x": 3.7, "y": 2.2 })),
        &frame(),
        0.5,
        Some(&[]),
    );
    assert_eq!((m.length_px, m.area_px, m.count), (None, None, None));
    assert_eq!(m.pixels, 1);
    assert_eq!(m.intensity, [of(&[203.0]), CONSTANT]);
}

#[test]
fn a_tables_points_are_counted_in_a_box_or_a_polygon() {
    let points = [[2.5, 1.5], [4.9, 2.9], [5.1, 2.0], [9.0, 7.0], [3.0, 2.0]];
    let in_box = measure(
        &shape(json!({ "shape": "box", "x": 2, "y": 1, "width": 3, "height": 2 })),
        &frame(),
        1.0,
        Some(&points),
    );
    assert_eq!(in_box.count, Some(3));
    let triangle = shape(json!({ "shape": "polygon", "points": [[0, 0], [0, 6], [8, 0]] }));
    let m = measure(&triangle, &frame(), 1.0, Some(&points));
    assert_eq!(m.count, Some(3));
    assert!(inside(&[[0.0, 0.0], [4.0, 0.0], [0.0, 4.0]], [1.0, 1.0]));
    assert!(!inside(&[[0.0, 0.0], [4.0, 0.0], [0.0, 4.0]], [3.0, 3.0]));
}

#[test]
fn what_is_beyond_the_frame_is_left_out() {
    // A box over the frame's right edge: its area all of it, its pixels those on the frame.
    let m = measure(
        &shape(json!({ "shape": "box", "x": 14, "y": 6, "width": 4, "height": 4 })),
        &frame(),
        1.0,
        None,
    );
    assert_eq!((m.area_px, m.pixels), (Some(16.0), 4));
    assert_eq!(m.intensity[0], of(&[614.0, 615.0, 714.0, 715.0]));
    // A point beyond it: no pixels, no intensity.
    let m = measure(
        &shape(json!({ "shape": "point", "x": 16, "y": 0 })),
        &frame(),
        1.0,
        None,
    );
    assert_eq!((m.pixels, m.intensity.len()), (0, 0));
    let m = measure(
        &shape(json!({ "shape": "point", "x": -0.5, "y": 2 })),
        &frame(),
        1.0,
        None,
    );
    assert_eq!(m.pixels, 0);
}

#[test]
fn eight_bit_and_float_frames_are_measured_alike() {
    let mut eight = frame();
    eight.planes = Pixels::U8((0..16 * 8).map(|n| (n % 16) as u8).collect());
    eight.channels = 1;
    let b = shape(json!({ "shape": "box", "x": 0, "y": 0, "width": 2, "height": 1 }));
    assert_eq!(measure(&b, &eight, 1.0, None).intensity, [of(&[0.0, 1.0])]);
    let mut float = eight.clone();
    float.planes = Pixels::F32((0..16 * 8).map(|n| (n % 16) as f32 / 4.0).collect());
    assert_eq!(measure(&b, &float, 1.0, None).intensity, [of(&[0.0, 0.25])]);
}

#[test]
fn a_closed_shapes_spans_are_the_pixels_whose_centres_are_within() {
    // Concave, crossing itself, with corners on pixels' centres and edges, and over the frame's.
    let polygons: [&[[f64; 2]]; 5] = [
        &[
            [0.0, 0.0],
            [4.0, 0.0],
            [4.0, 1.0],
            [1.0, 1.0],
            [1.0, 3.0],
            [0.0, 3.0],
        ],
        &[[0.5, 0.5], [9.5, 2.5], [3.5, 7.5]],
        &[[2.0, 1.0], [12.0, 6.0], [12.0, 1.0], [2.0, 6.0]],
        &[[-3.0, -2.0], [20.0, 3.5], [7.25, 11.0]],
        &[
            [5.0, 0.0],
            [8.0, 3.0],
            [5.0, 6.0],
            [2.0, 3.0],
            [5.0, 4.5],
            [6.5, 3.0],
            [5.0, 1.5],
            [3.5, 3.0],
            [5.0, 4.5],
            [2.0, 3.0],
        ],
    ];
    for points in polygons {
        let spans = covered(points, true, [16, 8]);
        let from_spans: Vec<[u32; 2]> = spans
            .iter()
            .flat_map(|&[j, i0, i1]| (i0..i1).map(move |i| [j, i]))
            .collect();
        let centres = (0..8u32).flat_map(|j| (0..16u32).map(move |i| [j, i]));
        let within: Vec<[u32; 2]> = centres
            .filter(|&[j, i]| inside(points, [f64::from(i) + 0.5, f64::from(j) + 0.5]))
            .collect();
        assert_eq!(from_spans, within, "{points:?}");
        assert!(spans.iter().all(|&[_, i0, i1]| i1 > i0), "{spans:?}");
    }
}

#[test]
fn a_box_holds_its_top_and_left_edges_not_its_bottom_and_right_as_a_pixel_does() {
    let b = [[2.0, 1.0], [5.0, 1.0], [5.0, 3.0], [2.0, 3.0]];
    assert!(inside(&b, [3.0, 1.0]) && inside(&b, [2.0, 2.0]));
    assert!(!inside(&b, [3.0, 3.0]) && !inside(&b, [5.0, 2.0]));
    assert!(!inside(&b, [-1.0, 2.0]) && !inside(&b, [1.9, 1.5]));
}

#[test]
fn a_lines_pixels_are_sampled_a_pixel_apart_along_its_longer_axis() {
    // Two along and one down, then its transpose: three pixels each, the corners between left out.
    let along = covered(&[[0.5, 0.5], [2.5, 1.5]], false, [16, 8]);
    assert_eq!(along, [[0, 0, 1], [1, 1, 2], [1, 2, 3]]);
    let down = covered(&[[0.5, 0.5], [1.5, 2.5]], false, [16, 8]);
    assert_eq!(down, [[0, 0, 1], [1, 1, 2], [2, 1, 2]]);
}

#[test]
fn a_line_on_the_frames_bottom_or_right_edge_covers_no_pixel() {
    for points in [[[0.0, 8.0], [4.0, 8.0]], [[16.0, 0.0], [16.0, 4.0]]] {
        assert!(covered(&points, false, [16, 8]).is_empty(), "{points:?}");
        let at = json!({ "shape": "line", "points": points });
        let m = measure(&shape(at), &frame(), 1.0, None);
        assert_eq!(
            (m.pixels, m.intensity.len(), m.length_px),
            (0, 0, Some(4.0))
        );
    }
}
