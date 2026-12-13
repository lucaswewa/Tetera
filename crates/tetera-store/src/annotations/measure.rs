//! A shape's measures (P4.10a, ADR-0044), in a frame's pixels from its top left corner, a pixel
//! `[i, i + 1) × [j, j + 1)`:
//!
//! - **Its length:** a line's, or a polygon's or a box's perimeter, closed from the last point to
//!   the first; none for a point.
//! - **Its area:** a polygon's or a box's, by the shoelace formula, either way round; none for a
//!   point or a line.
//! - **Each in µm,** from the dataset's pixel.
//! - **Its intensity:** each channel's mean, deviation, least and most, over the pixels it covers:
//!   a point's own; each that a line passes through, a sample a pixel along it; each whose centre
//!   is in a polygon or a box, found row by row as runs between the edges' crossings, so that a
//!   shape as large as the frame costs no more memory than its rows. Those beyond the frame are
//!   left out.
//! - **A table's points in it:** how many lie in a polygon or a box.
//!
//! The `workspace` Thing measures with these; the browser's `features/annotations/` has the same
//! geometry, for the tools.

use crate::artifact::kinds::{Place, Shape};
use crate::{Pixels, Region};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// A channel's intensity over a shape's pixels.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Intensity {
    /// The mean.
    pub mean: f64,
    /// The standard deviation, of the pixels themselves.
    pub std: f64,
    /// The least.
    pub min: f64,
    /// The most.
    pub max: f64,
}

/// A shape's measures.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Measure {
    /// Its length, pixels: a line's, or a polygon's or a box's perimeter; none for a point.
    pub length_px: Option<f64>,
    /// Its length, µm.
    pub length_um: Option<f64>,
    /// Its area, pixels: a polygon's or a box's; none for a point or a line.
    pub area_px: Option<f64>,
    /// Its area, µm².
    pub area_um2: Option<f64>,
    /// The pixels its intensity is of.
    pub pixels: u64,
    /// Each channel's intensity, none if it covers no pixel of the frame.
    pub intensity: Vec<Intensity>,
    /// The table's points in it: a polygon's or a box's, when a table is given.
    pub count: Option<u64>,
}

/// `place`'s points, and whether it is closed.
fn outline(place: &Place) -> (Vec<[f64; 2]>, bool) {
    match place {
        Place::Point { x, y } => (vec![[*x, *y]], false),
        Place::Line { points } => (points.clone(), false),
        Place::Polygon { points } => (points.clone(), true),
        Place::Box {
            x,
            y,
            width,
            height,
        } => {
            let (r, b) = (x + width, y + height);
            (vec![[*x, *y], [r, *y], [r, b], [*x, b]], true)
        }
    }
}

/// The length along `points`, closed or not.
fn length(points: &[[f64; 2]], closed: bool) -> f64 {
    let segment = |[a, b]: [&[f64; 2]; 2]| (b[0] - a[0]).hypot(b[1] - a[1]);
    let open: f64 = points.windows(2).map(|w| segment([&w[0], &w[1]])).sum();
    match (closed, points.first(), points.last()) {
        (true, Some(first), Some(last)) => open + segment([last, first]),
        _ => open,
    }
}

/// The area within `points`, closed, by the shoelace formula, either way round.
pub fn area(points: &[[f64; 2]]) -> f64 {
    let n = points.len();
    let twice: f64 = (0..n)
        .map(|i| {
            let ([x0, y0], [x1, y1]) = (points[i], points[(i + 1) % n]);
            x0 * y1 - x1 * y0
        })
        .sum();
    twice.abs() / 2.0
}

/// Whether `p` is within `points`, closed: by the crossings of a ray to its right.
pub fn inside(points: &[[f64; 2]], [x, y]: [f64; 2]) -> bool {
    let n = points.len();
    let mut within = false;
    for i in 0..n {
        let ([xi, yi], [xj, yj]) = (points[i], points[(i + n - 1) % n]);
        if (yi > y) != (yj > y) && x < (xj - xi) * (y - yi) / (yj - yi) + xi {
            within = !within;
        }
    }
    within
}

/// A run of a row's pixels: the row, its first pixel, and the pixel after its last.
type Span = [u32; 3];

/// Where a row at `y` crosses the edges of `points`, closed, by [`inside`]'s rule, in order.
fn crossings(points: &[[f64; 2]], y: f64) -> Vec<f64> {
    let n = points.len();
    let mut found: Vec<f64> = (0..n)
        .filter_map(|i| {
            let ([xi, yi], [xj, yj]) = (points[i], points[(i + n - 1) % n]);
            ((yi > y) != (yj > y)).then(|| (xj - xi) * (y - yi) / (yj - yi) + xi)
        })
        .collect();
    found.sort_by(f64::total_cmp);
    found
}

