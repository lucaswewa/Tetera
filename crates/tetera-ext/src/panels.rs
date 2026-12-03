//! UI panels, described as data (P2.07b, ADR-0030): a form, buttons that run the extension's
//! own nodes and workflows, and the artifacts to show. The app draws them (M4).
//!
//! A panel is a file in the package, `panels/<id>.json`, with a picture beside it if it has an
//! icon. It is checked when its package is read, and again at each start. No code of the
//! extension's runs for it, and none is sent to the app.

use crate::manifest::Manifest;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeSet;
use tetera_store::artifact::Kind;

/// The folder of a package's panels and their pictures.
pub const FOLDER: &str = "panels";
/// The longest panel, bytes.
pub const MAX_PANEL: u64 = 64 << 10;
/// The largest picture, bytes.
pub const MAX_PICTURE: u64 = 1 << 20;
/// The longest title or label, characters.
pub const MAX_TITLE: usize = 64;
/// The longest summary, characters.
pub const MAX_SUMMARY: usize = 500;
/// The most fields, actions or views that a panel has.
pub const MAX_PARTS: usize = 32;

/// A tab of the app that a panel can go in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tab {
    /// Control and Live View.
    Live,
    /// Scan workflow.
    Scan,
    /// Gallery.
    Gallery,
    /// Workspace.
    Workspace,
}

/// A panel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Panel {
    /// Its dotted id, as the manifest provides it.
    pub id: String,
    /// What is above it.
    pub title: String,
    /// What it is for.
    #[serde(default)]
    pub summary: String,
    /// Where it goes.
    pub tab: Tab,
    /// Its picture: the path in the package of a PNG, JPEG or WebP file, in `panels/`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// Its form, a JSON Schema of an object whose fields are numbers, integers, strings and
    /// booleans. Their order is the order they are shown in.
    #[serde(default = "no_fields")]
    pub form: Value,
    /// Its buttons.
    pub actions: Vec<Action>,
    /// What is shown of what its actions make.
    #[serde(default)]
    pub results: Vec<View>,
}

/// A button: it runs a node on the frame in view, or a workflow, with the form's values as
/// parameters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Action {
    /// Its id, one word: the panel's own.
    pub id: String,
    /// What is on it.
    pub label: String,
    /// What it does.
    #[serde(default)]
    pub summary: String,
    /// The node it runs, one of this extension's. Left out if it runs a workflow.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
    /// The workflow it runs, one of this extension's. Left out if it runs a node.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow: Option<String>,
}

/// What an action runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target<'a> {
    /// A node.
    Node(&'a str),
    /// A workflow.
    Workflow(&'a str),
}

impl Action {
    /// What it runs; none if it names neither a node nor a workflow, or both.
    pub fn target(&self) -> Option<Target<'_>> {
        match (&self.node, &self.workflow) {
            (Some(node), None) => Some(Target::Node(node)),
            (None, Some(workflow)) => Some(Target::Workflow(workflow)),
            _ => None,
        }
    }
}

/// Where artifacts are shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct View {
    /// What is above it.
    pub title: String,
    /// The kind of artifact it shows.
    pub kind: Kind,
    /// The artifact's name; left out, each of that kind.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact: Option<String>,
}

/// A form, as its checks read it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
#[allow(
    dead_code,
    reason = "the words for people are only checked to be words"
)]
struct Form {
    #[serde(rename = "type")]
    kind: Object,
    title: Option<String>,
    description: Option<String>,
    #[serde(default)]
    properties: Map<String, Value>,
    #[serde(default)]
    required: Vec<String>,
    #[serde(rename = "additionalProperties")]
    additional: Option<bool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Object {
    Object,
}

/// A field of a form, as its checks read it.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
#[allow(
    dead_code,
    reason = "the words for people are only checked to be words"
)]
struct Field {
    #[serde(rename = "type")]
    kind: Type,
    title: Option<String>,
    description: Option<String>,
    default: Option<Value>,
    minimum: Option<f64>,
    maximum: Option<f64>,
    max_length: Option<usize>,
    #[serde(rename = "enum")]
    choices: Option<Vec<String>>,
}

