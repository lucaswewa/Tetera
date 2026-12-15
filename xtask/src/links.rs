//! `cargo xtask links` (P4.12b): the relative links in the repository's Markdown, and their
//! anchors, checked as GitHub reads them. A link to a file or folder that isn't there, or to a
//! heading the file hasn't, is a fault; links with a scheme (`https:`, `mailto:`) aren't followed.
//!
//! The files are those git knows of, added or not, but not those it ignores. Links in code, fenced
//! or in backticks, are left alone. A heading's anchor is GitHub's: its text as shown, in lower
//! case, with spaces as hyphens and anything but letters, digits, hyphens and underscores dropped;
//! a heading met again gets `-1`, `-2`, …. An `<a id="…">` or `<a name="…">` is an anchor too.

use std::collections::{BTreeSet, HashMap};
use std::path::{Component, Path, PathBuf};
use std::process::Command;

/// The Markdown files under `root` that git knows of, added or not, but not ignored.
pub fn markdown_files(root: &Path) -> Result<Vec<PathBuf>, String> {
    let out = Command::new("git")
        .args([
            "ls-files",
            "--cached",
            "--others",
            "--exclude-standard",
            "-z",
            "--",
            "*.md",
        ])
        .current_dir(root)
        .output()
        .map_err(|e| format!("git ls-files: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git ls-files: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let mut files: Vec<PathBuf> = out
        .stdout
        .split(|&b| b == 0)
        .filter(|name| !name.is_empty())
        .map(|name| PathBuf::from(String::from_utf8_lossy(name).into_owned()))
        // One removed but not yet committed is listed, and isn't there.
        .filter(|name| root.join(name).is_file())
        .collect();
    files.sort();
    files.dedup();
    Ok(files)
}

/// The links in `text`, each with its line, counted from 1: inline links and pictures, and
/// reference definitions; none in code.
pub fn links(text: &str) -> Vec<(usize, String)> {
    let mut found = Vec::new();
    let mut fence: Option<&str> = None;
    for (n, line) in text.lines().enumerate() {
        let trimmed = line.trim_start();
        if let Some(marker) = fence_marker(trimmed) {
            match fence {
                None => fence = Some(marker),
                Some(open) if trimmed.starts_with(open) => fence = None,
                Some(_) => {}
            }
            continue;
        }
        if fence.is_some() {
            continue;
        }
        let line = without_code(line);
        if let Some(target) = definition(&line) {
            found.push((n + 1, target));
            continue;
        }
        let mut rest = line.as_str();
        while let Some((_, after)) = rest.split_once("](") {
            match inline_target(after) {
                Some((target, then)) => {
                    found.push((n + 1, target));
                    rest = then;
                }
                None => rest = after,
            }
        }
    }
    found
}

/// The fence a line opens or closes, if it is one: three or more backticks or tildes.
fn fence_marker(trimmed: &str) -> Option<&'static str> {
    if trimmed.starts_with("```") {
        Some("```")
    } else if trimmed.starts_with("~~~") {
        Some("~~~")
    } else {
        None
    }
}

/// `line` with its code spans taken out: from a run of backticks to the next run as long. Each
/// turn slices past at least one backtick, so it always ends.
fn without_code(line: &str) -> String {
    let mut out = String::new();
    let mut rest = line;
    while let Some((before, here)) = rest.split_once('`') {
        out.push_str(before);
        let after = here.trim_start_matches('`');
        let ticks = &rest[before.len()..rest.len() - after.len()];
        match after.split_once(ticks) {
            Some((_, then)) => rest = then,
            // Unclosed: backticks as they are.
            None => {
                out.push_str(ticks);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// A reference definition's target: `[name]: target "title"`, indented at most three spaces.
fn definition(line: &str) -> Option<String> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    let rest = line[indent..].strip_prefix('[')?;
    if indent > 3 || rest.starts_with('^') {
        return None;
    }
    let close = rest.find("]:")?;
    let target = rest[close + 2..].split_whitespace().next()?;
    Some(
        target
            .trim_start_matches('<')
            .trim_end_matches('>')
            .to_string(),
    )
}

/// An inline link's target, from just after its `](`, and the text after it: up to the `)` that
/// closes it, parentheses inside balanced, a title after a space dropped. Sliced, not counted,
/// so no offset can be one out unseen: a `)` or `>` left behind can't begin a `](`.
fn inline_target(after: &str) -> Option<(String, &str)> {
    if let Some(inner) = after.strip_prefix('<') {
        let (target, then) = inner.split_once('>')?;
        return Some((target.to_string(), then));
    }
    let mut depth = 0usize;
    for (i, c) in after.char_indices() {
        match c {
            '(' => depth += 1,
            ')' if depth == 0 => {
                let (inside, then) = after.split_at(i);
                let target = inside.split_whitespace().next().unwrap_or("");
                return Some((target.to_string(), &then[1..]));
            }
            ')' => depth -= 1,
            _ => {}
        }
    }
    None
}

/// GitHub's anchor for a heading whose source is `heading`.
pub fn slug(heading: &str) -> String {
    plain(heading)
        .trim()
        .to_lowercase()
        .chars()
        .filter_map(|c| match c {
            ' ' => Some('-'),
            '-' | '_' => Some(c),
            c if c.is_alphanumeric() => Some(c),
            _ => None,
        })
        .collect()
}

/// A heading's text as shown: links and pictures as their text, without code's backticks,
/// emphasis's asterisks or HTML's tags.
fn plain(source: &str) -> String {
    let mut out = String::new();
    let mut rest = source;
    while let Some(at) = rest.find(['[', '`', '*', '<']) {
        out.push_str(&rest[..at]);
        let here = &rest[at..];
        let after = &here[1..];
        match here.as_bytes()[0] {
            b'[' => match after
                .split_once("](")
                .and_then(|(text, link)| inline_target(link).map(|(_, then)| (text, then)))
            {
                Some((text, then)) => {
                    out.push_str(&plain(text));
                    rest = then;
                }
                None => {
                    out.push('[');
                    rest = after;
                }
            },
            b'<' => match after.split_once('>') {
                Some((_, then))
                    if after.starts_with(|c: char| c.is_ascii_alphabetic() || c == '/') =>
                {
                    rest = then;
                }
                _ => {
                    out.push('<');
                    rest = after;
                }
            },
            // A backtick or an asterisk: dropped.
            _ => rest = after,
        }
    }
    out.push_str(rest);
    out.strip_prefix('!').map_or(out.clone(), str::to_string)
}

/// The anchors in `text`: its headings', ATX and setext, numbered as GitHub numbers those met
/// again; and its `<a id>` and `<a name>`s'.
pub fn anchors(text: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut seen: HashMap<String, usize> = HashMap::new();
    let mut add = |heading: &str| {
        let base = slug(heading);
        let n = seen.entry(base.clone()).or_insert(0);
        let anchor = if *n == 0 {
            base.clone()
        } else {
            format!("{base}-{n}")
        };
        *n += 1;
        found.insert(anchor);
    };
    let mut fence: Option<&str> = None;
    let mut previous: Option<&str> = None;
    let mut explicit = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim_start();
        if let Some(marker) = fence_marker(trimmed) {
            match fence {
                None => fence = Some(marker),
                Some(open) if trimmed.starts_with(open) => fence = None,
                Some(_) => {}
            }
            previous = None;
            continue;
        }
        if fence.is_some() {
            continue;
        }
        if let Some(text) = atx(line) {
            add(text);
            previous = None;
            continue;
        }
        let underline = line.trim_end();
        let setext = !underline.is_empty()
            && (underline.chars().all(|c| c == '=') || underline.chars().all(|c| c == '-'));
        match previous {
            Some(text) if setext => {
                add(text);
                previous = None;
                continue;
            }
            _ => {}
        }
        explicit.extend(named_anchors(line));
        // A paragraph's line may become a setext heading; a list's, a table's or a quote's not.
        previous = (!trimmed.is_empty()
            && !trimmed.starts_with(['-', '*', '+', '|', '>'])
            && !trimmed.starts_with(|c: char| c.is_ascii_digit()))
        .then_some(line.trim());
    }
    found.extend(explicit);
    found
}

/// An ATX heading's text: `#` to `######`, a space, then the text, its closing `#`s dropped.
fn atx(line: &str) -> Option<&str> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    if indent > 3 {
        return None;
    }
    let rest = &line[indent..];
    let level = rest.chars().take_while(|&c| c == '#').count();
    if !(1..=6).contains(&level) {
        return None;
    }
    let text = &rest[level..];
    if !(text.is_empty() || text.starts_with([' ', '\t'])) {
        return None;
    }
    Some(text.trim().trim_end_matches('#').trim_end())
}

/// The ids and names of `<a>` tags in `line`.
fn named_anchors(line: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut rest = line;
    while let Some(at) = rest.find("<a ") {
        let tag = &rest[at..];
        let end = tag.find('>').unwrap_or(tag.len());
        for attribute in ["id=\"", "name=\""] {
            if let Some(start) = tag[..end].find(attribute) {
                let value = &tag[start + attribute.len()..end];
                if let Some(close) = value.find('"') {
                    found.push(value[..close].to_string());
                }
            }
        }
        rest = &tag[end..];
    }
    found
}

/// `%xx` escapes decoded, as a browser decodes a link's path. Each turn slices off a byte or an
/// escape, so it always ends.
fn decoded(path: &str) -> String {
    let hex = |b: u8| (b as char).to_digit(16);
    let mut out = Vec::with_capacity(path.len());
    let mut rest = path.as_bytes();
    while let Some((&first, tail)) = rest.split_first() {
        if let (b'%', [high, low, then @ ..]) = (first, tail)
            && let (Some(high), Some(low)) = (hex(*high), hex(*low))
        {
            out.push((high * 16 + low) as u8);
            rest = then;
        } else {
            out.push(first);
            rest = tail;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Whether `target` names a scheme, `https:` or `mailto:`, or a host, `//`: not followed.
fn external(target: &str) -> bool {
    if target.starts_with("//") {
        return true;
    }
    let scheme = target.split(['/', '#', '?']).next().unwrap_or("");
    scheme.contains(':')
}

/// `path` with its `.` and `..` taken out; `None` if it climbs out of the top.
fn normal(path: &Path) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    return None;
                }
            }
            Component::Normal(name) => out.push(name),
            Component::RootDir | Component::Prefix(_) => {}
        }
    }
    Some(out)
}

