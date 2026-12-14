//! Reports (P4.10d, ADR-0044): a dataset's results made into one HTML page that holds everything
//! it shows, kept as a `report` artifact's `report.html`; and the route that serves a report's
//! page, sandboxed.
//!
//! - **A report is a list of [`Block`]s,** made into a page by [`render`] from the dataset's
//!   artifacts: a heading, text in Markdown's subset ([`tetera_report::markdown`]), a table.
//! - **The route** serves a report artifact's page: its `report.html` as it was kept, or an
//!   extension's `report.md` made into one. It is shown, not downloaded, and [`POLICY`] keeps it
//!   from running scripts or fetching anything.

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
use tetera_store::{ReportText, Store};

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
        /// The text.
        markdown: String,
    },
    /// A table artifact of the dataset's, its first thousand rows at most.
    Table {
        /// The artifact's id.
        artifact: String,
        /// Its caption: the artifact's name if not given.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        caption: Option<String>,
    },
}

fn section() -> u8 {
    2
}

/// A report made: its page, and the artifacts it shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Made {
    /// Its page.
    pub html: String,
    /// The ids of the artifacts it shows, each once, in the order shown.
    pub shows: Vec<String>,
}

/// The report of dataset `dataset` titled `title`, of `blocks`. Refused for a heading's level
/// that isn't 2 to 6, or an artifact that isn't a table of the dataset's.
pub fn render(store: &Store, dataset: &str, title: &str, blocks: &[Block]) -> Result<Made> {
    let mut page = Page::new(title);
    page.heading(title, 1);
    let mut shows: Vec<String> = Vec::new();
    for block in blocks {
        match block {
            Block::Heading { text, level } => {
                if !(2..=6).contains(level) {
                    return Err(Error::invalid_argument(format!(
                        "a heading of level {level}: 2 to 6 under the report's title"
                    )));
                }
                page.heading(text, *level);
            }
            Block::Text { markdown } => page.markdown(markdown, 1),
            Block::Table { artifact, caption } => {
                let (info, table) = store.table_text(artifact)?;
                if info.dataset != dataset {
                    return Err(Error::invalid_argument(format!(
                        "artifact {artifact} is dataset {}'s, not {dataset}'s",
                        info.dataset
                    )));
                }
                let caption = caption.as_deref().unwrap_or(&info.name);
                page.table(caption, &table.columns, &table.rows);
                if !shows.contains(artifact) {
                    shows.push(artifact.clone());
                }
            }
        }
    }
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
mod tests;