#[derive(Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Type {
    Number,
    Integer,
    String,
    Boolean,
}

impl Field {
    /// The field itself: its words go with its type, and its default fits.
    fn check(&self) -> Result<(), String> {
        let counts = matches!(self.kind, Type::Number | Type::Integer);
        if !counts && (self.minimum.is_some() || self.maximum.is_some()) {
            return Err("only a number or an integer has a minimum or a maximum".into());
        }
        if self.kind != Type::String && (self.max_length.is_some() || self.choices.is_some()) {
            return Err("only a string has a `maxLength` or an `enum`".into());
        }
        if let (Some(least), Some(most)) = (self.minimum, self.maximum)
            && least > most
        {
            return Err(format!(
                "its minimum, {least}, is above its maximum, {most}"
            ));
        }
        if self.choices.as_ref().is_some_and(Vec::is_empty) {
            return Err("its `enum` has no choice".into());
        }
        match &self.default {
            Some(default) => self
                .fits(default)
                .map_err(|why| format!("its default {why}")),
            None => Ok(()),
        }
    }

    /// Whether `value` may be in it.
    fn fits(&self, value: &Value) -> Result<(), String> {
        let number = || {
            let n = value.as_f64();
            let n = n.ok_or_else(|| format!("is {value}, not a number"))?;
            match (self.minimum, self.maximum) {
                (Some(least), _) if n < least => Err(format!("is {n}, below {least}")),
                (_, Some(most)) if n > most => Err(format!("is {n}, above {most}")),
                _ => Ok(()),
            }
        };
        match self.kind {
            Type::Number => number(),
            Type::Integer if !(value.is_i64() || value.is_u64()) => {
                Err(format!("is {value}, not an integer"))
            }
            Type::Integer => number(),
            Type::Boolean if !value.is_boolean() => Err(format!("is {value}, not true or false")),
            Type::Boolean => Ok(()),
            Type::String => {
                let Some(text) = value.as_str() else {
                    return Err(format!("is {value}, not text"));
                };
                if let Some(choices) = &self.choices
                    && !choices.iter().any(|c| c == text)
                {
                    return Err(format!("is {value}, not one of {choices:?}"));
                }
                match self.max_length {
                    Some(most) if text.chars().count() > most => {
                        Err(format!("is longer than {most} characters"))
                    }
                    _ => Ok(()),
                }
            }
        }
    }
}

fn no_fields() -> Value {
    serde_json::json!({ "type": "object", "properties": {} })
}

/// The path in the package of panel `id`.
pub fn path(id: &str) -> String {
    format!("{FOLDER}/{id}.json")
}

impl Panel {
    /// Reads panel `id` of `manifest`'s extension, from its file's bytes: or why not.
    pub fn read(id: &str, bytes: &[u8], manifest: &Manifest) -> Result<Self, String> {
        let panel: Self = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if panel.id != id {
            return Err(format!("its file says that it is `{}`", panel.id));
        }
        panel.check(manifest)?;
        Ok(panel)
    }

