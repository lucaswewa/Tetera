//! P4.10d: Markdown's subset, case by case: what each is made into, and what stays text.

use super::*;

/// `markdown` made into HTML, unshifted.
fn md(markdown: &str) -> String {
    to_html(markdown, 0)
}

#[test]
fn headings_are_one_to_six_marks_and_a_space_shifted_as_asked_and_their_closing_marks_left_out() {
    let cases = [
        ("# One", "<h1>One</h1>\n"),
        ("###### Six", "<h6>Six</h6>\n"),
        ("####### Seven", "<p>####### Seven</p>\n"),
        ("#Tight", "<p>#Tight</p>\n"),
        ("## Two ##", "<h2>Two</h2>\n"),
        ("## C#", "<h2>C#</h2>\n"),
        ("  ### Indented", "<h3>Indented</h3>\n"),
        ("#", "<h1></h1>\n"),
    ];
    for (given, made) in cases {
        assert_eq!(md(given), made, "{given:?}");
    }
    assert_eq!(
        to_html("# One\n##### Five", 1),
        "<h2>One</h2>\n<h6>Five</h6>\n"
    );
    assert_eq!(to_html("###### Six", 2), "<h6>Six</h6>\n");
}

#[test]
fn paragraphs_are_lines_joined_until_a_blank_line_or_a_heading() {
    assert_eq!(md("one\ntwo\n\nthree"), "<p>one two</p>\n<p>three</p>\n");
    assert_eq!(md("  padded  \n\n\n"), "<p>padded</p>\n");
    assert_eq!(md("text\n# Then"), "<p>text</p>\n<h1>Then</h1>\n");
    // Windows' line ends, as an extension on Windows might write them.
    assert_eq!(
        md("one\r\ntwo\r\n\r\nthree\r\n"),
        "<p>one two</p>\n<p>three</p>\n"
    );
    assert_eq!(md(""), "");
    assert_eq!(md("\n \n\t\n"), "");
}

#[test]
fn emphasis_and_strong_are_marked_either_way_and_nest() {
    let cases = [
        ("*a*", "<em>a</em>"),
        ("_a_", "<em>a</em>"),
        ("**a**", "<strong>a</strong>"),
        ("__a__", "<strong>a</strong>"),
        (
            "**12** nuclei, *in focus*",
            "<strong>12</strong> nuclei, <em>in focus</em>",
        ),
        ("*a **b** c*", "<em>a <strong>b</strong> c</em>"),
        ("**a *b* c**", "<strong>a <em>b</em> c</strong>"),
        ("x*y*z", "x<em>y</em>z"),
        ("(_a_)", "(<em>a</em>)"),
    ];
    for (given, made) in cases {
        assert_eq!(md(given), format!("<p>{made}</p>\n"), "{given:?}");
    }
}

#[test]
fn marks_that_open_or_close_nothing_are_text() {
    let cases = [
        // `_` inside a word: a name.
        ("cell_area and nucleus_count", "cell_area and nucleus_count"),
        ("__init__", "<strong>init</strong>"),
        ("snake_case_name", "snake_case_name"),
        // Spaces where a mark would open or close.
        ("2 * 3 * 4", "2 * 3 * 4"),
        ("a * b", "a * b"),
        ("*a *", "*a *"),
        ("a ** b", "a ** b"),
        // Never closed.
        ("*a", "*a"),
        ("**a", "**a"),
        ("**a* b", "*<em>a</em> b"),
        ("**", "**"),
        ("_", "_"),
        // Nothing between.
        ("****", "****"),
        // A mark that would close across a strong is text: the tags never cross.
        ("*a **b* c**", "*a <strong>b* c</strong>"),
    ];
    for (given, made) in cases {
        assert_eq!(md(given), format!("<p>{made}</p>\n"), "{given:?}");
    }
}

#[test]
fn lists_are_bulleted_or_numbered_from_their_first_their_indented_lines_joined() {
    assert_eq!(
        md("- a\n* b\n+ c"),
        "<ul>\n<li>a</li>\n<li>b</li>\n<li>c</li>\n</ul>\n"
    );
    assert_eq!(md("1. a\n2. b"), "<ol>\n<li>a</li>\n<li>b</li>\n</ol>\n");
    assert_eq!(
        md("3) a\n4) b"),
        "<ol start=\"3\">\n<li>a</li>\n<li>b</li>\n</ol>\n"
    );
    assert_eq!(
        md("- a\n  more\n\tand more\n- b"),
        "<ul>\n<li>a more and more</li>\n<li>b</li>\n</ul>\n"
    );
    // A bulleted list, then a numbered one: two lists.
    assert_eq!(
        md("- a\n1. b"),
        "<ul>\n<li>a</li>\n</ul>\n<ol>\n<li>b</li>\n</ol>\n"
    );
    // A paragraph before, and a line not indented after, end it.
    assert_eq!(
        md("Found:\n- a\nafter"),
        "<p>Found:</p>\n<ul>\n<li>a</li>\n</ul>\n<p>after</p>\n"
    );
    assert_eq!(
        md("- **a** b"),
        "<ul>\n<li><strong>a</strong> b</li>\n</ul>\n"
    );
    // Not items: no space, or a number too long to be one.
    assert_eq!(md("-a"), "<p>-a</p>\n");
    assert_eq!(md("1.5 µm"), "<p>1.5 µm</p>\n");
    assert_eq!(md("1234567890. a"), "<p>1234567890. a</p>\n");
}

