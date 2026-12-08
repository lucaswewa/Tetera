//! The tissue in an overview's densities: Otsu's level (1979), never below a floor; gaps and
//! bays closed by a disc (Serra, 1982), through distance transforms (Felzenszwalb and
//! Huttenlocher, 2012); holes filled and specks removed; its connected parts (Rosenfeld and
//! Pfaltz, 1966), each a region's box, boxes that meet merged.

use crate::grid::Rect;

/// The bins of Otsu's histogram.
pub const BINS: usize = 256;

/// The level that best splits `values` in two (Otsu, 1979): of a histogram of [`BINS`] bins
/// from 0 to their most, the edge between bins that most separates the two classes' means,
/// weighed by their sizes. Their most, so that nothing is above it, if they are all one.
pub fn otsu(values: &[f32]) -> f32 {
    let most = values.iter().copied().fold(0.0_f32, f32::max);
    if most <= 0.0 {
        return most;
    }
    let width = most / BINS as f32;
    let mut counts = [0_u64; BINS];
    for &v in values {
        let bin = ((v.max(0.0) / width) as usize).min(BINS - 1);
        counts[bin] += 1;
    }
    let total: u64 = counts.iter().sum();
    let sum: f64 = (0..BINS).map(|i| i as f64 * counts[i] as f64).sum();
    let (mut below, mut below_sum) = (0_u64, 0.0);
    let (mut best, mut at) = (-1.0, BINS - 1);
    for (i, &count) in counts.iter().enumerate().take(BINS - 1) {
        below += count;
        below_sum += i as f64 * count as f64;
        let above = total - below;
        if below == 0 || above == 0 {
            continue;
        }
        let (w0, w1) = (below as f64, above as f64);
        let between = w0 * w1 * (below_sum / w0 - (sum - below_sum) / w1).powi(2);
        if between > best {
            (best, at) = (between, i);
        }
    }
    (at + 1) as f32 * width
}

/// The tissue's level in `densities`: Otsu's, never below `least`.
pub fn level(densities: &[f32], least: f32) -> f32 {
    otsu(densities).max(least)
}

/// A connected part of a mask: how many pixels, and its box, from its least column and row to
/// one past its most.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Part {
    /// Its pixels.
    pub pixels: usize,
    /// Its least column, and one past its most.
    pub cols: [usize; 2],
    /// Its least row, and one past its most.
    pub rows: [usize; 2],
}

impl Part {
    /// Whether it touches the edge of a mask `width` × `height`.
    pub fn at_edge(&self, [width, height]: [usize; 2]) -> bool {
        self.cols[0] == 0 || self.rows[0] == 0 || self.cols[1] == width || self.rows[1] == height
    }
}

/// The connected parts of the pixels of `mask`, `width` × `height`, that are `of`: 8-connected
/// if `eight`, else 4. Each pixel's part, from 1, 0 for those not `of`; and the parts.
pub fn parts(
    mask: &[bool],
    [width, height]: [usize; 2],
    of: bool,
    eight: bool,
) -> (Vec<u32>, Vec<Part>) {
    let mut labels = vec![0_u32; mask.len()];
    let mut found = Vec::new();
    let mut stack = Vec::new();
    for start in 0..mask.len() {
        if mask[start] != of || labels[start] != 0 {
            continue;
        }
        let label = found.len() as u32 + 1;
        let (c, r) = (start % width, start / width);
        // Its box grows from the first pixel's corner, as each pixel is taken from the stack.
        let mut part = Part {
            pixels: 0,
            cols: [c, c],
            rows: [r, r],
        };
        labels[start] = label;
        stack.push(start);
        while let Some(i) = stack.pop() {
            let (c, r) = (i % width, i / width);
            part.pixels += 1;
            part.cols = [part.cols[0].min(c), part.cols[1].max(c + 1)];
            part.rows = [part.rows[0].min(r), part.rows[1].max(r + 1)];
            for (dc, dr) in [
                (-1, 0),
                (1, 0),
                (0, -1),
                (0, 1),
                (-1, -1),
                (1, -1),
                (-1, 1),
                (1, 1),
            ]
            .into_iter()
            .take(if eight { 8 } else { 4 })
            {
                let (nc, nr) = (c as isize + dc, r as isize + dr);
                if nc < 0 || nr < 0 || nc >= width as isize || nr >= height as isize {
                    continue;
                }
                let j = nr as usize * width + nc as usize;
                if mask[j] == of && labels[j] == 0 {
                    labels[j] = label;
                    stack.push(j);
                }
            }
        }
        found.push(part);
    }
    (labels, found)
}

