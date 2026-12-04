//! A package's manifest, `manifest.toml` at its root (ADR-0025).
//!
//! It is read in two steps: its `extension-api` range first, then the rest. A manifest
//! written for a newer API may have fields this one lacks, and is refused by its range, with
//! the versions, rather than for a field this Tetera doesn't know.

use crate::package::check_name;
use crate::refusal::{Guard, Refusal};
use semver::{Version, VersionReq};
use serde::Deserialize;
use std::collections::BTreeSet;

/// The extension API this Tetera offers, versioned apart from Tetera itself: 1.0.0 from M2;
/// 1.1.0 from P3.02a, whose new calls (reading saved datasets, an artifact naming its dataset)
/// are data within ABI 1. An extension that uses them asks for `^1.1`.
pub const EXTENSION_API: Version = Version::new(1, 1, 0);

/// The longest extension id.
pub const MAX_ID: usize = 100;

/// A manifest, read and checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    /// Reverse DNS, lower case, at most [`MAX_ID`] characters, such as `org.example.invert`.
    pub id: String,
    /// Its name, for people.
    pub name: String,
    /// Who publishes it.
    pub publisher: String,
    /// Its version.
    pub version: Version,
    /// Its licence, an SPDX expression: shown, not checked, as an extension's licence is its
    /// author's.
    pub license: String,
    /// What it does.
    pub description: String,
    /// The versions of the extension API it works with.
    pub extension_api: VersionReq,
    /// What it gives.
    pub provides: Provides,
    /// What the host lends it beyond its inputs, and only if named here (Q60).
    pub permissions: BTreeSet<Permission>,
    /// Its code.
    pub code: Code,
}

/// What an extension gives, each by a dotted name: lower-case words joined by dots, as the
/// pipeline names its nodes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Provides {
    /// Pipeline nodes.
    #[serde(default)]
    pub nodes: Vec<String>,
    /// Workflows.
    #[serde(default)]
    pub workflows: Vec<String>,
    /// UI panels.
    #[serde(default)]
    pub panels: Vec<String>,
}

impl Provides {
    /// Every name, nodes first, then workflows, then panels.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.nodes
            .iter()
            .chain(&self.workflows)
            .chain(&self.panels)
            .map(String::as_str)
    }
}

/// What the host lends an extension that names it (Q60).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Permission {
    /// The host's GPU: its context, its streams and a share of its memory (P2.03b).
    Gpu,
    /// The instrument: the stage, the camera and the light.
    Instrument,
}

/// The language an extension is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    /// A library loaded into the server (P2.02a).
    Rust,
    /// A module run by a worker process (P2.04c).
    Python,
}

/// An extension's code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Code {
    /// A Rust library: the path of its Linux x86-64 `.so` in the package (ADR-0003).
    Rust {
        /// The library's path.
        library: String,
    },
    /// A Python module, in an environment uv makes from the package's `pyproject.toml` and
    /// `uv.lock`.
    Python {
        /// The Python versions it runs on, as `pyproject.toml` writes them: shown, and given to
        /// uv.
        requires_python: String,
        /// The module the worker imports, by its dotted name.
        entry: String,
    },
}

impl Code {
    /// Its language.
    pub fn kind(&self) -> Kind {
        match self {
            Code::Rust { .. } => Kind::Rust,
            Code::Python { .. } => Kind::Python,
        }
    }

    /// The files it needs in the package.
    pub fn paths(&self) -> Vec<&str> {
        match self {
            Code::Rust { library } => vec![library.as_str()],
            Code::Python { .. } => vec!["pyproject.toml", "uv.lock"],
        }
    }
}

/// The first step: the range alone, every other field let through.
#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
struct Range {
    extension_api: Option<toml::Value>,
}

/// The second step: every field, and none unknown.
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct Raw {
    id: String,
    name: String,
    publisher: String,
    version: String,
    license: String,
    description: String,
    #[allow(dead_code, reason = "read in the first step")]
    extension_api: String,
    kind: Kind,
    #[serde(default)]
    permissions: Vec<Permission>,
    #[serde(default)]
    provides: Provides,
    rust: Option<RustPart>,
    python: Option<PythonPart>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RustPart {
    library: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "kebab-case")]
struct PythonPart {
    requires_python: String,
    entry: String,
}

fn bad(reason: impl Into<String>) -> Refusal {
    Refusal::new(Guard::Manifest, format!("the manifest {}", reason.into()))
}

impl Manifest {
    /// Reads a manifest's text, checked against this Tetera's extension API.
    pub fn parse(text: &str) -> Result<Self, Refusal> {
        Self::parse_for(text, &EXTENSION_API)
    }

