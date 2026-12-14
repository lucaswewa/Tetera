//! Charts of a table's column (P4.10d′), drawn as SVG to be held in a report's page: a histogram
//! of its values, or its values in its rows' order.
//!
//! - **One measure on one axis,** its round numbers along it ([`crate::ticks`]); a count, or the
//!   row, on the other.
//! - **Thin marks:** bars with a gap between them, a line of 2 pixels, a dot for a value alone
//!   between gaps.
//! - **Its colours are the page's,** by class, and its text escaped.

use crate::markdown::escape;
use crate::ticks::{Ticks, label, ticks};
use std::fmt::Write;

/// The most bins a histogram has.
pub const MOST_BINS: usize = 100;

/// The chart's size, as drawn: the page scales it to its width.
const SIZE: [f64; 2] = [640.0, 300.0];
/// The plot within it: its left, top, right and bottom.
const PLOT: [f64; 4] = [64.0, 16.0, 624.0, 248.0];

/// A histogram's bins: where the first begins, their width, and each one's count.
#[derive(Debug, Clone, PartialEq)]
pub struct Bins {
    /// Where the first begins.
    pub from: f64,
    /// Each one's width.
    pub width: f64,
    /// How many values fall in each, the last holding its upper edge too.
    pub counts: Vec<u64>,
}

/// The bins for `n` values by Sturges' rule, ⌈log₂ n⌉ + 1, at most [`MOST_BINS`].
pub fn sturges(n: usize) -> usize {
    match n {
        0 | 1 => 1,
        n => ((n as f64).log2().ceil() as usize + 1).min(MOST_BINS),
    }
}

/// `values`' finite ones in `bins` bins (at least 1, at most [`MOST_BINS`]) from the least to
/// the most, or Sturges' number if none is given; none if no value is finite. Values all the
/// same are a bin 1 wide about them.
pub fn bins(values: &[f64], bins: Option<usize>) -> Option<Bins> {
    let finite: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    let lo = finite.iter().copied().reduce(f64::min)?;
    let hi = finite.iter().copied().reduce(f64::max)?;
    let n = bins
        .unwrap_or_else(|| sturges(finite.len()))
        .clamp(1, MOST_BINS);
    let (from, width, n) = if hi > lo {
        (lo, (hi - lo) / n as f64, n)
    } else {
        (lo - 0.5, 1.0, 1)
    };
    let mut counts = vec![0; n];
    for v in finite {
        let k = ((v - from) / width).floor() as usize;
        counts[k.min(n - 1)] += 1;
    }
    Some(Bins {
        from,
        width,
        counts,
    })
}

/// A number for an SVG attribute: two places, its trailing zeros dropped.
pub(crate) fn n(value: f64) -> String {
    let text = format!("{value:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    match text {
        "-0" => "0".to_owned(),
        _ => text.to_owned(),
    }
}

/// Where `value` lies from `lo` to `hi`, along `from` to `to`.
fn scale(value: f64, [lo, hi]: [f64; 2], [from, to]: [f64; 2]) -> f64 {
    from + (value - lo) / (hi - lo) * (to - from)
}

/// The span `ticks` covers, `lo` to `hi` at least: from a round number at or below `lo` to one at
/// or above `hi`.
fn span(lo: f64, hi: f64) -> (f64, f64, Ticks) {
    let (lo, hi) = if hi > lo {
        (lo, hi)
    } else {
        (lo - 1.0, hi + 1.0)
    };
    let rough = ticks(lo, hi, 5);
    let step = rough.step;
    let (lo, hi) = ((lo / step).floor() * step, (hi / step).ceil() * step);
    (lo, hi, ticks(lo, hi, 5))
}

/// The chart's frame: its title for those who hear it, its axes, their round numbers and their
/// names, around `marks`.
fn drawn(
    title: &str,
    [x_name, y_name]: [&str; 2],
    [x_span, y_span]: [[f64; 2]; 2],
    [x_ticks, y_ticks]: [&Ticks; 2],
    marks: &str,
) -> String {
    let [left, top, right, bottom] = PLOT;
    let mut out = String::new();
    let _ = writeln!(
        out,
        "<svg class=\"chart\" viewBox=\"0 0 {} {}\" width=\"{}\" height=\"{}\" role=\"img\" \
         aria-label=\"{}\">",
        SIZE[0],
        SIZE[1],
        SIZE[0],
        SIZE[1],
        escape(title)
    );
    for &v in &y_ticks.values {
        let y = n(scale(v, y_span, [bottom, top]));
        let _ = writeln!(
            out,
            "<line class=\"grid\" x1=\"{left}\" x2=\"{right}\" y1=\"{y}\" y2=\"{y}\"/>\
             <text class=\"y\" x=\"{}\" y=\"{y}\">{}</text>",
            left - 6.0,
            label(v, y_ticks.step)
        );
    }
    for &v in &x_ticks.values {
        let x = n(scale(v, x_span, [left, right]));
        let _ = writeln!(
            out,
            "<line class=\"axis\" x1=\"{x}\" x2=\"{x}\" y1=\"{bottom}\" y2=\"{}\"/>\
             <text class=\"x\" x=\"{x}\" y=\"{}\">{}</text>",
            bottom + 5.0,
            bottom + 18.0,
            label(v, x_ticks.step)
        );
    }
    out.push_str(marks);
    let _ = write!(
        out,
        "<line class=\"axis\" x1=\"{left}\" x2=\"{right}\" y1=\"{bottom}\" y2=\"{bottom}\"/>\n\
         <text class=\"name x\" x=\"{}\" y=\"{}\">{}</text>\n\
         <text class=\"name y\" transform=\"translate(14 {}) rotate(-90)\">{}</text>\n</svg>",
        n((left + right) / 2.0),
        SIZE[1] - 8.0,
        escape(x_name),
        n((top + bottom) / 2.0),
        escape(y_name)
    );
    out
}