/// Fills the holes in `mask` of up to `most` pixels: a hole is a 4-connected part of what isn't
/// in it that touches no edge, so not reached from the border (Soille, 2003).
pub fn fill_holes(mask: &mut [bool], size: [usize; 2], most: f64) {
    let (labels, holes) = parts(mask, size, false, false);
    let filled: Vec<bool> = holes
        .iter()
        .map(|h| !h.at_edge(size) && h.pixels as f64 <= most)
        .collect();
    for (m, &l) in mask.iter_mut().zip(&labels) {
        if l > 0 && filled[l as usize - 1] {
            *m = true;
        }
    }
}

/// Removes the 8-connected parts of `mask` smaller than `least` pixels.
pub fn remove_specks(mask: &mut [bool], size: [usize; 2], least: f64) {
    let (labels, found) = parts(mask, size, true, true);
    for (m, &l) in mask.iter_mut().zip(&labels) {
        if l > 0 && (found[l as usize - 1].pixels as f64) < least {
            *m = false;
        }
    }
}

/// The squared distances, pixels², from each pixel of a mask `width` × `height` to the nearest
/// that is `of`, on the mask; [`far`] or more where none is (Felzenszwalb and Huttenlocher,
/// 2012): the columns first, then the rows, each the lower envelope of parabolas.
pub(crate) fn distances(mask: &[bool], [width, height]: [usize; 2], of: bool) -> Vec<f64> {
    let none = far([width, height]);
    let mut d: Vec<f64> = mask
        .iter()
        .map(|&m| if m == of { 0.0 } else { none })
        .collect();
    let longest = width.max(height);
    let (mut line, mut out) = (vec![0.0; longest], vec![0.0; longest]);
    let mut scratch = Envelope::new(longest);
    for c in 0..width {
        for r in 0..height {
            line[r] = d[r * width + c];
        }
        scratch.transform(&line[..height], &mut out[..height]);
        for r in 0..height {
            d[r * width + c] = out[r];
        }
    }
    for row in d.chunks_exact_mut(width) {
        line[..width].copy_from_slice(row);
        scratch.transform(&line[..width], row);
    }
    d
}

/// More than any squared distance on a mask `width` × `height`, pixels²: what stands for none.
fn far([width, height]: [usize; 2]) -> f64 {
    (width * width + height * height) as f64 + 1.0
}

/// The lower envelope's workspace: the parabolas' vertices and where each takes over.
struct Envelope {
    vertices: Vec<usize>,
    from: Vec<f64>,
}

impl Envelope {
    fn new(n: usize) -> Self {
        Self {
            vertices: vec![0; n],
            from: vec![0.0; n + 1],
        }
    }

    /// `out[q]`, the least of `(q − p)² + f[p]` over every `p`, in one pass each way.
    fn transform(&mut self, f: &[f64], out: &mut [f64]) {
        let n = f.len();
        if n == 0 {
            return;
        }
        let meet = |p: usize, q: usize| {
            let (p2, q2) = ((p * p) as f64, (q * q) as f64);
            ((f[q] + q2) - (f[p] + p2)) / (2.0 * (q - p) as f64)
        };
        let mut k = 0;
        self.vertices[0] = 0;
        self.from[0] = f64::NEG_INFINITY;
        self.from[1] = f64::INFINITY;
        for q in 1..n {
            let mut s = meet(self.vertices[k], q);
            while s <= self.from[k] {
                k -= 1;
                s = meet(self.vertices[k], q);
            }
            k += 1;
            self.vertices[k] = q;
            self.from[k] = s;
            self.from[k + 1] = f64::INFINITY;
        }
        let mut k = 0;
        for (q, o) in out.iter_mut().enumerate() {
            while self.from[k + 1] < q as f64 {
                k += 1;
            }
            let p = self.vertices[k];
            let d = q as f64 - p as f64;
            *o = d * d + f[p];
        }
    }
}