    /// Reads a manifest's text, checked against the extension API `api`.
    pub fn parse_for(text: &str, api: &Version) -> Result<Self, Refusal> {
        let range: Range =
            toml::from_str(text).map_err(|e| bad(format!("isn't TOML: {}", e.message())))?;
        let Some(range) = range.extension_api else {
            return Err(bad("names no `extension-api`"));
        };
        let Some(range) = range.as_str() else {
            return Err(bad("gives `extension-api` as other than text"));
        };
        let range = VersionReq::parse(range)
            .map_err(|e| bad(format!("gives `extension-api` `{range}`, not a range: {e}")))?;
        if !range.matches(api) {
            return Err(Refusal::new(
                Guard::Api,
                format!("it needs the extension API {range}, and this Tetera offers {api}"),
            ));
        }
        let raw: Raw = toml::from_str(text).map_err(|e| bad(e.message()))?;
        raw.check(range)
    }
}

impl Raw {
    fn check(self, extension_api: VersionReq) -> Result<Manifest, Refusal> {
        check_id(&self.id)?;
        for (field, value) in [
            ("name", &self.name),
            ("publisher", &self.publisher),
            ("license", &self.license),
            ("description", &self.description),
        ] {
            if value.trim().is_empty() {
                return Err(bad(format!("gives `{field}` empty")));
            }
        }
        let version = Version::parse(&self.version).map_err(|e| {
            bad(format!(
                "gives `version` `{}`, not semver: {e}",
                self.version
            ))
        })?;
        check_provides(&self.provides)?;
        let mut permissions = BTreeSet::new();
        for permission in self.permissions {
            if !permissions.insert(permission) {
                return Err(bad(format!(
                    "names the permission `{}` twice",
                    format!("{permission:?}").to_lowercase()
                )));
            }
        }
        let code = match (self.kind, self.rust, self.python) {
            (Kind::Rust, Some(rust), None) => {
                check_name(&rust.library)?;
                if !rust.library.ends_with(".so") {
                    return Err(bad(format!(
                        "gives the library `{}`, which isn't a `.so`",
                        rust.library
                    )));
                }
                Code::Rust {
                    library: rust.library,
                }
            }
            (Kind::Python, None, Some(python)) => {
                if python.requires_python.trim().is_empty() {
                    return Err(bad("gives `requires-python` empty"));
                }
                if !python.entry.split('.').all(identifier) {
                    return Err(bad(format!(
                        "gives the entry `{}`, which isn't a module's dotted name",
                        python.entry
                    )));
                }
                Code::Python {
                    requires_python: python.requires_python,
                    entry: python.entry,
                }
            }
            (kind, _, _) => {
                let kind = match kind {
                    Kind::Rust => "rust",
                    Kind::Python => "python",
                };
                return Err(bad(format!(
                    "is of kind `{kind}`, so it needs a `[{kind}]` table and no other"
                )));
            }
        };
        Ok(Manifest {
            id: self.id,
            name: self.name,
            publisher: self.publisher,
            version,
            license: self.license,
            description: self.description,
            extension_api,
            provides: self.provides,
            permissions,
            code,
        })
    }
}

/// Reverse DNS, lower case: two labels or more, each of letters, digits and hyphens, neither
/// starting nor ending with a hyphen.
pub(crate) fn check_id(id: &str) -> Result<(), Refusal> {
    let label = |l: &str| {
        !l.is_empty()
            && l.len() <= 63
            && !l.starts_with('-')
            && !l.ends_with('-')
            && l.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    };
    if id.len() > MAX_ID {
        return Err(bad(format!(
            "gives an id of {} characters, more than {MAX_ID}",
            id.len()
        )));
    }
    if !id.contains('.') || !id.split('.').all(label) {
        return Err(bad(format!(
            "gives the id `{id}`, which isn't reverse DNS in lower case, such as `org.example.invert`"
        )));
    }
    Ok(())
}

/// Each name dotted and given once, and one at least.
fn check_provides(provides: &Provides) -> Result<(), Refusal> {
    let word = |w: &str| {
        !w.is_empty()
            && w.chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    };
    let mut seen = BTreeSet::new();
    for name in provides.names() {
        if !name.contains('.') || !name.split('.').all(word) {
            return Err(bad(format!(
                "provides `{name}`: a name is lower-case words joined by dots, such as `example.invert`"
            )));
        }
        if !seen.insert(name) {
            return Err(bad(format!("provides `{name}` twice")));
        }
    }
    if seen.is_empty() {
        return Err(bad("provides nothing: no node, workflow or panel"));
    }
    Ok(())
}

/// A Python identifier, in ASCII.
fn identifier(word: &str) -> bool {
    let mut chars = word.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}
