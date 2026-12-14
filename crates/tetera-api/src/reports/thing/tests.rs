//! P4.10d″ over HTTP: templates listed, read, saved, changed, refused and deleted; Tetera's own
//! made of a capture and of a recognition's result, each holding everything it shows; and a
//! report stopped at any block, or cancelled before it began, keeping nothing.

use super::*;
use crate::datasets::tests::{bench, keep, rgb};
use crate::reports::figures::tests::{outlines, sizes};
use crate::reports::page_of;
use crate::reports::templates::stock;
use crate::reports::tests::{Lab, table};
use crate::tests::{Scratch, asked, ended, invoke};
use serde_json::{Value, json};
use teta_wot::testing::TestClient;
use tetera_core::ErrorKind;
use tetera_report::page::outside;
use tetera_store::artifact::kinds::Shape;
use tetera_store::{Kind, Store};

/// The reports `dataset` has that a template made.
fn reports(store: &Store, dataset: &str) -> Vec<ArtifactInfo> {
    let all = store.artifacts(dataset).unwrap();
    all.into_iter().filter(|a| a.maker.id == MAKER).collect()
}

/// A recognition's result: a dataset with its *summary*, its *outlines* of frame 0 and two
/// tables named *nuclei*, the newer the one to show: its id, and theirs.
fn recognised(store: &Store) -> (String, [String; 3]) {
    let dataset = rgb(store);
    let older = keep(store, &dataset, "nuclei", table(), vec![]).id;
    let nuclei = keep(store, &dataset, "nuclei", table(), vec![]).id;
    assert_ne!(older, nuclei);
    let shapes = json!([{ "at": { "shape": "point", "x": 3.0, "y": 4.0 } }]);
    let found = outlines(store, &dataset, Some(0), shapes);
    let markdown = "## Found\n\nThree *nuclei*.";
    let report = json!({ "kind": "report", "markdown": markdown, "shows": [nuclei, found] });
    let summary = keep(store, &dataset, "summary", report, vec![]).id;
    (dataset, [summary, found, nuclei])
}

/// The day dataset `id` was made, as a template says it.
fn made_on(store: &Store, id: &str) -> String {
    store.dataset(id).unwrap().created.to_string()[..10].to_owned()
}

/// Makes a report of `dataset` from `template` through the Thing: the job, ended.
async fn made(client: &TestClient, template: &str, dataset: &str) -> Value {
    let body = json!({ "template": template, "dataset": dataset });
    let job = asked(client, "/reports/make", body).await.unwrap();
    ended(client, job["id"].as_str().unwrap()).await
}

