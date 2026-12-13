//! P4.10a: the user's annotations, saved, replaced as one, read back, deleted, and told; one save
//! at a time; and a table's points read back.

use super::Scratch;
use super::artifacts::{maker, new, store};
use crate::annotations::USER;
use crate::artifact::kinds::{Shape, parse_csv};
use crate::{Kind, What};
use serde_json::json;
use std::sync::Arc;
use tetera_core::ErrorKind;

/// `shapes` as their JSON says.
fn shapes(shapes: serde_json::Value) -> Vec<Shape> {
    serde_json::from_value(shapes).unwrap()
}

fn a_box() -> Vec<Shape> {
    shapes(
        json!([{ "at": { "shape": "box", "x": 2, "y": 3, "width": 10, "height": 5 }, "label": "a nucleus" }]),
    )
}

#[test]
fn a_frames_annotations_are_saved_replaced_read_back_and_deleted() {
    let scratch = Scratch::new();
    let (store, id, _) = store(&scratch);
    assert!(store.annotations(&id).unwrap().is_empty());
    let changes = store.subscribe();
    let saved = store
        .save_annotations(&id, 1, a_box(), "0.1.0")
        .unwrap()
        .unwrap();
    assert_eq!((saved.frame, saved.shapes.clone()), (1, a_box()));
    assert_eq!(changes.try_recv().unwrap().what, What::Files);
    // An artifact of the frame, the user's, of the frame's size.
    let info = store.artifact(&saved.artifact).unwrap();
    assert_eq!(
        (info.kind, info.frame, info.maker.id.as_str()),
        (Kind::Annotations, Some(1), USER)
    );
    assert_eq!(
        (info.maker.extension.clone(), info.maker.version.as_str()),
        (None, "0.1.0")
    );
    assert_eq!(
        info.about,
        json!({ "width": 64, "height": 48, "shapes": 1 })
    );
    // Replaced: one artifact for the frame, with the new shapes; frame 0's apart.
    let two = shapes(json!([
        { "at": { "shape": "point", "x": 1, "y": 1 } },
        { "at": { "shape": "polygon", "points": [[0, 0], [8, 0], [8, 8]] }, "properties": { "n": 2 } },
    ]));
    let again = store
        .save_annotations(&id, 1, two.clone(), "0.1.0")
        .unwrap()
        .unwrap();
    store.save_annotations(&id, 0, a_box(), "0.1.0").unwrap();
    assert_ne!(again.artifact, saved.artifact);
    assert!(store.artifact(&saved.artifact).is_err());
    let all = store.annotations(&id).unwrap();
    assert_eq!(
        all.iter()
            .map(|a| (a.frame, a.shapes.clone()))
            .collect::<Vec<_>>(),
        [(0, a_box()), (1, two)]
    );
    // Read back by a store opened again.
    drop(store);
    let store = crate::Store::open(&scratch.0).unwrap();
    assert_eq!(store.annotations(&id).unwrap(), all);
    // Deleted, and told; none left to delete.
    let changes = store.subscribe();
    assert!(store.delete_annotations(&id, 1).unwrap());
    assert_eq!(changes.try_recv().unwrap().what, What::Files);
    assert!(!store.delete_annotations(&id, 1).unwrap());
    assert!(changes.try_recv().is_err());
    assert_eq!(store.annotations(&id).unwrap().len(), 1);
    // Saving none deletes them.
    assert_eq!(
        store.save_annotations(&id, 0, vec![], "0.1.0").unwrap(),
        None
    );
    assert!(store.annotations(&id).unwrap().is_empty());
}

#[test]
fn others_annotations_are_left_and_not_the_users() {
    let scratch = Scratch::new();
    let (store, id, _) = store(&scratch);
    let outlines = json!({ "kind": "annotations", "width": 64, "height": 48, "shapes": [] });
    let mut theirs = new(outlines);
    theirs.frame = Some(0);
    let theirs = store
        .create_artifact(&id, theirs, maker(), None)
        .unwrap()
        .finish()
        .unwrap();
    // Even one named as the user, but of an extension.
    let mut posing = maker();
    posing.id = USER.into();
    let mut new_one =
        new(json!({ "kind": "annotations", "width": 64, "height": 48, "shapes": [] }));
    new_one.frame = Some(0);
    store
        .create_artifact(&id, new_one, posing, None)
        .unwrap()
        .finish()
        .unwrap();
    assert!(store.annotations(&id).unwrap().is_empty());
    store.save_annotations(&id, 0, a_box(), "0.1.0").unwrap();
    assert!(store.delete_annotations(&id, 0).unwrap());
    assert_eq!(store.artifacts(&id).unwrap().len(), 2);
    assert!(store.artifact(&theirs.id).is_ok());
}