/// The faults in `files`, paths under `root`: each a link to nothing, or to an anchor its file
/// hasn't, as `file:line: what`.
pub fn check(root: &Path, files: &[PathBuf]) -> Result<Vec<String>, String> {
    let mut known: HashMap<PathBuf, BTreeSet<String>> = HashMap::new();
    let mut anchors_of = |path: &Path| -> Result<BTreeSet<String>, String> {
        if let Some(found) = known.get(path) {
            return Ok(found.clone());
        }
        let text = std::fs::read_to_string(root.join(path))
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let found = anchors(&text);
        known.insert(path.to_path_buf(), found.clone());
        Ok(found)
    };
    let mut faults = Vec::new();
    for file in files {
        let text = std::fs::read_to_string(root.join(file))
            .map_err(|e| format!("{}: {e}", file.display()))?;
        let dir = file.parent().unwrap_or(Path::new(""));
        for (line, target) in links(&text) {
            if target.is_empty() || external(&target) {
                continue;
            }
            let (path, anchor) = match target.split_once('#') {
                Some((path, anchor)) => (path, Some(anchor)),
                None => (target.as_str(), None),
            };
            let path = decoded(path.split('?').next().unwrap_or(""));
            let at = format!("{}:{line}", file.display());
            let joined = if path.is_empty() {
                file.clone()
            } else if let Some(top) = path.strip_prefix('/') {
                PathBuf::from(top)
            } else {
                dir.join(&path)
            };
            let Some(resolved) = normal(&joined) else {
                faults.push(format!("{at}: {target} climbs out of the repository"));
                continue;
            };
            let full = root.join(&resolved);
            if !full.exists() {
                faults.push(format!("{at}: {target}: no {}", resolved.display()));
                continue;
            }
            let markdown = resolved.extension().is_some_and(|e| e == "md");
            if let (Some(anchor), true, true) = (anchor, markdown, full.is_file()) {
                let wanted = decoded(anchor).to_lowercase();
                if !anchors_of(&resolved)?.contains(&wanted) {
                    faults.push(format!(
                        "{at}: {target}: no heading #{wanted} in {}",
                        resolved.display()
                    ));
                }
            }
        }
    }
    Ok(faults)
}

