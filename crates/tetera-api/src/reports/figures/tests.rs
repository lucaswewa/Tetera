//! P4.10d′: a report's figures. A frame developed as the viewer shows it, through its look, a
//! region of it, fitted; an image at the level that fits; shapes over their frame; the user's
//! shapes measured; charts of a column; every block in a page that holds no address outside
//! itself; and what a figure can't show, refused.

use super::*;
use crate::datasets::tests::{bench, keep, rgb};
use crate::reports::tests::{Lab, blocks, table};
use crate::reports::{Block, render};
use crate::tests::Scratch;
use serde_json::{Value, json};
use tetera_report::page::outside;
use tetera_store::{Maker, NewArtifact, Pixels};

/// Frame `t` of [`rgb`]'s datasets, as it was written: 64 × 48, interleaved.
fn written(t: u8) -> Vec<u8> {
    (0..64 * 48 * 3).map(|i| (i % 251) as u8 ^ t).collect()
}

/// Keeps annotations `shapes` of frame `frame` of dataset `id`, an extension's.
pub(crate) fn outlines(store: &Store, id: &str, frame: Option<u64>, shapes: Value) -> String {
    let mut new = json!({
        "name": "outlines",
        "summary": "Found.",
        "contents": { "kind": "annotations", "width": 64, "height": 48, "shapes": shapes },
    });
    if let Some(frame) = frame {
        new["frame"] = json!(frame);
    }
    let new: NewArtifact = serde_json::from_value(new).unwrap();
    let maker = Maker {
        extension: Some("org.example.cells".into()),
        version: "1.2.0".into(),
        id: "cells.find".into(),
        parameters: json!({}),
    };
    store
        .create_artifact(id, new, maker, None)
        .unwrap()
        .finish()
        .unwrap()
        .id
}

/// Each `<img …>`'s width and height, in order.
pub(crate) fn sizes(html: &str) -> Vec<[u32; 2]> {
    html.match_indices("<img ")
        .map(|(at, _)| {
            let tag = &html[at..at + html[at..].find('>').unwrap()];
            let of = |name: &str| {
                let from = tag.find(&format!(" {name}=\"")).unwrap() + name.len() + 3;
                tag[from..from + tag[from..].find('"').unwrap()]
                    .parse()
                    .unwrap()
            };
            [of("width"), of("height")]
        })
        .collect()
}

