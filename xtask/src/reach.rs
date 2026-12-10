//! What a change reaches (ADR-0005): the packages that hold changed files and, for the
//! phase gate, every package that depends on them. Some files reach every check.

use crate::exec;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;

/// Files and folders whose change reaches every check: the build's own configuration, and
/// the gate's code. A folder ends in `/`.
pub const REACHES_EVERYTHING: &[&str] = &[
    "Cargo.toml",
    "Cargo.lock",
    "rust-toolchain.toml",
    "rustfmt.toml",
    "deny.toml",
    ".cargo/",
    "xtask/",
];

/// The folders of Python code, which no package holds: a change there reaches the Python steps
/// (G1p, P2.04a).
pub const REACHES_PYTHON: &[&str] = &[
    "python/",
    "extensions/python/",
    "extensions/samples/python/",
];

/// The app's folder: a change there reaches the app's steps (G1w, P4.01a), and no package.
pub const REACHES_WEB: &str = "web/";

/// A workspace member and its folder, as reach sees them.
#[derive(Debug, Clone)]
pub struct PackageDir {
    /// The member's name.
    pub name: String,
    /// Its folder, relative to the workspace's root, with `/` between parts.
    pub dir: String,
}

/// What a change reaches.
#[derive(Debug, Default, Clone)]
pub struct Reach {
    /// Why every check runs, when the change reaches everything.
    pub everything: Option<String>,
    /// The packages reached, each with why.
    pub packages: BTreeMap<String, String>,
    /// Why the Python steps run, when the change reaches Python code.
    pub python: Option<String>,
    /// Why the app's steps run, when the change reaches the app.
    pub web: Option<String>,
    /// The app's end-to-end specs the change reaches (P4.01b): filled in by the runner, which
    /// reads them, from G1.
    pub specs: crate::e2e::Specs,
}

/// Works out what `changed` reaches. `edges` are the members' dependencies as (dependent,
/// dependency). With `dependents`, the packages that depend on a reached one, directly or
/// not, are reached too.
pub fn compute(
    changed: &[String],
    packages: &[PackageDir],
    edges: &[(String, String)],
    dependents: bool,
) -> Reach {
    let mut reach = Reach::default();
    for path in changed {
        if REACHES_PYTHON.iter().any(|dir| path.starts_with(dir)) {
            reach
                .python
                .get_or_insert_with(|| format!("changed: `{path}`"));
        }
        if path.starts_with(REACHES_WEB) {
            reach
                .web
                .get_or_insert_with(|| format!("changed: `{path}`"));
        }
        let rule = REACHES_EVERYTHING
            .iter()
            .find(|rule| match rule.strip_suffix('/') {
                Some(dir) => path.starts_with(&format!("{dir}/")),
                None => path == *rule,
            });
        if let Some(rule) = rule {
            reach.everything.get_or_insert_with(|| {
                format!("`{path}` changed, and `{rule}` reaches every check")
            });
        } else if let Some(owner) = owner_of(path, packages) {
            reach
                .packages
                .entry(owner.to_string())
                .or_insert_with(|| format!("changed: `{path}`"));
        }
    }
    if reach.everything.is_some() {
        reach
            .web
            .get_or_insert_with(|| "everything is reached".to_string());
        reach.packages = packages
            .iter()
            .map(|p| (p.name.clone(), "everything is reached".to_string()))
            .collect();
        return reach;
    }
    if dependents {
        let mut queue: VecDeque<String> = reach.packages.keys().cloned().collect();
        while let Some(reached) = queue.pop_front() {
            for (dependent, dependency) in edges {
                if *dependency == reached && !reach.packages.contains_key(dependent) {
                    reach
                        .packages
                        .insert(dependent.clone(), format!("depends on `{reached}`"));
                    queue.push_back(dependent.clone());
                }
            }
        }
    }
    reach
}

/// The member whose folder holds `path`: the deepest, so a crate nested in another's folder wins.
fn owner_of<'a>(path: &str, packages: &'a [PackageDir]) -> Option<&'a str> {
    packages
        .iter()
        .filter(|p| p.dir.is_empty() || path.starts_with(&format!("{}/", p.dir)))
        .max_by_key(|p| p.dir.len())
        .map(|p| p.name.as_str())
}

/// The ref a change is measured from when none is given: `origin/main`, or `main` in a
/// repository without it. Git won't update `main` from a worktree while another checkout has
/// it, so there the local `main` falls behind, and a change would be measured with pull
/// requests merged since. `origin/main` doesn't: the fetch that brings a newer `main` to
/// build on moves it too.
pub fn default_base(root: &Path) -> &'static str {
    let origin = "refs/remotes/origin/main";
    match exec::output(
        "git",
        &["rev-parse", "--verify", "--quiet", origin],
        Some(root),
    ) {
        Some(_) => "origin/main",
        None => "main",
    }
}

