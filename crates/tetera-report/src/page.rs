//! A report's page (P4.10d, ADR-0044): one HTML file that holds everything it shows.
//!
//! - **Its styles are in it,** for paper as much as for the screen: light, A4 when printed, its
//!   margins; no figure and no table's row broken across pages, and a table's header again on
//!   each page it runs onto.
//! - **It has no scripts,** and no address outside itself: its text is escaped, and what it
//!   shows is in it.

use crate::figure::{Marked, overlay, picture};
use crate::markdown::{escape, to_html};
use std::fmt::Write;

/// The most rows of a table that a page shows.
pub const MOST_ROWS: usize = 1000;

/// The page's styles: its colours its own, for paper, whatever the app's theme.
const STYLE: &str = "\
:root { color-scheme: light; }
html { background: #fff; color: #1b1b1f; }
body { margin: 0 auto; max-width: 46rem; padding: 2rem 1.5rem; font: 11pt/1.5 system-ui, sans-serif; }
h1 { font-size: 1.6em; margin: 0 0 0.75em; }
h2 { font-size: 1.3em; margin: 1.5em 0 0.5em; }
h3 { font-size: 1.1em; margin: 1.25em 0 0.4em; }
h4, h5, h6 { font-size: 1em; margin: 1em 0 0.3em; }
p, ul, ol { margin: 0 0 0.75em; }
table { border-collapse: collapse; margin: 0 0 1.25em; font-variant-numeric: tabular-nums; }
caption { caption-side: top; text-align: left; color: #55555c; font-size: 0.9em; padding-bottom: 0.25em; }
th, td { padding: 0.2em 0.6em; border-bottom: 1px solid #d4d4da; text-align: left; vertical-align: top; }
th { border-bottom-color: #8a8a92; }
.n, .r { text-align: right; }
.c { text-align: center; }
figure { margin: 0 0 1.25em; }
figcaption { color: #55555c; font-size: 0.9em; padding-top: 0.25em; }
img, svg { display: block; max-width: 100%; height: auto; }
.picture { position: relative; display: inline-block; max-width: 100%; vertical-align: top; }
.picture svg { position: absolute; inset: 0; width: 100%; height: 100%; overflow: visible; }
.marks * { fill: none; vector-effect: non-scaling-stroke; stroke-linejoin: round; }
.marks .halo { stroke: #000; stroke-opacity: 0.6; stroke-width: 3.5; }
.marks .mark { stroke: #ffd21f; stroke-width: 1.5; }
.marks text { fill: #ffd21f; stroke: #000; stroke-opacity: 0.6; stroke-width: 3; paint-order: stroke; font-family: system-ui, sans-serif; }
.chart text { fill: #55555c; font-size: 12px; font-family: system-ui, sans-serif; }
.chart text.x, .chart text.name, .chart text.none { text-anchor: middle; }
.chart text.y { text-anchor: end; dominant-baseline: middle; }
.chart text.name { fill: #1b1b1f; }
.chart text.none { text-anchor: start; }
.chart .grid { stroke: #e3e3e8; }
.chart .axis { stroke: #8a8a92; }
.chart .bar, .chart .dot { fill: #3b6ea8; }
.chart .line { fill: none; stroke: #3b6ea8; stroke-width: 2; stroke-linejoin: round; }
@page { size: A4; margin: 18mm 16mm; }
@media print {
  body { max-width: none; padding: 0; font-size: 10pt; }
  figure, img, svg, tr { break-inside: avoid; }
  h1, h2, h3, h4, h5, h6, caption { break-after: avoid; }
  thead { display: table-header-group; }
}
";

/// A report's page, made a block at a time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    title: String,
    body: String,
}

/// `n` with its thousands grouped: 12,345.
fn grouped(n: usize) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (k, c) in digits.chars().enumerate() {
        if k > 0 && (digits.len() - k).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

impl Page {
    /// A page titled `title`, empty: its title its browser's, not a heading, until one is put.
    pub fn new(title: &str) -> Self {
        Self {
            title: title.to_owned(),
            body: String::new(),
        }
    }

    /// A heading of level `level`, `<h1>` to `<h6>`.
    pub fn heading(&mut self, text: &str, level: u8) {
        let level = level.clamp(1, 6);
        let _ = writeln!(self.body, "<h{level}>{}</h{level}>", escape(text));
    }

    /// Text in Markdown's subset, its headings `shift` levels lower.
    pub fn markdown(&mut self, markdown: &str, shift: u8) {
        self.body.push_str(&to_html(markdown, shift));
    }

    /// A table: its caption, its columns' names, and its rows, of which its first
    /// [`MOST_ROWS`]. A column whose every cell that has a value is a number is aligned to the
    /// right.
    pub fn table(&mut self, caption: &str, columns: &[String], rows: &[Vec<String>]) {
        let number = |cell: &str| cell.parse::<f64>().is_ok_and(f64::is_finite);
        let numbers: Vec<bool> = (0..columns.len())
            .map(|k| {
                let mut cells = rows
                    .iter()
                    .filter_map(|row| row.get(k))
                    .filter(|c| !c.is_empty());
                let mut any = false;
                cells.all(|cell| {
                    any = true;
                    number(cell)
                }) && any
            })
            .collect();
        let class = |k: usize| if numbers[k] { " class=\"n\"" } else { "" };
        let shown = &rows[..rows.len().min(MOST_ROWS)];
        let caption = match rows.len() {
            n if n > MOST_ROWS => format!(
                "{}: its first {} rows of {}",
                escape(caption),
                grouped(MOST_ROWS),
                grouped(n)
            ),
            _ => escape(caption),
        };
        let out = &mut self.body;
        let _ = write!(out, "<table>\n<caption>{caption}</caption>\n<thead>\n<tr>");
        for (k, name) in columns.iter().enumerate() {
            let _ = write!(out, "<th{}>{}</th>", class(k), escape(name));
        }
        out.push_str("</tr>\n</thead>\n<tbody>\n");
        for row in shown {
            out.push_str("<tr>");
            for k in 0..columns.len() {
                let cell = row.get(k).map_or("", String::as_str);
                let _ = write!(out, "<td{}>{}</td>", class(k), escape(cell));
            }
            out.push_str("</tr>\n");
        }
        out.push_str("</tbody>\n</table>\n");
    }

    /// A picture, `jpeg` of `size` pixels, and its caption; and shapes drawn over it, if given:
    /// the size of the frame it shows, and the shapes in that frame's pixels.
    pub fn figure(
        &mut self,
        caption: &str,
        jpeg: &[u8],
        size: [u32; 2],
        marks: Option<([u32; 2], &[Marked])>,
    ) {
        let over = marks.map_or_else(String::new, |(frame, marks)| overlay(frame, marks));
        let _ = write!(
            self.body,
            "<figure>\n<div class=\"picture\">{}{over}</div>\n<figcaption>{}</figcaption>\n</figure>\n",
            picture(jpeg, size, caption),
            escape(caption)
        );
    }

    /// A chart, `svg` as [`crate::chart`] draws it, and its caption.
    pub fn chart(&mut self, caption: &str, svg: &str) {
        let _ = write!(
            self.body,
            "<figure>\n{svg}\n<figcaption>{}</figcaption>\n</figure>\n",
            escape(caption)
        );
    }

    /// The page, whole.
    pub fn finish(self) -> String {
        format!(
            "<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n\
             <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
             <title>{}</title>\n<style>\n{STYLE}</style>\n</head>\n<body>\n<main>\n{}</main>\n\
             </body>\n</html>\n",
            escape(&self.title),
            self.body
        )
    }
}

/// What `html` would fetch from outside itself, each by the tag or the style that would: an
/// element that loads what it names, an attribute or a style's `url(…)` whose address isn't a
/// `data:` one or a `#` within the page, and an `@import`. Its text is escaped, so a `<` in it
/// begins a tag.
pub fn outside(html: &str) -> Vec<String> {
    const LOADERS: [&str; 12] = [
        "script", "link", "iframe", "frame", "object", "embed", "applet", "base", "audio", "video",
        "source", "track",
    ];
    const ADDRESSES: [&str; 8] = [
        "src=",
        "href=",
        "srcset=",
        "action=",
        "formaction=",
        "poster=",
        "data=",
        "background=",
    ];
    let inside = |value: &str| {
        let value = value.trim_start_matches(['"', '\'', ' ']);
        value.starts_with("data:") || value.starts_with('#')
    };
    // Each `url(…)` and `@import` in a style.
    let styled = |css: &str| {
        let css = css.to_lowercase();
        css.contains("@import")
            || css
                .match_indices("url(")
                .any(|(at, _)| !inside(&css[at + 4..]))
    };
    let mut found = Vec::new();
    let mut rest = html;
    while let Some(open) = rest.find('<') {
        let after = &rest[open + 1..];
        let Some(close) = after.find('>') else {
            break;
        };
        let tag = &after[..close];
        rest = &after[close + 1..];
        let lower = tag.to_lowercase();
        // A closing tag loads nothing.
        if lower.starts_with('/') {
            continue;
        }
        let name: String = lower
            .chars()
            .take_while(char::is_ascii_alphanumeric)
            .collect();
        let addressed = ADDRESSES.iter().any(|attribute| {
            lower.match_indices(attribute).any(|(at, _)| {
                lower[..at].ends_with(char::is_whitespace)
                    && !inside(&lower[at + attribute.len()..])
            })
        });
        if LOADERS.contains(&name.as_str()) || addressed || styled(tag) {
            found.push(format!("<{tag}>"));
        }
        if name == "style" {
            let end = rest.find("</style>").unwrap_or(rest.len());
            if styled(&rest[..end]) {
                found.push(format!("<style>{}", &rest[..end.min(60)]));
            }
            rest = &rest[end..];
        }
    }
    found
}

#[cfg(test)]
mod tests;
