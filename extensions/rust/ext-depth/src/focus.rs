//! The focus measure (Nayar and Nakagawa, 1994): a plane's brightness, and at each of its
//! pixels the sum-modified-Laplacian over a window.

use rayon::prelude::*;

/// Rec. 709's weights of red, green and blue in luma.
const LUMA: [f32; 3] = [0.2126, 0.7152, 0.0722];

/// The brightness of `rgb`, 8-bit sRGB with its channels interleaved, row by row: each
/// pixel's Rec. 709 luma, from 0 to 1.
pub fn luma(rgb: &[u8]) -> Vec<f32> {
    rgb.par_chunks_exact(3)
        .map(|p| {
            let sum: f32 = p.iter().zip(LUMA).map(|(&c, w)| f32::from(c) * w).sum();
            sum / 255.0
        })
        .collect()
}

/// The modified Laplacian of `image`, `width` pixels wide, at each pixel: the second
/// differences across x and across y, as magnitudes, added, each between the pixel and those
/// `spacing` pixels either side of it. A neighbour past the edge is the edge's pixel.
pub fn modified_laplacian(image: &[f32], width: usize, spacing: usize) -> Vec<f32> {
    let height = image.len() / width.max(1);
    let mut out = vec![0.0f32; image.len()];
    out.par_chunks_mut(width.max(1))
        .enumerate()
        .for_each(|(y, row)| {
            let at = |x: usize, y: usize| image[y * width + x];
            let (up, down) = (y.saturating_sub(spacing), (y + spacing).min(height - 1));
            for (x, out) in row.iter_mut().enumerate() {
                let (left, right) = (x.saturating_sub(spacing), (x + spacing).min(width - 1));
                let here = 2.0 * at(x, y);
                *out = (here - at(left, y) - at(right, y)).abs()
                    + (here - at(x, up) - at(x, down)).abs();
            }
        });
    out
}

/// The rows a band of the window's sum takes down the columns, each band's running sum
/// started afresh: so that bands are summed side by side, by the CPU's threads and the GPU's.
pub const BAND: usize = 64;

/// The columns the CPU sums side by side, for its cache.
const STRIP: usize = 64;

/// The window's sums are in fixed point, 2⁻⁴⁰ a unit, in 64 bits (P3.06b): exact, so the
/// same in any order, on the CPU and the GPU alike, and in integers, which the GPU adds as
/// fast as floats, not in doubles, which it adds at a 32nd of the rate. A measure is at most
/// 4 and a window at most 201 × 201 pixels, so a sum stays under 2⁵⁸.
const FIXED: f32 = (1u64 << 40) as f32;

/// A unit of [`FIXED`]: 2⁻⁴⁰.
const UNFIXED: f32 = 1.0 / FIXED;

/// `value`, at least 0, in fixed point: its part under 2⁻⁴⁰ dropped.
pub fn fixed(value: f32) -> i64 {
    (value * FIXED) as i64
}

/// The float nearest the fixed-point `sum`.
pub fn unfixed(sum: i64) -> f32 {
    sum as f32 * UNFIXED
}

/// The sum of `values`, `width` pixels wide and at least 0, over the window of `radius`
/// pixels about each pixel, `(2 radius + 1)²` of them, cut to the frame at its edges.
pub fn window_sum(values: &[f32], width: usize, radius: usize) -> Vec<f32> {
    let w = width.max(1);
    let height = values.len() / w;
    // Along each row, then down each column in bands of rows, the window's running sum in
    // fixed point.
    let mut across = vec![0.0f32; values.len()];
    across
        .par_chunks_mut(w)
        .zip(values.par_chunks(w))
        .for_each(|(out, row)| running(row, out, radius));
    let mut out = vec![0.0f32; values.len()];
    out.par_chunks_mut(w * BAND)
        .enumerate()
        .for_each(|(b, band)| {
            let (y0, rows) = (b * BAND, band.len() / w);
            let row = |y: usize, x0: usize, x1: usize| &across[y * w + x0..y * w + x1];
            for x0 in (0..width).step_by(STRIP) {
                let x1 = (x0 + STRIP).min(width);
                let mut sums = [0i64; STRIP];
                for y in y0.saturating_sub(radius)..=(y0 + radius).min(height - 1) {
                    for (s, &v) in sums.iter_mut().zip(row(y, x0, x1)) {
                        *s += fixed(v);
                    }
                }
                for dy in 0..rows {
                    let y = y0 + dy;
                    for (o, &s) in band[dy * w + x0..dy * w + x1].iter_mut().zip(&sums) {
                        *o = unfixed(s);
                    }
                    if y + radius + 1 < height {
                        for (s, &v) in sums.iter_mut().zip(row(y + radius + 1, x0, x1)) {
                            *s += fixed(v);
                        }
                    }
                    if y >= radius {
                        for (s, &v) in sums.iter_mut().zip(row(y - radius, x0, x1)) {
                            *s -= fixed(v);
                        }
                    }
                }
            }
        });
    out
}

/// The running sum of `row` over `radius` either side, into `out`, cut to the row's ends, in
/// fixed point.
fn running(row: &[f32], out: &mut [f32], radius: usize) {
    let n = row.len();
    let mut sum = 0i64;
    for &v in &row[..radius.min(n.saturating_sub(1)) + 1] {
        sum += fixed(v);
    }
    for x in 0..n {
        out[x] = unfixed(sum);
        if x + radius + 1 < n {
            sum += fixed(row[x + radius + 1]);
        }
        if x >= radius {
            sum -= fixed(row[x - radius]);
        }
    }
}

/// The sum-modified-Laplacian of `image`, `width` pixels wide, its second differences
/// `spacing` pixels apart, over a window of `radius` pixels either side: the focus measure at
/// each pixel.
pub fn sum_modified_laplacian(
    image: &[f32],
    width: usize,
    spacing: usize,
    radius: usize,
) -> Vec<f32> {
    window_sum(&modified_laplacian(image, width, spacing), width, radius)
}
