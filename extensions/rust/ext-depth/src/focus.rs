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

/// The sum of `values`, `width` pixels wide, over the window of `radius` pixels about each
/// pixel, `(2 radius + 1)²` of them, cut to the frame at its edges.
pub fn window_sum(values: &[f32], width: usize, radius: usize) -> Vec<f32> {
    let height = values.len() / width.max(1);
    // Along each row, then down each column, the window's running sum in f64.
    let mut across = vec![0.0f32; values.len()];
    across
        .par_chunks_mut(width.max(1))
        .zip(values.par_chunks(width.max(1)))
        .for_each(|(out, row)| running(row, out, radius));
    let mut out = vec![0.0f32; values.len()];
    let strip = 64;
    out.par_chunks_mut(width.max(1))
        .enumerate()
        .for_each(|(y, row)| {
            let (top, bottom) = (y.saturating_sub(radius), (y + radius).min(height - 1));
            for x0 in (0..width).step_by(strip) {
                let x1 = (x0 + strip).min(width);
                let mut sums = [0.0f64; 64];
                for yy in top..=bottom {
                    let line = &across[yy * width + x0..yy * width + x1];
                    for (s, &v) in sums.iter_mut().zip(line) {
                        *s += f64::from(v);
                    }
                }
                for (o, s) in row[x0..x1].iter_mut().zip(sums) {
                    *o = s as f32;
                }
            }
        });
    out
}

/// The running sum of `row` over `radius` either side, into `out`, cut to the row's ends.
fn running(row: &[f32], out: &mut [f32], radius: usize) {
    let n = row.len();
    let mut sum = 0.0f64;
    for &v in &row[..radius.min(n.saturating_sub(1)) + 1] {
        sum += f64::from(v);
    }
    for x in 0..n {
        out[x] = sum as f32;
        if x + radius + 1 < n {
            sum += f64::from(row[x + radius + 1]);
        }
        if x >= radius {
            sum -= f64::from(row[x - radius]);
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
