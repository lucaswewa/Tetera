//! P2.07a: artifacts. Each kind, written, checked, listed and read back; what isn't one refused;
//! and what is left unfinished cleared.

use super::{Scratch, bayer16, check_ngff_05, frames, read_json, spec};
use crate::artifact::kinds::{
    CellType, Column, MAX_PAGE, MAX_POINTS, MAX_REPORT, MAX_ROWS, MAX_SAMPLES, MAX_SHAPES, MAX_SIDE,
};
use crate::artifact::{ARTIFACTS, Contents, Kind, MadeArtifact, Maker, NewArtifact, Pixels};
use crate::dataset::IMAGE;
use crate::store::DATABASE;
use crate::{ArtifactInfo, Derivation, Index, ReportText, Samples, Store};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;
use tetera_core::frame::meta::FrameMeta;
use tetera_core::{ErrorKind, Result};
use zarrs::array::{Array, ArraySubset};
use zarrs::filesystem::FilesystemStore;

pub(super) fn maker() -> Maker {
    Maker {
        extension: Some("org.example.cells".into()),
        version: "1.2.0".into(),
        id: "cells.count".into(),
        parameters: json!({ "least": 3 }),
    }
}

/// Artifact `a`, holding `contents`, as its JSON says.
pub(super) fn new(contents: Value) -> NewArtifact {
    let new = json!({ "name": "a", "contents": contents });
    serde_json::from_value(new).unwrap()
}

/// A store with a finished dataset of two frames in project `p`: its id, and its folder.
pub(super) fn store(scratch: &Scratch) -> (Store, String, PathBuf) {
    let store = Store::open(&scratch.0).unwrap();
    store.create_project("p").unwrap();
    let (_pool, frames) = frames(bayer16(), 2);
    let mut w = store.create_dataset("p", spec(bayer16(), 2)).unwrap();
    for f in &frames {
        w.append(f).unwrap();
    }
    let info = w.finish().unwrap();
    let dir = scratch.0.join(&info.path);
    (store, info.id, dir)
}

/// Writes `contents` with `parts` to dataset `id`.
fn write(store: &Store, id: &str, contents: Value, parts: Vec<Pixels>) -> Result<ArtifactInfo> {
    let mut w = store.create_artifact(id, new(contents), maker(), None)?;
    for (n, part) in parts.into_iter().enumerate() {
        w.pixels(n as u32, part)?;
    }
    w.finish()
}

pub(super) fn refused(result: Result<ArtifactInfo>) -> String {
    let why = result.unwrap_err();
    assert_eq!(why.kind(), ErrorKind::InvalidArgument, "{why}");
    why.message().to_owned()
}

/// Array `level` of the OME-Zarr image of artifact `info`.
pub(super) fn array(
    dir: &std::path::Path,
    info: &ArtifactInfo,
    level: u32,
) -> Array<FilesystemStore> {
    let image = dir.join(ARTIFACTS).join(&info.id).join(IMAGE);
    check_ngff_05(&read_json(&image.join("zarr.json"))["attributes"]);
    let store = Arc::new(FilesystemStore::new(image).unwrap());
    Array::open(store, &format!("/{level}")).unwrap()
}

pub(super) fn ome(dir: &std::path::Path, info: &ArtifactInfo) -> Value {
    let image = dir.join(ARTIFACTS).join(&info.id).join(IMAGE);
    read_json(&image.join("zarr.json"))["attributes"]["ome"]["multiscales"][0].clone()
}

fn table(columns: Value, rows: Value) -> Value {
    json!({ "kind": "table", "columns": columns, "rows": rows })
}

fn annotations(shapes: Value) -> Value {
    json!({ "kind": "annotations", "width": 64, "height": 48, "shapes": shapes })
}

