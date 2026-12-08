//! `ext-histo`, Tetera's histo scan (P3.09a): a slide's tissue found quickly, as the workflow
//! of an extension, `org.tetera.histo`.
//!
//! - **[`histo.overview`](HistoOverview):** the slide's rectangle in one pass at one z, the
//!   camera binned, each tile through `raw-to-colour` and placed by where the stage was; the
//!   tissue found in the overview by its optical density and Otsu's level, its holes filled
//!   and specks removed, and its regions, each a box about a part of it.
//!
//! The method, and its literature, are in P3.09a's notes. The focus map is P3.09a′'s; the
//! scan of the tissue, P3.09b's.

#![forbid(unsafe_code)]

pub mod grid;
pub mod overview;
pub mod tissue;
mod workflow;

pub use workflow::{Found, HistoOverview, OverviewParams, RECIPE, find};

tetera_ext_sdk::export!(workflows: [HistoOverview]);

#[cfg(test)]
mod tests;
