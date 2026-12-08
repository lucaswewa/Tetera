//! The focus map (P3.09a′): points spread over the tissue, and a surface fitted to the focus
//! found at them by least squares, the worst point dropped while it misses by too much.
//!
//! The method, and its literature, are in P3.09a′'s notes.

use crate::tissue;

/// The least points a plane is fitted to; fewer, and the surface is flat.
pub const PLANE: usize = 3;

/// The least points a quadratic is fitted to: half again its 6 unknowns, and one more.
pub const QUADRATIC: usize = 10;

/// What a surface is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// z = a.
    Flat,
    /// z = a + b·u + c·v.
    Plane,
    /// z = a + b·u + c·v + d·u² + e·u·v + f·v².
    Quadratic,
}

impl Kind {
    /// The surface for `n` points: flat for fewer than [`PLANE`], a quadratic from
    /// [`QUADRATIC`], else a plane.
    pub fn for_points(n: usize) -> Self {
        if n >= QUADRATIC {
            Self::Quadratic
        } else if n >= PLANE {
            Self::Plane
        } else {
            Self::Flat
        }
    }

    /// How many unknowns it has.
    pub fn unknowns(self) -> usize {
        match self {
            Self::Flat => 1,
            Self::Plane => 3,
            Self::Quadratic => 6,
        }
    }

    /// The next simpler, if there is one.
    fn simpler(self) -> Option<Self> {
        match self {
            Self::Flat => None,
            Self::Plane => Some(Self::Flat),
            Self::Quadratic => Some(Self::Plane),
        }
    }

    /// Its name: `flat`, `plane` or `quadratic`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Flat => "flat",
            Self::Plane => "plane",
            Self::Quadratic => "quadratic",
        }
    }
}

/// A surface, z in µm over the stage's x and y.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Surface {
    /// What it is.
    pub kind: Kind,
    /// Its centre, µm: its u and v are x and y less it, in mm.
    pub centre: [f64; 2],
    /// a to f, in µm and mm; a simpler surface's last are 0.
    pub coefficients: [f64; 6],
}

impl Surface {
    /// Flat at `z`, µm.
    pub fn flat(z: f64) -> Self {
        Self {
            kind: Kind::Flat,
            centre: [0.0, 0.0],
            coefficients: [z, 0.0, 0.0, 0.0, 0.0, 0.0],
        }
    }

    /// Its z at (`x`, `y`), µm.
    pub fn at(&self, x: f64, y: f64) -> f64 {
        let t = terms(x, y, self.centre);
        t.iter().zip(&self.coefficients).map(|(t, c)| t * c).sum()
    }
}

/// The terms of (`x`, `y`) µm about `centre`: 1, u, v, u², u·v and v², u and v in mm.
fn terms(x: f64, y: f64, centre: [f64; 2]) -> [f64; 6] {
    let (u, v) = ((x - centre[0]) / 1e3, (y - centre[1]) / 1e3);
    [1.0, u, v, u * u, u * v, v * v]
}

/// Below this share of the normal equations' largest diagonal, a pivot is taken as 0.
const SINGULAR: f64 = 1e-10;

/// The surface through `points`, each (x, y, z) µm, by least squares, centred on their mean
/// x and y (Golub and Van Loan, 2013): its kind by how many there are, or the next simpler if
/// the normal equations are singular. None if there are no points.
pub fn fit(points: &[[f64; 3]]) -> Option<Surface> {
    fit_as(Kind::for_points(points.len()), points)
}

/// The same, of `kind`, or the next simpler if the normal equations are singular.
pub fn fit_as(kind: Kind, points: &[[f64; 3]]) -> Option<Surface> {
    if points.is_empty() {
        return None;
    }
    let n = points.len() as f64;
    let centre = [
        points.iter().map(|p| p[0]).sum::<f64>() / n,
        points.iter().map(|p| p[1]).sum::<f64>() / n,
    ];
    let mut kind = kind;
    loop {
        if let Some(coefficients) = solve(kind, points, centre) {
            return Some(Surface {
                kind,
                centre,
                coefficients,
            });
        }
        kind = kind.simpler()?;
    }
}

/// The coefficients of a surface of `kind` through `points` about `centre` by least squares:
/// its normal equations solved by Gaussian elimination with partial pivoting. None if they
/// are singular.
fn solve(kind: Kind, points: &[[f64; 3]], centre: [f64; 2]) -> Option<[f64; 6]> {
    let k = kind.unknowns();
    // The normal equations, each row its k sums and then its right-hand side's.
    let mut m = [[0.0; 7]; 6];
    for p in points {
        let t = terms(p[0], p[1], centre);
        for i in 0..k {
            for j in 0..k {
                m[i][j] += t[i] * t[j];
            }
            m[i][6] += t[i] * p[2];
        }
    }
    let scale = (0..k).map(|i| m[i][i]).fold(0.0, f64::max);
    for col in 0..k {
        let pivot = (col..k).max_by(|&a, &b| m[a][col].abs().total_cmp(&m[b][col].abs()))?;
        if m[pivot][col].abs() <= SINGULAR * scale {
            return None;
        }
        m.swap(col, pivot);
        let top = m[col];
        for row in &mut m[col + 1..k] {
            let f = row[col] / top[col];
            for (x, t) in row[col..].iter_mut().zip(&top[col..]) {
                *x -= f * t;
            }
        }
    }
    let mut c = [0.0; 6];
    for row in (0..k).rev() {
        let known: f64 = (row + 1..k).map(|j| m[row][j] * c[j]).sum();
        c[row] = (m[row][6] - known) / m[row][row];
    }
    Some(c)
}