#[test]
fn an_image_is_kept_as_planes_and_a_volume_plane_by_plane() {
    let scratch = Scratch::new();
    let (store, id, dir) = store(&scratch);
    // Larger than a chunk one way, red, green and blue.
    let (w, h) = (1_500usize, 2usize);
    let rgb: Vec<u16> = (0..w * h * 3).map(|i| (i % 60_000) as u16).collect();
    let contents = json!({
        "kind": "image", "width": w, "height": h, "channels": 3, "sample": "u16",
        "pixel_size_um": 0.5,
    });
    let info = write(&store, &id, contents, vec![Pixels::U16(rgb.clone())]).unwrap();
    assert_eq!(info.kind, Kind::Image);
    assert_eq!(info.about["width"], 1_500);
    assert_eq!(info.about.get("kind"), None);
    let a = array(&dir, &info, 0);
    assert_eq!(a.shape(), [3, 2, 1_500]);
    let green = ArraySubset::new_with_ranges(&[1..2, 0..2, 0..1_500]);
    let expected: Vec<u16> = rgb.iter().skip(1).step_by(3).copied().collect();
    assert_eq!(
        a.retrieve_array_subset::<Vec<u16>>(&green).unwrap(),
        expected
    );
    let ms = ome(&dir, &info);
    assert_eq!(ms["axes"][0]["type"], "channel");
    assert_eq!(ms["axes"][2]["unit"], "micrometer");
    assert_eq!(
        ms["datasets"][0]["coordinateTransformations"][0]["scale"],
        json!([1.0, 0.5, 0.5])
    );

    let contents = json!({
        "kind": "volume", "width": 4, "height": 3, "planes": 2, "sample": "f32", "z_step_um": 2.5,
    });
    let plane = |z: usize| {
        (0..12)
            .map(|i| (z * 100 + i) as f32 + 0.5)
            .collect::<Vec<_>>()
    };
    let mut writer = store
        .create_artifact(&id, new(contents), maker(), None)
        .unwrap();
    // In any order.
    writer.pixels(1, Pixels::F32(plane(1))).unwrap();
    writer.pixels(0, Pixels::F32(plane(0))).unwrap();
    let info = writer.finish().unwrap();
    let a = array(&dir, &info, 0);
    assert_eq!(a.shape(), [2, 3, 4]);
    let all = ArraySubset::new_with_ranges(&[0..2, 0..3, 0..4]);
    assert_eq!(
        a.retrieve_array_subset::<Vec<f32>>(&all).unwrap(),
        [plane(0), plane(1)].concat()
    );
    let ms = ome(&dir, &info);
    assert_eq!(
        ms["axes"][0],
        json!({"name": "z", "type": "space", "unit": "micrometer"})
    );
    // Its pixels' size isn't known.
    assert_eq!(ms["axes"][1], json!({"name": "y", "type": "space"}));
    assert_eq!(
        ms["datasets"][0]["coordinateTransformations"][0]["scale"],
        json!([2.5, 1.0, 1.0])
    );
}

#[test]
fn a_pyramids_levels_are_its_scales() {
    let scratch = Scratch::new();
    let (store, id, dir) = store(&scratch);
    let contents = json!({
        "kind": "pyramid", "levels": [[8, 6], [4, 3], [2, 3]], "channels": 1, "sample": "u8",
        "pixel_size_um": 0.25,
    });
    let levels = [48usize, 12, 6];
    let parts = levels.iter().map(|n| Pixels::U8((0..*n as u8).collect()));
    let info = write(&store, &id, contents, parts.collect()).unwrap();
    for (n, samples) in levels.iter().enumerate() {
        let a = array(&dir, &info, n as u32);
        let all = ArraySubset::new_with_shape(a.shape().to_vec());
        let read = a.retrieve_array_subset::<Vec<u8>>(&all).unwrap();
        assert_eq!(read, (0..*samples as u8).collect::<Vec<_>>());
    }
    let ms = ome(&dir, &info);
    let scale = |n: usize| ms["datasets"][n]["coordinateTransformations"][0]["scale"].clone();
    assert_eq!(scale(0), json!([1.0, 0.25, 0.25]));
    assert_eq!(scale(1), json!([1.0, 0.5, 0.5]));
    assert_eq!(scale(2), json!([1.0, 0.5, 1.0]));
    assert_eq!(ms["datasets"][2]["path"], "2");
}

