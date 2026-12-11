//! The app's licences (P4.01a′, ADR-0035): every package in `web/`'s lock under a licence the
//! owner allows, in two tiers. What ships, the packages the built app's bundle came from, follows
//! deny.toml's list; the tools, everything else, may also be what [`TOOLS_ALSO`] names. Anything
//! else stops the gate, and goes to the owner.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// The licences of what ships: deny.toml's list, and two read as public domain (Q80).
pub const SHIPS: &[&str] = &[
    "MIT",
    "Apache-2.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "ISC",
    "Zlib",
    "Unicode-3.0",
    "CC0-1.0",
    "Unlicense",
    "0BSD",
    "MIT-0",
];

/// What the tools may also be under, unmodified: they build and check the app, and don't ship.
/// BlueOak-1.0.0 by the owner's word of 2026-12-09: minimatch and glob, which ESLint needs.
/// Python-2.0 by the owner's word of 2026-12-10: argparse, which js-yaml's own command line
/// needs, in openapi-typescript's tree (P4.03a).
pub const TOOLS_ALSO: &[&str] = &["MPL-2.0", "BlueOak-1.0.0", "Python-2.0"];

/// Which of the two lists a package is held to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Tier {
    /// In the built app's bundle.
    Ships,
    /// Everything else in the lock.
    Tools,
}

impl Tier {
    fn allows(self, id: &str) -> bool {
        SHIPS.contains(&id) || (self == Tier::Tools && TOOLS_ALSO.contains(&id))
    }

    /// Its name, for the report.
    pub fn name(self) -> &'static str {
        match self {
            Tier::Ships => "what ships",
            Tier::Tools => "the tools",
        }
    }
}

/// Whether the SPDX expression `expr` is met in `tier`: an `OR` by any of its sides, an `AND` by
/// all, a licence `WITH` an exception by the licence. A `LicenseRef-`, or a licence of neither
/// list, isn't; an expression that doesn't parse is an error.
pub fn allowed(expr: &str, tier: Tier) -> Result<bool, String> {
    let spaced = expr.replace('(', " ( ").replace(')', " ) ");
    let tokens: Vec<&str> = spaced.split_whitespace().collect();
    if tokens.is_empty() {
        return Err("no licence given".to_string());
    }
    let mut parser = Parser {
        tokens: &tokens,
        at: 0,
        tier,
    };
    let met = parser.or()?;
    match parser.tokens.get(parser.at) {
        None => Ok(met),
        Some(t) => Err(format!("`{expr}`: `{t}` unexpected")),
    }
}

struct Parser<'a> {
    tokens: &'a [&'a str],
    at: usize,
    tier: Tier,
}

impl<'a> Parser<'a> {
    fn next_is(&self, word: &str) -> bool {
        self.tokens
            .get(self.at)
            .is_some_and(|t| t.eq_ignore_ascii_case(word))
    }

    fn or(&mut self) -> Result<bool, String> {
        let mut met = self.and()?;
        while self.next_is("OR") {
            self.at += 1;
            met |= self.and()?;
        }
        Ok(met)
    }

    fn and(&mut self) -> Result<bool, String> {
        let mut met = self.with()?;
        while self.next_is("AND") {
            self.at += 1;
            met &= self.with()?;
        }
        Ok(met)
    }

    fn with(&mut self) -> Result<bool, String> {
        let met = self.atom()?;
        if self.next_is("WITH") {
            // The exception only grants more than the licence.
            self.at += 1;
            self.word()?;
        }
        Ok(met)
    }

    fn atom(&mut self) -> Result<bool, String> {
        if self.next_is("(") {
            self.at += 1;
            let met = self.or()?;
            if !self.next_is(")") {
                return Err("a `(` isn't closed".to_string());
            }
            self.at += 1;
            return Ok(met);
        }
        let id = self.word()?;
        Ok(self.tier.allows(id.trim_end_matches('+')))
    }

    fn word(&mut self) -> Result<&'a str, String> {
        match self.tokens.get(self.at) {
            Some(&t) if !["(", ")", "AND", "OR", "WITH"].contains(&t.to_uppercase().as_str()) => {
                self.at += 1;
                Ok(t)
            }
            Some(t) => Err(format!("a licence expected, not `{t}`")),
            None => Err("a licence expected at the end".to_string()),
        }
    }
}

/// A package of the lock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Locked {
    /// Its name.
    pub name: String,
    /// Its version.
    pub version: String,
    /// Its licence, as its `package.json` says; none if it says none.
    pub licence: Option<String>,
}

