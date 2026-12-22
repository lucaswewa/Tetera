//! The microscope's vibration, as the camera sees it (P5.06c): the image moved along a sine in
//! time, so a rolling shutter, reading its rows one after another, sees each row where the
//! vibration had it then. The real one is the mains' 50 Hz, carried by the table, ±0.6 µm at
//! the sample along the rows and ±0.35 µm along the columns at 20×, measured on the
//! MIChrome 20's raw frames on 2026-12-21.
//!
//! Each row of the frame's mosaic is moved by the image's displacement at its time, each site
//! from its own colour's neighbours, two sites apart each way, so the pattern is kept. The
//! steadier in `tetera-imaging` corrects the 8-bit image after demosaicking; this is the
//! simulator's own code, independent of it.

use rayon::prelude::*;
use std::f64::consts::TAU;
use tetera_core::{Error, Result};

/// A vibration: an ellipse at the sample, swept at its frequency.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vibration {
    /// Its amplitude at the sample along the sensor's rows and along its columns, µm.
    pub amplitude_um: [f64; 2],
    /// Its frequency, Hz.
    pub frequency: f64,
    /// How far the columns' sine lags the rows', turns: a quarter for a circle's sweep.
    pub lag: f64,
}

impl Vibration {
    /// Whether it vibrates as said: amplitudes of 0 or more and a frequency above 0.
    pub fn check(&self) -> Result<()> {
        if !self.amplitude_um.iter().all(|a| a.is_finite() && *a >= 0.0)
            || !(self.frequency.is_finite() && self.frequency > 0.0)
            || !self.lag.is_finite()
        {
            return Err(Error::invalid_argument(format!(
                "a vibration of {:?} µm at {} Hz lagging {} turns: amplitudes of 0 or more, a \
                 frequency above 0",
                self.amplitude_um, self.frequency, self.lag
            )));
        }
        Ok(())
    }

    /// The image's displacement at the sample at `t`, seconds on the camera's clock: along the
    /// rows and along the columns, µm.
    pub fn at(&self, t: f64) -> [f64; 2] {
        let phase = TAU * self.frequency * t;
        [
            self.amplitude_um[0] * phase.sin(),
            self.amplitude_um[1] * (phase - TAU * self.lag).sin(),
        ]
    }
}

