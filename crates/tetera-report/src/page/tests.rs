//! P4.10d: a report's page: its blocks, its text escaped, its styles for paper and print, and
//! nothing in it from outside itself.

use super::*;

fn names(names: &[&str]) -> Vec<String> {
    names.iter().map(|&n| n.to_owned()).collect()
}

fn rows(rows: &[&[&str]]) -> Vec<Vec<String>> {
    rows.iter().map(|row| names(row)).collect()
}

#[test]
fn a_page_is_one_document_its_title_and_styles_in_it() {
    let html = Page::new("Kidney <cortex>").finish();
    assert!(
        html.starts_with("<!doctype html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">")
    );
    assert!(html.contains("<title>Kidney &lt;cortex&gt;</title>"));
    assert!(html.contains("<style>\n:root { color-scheme: light; }"));
    assert!(html.ends_with("<body>\n<main>\n</main>\n</body>\n</html>\n"));
    // The title is its browser's alone until a heading says it.
    assert!(!html.contains("<h1>"));
}

#[test]
fn it_is_printed_on_a4_its_figures_and_rows_whole_its_headers_on_each_page() {
    let html = Page::new("p").finish();
    for rule in [
        "@page { size: A4; margin: 18mm 16mm; }",
        "figure, img, svg, tr { break-inside: avoid; }",
        "h1, h2, h3, h4, h5, h6, caption { break-after: avoid; }",
        "thead { display: table-header-group; }",
    ] {
        assert!(html.contains(rule), "{rule}");
    }
    assert!(html.find("@media print").unwrap() < html.find("break-inside").unwrap());
}

#[test]
fn headings_are_of_levels_one_to_six_their_text_escaped() {
    let mut page = Page::new("p");
    page.heading("Found & kept", 1);
    page.heading("Two", 2);
    page.heading("Nought", 0);
    page.heading("Nine", 9);
    let html = page.finish();
    assert!(html.contains(
        "<main>\n<h1>Found &amp; kept</h1>\n<h2>Two</h2>\n<h1>Nought</h1>\n<h6>Nine</h6>\n</main>"
    ));
}

#[test]
fn text_is_markdowns_subset_its_headings_shifted() {
    let mut page = Page::new("p");
    page.markdown("# Under the title\n\n*12* nuclei.", 1);
    assert!(
        page.finish()
            .contains("<main>\n<h2>Under the title</h2>\n<p><em>12</em> nuclei.</p>\n</main>")
    );
}

#[test]
fn a_table_has_its_caption_its_header_and_its_rows_numbers_to_the_right() {
    let mut page = Page::new("p");
    page.table(
        "nuclei <found>",
        &names(&["label", "area", "class", "empty"]),
        &rows(&[
            &["1", "12.5", "<b>", ""],
            &["2", "", "round", ""],
            &["3", "-1e3", "", ""],
            &["4", "NaN"],
        ]),
    );
    let html = page.finish();
    assert!(html.contains(
        "<table>\n<caption>nuclei &lt;found&gt;</caption>\n<thead>\n<tr>\
         <th class=\"n\">label</th><th>area</th><th>class</th><th>empty</th></tr>\n</thead>\n<tbody>\n\
         <tr><td class=\"n\">1</td><td>12.5</td><td>&lt;b&gt;</td><td></td></tr>\n\
         <tr><td class=\"n\">2</td><td></td><td>round</td><td></td></tr>\n\
         <tr><td class=\"n\">3</td><td>-1e3</td><td></td><td></td></tr>\n\
         <tr><td class=\"n\">4</td><td>NaN</td><td></td><td></td></tr>\n\
         </tbody>\n</table>\n"
    ), "{html}");
    // A column of numbers and empty cells is one of numbers.
    let mut page = Page::new("p");
    page.table("t", &names(&["x"]), &rows(&[&["1.5"], &[""], &["-2"]]));
    assert!(page.finish().contains("<th class=\"n\">x</th>"));
}

#[test]
fn a_long_table_shows_its_first_thousand_rows_and_says_so() {
    let many: Vec<Vec<String>> = (0..12_345).map(|k| vec![k.to_string()]).collect();
    let mut page = Page::new("p");
    page.table("nuclei", &names(&["label"]), &many);
    let html = page.finish();
    assert!(html.contains("<caption>nuclei: its first 1,000 rows of 12,345</caption>"));
    assert_eq!(html.matches("<tr>").count(), 1 + MOST_ROWS);
    assert!(html.contains("<td class=\"n\">999</td>"));
    assert!(!html.contains("<td class=\"n\">1000</td>"));
    // A thousand exactly, all of them.
    let mut page = Page::new("p");
    page.table("nuclei", &names(&["label"]), &many[..MOST_ROWS]);
    let html = page.finish();
    assert!(html.contains("<caption>nuclei</caption>"));
    assert_eq!(html.matches("<tr>").count(), 1 + MOST_ROWS);
}

#[test]
fn thousands_are_grouped() {
    for (n, said) in [
        (0, "0"),
        (999, "999"),
        (1000, "1,000"),
        (12_345, "12,345"),
        (1_234_567, "1,234,567"),
    ] {
        assert_eq!(grouped(n), said);
    }
}

#[test]
fn a_page_of_every_block_holds_no_address_outside_itself() {
    let mut page = Page::new("<link href=\"http://example.org/a.css\">");
    page.heading("<script src=\"http://example.org/a.js\"></script>", 2);
    page.markdown(
        "[a](http://example.org) ![b](http://example.org/b.png) <img src=\"http://example.org/c\"> \
         <style>@import url(http://example.org/d.css)</style>",
        1,
    );
    page.table(
        "<iframe src=\"http://example.org\">",
        &names(&["<a href=\"http://example.org\">"]),
        &rows(&[&["<object data=\"http://example.org\">"]]),
    );
    let html = page.finish();
    assert_eq!(outside(&html), Vec::<String>::new(), "{html}");
}

#[test]
fn what_would_load_from_outside_is_found() {
    // The finder itself, or a page that loads something would pass unseen.
    let found = |html: &str| outside(html).len();
    assert_eq!(
        found("<img src=\"data:image/jpeg;base64,AAAA\"> <a href=\"#top\">"),
        0
    );
    assert_eq!(found("<img src=\"http://example.org/a.png\">"), 1);
    assert_eq!(found("<img src='/api/v1/a.png'>"), 1);
    assert_eq!(found("<a HREF=\"https://example.org\">"), 1);
    assert_eq!(found("<div style=\"background: url(x.png)\">"), 1);
    assert_eq!(found("<script>1</script>"), 1);
    assert_eq!(found("<link rel=\"stylesheet\">"), 1);
    assert_eq!(found("<style>@import 'x.css';</style>"), 1);
    // A style's own picture is inside it.
    assert_eq!(
        found("<div style=\"background: url(data:image/png;base64,AA)\">"),
        0
    );
    // What is found is said as it is written: the tag, or a style block's start.
    assert_eq!(
        outside("<p>a</p><img src=\"x.png\"><style>@import 'x.css';</style>"),
        ["<img src=\"x.png\">", "<style>@import 'x.css';"]
    );
}
