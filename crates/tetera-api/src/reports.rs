//! Reports (P4.10d, ADR-0044): a dataset's results made into one HTML page that holds everything
//! it shows, kept as a `report` artifact's `report.html`; and the route that serves a report's
//! page, sandboxed.
//!
//! - **A report is a list of [`Block`]s,** made into a page by [`render`] from the dataset's
//!   artifacts: a heading, text in Markdown's subset ([`tetera_report::markdown`]), a table;
//!   and its figures (P4.10d′), a frame, an image, annotations over their frame, the user's
//!   shapes measured, and a chart of a table's column, every picture held in the page; and an
//!   extension's Markdown report (P4.10d″).
//! - **Templates** ([`templates`], P4.10d″): blocks kept to be made of any dataset, filled from
//!   it; and the `reports` Thing ([`thing`]), which keeps them and makes a report as a job.
//! - **The route** serves a report artifact's page: its `report.html` as it was kept, or an
//!   extension's `report.md` made into one. It is shown, not downloaded, and [`POLICY`] keeps it
//!   from running scripts or fetching anything.

use crate::zoom::look::LookQuery;
use figures::Developing;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use teta_wot::http::axum::Router;
use teta_wot::http::axum::extract::{Path, State};
use teta_wot::http::axum::http::{StatusCode, header};
use teta_wot::http::axum::response::{IntoResponse, Response};
use teta_wot::http::axum::routing::get;
use tetera_core::{Error, ErrorKind, Result};
use tetera_report::Page;
use tetera_report::chart::MOST_BINS;
use tetera_report::figure::Marked;
use tetera_store::{ArtifactInfo, ReportText, Store};
use tetera_workflows::develop::Darkroom;

mod figures;
pub mod templates;
pub mod thing;

/// A report artifact's page.
pub const REPORT: &str = "/api/v1/reports/{id}";

/// The page's policy: sandboxed, so it runs no scripts and sends nothing; nothing fetched, its
/// pictures its own `data:` ones and its styles in it. The page around it may print it, as it is
/// of the same origin (`allow-same-origin`, which without scripts lets it do nothing more) and
/// may print (`allow-modals`).
pub const POLICY: &str = "sandbox allow-same-origin allow-modals; default-src 'none'; \
                          img-src data:; style-src 'unsafe-inline'";

/// A block of a report.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Block {
    /// A heading under the report's title: of level 2, a section's, to 6.
    Heading {
        /// Its text.
        text: String,
        /// Its level, from 2 to 6.
        #[serde(default = "section")]
        level: u8,
    },
    /// Text in Markdown's subset, its headings under the report's title.
    Text {
        /// The text, in Markdown's subset.
        #[schemars(extend("contentMediaType" = "text/markdown"))]
        markdown: String,
    },
    /// A table artifact of the dataset's, its first thousand rows at most.
    Table {
        /// The artifact: its id in a report, its name in a template.
        artifact: String,
        /// Its caption: the artifact's name if not given.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        caption: Option<String>,
    },
    /// A frame of the dataset, developed as the viewer shows it (P4.10d′): a region of it, if
    /// given, through a look.
    Frame {
        /// The frame, from 0.
        frame: u64,
        /// The region of it shown: the whole frame if not given.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        region: Option<Rect>,
        /// Its look: each left out as the viewer has it.
        #[serde(default)]
        look: LookQuery,
        /// Its caption: the frame, and its region, if not given.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        caption: Option<String>,
    },
    /// An image or pyramid artifact of the dataset's, at its largest level that fits (P4.10d′).
    Image {
        /// The artifact: its id in a report, its name in a template.
        artifact: String,
        /// Its look.
        #[serde(default)]
        look: LookQuery,
        /// Its caption: the artifact's name if not given.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        caption: Option<String>,
    },
    /// Annotations of the dataset's, drawn over the frame they are of (P4.10d′).
    Annotations {
        /// The artifact: its id in a report, its name in a template.
        artifact: String,
        /// The frame's look.
        #[serde(default)]
        look: LookQuery,
        /// Its caption: the artifact's name and its frame if not given.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        caption: Option<String>,
    },
    /// The user's shapes on a frame of the dataset, measured as the workspace measures them, as
    /// a table (P4.10d′).
    Measurements {
        /// The frame, from 0.
        frame: u64,
        /// Its caption: the frame's if not given.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        caption: Option<String>,
    },
    /// A chart of a table artifact's column (P4.10d′).
    Chart {
        /// The table: its id in a report, its name in a template.
        artifact: String,
        /// The column's name.
        column: String,
        /// What it shows of it.
        chart: Charted,
        /// A histogram's bins, 1 to 100: by Sturges' rule if not given.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        bins: Option<u32>,
        /// Its caption: the table's name and the column's if not given.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        caption: Option<String>,
    },
    /// An extension's report of the dataset's, its Markdown, its headings under the report's
    /// title (P4.10d″).
    Report {
        /// The artifact: its id in a report, its name in a template.
        artifact: String,
    },
}