/// A chart that has nothing to show, saying so.
fn nothing(title: &str, why: &str) -> String {
    format!(
        "<svg class=\"chart\" viewBox=\"0 0 {} 60\" width=\"{}\" height=\"60\" role=\"img\" \
         aria-label=\"{}\">\n<text class=\"none\" x=\"{}\" y=\"34\">{}</text>\n</svg>",
        SIZE[0],
        SIZE[0],
        escape(title),
        PLOT[0],
        escape(why)
    )
}

/// A histogram of `values`, the column `name`, in `bins` bins or Sturges' number: a bar a bin,
/// its height the bin's count.
pub fn histogram(title: &str, name: &str, values: &[f64], bins: Option<usize>) -> String {
    let Some(made) = self::bins(values, bins) else {
        return nothing(title, "No values to chart.");
    };
    let [left, top, right, bottom] = PLOT;
    let to = made.from + made.width * made.counts.len() as f64;
    // Counts by whole numbers, up to a round one at or above the most.
    let most = made.counts.iter().copied().max().unwrap_or(1) as f64;
    let step = ticks(0.0, most, 5).step.max(1.0);
    let top_count = (most / step).ceil() * step;
    let y = ticks(0.0, top_count, (top_count / step) as usize);
    let x = ticks(made.from, to, 6);
    let mut marks = String::new();
    for (k, &count) in made.counts.iter().enumerate() {
        let edge = |k: usize| {
            scale(
                made.from + made.width * k as f64,
                [made.from, to],
                [left, right],
            )
        };
        let (x0, x1) = (edge(k), edge(k + 1));
        // A gap of 2 pixels between bars, which are 3.6 at least, a hundred across 560.
        let width = x1 - x0 - 2.0;
        let height = scale(count as f64, [0.0, top_count], [0.0, bottom - top]);
        let _ = writeln!(
            marks,
            "<rect class=\"bar\" x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"/>",
            n(x0 + 1.0),
            n(bottom - height),
            n(width),
            n(height)
        );
    }
    drawn(
        title,
        [name, "count"],
        [[made.from, to], [0.0, top_count]],
        [&x, &y],
        &marks,
    )
}

/// A run of points ended: a line through them, or a dot for one alone.
fn flush(run: &mut Vec<String>, marks: &mut String) {
    match run.as_slice() {
        [] => {}
        [one] => {
            let (x, y) = one.split_once(',').unwrap_or_default();
            let _ = writeln!(
                marks,
                "<circle class=\"dot\" cx=\"{x}\" cy=\"{y}\" r=\"3\"/>"
            );
        }
        _ => {
            let _ = writeln!(
                marks,
                "<polyline class=\"line\" points=\"{}\"/>",
                run.join(" ")
            );
        }
    }
    run.clear();
}

/// `values`, the column `name`, in their rows' order: a line through each run of rows that have
/// one, a dot for a value alone between gaps.
pub fn series(title: &str, name: &str, values: &[Option<f64>]) -> String {
    let finite = || values.iter().flatten().copied().filter(|v| v.is_finite());
    let (Some(lo), Some(hi)) = (finite().reduce(f64::min), finite().reduce(f64::max)) else {
        return nothing(title, "No values to chart.");
    };
    let [left, top, right, bottom] = PLOT;
    let (lo, hi, y) = span(lo, hi);
    let rows = [1.0, values.len().max(2) as f64];
    let x = ticks(rows[0], rows[1], 6);
    // Rows by whole numbers.
    let x = match x.step < 1.0 {
        true => ticks(rows[0], rows[1], (rows[1] - rows[0]) as usize),
        false => x,
    };
    let at = |k: usize, v: f64| {
        format!(
            "{},{}",
            n(scale((k + 1) as f64, rows, [left, right])),
            n(scale(v, [lo, hi], [bottom, top]))
        )
    };
    let mut marks = String::new();
    let mut run: Vec<String> = Vec::new();
    for (k, v) in values.iter().enumerate() {
        match v.filter(|v| v.is_finite()) {
            Some(v) => run.push(at(k, v)),
            None => flush(&mut run, &mut marks),
        }
    }
    flush(&mut run, &mut marks);
    drawn(title, ["row", name], [rows, [lo, hi]], [&x, &y], &marks)
}

#[cfg(test)]
mod tests;