/// The pixels of a frame of `size` that `points` cover, closed or not, as spans row by row.
pub(crate) fn covered(points: &[[f64; 2]], closed: bool, [w, h]: [u32; 2]) -> Vec<Span> {
    if closed {
        // A centre is within when an odd number of crossings lie to its right: between each
        // pair of crossings `[a, b)`, so the pixels `i` whose `i + 0.5` lies there.
        let ys = points.iter().map(|p| p[1]);
        let least = ys.clone().fold(f64::INFINITY, f64::min).max(0.0);
        let most = ys.fold(f64::NEG_INFINITY, f64::max).min(f64::from(h));
        let pixel = |x: f64| (x - 0.5).ceil().clamp(0.0, f64::from(w)) as u32;
        return (least as u32..most.ceil() as u32)
            .flat_map(|j| {
                let across = crossings(points, f64::from(j) + 0.5);
                let pairs = across.as_chunks::<2>().0.iter();
                pairs
                    .map(|&[a, b]| [j, pixel(a), pixel(b)])
                    .collect::<Vec<_>>()
            })
            .filter(|&[_, i0, i1]| i1 > i0)
            .collect();
    }
    let on = |x: f64, y: f64| {
        (x >= 0.0 && y >= 0.0 && x < f64::from(w) && y < f64::from(h))
            .then_some([y as u32, x as u32])
    };
    let mut found: BTreeSet<_> = points.iter().filter_map(|&[x, y]| on(x, y)).collect();
    for pair in points.windows(2) {
        let ([x0, y0], [x1, y1]) = (pair[0], pair[1]);
        let steps = (x1 - x0).abs().max((y1 - y0).abs()).ceil().max(1.0);
        for s in 0..=steps as u64 {
            let t = s as f64 / steps;
            found.extend(on(x0 + (x1 - x0) * t, y0 + (y1 - y0) * t));
        }
    }
    found.into_iter().map(|[j, i]| [j, i, i + 1]).collect()
}

/// Channel `c`'s samples of `frame` over `spans`, row by row.
fn samples<'a>(frame: &'a Region, c: usize, spans: &'a [Span]) -> impl Iterator<Item = f64> + 'a {
    let [w, h] = frame.size.map(|side| side as usize);
    spans.iter().flat_map(move |&[j, i0, i1]| {
        let row = c * w * h + j as usize * w;
        (row + i0 as usize..row + i1 as usize).map(move |at| match &frame.planes {
            Pixels::U8(s) => f64::from(s[at]),
            Pixels::U16(s) => f64::from(s[at]),
            Pixels::F32(s) => f64::from(s[at]),
        })
    })
}

/// Each channel's intensity over `spans` of `frame`, which hold `n` pixels: none if none.
fn intensity(frame: &Region, spans: &[Span], n: u64) -> Vec<Intensity> {
    if n == 0 {
        return Vec::new();
    }
    let n = n as f64;
    (0..usize::from(frame.channels))
        .map(|c| {
            let (mut sum, mut min, mut max) = (0.0, f64::INFINITY, f64::NEG_INFINITY);
            for v in samples(frame, c, spans) {
                sum += v;
                min = min.min(v);
                max = max.max(v);
            }
            let mean = sum / n;
            let squares: f64 = samples(frame, c, spans).map(|v| (v - mean).powi(2)).sum();
            Intensity {
                mean,
                std: (squares / n).sqrt(),
                min,
                max,
            }
        })
        .collect()
}

/// `shape`'s measures on `frame`, a pixel `pixel_um` µm across; with the count of `points` in it,
/// if they are given.
pub fn measure(
    shape: &Shape,
    frame: &Region,
    pixel_um: f64,
    points: Option<&[[f64; 2]]>,
) -> Measure {
    let (outline, closed) = outline(&shape.at);
    let point = matches!(shape.at, Place::Point { .. });
    let length_px = (!point).then(|| length(&outline, closed));
    let area_px = closed.then(|| area(&outline));
    let spans = covered(&outline, closed, frame.size);
    let pixels = spans.iter().map(|&[_, i0, i1]| u64::from(i1 - i0)).sum();
    Measure {
        length_px,
        length_um: length_px.map(|l| l * pixel_um),
        area_px,
        area_um2: area_px.map(|a| a * pixel_um * pixel_um),
        pixels,
        intensity: intensity(frame, &spans, pixels),
        count: points
            .filter(|_| closed)
            .map(|points| points.iter().filter(|&&p| inside(&outline, p)).count() as u64),
    }
}
