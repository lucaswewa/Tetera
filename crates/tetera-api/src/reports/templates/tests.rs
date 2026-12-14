//! P4.10d″: a template's text filled from a dataset, braces doubled, and what isn't filled
//! refused; a template checked as it is saved; Tetera's own read.

use super::*;
use serde_json::{Value, json};

fn cortex() -> Vec<(&'static str, String)> {
    NAMES
        .into_iter()
        .zip(["cortex", "Kidney", "3", "2026-12-14"].map(String::from))
        .collect()
}

fn template(blocks: Value) -> Template {
    serde_json::from_value(json!({ "name": "t", "title": "{name}", "blocks": blocks })).unwrap()
}

#[test]
fn text_is_filled_from_the_dataset_and_braces_are_doubled() {
    let v = cortex();
    assert_eq!(
        fill("{name} of {project}: {frames} frames, {date}", &v).unwrap(),
        "cortex of Kidney: 3 frames, 2026-12-14"
    );
    assert_eq!(fill("as written", &v).unwrap(), "as written");
    assert_eq!(fill("", &v).unwrap(), "");
    assert_eq!(fill("{name}{name}", &v).unwrap(), "cortexcortex");
    assert_eq!(
        fill("{{name}} is {{{name}}}", &v).unwrap(),
        "{name} is {cortex}"
    );
    assert_eq!(fill("}}{{", &v).unwrap(), "}{");
    assert_eq!(fill("é {name} ü", &v).unwrap(), "é cortex ü");
    for (bad, why) in [
        (
            "{size}",
            "\"{size}\": no {size}: there are {name}, {project}, {frames}, {date}",
        ),
        ("{}", "no {}: there are"),
        ("{name", "a brace alone"),
        ("name}", "a brace alone"),
        ("a { b", "a brace alone"),
        ("{na{me}", "no {na{me}"),
    ] {
        let said = fill(bad, &v).unwrap_err();
        assert_eq!(said.kind(), tetera_core::ErrorKind::InvalidArgument);
        assert!(said.to_string().contains(why), "{bad}: {said}");
    }
}

#[test]
fn a_template_is_checked_for_what_no_dataset_could_show() {
    let fine = json!([
        { "kind": "heading", "text": "{project}", "level": 6 },
        { "kind": "text", "markdown": "{{literally}}" },
        { "kind": "frame", "frame": 0, "region": { "x": 0, "y": 0, "width": 1, "height": 1 }, "caption": "{date}" },
        { "kind": "chart", "artifact": "nuclei", "column": "area", "chart": "histogram", "bins": 100 },
        { "kind": "report", "artifact": "summary" },
    ]);
    check(&template(fine)).unwrap();
    for (blocks, why) in [
        (
            json!([{ "kind": "heading", "text": "a", "level": 1 }]),
            "a heading of level 1: 2 to 6",
        ),
        (
            json!([{ "kind": "frame", "frame": 0, "region": { "x": 0, "y": 0, "width": 0, "height": 4 } }]),
            "a region of 0 × 4 pixels",
        ),
        (
            json!([{ "kind": "chart", "artifact": "t", "column": "c", "chart": "series", "bins": 0 }]),
            "a histogram of 0 bins",
        ),
        (
            json!([{ "kind": "text", "markdown": "{size}" }]),
            "no {size}",
        ),
        (json!([{ "kind": "heading", "text": "}" }]), "a brace alone"),
        (
            json!([{ "kind": "table", "artifact": "t", "caption": "{x}" }]),
            "no {x}",
        ),
        (
            json!([{ "kind": "table", "artifact": " " }]),
            "a block names no artifact",
        ),
    ] {
        let said = check(&template(blocks.clone())).unwrap_err().to_string();
        assert!(said.contains(why), "{blocks}: {said}");
    }
    let mut titled = template(json!([]));
    titled.title = "{nme}".into();
    assert!(check(&titled).unwrap_err().to_string().contains("no {nme}"));
}

#[test]
fn tetera_s_own_are_read_checked_and_known_by_name() {
    let stock = stock();
    let names: Vec<&str> = stock.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["A dataset's summary", "Recognition's summary"]);
    for template in &stock {
        check(template).unwrap();
        assert!(!template.summary.is_empty());
        assert!(is_stock(&template.name));
    }
    assert!(!is_stock("a dataset's summary"));
    // Kept as saved, and read back; what isn't one isn't read.
    let json = serde_json::to_string(&stock[1]).unwrap();
    assert_eq!(read(&json).unwrap(), stock[1]);
    let said = read("{}").unwrap_err();
    assert_eq!(said.kind(), tetera_core::ErrorKind::Internal);
    // What a template isn't, or has more than, isn't one.
    let more = json!({ "name": "t", "title": "t", "blocks": [], "theme": "dark" });
    assert!(serde_json::from_value::<Template>(more).is_err());
}
