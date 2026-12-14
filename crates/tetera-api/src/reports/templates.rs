//! Report templates (P4.10d″, ADR-0044): a report's blocks, kept to be made of any dataset.
//!
//! - **Its text is filled from the dataset:** `{name}`, `{project}`, `{frames}` and `{date}`,
//!   the day it was made (UTC), in its title, headings, text and captions; `{{` and `}}` are
//!   braces.
//! - **Its artifacts are named,** not given by id: each block's is the dataset's newest of that
//!   name. A block whose artifact the dataset hasn't is a line saying so.
//! - **Two are Tetera's own,** read only: [`stock`].

use super::Block;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tetera_core::{Error, Result};
use tetera_store::{ArtifactInfo, DatasetInfo};

/// A report's template.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Template {
    /// Its name.
    pub name: String,
    /// What it makes, in a sentence.
    #[serde(default)]
    pub summary: String,
    /// The report's title, filled from the dataset.
    pub title: String,
    /// Its blocks, their artifacts by name.
    pub blocks: Vec<Block>,
}

/// Tetera's own templates' JSON.
const STOCK: &str = include_str!("stock.json");

/// Tetera's own templates, read only: *A dataset's summary* and *Recognition's summary*.
pub fn stock() -> Vec<Template> {
    serde_json::from_str(STOCK).expect("the stock templates are read")
}

/// Whether `name` is one of Tetera's own.
pub(crate) fn is_stock(name: &str) -> bool {
    stock().iter().any(|t| t.name == name)
}

/// The template `json` holds, as it was saved.
pub(crate) fn read(json: &str) -> Result<Template> {
    serde_json::from_str(json)
        .map_err(|e| Error::internal(format!("a saved template that can't be read: {e}")))
}

/// What a template's text is filled with: a dataset's name, its project's, its frames, and the
/// day it was made.
pub const NAMES: [&str; 4] = ["name", "project", "frames", "date"];

/// What fills a template's text from `dataset`, by name.
pub(crate) fn values(dataset: &DatasetInfo) -> Vec<(&'static str, String)> {
    let made = dataset.created.to_string();
    let values = [
        dataset.name.clone(),
        dataset.project.clone(),
        dataset.frames.to_string(),
        made[..10].to_owned(),
    ];
    NAMES.into_iter().zip(values).collect()
}

/// `text` with each `{name}` of `values` filled, and `{{` and `}}` as braces: refused for a
/// name it hasn't, or a brace alone.
pub(crate) fn fill(text: &str, values: &[(&str, String)]) -> Result<String> {
    let refused = |why: String| Err(Error::invalid_argument(format!("{text:?}: {why}")));
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(['{', '}']) {
        out.push_str(&rest[..at]);
        let tail = &rest[at..];
        if let Some(after) = tail.strip_prefix("{{").or_else(|| tail.strip_prefix("}}")) {
            out.push_str(&tail[..1]);
            rest = after;
            continue;
        }
        let Some(end) = tail.find('}').filter(|_| tail.starts_with('{')) else {
            return refused("a brace alone: `{{` and `}}` are braces".into());
        };
        let name = &tail[1..end];
        let Some((_, value)) = values.iter().find(|(n, _)| *n == name) else {
            let known: Vec<String> = values.iter().map(|(n, _)| format!("{{{n}}}")).collect();
            return refused(format!("no {{{name}}}: there are {}", known.join(", ")));
        };
        out.push_str(value);
        rest = &tail[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

/// Refused for a template that no dataset could make a report of: a block that can't be shown
/// (`Block::check`), text with a brace alone or a name that isn't filled, or an artifact of no
/// name.
pub(crate) fn check(template: &Template) -> Result<()> {
    let values = NAMES.map(|name| (name, String::new()));
    fill(&template.title, &values)?;
    for block in &template.blocks {
        block.check()?;
        let mut block = block.clone();
        if block
            .artifact_mut()
            .is_some_and(|name| name.trim().is_empty())
        {
            return Err(Error::invalid_argument("a block names no artifact"));
        }
        for text in block.texts_mut() {
            fill(text, &values)?;
        }
    }
    Ok(())
}

/// `template` filled from `dataset` and its `artifacts`, the oldest first: its title, and its
/// blocks, their artifacts by id. A block whose artifact the dataset hasn't is a line saying so.
pub(crate) fn filled(
    template: &Template,
    dataset: &DatasetInfo,
    artifacts: &[ArtifactInfo],
) -> Result<(String, Vec<Block>)> {
    let values = values(dataset);
    let title = fill(&template.title, &values)?;
    let mut blocks = Vec::with_capacity(template.blocks.len());
    for block in &template.blocks {
        let mut block = block.clone();
        if let Some(named) = block.artifact_mut() {
            match artifacts.iter().rev().find(|a| a.name == *named) {
                Some(found) => *named = found.id.clone(),
                None => {
                    blocks.push(Block::Text {
                        markdown: format!("No artifact here is named *{named}*."),
                    });
                    continue;
                }
            }
        }
        for text in block.texts_mut() {
            *text = fill(text, &values)?;
        }
        blocks.push(block);
    }
    Ok((title, blocks))
}

#[cfg(test)]
mod tests;