/// What the check found.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// How many packages each licence covers, by tier.
    pub counts: BTreeMap<(Tier, String), usize>,
    /// The packages refused, each with why.
    pub refused: Vec<String>,
}

/// Checks `packages`, those in `bundle` (by name and version) held to what ships.
pub fn check(packages: &[Locked], bundle: &BTreeSet<(String, String)>) -> Report {
    let mut report = Report::default();
    for p in packages {
        let tier = if bundle.contains(&(p.name.clone(), p.version.clone())) {
            Tier::Ships
        } else {
            Tier::Tools
        };
        let licence = p.licence.clone().unwrap_or_default();
        *report.counts.entry((tier, licence.clone())).or_default() += 1;
        let why = match allowed(&licence, tier) {
            Ok(true) => continue,
            Ok(false) => format!("`{licence}` isn't allowed in {}", tier.name()),
            Err(e) => format!("{e}, in {}", tier.name()),
        };
        report
            .refused
            .push(format!("{}@{}: {why}", p.name, p.version));
    }
    report
}

/// The licence a `package.json` gives: `license`, as an expression or an old `{ "type" }`; or
/// the old `licenses`, a list of which any may be chosen.
pub fn licence_of(manifest: &serde_json::Value) -> Option<String> {
    let kind = |v: &serde_json::Value| match v {
        serde_json::Value::String(s) => Some(s.clone()),
        other => other.get("type")?.as_str().map(str::to_string),
    };
    if let Some(l) = manifest.get("license") {
        return kind(l);
    }
    let list: Vec<String> = manifest
        .get("licenses")?
        .as_array()?
        .iter()
        .filter_map(kind)
        .collect();
    (!list.is_empty()).then(|| format!("({})", list.join(" OR ")))
}

/// The packages of the lock in `web`, each licence read from its `package.json` in
/// `node_modules`, or from the lock when it isn't installed, as another platform's isn't.
pub fn read_lock(web: &Path) -> Result<Vec<Locked>, String> {
    let lock = read_json(&web.join(crate::web::LOCK))?;
    let entries = lock
        .get("packages")
        .and_then(|p| p.as_object())
        .ok_or("the lock has no `packages`")?;
    let mut out = Vec::new();
    for (path, entry) in entries {
        if path.is_empty() || entry.get("link").is_some() {
            continue;
        }
        let name = path.rsplit("node_modules/").next().unwrap_or(path);
        let installed = std::fs::read_to_string(web.join(path).join("package.json"))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok());
        out.push(Locked {
            name: name.to_string(),
            version: entry["version"].as_str().unwrap_or_default().to_string(),
            licence: licence_of(installed.as_ref().unwrap_or(entry)),
        });
    }
    Ok(out)
}

/// The packages in the built app's bundle, from the record its build leaves (P4.01a′).
pub fn read_bundle(web: &Path) -> Result<BTreeSet<(String, String)>, String> {
    let path = web.join("dist").join(".packages.json");
    let record = read_json(&path).map_err(|e| format!("{e}; `npm run build` makes it"))?;
    let list = record.as_array().ok_or("the record isn't a list")?;
    Ok(list
        .iter()
        .map(|p| {
            let field = |k: &str| p[k].as_str().unwrap_or_default().to_string();
            (field("name"), field("version"))
        })
        .collect())
}

fn read_json(path: &Path) -> Result<serde_json::Value, String> {
    let text =
        std::fs::read_to_string(path).map_err(|e| format!("can't read {}: {e}", path.display()))?;
    serde_json::from_str(&text).map_err(|e| format!("{} isn't JSON: {e}", path.display()))
}

/// `cargo xtask web licences`: the report, and whether every package is allowed.
pub fn run(root: &Path) -> Result<bool, String> {
    let web = root.join(crate::web::DIR);
    let bundle = read_bundle(&web)?;
    let report = check(&read_lock(&web)?, &bundle);
    print!("{}", render(&report));
    Ok(report.refused.is_empty())
}

