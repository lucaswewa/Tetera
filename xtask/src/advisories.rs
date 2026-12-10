//! The app's advisories (P4.01a′, ADR-0035), from `npm audit`: none is allowed in what ships. A
//! tool's is ignored only when `web/advisories.toml` lists it with a reason and the owner's
//! date, as RUSTSEC's are in deny.toml; and only until its `until`, if it gives one.

use crate::toml_lite;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;

/// The list of advisories ignored, in the app's folder.
pub const LIST: &str = "advisories.toml";

/// An advisory `npm audit` reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Advisory {
    /// Its GHSA id, from its link; else npm's own number.
    pub id: String,
    /// The package it is in.
    pub package: String,
    /// How bad, as npm says.
    pub severity: String,
    /// Its title.
    pub title: String,
}

/// An advisory the owner let the tools hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ignore {
    /// Why it can wait.
    pub reason: String,
    /// When the owner said so, `YYYY-MM-DD`.
    pub approved: String,
    /// The last day it may be ignored, if any.
    pub until: Option<String>,
}

/// The advisories in `npm audit --json`'s output: the packages each is in, not those that
/// only depend on them.
pub fn read_audit(json: &str) -> Result<Vec<Advisory>, String> {
    let audit: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("npm audit's output isn't JSON: {e}"))?;
    let Some(found) = audit.get("vulnerabilities").and_then(|v| v.as_object()) else {
        return Err(audit
            .pointer("/error/summary")
            .and_then(|s| s.as_str())
            .map_or("npm audit's output has no `vulnerabilities`".into(), |e| {
                format!("npm audit failed: {e}")
            }));
    };
    let mut out = Vec::new();
    for (package, entry) in found {
        for via in entry["via"].as_array().into_iter().flatten() {
            if !via.is_object() {
                continue;
            }
            let field = |k: &str| via[k].as_str().unwrap_or_default().to_string();
            let url = field("url");
            let id = match url.rsplit('/').next() {
                Some(last) if last.starts_with("GHSA-") => last.to_string(),
                _ => via["source"].to_string(),
            };
            out.push(Advisory {
                id,
                package: package.clone(),
                severity: field("severity"),
                title: field("title"),
            });
        }
    }
    out.sort_by(|a, b| (&a.package, &a.id).cmp(&(&b.package, &b.id)));
    out.dedup();
    Ok(out)
}

/// The list of ignores, by GHSA id: each a section with `reason` and `approved`, and perhaps
/// `until`. A section without its reason or the owner's date is refused.
pub fn read_list(text: &str) -> Result<BTreeMap<String, Ignore>, String> {
    let mut out = BTreeMap::new();
    for (id, keys) in toml_lite::sections(text) {
        if id.is_empty() {
            continue;
        }
        let get = |k: &str| keys.get(k).map(|v| v.trim_matches('"').to_string());
        let date = |v: &str| v.len() == 10 && v.as_bytes()[4] == b'-' && v.as_bytes()[7] == b'-';
        let (Some(reason), Some(approved)) = (get("reason"), get("approved")) else {
            return Err(format!(
                "`{id}` needs a `reason` and the owner's date, `approved`"
            ));
        };
        if reason.is_empty() || !date(&approved) {
            return Err(format!(
                "`{id}`: a reason, and a date as YYYY-MM-DD, are needed"
            ));
        }
        let until = get("until");
        if until.as_deref().is_some_and(|u| !date(u)) {
            return Err(format!("`{id}`: `until` is a date, as YYYY-MM-DD"));
        }
        out.insert(
            id,
            Ignore {
                reason,
                approved,
                until,
            },
        );
    }
    Ok(out)
}

/// What the check found: lines to print, and whether it passes.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// The advisories refused, each with why.
    pub refused: Vec<String>,
    /// The advisories ignored, each with its reason.
    pub ignored: Vec<String>,
    /// Ignores no longer needed, so the list shrinks.
    pub stale: Vec<String>,
}