#[test]
fn a_table_is_kept_as_csv_and_its_columns_described() {
    let scratch = Scratch::new();
    let (store, id, dir) = store(&scratch);
    let columns = json!([
        { "name": "label", "type": "text" },
        { "name": "area", "type": "number", "unit": "µm²", "summary": "Its area." },
        { "name": "n, at most", "type": "integer" },
        { "name": "kept", "type": "boolean" },
    ]);
    let rows = json!([
        ["plain", 1.5, 3, true],
        ["a \"b\", c", -2e-7, 18_446_744_073_709_551_615u64, false],
        ["two\nlines", 4, -1, null],
        ["", null, null, null],
    ]);
    let info = write(&store, &id, table(columns.clone(), rows), vec![]).unwrap();
    assert_eq!(info.about, json!({ "columns": columns, "rows": 4 }));
    let path = store.file_path(&id, &info.files[0].path).unwrap();
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "label,area,\"n, at most\",kept\r\n\
         plain,1.5,3,true\r\n\
         \"a \"\"b\"\", c\",-2e-7,18446744073709551615,false\r\n\
         \"two\nlines\",4,-1,\r\n\
         \"\",,,\r\n"
    );
    assert_eq!(info.files[0].kind, "table");
    assert_eq!(info.files[0].bytes, std::fs::metadata(&path).unwrap().len());
    // Its description on disk is the one listed, but for that file itself.
    let on_disk = read_json(&dir.join(ARTIFACTS).join(&info.id).join("artifact.json"));
    let mut read: ArtifactInfo = serde_json::from_value(on_disk).unwrap();
    read.files.push(info.files[1].clone());
    assert_eq!(read, info);
}

#[test]
fn annotations_and_a_report_are_kept_as_they_are() {
    let scratch = Scratch::new();
    let (store, id, dir) = store(&scratch);
    let shapes = json!([
        { "at": { "shape": "point", "x": 64.0, "y": 0.0 }, "label": "a cell" },
        { "at": { "shape": "line", "points": [[0.0, 0.0], [64.0, 48.0]] } },
        {
            "at": { "shape": "polygon", "points": [[1.0, 1.0], [2.0, 1.0], [2.0, 2.0]] },
            "properties": { "area": 0.5, "sure": true, "by": "me" },
        },
        { "at": { "shape": "box", "x": 1.5, "y": 2.0, "width": 62.5, "height": 46.0 } },
    ]);
    let shown = write(&store, &id, annotations(shapes.clone()), vec![]).unwrap();
    assert_eq!(
        shown.about,
        json!({ "width": 64, "height": 48, "shapes": 4 })
    );
    let kept = read_json(&store.file_path(&id, &shown.files[0].path).unwrap());
    assert_eq!(kept, json!({ "width": 64, "height": 48, "shapes": shapes }));

    let markdown = "# Cells\n\nOne of them.\n";
    let report = json!({ "kind": "report", "markdown": markdown, "shows": [shown.id] });
    let info = write(&store, &id, report, vec![]).unwrap();
    let kept = dir.join(&info.files[0].path);
    assert_eq!(std::fs::read_to_string(kept).unwrap(), markdown);
    assert_eq!(info.about, json!({ "shows": [shown.id] }));
    // It shows only what its own dataset has.
    let other = store.create_project("q").unwrap();
    let (_pool, frames) = frames(bayer16(), 1);
    let mut w = store
        .create_dataset(&other.name, spec(bayer16(), 1))
        .unwrap();
    w.append(&frames[0]).unwrap();
    let elsewhere = w.finish().unwrap().id;
    let report = json!({ "kind": "report", "markdown": "", "shows": [shown.id] });
    let why = refused(write(&store, &elsewhere, report, vec![]));
    assert!(why.contains("isn't an artifact of its dataset"), "{why}");

    // A report made whole (P4.10d): its page, kept as `report.html`, and both read back.
    let html = "<!doctype html>\n<title>Cells</title>\n";
    let page = json!({ "kind": "page", "html": html, "shows": [shown.id] });
    let whole = write(&store, &id, page, vec![]).unwrap();
    assert_eq!(whole.kind, Kind::Report);
    assert_eq!(whole.about, json!({ "shows": [shown.id] }));
    assert_eq!(
        whole.files[0].path,
        format!("artifacts/{}/report.html", whole.id)
    );
    assert_eq!(whole.files[0].kind, "report");
    assert_eq!(
        std::fs::read_to_string(dir.join(&whole.files[0].path)).unwrap(),
        html
    );
    let (read, text) = store.report_text(&whole.id).unwrap();
    assert_eq!((read.id, text), (whole.id, ReportText::Page(html.into())));
    let (_, text) = store.report_text(&info.id).unwrap();
    assert_eq!(text, ReportText::Markdown(markdown.into()));
    let why = store.report_text(&shown.id).unwrap_err().to_string();
    assert!(why.ends_with("is annotations, not a report"), "{why}");
    // Annotations' shapes read back (P4.10d′), and what isn't annotations refused.
    let (read, text) = store.annotations_text(&shown.id).unwrap();
    assert_eq!(read.id, shown.id);
    assert_eq!((text.width, text.height), (64, 48));
    assert_eq!(serde_json::to_value(&text.shapes).unwrap(), shapes);
    let why = store.annotations_text(&info.id).unwrap_err().to_string();
    assert!(why.ends_with("is a report, not annotations"), "{why}");
}