/// The report as text: each tier's packages by licence, then what is refused.
pub fn render(report: &Report) -> String {
    let mut out = String::new();
    for tier in [Tier::Ships, Tier::Tools] {
        let counts: Vec<String> = report
            .counts
            .iter()
            .filter(|((t, _), _)| *t == tier)
            .map(|((_, l), n)| format!("{} {n}", if l.is_empty() { "(none)" } else { l }))
            .collect();
        let total: usize = report
            .counts
            .iter()
            .filter(|((t, _), _)| *t == tier)
            .map(|(_, n)| n)
            .sum();
        out += &format!("{} ({total}): {}\n", tier.name(), counts.join(", "));
    }
    if report.refused.is_empty() {
        out += "Every licence is allowed.\n";
    } else {
        out += "Not allowed; for the owner:\n";
        for line in &report.refused {
            out += &format!("  {line}\n");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spdx_expressions_are_met_by_any_side_of_or_and_every_side_of_and() {
        let ships = |e: &str| allowed(e, Tier::Ships);
        assert_eq!(ships("MIT"), Ok(true));
        assert_eq!(ships("GPL-3.0-only"), Ok(false));
        assert_eq!(ships("MIT OR GPL-3.0-only"), Ok(true));
        assert_eq!(ships("(GPL-3.0-only or MIT)"), Ok(true), "any case");
        assert_eq!(ships("MIT AND GPL-3.0-only"), Ok(false));
        assert_eq!(ships("MIT AND (ISC OR GPL-3.0-only)"), Ok(true));
        assert_eq!(ships("(MIT AND ISC) OR GPL-3.0-only"), Ok(true));
        assert_eq!(
            ships("GPL-3.0-only AND MIT OR ISC"),
            Ok(true),
            "AND binds first"
        );
        assert_eq!(ships("Apache-2.0 WITH LLVM-exception"), Ok(true));
        assert_eq!(
            ships("GPL-2.0-only WITH Classpath-exception-2.0"),
            Ok(false)
        );
        assert_eq!(ships("Apache-2.0+"), Ok(true));
        assert_eq!(ships("LicenseRef-Proprietary"), Ok(false));
        assert_eq!(ships("SEE LICENSE IN LICENSE.md").ok(), None);
    }

    #[test]
    fn an_expression_that_doesnt_parse_is_named() {
        let ships = |e: &str| allowed(e, Tier::Ships);
        assert_eq!(ships(""), Err("no licence given".to_string()));
        assert!(ships("(MIT OR ISC").unwrap_err().contains("isn't closed"));
        assert!(ships("MIT OR").unwrap_err().contains("at the end"));
        assert!(ships("MIT ISC").unwrap_err().contains("`ISC` unexpected"));
        assert!(ships("AND MIT").is_err());
        assert!(ships("MIT OR AND").is_err(), "an operator is no licence");
        assert!(ships("MIT OR )").is_err());
    }

    #[test]
    fn the_tools_may_also_be_mpl_blue_oak_or_python_but_what_ships_may_not() {
        assert_eq!(allowed("MPL-2.0", Tier::Tools), Ok(true));
        assert_eq!(allowed("MPL-2.0", Tier::Ships), Ok(false));
        assert_eq!(allowed("BlueOak-1.0.0", Tier::Tools), Ok(true));
        assert_eq!(allowed("BlueOak-1.0.0", Tier::Ships), Ok(false));
        assert_eq!(allowed("Python-2.0", Tier::Tools), Ok(true));
        assert_eq!(allowed("Python-2.0", Tier::Ships), Ok(false));
        assert_eq!(allowed("0BSD", Tier::Ships), Ok(true), "Q80");
        assert_eq!(allowed("GPL-3.0-only", Tier::Tools), Ok(false));
    }

    #[test]
    fn what_ships_follows_deny_tomls_list() {
        let deny = include_str!("../../deny.toml");
        let allow = deny
            .split("allow = [")
            .nth(1)
            .and_then(|rest| rest.split(']').next())
            .expect("deny.toml has a licence list");
        let listed: BTreeSet<&str> = allow
            .split(['"', ',', '\n', ' '])
            .filter(|s| !s.is_empty() && !s.starts_with('#'))
            .collect();
        let ours: BTreeSet<&str> = SHIPS
            .iter()
            .copied()
            .filter(|l| !["0BSD", "MIT-0"].contains(l))
            .collect();
        assert_eq!(ours, listed);
    }

    fn locked(name: &str, version: &str, licence: Option<&str>) -> Locked {
        Locked {
            name: name.to_string(),
            version: version.to_string(),
            licence: licence.map(str::to_string),
        }
    }

    #[test]
    fn a_package_is_held_to_its_tier_by_the_bundle() {
        let bundle: BTreeSet<(String, String)> = [("vue".to_string(), "3.5.46".to_string())].into();
        let packages = [
            locked("vue", "3.5.46", Some("MIT")),
            locked("vue", "3.4.0", Some("MPL-2.0")),
            locked("lightningcss", "1.30.0", Some("MPL-2.0")),
            locked("left-pad", "1.0.0", None),
            locked("gpl-tool", "2.0.0", Some("GPL-3.0-only")),
        ];
        let report = check(&packages, &bundle);
        assert_eq!(report.counts[&(Tier::Ships, "MIT".to_string())], 1);
        assert_eq!(report.counts[&(Tier::Tools, "MPL-2.0".to_string())], 2);
        assert_eq!(
            report.refused,
            [
                "left-pad@1.0.0: no licence given, in the tools",
                "gpl-tool@2.0.0: `GPL-3.0-only` isn't allowed in the tools",
            ]
        );
        // The same MPL-2.0 package in the bundle is refused.
        let bundle: BTreeSet<(String, String)> =
            [("lightningcss".to_string(), "1.30.0".to_string())].into();
        let report = check(&packages[2..3], &bundle);
        assert_eq!(
            report.refused,
            ["lightningcss@1.30.0: `MPL-2.0` isn't allowed in what ships"]
        );
    }

    #[test]
    fn a_manifests_licence_is_read_in_its_old_forms_too() {
        let read = |text: &str| licence_of(&serde_json::from_str(text).unwrap());
        assert_eq!(read(r#"{"license": "MIT"}"#).as_deref(), Some("MIT"));
        assert_eq!(
            read(r#"{"license": {"type": "ISC"}}"#).as_deref(),
            Some("ISC")
        );
        assert_eq!(
            read(r#"{"licenses": [{"type": "MIT"}, {"type": "Apache-2.0"}]}"#).as_deref(),
            Some("(MIT OR Apache-2.0)")
        );
        assert_eq!(read(r#"{"name": "x"}"#), None);
    }

    #[test]
    fn the_report_gives_each_tiers_count_by_licence_then_whats_refused() {
        let bundle: BTreeSet<(String, String)> = [("vue".to_string(), "3".to_string())].into();
        let packages = [
            locked("vue", "3", Some("MIT")),
            locked("a", "1", Some("MIT")),
            locked("b", "1", Some("MIT")),
            locked("c", "1", None),
        ];
        assert_eq!(
            render(&check(&packages, &bundle)),
            "what ships (1): MIT 1\n\
             the tools (3): (none) 1, MIT 2\n\
             Not allowed; for the owner:\n  c@1: no licence given, in the tools\n"
        );
        assert_eq!(
            render(&check(&packages[..1], &bundle)),
            "what ships (1): MIT 1\nthe tools (0): \nEvery licence is allowed.\n"
        );
    }

    #[test]
    fn the_lock_and_the_bundle_are_read_from_disk() {
        let root = std::env::temp_dir().join(format!("xtask-licences-{}", std::process::id()));
        let web = root.join(crate::web::DIR);
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(web.join("node_modules/a")).unwrap();
        std::fs::create_dir_all(web.join("dist")).unwrap();
        let lock = r#"{"packages": {
            "": {"name": "app"},
            "node_modules/a": {"version": "1.0.0", "license": "ISC"},
            "node_modules/a/node_modules/@s/b": {"version": "2.0.0", "license": "MPL-2.0"},
            "node_modules/linked": {"link": true}
        }}"#;
        std::fs::write(web.join("package-lock.json"), lock).unwrap();
        std::fs::write(
            web.join("node_modules/a/package.json"),
            r#"{"license": "MIT"}"#,
        )
        .unwrap();
        assert!(read_bundle(&web).unwrap_err().contains("npm run build"));
        std::fs::write(
            web.join("dist/.packages.json"),
            r#"[{"name": "a", "version": "1.0.0"}]"#,
        )
        .unwrap();
        let mut packages = read_lock(&web).unwrap();
        packages.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(
            packages,
            [
                locked("@s/b", "2.0.0", Some("MPL-2.0")),
                locked("a", "1.0.0", Some("MIT")),
            ],
            "the installed package's own licence, else the lock's"
        );
        let report = check(&packages, &read_bundle(&web).unwrap());
        assert!(report.refused.is_empty(), "{:?}", report.refused);
        assert_eq!(run(&root), Ok(true));
        // Broken on purpose: the installed package's licence, GPL; the command fails.
        let gpl = r#"{"license": "GPL-3.0-only"}"#;
        std::fs::write(web.join("node_modules/a/package.json"), gpl).unwrap();
        assert_eq!(run(&root), Ok(false));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
