//! Tetera's reports (P4.10d, ADR-0044): what a report is made into, written for Tetera and
//! depending on nothing.
//!
//! - [`markdown`]: Markdown's subset, made into HTML, its text escaped;
//! - [`page`]: one HTML page that holds everything it shows, its styles in it, for paper as
//!   much as for the screen, with no scripts and no address outside itself;
//! - [`figure`]: pictures held in the page, and shapes drawn over them (P4.10d′);
//! - [`chart`]: a histogram or a series of a table's column, in SVG, round numbers along its
//!   axes ([`ticks`]), and [`base64`] for the pictures.
//!
//! ```
//! use tetera_report::page::Page;
//!
//! let mut page = Page::new("Kidney, cortex");
//! page.heading("Found", 2);
//! page.markdown("**12** nuclei, *in focus*.", 1);
//! let html = page.finish();
//! assert!(html.contains("<p><strong>12</strong> nuclei, <em>in focus</em>.</p>"));
//! ```

pub mod base64;
pub mod chart;
pub mod figure;
pub mod markdown;
pub mod page;
pub mod ticks;

pub use markdown::{escape, to_html};
pub use page::Page;