#[test]
fn tables_are_a_header_its_dashes_and_rows_aligned_as_the_dashes_say() {
    let table = "| Name | Area, µm² | Kept |\n|:---|---:|:-:|\n| *a* | 12.5 | yes |\n| b | 3 |";
    assert_eq!(
        md(table),
        "<table>\n<thead>\n<tr><th class=\"l\">Name</th><th class=\"r\">Area, µm²</th>\
         <th class=\"c\">Kept</th></tr>\n</thead>\n<tbody>\n\
         <tr><td class=\"l\"><em>a</em></td><td class=\"r\">12.5</td><td class=\"c\">yes</td></tr>\n\
         <tr><td class=\"l\">b</td><td class=\"r\">3</td><td class=\"c\"></td></tr>\n\
         </tbody>\n</table>\n"
    );
    // Without the outer bars; a row's extra cells left out; `\|` a bar in a cell.
    assert_eq!(
        md("a | b\n--- | ---\n1 | 2 | 3\nx \\| y | z\n\nafter"),
        "<table>\n<thead>\n<tr><th>a</th><th>b</th></tr>\n</thead>\n<tbody>\n\
         <tr><td>1</td><td>2</td></tr>\n<tr><td>x | y</td><td>z</td></tr>\n\
         </tbody>\n</table>\n<p>after</p>\n"
    );
    // A row's last cell ending in `\|` keeps its bar; a `\` before anything else is itself.
    assert_eq!(
        md("|a|b|\n|-|-|\n|C:\\data|x \\|\n"),
        "<table>\n<thead>\n<tr><th>a</th><th>b</th></tr>\n</thead>\n<tbody>\n\
         <tr><td>C:\\data</td><td>x |</td></tr>\n</tbody>\n</table>\n"
    );
    // A table ends where a line without a bar begins.
    assert_eq!(
        md("|a|\n|-|\n|1|\nafter"),
        "<table>\n<thead>\n<tr><th>a</th></tr>\n</thead>\n<tbody>\n<tr><td>1</td></tr>\n\
         </tbody>\n</table>\n<p>after</p>\n"
    );
}

#[test]
fn what_only_looks_like_a_table_is_text() {
    // No line of dashes, dashes that don't match the header, or nothing but bars.
    assert_eq!(md("a | b\nc | d"), "<p>a | b c | d</p>\n");
    assert_eq!(md("| a | b |\n| --- |"), "<p>| a | b | | --- |</p>\n");
    assert_eq!(md("| a |\n| :: |"), "<p>| a | | :: |</p>\n");
    assert_eq!(md("| a |\n| -x- |"), "<p>| a | | -x- |</p>\n");
    assert_eq!(md("| a |"), "<p>| a |</p>\n");
}

#[test]
fn text_is_escaped_and_links_pictures_and_code_stay_as_written() {
    let cases = [
        (
            "<script>alert(1)</script>",
            "&lt;script&gt;alert(1)&lt;/script&gt;",
        ),
        ("a & b \"c\" 'd'", "a &amp; b &quot;c&quot; &#39;d&#39;"),
        (
            "[the paper](https://example.org)",
            "[the paper](https://example.org)",
        ),
        (
            "![a cell](http://example.org/a.png)",
            "![a cell](http://example.org/a.png)",
        ),
        ("`code` and <img src=x>", "`code` and &lt;img src=x&gt;"),
        ("*<b>*", "<em>&lt;b&gt;</em>"),
    ];
    for (given, made) in cases {
        assert_eq!(md(given), format!("<p>{made}</p>\n"), "{given:?}");
    }
    assert_eq!(md("# <i>"), "<h1>&lt;i&gt;</h1>\n");
    assert_eq!(md("- <i>"), "<ul>\n<li>&lt;i&gt;</li>\n</ul>\n");
    assert_eq!(
        md("|<i>|\n|-|\n|<b>|"),
        "<table>\n<thead>\n<tr><th>&lt;i&gt;</th></tr>\n</thead>\n<tbody>\n\
         <tr><td>&lt;b&gt;</td></tr>\n</tbody>\n</table>\n"
    );
}

#[test]
fn an_extensions_section_is_made_whole() {
    let section = "# The overview\n\n2000 × 1500 pixels of 0.5 µm. Tissue is 41.5 % of it,\n\
                   in 3 regions.\n\nThe focus map is **a plane** through 12 of 16 points.\n";
    assert_eq!(
        to_html(section, 1),
        "<h2>The overview</h2>\n<p>2000 × 1500 pixels of 0.5 µm. Tissue is 41.5 % of it, in 3 \
         regions.</p>\n<p>The focus map is <strong>a plane</strong> through 12 of 16 points.</p>\n"
    );
}
