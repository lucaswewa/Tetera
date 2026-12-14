//! A report's pictures (P4.10d′): a JPEG held in the page as a `data:` address, and shapes
//! drawn over it in SVG, in the pixels of the frame they are of.
//!
//! - **The shapes are stretched with the picture,** their viewBox the frame's, so a picture
//!   made smaller to fit the page needs nothing more of them; their lines keep their width.
//! - **Each is drawn twice,** a dark halo under its colour, to be seen on any stain.
//! - **Labels are drawn for at most [`MOST_LABELS`] shapes:** over thousands of outlines, they
//!   would hide the picture.
//! - **A picture is at most [`MOST_SIDE`] pixels either way** ([`fitted`]): enough for a page
//!   printed at 300 dots an inch, 13.5 cm across.

use crate::base64;
use crate::chart::n;
use crate::markdown::escape;
use std::fmt::Write;

/// The most shapes whose labels are drawn.
pub const MOST_LABELS: usize = 100;

/// The most pixels a picture is, either way.
pub const MOST_SIDE: u32 = 1600;

/// Where a shape is, in its frame's pixels from its top left corner.
#[derive(Debug, Clone, PartialEq)]
pub enum Mark {
    /// A point.
    Point([f64; 2]),
    /// A line through its points.
    Line(Vec<[f64; 2]>),
    /// A polygon, closed.
    Polygon(Vec<[f64; 2]>),
    /// A box: its top left corner, and its width and height.
    Box([f64; 2], [f64; 2]),
}

/// A shape, and what it is of.
#[derive(Debug, Clone, PartialEq)]
pub struct Marked {
    /// Where it is.
    pub mark: Mark,
    /// Its label, none if empty.
    pub label: String,
}

/// Points as SVG's `points` has them.
fn points(points: &[[f64; 2]]) -> String {
    let each: Vec<String> = points
        .iter()
        .map(|[x, y]| format!("{},{}", n(*x), n(*y)))
        .collect();
    each.join(" ")
}

/// `marks` drawn over a picture of a frame `size` pixels: an SVG to lay over it, its viewBox the
/// frame's.
pub fn overlay(size: [u32; 2], marks: &[Marked]) -> String {
    let side = f64::from(size[0].max(size[1]).max(1));
    // A point's dot and a label's text, at a size for the frame, not for its pixels.
    let (radius, text) = (side / 150.0, side / 50.0);
    let mut shapes = String::new();
    for marked in marks {
        let _ = writeln!(
            shapes,
            "{}",
            match &marked.mark {
                Mark::Point([x, y]) => format!(
                    "<circle cx=\"{}\" cy=\"{}\" r=\"{}\"/>",
                    n(*x),
                    n(*y),
                    n(radius)
                ),
                Mark::Line(line) => format!("<polyline points=\"{}\"/>", points(line)),
                Mark::Polygon(polygon) => format!("<polygon points=\"{}\"/>", points(polygon)),
                Mark::Box([x, y], [w, h]) => format!(
                    "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/>",
                    n(*x),
                    n(*y),
                    n(*w),
                    n(*h)
                ),
            }
        );
    }
    let mut labels = String::new();
    if marks.len() <= MOST_LABELS {
        for marked in marks.iter().filter(|m| !m.label.is_empty()) {
            // By its first point, or its box's corner.
            let [x, y] = match &marked.mark {
                Mark::Point(at) | Mark::Box(at, _) => *at,
                Mark::Line(all) | Mark::Polygon(all) => all.first().copied().unwrap_or_default(),
            };
            let _ = writeln!(
                labels,
                "<text x=\"{}\" y=\"{}\">{}</text>",
                n(x + radius * 1.5),
                n(y - radius * 1.5),
                escape(&marked.label)
            );
        }
    }
    format!(
        "<svg class=\"marks\" viewBox=\"0 0 {} {}\" preserveAspectRatio=\"none\" aria-hidden=\"true\">\n\
         <g class=\"halo\">\n{shapes}</g>\n<g class=\"mark\">\n{shapes}</g>\n\
         <g class=\"labels\" font-size=\"{}\">\n{labels}</g>\n</svg>",
        size[0],
        size[1],
        n(text)
    )
}

/// `samples`, `size` pixels of `channels` 8-bit samples each, interleaved, made at most `most`
/// pixels either way, or as they are if they are so already. Each pixel is the mean of a square
/// `k` pixels a side, `k` the least whole number that fits them, or of fewer at the right and
/// bottom edges, rounded to the nearest; the sides are divided by `k`, rounded up.
pub fn fitted(samples: &[u8], size: [u32; 2], channels: u8, most: u32) -> (Vec<u8>, [u32; 2]) {
    let k = size[0].max(size[1]).div_ceil(most.max(1)).max(1);
    if k == 1 {
        return (samples.to_vec(), size);
    }
    let made = size.map(|side| side.div_ceil(k));
    let [w, h, k, c] = [size[0], size[1], k, u32::from(channels)].map(|v| v as usize);
    let mut out = Vec::with_capacity(made[0] as usize * made[1] as usize * c);
    for y0 in (0..h).step_by(k) {
        let rows = y0..(y0 + k).min(h);
        for x0 in (0..w).step_by(k) {
            let columns = x0..(x0 + k).min(w);
            let n = (rows.len() * columns.len()) as u32;
            for channel in 0..c {
                let sum: u32 = rows
                    .clone()
                    .flat_map(|y| columns.clone().map(move |x| (y * w + x) * c + channel))
                    .map(|at| u32::from(samples[at]))
                    .sum();
                out.push(((sum + n / 2) / n) as u8);
            }
        }
    }
    (out, made)
}

/// A picture: `jpeg`, `size` pixels, as an `<img>` holding it, its alternative text `alt`.
pub fn picture(jpeg: &[u8], size: [u32; 2], alt: &str) -> String {
    format!(
        "<img src=\"data:image/jpeg;base64,{}\" width=\"{}\" height=\"{}\" alt=\"{}\">",
        base64::encode(jpeg),
        size[0],
        size[1],
        escape(alt)
    )
}

#[cfg(test)]
mod tests;