/// The files changed since `base`'s merge base with `HEAD`, committed or not, and untracked
/// files; with the merge base itself.
pub fn changed_files(root: &Path, base: &str) -> Result<(String, Vec<String>), String> {
    let git = |args: &[&str]| exec::output("git", args, Some(root));
    let merge_base = git(&["merge-base", base, "HEAD"]).ok_or_else(|| {
        format!("git finds no merge base between `{base}` and HEAD: pass another `--base`")
    })?;
    let tracked = git(&["diff", "--name-only", &merge_base]).ok_or("git diff failed")?;
    let untracked =
        git(&["ls-files", "--others", "--exclude-standard"]).ok_or("git ls-files failed")?;
    let files: BTreeSet<String> = tracked
        .lines()
        .chain(untracked.lines())
        .filter(|line| !line.is_empty())
        .map(str::to_string)
        .collect();
    Ok((merge_base, files.into_iter().collect()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn packages() -> Vec<PackageDir> {
        [
            ("tetera-core", "crates/tetera-core"),
            ("tetera-imaging", "crates/tetera-imaging"),
            ("tetera-api", "crates/tetera-api"),
            ("ex-nested", "crates/tetera-api/examples/nested"),
            ("xtask", "xtask"),
        ]
        .iter()
        .map(|(name, dir)| PackageDir {
            name: name.to_string(),
            dir: dir.to_string(),
        })
        .collect()
    }

    fn edges() -> Vec<(String, String)> {
        [
            ("tetera-imaging", "tetera-core"),
            ("tetera-api", "tetera-imaging"),
        ]
        .iter()
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .collect()
    }

    fn reached(changed: &[&str], dependents: bool) -> Reach {
        let changed: Vec<String> = changed.iter().map(|s| s.to_string()).collect();
        compute(&changed, &packages(), &edges(), dependents)
    }

    #[test]
    fn a_leaf_change_reaches_its_own_package() {
        let r = reached(&["crates/tetera-api/src/lib.rs"], true);
        assert_eq!(r.packages.keys().collect::<Vec<_>>(), ["tetera-api"]);
        assert_eq!(
            r.packages["tetera-api"],
            "changed: `crates/tetera-api/src/lib.rs`"
        );
        assert!(r.everything.is_none());
    }

    #[test]
    fn a_core_change_reaches_every_dependent_with_why() {
        let r = reached(&["crates/tetera-core/src/lib.rs"], true);
        assert_eq!(
            r.packages.keys().collect::<Vec<_>>(),
            ["tetera-api", "tetera-core", "tetera-imaging"]
        );
        assert_eq!(r.packages["tetera-imaging"], "depends on `tetera-core`");
        assert_eq!(r.packages["tetera-api"], "depends on `tetera-imaging`");
    }

    #[test]
    fn without_dependents_only_changed_packages_are_reached() {
        let r = reached(&["crates/tetera-core/src/lib.rs"], false);
        assert_eq!(r.packages.keys().collect::<Vec<_>>(), ["tetera-core"]);
    }

    #[test]
    fn the_build_configuration_and_the_gate_reach_everything() {
        for path in [
            "Cargo.toml",
            "Cargo.lock",
            ".cargo/config.toml",
            "xtask/src/reach.rs",
        ] {
            let r = reached(&[path], false);
            assert!(r.everything.as_deref().unwrap().contains(path), "{path}");
            assert_eq!(r.packages.len(), packages().len(), "{path}");
        }
    }

    #[test]
    fn a_crates_own_manifest_reaches_only_that_crate() {
        let r = reached(&["crates/tetera-core/Cargo.toml"], false);
        assert!(r.everything.is_none());
        assert_eq!(r.packages.keys().collect::<Vec<_>>(), ["tetera-core"]);
    }

    #[test]
    fn python_code_reaches_the_python_steps_and_no_package() {
        for path in [
            "python/tetera-ext/src/tetera_ext/shm.py",
            "python/tetera-ext/uv.lock",
            "extensions/samples/python/ext-py-threshold/pyproject.toml",
            "extensions/python/ext-py-nuclei/segment.py",
        ] {
            let r = reached(&[path, "docs/README.md"], true);
            assert_eq!(r.python, Some(format!("changed: `{path}`")));
            assert!(r.packages.is_empty() && r.everything.is_none(), "{path}");
        }
        let r = reached(&["pythonic/a.py", "crates/tetera-core/python/b.py"], true);
        assert_eq!(r.python, None, "another folder's");
        // With a change that reaches everything, it is still said.
        let r = reached(&["xtask/src/reach.rs", "python/tetera-ext/a.py"], false);
        assert!(r.everything.is_some() && r.python.is_some());
    }

    #[test]
    fn the_apps_files_reach_the_apps_steps_and_no_package() {
        for path in [
            "web/src/app/App.vue",
            "web/package-lock.json",
            "web/package.json",
            "web/eslint.config.js",
        ] {
            let r = reached(&[path, "docs/README.md"], true);
            assert_eq!(r.web, Some(format!("changed: `{path}`")));
            assert!(r.packages.is_empty() && r.everything.is_none(), "{path}");
        }
        // The gates' code reaches the app's steps, as it reaches every check.
        let r = reached(&["xtask/src/web.rs"], false);
        assert_eq!(r.web.as_deref(), Some("everything is reached"));
        // Another folder's name that only starts alike, and docs, reach nothing of it.
        let r = reached(
            &[
                "webby/a.ts",
                "docs/m4/phases.md",
                "crates/tetera-api/web/x.ts",
            ],
            true,
        );
        assert_eq!(r.web, None);
    }

    #[test]
    fn docs_reach_nothing() {
        let r = reached(
            &[
                "docs/implementation-plan.md",
                "README.md",
                ".vscode/launch.json",
            ],
            true,
        );
        assert!(r.everything.is_none());
        assert!(r.packages.is_empty());
        assert!(r.web.is_none() && r.python.is_none());
    }

    #[test]
    fn the_deepest_folder_owns_a_file() {
        let r = reached(&["crates/tetera-api/examples/nested/src/main.rs"], false);
        assert_eq!(r.packages.keys().collect::<Vec<_>>(), ["ex-nested"]);
    }

    #[test]
    fn a_folder_name_that_only_starts_alike_is_another_folder() {
        let r = reached(
            &["crates/tetera-core-extra/src/lib.rs", "xtasks/notes.txt"],
            false,
        );
        assert!(r.packages.is_empty(), "{:?}", r.packages);
        assert!(r.everything.is_none());
    }
}