#[test]
fn what_isnt_an_artifact_is_refused_and_leaves_nothing() {
    let scratch = Scratch::new();
    let (store, id, dir) = store(&scratch);
    let image = |width: u32, height: u32, channels: u8, pixel: Value| {
        json!({
            "kind": "image", "width": width, "height": height, "channels": channels,
            "sample": "u8", "pixel_size_um": pixel,
        })
    };
    let levels = |levels: Value| json!({ "kind": "pyramid", "levels": levels, "channels": 1, "sample": "u8" });
    let volume = |planes: u32, step: f64| {
        json!({
            "kind": "volume", "width": 4, "height": 4, "planes": planes, "sample": "u8",
            "z_step_um": step,
        })
    };
    let a = json!([{ "name": "a", "type": "integer" }]);
    let typed =
        |ty: &str, cell: Value| table(json!([{ "name": "a", "type": ty }]), json!([[cell]]));
    let shape = |at: Value| annotations(json!([{ "at": at }]));
    let report = |markdown: &str, shows: Value| json!({ "kind": "report", "markdown": markdown, "shows": shows });
    let page = |shows: Value| json!({ "kind": "page", "html": "<p>", "shows": shows });
    let box_of = |x: f64, width: f64, height: f64| {
        shape(json!({ "shape": "box", "x": x, "y": 0.0, "width": width, "height": height }))
    };
    let many = vec![json!([[0.0, 0.0], [1.0, 1.0]]); 2];
    for (contents, why) in [
        (image(0, 4, 1, json!(1.0)), "each side is between"),
        (
            image(4, MAX_SIDE + 1, 1, json!(1.0)),
            "each side is between",
        ),
        (image(4, 4, 2, json!(1.0)), "2 channels"),
        (image(MAX_SIDE, MAX_SIDE, 1, json!(1.0)), "samples"),
        (image(4, 4, 1, json!(0.0)), "a pixel of 0 µm"),
        (image(4, 4, 1, json!(-1.0)), "a pixel of -1 µm"),
        (levels(json!([])), "0 levels"),
        (levels(json!([[4, 4], [4, 4]])), "each is smaller"),
        (levels(json!([[4, 4], [2, 5]])), "each is smaller"),
        (levels(json!([[4, 4], [5, 2]])), "each is smaller"),
        (levels(json!([[4, 4], [0, 2]])), "each side is between"),
        (volume(0, 1.0), "0 planes"),
        (volume(2, 0.0), "a z step of 0 µm"),
        (table(json!([]), json!([])), "0 columns"),
        (
            table(json!([a[0], a[0]]), json!([])),
            "two columns named \"a\"",
        ),
        (
            table(json!([{ "name": "", "type": "text" }]), json!([])),
            "a column's name",
        ),
        (
            table(json!([{ "name": "a\tb", "type": "text" }]), json!([])),
            "a column's name",
        ),
        (table(a.clone(), json!([[1], []])), "row 1 has 0 cells"),
        (table(a.clone(), json!([[1, 2]])), "row 0 has 2 cells"),
        (typed("integer", json!(1.5)), "isn't of type integer"),
        (typed("integer", json!("1")), "isn't of type integer"),
        (typed("number", json!("1")), "isn't of type number"),
        (typed("number", json!(true)), "isn't of type number"),
        (typed("text", json!(1)), "isn't of type text"),
        (typed("boolean", json!(0)), "isn't of type boolean"),
        (typed("text", json!(["a"])), "isn't of type text"),
        (
            shape(json!({ "shape": "point", "x": 64.5, "y": 1.0 })),
            "shape 0: 64.5, 1 isn't in",
        ),
        (
            shape(json!({ "shape": "point", "x": 1.0, "y": -0.5 })),
            "isn't in a frame",
        ),
        (
            shape(json!({ "shape": "line", "points": [[0.0, 0.0]] })),
            "2 or more",
        ),
        (
            shape(json!({ "shape": "line", "points": [[0.0, 0.0], [0.0, 49.0]] })),
            "isn't in",
        ),
        (
            shape(json!({ "shape": "polygon", "points": many[0] })),
            "3 or more",
        ),
        (box_of(0.0, 0.0, 1.0), "a box of 0 × 1"),
        (box_of(0.0, 1.0, -1.0), "a box of 1 × -1"),
        (box_of(0.0, 1.0, 0.0), "a box of 1 × 0"),
        (box_of(60.0, 5.0, 1.0), "isn't in a frame"),
        (
            annotations(json!([{
                "at": { "shape": "point", "x": 1.0, "y": 1.0 }, "properties": { "p": [1] },
            }])),
            "property \"p\"",
        ),
        (
            annotations(json!([{
                "at": { "shape": "point", "x": 1.0, "y": 1.0 }, "label": "l".repeat(65),
            }])),
            "a label",
        ),
        (
            report(&"x".repeat(MAX_REPORT + 1), json!([])),
            "a report of",
        ),
        (report("", json!(["x", "x"])), "shows x twice"),
        (report("", json!(["x"])), "isn't an artifact of its dataset"),
        // A report's page (P4.10d), as a report's text.
        (
            json!({ "kind": "page", "html": "x".repeat(MAX_PAGE + 1), "shows": [] }),
            "a report's page of",
        ),
        (page(json!(["x", "x"])), "shows x twice"),
        (page(json!(["x"])), "isn't an artifact of its dataset"),
    ] {
        let said = refused(write(&store, &id, contents, vec![]));
        assert!(said.contains(why), "{said:?}, not {why:?}");
    }
    for name in ["", &"n".repeat(65), "a\nb"] {
        let named = NewArtifact {
            name: name.to_owned(),
            ..new(report("", json!([])))
        };
        assert!(named.check().is_err(), "{name:?}");
    }
    // A frame the dataset hasn't.
    let about = |frame| NewArtifact {
        frame: Some(frame),
        ..new(report("", json!([])))
    };
    let made = store.create_artifact(&id, about(2), maker(), None);
    refused(made.and_then(|w| w.finish()));
    assert!(store.artifacts(&id).unwrap().is_empty());
    assert!(!dir.join(ARTIFACTS).exists());
    let made = store.create_artifact(&id, about(1), maker(), None);
    assert_eq!(made.unwrap().finish().unwrap().frame, Some(1));
    // Nor one of a dataset that isn't there.
    let none = store.create_artifact("none", about(1), maker(), None);
    assert_eq!(none.unwrap_err().kind(), ErrorKind::NotFound);
    // What it says of itself that no artifact has.
    for odd in [
        json!({ "kind": "image", "width": 1, "height": 1, "channels": 1, "sample": "u8", "x": 1 }),
        json!({ "kind": "poem" }),
        annotations(json!([{ "at": { "shape": "point", "x": 1.0, "y": 1.0, "z": 1.0 } }])),
    ] {
        assert!(
            serde_json::from_value::<Contents>(odd.clone()).is_err(),
            "{odd}"
        );
    }
}