/// Checks `found` against the list, on `today` (`YYYY-MM-DD`): an advisory in a package of the
/// bundle (`ships`, by name) is refused, listed or not.
pub fn check(
    found: &[Advisory],
    list: &BTreeMap<String, Ignore>,
    ships: &BTreeSet<String>,
    today: &str,
) -> Report {
    let mut report = Report::default();
    let mut seen = BTreeSet::new();
    for a in found {
        seen.insert(a.id.clone());
        let what = format!("{} in {} ({}): {}", a.id, a.package, a.severity, a.title);
        if ships.contains(&a.package) {
            report.refused.push(format!("{what}; it ships"));
            continue;
        }
        match list.get(&a.id) {
            None => report.refused.push(format!("{what}; not in {LIST}")),
            Some(i) if i.until.as_deref().is_some_and(|u| u < today) => {
                let until = i.until.as_deref().unwrap_or_default();
                report
                    .refused
                    .push(format!("{what}; its ignore ended on {until}"));
            }
            Some(i) => report.ignored.push(format!(
                "{what}; ignored, as the owner said on {}: {}",
                i.approved, i.reason
            )),
        }
    }
    for id in list.keys().filter(|id| !seen.contains(*id)) {
        report
            .stale
            .push(format!("{id} is no longer reported: take it off {LIST}"));
    }
    report
}

/// `cargo xtask web advisories`: `npm audit` in the app's folder, checked against its list.
pub fn run(root: &Path) -> Result<bool, String> {
    let today = crate::exec::output("date", &["-u", "+%F"], None)
        .map(|d| d.trim().to_string())
        .ok_or("`date` didn't run")?;
    run_with(root, &[crate::web::npm()], &today)
}