/// Each `<figcaption>`'s text, in order.
fn captions(html: &str) -> Vec<String> {
    html.split("<figcaption>")
        .skip(1)
        .map(|rest| rest[..rest.find("</figcaption>").unwrap()].to_owned())
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_frame_is_developed_as_the_viewer_shows_it_through_its_look() {
    let scratch = Scratch::new();
    let (_client, store, _) = bench(&scratch).await;
    let dataset = rgb(&store);
    let lab = Lab::new();
    let mut frames = Developing::new(lab.rig(&store), &dataset);
    // An RGB frame is as it is: through the look of 8 bits, its own samples.
    let one = frames.frame(1).unwrap().clone();
    assert_eq!((one.size, one.channels), ([64, 48], 3));
    let whole = picture(&one, [0, 0], [64, 48], LookQuery::default()).unwrap();
    assert_eq!(whole.data(), written(1));
    // Another frame, not the one kept.
    let zero = frames.frame(0).unwrap().clone();
    assert_eq!(
        picture(&zero, [0, 0], [64, 48], LookQuery::default())
            .unwrap()
            .data(),
        written(0)
    );
    // A look: 100 black, 200 white, γ 2.
    let look = LookQuery {
        black: Some(100.0),
        white: Some(200.0),
        gamma: Some(2.0),
    };
    let shown = picture(&one, [0, 0], [64, 48], look).unwrap();
    let expect: Vec<u8> = written(1)
        .iter()
        .map(|&v| {
            let t = ((f64::from(v) - 100.0) / 100.0).clamp(0.0, 1.0);
            (t.powf(0.5) * 255.0).round() as u8
        })
        .collect();
    assert_eq!(shown.data(), expect);
    // A region of it: 4 × 2 at (10, 5).
    let part = picture(&one, [10, 5], [4, 2], LookQuery::default()).unwrap();
    assert_eq!((part.width(), part.height()), (4, 2));
    let rows: Vec<u8> = [5, 6]
        .iter()
        .flat_map(|y| written(1)[(y * 64 + 10) * 3..(y * 64 + 14) * 3].to_vec())
        .collect();
    assert_eq!(part.data(), rows);
    // A look that isn't one is refused.
    let wrong = LookQuery {
        black: Some(5.0),
        white: Some(5.0),
        gamma: None,
    };
    assert!(picture(&one, [0, 0], [64, 48], wrong).is_err());
}

#[test]
fn a_picture_wider_than_the_page_holds_is_fitted() {
    let region = Region {
        size: [4000, 10],
        channels: 1,
        planes: Pixels::U16((0..40_000).map(|i| (i % 4000) as u16 * 16).collect()),
    };
    // By three: 1,334 × 4; through 16 bits' look, white at 65,535.
    let made = picture(&region, [0, 0], [4000, 10], LookQuery::default()).unwrap();
    assert_eq!((made.width(), made.height()), (1334, 4));
    let shown = |v: u32| (f64::from(v * 16) / 65_535.0 * 255.0).round() as u32;
    let first = (shown(0) + shown(1) + shown(2)) as f64 / 3.0;
    assert_eq!(made.data()[0], first.round() as u8);
    let last = shown(3999);
    assert_eq!(*made.data().last().unwrap() as u32, last);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_report_of_every_figure_holds_its_pictures_and_shows_each_artifact_once() {
    let scratch = Scratch::new();
    let (_client, store, _) = bench(&scratch).await;
    let dataset = rgb(&store);
    let lab = Lab::new();
    let nuclei = keep(&store, &dataset, "nuclei", table(), vec![]).id;
    let image = json!({ "kind": "image", "width": 4, "height": 1, "channels": 1, "sample": "u8" });
    let map = keep(
        &store,
        &dataset,
        "map",
        image,
        vec![Pixels::U8(vec![0, 85, 170, 255])],
    )
    .id;
    let shapes = json!([
        { "at": { "shape": "box", "x": 4.0, "y": 4.0, "width": 8.0, "height": 6.0 }, "label": "a <b>" },
        { "at": { "shape": "point", "x": 30.0, "y": 20.0 } },
    ]);
    let found = outlines(&store, &dataset, Some(1), shapes);
    let drawn: Vec<Shape> = serde_json::from_value(json!([
        { "at": { "shape": "box", "x": 10.0, "y": 10.0, "width": 10.0, "height": 10.0 }, "label": "mine" },
        { "at": { "shape": "line", "points": [[0.0, 0.0], [6.0, 8.0]] } },
        { "at": { "shape": "point", "x": 2.0, "y": 3.0 } },
    ]))
    .unwrap();
    let users = store
        .save_annotations(&dataset, 2, drawn.clone(), "0.1.0")
        .unwrap()
        .unwrap();
    let made = render(
        lab.rig(&store),
        &dataset,
        "Kidney",
        &blocks(json!([
            { "kind": "heading", "text": "Cortex" },
            { "kind": "text", "markdown": "Found *here*." },
            { "kind": "table", "artifact": nuclei },
            { "kind": "frame", "frame": 0 },
            { "kind": "frame", "frame": 0, "region": { "x": 8, "y": 4, "width": 16, "height": 8 } },
            { "kind": "image", "artifact": map, "caption": "The <map>" },
            { "kind": "annotations", "artifact": found },
            { "kind": "measurements", "frame": 2 },
            { "kind": "measurements", "frame": 0 },
            { "kind": "chart", "artifact": nuclei, "column": "area", "chart": "histogram" },
            { "kind": "chart", "artifact": nuclei, "column": "label", "chart": "series", "caption": "By row" },
        ])), &mut |_, _| Ok(()),
    )
    .unwrap();
    let html = &made.html;
    assert_eq!(outside(html), Vec::<String>::new());
    assert!(
        html.contains("<h2>Cortex</h2>\n<p>Found <em>here</em>.</p>\n"),
        "{html}"
    );
    // Each shown once, as it is first shown.
    assert_eq!(made.shows, [nuclei.clone(), map, found, users.artifact]);
    assert_eq!(sizes(html), [[64, 48], [16, 8], [4, 1], [64, 48]]);
    assert_eq!(
        captions(html),
        [
            "Frame 1",
            "Frame 1, from (8, 4), 16 × 8 pixels",
            "The &lt;map&gt;",
            "outlines, over frame 2",
            "nuclei: area",
            "By row",
        ]
    );
    assert_eq!(html.matches("src=\"data:image/jpeg;base64,/9j/").count(), 4);
    // The outlines over their frame, in its pixels; their label escaped.
    assert!(
        html.contains("<svg class=\"marks\" viewBox=\"0 0 64 48\""),
        "{html}"
    );
    assert!(html.contains("<rect x=\"4\" y=\"4\" width=\"8\" height=\"6\"/>"));
    assert!(html.contains("a &lt;b&gt;</text>"));
    // The user's shapes on frame 3, measured at 0.5 µm a pixel; none on frame 1.
    assert!(html.contains(
        "<caption>The shapes on frame 3, measured</caption>\n<thead>\n<tr><th class=\"n\">shape</th>\
         <th>label</th><th>kind</th><th class=\"n\">length (µm)</th><th class=\"n\">area (µm²)</th>\
         <th class=\"n\">pixels</th><th class=\"n\">mean red</th><th class=\"n\">mean green</th>\
         <th class=\"n\">mean blue</th></tr>"
    ), "{html}");
    let developed = Developing::new(lab.rig(&store), &dataset)
        .frame(2)
        .unwrap()
        .clone();
    let means = |shape: &Shape| -> String {
        measure(shape, &developed, 0.5, None)
            .intensity
            .iter()
            .map(|i| format!("<td class=\"n\">{:.1}</td>", i.mean))
            .collect()
    };
    assert!(html.contains(&format!(
        "<tr><td class=\"n\">1</td><td>mine</td><td>box</td><td class=\"n\">20.00</td>\
         <td class=\"n\">25.00</td><td class=\"n\">100</td>{}</tr>\n\
         <tr><td class=\"n\">2</td><td></td><td>line</td><td class=\"n\">5.00</td><td class=\"n\"></td>",
        means(&drawn[0])
    )), "{html}");
    assert!(html.contains(&format!(
        "<td>point</td><td class=\"n\"></td><td class=\"n\"></td><td class=\"n\">1</td>{}</tr>",
        means(&drawn[2])
    )));
    assert!(html.contains(
        "<caption>The shapes on frame 1, measured: none drawn</caption>\n<thead>\n<tr><th>shape</th>\
         <th>label</th><th>kind</th><th>length (µm)</th><th>area (µm²)</th><th>pixels</th></tr>\n\
         </thead>\n<tbody>\n</tbody>"
    ), "{html}");
    // The charts: the column's unit by its name.
    assert!(html.contains("aria-label=\"nuclei: area\""));
    assert!(html.contains(">area (µm²)</text>"));
    assert!(html.contains("<polyline class=\"line\""));
    assert!(html.contains(">label</text>"));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_image_is_shown_at_its_largest_level_that_fits() {
    let scratch = Scratch::new();
    let (_client, store, _) = bench(&scratch).await;
    let dataset = rgb(&store);
    let lab = Lab::new();
    // An image of one level, wider than a page holds: fitted, by two.
    let wide =
        json!({ "kind": "image", "width": 1700, "height": 2, "channels": 1, "sample": "u8" });
    let pixels = Pixels::U8((0..3400).map(|i| (i % 256) as u8).collect());
    let wide = keep(&store, &dataset, "wide", wide, vec![pixels]).id;
    let (jpeg, size) = image(&store, &wide, LookQuery::default()).unwrap();
    assert_eq!(size, [850, 1]);
    assert_eq!(&jpeg[..2], [0xff, 0xd8]);
    let made = render(
        lab.rig(&store),
        &dataset,
        "t",
        &blocks(json!([{ "kind": "image", "artifact": wide }])),
        &mut |_, _| Ok(()),
    )
    .unwrap();
    assert_eq!(sizes(&made.html), [[850, 1]]);
    // A pyramid: its level of 1,600, not the larger one whose height alone fits, nor the
    // smaller.
    let levels = [[3300, 2], [1600, 1], [800, 1]];
    let pyramid = json!({ "kind": "pyramid", "levels": levels, "channels": 1, "sample": "u8" });
    let parts = levels
        .iter()
        .map(|[w, h]| Pixels::U8(vec![7; (w * h) as usize]))
        .collect();
    let pyramid = keep(&store, &dataset, "pyramid", pyramid, parts).id;
    assert_eq!(
        image(&store, &pyramid, LookQuery::default()).unwrap().1,
        [1600, 1]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn what_a_figure_cant_show_is_refused() {
    let scratch = Scratch::new();
    let (_client, store, _) = bench(&scratch).await;
    let dataset = rgb(&store);
    let other = rgb(&store);
    let lab = Lab::new();
    let nuclei = keep(&store, &dataset, "nuclei", table(), vec![]).id;
    let image = json!({ "kind": "image", "width": 1, "height": 1, "channels": 1, "sample": "u8" });
    let theirs = keep(&store, &other, "theirs", image, vec![Pixels::U8(vec![9])]).id;
    let loose = outlines(&store, &dataset, None, json!([]));
    let refused = |block: Value| {
        render(
            lab.rig(&store),
            &dataset,
            "t",
            &blocks(json!([block])),
            &mut |_, _| Ok(()),
        )
        .unwrap_err()
        .to_string()
    };
    let region = |x: u32, y: u32, width: u32, height: u32| json!({ "kind": "frame", "frame": 0, "region": { "x": x, "y": y, "width": width, "height": height } });
    for (block, why) in [
        (
            region(60, 0, 5, 1),
            "at (60, 0), 5 × 1 pixels, isn't within its 64 × 48",
        ),
        (region(0, 47, 1, 2), "isn't within its 64 × 48"),
        (
            region(0, 0, 0, 1),
            "a region of 0 × 1 pixels: 1 at least each way",
        ),
        (
            region(0, 0, 1, 0),
            "a region of 1 × 0 pixels: 1 at least each way",
        ),
        (region(u32::MAX, 0, 2, 1), "isn't within"),
        (
            json!({ "kind": "frame", "frame": 3 }),
            "there is no frame 3",
        ),
        (
            json!({ "kind": "image", "artifact": nuclei }),
            "is a table, not a pyramid or an image",
        ),
        (
            json!({ "kind": "image", "artifact": theirs }),
            &format!("is dataset {other}'s, not {dataset}'s"),
        ),
        (
            json!({ "kind": "annotations", "artifact": loose }),
            "aren't of a frame",
        ),
        (
            json!({ "kind": "annotations", "artifact": nuclei }),
            "is a table, not annotations",
        ),
        (
            json!({ "kind": "chart", "artifact": nuclei, "column": "volume", "chart": "series" }),
            "has no column \"volume\": it has label, area, class",
        ),
        (
            json!({ "kind": "chart", "artifact": nuclei, "column": "area", "chart": "histogram", "bins": 0 }),
            "a histogram of 0 bins: 1 to 100",
        ),
        (
            json!({ "kind": "chart", "artifact": nuclei, "column": "area", "chart": "histogram", "bins": 101 }),
            "a histogram of 101 bins: 1 to 100",
        ),
    ] {
        let said = refused(block.clone());
        assert!(said.contains(why), "{block}: {said}");
    }
    // A measurements block of a frame with no shapes says so, whether or not the frame is there.
    assert!(
        render(
            lab.rig(&store),
            &dataset,
            "t",
            &blocks(json!([{ "kind": "measurements", "frame": 7 }])),
            &mut |_, _| Ok(())
        )
        .unwrap()
        .html
        .contains("The shapes on frame 8, measured: none drawn")
    );
    // A region to the frame's far edges, and the whole of it, are within it.
    for (x, y, width, height) in [(48, 40, 16, 8), (0, 0, 64, 48)] {
        let made = render(
            lab.rig(&store),
            &dataset,
            "t",
            &blocks(json!([region(x, y, width, height)])),
            &mut |_, _| Ok(()),
        );
        assert_eq!(sizes(&made.unwrap().html), [[width, height]]);
    }
    // A unit of nothing isn't written.
    let plain = json!({
        "kind": "table",
        "columns": [{ "name": "n", "type": "number", "unit": "" }],
        "rows": [[1], [2]],
    });
    let plain = keep(&store, &dataset, "plain", plain, vec![]).id;
    let block = json!([{ "kind": "chart", "artifact": plain, "column": "n", "chart": "series" }]);
    let made = render(
        lab.rig(&store),
        &dataset,
        "t",
        &blocks(block),
        &mut |_, _| Ok(()),
    )
    .unwrap();
    assert!(made.html.contains(">n</text>"), "{}", made.html);
    // The bins at their bounds are taken.
    for bins in [1, 100] {
        let block = json!([{ "kind": "chart", "artifact": nuclei, "column": "area", "chart": "histogram", "bins": bins }]);
        assert!(
            render(
                lab.rig(&store),
                &dataset,
                "t",
                &blocks(block),
                &mut |_, _| Ok(())
            )
            .is_ok(),
            "{bins}"
        );
    }
    // What a block isn't, or has more than, isn't read.
    let read = |block: Value| serde_json::from_value::<Block>(block).is_err();
    assert!(read(
        json!({ "kind": "chart", "artifact": "a", "column": "c", "chart": "pie" })
    ));
    assert!(read(
        json!({ "kind": "frame", "frame": 0, "region": { "x": 0, "y": 0, "width": 1, "height": 1, "z": 0 } })
    ));
    assert!(read(
        json!({ "kind": "frame", "frame": 0, "look": { "contrast": 2 } })
    ));
}

#[test]
fn shapes_are_marked_as_they_are_placed() {
    let shapes: Vec<Shape> = serde_json::from_value(json!([
        { "at": { "shape": "point", "x": 1.0, "y": 2.0 }, "label": "p" },
        { "at": { "shape": "line", "points": [[0.0, 0.0], [1.0, 1.0]] } },
        { "at": { "shape": "polygon", "points": [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]] } },
        { "at": { "shape": "box", "x": 1.0, "y": 2.0, "width": 3.0, "height": 4.0 } },
    ]))
    .unwrap();
    let marks: Vec<Marked> = shapes.iter().map(marked).collect();
    assert_eq!(
        marks.iter().map(|m| m.mark.clone()).collect::<Vec<_>>(),
        [
            Mark::Point([1.0, 2.0]),
            Mark::Line(vec![[0.0, 0.0], [1.0, 1.0]]),
            Mark::Polygon(vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]),
            Mark::Box([1.0, 2.0], [3.0, 4.0]),
        ]
    );
    assert_eq!(marks[0].label, "p");
    assert_eq!(
        shapes.iter().map(|s| kind(&s.at)).collect::<Vec<_>>(),
        ["point", "line", "polygon", "box"]
    );
    assert_eq!(measured_columns(1).last().unwrap(), "mean");
    assert_eq!(measured_columns(0).len(), 6);
    assert_eq!(measured_columns(3).len(), 9);
}

/// For the manual test (P4.10d′): a report of every figure of a real dataset's, its frames as a
/// camera makes them, written to a file to open. Run by hand on a stopped server's data root:
/// `TETERA_REPORT_ROOT=<data root> TETERA_REPORT_DATASET=<a run's result>
/// TETERA_REPORT_PAGE=<file> cargo test -p tetera-api --lib reports::figures::tests::a_real_ -- --ignored`.
#[test]
#[ignore = "by hand, on a server's data root"]
fn a_real_datasets_report_of_every_figure() {
    let var = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name} isn't set"));
    let store = Store::open(std::path::Path::new(&var("TETERA_REPORT_ROOT"))).unwrap();
    let dataset = var("TETERA_REPORT_DATASET");
    let artifacts = store.artifacts(&dataset).unwrap();
    let named = |name: &str| {
        artifacts
            .iter()
            .find(|a| a.name == name)
            .unwrap_or_else(|| panic!("no {name}"))
            .id
            .clone()
    };
    let lab = Lab::new();
    let began = std::time::Instant::now();
    let made = render(
        lab.rig(&store),
        &dataset,
        "Nuclei in cortex",
        &blocks(json!([
            { "kind": "text", "markdown": "The frame, its nuclei found and outlined, and the user's own shapes, measured." },
            { "kind": "heading", "text": "The frame" },
            { "kind": "frame", "frame": 0, "look": { "white": 4095 } },
            { "kind": "frame", "frame": 0, "region": { "x": 2000, "y": 1200, "width": 1200, "height": 800 }, "look": { "white": 4095, "gamma": 2.2 } },
            { "kind": "heading", "text": "What was found" },
            { "kind": "annotations", "artifact": named("outlines"), "look": { "white": 4095 } },
            { "kind": "chart", "artifact": named("nuclei"), "column": "area", "chart": "histogram" },
            { "kind": "chart", "artifact": named("nuclei"), "column": "area", "chart": "series", "caption": "Each nucleus's area, in the table's order" },
            { "kind": "heading", "text": "Measured" },
            { "kind": "measurements", "frame": 0 },
            { "kind": "table", "artifact": named("nuclei") },
        ])), &mut |_, _| Ok(()),
    )
    .unwrap();
    let took = began.elapsed();
    std::fs::write(var("TETERA_REPORT_PAGE"), &made.html).unwrap();
    // Kept, as P4.10d″'s job will keep it, to be served by the route.
    let new = json!({
        "name": "Nuclei in cortex",
        "summary": "Every figure, by hand.",
        "contents": { "kind": "page", "html": made.html, "shows": made.shows },
    });
    let maker = Maker {
        extension: None,
        version: "0.1.0".into(),
        id: "reports.manual".into(),
        parameters: json!({}),
    };
    let new: NewArtifact = serde_json::from_value(new).unwrap();
    let kept = store
        .create_artifact(&dataset, new, maker, None)
        .unwrap()
        .finish()
        .unwrap();
    println!(
        "{} bytes in {took:.2?}; kept {}; shows {:?}; outside {:?}",
        made.html.len(),
        kept.id,
        made.shows,
        outside(&made.html)
    );
}
