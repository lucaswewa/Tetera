//! Markdown's subset that reports are written in (P4.10d, ADR-0044), made into HTML. The
//! extensions' sections and a report's text blocks are read by it alike.
//!
//! - **Headings,** `#` to `######` and a space, `shift` levels lower, at most `<h6>`; `#`s
//!   closing the line left out.
//! - **Paragraphs:** lines one after another, joined by a space; a blank line ends one.
//! - **Emphasis,** `*a*` or `_a_`, and strong, `**a**` or `__a__`, each opened before a
//!   character that isn't a space and closed after one; `_` only at a word's edges, so that a
//!   name like `cell_area` stays as it is.
//! - **Lists** of items beginning `-`, `*` or `+` and a space, or a number, `.` or `)` and a
//!   space, numbered from the first; one level, an item's indented lines joined to it.
//! - **Tables:** a row of cells between `|`s, a line of dashes under it, a `:` at a side
//!   aligning its column, and the rows under it; a row's cells past the header's left out, those
//!   it lacks empty, and `\|` a `|` in a cell.
//! - **Everything else is text,** escaped: links, pictures and code stay as they were written,
//!   so that what is made holds no address outside itself.

use std::fmt::Write;

/// `text` escaped for HTML, in text and in an attribute's quotes.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

/// A list's items as they are read: whether it is numbered, from what, and each item's text.
struct List {
    numbered: bool,
    from: u64,
    items: Vec<String>,
}

/// `markdown` made into HTML, its headings `shift` levels lower: a block a line.
pub fn to_html(markdown: &str, shift: u8) -> String {
    let lines: Vec<&str> = markdown.lines().collect();
    let mut out = String::new();
    let mut paragraph: Vec<&str> = Vec::new();
    let mut list: Option<List> = None;
    let mut at = 0;
    while at < lines.len() {
        let line = lines[at];
        if line.trim().is_empty() {
            end_paragraph(&mut out, &mut paragraph);
            end_list(&mut out, &mut list);
            at += 1;
            continue;
        }
        if let Some((level, text)) = heading(line) {
            end_paragraph(&mut out, &mut paragraph);
            end_list(&mut out, &mut list);
            let level = (level + usize::from(shift)).min(6);
            let _ = writeln!(out, "<h{level}>{}</h{level}>", inline(text));
            at += 1;
            continue;
        }
        if let Some((table, next)) = table(&lines, at) {
            end_paragraph(&mut out, &mut paragraph);
            end_list(&mut out, &mut list);
            out.push_str(&table);
            at = next;
            continue;
        }
        if let Some((numbered, from, text)) = item(line) {
            end_paragraph(&mut out, &mut paragraph);
            if list.as_ref().is_some_and(|open| open.numbered != numbered) {
                end_list(&mut out, &mut list);
            }
            list.get_or_insert(List {
                numbered,
                from,
                items: Vec::new(),
            })
            .items
            .push(text.to_owned());
            at += 1;
            continue;
        }
        if let Some(open) = list.as_mut().filter(|_| line.starts_with([' ', '\t'])) {
            if let Some(last) = open.items.last_mut() {
                last.push(' ');
                last.push_str(line.trim());
            }
            at += 1;
            continue;
        }
        end_list(&mut out, &mut list);
        paragraph.push(line.trim());
        at += 1;
    }
    end_paragraph(&mut out, &mut paragraph);
    end_list(&mut out, &mut list);
    out
}

fn end_paragraph(out: &mut String, paragraph: &mut Vec<&str>) {
    if !paragraph.is_empty() {
        let _ = writeln!(out, "<p>{}</p>", inline(&paragraph.join(" ")));
        paragraph.clear();
    }
}

fn end_list(out: &mut String, list: &mut Option<List>) {
    let Some(List {
        numbered,
        from,
        items,
    }) = list.take()
    else {
        return;
    };
    let tag = if numbered { "ol" } else { "ul" };
    match from {
        1 => {
            let _ = writeln!(out, "<{tag}>");
        }
        from => {
            let _ = writeln!(out, "<{tag} start=\"{from}\">");
        }
    }
    for text in items {
        let _ = writeln!(out, "<li>{}</li>", inline(&text));
    }
    let _ = writeln!(out, "</{tag}>");
}

/// `line` as a heading: its level and its text.
fn heading(line: &str) -> Option<(usize, &str)> {
    let line = line.trim();
    let level = line.chars().take_while(|&c| c == '#').count();
    let rest = &line[level..];
    if !(1..=6).contains(&level) || !(rest.is_empty() || rest.starts_with([' ', '\t'])) {
        return None;
    }
    // `## A heading ##`: the closing marks, after a space, aren't its text.
    let text = rest.trim();
    let text = match text.trim_end_matches('#') {
        kept if kept.is_empty() || kept.ends_with([' ', '\t']) => kept.trim_end(),
        _ => text,
    };
    Some((level, text))
}

/// `line` as a list's item: whether it is numbered, its number, and its text.
fn item(line: &str) -> Option<(bool, u64, &str)> {
    let line = line.trim_start();
    if let Some(text) = ["- ", "* ", "+ "].iter().find_map(|m| line.strip_prefix(m)) {
        return Some((false, 1, text.trim()));
    }
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    if !(1..=9).contains(&digits) {
        return None;
    }
    let text = line[digits..]
        .strip_prefix(". ")
        .or_else(|| line[digits..].strip_prefix(") "))?;
    Some((true, line[..digits].parse().ok()?, text.trim()))
}

