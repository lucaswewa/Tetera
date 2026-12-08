//! `ext-histo`, Tetera's histo scan (P3.09a): a slide's tissue found quickly, as the workflow
//! of an extension, `org.tetera.histo`.
//!
//! - **[`histo.overview`](HistoOverview):** the slide's rectangle in one pass at one z, the
//!   camera binned, each tile through `raw-to-colour` and placed by where the stage was; the
//!   tissue found in the overview by its optical density and Otsu's level, its holes filled
//!   and specks removed, and its regions, each a box about a part of it; then its focus map
//!   (P3.09a′), autofocus at points spread over the tissue and a surface fitted to them.
//!
//! The methods, and their literature, are in P3.09a's and P3.09a′'s notes. The scan of the
//! tissue is P3.09b's.

#![forbid(unsafe_code)]

pub mod focus;
pub mod grid;
pub mod overview;
pub mod tissue;
mod workflow;

pub use workflow::{
    FocusMap, FocusPoint, Found, HistoOverview, MOST_FOCUS_POINTS, OverviewParams, RECIPE, find,
};

tetera_ext_sdk::export!(workflows: [HistoOverview]);

#[cfg(test)]
mod tests;