/// The faults in the workspace at `root`'s Markdown.
pub fn check_workspace(root: &Path) -> Result<Vec<String>, String> {
    check(root, &markdown_files(root)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_headings_anchor_is_githubs() {
        assert_eq!(
            slug("P4.12b: Baselines, budgets, the user's guide, and the close"),
            "p412b-baselines-budgets-the-users-guide-and-the-close"
        );
        assert_eq!(slug("`cargo xtask perf`"), "cargo-xtask-perf");
        assert_eq!(slug("1 < 2 > 0"), "1--2--0");
        assert_eq!(slug("P4.12a′: axe, and Firefox"), "p412a-axe-and-firefox");
        assert_eq!(slug("The **live** view’s rate"), "the-live-views-rate");
        assert_eq!(
            slug("See [ADR-0036](../adr/0036-x.md) here"),
            "see-adr-0036-here"
        );
        assert_eq!(
            slug("µm, nominal × 2 — snake_case"),
            "µm-nominal--2--snake_case"
        );
        assert_eq!(slug("A <kbd>Tab</kbd> key"), "a-tab-key");
    }

    #[test]
    fn anchors_are_the_headings_numbered_again_and_those_named() {
        let text = "# Top\n\n## Steps\n\ntext\n\n## Steps\n\nA setext one\n---\n\n\
                    - a list\n---\n\n| a |\n|---|\n\n```\n# not a heading\n```\n\
                    <a id=\"here\"></a> and <a name=\"there\">\n#nospace\n###### Six ###\n\
                    ~~~\n```\n# not one either\n~~~\n   ### Three in\n    # Four in, code\n";
        let found: Vec<_> = anchors(text).into_iter().collect();
        assert_eq!(
            found,
            [
                "a-setext-one",
                "here",
                "six",
                "steps",
                "steps-1",
                "there",
                "three-in",
                "top"
            ]
        );
    }

    #[test]
    fn links_are_read_but_not_from_code() {
        let text = "See [a](a.md) and ![p](p.png \"title\") and [b](<b c.md#x>)[t](t.md) and [s](<s>).\n\
                    `[not](code.md)` but [c](f(1).md#y)\n\
                    `a` [d](d.md) `b` and ``[not](two.md)`` [e](e.md)\n\
                    [odd](a`b.md)\n\
                    ``a ` [no](no.md) b`` [f](f.md)\n\
                    ```\n[not](fenced.md)\n```\n\
                    ~~~\n```\n[not](tilde.md)\n~~~\n\
                    [ref]: refs/r.md#z \"t\"\n   [r]: three.md\n    [four]: four.md\n\
                    [^1]: a footnote, not a link\n";
        let found: Vec<_> = links(text)
            .into_iter()
            .map(|(n, t)| format!("{n} {t}"))
            .collect();
        assert_eq!(
            found,
            [
                "1 a.md",
                "1 p.png",
                "1 b c.md#x",
                "1 t.md",
                "1 s",
                "2 f(1).md#y",
                "3 d.md",
                "3 e.md",
                "4 a`b.md",
                "5 f.md",
                "13 refs/r.md#z",
                "14 three.md"
            ]
        );
    }

    #[test]
    fn a_scheme_or_a_host_is_external() {
        assert!(external("https://example.org/a.md"));
        assert!(external("mailto:someone"));
        assert!(external("//host/a"));
        assert!(!external("a.md#b:c"));
        assert!(!external("../a.md"));
        assert_eq!(decoded("a%20b%2Fc%zz"), "a b/c%zz");
        assert_eq!(normal(Path::new("a/./b/../c")), Some(PathBuf::from("a/c")));
        assert_eq!(normal(Path::new("../a")), None);
    }

    #[test]
    fn faults_are_links_to_nothing_and_anchors_not_there() {
        let root = std::env::temp_dir().join(format!("xtask-links-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("docs/sub")).unwrap();
        std::fs::write(root.join("README.md"), "# Read me\n").unwrap();
        std::fs::write(root.join("docs/sub/b.md"), "# B\n## Part two\n").unwrap();
        std::fs::write(root.join("docs/p.png"), "").unwrap();
        std::fs::write(
            root.join("docs/a.md"),
            "# A\n[ok](sub/b.md#part-two) [dir](sub/) [up](../README.md#read-me) \
             [here](#a) [png](p.png) [web](https://x.org/none.md) [top](/docs/sub/b.md)\n\
             [gone](sub/c.md) [anchor](sub/b.md#part-three) [self](#nowhere)\n\
             [out](../../x.md) [png anchor](p.png#nothing) [spaces](sub%2Fb.md#PART-TWO)\n",
        )
        .unwrap();
        let files = [PathBuf::from("docs/a.md"), PathBuf::from("README.md")];
        let faults = check(&root, &files).unwrap();
        assert_eq!(
            faults,
            [
                "docs/a.md:3: sub/c.md: no docs/sub/c.md",
                "docs/a.md:3: sub/b.md#part-three: no heading #part-three in docs/sub/b.md",
                "docs/a.md:3: #nowhere: no heading #nowhere in docs/a.md",
                "docs/a.md:4: ../../x.md climbs out of the repository",
            ]
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_files_are_those_git_knows_of_added_or_not_but_not_ignored() {
        let root = std::env::temp_dir().join(format!("xtask-links-git-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("docs/deep")).unwrap();
        let git = |args: &[&str]| {
            let done = Command::new("git")
                .args(args)
                .current_dir(&root)
                .output()
                .unwrap();
            assert!(
                done.status.success(),
                "{}",
                String::from_utf8_lossy(&done.stderr)
            );
        };
        git(&["init", "-q"]);
        for (name, text) in [
            (
                "README.md",
                "# A\n\nSee [B](docs/added.md#b) and [X](docs/nothing.md).\n",
            ),
            ("docs/added.md", "# B\n"),
            ("docs/gone.md", "# C\n"),
            ("docs/deep/new.md", "# D\n"),
            ("docs/ignored.md", "# E\n"),
            ("docs/not.txt", "F\n"),
            (".gitignore", "docs/ignored.md\n"),
        ] {
            std::fs::write(root.join(name), text).unwrap();
        }
        git(&["add", "README.md", "docs/added.md", "docs/gone.md"]);
        std::fs::remove_file(root.join("docs/gone.md")).unwrap();
        let found = markdown_files(&root).unwrap();
        assert_eq!(
            found,
            ["README.md", "docs/added.md", "docs/deep/new.md"].map(PathBuf::from)
        );
        assert_eq!(
            check_workspace(&root).unwrap(),
            ["README.md:3: docs/nothing.md: no docs/nothing.md"]
        );
        // Outside a repository, said so.
        let outside = root.join("docs/deep");
        std::fs::remove_dir_all(root.join(".git")).unwrap();
        assert!(
            markdown_files(&outside)
                .unwrap_err()
                .starts_with("git ls-files: ")
        );
        std::fs::remove_dir_all(&root).unwrap();
    }
}