#[test]
fn the_most_an_artifact_may_hold() {
    let check = |contents: Contents| {
        let name = "a".to_owned();
        let new = NewArtifact {
            name,
            summary: String::new(),
            frame: None,
            contents,
        };
        new.check()
    };
    let point = || json!({ "at": { "shape": "point", "x": 1.0, "y": 1.0 } });
    let shapes = |n: usize| -> Contents {
        serde_json::from_value(annotations(json!(vec![point(); n]))).unwrap()
    };
    assert!(check(shapes(MAX_SHAPES)).is_ok());
    assert!(check(shapes(MAX_SHAPES + 1)).is_err());
    let points = |n: usize| -> Contents {
        let line = json!({ "at": { "shape": "line", "points": vec![[0.0, 0.0]; n] } });
        serde_json::from_value(annotations(json!([line]))).unwrap()
    };
    assert!(check(points(MAX_POINTS)).is_ok());
    assert!(check(points(MAX_POINTS + 1)).is_err());
    let side = 1u32 << 15;
    assert_eq!(u64::from(side) * u64::from(side), MAX_SAMPLES);
    let image = |width: u32| -> Contents {
        serde_json::from_value(json!({
            "kind": "image", "width": width, "height": side, "channels": 1, "sample": "u8",
        }))
        .unwrap()
    };
    assert!(check(image(side)).is_ok());
    assert!(check(image(side + 1)).is_err());
    // Red, green and blue count three times.
    let colour = |width: u32| -> Contents {
        serde_json::from_value(json!({
            "kind": "image", "width": width, "height": side, "channels": 3, "sample": "u8",
        }))
        .unwrap()
    };
    assert!(check(colour(side / 3)).is_ok());
    assert!(check(colour(side / 3 + 1)).is_err());
    // A level may be as wide, or as high, as the one before.
    let levels = json!([[4, 4], [4, 2], [2, 2]]);
    let pyramid = json!({ "kind": "pyramid", "levels": levels, "channels": 1, "sample": "u8" });
    assert!(check(serde_json::from_value(pyramid).unwrap()).is_ok());
    let rows = |n: usize| Contents::Table {
        columns: vec![Column {
            name: "a".into(),
            ty: CellType::Number,
            unit: None,
            summary: String::new(),
        }],
        rows: vec![vec![Value::Null]; n],
    };
    assert!(check(rows(MAX_ROWS)).is_ok());
    assert!(check(rows(MAX_ROWS + 1)).is_err());
    let labelled = |n: usize| -> Contents {
        let shape = json!({
            "at": { "shape": "point", "x": 1.0, "y": 1.0 }, "label": "l".repeat(n),
        });
        serde_json::from_value(annotations(json!([shape]))).unwrap()
    };
    assert!(check(labelled(64)).is_ok());
    assert!(check(labelled(65)).is_err());
    let text = |n: usize| Contents::Report {
        markdown: "x".repeat(n),
        shows: Vec::new(),
    };
    assert!(check(text(MAX_REPORT)).is_ok());
    let page = |n: usize| Contents::Page {
        html: "x".repeat(n),
        shows: Vec::new(),
    };
    assert!(check(page(MAX_PAGE)).is_ok());
    assert!(check(page(MAX_PAGE + 1)).is_err());
    let summary = |n: usize| {
        let name = "a".to_owned();
        let new = NewArtifact {
            name,
            summary: "s".repeat(n),
            frame: None,
            contents: text(0),
        };
        new.check()
    };
    assert!(summary(1_000).is_ok());
    assert!(summary(1_001).is_err());
}

