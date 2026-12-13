//! P4.08a: each change told, once; a dataset and a project renamed, in the index and on the disk,
//! and a project's renaming finished after a crash in the middle of it; a project deleted; and a
//! dataset read without its frames, or a page of them.

use super::artifacts::{maker, new};
use super::results::{result, source};
use super::{Scratch, bayer16, expected, frames, read_json, spec, tree_bytes};
use crate::change::{Change, What};
use crate::dataset::{IMAGE, METADATA};
use crate::store::{DATABASE, PROJECTS};
use crate::{ExportFormat, Index, Project, Samples, Store};
use serde_json::json;
use std::sync::mpsc::Receiver;
use tetera_core::frame::meta::FrameMeta;
use tetera_core::{ErrorKind, PixelFormat, StagePos, Um};

/// A store with project `p`, and its id.
fn store(scratch: &Scratch) -> (Store, String) {
    let store = Store::open(&scratch.0).unwrap();
    let id = store.create_project("p").unwrap().id;
    (store, id)
}

/// What was told since it was last asked: each one's what, project and dataset.
fn told(changes: &Receiver<Change>) -> Vec<(What, String, Option<String>)> {
    let each = changes.try_iter();
    each.map(|c| (c.what, c.project, c.dataset)).collect()
}

fn names(store: &Store) -> Vec<String> {
    let projects = store.projects().unwrap();
    projects.into_iter().map(|p| p.name).collect()
}

/// The smallest of artifacts.
fn none_drawn() -> crate::NewArtifact {
    new(json!({ "kind": "annotations", "width": 64, "height": 48, "shapes": [] }))
}

#[test]
fn each_change_is_told_once_to_every_listener() {
    let scratch = Scratch::new();
    let store = Store::open(&scratch.0).unwrap();
    let (one, two) = (store.subscribe(), store.subscribe());
    let p = || "p".to_string();
    let project = store.create_project("p").unwrap();
    assert_eq!(told(&one), [(What::Made, p(), None)]);
    assert!(store.create_project("p").is_err());
    assert_eq!(told(&one), [], "what is refused changes nothing");

    // Made once it is complete, and not as it is begun, or if it is left.
    let (_pool, raw) = frames(bayer16(), 1);
    let mut w = store.create_dataset("p", spec(bayer16(), 1)).unwrap();
    w.append(&raw[0]).unwrap();
    // An artifact kept with it meanwhile isn't told of before it is.
    let kept = store.create_artifact(w.id(), none_drawn(), maker(), None);
    kept.unwrap().finish().unwrap();
    assert_eq!(told(&one), []);
    let id = w.finish().unwrap().id;
    assert_eq!(told(&one), [(What::Made, p(), Some(id.clone()))]);
    drop(store.create_dataset("p", spec(bayer16(), 1)).unwrap());
    assert_eq!(told(&one), []);

    // Its files: an export, and an artifact.
    store
        .export(&id, ExportFormat::Tiff, None, &mut |_, _| Ok(()))
        .unwrap();
    assert_eq!(told(&one), [(What::Files, p(), Some(id.clone()))]);
    store
        .export_as(&id, "two.bin", &mut |at| {
            std::fs::write(at, [1, 2]).unwrap();
            Ok(2)
        })
        .unwrap();
    assert_eq!(told(&one), [(What::Files, p(), Some(id.clone()))]);
    let w = store
        .create_artifact(&id, none_drawn(), maker(), None)
        .unwrap();
    w.finish().unwrap();
    assert_eq!(told(&one), [(What::Files, p(), Some(id.clone()))]);

    // A result says what it came from.
    let made = result(&store, &id, "k", "image");
    let change = one.try_recv().unwrap();
    assert_eq!((change.what, change.dataset), (What::Made, Some(made)));
    assert_eq!(change.source.as_deref(), Some(id.as_str()));

    store.rename(&id, "mine").unwrap();
    assert_eq!(told(&one), [(What::Renamed, p(), Some(id.clone()))]);
    store.rename(&id, "mine").unwrap();
    assert_eq!(told(&one), [], "its name already");
    store.rename_project(&project.id, "q").unwrap();
    assert_eq!(told(&one), [(What::Renamed, "q".into(), None)]);
    store.delete(&id).unwrap();
    assert_eq!(told(&one), [(What::Deleted, "q".into(), Some(id))]);
    store.delete_project(&project.id).unwrap();
    assert_eq!(told(&one), [(What::Deleted, "q".into(), None)]);

    // The other heard them all; and one that has gone is let go.
    assert_eq!(two.try_iter().count(), 10);
    drop(one);
    store.create_project("p").unwrap();
    assert_eq!(store.shared.listeners.lock().unwrap().len(), 1);
}

