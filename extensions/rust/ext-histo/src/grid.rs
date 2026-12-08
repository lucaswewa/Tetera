//! The overview's tiles: as few as cover the slide's rectangle with at least the overlap asked,
//! spread evenly so that the outer tiles' edges meet the rectangle's.

/// The most tiles an overview takes.
pub const MOST_TILES: usize = 2_500;

/// A rectangle on the stage, µm: its least and its most x, and y.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rect {
    /// Its least and most x.
    pub x: [f64; 2],
    /// Its least and most y.
    pub y: [f64; 2],
}

impl Rect {
    /// The rectangle with opposite corners `(x0, y0)` and `(x1, y1)`, in either order.
    pub fn new(x0: f64, y0: f64, x1: f64, y1: f64) -> Self {
        Self {
            x: [x0.min(x1), x0.max(x1)],
            y: [y0.min(y1), y0.max(y1)],
        }
    }

    /// Its width and height, µm.
    pub fn size(&self) -> [f64; 2] {
        [self.x[1] - self.x[0], self.y[1] - self.y[0]]
    }
}

/// A tile: its row and column, from 0, and the stage's x and y at its middle, µm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tile {
    /// Its row, from the least y.
    pub row: usize,
    /// Its column, from the least x.
    pub col: usize,
    /// Its middle.
    pub at: [f64; 2],
}

/// The middles along one axis, from `lo` to `hi`, of tiles `field` µm wide overlapping by at
/// least `overlap` of it: one across the middle if the span is no wider than a tile.
fn along(lo: f64, hi: f64, field: f64, overlap: f64) -> Vec<f64> {
    let span = hi - lo;
    if span <= field {
        return vec![f64::midpoint(lo, hi)];
    }
    let step = field * (1.0 - overlap);
    let n = ((span - field) / step).ceil() as usize + 1;
    let pitch = (span - field) / (n - 1) as f64;
    (0..n)
        .map(|i| lo + field / 2.0 + pitch * i as f64)
        .collect()
}

/// The tiles over `rect` of a field `field` µm, `overlap` of it shared at least, row by row
/// from the least y, every other row backwards, so that the stage never goes back across the
/// rectangle: refused, if more than [`MOST_TILES`].
pub fn tiles(rect: Rect, field: [f64; 2], overlap: f64) -> Result<Vec<Tile>, String> {
    if !(field.iter().all(|f| f.is_finite() && *f > 0.0)) {
        return Err(format!("a field of {field:?} µm can't cover a rectangle"));
    }
    let xs = along(rect.x[0], rect.x[1], field[0], overlap);
    let ys = along(rect.y[0], rect.y[1], field[1], overlap);
    let n = xs.len().saturating_mul(ys.len());
    if n > MOST_TILES {
        return Err(format!(
            "the rectangle takes {} × {} tiles, more than {MOST_TILES}: a smaller one, or a \
             lower magnification",
            xs.len(),
            ys.len()
        ));
    }
    let mut tiles = Vec::with_capacity(n);
    for (row, &y) in ys.iter().enumerate() {
        let cols: Vec<usize> = if row % 2 == 0 {
            (0..xs.len()).collect()
        } else {
            (0..xs.len()).rev().collect()
        };
        tiles.extend(cols.into_iter().map(|col| Tile {
            row,
            col,
            at: [xs[col], y],
        }));
    }
    Ok(tiles)
}