#[test]
fn every_part_is_written_once_as_it_is_described() {
    let scratch = Scratch::new();
    let (store, id, dir) = store(&scratch);
    let contents = json!({
        "kind": "pyramid", "levels": [[4, 2], [2, 1]], "channels": 1, "sample": "u8",
    });
    let start = || {
        store
            .create_artifact(&id, new(contents.clone()), maker(), None)
            .unwrap()
    };
    let mut w = start();
    for (part, pixels) in [
        (0, Pixels::U8(vec![0; 7])),
        (0, Pixels::U16(vec![0; 8])),
        (1, Pixels::U8(vec![0; 8])),
        (2, Pixels::U8(vec![0; 2])),
    ] {
        let why = w.pixels(part, pixels).unwrap_err();
        assert_eq!(why.kind(), ErrorKind::InvalidArgument, "{why}");
    }
    w.pixels(0, Pixels::U8(vec![1; 8])).unwrap();
    let why = w.pixels(0, Pixels::U8(vec![2; 8])).unwrap_err();
    assert!(why.message().contains("written already"), "{why}");
    let why = refused(w.finish());
    assert!(why.contains("lacks 1 of its 2 parts"), "{why}");
    // A kind of no pixels takes none.
    let report = json!({ "kind": "report", "markdown": "" });
    let mut w = store
        .create_artifact(&id, new(report), maker(), None)
        .unwrap();
    assert!(w.pixels(0, Pixels::U8(vec![])).is_err());
    drop(w);
    assert!(store.artifacts(&id).unwrap().is_empty());
    assert!(!dir.join(ARTIFACTS).exists());
}