#[test]
fn a_dataset_renamed_is_so_in_the_index_and_in_its_files_the_rest_byte_for_byte() {
    let scratch = Scratch::new();
    let (store, _) = store(&scratch);
    // Numbers that reading and writing again may change: thirds, and a long fraction.
    let mut w = store
        .create_dataset("p", spec(PixelFormat::Rgb8, 3))
        .unwrap();
    for i in 0..3u32 {
        let third = f64::from(i) / 3.0 + 0.1;
        let meta = FrameMeta {
            seq: u64::from(i),
            gain: 1.234_567_890_123_456_7,
            position: Some(StagePos::new(Um(third), Um(third * 7.0), Um(1e-7 * third))),
            ..FrameMeta::default()
        };
        w.append_samples(Samples::U8(vec![7; 64 * 48 * 3]), meta)
            .unwrap();
    }
    let id = w.finish().unwrap().id;
    let dir = scratch.0.join(store.dataset(&id).unwrap().path);
    let image = dir.join(IMAGE).join("zarr.json");
    let read = |at: &std::path::Path| std::fs::read_to_string(at).unwrap();
    let before = [read(&dir.join(METADATA)), read(&image)];
    let bytes = store.dataset(&id).unwrap().bytes;

    let name = "Liver, \"lobe 2\" – 20×";
    let renamed = store.rename(&id, &format!("  {name} ")).unwrap();
    assert_eq!(renamed.name, name);
    assert_eq!(store.datasets("p").unwrap(), std::slice::from_ref(&renamed));
    let after = [read(&dir.join(METADATA)), read(&image)];
    let quoted = serde_json::to_string(name).unwrap();
    for (was, is) in before.iter().zip(&after) {
        assert_eq!(was.matches("\"a burst\"").count(), 1);
        assert_eq!(*is, was.replace("\"a burst\"", &quoted));
    }
    let ome = &read_json(&image)["attributes"]["ome"];
    assert_eq!(ome["multiscales"][0]["name"], name);
    assert_eq!(store.read(&id).unwrap().metadata().spec.name, name);
    // The index has its files as they now are, and nothing is left beside them.
    let longer = (quoted.len() - "\"a burst\"".len()) as u64;
    assert_eq!(renamed.bytes, bytes + 2 * longer);
    assert_eq!(renamed.bytes, tree_bytes(&dir));

    for (id, name, kind) in [
        (id.as_str(), " ", ErrorKind::InvalidArgument),
        ("nothing", "a", ErrorKind::NotFound),
    ] {
        assert_eq!(store.rename(id, name).unwrap_err().kind(), kind, "{name:?}");
    }
    let w = store.create_dataset("p", spec(bayer16(), 1)).unwrap();
    let e = store.rename(w.id(), "a").unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Busy, "being written");
}

#[test]
fn a_renamed_projects_folder_goes_with_it_and_its_datasets_open_as_before() {
    let scratch = Scratch::new();
    let (store, project) = store(&scratch);
    let projects = scratch.0.join(PROJECTS);
    let id = source(&store);
    let made = result(&store, &id, "k", "image");
    let drawn = store.create_artifact(&id, none_drawn(), maker(), None);
    let drawn = drawn.unwrap().finish().unwrap();
    // Another whose name begins as its does, and one that has its length.
    let other = store.create_project("p2").unwrap();
    let w = |name: &str| store.create_dataset(name, spec(bayer16(), 1)).unwrap();
    let (_pool, raw) = frames(bayer16(), 1);
    let mut others = w("p2");
    others.append(&raw[0]).unwrap();
    let others = others.finish().unwrap();

    let renamed = store.rename_project(&project, "Liver 2026").unwrap();
    assert_eq!(
        (renamed.id.as_str(), renamed.datasets),
        (project.as_str(), 1)
    );
    assert_eq!(names(&store), ["Liver 2026", "p2"]);
    assert!(!projects.join("p").exists());
    assert!(projects.join("Liver 2026").join(&id).is_dir());
    for id in [&id, &made] {
        let info = store.dataset(id).unwrap();
        assert_eq!(info.project, "Liver 2026");
        assert!(scratch.0.join(&info.path).is_dir(), "{info:?}");
        assert_eq!(store.read(id).unwrap().frames(), 2);
        store.thumbnail(id).unwrap();
    }
    assert!(store.file_path(&id, &drawn.files[0].path).unwrap().exists());
    assert_eq!(store.dataset(&others.id).unwrap(), others, "let be");
    // It is as it was told, to the next store too; and its old name may be another's.
    drop(store);
    let store = Store::open(&scratch.0).unwrap();
    assert_eq!(store.read(&made).unwrap().frames(), 2);
    store.create_project("p").unwrap();
    assert_eq!(
        store.rename_project(&project, "Liver 2026").unwrap(),
        renamed
    );

    // Refused, and nothing moved: a name it can't have, another's, a folder's, and no project's.
    std::fs::create_dir(projects.join("by hand")).unwrap();
    for (id, name, kind) in [
        (&project, "a/b", ErrorKind::InvalidArgument),
        (&project, "p2", ErrorKind::InvalidArgument),
        (&project, "by hand", ErrorKind::InvalidArgument),
        (&id, "q", ErrorKind::NotFound),
    ] {
        let e = store.rename_project(id, name).unwrap_err();
        assert_eq!(e.kind(), kind, "{name}: {e}");
    }
    // While a dataset of its, or an artifact, is being written; not while another's is.
    let begun = store.create_dataset("Liver 2026", spec(bayer16(), 1));
    let e = store.rename_project(&project, "q").unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Busy, "{e}");
    drop(begun);
    let begun = store.create_artifact(&id, none_drawn(), maker(), None);
    let e = store.rename_project(&project, "q").unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Busy, "{e}");
    assert_eq!(store.rename_project(&other.id, "r").unwrap().name, "r");
    drop(begun);
    assert_eq!(names(&store), ["Liver 2026", "p", "r"]);
    assert_eq!(store.read(&id).unwrap().frames(), 2);
}