/// [`run`], with `npm` as the program and any arguments before `audit`, and `today` as the date.
pub fn run_with(root: &Path, npm: &[String], today: &str) -> Result<bool, String> {
    let web = root.join(crate::web::DIR);
    let (program, first) = npm.split_first().ok_or("no npm to run")?;
    let out = Command::new(program)
        .args(first)
        .args(["audit", "--json"])
        .current_dir(&web)
        .output()
        .map_err(|e| format!("npm didn't start: {e}"))?;
    // npm audit exits non-zero when it finds anything; its JSON says what.
    let found = read_audit(&String::from_utf8_lossy(&out.stdout))?;
    let list = match std::fs::read_to_string(web.join(LIST)) {
        Ok(text) => read_list(&text)?,
        Err(_) => BTreeMap::new(),
    };
    let ships = crate::licences::read_bundle(&web)?
        .into_iter()
        .map(|(name, _)| name)
        .collect();
    let report = check(&found, &list, &ships, today);
    for line in report.ignored.iter().chain(&report.stale) {
        println!("{line}");
    }
    for line in &report.refused {
        println!("REFUSED {line}");
    }
    if report.refused.is_empty() {
        println!(
            "{} advisories, none refused: none in what ships, and each tool's listed.",
            found.len()
        );
    }
    Ok(report.refused.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    const AUDIT: &str = r#"{"vulnerabilities": {
        "cross-spawn": {"severity": "critical", "via": [
            {"source": 1250823, "name": "cross-spawn", "severity": "critical",
             "title": "Command injection on Windows",
             "url": "https://github.com/advisories/GHSA-ghv9-86vm-4v8m"}]},
        "js-beautify": {"severity": "moderate", "via": ["glob", "editorconfig"]},
        "glob": {"severity": "moderate", "via": [
            {"source": 1250818, "name": "glob", "severity": "moderate", "title": "ignore patterns",
             "url": "https://github.com/advisories/GHSA-qxr8-q827-836c"},
            "minimatch"]},
        "odd": {"severity": "low", "via": [
            {"source": 42, "name": "odd", "severity": "low", "title": "no link", "url": ""}]}
    }}"#;

    #[test]
    fn npm_audits_output_gives_each_advisory_where_it_is() {
        let found = read_audit(AUDIT).unwrap();
        let ids: Vec<(&str, &str)> = found
            .iter()
            .map(|a| (a.package.as_str(), a.id.as_str()))
            .collect();
        assert_eq!(
            ids,
            [
                ("cross-spawn", "GHSA-ghv9-86vm-4v8m"),
                ("glob", "GHSA-qxr8-q827-836c"),
                ("odd", "42"),
            ],
            "js-beautify only depends on them"
        );
        assert_eq!(found[0].severity, "critical");
        assert_eq!(read_audit(r#"{"vulnerabilities": {}}"#).unwrap(), []);
        let failed = r#"{"error": {"code": "ENOLOCK", "summary": "no lock"}}"#;
        assert_eq!(read_audit(failed).unwrap_err(), "npm audit failed: no lock");
        assert!(read_audit("not json").is_err());
    }

    const LIST_TEXT: &str = r#"
# Tools' advisories the owner let wait.
[GHSA-ghv9-86vm-4v8m]
package = "cross-spawn"
reason = "Windows only; the tools run in WSL"
approved = "2026-12-09"
until = "2026-12-21"

[GHSA-gone-0000-0000]
reason = "fixed since"
approved = "2026-12-01"
"#;

    #[test]
    fn the_list_is_read_and_each_ignore_needs_a_reason_and_the_owners_date() {
        let list = read_list(LIST_TEXT).unwrap();
        assert_eq!(list.len(), 2);
        let i = &list["GHSA-ghv9-86vm-4v8m"];
        assert_eq!(i.approved, "2026-12-09");
        assert_eq!(i.until.as_deref(), Some("2026-12-21"));
        assert!(
            read_list("[GHSA-a]\nreason = \"x\"\n")
                .unwrap_err()
                .contains("owner's date")
        );
        assert!(read_list("[GHSA-a]\napproved = \"2026-12-09\"\n").is_err());
        assert!(read_list("[GHSA-a]\nreason = \"\"\napproved = \"2026-12-09\"\n").is_err());
        assert!(read_list("[GHSA-a]\nreason = \"x\"\napproved = \"soon\"\n").is_err());
        let bad_until = "[GHSA-a]\nreason = \"x\"\napproved = \"2026-12-09\"\nuntil = \"later\"\n";
        assert!(read_list(bad_until).unwrap_err().contains("until"));
    }

    #[test]
    fn a_tools_listed_advisory_is_ignored_until_its_date_and_one_in_what_ships_never() {
        let found = read_audit(AUDIT).unwrap();
        let list = read_list(LIST_TEXT).unwrap();
        let report = check(&found, &list, &BTreeSet::new(), "2026-12-10");
        assert_eq!(report.ignored.len(), 1);
        assert!(report.ignored[0].contains("as the owner said on 2026-12-09: Windows only"));
        assert_eq!(report.refused.len(), 2, "glob and odd aren't listed");
        assert!(report.refused[0].ends_with("not in advisories.toml"));
        assert_eq!(
            report.stale,
            ["GHSA-gone-0000-0000 is no longer reported: take it off advisories.toml"]
        );

        // On its last day it is still ignored; the day after, refused.
        assert_eq!(
            check(&found[..1], &list, &BTreeSet::new(), "2026-12-21").refused,
            [""; 0]
        );
        let after = check(&found[..1], &list, &BTreeSet::new(), "2026-12-22");
        assert!(after.refused[0].ends_with("its ignore ended on 2026-12-21"));

        // Broken on purpose: the same advisory in a package that ships is refused, listed or not.
        let ships: BTreeSet<String> = ["cross-spawn".to_string()].into();
        let report = check(&found[..1], &list, &ships, "2026-12-10");
        assert!(report.refused[0].ends_with("; it ships"), "{report:?}");
        assert!(report.ignored.is_empty());
    }

    #[test]
    fn the_command_runs_npm_audit_in_the_apps_folder_and_fails_on_a_refusal() {
        let root = std::env::temp_dir().join(format!("xtask-advisories-{}", std::process::id()));
        let web = root.join(crate::web::DIR);
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(web.join("dist")).unwrap();
        // A stand-in for npm, which answers `audit --json` in its folder with the file there. It
        // is read by `sh`, not run itself: a file just written can't be run while another test
        // forks, as the child holds it open for writing ("Text file busy"; G1's stress run).
        let script = root.join("npm.sh");
        std::fs::write(
            &script,
            "[ \"$1 $2\" = 'audit --json' ] && cat audit.json\n",
        )
        .unwrap();
        std::fs::write(web.join("audit.json"), AUDIT).unwrap();
        std::fs::write(web.join("dist/.packages.json"), "[]").unwrap();
        let npm = &["sh".to_string(), script.display().to_string()];
        let ignore = |id: &str| format!("[{id}]\nreason = \"x\"\napproved = \"2026-12-09\"\n");
        let all = ["GHSA-ghv9-86vm-4v8m", "GHSA-qxr8-q827-836c", "42"]
            .map(ignore)
            .concat();
        std::fs::write(web.join(LIST), &all).unwrap();
        assert_eq!(run_with(&root, npm, "2026-12-10"), Ok(true));
        // Broken on purpose: one taken off the list.
        std::fs::write(web.join(LIST), ignore("GHSA-ghv9-86vm-4v8m")).unwrap();
        assert_eq!(run_with(&root, npm, "2026-12-10"), Ok(false));
        assert!(
            run_with(&root, &["no-such-npm-here".to_string()], "2026-12-10")
                .unwrap_err()
                .contains("didn't start")
        );
        std::fs::remove_dir_all(&root).unwrap();
    }
}