#[test]
fn one_left_unfinished_is_cleared_and_the_finished_ones_stay() {
    let scratch = Scratch::new();
    let (store, id, dir) = store(&scratch);
    let report = || json!({ "kind": "report", "markdown": "kept" });
    let kept = write(&store, &id, report(), vec![]).unwrap();
    let image = json!({
        "kind": "image", "width": 2, "height": 1, "channels": 1, "sample": "u8",
    });
    // Dropped half-way.
    let w = store
        .create_artifact(&id, new(image.clone()), maker(), None)
        .unwrap();
    let dropped = dir.join(ARTIFACTS).join(w.id());
    assert!(dropped.exists());
    assert_eq!(
        store.artifacts(&id).unwrap().len(),
        1,
        "it isn't listed yet"
    );
    drop(w);
    assert!(!dropped.exists());
    let index = Index::open(&scratch.0.join(DATABASE)).unwrap();
    assert!(index.writing_artifacts().unwrap().is_empty());
    // A crash: the writer never dropped.
    let w = store
        .create_artifact(&id, new(image), maker(), None)
        .unwrap();
    let crashed = dir.join(ARTIFACTS).join(w.id());
    std::mem::forget(w);
    drop(store);
    assert!(crashed.exists());
    let store = Store::open(&scratch.0).unwrap();
    assert!(!crashed.exists());
    assert_eq!(store.artifacts(&id).unwrap(), [kept]);
    // Nothing of it is left in the index either.
    assert!(Store::open(&scratch.0).is_ok());
    assert!(dir.join(ARTIFACTS).exists());
}

