//! P4.10d: a report's blocks made into its page from a dataset's artifacts, and the route that
//! serves a report's page, sandboxed: a page kept as it was, an extension's Markdown made into
//! one, and what isn't a report not found.

use super::*;
use crate::datasets::tests::{bench, keep, rgb};
use crate::tests::Scratch;
use serde_json::{Value, json};
use tetera_compute::Compute;
use tetera_pipeline::Registry;
use tetera_report::page::outside;

/// What a test's frames are developed with, as the server's are, without a calibration.
pub(super) struct Lab {
    registry: Registry,
    compute: Compute,
}

impl Lab {
    pub(super) fn new() -> Self {
        Self {
            registry: Registry::stock(),
            compute: Compute::cpu_only().unwrap(),
        }
    }

    /// A darkroom for `store`'s frames.
    pub(super) fn rig<'a>(&'a self, store: &'a Store) -> Darkroom<'a> {
        Darkroom {
            store,
            calibrations: None,
            registry: &self.registry,
            compute: &self.compute,
        }
    }
}

/// A table of three rows.
pub(super) fn table() -> Value {
    json!({
        "kind": "table",
        "columns": [
            { "name": "label", "type": "integer" },
            { "name": "area", "type": "number", "unit": "µm²" },
            { "name": "class", "type": "text" },
        ],
        "rows": [[1, 12.5, "round <b>"], [2, null, "long"], [3, 3, ""]],
    })
}