#[test]
fn a_renaming_that_cant_be_done_leaves_all_as_it_was() {
    let scratch = Scratch::new();
    let (store, project) = store(&scratch);
    let id = source(&store);
    // Its folder isn't there to be moved.
    let (folder, away) = (scratch.0.join(PROJECTS).join("p"), scratch.0.join("away"));
    std::fs::rename(&folder, &away).unwrap();
    let e = store.rename_project(&project, "q").unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Internal, "{e}");
    std::fs::rename(&away, &folder).unwrap();
    assert_eq!(names(&store), ["p"]);
    // Nor does the next store finish it.
    drop(store);
    let store = Store::open(&scratch.0).unwrap();
    assert_eq!(names(&store), ["p"]);
    assert_eq!(store.read(&id).unwrap().frames(), 2);
}

#[test]
fn a_renaming_cut_short_by_a_crash_is_finished_or_forgotten_as_the_store_opens() {
    // Its folder moved; not yet; and not yet, with a folder of the new name made by someone since.
    for (moved, theirs) in [(true, false), (false, false), (false, true)] {
        let scratch = Scratch::new();
        let (store, project) = store(&scratch);
        let id = source(&store);
        let made = result(&store, &id, "k", "image");
        // A dataset being written as it crashed, in another project, is cleared as ever.
        store.create_project("r").unwrap();
        let begun = store.create_dataset("r", spec(bayer16(), 1)).unwrap();
        let left = scratch.0.join(PROJECTS).join("r").join(begun.id());
        std::mem::forget(begun);
        drop(store);
        // What the crash left: the intent in the index, and its folder moved, or not yet.
        let index = Index::open(&scratch.0.join(DATABASE)).unwrap();
        index.intend(&project, "q").unwrap();
        drop(index);
        let projects = scratch.0.join(PROJECTS);
        if moved {
            std::fs::rename(projects.join("p"), projects.join("q")).unwrap();
        }
        if theirs {
            std::fs::create_dir(projects.join("q")).unwrap();
        }
        let name = if moved { "q" } else { "p" };
        for _ in 0..2 {
            let store = Store::open(&scratch.0).unwrap();
            assert_eq!(names(&store), [name, "r"], "moved: {moved}");
            assert_eq!(store.datasets(name).unwrap().len(), 1);
            for id in [&id, &made] {
                assert_eq!(store.read(id).unwrap().frames(), 2, "moved: {moved}");
            }
            assert!(!left.exists());
            let index = Index::open(&scratch.0.join(DATABASE)).unwrap();
            assert_eq!(index.intended().unwrap(), [], "moved: {moved}");
        }
    }
}