#[test]
fn what_isnt_on_the_frame_is_refused() {
    let scratch = Scratch::new();
    let (store, id, _) = store(&scratch);
    let why = store
        .save_annotations(&id, 2, a_box(), "0.1.0")
        .unwrap_err();
    assert_eq!(why.kind(), ErrorKind::NotFound, "{why}");
    assert!(why.to_string().contains("no frame 2"), "{why}");
    let beyond =
        shapes(json!([{ "at": { "shape": "box", "x": 60, "y": 0, "width": 10, "height": 5 } }]));
    let why = store.save_annotations(&id, 0, beyond, "0.1.0").unwrap_err();
    assert_eq!(why.kind(), ErrorKind::InvalidArgument, "{why}");
    assert_eq!(
        store
            .save_annotations("nothing", 0, a_box(), "0.1.0")
            .unwrap_err()
            .kind(),
        ErrorKind::NotFound
    );
    assert!(store.annotations(&id).unwrap().is_empty());
}

#[test]
fn saves_of_a_frame_at_once_leave_one() {
    let scratch = Scratch::new();
    let (store, id, _) = store(&scratch);
    let store = Arc::new(store);
    let saving: Vec<_> = (0..8)
        .map(|n| {
            let (store, id) = (store.clone(), id.clone());
            std::thread::spawn(move || {
                let at = json!([{ "at": { "shape": "point", "x": n, "y": n } }]);
                store.save_annotations(&id, 0, shapes(at), "0.1.0").unwrap();
            })
        })
        .collect();
    for one in saving {
        one.join().unwrap();
    }
    let kept = store.annotations(&id).unwrap();
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!(store.artifacts(&id).unwrap().len(), 1);
}

#[test]
fn a_tables_points_are_read_back() {
    let scratch = Scratch::new();
    let (store, id, _) = store(&scratch);
    let table = json!({
        "kind": "table",
        "columns": [
            { "name": "nucleus", "type": "integer" },
            { "name": "note", "type": "text" },
            { "name": "y", "type": "number" },
            { "name": "x", "type": "number" },
        ],
        "rows": [[1, "a, \"b\"", 2.5, 3], [2, "", 4, 5.25], [3, "none", null, 1]],
    });
    let info = store
        .create_artifact(&id, new(table), maker(), None)
        .unwrap()
        .finish()
        .unwrap();
    assert_eq!(
        store.table_points(&info.id).unwrap(),
        [[3.0, 2.5], [5.25, 4.0]]
    );
    // Not a table, or without both.
    let shapes = json!({ "kind": "annotations", "width": 64, "height": 48, "shapes": [] });
    let other = store
        .create_artifact(&id, new(shapes), maker(), None)
        .unwrap()
        .finish()
        .unwrap();
    assert!(
        store
            .table_points(&other.id)
            .unwrap_err()
            .to_string()
            .contains("not a table")
    );
    let no_y =
        json!({ "kind": "table", "columns": [{ "name": "x", "type": "number" }], "rows": [[1]] });
    let no_y = store
        .create_artifact(&id, new(no_y), maker(), None)
        .unwrap()
        .finish()
        .unwrap();
    assert!(
        store
            .table_points(&no_y.id)
            .unwrap_err()
            .to_string()
            .contains("no column `y`")
    );
    assert_eq!(
        store.table_points("nothing").unwrap_err().kind(),
        ErrorKind::NotFound
    );
}

#[test]
fn the_csv_is_read_as_it_is_written() {
    let text = "a,\"b, c\",\"d \"\"e\"\"\"\r\n1,,\"x\r\ny\"\r\n";
    assert_eq!(
        parse_csv(text),
        [vec!["a", "b, c", "d \"e\""], vec!["1", "", "x\r\ny"]]
    );
    assert_eq!(parse_csv("a,b"), [vec!["a", "b"]]);
    // A last line without its end: a cell alone, or after a comma, an empty one.
    assert_eq!(parse_csv("x\r\na"), [vec!["x"], vec!["a"]]);
    assert_eq!(parse_csv("a,"), [vec!["a", ""]]);
    assert!(parse_csv("").is_empty());
}