/// Closes `mask`, `width` × `height`, by a disc of `radius` pixels (Serra, 1982; Soille, 2003):
/// dilated by it, then eroded by it, so that gaps and bays in the tissue narrower than the
/// disc are filled and nothing of the tissue is lost. Beyond the mask's edge is glass, as if
/// the slide went on: the mask is padded by the disc, closed, and cut back, so that tissue near
/// the edge isn't joined to it. A pixel farther beyond the edge than the disc can't change one
/// within it.
pub fn close(mask: &mut [bool], [width, height]: [usize; 2], radius: f64) {
    let pad = radius.ceil() as usize;
    let size = [width + 2 * pad, height + 2 * pad];
    let mut padded = vec![false; size[0] * size[1]];
    for (r, row) in mask.chunks_exact(width).enumerate() {
        let at = (r + pad) * size[0] + pad;
        padded[at..at + width].copy_from_slice(row);
    }
    let r2 = radius * radius;
    let dilated: Vec<bool> = distances(&padded, size, true)
        .into_iter()
        .map(|d| d <= r2)
        .collect();
    let eroded = distances(&dilated, size, false);
    for (r, row) in mask.chunks_exact_mut(width).enumerate() {
        let at = (r + pad) * size[0] + pad;
        for (c, m) in row.iter_mut().enumerate() {
            *m = dilated[at + c] && eroded[at + c] > r2;
        }
    }
}

/// A region of tissue: its box on the stage, µm, and its tissue's area, µm².
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Region {
    /// Its box.
    pub rect: Rect,
    /// Its tissue's area.
    pub tissue_um2: f64,
}

impl Region {
    /// Whether it overlaps or touches `other`.
    fn meets(&self, other: &Self) -> bool {
        let (a, b) = (self.rect, other.rect);
        a.x[0] <= b.x[1] && b.x[0] <= a.x[1] && a.y[0] <= b.y[1] && b.y[0] <= a.y[1]
    }

    /// It and `other` as one: the box of both, and both's tissue.
    fn and(&self, other: &Self) -> Self {
        let (a, b) = (self.rect, other.rect);
        Self {
            rect: Rect {
                x: [a.x[0].min(b.x[0]), a.x[1].max(b.x[1])],
                y: [a.y[0].min(b.y[0]), a.y[1].max(b.y[1])],
            },
            tissue_um2: self.tissue_um2 + other.tissue_um2,
        }
    }
}

/// The regions of `parts`, of an overview whose first pixel's corner is `origin` and whose pixel
/// is `pixel` µm: each part's box grown by `margin` µm and kept within `within`; two that meet
/// merged into one, until none do. From the least y, then the least x.
pub fn regions(
    parts: &[Part],
    origin: [f64; 2],
    pixel: f64,
    margin: f64,
    within: Rect,
) -> Vec<Region> {
    let mut found: Vec<Region> = parts
        .iter()
        .map(|p| {
            let edge = |i: usize, o: f64| o + i as f64 * pixel;
            let x = [
                edge(p.cols[0], origin[0]) - margin,
                edge(p.cols[1], origin[0]) + margin,
            ];
            let y = [
                edge(p.rows[0], origin[1]) - margin,
                edge(p.rows[1], origin[1]) + margin,
            ];
            let clamp = |[lo, hi]: [f64; 2], [min, max]: [f64; 2]| [lo.max(min), hi.min(max)];
            Region {
                rect: Rect {
                    x: clamp(x, within.x),
                    y: clamp(y, within.y),
                },
                tissue_um2: p.pixels as f64 * pixel * pixel,
            }
        })
        .collect();
    'merging: loop {
        for i in 0..found.len() {
            for j in i + 1..found.len() {
                if found[i].meets(&found[j]) {
                    let both = found[i].and(&found[j]);
                    found.swap_remove(j);
                    found[i] = both;
                    continue 'merging;
                }
            }
        }
        break;
    }
    found.sort_by(|a, b| {
        let key = |r: &Region| (r.rect.y[0], r.rect.x[0]);
        key(a)
            .partial_cmp(&key(b))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    found
}
