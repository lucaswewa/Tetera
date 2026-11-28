//! Least squares for calibration (P1.18b): a small solver; the camera-to-stage similarity
//! from stage moves and the image shifts they made; and colour correction from a chart's
//! patches, a 3 × 3 matrix, the CCM, and Finlayson, Mackiewicz and Hurlbert's (2015)
//! root-polynomial fit of degree 2.

use tetera_core::{Error, Result};

/// Solves `a · x = b`, `a` n × n row by row, by Gaussian elimination with partial pivoting.
/// Refused when `a` is singular, or as good as.
pub fn solve(mut a: Vec<Vec<f64>>, mut b: Vec<f64>) -> Result<Vec<f64>> {
    let n = b.len();
    if a.len() != n || a.iter().any(|row| row.len() != n) {
        return Err(Error::invalid_argument(format!(
            "a system of {n} unknowns needs a square matrix of {n} rows"
        )));
    }
    let scale = a.iter().flatten().fold(0.0f64, |m, v| m.max(v.abs()));
    for k in 0..n {
        let pivot = (k..n)
            .max_by(|&i, &j| a[i][k].abs().total_cmp(&a[j][k].abs()))
            .unwrap_or(k);
        let largest = a[pivot][k].abs();
        if largest.is_nan() || largest <= scale * 1e-12 {
            return Err(Error::invalid_argument(
                "the equations don't fix every unknown: more measurements, or different ones, are needed",
            ));
        }
        a.swap(k, pivot);
        b.swap(k, pivot);
        let (done, rest) = a.split_at_mut(k + 1);
        let pivot_row = &done[k];
        for (i, row) in rest.iter_mut().enumerate() {
            let f = row[k] / pivot_row[k];
            for (v, p) in row[k..].iter_mut().zip(&pivot_row[k..]) {
                *v -= f * p;
            }
            b[k + 1 + i] -= f * b[k];
        }
    }
    // Back, each unknown in its right-hand side's place.
    for k in (0..n).rev() {
        let known: f64 = (k + 1..n).map(|j| a[k][j] * b[j]).sum();
        b[k] = (b[k] - known) / a[k][k];
    }
    Ok(b)
}

/// The least-squares fit of a linear map, `y ≈ M · x`, over pairs of `x` and `y`: each row of
/// `M`, one an output, from its normal equations.
pub fn linear_fit(xs: &[Vec<f64>], ys: &[Vec<f64>]) -> Result<Vec<Vec<f64>>> {
    let (Some(x0), Some(y0)) = (xs.first(), ys.first()) else {
        return Err(Error::invalid_argument("a fit needs measurements"));
    };
    let (n, m) = (x0.len(), y0.len());
    if xs.len() != ys.len() || xs.iter().any(|x| x.len() != n) || ys.iter().any(|y| y.len() != m) {
        return Err(Error::invalid_argument(
            "a fit's measurements pair inputs and outputs, each of one size",
        ));
    }
    let normal: Vec<Vec<f64>> = (0..n)
        .map(|i| {
            (0..n)
                .map(|j| xs.iter().map(|x| x[i] * x[j]).sum())
                .collect()
        })
        .collect();
    (0..m)
        .map(|r| {
            let rhs = (0..n)
                .map(|i| xs.iter().zip(ys).map(|(x, y)| x[i] * y[r]).sum())
                .collect();
            solve(normal.clone(), rhs)
        })
        .collect()
}

/// The camera against the stage, from stage moves and the image shifts they made.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Similarity {
    /// A pixel of the shifts at the stage, in the moves' unit.
    pub pixel: f64,
    /// The image's rows against the stage's x axis, radians, counterclockwise in the stage's
    /// coordinates.
    pub angle: f64,
    /// The fitted map, `s = A · Δ`, row by row, before it is made a similarity.
    pub matrix: [[f64; 2]; 2],
    /// The fit's residual, pixels rms.
    pub residual: f64,
    /// What isn't a similarity: the difference in scale between the stage's axes, a share
    /// of their mean.
    pub anisotropy: f64,
}