    fn check(&self, manifest: &Manifest) -> Result<(), String> {
        check_title("its title", &self.title)?;
        check_summary(&self.summary)?;
        if let Some(icon) = &self.icon {
            check_picture(icon)?;
        }
        check_form(&self.form).map_err(|why| format!("its form: {why}"))?;
        if !(1..=MAX_PARTS).contains(&self.actions.len()) {
            return Err(format!(
                "it has {} actions, not 1 to {MAX_PARTS}",
                self.actions.len()
            ));
        }
        let mut ids = BTreeSet::new();
        for action in &self.actions {
            let why = |why: String| format!("action `{}`: {why}", action.id);
            if !word(&action.id) {
                return Err(why(
                    "its id isn't a word of lower-case letters, digits and _".into(),
                ));
            }
            if !ids.insert(&action.id) {
                return Err(why("there are two".into()));
            }
            check_title("its label", &action.label).map_err(why)?;
            check_summary(&action.summary).map_err(why)?;
            let provides = &manifest.provides;
            let (what, name, given) = match action.target() {
                Some(Target::Node(node)) => ("node", node, &provides.nodes),
                Some(Target::Workflow(workflow)) => ("workflow", workflow, &provides.workflows),
                None => return Err(why("it must name one node or one workflow".into())),
            };
            if !given.iter().any(|g| g == name) {
                return Err(why(format!("its {what} `{name}` isn't this extension's")));
            }
        }
        if self.results.len() > MAX_PARTS {
            return Err(format!("it has more than {MAX_PARTS} results"));
        }
        for view in &self.results {
            check_title("a result's title", &view.title)?;
            if let Some(name) = &view.artifact {
                check_title("a result's artifact", name)?;
            }
        }
        Ok(())
    }

    /// Whether `values` can be what its form was filled with: or why not.
    pub fn check_values(&self, values: &Map<String, Value>) -> Result<(), String> {
        let form: Form = serde_json::from_value(self.form.clone()).map_err(|e| e.to_string())?;
        if let Some(name) = form.required.iter().find(|r| !values.contains_key(*r)) {
            return Err(format!("`{name}` is missing"));
        }
        for (name, value) in values {
            let Some(field) = form.properties.get(name) else {
                return Err(format!("the form has no `{name}`"));
            };
            let field: Field = serde_json::from_value(field.clone()).map_err(|e| e.to_string())?;
            field.fits(value).map_err(|why| format!("`{name}` {why}"))?;
        }
        Ok(())
    }
}

fn check_form(form: &Value) -> Result<(), String> {
    let form: Form = serde_json::from_value(form.clone()).map_err(|e| e.to_string())?;
    if form.properties.len() > MAX_PARTS {
        return Err(format!("it has more than {MAX_PARTS} fields"));
    }
    for (name, field) in &form.properties {
        let why = |why: String| format!("field `{name}`: {why}");
        if !word(name) {
            return Err(why(
                "its name isn't a word of lower-case letters, digits and _".into(),
            ));
        }
        let field: Field = serde_json::from_value(field.clone()).map_err(|e| why(e.to_string()))?;
        field.check().map_err(why)?;
    }
    match form
        .required
        .iter()
        .find(|r| !form.properties.contains_key(*r))
    {
        Some(name) => Err(format!("it requires `{name}`, which isn't a field")),
        None => Ok(()),
    }
}

fn word(name: &str) -> bool {
    let plain = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
    (1..=MAX_TITLE).contains(&name.len()) && name.chars().all(plain)
}

fn check_title(what: &str, title: &str) -> Result<(), String> {
    if title.trim().is_empty() || title.chars().count() > MAX_TITLE {
        return Err(format!("{what} has 1 to {MAX_TITLE} characters"));
    }
    Ok(())
}

fn check_summary(summary: &str) -> Result<(), String> {
    if summary.chars().count() > MAX_SUMMARY {
        return Err(format!("a summary of more than {MAX_SUMMARY} characters"));
    }
    Ok(())
}

/// The type of the picture at `path`, by its name: none for what isn't a picture that can be
/// shown. An SVG isn't, as it can hold code.
pub fn picture_type(path: &str) -> Option<&'static str> {
    match path.rsplit_once('.')?.1 {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "webp" => Some("image/webp"),
        _ => None,
    }
}

fn check_picture(path: &str) -> Result<(), String> {
    crate::package::check_name(path).map_err(|refusal| refusal.reason)?;
    if !path.starts_with("panels/") || picture_type(path).is_none() {
        return Err(format!(
            "its icon `{path}` isn't a PNG, JPEG or WebP file in `{FOLDER}/`"
        ));
    }
    Ok(())
}