/// The surface through `points`, and which it used: the point that misses by most dropped,
/// and the surface fitted again, while more than [`PLANE`] are used and it misses by more
/// than `most`, µm. A point's miss is from the surface of the same kind fitted to the others
/// used, left out of its own fit: a point far from the rest, focused wrongly, pulls the
/// surface through all of them toward itself, and misses it by less than its error, as
/// another may by more (Cook and Weisberg, 1982). Ties go to the first. None if there are no
/// points.
pub fn fit_dropping(points: &[[f64; 3]], most: f64) -> (Option<Surface>, Vec<bool>) {
    let mut used = vec![true; points.len()];
    loop {
        let kept: Vec<usize> = (0..points.len()).filter(|&i| used[i]).collect();
        let all: Vec<[f64; 3]> = kept.iter().map(|&i| points[i]).collect();
        let Some(surface) = fit(&all) else {
            return (None, used);
        };
        if kept.len() <= PLANE {
            return (Some(surface), used);
        }
        let worst = kept
            .iter()
            .map(|&i| {
                let others: Vec<[f64; 3]> = kept
                    .iter()
                    .filter(|&&j| j != i)
                    .map(|&j| points[j])
                    .collect();
                let p = points[i];
                let miss =
                    fit_as(surface.kind, &others).map_or(0.0, |s| (p[2] - s.at(p[0], p[1])).abs());
                (i, miss)
            })
            .reduce(|a, b| if b.1 > a.1 { b } else { a });
        match worst {
            Some((i, miss)) if miss > most => used[i] = false,
            _ => return (Some(surface), used),
        }
    }
}

/// Up to `count` points over the tissue of `mask`, `width` × `height`: the pixels, by index,
/// in the order taken (Gonzalez, 1985). They are the tissue's at least `inset` pixels from
/// its nearest glass, the mask's edge counted as glass, or, if none is that deep, any of the
/// tissue's; the first the deepest, each next the farthest from those taken. Ties go to the
/// first, row by row.
pub fn points(mask: &[bool], [width, height]: [usize; 2], count: usize, inset: f64) -> Vec<usize> {
    let depth = depths(mask, [width, height]);
    let deep = inset * inset;
    let mut eligible: Vec<usize> = (0..mask.len())
        .filter(|&i| mask[i] && depth[i] >= deep)
        .collect();
    if eligible.is_empty() {
        eligible = (0..mask.len()).filter(|&i| mask[i]).collect();
    }
    let count = count.min(eligible.len());
    if count == 0 {
        return Vec::new();
    }
    let first = *eligible
        .iter()
        .reduce(|a, b| if depth[*b] > depth[*a] { b } else { a })
        .expect("as many eligible as asked for");
    let apart = |a: usize, b: usize| {
        let (dx, dy) = (
            (a % width) as f64 - (b % width) as f64,
            (a / width) as f64 - (b / width) as f64,
        );
        dx * dx + dy * dy
    };
    let mut taken = Vec::with_capacity(count);
    let mut nearest: Vec<f64> = eligible.iter().map(|&e| apart(e, first)).collect();
    taken.push(first);
    while taken.len() < count {
        let (k, _) = nearest
            .iter()
            .enumerate()
            .reduce(|a, b| if b.1 > a.1 { b } else { a })
            .expect("more eligible than taken");
        let next = eligible[k];
        taken.push(next);
        for (n, &e) in nearest.iter_mut().zip(&eligible) {
            *n = n.min(apart(e, next));
        }
    }
    taken
}

/// Each pixel's squared distance to the nearest glass of `mask`, pixels², beyond its edge
/// counted as glass: 0 on glass.
pub fn depths(mask: &[bool], [width, height]: [usize; 2]) -> Vec<f64> {
    let size = [width + 2, height + 2];
    let mut padded = vec![false; size[0] * size[1]];
    for (r, row) in mask.chunks_exact(width).enumerate() {
        let at = (r + 1) * size[0] + 1;
        padded[at..at + width].copy_from_slice(row);
    }
    let all = tissue::distances(&padded, size, false);
    (0..height)
        .flat_map(|r| {
            let at = (r + 1) * size[0] + 1;
            all[at..at + width].iter().copied()
        })
        .collect()
}
