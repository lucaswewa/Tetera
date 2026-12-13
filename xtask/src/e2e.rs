//! The app's end-to-end specs, `web/e2e/*.spec.ts` (P4.01b, ADR-0036): which a change reaches.
//!
//! Each spec names what it covers in a line `// Covers: <path>, <path>`, each a path in `web/`,
//! a folder ending in `/`. At G1 a spec runs when the change reaches the spec itself or a path
//! it covers. Every spec runs when the change reaches the server (`tetera-server`, so any crate
//! it depends on) or the fixture extension the media spec installs on its server (P4.03a′), the
//! fixture, Playwright's configuration, the app's packages, or the configuration the fixture's
//! servers read. G2 runs every spec.

use std::path::Path;

/// The specs' folder, in `web/`.
pub const DIR: &str = "e2e";

/// What each spec's line of what it covers begins with.
pub const COVERS: &str = "// Covers:";

/// Files in `web/` whose change reaches every spec.
pub const EVERY_SPEC: &[&str] = &[
    "e2e/server.ts",
    "e2e/fixtures.ts",
    "playwright.config.ts",
    "tsconfig.e2e.json",
    "package.json",
    "package-lock.json",
];

/// The folder in the repository the fixture's servers read their objectives from.
pub const CONFIGS: &str = "configs/";

/// The package whose reach, with what it depends on, reaches every spec.
pub const SERVER: &str = "tetera-server";

/// The fixture extensions the specs install on their servers, the media spec's (P4.03a′) and the
/// workflows spec's (P4.07c′): their reach, as the server's, reaches every spec.
pub const FIXTURES: [&str; 2] = ["ext-fixture-artifacts", "ext-fixture-workflow"];

/// Why the change reaches every spec through a package it reaches, `packages` each with why:
/// the server's why, or the first fixture extension's.
pub fn server_reached(packages: &std::collections::BTreeMap<String, String>) -> Option<&str> {
    std::iter::once(&SERVER)
        .chain(&FIXTURES)
        .find_map(|package| packages.get(*package))
        .map(String::as_str)
}

/// A spec: its file, in `web/`, and the paths it covers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spec {
    /// Its file, such as `e2e/welcome.spec.ts`.
    pub file: String,
    /// The paths in `web/` it covers.
    pub covers: Vec<String>,
}

/// The specs a change reaches.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Specs {
    /// None.
    #[default]
    None,
    /// Every spec, and why.
    All(String),
    /// These, in `web/`, and why.
    Some(Vec<String>, String),
}

