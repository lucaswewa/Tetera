//! Focus tracking: where the next tile's focus will be, from the foci found so far, and when to
//! check it with a short autofocus.
//!
//! - **The prediction:** none before a focus is found; the nearest tile's focus while fewer than
//!   three are found; then a plane through them, by least squares. A section's surface is
//!   nearly flat over a few millimetres (P3.05a), so a plane follows its tilt, and the foci's
//!   own errors average out.
//! - **The checks:** an autofocus at every tile until three foci are found, as a plane needs
//!   three and the nearest tile's focus doesn't follow a tilt; then every so many tiles, and at
//!   the tile after a check that missed its prediction by more than a quarter of the depth of
//!   field.

/// A focus found: its tile's middle, µm, and its z.
pub type Found = ([f64; 2], f64);

/// Where the foci found so far say the next is, and when to look.
#[derive(Debug, Clone, PartialEq)]
pub struct Tracker {
    /// Each focus found, in order.
    found: Vec<Found>,
    /// The checks' spacing, in tiles: 1 or more.
    every: u64,
    /// How far a check may find the focus from its prediction, µm, before the next tile is
    /// checked too: a quarter of the depth of field.
    tolerance: f64,
    /// Whether the last check missed by more than that.
    missed: bool,
}

impl Tracker {
    /// A tracker that checks every `every` tiles, 1 or more, a miss being more than a quarter
    /// of `depth_of_field` µm.
    pub fn new(every: u32, depth_of_field: f64) -> Self {
        Self {
            found: Vec::new(),
            every: u64::from(every.max(1)),
            tolerance: depth_of_field / 4.0,
            missed: false,
        }
    }

    /// The foci found so far.
    pub fn found(&self) -> &[Found] {
        &self.found
    }

    /// Whether tile `i`, from 0 in the order taken, is checked: until three foci are found,
    /// every `every`th tile, and the tile after a miss.
    pub fn due(&self, i: u64) -> bool {
        self.found.len() < 3 || i.is_multiple_of(self.every) || self.missed
    }

    /// Where the focus at `at` is, µm: none before a focus is found.
    pub fn predict(&self, at: [f64; 2]) -> Option<f64> {
        match self.found.len() {
            0 => None,
            1 | 2 => nearest(&self.found, at),
            _ => Some(plane(&self.found, at)),
        }
    }

    /// Keeps the focus `z` a check found at `at`, where `predicted` was the prediction: a miss
    /// if it is more than a quarter of the depth of field from it.
    pub fn keep(&mut self, at: [f64; 2], z: f64, predicted: Option<f64>) {
        self.missed = predicted.is_some_and(|p| (z - p).abs() > self.tolerance);
        self.found.push((at, z));
    }

    /// Notes a check that found no focus: it neither keeps one nor misses.
    pub fn none(&mut self) {
        self.missed = false;
    }
}

/// The focus of the tile nearest `at`, the first found of those as near.
fn nearest(found: &[Found], at: [f64; 2]) -> Option<f64> {
    let distance = |p: [f64; 2]| (p[0] - at[0]).powi(2) + (p[1] - at[1]).powi(2);
    found
        .iter()
        .fold(None, |best: Option<(f64, f64)>, &(p, z)| match best {
            Some((d, _)) if d <= distance(p) => best,
            _ => Some((distance(p), z)),
        })
        .map(|(_, z)| z)
}

/// How thin foci are as a line, as the determinant against the spread's square: about the
/// square of their spread across against their spread along, so a thousandth of it or less.
const LINE: f64 = 1e-6;

/// The z at `at` of the plane through `found`, three or more, by least squares. Where they lie
/// on a line, as a first row's do, it is the line through them along it, level across it; at a
/// single point, their mean.
pub fn plane(found: &[Found], at: [f64; 2]) -> f64 {
    let n = found.len() as f64;
    let mean = |f: &dyn Fn(&Found) -> f64| found.iter().map(f).sum::<f64>() / n;
    let (mx, my, mz) = (mean(&|f| f.0[0]), mean(&|f| f.0[1]), mean(&|f| f.1));
    let sum = |f: &dyn Fn(f64, f64, f64) -> f64| {
        found
            .iter()
            .map(|&(p, z)| f(p[0] - mx, p[1] - my, z - mz))
            .sum::<f64>()
    };
    let (sxx, syy, sxy) = (
        sum(&|x, _, _| x * x),
        sum(&|_, y, _| y * y),
        sum(&|x, y, _| x * y),
    );
    let (sxz, syz) = (sum(&|x, _, z| x * z), sum(&|_, y, z| y * z));
    let (dx, dy) = (at[0] - mx, at[1] - my);
    let spread = sxx + syy;
    if spread == 0.0 {
        return mz;
    }
    // The normal equations' determinant, against the spread's square: near 0 for points on a
    // line, where the plane's tilt across it is anyone's guess, and for points so nearly on one
    // that it is a guess from a sliver.
    let det = sxx * syy - sxy * sxy;
    if det > LINE * spread * spread {
        let a = (sxz * syy - syz * sxy) / det;
        let b = (syz * sxx - sxz * sxy) / det;
        return mz + a * dx + b * dy;
    }
    // Along the line: its direction, the spread's, and the slope along it.
    let (ex, ey) = if sxx >= syy { (sxx, sxy) } else { (sxy, syy) };
    let norm = ex.hypot(ey);
    let (ex, ey) = (ex / norm, ey / norm);
    let suu = sum(&|x, y, _| (x * ex + y * ey).powi(2));
    let suz = sum(&|x, y, z| (x * ex + y * ey) * z);
    mz + suz / suu * (dx * ex + dy * ey)
}