fn section() -> u8 {
    2
}

impl Block {
    /// Its artifact, for a block of one: its id in a report, its name in a template.
    pub(crate) fn artifact_mut(&mut self) -> Option<&mut String> {
        match self {
            Self::Table { artifact, .. }
            | Self::Image { artifact, .. }
            | Self::Annotations { artifact, .. }
            | Self::Chart { artifact, .. }
            | Self::Report { artifact } => Some(artifact),
            Self::Heading { .. }
            | Self::Text { .. }
            | Self::Frame { .. }
            | Self::Measurements { .. } => None,
        }
    }

    /// Its text, which a template fills: a heading's, text's, or a caption given.
    pub(crate) fn texts_mut(&mut self) -> Vec<&mut String> {
        match self {
            Self::Heading { text, .. } => vec![text],
            Self::Text { markdown } => vec![markdown],
            Self::Table { caption, .. }
            | Self::Frame { caption, .. }
            | Self::Image { caption, .. }
            | Self::Annotations { caption, .. }
            | Self::Measurements { caption, .. }
            | Self::Chart { caption, .. } => caption.iter_mut().collect(),
            Self::Report { .. } => Vec::new(),
        }
    }

    /// Refused for what no dataset could show: a heading's level that isn't 2 to 6, a region
    /// of no pixels, or a histogram's bins that aren't 1 to 100.
    pub fn check(&self) -> Result<()> {
        let refused = |why: String| Err(Error::invalid_argument(why));
        match self {
            Self::Heading { level, .. } if !(2..=6).contains(level) => refused(format!(
                "a heading of level {level}: 2 to 6 under the report's title"
            )),
            Self::Frame {
                region: Some(Rect { width, height, .. }),
                ..
            } if *width == 0 || *height == 0 => refused(format!(
                "a region of {width} × {height} pixels: 1 at least each way"
            )),
            Self::Chart { bins: Some(n), .. } if !(1..=MOST_BINS as u32).contains(n) => {
                refused(format!("a histogram of {n} bins: 1 to {MOST_BINS}"))
            }
            _ => Ok(()),
        }
    }
}

/// A region of a frame, in its pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Rect {
    /// Its left side.
    pub x: u32,
    /// Its top.
    pub y: u32,
    /// Its width, 1 at least.
    pub width: u32,
    /// Its height, 1 at least.
    pub height: u32,
}

/// What a chart shows of a column.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Charted {
    /// How many of its values fall in each bin, from its least to its most.
    Histogram,
    /// Its values in its rows' order.
    Series,
}

/// A report made: its page, and the artifacts it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Made {
    /// Its page.
    pub html: String,
    /// The ids of the artifacts it shows, each once, in the order shown.
    pub shows: Vec<String>,
}

/// Refused unless `info` is an artifact of dataset `dataset`.
fn ours(info: &ArtifactInfo, dataset: &str) -> Result<()> {
    if info.dataset != dataset {
        return Err(Error::invalid_argument(format!(
            "artifact {} is dataset {}'s, not {dataset}'s",
            info.id, info.dataset
        )));
    }
    Ok(())
}