/// How a table's column is aligned.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Align {
    Left,
    Middle,
    Right,
    None,
}

/// A table's row's cells, its outer `|`s left out, `\|` a `|`.
fn cells(line: &str) -> Vec<String> {
    let line = line.trim();
    let line = line.strip_prefix('|').unwrap_or(line);
    let line = match line.strip_suffix('|') {
        Some(kept) if !kept.ends_with('\\') => kept,
        _ => line,
    };
    let mut cells = Vec::new();
    let mut cell = String::new();
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' if chars.peek() == Some(&'|') => {
                cell.push('|');
                chars.next();
            }
            '|' => cells.push(std::mem::take(&mut cell)),
            c => cell.push(c),
        }
    }
    cells.push(cell);
    cells.iter().map(|cell| cell.trim().to_owned()).collect()
}

/// `line` as the line of dashes under a table's header: each column's alignment.
fn dashes(line: &str) -> Option<Vec<Align>> {
    if !line.contains('-') {
        return None;
    }
    cells(line)
        .iter()
        .map(|cell| {
            let left = cell.starts_with(':');
            let right = cell.ends_with(':');
            let inner = cell.trim_start_matches(':').trim_end_matches(':');
            (!inner.is_empty() && inner.chars().all(|c| c == '-')).then_some(match (left, right) {
                (true, true) => Align::Middle,
                (true, false) => Align::Left,
                (false, true) => Align::Right,
                (false, false) => Align::None,
            })
        })
        .collect()
}

/// The table that begins at line `at`, if one does: as HTML, and the line after it.
fn table(lines: &[&str], at: usize) -> Option<(String, usize)> {
    let header = lines[at];
    if !header.contains('|') {
        return None;
    }
    let names = cells(header);
    let aligns = dashes(lines.get(at + 1)?)?;
    if aligns.len() != names.len() {
        return None;
    }
    let class = |align: Align| match align {
        Align::Left => " class=\"l\"",
        Align::Middle => " class=\"c\"",
        Align::Right => " class=\"r\"",
        Align::None => "",
    };
    let mut out = String::from("<table>\n<thead>\n<tr>");
    for (name, &align) in names.iter().zip(&aligns) {
        let _ = write!(out, "<th{}>{}</th>", class(align), inline(name));
    }
    out.push_str("</tr>\n</thead>\n<tbody>\n");
    let mut next = at + 2;
    while let Some(line) = lines
        .get(next)
        .filter(|l| l.contains('|') && !l.trim().is_empty())
    {
        let row = cells(line);
        out.push_str("<tr>");
        for (k, &align) in aligns.iter().enumerate() {
            let cell = row.get(k).map_or(String::new(), |cell| inline(cell));
            let _ = write!(out, "<td{}>{cell}</td>", class(align));
        }
        out.push_str("</tr>\n");
        next += 1;
    }
    out.push_str("</tbody>\n</table>\n");
    Some((out, next))
}

/// A line's text, escaped, its emphasis made into HTML.
fn inline(text: &str) -> String {
    let text = escape(text);
    let text = pairs(&text, "**", "strong");
    let text = pairs(&text, "__", "strong");
    let text = pairs(&text, "*", "em");
    pairs(&text, "_", "em")
}

/// Whether `text` holds as many of each tag's ends as its beginnings, so that what it is put
/// in doesn't cross them.
fn balanced(text: &str) -> bool {
    ["strong", "em"].iter().all(|tag| {
        text.matches(&format!("<{tag}>")).count() == text.matches(&format!("</{tag}>")).count()
    })
}

/// Each `mark` … `mark` in `text` made into `<tag>` … `</tag>`.
fn pairs(text: &str, mark: &str, tag: &str) -> String {
    // `_` only at a word's edges.
    let word = mark.starts_with('_');
    let first = mark.chars().next().unwrap_or('*');
    let opens = |text: &str, at: usize| {
        let after = text[at + mark.len()..].chars().next();
        let before = text[..at].chars().next_back();
        after.is_some_and(|c| !c.is_whitespace() && c != first)
            && !(word && before.is_some_and(char::is_alphanumeric))
    };
    let closes = |inside: &str, at: usize| {
        let before = inside[..at].chars().next_back();
        let after = inside[at + mark.len()..].chars().next();
        before.is_some_and(|c| !c.is_whitespace())
            && !(word && after.is_some_and(char::is_alphanumeric))
            && balanced(&inside[..at])
    };
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    'open: while let Some((open, _)) = rest.match_indices(mark).find(|&(at, _)| opens(rest, at)) {
        let inside = &rest[open + mark.len()..];
        if let Some((close, _)) = inside
            .match_indices(mark)
            .find(|&(at, _)| closes(inside, at))
        {
            out.push_str(&rest[..open]);
            let _ = write!(out, "<{tag}>{}</{tag}>", &inside[..close]);
            rest = &inside[close + mark.len()..];
            continue 'open;
        }
        // Never closed: the mark is its text.
        out.push_str(&rest[..open + mark.len()]);
        rest = inside;
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests;