#[test]
fn a_datasets_artifacts_count_in_its_bytes_and_go_with_it() {
    let scratch = Scratch::new();
    let (store, id, dir) = store(&scratch);
    let before = store.dataset(&id).unwrap().bytes;
    let report = || json!({ "kind": "report", "markdown": "some text" });
    let info = write(&store, &id, report(), vec![]).unwrap();
    let bytes: u64 = info.files.iter().map(|f| f.bytes).sum();
    assert_eq!(store.dataset(&id).unwrap().bytes, before + bytes);
    for file in &info.files {
        assert!(store.files(&id).unwrap().contains(file), "{file:?}");
        let path = store.file_path(&id, &file.path).unwrap();
        assert_eq!(std::fs::metadata(path).unwrap().len(), file.bytes);
    }
    assert_eq!(info.maker, maker());
    // One still being written when its dataset is deleted.
    let w = store
        .create_artifact(&id, new(report()), maker(), None)
        .unwrap();
    store.delete(&id).unwrap();
    assert!(!dir.exists());
    assert_eq!(w.finish().unwrap_err().kind(), ErrorKind::Internal);
    assert!(!dir.exists());
    assert_eq!(
        store.artifacts(&id).unwrap_err().kind(),
        ErrorKind::NotFound
    );
}

#[test]
fn a_results_artifacts_have_its_key_and_are_written_while_it_is() {
    let scratch = Scratch::new();
    let (store, id, _) = store(&scratch);
    let derivation = Derivation {
        source: id.clone(),
        key: "k1".into(),
        output: "out".into(),
        provenance: json!({}),
    };
    let grey = spec(tetera_core::PixelFormat::Mono8, 1);
    let mut w = store.create_result(&id, grey, derivation).unwrap();
    w.append_samples(Samples::U8(vec![0; 64 * 48]), FrameMeta::default())
        .unwrap();
    let report = json!({ "kind": "report", "markdown": "" });
    let key = Some("k1".to_owned());
    let made = store
        .create_artifact(w.id(), new(report), maker(), key)
        .unwrap();
    let info = made.finish().unwrap();
    let result = w.finish().unwrap();
    assert_eq!(info.key.as_deref(), Some("k1"));
    let listed = store.artifacts(&result.id).unwrap();
    assert_eq!(listed, std::slice::from_ref(&info));
    assert!(store.artifacts(&id).unwrap().is_empty());
    // The result's bytes count its own files and its artifacts'.
    let files = store.files(&result.id).unwrap();
    assert!(files.contains(&info.files[0]));
    assert_eq!(result.bytes, files.iter().map(|f| f.bytes).sum::<u64>());
}

#[test]
fn one_made_elsewhere_is_kept_under_its_own_id_and_checked() {
    let scratch = Scratch::new();
    let (store, id, dir) = store(&scratch);
    let volume = json!({ "kind": "volume", "width": 2, "height": 1, "planes": 2, "sample": "u8" });
    let made = |id: &str, parts: Vec<Pixels>| MadeArtifact {
        id: id.to_owned(),
        new: new(volume.clone()),
        parts,
        maker: maker(),
    };
    let planes = vec![Pixels::U8(vec![1, 2]), Pixels::U8(vec![3, 4])];
    let key = Some("k".to_owned());
    let kept = store.keep_artifact(&id, made("a1", planes), key).unwrap();
    assert_eq!(
        (kept.id.as_str(), kept.dataset.as_str()),
        ("a1", id.as_str())
    );
    assert_eq!((&kept.maker, kept.key.as_deref()), (&maker(), Some("k")));
    assert_eq!(store.artifacts(&id).unwrap(), std::slice::from_ref(&kept));
    let array = array(&dir, &kept, 0);
    let samples: Vec<u8> = array.retrieve_array_subset(&array.subset_all()).unwrap();
    assert_eq!(samples, [1, 2, 3, 4], "each plane in its place");
    // One that lacks a plane isn't kept, and leaves nothing.
    let short = made("a2", vec![Pixels::U8(vec![1, 2])]);
    let why = refused(store.keep_artifact(&id, short, None));
    assert_eq!(why, "artifact \"a\" lacks 1 of its 2 parts");
    assert!(!dir.join(ARTIFACTS).join("a2").exists());
    assert_eq!(store.artifacts(&id).unwrap().len(), 1);
}