#[test]
fn a_project_deleted_takes_its_datasets_and_leaves_what_isnt_tetera_s() {
    let scratch = Scratch::new();
    let (store, project) = store(&scratch);
    let projects = scratch.0.join(PROJECTS);
    let (first, second) = (source(&store), source(&store));
    result(&store, &first, "k", "image");
    let kept = store.create_project("q").unwrap();
    // Refused while one is being written, and nothing gone.
    let begun = store.create_dataset("p", spec(bayer16(), 1)).unwrap();
    let e = store.delete_project(&project).unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Busy, "{e}");
    drop(begun);
    assert_eq!(store.datasets("p").unwrap().len(), 2);

    let changes = store.subscribe();
    store.delete_project(&project).unwrap();
    let gone = |id: &String| (What::Deleted, "p".to_string(), Some(id.clone()));
    let all = [
        gone(&second),
        gone(&first),
        (What::Deleted, "p".into(), None),
    ];
    assert_eq!(told(&changes), all);
    assert_eq!(names(&store), ["q"]);
    assert!(!projects.join("p").exists());
    for e in [store.delete_project(&project), store.delete(&first)] {
        assert_eq!(e.unwrap_err().kind(), ErrorKind::NotFound);
    }
    // A file of someone's own in its folder stays, and its name can be a project's again.
    let notes = projects.join("q").join("notes.txt");
    std::fs::write(&notes, "mine").unwrap();
    store.delete_project(&kept.id).unwrap();
    assert!(names(&store).is_empty());
    assert_eq!(std::fs::read_to_string(&notes).unwrap(), "mine");
    store.create_project("q").unwrap();
    assert!(notes.exists());
}

#[test]
fn a_project_a_dataset_was_made_in_meanwhile_isnt_removed() {
    let scratch = Scratch::new();
    let (store, _) = store(&scratch);
    source(&store);
    let project: Project = store.project("p").unwrap();
    let e = store.shared.index().remove_project(&project).unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Busy, "{e}");
    assert_eq!(names(&store), ["p"]);
}

#[test]
fn a_project_counts_its_datasets_not_their_results_nor_one_being_written() {
    let scratch = Scratch::new();
    let (store, _) = store(&scratch);
    assert_eq!(store.create_project("a").unwrap().datasets, 0);
    let id = source(&store);
    source(&store);
    result(&store, &id, "k", "image");
    let _begun = store.create_dataset("p", spec(bayer16(), 1)).unwrap();
    let counts = |store: &Store| {
        let projects = store.projects().unwrap();
        let each = projects.into_iter().map(|p| (p.name, p.datasets));
        each.collect::<Vec<_>>()
    };
    assert_eq!(counts(&store), [("a".into(), 0), ("p".into(), 2)]);
    store.delete(&id).unwrap();
    assert_eq!(counts(&store), [("a".into(), 0), ("p".into(), 1)]);
}

#[test]
fn a_dataset_is_read_without_its_frames_and_its_frames_by_the_page() {
    let scratch = Scratch::new();
    let (store, _) = store(&scratch);
    let (_pool, raw) = frames(bayer16(), 5);
    let mut w = store.create_dataset("p", spec(bayer16(), 5)).unwrap();
    for (i, f) in raw.iter().enumerate() {
        let name = (i == 3).then(|| "the fourth".to_string());
        w.append_named(expected(f), f.meta().clone(), name).unwrap();
    }
    let id = w.finish().unwrap().id;
    let whole = store.read(&id).unwrap().metadata().clone();
    let about = store.about(&id).unwrap();
    assert_eq!((&about.id, &about.spec), (&whole.id, &whole.spec));
    assert_eq!((about.created, &about.derived), (whole.created, &None));

    let page = |from, count| store.frames(&id, from, count).unwrap();
    let at = |from, count| {
        page(from, count)
            .iter()
            .map(|f| f.index)
            .collect::<Vec<_>>()
    };
    assert_eq!(at(0, 2), [0, 1]);
    assert_eq!(at(2, 2), [2, 3]);
    assert_eq!(at(4, 2), [4], "the last, which isn't full");
    assert_eq!(at(5, 2), [0; 0]);
    assert_eq!(at(u64::MAX, 2), [0; 0]);
    for frame in page(0, 5) {
        let i = frame.index as usize;
        assert_eq!(frame.meta, whole.frames[i]);
        assert_eq!(frame.name.as_deref(), (i == 3).then_some("the fourth"));
        assert_eq!(frame.values, None);
    }

    // A result's, each frame with its values, and where it came from.
    let made = result(&store, &id, "k", "image");
    let derived = store.about(&made).unwrap().derived.unwrap();
    assert_eq!((derived.source, derived.output), (id, "image".into()));
    let second = store.frames(&made, 1, 9).unwrap();
    assert_eq!(second.len(), 1);
    assert_eq!(second[0].values, Some(json!({ "stats": { "mean": 2.0 } })));

    let begun = store.create_dataset("p", spec(bayer16(), 1)).unwrap();
    for (id, kind) in [
        ("nothing", ErrorKind::NotFound),
        (begun.id(), ErrorKind::Busy),
    ] {
        assert_eq!(store.about(id).unwrap_err().kind(), kind);
        assert_eq!(store.frames(id, 0, 1).unwrap_err().kind(), kind);
    }
}