pub(super) fn blocks(blocks: Value) -> Vec<Block> {
    serde_json::from_value(blocks).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_report_is_its_title_and_its_blocks_a_table_from_the_dataset() {
    let scratch = Scratch::new();
    let (_client, store, _) = bench(&scratch).await;
    let dataset = rgb(&store);
    let nuclei = keep(&store, &dataset, "nuclei", table(), vec![]).id;
    let lab = Lab::new();
    let made = render(
        lab.rig(&store),
        &dataset,
        "Kidney & cortex",
        &blocks(json!([
            { "kind": "heading", "text": "Found <here>" },
            { "kind": "heading", "text": "Deeper", "level": 4 },
            { "kind": "text", "markdown": "# Counted\n\n**3** nuclei, *one* round." },
            { "kind": "table", "artifact": nuclei },
            { "kind": "table", "artifact": nuclei, "caption": "Again" },
        ])),
        &mut |_, _| Ok(()),
    )
    .unwrap();
    assert!(
        made.html.contains(
            "<main>\n<h1>Kidney &amp; cortex</h1>\n<h2>Found &lt;here&gt;</h2>\n<h4>Deeper</h4>\n\
             <h2>Counted</h2>\n<p><strong>3</strong> nuclei, <em>one</em> round.</p>\n\
             <table>\n<caption>nuclei</caption>\n"
        ),
        "{}",
        made.html
    );
    assert!(made.html.contains("<title>Kidney &amp; cortex</title>"));
    assert!(
        made.html
            .contains("<tr><th class=\"n\">label</th><th class=\"n\">area</th><th>class</th></tr>")
    );
    assert!(made.html.contains(
        "<tr><td class=\"n\">1</td><td class=\"n\">12.5</td><td>round &lt;b&gt;</td></tr>\n\
         <tr><td class=\"n\">2</td><td class=\"n\"></td><td>long</td></tr>"
    ));
    assert!(made.html.contains("<caption>Again</caption>"));
    // The table shown twice is shown once in what it shows.
    assert_eq!(made.shows, vec![nuclei]);
    assert_eq!(outside(&made.html), Vec::<String>::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn what_a_report_cant_show_is_refused() {
    let scratch = Scratch::new();
    let (_client, store, _) = bench(&scratch).await;
    let dataset = rgb(&store);
    let other = rgb(&store);
    let theirs = keep(&store, &other, "theirs", table(), vec![]).id;
    let text = json!({ "kind": "report", "markdown": "# Cells\n" });
    let words = keep(&store, &dataset, "words", text, vec![]).id;
    let lab = Lab::new();
    let refused = |blocks: Value| {
        render(
            lab.rig(&store),
            &dataset,
            "t",
            &super::tests::blocks(blocks),
            &mut |_, _| Ok(()),
        )
        .unwrap_err()
        .to_string()
    };
    for level in [0, 1, 7] {
        let why = refused(json!([{ "kind": "heading", "text": "h", "level": level }]));
        assert!(
            why.contains(&format!("a heading of level {level}: 2 to 6")),
            "{why}"
        );
    }
    let why = refused(json!([{ "kind": "table", "artifact": theirs }]));
    assert!(
        why.contains(&format!("is dataset {other}'s, not {dataset}'s")),
        "{why}"
    );
    let why = refused(json!([{ "kind": "table", "artifact": words }]));
    assert!(why.contains("is a report, not a table"), "{why}");
    let why = refused(json!([{ "kind": "table", "artifact": "none" }]));
    assert!(why.contains("none"), "{why}");
    // A block that isn't one, or one with what it doesn't have, isn't read.
    let read = |block: Value| serde_json::from_value::<Block>(block).is_err();
    assert!(read(json!({ "kind": "chart" })));
    assert!(read(
        json!({ "kind": "text", "markdown": "a", "html": "<b>" })
    ));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_reports_page_is_served_sandboxed_as_it_was_kept() {
    let scratch = Scratch::new();
    let (client, store, _) = bench(&scratch).await;
    let dataset = rgb(&store);
    let nuclei = keep(&store, &dataset, "nuclei", table(), vec![]).id;
    let lab = Lab::new();
    let made = render(
        lab.rig(&store),
        &dataset,
        "Kidney",
        &blocks(json!([{ "kind": "table", "artifact": nuclei }])),
        &mut |_, _| Ok(()),
    )
    .unwrap();
    let page = json!({ "kind": "page", "html": made.html, "shows": made.shows });
    let kept = keep(&store, &dataset, "Kidney", page, vec![]);
    assert_eq!(kept.kind, tetera_store::artifact::kinds::Kind::Report);
    assert_eq!(kept.about, json!({ "shows": [nuclei] }));
    let file = kept.files.iter().find(|f| f.kind == "report").unwrap();
    assert!(
        file.path.ends_with(&format!("/{}/report.html", kept.id)),
        "{}",
        file.path
    );

    let answer = client.get(&REPORT.replace("{id}", &kept.id)).await;
    assert_eq!(answer.status, 200);
    assert_eq!(
        answer.header("content-type"),
        Some("text/html; charset=utf-8")
    );
    assert_eq!(answer.header("content-security-policy"), Some(POLICY));
    assert_eq!(answer.header("x-content-type-options"), Some("nosniff"));
    // Shown, not downloaded.
    assert_eq!(answer.header("content-disposition"), None);
    assert_eq!(String::from_utf8(answer.body.to_vec()).unwrap(), made.html);
    // Downloaded from the dataset's files, as HTML.
    let path = crate::media::FILES
        .replace("{id}", &dataset)
        .replace("{*path}", &file.path);
    let answer = client.get(&path).await;
    assert_eq!(answer.status, 200);
    assert_eq!(
        answer.header("content-type"),
        Some("text/html; charset=utf-8")
    );
    assert_eq!(
        answer.header("content-disposition"),
        Some("attachment; filename=\"report.html\"")
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn an_extensions_markdown_is_made_into_a_page_and_what_isnt_a_report_isnt_found() {
    let scratch = Scratch::new();
    let (client, store, _) = bench(&scratch).await;
    let dataset = rgb(&store);
    let nuclei = keep(&store, &dataset, "nuclei", table(), vec![]).id;
    let section = json!({
        "kind": "report",
        "markdown": "# Found\n\n**3** nuclei <script>alert(1)</script>\n\n- round\n- long\n",
        "shows": [nuclei],
    });
    let summary = keep(&store, &dataset, "summary <of it>", section, vec![]).id;
    let answer = client.get(&REPORT.replace("{id}", &summary)).await;
    assert_eq!(answer.status, 200);
    assert_eq!(answer.header("content-security-policy"), Some(POLICY));
    let html = String::from_utf8(answer.body.to_vec()).unwrap();
    assert!(
        html.contains("<title>summary &lt;of it&gt;</title>"),
        "{html}"
    );
    assert!(html.contains(
        "<main>\n<h1>Found</h1>\n<p><strong>3</strong> nuclei &lt;script&gt;alert(1)&lt;/script&gt;</p>\n\
         <ul>\n<li>round</li>\n<li>long</li>\n</ul>\n</main>"
    ), "{html}");
    assert_eq!(outside(&html), Vec::<String>::new());

    for (id, why) in [
        (nuclei.as_str(), "is a table, not a report"),
        ("nothing", "nothing"),
    ] {
        let answer = client.get(&REPORT.replace("{id}", id)).await;
        assert_eq!(answer.status, 404, "{id}");
        let said = String::from_utf8(answer.body.to_vec()).unwrap();
        assert!(said.contains(why), "{said}");
        assert_eq!(answer.header("content-security-policy"), None);
    }
}