/// The paths in the first line of `text` that begins with [`COVERS`].
pub fn covers(text: &str) -> Vec<String> {
    text.lines()
        .find_map(|line| line.trim().strip_prefix(COVERS))
        .map(|paths| {
            paths
                .split(',')
                .map(str::trim)
                .filter(|p| !p.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// The specs in the app's folder `web`, by file.
pub fn read(web: &Path) -> Result<Vec<Spec>, String> {
    let dir = web.join(DIR);
    let entries = match std::fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("{}: {e}", dir.display())),
    };
    let mut specs = Vec::new();
    for entry in entries {
        let path = entry.map_err(|e| e.to_string())?.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !name.ends_with(".spec.ts") {
            continue;
        }
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        specs.push(Spec {
            file: format!("{DIR}/{name}"),
            covers: covers(&text),
        });
    }
    specs.sort_by(|a, b| a.file.cmp(&b.file));
    Ok(specs)
}

/// Whether `path` is `rule`, or inside it when `rule` is a folder ending in `/`.
fn under(path: &str, rule: &str) -> bool {
    if rule.ends_with('/') {
        path.starts_with(rule)
    } else {
        path == rule
    }
}

/// The specs that `changed`, the change's files from the repository's root, reaches; with
/// `server`, why the change reaches the server, if it does.
pub fn select(changed: &[String], server: Option<&str>, specs: &[Spec]) -> Specs {
    if specs.is_empty() {
        return Specs::None;
    }
    if let Some(why) = server {
        return Specs::All(format!("the server is reached ({why})"));
    }
    if let Some(path) = changed.iter().find(|p| p.starts_with(CONFIGS)) {
        return Specs::All(format!("changed: `{path}`, which the specs' servers read"));
    }
    let in_web: Vec<&str> = changed
        .iter()
        .filter_map(|p| p.strip_prefix(crate::reach::REACHES_WEB))
        .collect();
    if let Some(path) = in_web.iter().find(|p| EVERY_SPEC.contains(p)) {
        return Specs::All(format!("changed: `web/{path}`, which every spec runs on"));
    }
    let mut chosen = Vec::new();
    let mut why = None;
    for spec in specs {
        let reached = in_web
            .iter()
            .find(|p| **p == spec.file || spec.covers.iter().any(|rule| under(p, rule)));
        if let Some(path) = reached {
            chosen.push(spec.file.clone());
            why.get_or_insert_with(|| {
                format!("changed: `web/{path}`, which `{}` covers", spec.file)
            });
        }
    }
    match why {
        Some(why) => Specs::Some(chosen, why),
        None => Specs::None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(file: &str, covers: &[&str]) -> Spec {
        Spec {
            file: file.to_string(),
            covers: covers.iter().map(|c| c.to_string()).collect(),
        }
    }

    fn changed(paths: &[&str]) -> Vec<String> {
        paths.iter().map(|p| p.to_string()).collect()
    }

    #[test]
    fn a_specs_covers_line_is_read() {
        let text =
            "// Covers: src/app/, src/features/welcome/,index.html\n// Covers: later/\nimport x";
        assert_eq!(
            covers(text),
            ["src/app/", "src/features/welcome/", "index.html"]
        );
        assert!(covers("import x\n// covers: lower case\n").is_empty());
        assert!(covers("// Covers:\n").is_empty());
    }

    #[test]
    fn a_change_reaches_the_specs_that_cover_it() {
        let specs = [
            spec("e2e/a.spec.ts", &["src/features/a/", "index.html"]),
            spec("e2e/b.spec.ts", &["src/features/b/"]),
            spec("e2e/c.spec.ts", &[]),
        ];
        let some = |files: &[&str], why: &str| {
            Specs::Some(
                files.iter().map(|f| f.to_string()).collect(),
                why.to_string(),
            )
        };
        assert_eq!(
            select(&changed(&["web/src/features/b/B.vue"]), None, &specs),
            some(
                &["e2e/b.spec.ts"],
                "changed: `web/src/features/b/B.vue`, which `e2e/b.spec.ts` covers"
            )
        );
        assert_eq!(
            select(
                &changed(&["web/index.html", "web/e2e/c.spec.ts"]),
                None,
                &specs
            ),
            some(
                &["e2e/a.spec.ts", "e2e/c.spec.ts"],
                "changed: `web/index.html`, which `e2e/a.spec.ts` covers"
            ),
            "a covered file, and a spec itself"
        );
        assert_eq!(
            select(
                &changed(&["web/index.html.bak", "web/src/features/ab/x.ts"]),
                None,
                &specs
            ),
            Specs::None,
            "only a file named, and only a folder's own files"
        );
        assert_eq!(
            select(&changed(&["docs/m4/phases.md"]), None, &specs),
            Specs::None
        );
    }

    #[test]
    fn the_server_or_the_fixture_extension_reached_is_why_every_spec_runs() {
        let reached = |packages: &[(&str, &str)]| {
            let packages = packages
                .iter()
                .map(|(p, why)| ((*p).to_string(), (*why).to_string()))
                .collect();
            server_reached(&packages).map(str::to_string)
        };
        assert_eq!(reached(&[("tetera-core", "changed")]), None);
        assert_eq!(
            reached(&[("tetera-server", "depends on tetera-api")]),
            Some("depends on tetera-api".to_string())
        );
        assert_eq!(
            reached(&[("ext-fixture-artifacts", "changed: lib.rs")]),
            Some("changed: lib.rs".to_string())
        );
        assert_eq!(
            reached(&[("ext-fixture-artifacts", "b"), ("tetera-server", "a")]),
            Some("a".to_string())
        );
        assert_eq!(
            reached(&[("ext-fixture-workflow", "changed: lib.rs")]),
            Some("changed: lib.rs".to_string())
        );
    }

    #[test]
    fn the_server_the_fixture_or_the_configuration_reaches_every_spec() {
        let specs = [spec("e2e/a.spec.ts", &["src/a/"])];
        assert_eq!(
            select(
                &changed(&["crates/tetera-api/src/web.rs"]),
                Some("depends on `tetera-api`"),
                &specs
            ),
            Specs::All("the server is reached (depends on `tetera-api`)".to_string())
        );
        for path in [
            "web/e2e/server.ts",
            "web/playwright.config.ts",
            "web/package-lock.json",
        ] {
            assert!(
                matches!(select(&changed(&[path]), None, &specs), Specs::All(why) if why.contains(path)),
                "{path}"
            );
        }
        assert!(matches!(
            select(&changed(&["configs/objectives.toml"]), None, &specs),
            Specs::All(_)
        ));
        assert_eq!(
            select(&changed(&["web/e2e/server.ts"]), Some("x"), &[]),
            Specs::None,
            "no spec, none to run"
        );
    }

    #[test]
    fn the_specs_are_read_from_their_folder() {
        let web = std::env::temp_dir().join(format!("xtask-e2e-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&web);
        assert_eq!(read(&web).unwrap(), [], "no folder, no specs");
        std::fs::create_dir_all(&web).unwrap();
        std::fs::write(web.join(DIR), "").unwrap();
        assert!(read(&web).is_err(), "a file where the folder should be");
        std::fs::remove_file(web.join(DIR)).unwrap();
        std::fs::create_dir_all(web.join(DIR)).unwrap();
        std::fs::write(web.join("e2e/b.spec.ts"), "// Covers: src/b/\n").unwrap();
        std::fs::write(web.join("e2e/a.spec.ts"), "// Covers: src/a/, index.html\n").unwrap();
        std::fs::write(web.join("e2e/server.ts"), "// Covers: not a spec\n").unwrap();
        assert_eq!(
            read(&web).unwrap(),
            [
                spec("e2e/a.spec.ts", &["src/a/", "index.html"]),
                spec("e2e/b.spec.ts", &["src/b/"])
            ]
        );
        std::fs::remove_dir_all(&web).unwrap();
    }
}
