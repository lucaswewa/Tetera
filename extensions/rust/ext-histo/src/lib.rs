//! `ext-histo`, Tetera's histo scan (P3.09a, P3.09a′, P3.09b′): a slide's tissue found
//! quickly, and scanned, as the workflows of an extension, `org.tetera.histo`.
//!
//! - **[`histo.overview`](HistoOverview):** the slide's rectangle in one pass at one z, the
//!   camera binned, each tile through `raw-to-colour` and placed by where the stage was; the
//!   tissue found in the overview by its optical density and Otsu's level, its holes filled
//!   and specks removed, and its regions, each a box about a part of it; then its focus map
//!   (P3.09a′), autofocus at points spread over the tissue and a surface fitted to them.
//!
//! - **[`histo.scan`](HistoScan):** the slide from its rectangle to a stitched picture of each
//!   region of its tissue (P3.09b′): the overview, the tissue and the focus map, then the tiles
//!   over the tissue alone, the camera unbinned, each at the map's z, stitched a region at a
//!   time by the library `stitching` (P3.09b) into a large pyramid; and the overview as a
//!   pyramid too, the slide the regions lie on.
//!
//! The methods, and their literature, are in P3.09a's and P3.09a′'s notes.

#![forbid(unsafe_code)]

pub mod focus;
pub mod grid;
pub mod overview;
pub mod scan;
pub mod tissue;
mod workflow;

pub use scan::{HistoScan, ScanParams};
pub use workflow::{
    FocusMap, FocusPoint, Found, HistoOverview, MOST_FOCUS_POINTS, OverviewParams, RECIPE,
    Surveyed, find, survey,
};

tetera_ext_sdk::export!(workflows: [HistoOverview, HistoScan]);

#[cfg(test)]
mod tests;