/// A frame's mosaic, `rows` of `across` 16-bit sites little-endian, each `stride` bytes, its
/// rows' content moved by `shift(row)`, sites along x and y: `out(x, y) = in(x − dₓ, y − d_y)`,
/// each site from its colour's, bilinearly on their lattice two sites apart, the edges held at
/// the last site of the colour.
pub fn shake(
    data: &mut [u8],
    stride: usize,
    across: usize,
    rows: usize,
    shift: impl Fn(usize) -> [f64; 2] + Sync,
) {
    let source: Vec<u16> = data
        .chunks(stride)
        .take(rows)
        .flat_map(|row| {
            row[..2 * across]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|p| u16::from_le_bytes(*p))
        })
        .collect();
    // The site of `i`'s colour nearest `i`, of `n`: the same parity, within the frame.
    let held = |i: i64, parity: usize, n: usize| -> usize {
        let last = if (n - 1) % 2 == parity { n - 1 } else { n - 2 };
        i.clamp(parity as i64, last as i64) as usize
    };
    data.par_chunks_mut(stride)
        .take(rows)
        .enumerate()
        .for_each(|(y, out)| {
            let [dx, dy] = shift(y);
            // Two sites to a step of the colour's lattice: the steps back, and the fraction.
            let (sx, sy) = (dx / 2.0, dy / 2.0);
            let (kx, ky) = (sx.floor(), sy.floor());
            let (fx, fy) = (sx - kx, sy - ky);
            let (kx, ky) = (kx as i64, ky as i64);
            let parity_y = y % 2;
            let row_of = |k: i64| held(y as i64 - 2 * k, parity_y, rows.max(1));
            let (y0, y1) = (row_of(ky), row_of(ky + 1));
            let (r0, r1) = (
                &source[y0 * across..][..across],
                &source[y1 * across..][..across],
            );
            for (x, pair) in out[..2 * across]
                .as_chunks_mut::<2>()
                .0
                .iter_mut()
                .enumerate()
            {
                let parity_x = x % 2;
                let at = |k: i64| held(x as i64 - 2 * k, parity_x, across.max(1));
                let (x0, x1) = (at(kx), at(kx + 1));
                let top = f64::from(r0[x0]) + (f64::from(r0[x1]) - f64::from(r0[x0])) * fx;
                let bottom = f64::from(r1[x0]) + (f64::from(r1[x1]) - f64::from(r1[x0])) * fx;
                let v = top + (bottom - top) * fy;
                *pair = (v.round().clamp(0.0, 65_535.0) as u16).to_le_bytes();
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A mosaic of `w` × `h`, each site its colour's ramp: 1,000 for red, 2,000 for the greens
    /// and 3,000 for blue, plus 10 a column and 100 a row; rows padded to `stride`.
    fn mosaic(w: usize, h: usize, stride: usize) -> Vec<u8> {
        let mut data = vec![0xee; stride * h];
        for y in 0..h {
            for x in 0..w {
                let colour = [[1_000, 2_000], [2_000, 3_000]][y % 2][x % 2];
                let v = (colour + 10 * x + 100 * y) as u16;
                data[y * stride + 2 * x..][..2].copy_from_slice(&v.to_le_bytes());
            }
        }
        data
    }

    fn site(data: &[u8], stride: usize, x: usize, y: usize) -> u16 {
        u16::from_le_bytes([data[y * stride + 2 * x], data[y * stride + 2 * x + 1]])
    }

    #[test]
    fn each_rows_content_moves_by_its_shift_from_its_own_colours_sites() {
        let (w, h, stride) = (12, 10, 28);
        let before = mosaic(w, h, stride);
        // Two sites right: each site its colour's two to the left.
        let mut data = before.clone();
        shake(&mut data, stride, w, h, |_| [2.0, 0.0]);
        assert_eq!(site(&data, stride, 5, 3), site(&before, stride, 3, 3));
        // The left edge held at its colour's first site.
        assert_eq!(site(&data, stride, 1, 3), site(&before, stride, 1, 3));
        assert_eq!(site(&data, stride, 0, 4), site(&before, stride, 0, 4));
        // One site right: halfway between its colour's sites either side, so its colour kept
        // and its ramp moved by one.
        let mut data = before.clone();
        shake(&mut data, stride, w, h, |_| [1.0, 0.0]);
        assert_eq!(site(&data, stride, 6, 2), site(&before, stride, 6, 2) - 10);
        assert_eq!(site(&data, stride, 7, 3), site(&before, stride, 7, 3) - 10);
        // One site right and one down: the mean of its colour's four sites about it, so
        // down the ramp by one column and one row.
        let mut data = before.clone();
        shake(&mut data, stride, w, h, |_| [1.0, 1.0]);
        assert_eq!(site(&data, stride, 6, 4), site(&before, stride, 6, 4) - 110);
        assert_eq!(site(&data, stride, 7, 5), site(&before, stride, 7, 5) - 110);
        // Each row its own: row y moved up by y / 4 of a site, so down the ramp by 25 y.
        let mut data = before.clone();
        shake(&mut data, stride, w, h, |y| [0.0, -(y as f64) / 4.0]);
        for y in 0..h - 3 {
            let want = f64::from(site(&before, stride, 4, y)) + 25.0 * y as f64;
            assert_eq!(
                f64::from(site(&data, stride, 4, y)),
                want.round(),
                "row {y}"
            );
        }
        // The padding is left as it was; no shift, nothing moved.
        assert_eq!(&data[2 * w..stride], &before[2 * w..stride]);
        let mut data = before.clone();
        shake(&mut data, stride, w, h, |_| [0.0, 0.0]);
        assert_eq!(data, before);
        // The bottom edge held at its colour's last row, of either parity.
        let mut data = before.clone();
        shake(&mut data, stride, w, h, |_| [0.0, -4.0]);
        assert_eq!(site(&data, stride, 2, 8), site(&before, stride, 2, 8));
        assert_eq!(site(&data, stride, 2, 9), site(&before, stride, 2, 9));
        assert_eq!(site(&data, stride, 2, 5), site(&before, stride, 2, 9));
    }

    #[test]
    fn a_vibration_sweeps_its_ellipse_and_is_checked() {
        let v = Vibration {
            amplitude_um: [0.6, 0.35],
            frequency: 50.0,
            lag: 0.25,
        };
        v.check().unwrap();
        let [x, y] = v.at(0.005);
        assert!((x - 0.6).abs() < 1e-12 && y.abs() < 1e-12, "{x} {y}");
        let [x, y] = v.at(0.01);
        assert!(x.abs() < 1e-12 && (y - 0.35).abs() < 1e-12, "{x} {y}");
        for bad in [
            Vibration {
                frequency: 0.0,
                ..v
            },
            Vibration {
                amplitude_um: [-0.1, 0.0],
                ..v
            },
            Vibration { lag: f64::NAN, ..v },
        ] {
            assert!(bad.check().is_err(), "{bad:?}");
        }
    }
}