#[tokio::test(flavor = "multi_thread")]
async fn templates_are_listed_read_saved_changed_and_deleted() {
    let scratch = Scratch::new();
    let (client, _store, _) = bench(&scratch).await;
    let listed = || async { client.get("/reports/templates").await.json() };
    let names = |list: &Value| -> Vec<(String, bool)> {
        let list = list.as_array().unwrap();
        let one = |t: &Value| (t["name"].as_str().unwrap().to_owned(), t["stock"] == true);
        list.iter().map(one).collect()
    };
    let stocked = [
        ("A dataset's summary".to_owned(), true),
        ("Recognition's summary".to_owned(), true),
    ];
    assert_eq!(names(&listed().await), stocked);
    // Tetera's own, read.
    let recognition = asked(
        &client,
        "/reports/get_template",
        json!({ "name": "Recognition's summary" }),
    );
    assert_eq!(
        recognition.await.unwrap(),
        serde_json::to_value(&stock()[1]).unwrap()
    );
    // One of the user's, saved, read, and listed after Tetera's.
    let mine = json!({
        "name": "Mine",
        "summary": "Mine, first.",
        "title": "{name} in {project}",
        "blocks": [{ "kind": "heading", "text": "{date}", "level": 2 }, { "kind": "table", "artifact": "nuclei" }],
    });
    let first = asked(
        &client,
        "/reports/save_template",
        json!({ "template": mine }),
    )
    .await
    .unwrap();
    assert_eq!(
        (first["name"].as_str(), first["stock"].as_bool()),
        (Some("Mine"), Some(false))
    );
    assert_eq!(first["created"], first["changed"]);
    let read = asked(&client, "/reports/get_template", json!({ "name": "Mine" }))
        .await
        .unwrap();
    assert_eq!(read, mine);
    let list = listed().await;
    assert_eq!(names(&list).last(), Some(&("Mine".to_owned(), false)));
    assert_eq!(list[2]["summary"], "Mine, first.");
    // Changed: when it was first saved kept.
    let mut changed = mine.clone();
    changed["summary"] = json!("Mine, again.");
    let again = asked(
        &client,
        "/reports/save_template",
        json!({ "template": changed }),
    )
    .await
    .unwrap();
    assert_eq!(again["created"], first["created"]);
    assert_eq!(listed().await[2]["summary"], "Mine, again.");
    // Refused: Tetera's own name; what no dataset could show; a name that isn't one.
    let refused = |template: Value| {
        let client = &client;
        async move {
            asked(
                client,
                "/reports/save_template",
                json!({ "template": template }),
            )
            .await
            .unwrap_err()
        }
    };
    let mut theirs = mine.clone();
    theirs["name"] = json!("Recognition's summary");
    let said = refused(theirs).await;
    assert!(
        said.contains("is Tetera's own: save yours under another name"),
        "{said}"
    );
    let mut low = mine.clone();
    low["blocks"][0]["level"] = json!(1);
    assert!(refused(low).await.contains("a heading of level 1"));
    let mut unknown = mine.clone();
    unknown["title"] = json!("{nme}");
    assert!(refused(unknown).await.contains("no {nme}"));
    let mut spaced = mine.clone();
    spaced["name"] = json!(" Mine");
    assert!(refused(spaced).await.contains("a template's name"));
    assert_eq!(names(&listed().await).len(), 3);
    // Deleted; Tetera's own stays.
    let stays = asked(
        &client,
        "/reports/delete_template",
        json!({ "name": "A dataset's summary" }),
    );
    assert!(
        stays
            .await
            .unwrap_err()
            .contains("is Tetera's own, and stays")
    );
    asked(
        &client,
        "/reports/delete_template",
        json!({ "name": "Mine" }),
    )
    .await
    .unwrap();
    assert_eq!(names(&listed().await), stocked);
    let gone = asked(&client, "/reports/get_template", json!({ "name": "Mine" })).await;
    assert_eq!(gone.unwrap_err(), "not_found: no template named \"Mine\"");
    let gone = asked(
        &client,
        "/reports/delete_template",
        json!({ "name": "Mine" }),
    )
    .await;
    assert_eq!(gone.unwrap_err(), "not_found: no template named \"Mine\"");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dataset_s_summary_is_made_of_a_capture_and_holds_everything_it_shows() {
    let scratch = Scratch::new();
    let (client, store, _) = bench(&scratch).await;
    let capture = rgb(&store);
    let mine: Vec<Shape> = serde_json::from_value(json!([
        { "at": { "shape": "box", "x": 1.0, "y": 1.0, "width": 4.0, "height": 2.0 }, "label": "Here" },
    ]))
    .unwrap();
    let drawn = store
        .save_annotations(&capture, 0, mine, "0.1.0")
        .unwrap()
        .unwrap();
    let job = made(&client, "A dataset's summary", &capture).await;
    assert_eq!(job["state"], "succeeded", "{job}");
    let id = job["result"]["artifact"].as_str().unwrap();
    let info = store.artifact(id).unwrap();
    assert_eq!(
        (info.kind, info.dataset.as_str(), info.name.as_str()),
        (Kind::Report, capture.as_str(), "a result")
    );
    assert_eq!(info.summary, stock()[0].summary);
    assert_eq!(
        (info.maker.extension.as_deref(), info.maker.id.as_str()),
        (None, MAKER)
    );
    assert_eq!(
        info.maker.parameters,
        json!({ "template": "A dataset's summary" })
    );
    let page = page_of(&store, id).unwrap();
    assert_eq!(outside(&page), Vec::<String>::new());
    assert!(page.contains("<h1>a result</h1>"), "{page}");
    let said = format!(
        "Of project <em>p</em>, made on {}. Frames: 3.",
        made_on(&store, &capture)
    );
    assert!(page.contains(&said), "{page}");
    assert_eq!(sizes(&page), [[64, 48]]);
    assert!(page.contains("<caption>The shapes on frame 1, measured</caption>"));
    assert!(page.contains("<td>Here</td><td>box</td>"), "{page}");
    // Its shows: the user's shapes, as P4.10d keeps a report's.
    assert_eq!(info.about["shows"], json!([drawn.artifact]));
}

#[tokio::test(flavor = "multi_thread")]
async fn recognition_s_summary_shows_a_result_s_newest_artifacts_by_name_and_says_what_a_capture_hasn_t()
 {
    let scratch = Scratch::new();
    let (client, store, _) = bench(&scratch).await;
    let (result, [summary, found, nuclei]) = recognised(&store);
    let job = made(&client, "Recognition's summary", &result).await;
    assert_eq!(job["state"], "succeeded", "{job}");
    let id = job["result"]["artifact"].as_str().unwrap();
    let info = store.artifact(id).unwrap();
    assert_eq!(info.name, "What was found in a result");
    assert_eq!(info.about["shows"], json!([summary, found, nuclei]));
    let page = page_of(&store, id).unwrap();
    assert_eq!(outside(&page), Vec::<String>::new());
    // The extension's summary, its heading under the report's; the outlines over their frame;
    // the areas charted; the newer table.
    assert!(
        page.contains("<h3>Found</h3>\n<p>Three <em>nuclei</em>.</p>"),
        "{page}"
    );
    assert!(page.contains("<svg class=\"marks\" viewBox=\"0 0 64 48\""));
    assert!(page.contains("aria-label=\"nuclei: area\""));
    assert!(page.contains("<caption>nuclei"));
    assert_eq!(sizes(&page), [[64, 48]]);
    // Of a capture, which has none of them: each block a line saying so, and made all the same.
    let capture = rgb(&store);
    let job = made(&client, "Recognition's summary", &capture).await;
    assert_eq!(job["state"], "succeeded", "{job}");
    let page = page_of(&store, job["result"]["artifact"].as_str().unwrap()).unwrap();
    for name in ["summary", "outlines", "nuclei"] {
        let line = format!("<p>No artifact here is named <em>{name}</em>.</p>");
        assert!(page.contains(&line), "{name}: {page}");
    }
    assert_eq!(page.matches("No artifact here is named").count(), 4);
    assert_eq!(outside(&page), Vec::<String>::new());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_report_stopped_at_any_block_keeps_nothing() {
    let scratch = Scratch::new();
    let (_client, store, _) = bench(&scratch).await;
    let (result, _) = recognised(&store);
    let info = store.dataset(&result).unwrap();
    let lab = Lab::new();
    let template = &stock()[1];
    // Told before each block, and once made: 0, ⅕, …, 1.
    let mut said: Vec<(f64, String)> = Vec::new();
    make(lab.rig(&store), template, &info, &mut |done, message| {
        said.push((done, message.to_owned()));
        Ok(())
    })
    .unwrap();
    let dones: Vec<f64> = said.iter().map(|(d, _)| *d).collect();
    assert_eq!(dones, [0.0, 0.2, 0.4, 0.6, 0.8, 1.0]);
    assert_eq!(said[1].1, "block 2 of 5");
    assert_eq!(said[5].1, "made");
    assert_eq!(reports(&store, &result).len(), 1);
    // Stopped when told at each: none more kept.
    for stop in 0..said.len() {
        let mut k = 0;
        let stopped = make(lab.rig(&store), template, &info, &mut |_, _| {
            k += 1;
            match k > stop {
                true => Err(tetera_core::Error::cancelled("stopped")),
                false => Ok(()),
            }
        });
        assert_eq!(stopped.unwrap_err().kind(), ErrorKind::Cancelled, "{stop}");
        assert_eq!(reports(&store, &result).len(), 1, "{stop}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_report_cancelled_or_that_fails_keeps_nothing_and_what_isn_t_there_is_refused() {
    let scratch = Scratch::new();
    let (client, store, jobs) = bench(&scratch).await;
    let (result, _) = recognised(&store);
    // The one compute worker held by a job of the test's own, until it lets it go.
    let (release, held) = std::sync::mpsc::channel::<()>();
    let held = std::sync::Mutex::new(held);
    let blocker = jobs
        .submit(tetera_jobs::JobKind::Compute, "held", 0, move |_| {
            let _ = held.lock().unwrap().recv();
            Ok(Value::Null)
        })
        .unwrap();
    let body = json!({ "template": "Recognition's summary", "dataset": result });
    let job = asked(&client, "/reports/make", body).await.unwrap();
    assert_eq!(job["state"], "queued", "{job}");
    assert_eq!(job["name"], "report Recognition's summary");
    let job = job["id"].as_str().unwrap().to_owned();
    invoke(&client, "/jobs/cancel", json!({ "id": job })).await;
    release.send(()).unwrap();
    assert_eq!(ended(&client, &job).await["state"], "cancelled");
    assert_eq!(ended(&client, &blocker).await["state"], "succeeded");
    assert!(reports(&store, &result).is_empty());
    // A saved template whose block the dataset can't show: the job fails, and keeps nothing.
    let far = json!({ "name": "Far", "title": "t", "blocks": [{ "kind": "frame", "frame": 9 }] });
    asked(
        &client,
        "/reports/save_template",
        json!({ "template": far }),
    )
    .await
    .unwrap();
    let failed = made(&client, "Far", &result).await;
    assert_eq!(failed["state"], "failed", "{failed}");
    assert!(
        failed["error"].to_string().contains("there is no frame 9"),
        "{failed}"
    );
    assert!(reports(&store, &result).is_empty());
    // Refused at once.
    let refused = |template: &str, dataset: &str| {
        let body = json!({ "template": template, "dataset": dataset });
        let client = &client;
        async move { asked(client, "/reports/make", body).await.unwrap_err() }
    };
    assert_eq!(
        refused("Nope", &result).await,
        "not_found: no template named \"Nope\""
    );
    assert!(
        refused("Far", "no-such-dataset")
            .await
            .contains("no-such-dataset")
    );
}