/// The report of dataset `dataset` titled `title`, of `blocks`, its frames developed by `rig`,
/// made a block at a time, each told to `told` before it is made, with how much is done: an
/// error from it stops the report. Refused for a block that [`Block::check`] refuses, an
/// artifact that isn't of the dataset's or of the block's kind, a frame it hasn't, a region
/// not within its frame, or a column its table hasn't.
pub fn render(
    rig: Darkroom<'_>,
    dataset: &str,
    title: &str,
    blocks: &[Block],
    told: &mut dyn FnMut(f64, &str) -> Result<()>,
) -> Result<Made> {
    let store = rig.store;
    let mut page = Page::new(title);
    page.heading(title, 1);
    let mut shows: Vec<String> = Vec::new();
    let mut show = |id: &str| {
        if !shows.iter().any(|one| one == id) {
            shows.push(id.to_owned());
        }
    };
    let mut frames = Developing::new(rig, dataset);
    for (k, block) in blocks.iter().enumerate() {
        told(
            k as f64 / blocks.len() as f64,
            &format!("block {} of {}", k + 1, blocks.len()),
        )?;
        block.check()?;
        match block {
            Block::Heading { text, level } => page.heading(text, *level),
            Block::Text { markdown } => page.markdown(markdown, 1),
            Block::Table { artifact, caption } => {
                let (info, table) = store.table_text(artifact)?;
                ours(&info, dataset)?;
                let caption = caption.as_deref().unwrap_or(&info.name);
                page.table(caption, &table.columns, &table.rows);
                show(artifact);
            }
            Block::Frame {
                frame,
                region,
                look,
                caption,
            } => {
                let (jpeg, size, said) = figures::frame(&mut frames, *frame, *region, *look)?;
                page.figure(caption.as_deref().unwrap_or(&said), &jpeg, size, None);
            }
            Block::Image {
                artifact,
                look,
                caption,
            } => {
                let info = store.artifact(artifact)?;
                ours(&info, dataset)?;
                let (jpeg, size) = figures::image(store, artifact, *look)?;
                page.figure(caption.as_deref().unwrap_or(&info.name), &jpeg, size, None);
                show(artifact);
            }
            Block::Annotations {
                artifact,
                look,
                caption,
            } => {
                let (info, shapes) = store.annotations_text(artifact)?;
                ours(&info, dataset)?;
                let Some(index) = info.frame else {
                    return Err(Error::invalid_argument(format!(
                        "annotations {artifact} aren't of a frame, to be drawn over it"
                    )));
                };
                let (jpeg, size, _) = figures::frame(&mut frames, index, None, *look)?;
                let said = format!("{}, over frame {}", info.name, index + 1);
                let marks: Vec<Marked> = shapes.shapes.iter().map(figures::marked).collect();
                let frame = [shapes.width, shapes.height];
                let caption = caption.as_deref().unwrap_or(&said);
                page.figure(caption, &jpeg, size, Some((frame, &marks)));
                show(artifact);
            }
            Block::Measurements { frame, caption } => {
                let said = format!("The shapes on frame {}, measured", frame + 1);
                let caption = caption.as_deref().unwrap_or(&said);
                match figures::measurements(&mut frames, *frame)? {
                    Some(measured) => {
                        page.table(caption, &measured.columns, &measured.rows);
                        show(&measured.artifact);
                    }
                    None => page.table(
                        &format!("{caption}: none drawn"),
                        &figures::measured_columns(0),
                        &[],
                    ),
                }
            }
            Block::Chart {
                artifact,
                column,
                chart,
                bins,
                caption,
            } => {
                let (info, table) = store.table_text(artifact)?;
                ours(&info, dataset)?;
                let said = format!("{}: {column}", info.name);
                let caption = caption.as_deref().unwrap_or(&said);
                let svg = figures::chart(&info, &table, column, *chart, *bins, caption)?;
                page.chart(caption, &svg);
                show(artifact);
            }
            Block::Report { artifact } => {
                let (info, text) = store.report_text(artifact)?;
                ours(&info, dataset)?;
                let ReportText::Markdown(markdown) = text else {
                    return Err(Error::invalid_argument(format!(
                        "report {artifact} is a page of its own, not Markdown to be shown in another"
                    )));
                };
                page.markdown(&markdown, 1);
                show(artifact);
            }
        }
    }
    told(1.0, "made")?;
    Ok(Made {
        html: page.finish(),
        shows,
    })
}

/// A report artifact's page, as [`REPORT`] serves it: an extension's Markdown made into one,
/// titled by its name.
pub fn page_of(store: &Store, id: &str) -> Result<String> {
    let (info, text) = store.report_text(id).map_err(|e| match e.kind() {
        // Not a report, to this route, is not one that it has.
        ErrorKind::InvalidArgument => Error::not_found(e.to_string()),
        _ => e,
    })?;
    Ok(match text {
        ReportText::Page(html) => html,
        ReportText::Markdown(markdown) => {
            let mut page = Page::new(&info.name);
            page.markdown(&markdown, 0);
            page.finish()
        }
    })
}

/// The route.
pub fn routes(store: Arc<Store>) -> Router {
    Router::new().route(REPORT, get(report)).with_state(store)
}

/// Report `id`'s page, under [`POLICY`]: a 404 for an artifact that isn't there or isn't a
/// report.
async fn report(State(store): State<Arc<Store>>, Path(id): Path<String>) -> Response {
    match tokio::task::spawn_blocking(move || page_of(&store, &id)).await {
        Ok(Ok(html)) => (
            [
                (header::CONTENT_TYPE, "text/html; charset=utf-8"),
                (header::CONTENT_SECURITY_POLICY, POLICY),
                (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            ],
            html,
        )
            .into_response(),
        Ok(Err(e)) => {
            let status = match e.kind() {
                ErrorKind::NotFound => StatusCode::NOT_FOUND,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            };
            (status, e.to_string()).into_response()
        }
        Err(e) => (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()).into_response(),
    }
}

#[cfg(test)]
pub(crate) mod tests;
