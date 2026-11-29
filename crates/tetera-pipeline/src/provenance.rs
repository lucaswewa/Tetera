//! Provenance (P1.19a, plan §6.11): what a result came from, said completely enough to make it
//! again, and named by a hash of what it depends on.
//!
//! - **The recipe as it ran:** every node's version given, the latest where the recipe named
//!   none, and its parameters as they were, filled in from a calibration where the run did so.
//! - **Its inputs,** as the run names them: for a batch, the dataset and its calibration set,
//!   and how each of the recipe's inputs was given.
//! - **Where it ran:** Tetera's version, the backend and the tiles. These are recorded, not
//!   hashed: a node's version stands for what it does, tiles give what the whole frame gives,
//!   and the GPU's paths are twins of the CPU's.
//! - **Its key:** SHA-256 over the canonical JSON of the recipe as it ran and its inputs. The
//!   recipe's name and summary say what it is, and are left out: renaming a recipe doesn't
//!   make its results new. Its nodes, which a recipe lists in any order, are sorted by id.
//!
//! The canonical form follows the JSON Canonicalization Scheme's idea (RFC 8785): members
//! sorted by name, no white space, and one spelling for each number, so that JSON laid out
//! differently, or `2` written `2.0`, hashes the same.

use crate::recipe::Recipe;
use crate::registry::Registry;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tetera_core::digest::{hex, sha256};
use tetera_core::{Error, Result};

/// A node as it ran.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct NodeRan {
    /// Its id in the recipe.
    pub id: String,
    /// The registry's id for it, such as `tetera.bilateral`.
    pub node: String,
    /// The version that ran.
    pub version: u32,
}

/// What a result came from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Provenance {
    /// The recipe as it ran: each node's version given, its parameters as they were.
    pub recipe: Recipe,
    /// Each of its nodes, and the version that ran.
    pub nodes: Vec<NodeRan>,
    /// What it ran on, as the run names it.
    pub inputs: Value,
    /// Tetera's version.
    pub tetera: String,
    /// The backend it ran on: `cuda` or `cpu`.
    pub backend: String,
    /// The tiles' size, columns and rows, when it ran in tiles.
    #[serde(default)]
    pub tiles: Option<[u32; 2]>,
    /// Its key: SHA-256 over the canonical JSON of the recipe as it ran and its inputs, in
    /// hexadecimal.
    pub key: String,
}

impl Provenance {
    /// The provenance of `recipe`, as it ran (see [`as_run`]), on `inputs`, on `backend`, in
    /// `tiles` if it was tiled: its key worked out.
    pub fn new(recipe: Recipe, inputs: Value, backend: &str, tiles: Option<[u32; 2]>) -> Self {
        let key = key(&recipe, &inputs);
        let nodes = recipe
            .nodes
            .iter()
            .map(|n| NodeRan {
                id: n.id.clone(),
                node: n.node.clone(),
                version: n.version.unwrap_or_default(),
            })
            .collect();
        Self {
            recipe,
            nodes,
            inputs,
            tetera: tetera_core::VERSION.to_string(),
            backend: backend.to_string(),
            tiles,
            key,
        }
    }
}

/// The key of `recipe`, as it ran, on `inputs`: SHA-256 over their canonical JSON, the recipe's
/// name and summary left out, and its nodes, which a recipe lists in any order, sorted by id.
pub fn key(recipe: &Recipe, inputs: &Value) -> String {
    let mut recipe = Recipe {
        name: String::new(),
        summary: String::new(),
        ..recipe.clone()
    };
    recipe.nodes.sort_by(|a, b| a.id.cmp(&b.id));
    let both = serde_json::json!({ "recipe": recipe, "inputs": inputs });
    hex(&sha256(canonical(&both).as_bytes()))
}

/// `recipe` as it runs against `registry`: each node's version given, the latest where it
/// named none. Refused for a node, or a version, the registry hasn't.
pub fn as_run(recipe: &Recipe, registry: &Registry) -> Result<Recipe> {
    let mut ran = recipe.clone();
    for node in &mut ran.nodes {
        let found = registry.find(&node.node, node.version).map_err(|why| {
            Error::invalid_argument(format!(
                "recipe `{}`, node `{}`: {why}",
                recipe.name, node.id
            ))
        })?;
        node.version = Some(found.descriptor().version);
    }
    Ok(ran)
}

/// `value` as canonical JSON: objects' members sorted by their names' bytes, no white space,
/// strings as `serde_json` escapes them, and each number spelled one way: a whole number as an
/// integer, whether it was written `2` or `2.0`, zero without its sign, and any other as the
/// shortest decimal that reads back as it.
pub fn canonical(value: &Value) -> String {
    let mut out = String::new();
    write(value, &mut out);
    out
}

fn write(value: &Value, out: &mut String) {
    match value {
        Value::Null | Value::Bool(_) | Value::String(_) => out.push_str(&value.to_string()),
        Value::Number(n) => out.push_str(&number(n)),
        Value::Array(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write(item, out);
            }
            out.push(']');
        }
        Value::Object(members) => {
            let mut sorted: Vec<(&String, &Value)> = members.iter().collect();
            sorted.sort_by(|a, b| a.0.as_bytes().cmp(b.0.as_bytes()));
            out.push('{');
            for (i, (name, item)) in sorted.into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                out.push_str(&Value::String(name.clone()).to_string());
                out.push(':');
                write(item, out);
            }
            out.push('}');
        }
    }
}

/// A number's one spelling: an integer as it is, which a float would round past 2⁵³; a whole
/// float as the integer it is, exactly, within `u64`'s or `i64`'s range; any other float as
/// the shortest decimal that reads back as it.
fn number(n: &serde_json::Number) -> String {
    if n.is_i64() || n.is_u64() {
        return n.to_string();
    }
    let x = n
        .as_f64()
        .expect("a JSON number that is no integer is a float");
    if x.fract() == 0.0 {
        // 2⁶⁴ and −2⁶³: a whole float within them converts to the integer exactly.
        if (0.0..18_446_744_073_709_551_616.0).contains(&x) {
            return format!("{}", x as u64);
        }
        if (-9_223_372_036_854_775_808.0..0.0).contains(&x) {
            return format!("{}", x as i64);
        }
    }
    n.to_string()
}

#[cfg(test)]
mod tests;
