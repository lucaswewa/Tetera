//! The 2D Fourier transform: each row's, then each column's, by `rustfft`.

use rustfft::FftPlanner;
use rustfft::num_complex::Complex64;

/// Transforms `values`, `width` × `height` row by row, in place: forward, or back. Back, it
/// divides by the number of values, so forward then back gives what it started with.
pub(crate) fn transform(values: &mut Vec<Complex64>, width: usize, height: usize, back: bool) {
    let mut planner = FftPlanner::new();
    let (rows, columns) = if back {
        (
            planner.plan_fft_inverse(width),
            planner.plan_fft_inverse(height),
        )
    } else {
        (
            planner.plan_fft_forward(width),
            planner.plan_fft_forward(height),
        )
    };
    rows.process(values);
    let mut turned = turn(values, width, height);
    columns.process(&mut turned);
    *values = turn(&turned, height, width);
    if back {
        let n = (width * height) as f64;
        values.iter_mut().for_each(|v| *v /= n);
    }
}

/// `values`, `width` × `height` row by row, with its rows made columns.
fn turn(values: &[Complex64], width: usize, height: usize) -> Vec<Complex64> {
    let mut turned = vec![Complex64::default(); values.len()];
    for y in 0..height {
        for x in 0..width {
            turned[x * height + y] = values[y * width + x];
        }
    }
    turned
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forward_then_back_gives_what_it_started_with_and_a_constant_is_all_at_zero() {
        let (w, h) = (6, 5);
        let start: Vec<Complex64> = (0..w * h)
            .map(|k| Complex64::new((k * 7 % 11) as f64, 0.0))
            .collect();
        let mut values = start.clone();
        transform(&mut values, w, h, false);
        transform(&mut values, w, h, true);
        for (a, b) in values.iter().zip(&start) {
            assert!((a - b).norm() < 1e-9, "{a} against {b}");
        }
        let mut constant = vec![Complex64::new(2.0, 0.0); w * h];
        transform(&mut constant, w, h, false);
        assert!((constant[0].re - 60.0).abs() < 1e-9);
        assert!(constant[1..].iter().all(|v| v.norm() < 1e-9));
    }
}