/// The similarity from moves `Δ`, the stage's, and the shifts `s` they made, pixels: moving
/// the stage by Δ moves the image by `s = −R(−θ) · Δ / p` (P1.18b's spec), so `−A`, the
/// least-squares fit of `s = A · Δ`, is nearest the similarity `R(−θ) / p`.
pub fn similarity(moves: &[([f64; 2], [f64; 2])]) -> Result<Similarity> {
    let xs: Vec<Vec<f64>> = moves.iter().map(|(d, _)| d.to_vec()).collect();
    let ys: Vec<Vec<f64>> = moves.iter().map(|(_, s)| s.to_vec()).collect();
    let fitted = linear_fit(&xs, &ys)?;
    let matrix = [[fitted[0][0], fitted[0][1]], [fitted[1][0], fitted[1][1]]];
    let a = matrix.map(|row| row.map(|v| -v));
    let (cos, sin) = (a[0][0] + a[1][1], a[0][1] - a[1][0]);
    let inverse_pixel = 0.5 * cos.hypot(sin);
    if inverse_pixel.is_nan() || inverse_pixel <= 0.0 {
        return Err(Error::invalid_argument(
            "the image didn't move with the stage: no pixel size from these moves",
        ));
    }
    let residual = (moves
        .iter()
        .map(|(d, s)| {
            let fx = matrix[0][0] * d[0] + matrix[0][1] * d[1];
            let fy = matrix[1][0] * d[0] + matrix[1][1] * d[1];
            (s[0] - fx).powi(2) + (s[1] - fy).powi(2)
        })
        .sum::<f64>()
        / moves.len() as f64)
        .sqrt();
    let (sx, sy) = (
        matrix[0][0].hypot(matrix[1][0]),
        matrix[0][1].hypot(matrix[1][1]),
    );
    Ok(Similarity {
        pixel: 1.0 / inverse_pixel,
        angle: sin.atan2(cos),
        matrix,
        residual,
        anisotropy: (sx - sy) / (0.5 * (sx + sy)),
    })
}

/// The CCM: the 3 × 3 matrix `M` minimising `Σ |M · n − t|²` over the patches' colours `n`
/// and their references `t`.
pub fn ccm(colours: &[[f64; 3]], references: &[[f64; 3]]) -> Result<[[f64; 3]; 3]> {
    let xs: Vec<Vec<f64>> = colours.iter().map(|c| c.to_vec()).collect();
    let ys: Vec<Vec<f64>> = references.iter().map(|t| t.to_vec()).collect();
    let m = linear_fit(&xs, &ys)?;
    Ok([0, 1, 2].map(|r| [m[r][0], m[r][1], m[r][2]]))
}

/// A colour through a 3 × 3 matrix.
pub fn apply(m: &[[f64; 3]; 3], c: [f64; 3]) -> [f64; 3] {
    m.map(|row| row[0] * c[0] + row[1] * c[1] + row[2] * c[2])
}

/// A root-polynomial colour correction of degree 2: `(r, g, b, √(rg), √(gb), √(rb))` mapped
/// by a 3 × 6 matrix. Scaling a colour scales its terms alike, so its error doesn't change
/// with the light's brightness, as a polynomial's would.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RootPolynomial {
    /// The matrix, row by row: red's, green's and blue's.
    pub matrix: [[f64; 6]; 3],
}

impl RootPolynomial {
    /// A colour's terms, a channel below zero taken as zero under the roots.
    pub fn terms(c: [f64; 3]) -> [f64; 6] {
        let [r, g, b] = c.map(|v| v.max(0.0));
        [
            c[0],
            c[1],
            c[2],
            (r * g).sqrt(),
            (g * b).sqrt(),
            (r * b).sqrt(),
        ]
    }

    /// The least-squares fit from the patches' colours to their references.
    pub fn fit(colours: &[[f64; 3]], references: &[[f64; 3]]) -> Result<Self> {
        let xs: Vec<Vec<f64>> = colours.iter().map(|c| Self::terms(*c).to_vec()).collect();
        let ys: Vec<Vec<f64>> = references.iter().map(|t| t.to_vec()).collect();
        let m = linear_fit(&xs, &ys)?;
        Ok(Self {
            matrix: [0, 1, 2].map(|r| std::array::from_fn(|k| m[r][k])),
        })
    }

    /// A colour corrected.
    pub fn apply(&self, c: [f64; 3]) -> [f64; 3] {
        let t = Self::terms(c);
        self.matrix
            .map(|row| row.iter().zip(&t).map(|(m, v)| m * v).sum())
    }
}

#[cfg(test)]
mod tests;
