//! P4.08a over HTTP: each change an event; a dataset got without its frames, and its frames by
//! the page; a dataset and a project renamed, a project only while no job runs; and a project
//! deleted.

use super::DatasetsThing;
use super::tests::{bench, rgb};
use crate::tests::{Scratch, ended, invoke};
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;
use teta_wot::prelude::ThingRef;
use teta_wot::testing::TestClient;
use tetera_jobs::JobKind;

/// What `path` answers to `body`: its output, or why it was refused.
async fn asked(client: &TestClient, path: &str, body: Value) -> Result<Value, String> {
    let done = invoke(client, path, body).await;
    match done["status"].as_str() {
        Some("completed") => Ok(done["output"].clone()),
        _ => Err(done["error"]["detail"].as_str().unwrap().to_string()),
    }
}

/// Project `name`, as the property has it.
async fn project(client: &TestClient, name: &str) -> Value {
    let all = client.get("/datasets/projects").await.json();
    let one = all.as_array().unwrap().iter().find(|p| p["name"] == name);
    one.unwrap_or_else(|| panic!("{name}: {all}")).clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn each_change_is_an_event_whoever_made_it() {
    let scratch = Scratch::new();
    let (client, store, _) = bench(&scratch).await;
    let mut changes = client.events("/datasets/changed").await;
    let mut next = async || {
        let change = changes.next_within(Duration::from_secs(10)).await;
        change.expect("a change")
    };
    // Made by a page, then a dataset by whatever has the store.
    asked(&client, "/datasets/create_project", json!({ "name": "p" }))
        .await
        .unwrap();
    let p = |what: &str, dataset: Value| json!({ "what": what, "project": "p", "dataset": dataset, "source": null });
    assert_eq!(next().await, p("made", Value::Null));
    let id = rgb(&store);
    assert_eq!(next().await, p("made", json!(id)));
    assert_eq!(project(&client, "p").await["datasets"], 1);
    // An export's job.
    let export = json!({ "id": id, "format": "png" });
    let job = asked(&client, "/datasets/export", export).await.unwrap();
    assert_eq!(next().await, p("files", json!(id)));
    ended(&client, job["id"].as_str().unwrap()).await;
    let name = json!({ "id": id, "name": "mine" });
    let renamed = asked(&client, "/datasets/rename", name).await.unwrap();
    assert_eq!(renamed["name"], "mine");
    assert_eq!(next().await, p("renamed", json!(id)));
    asked(&client, "/datasets/delete", json!({ "id": id }))
        .await
        .unwrap();
    assert_eq!(next().await, p("deleted", json!(id)));
    // It follows the store until the server stops.
    let thing = client
        .runtime()
        .thing_ref::<DatasetsThing>("datasets")
        .expect("the datasets Thing");
    let thing = Arc::clone(ThingRef::thing(&thing));
    assert!(thing.following());
    client.stop().await;
    assert!(!thing.following());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dataset_is_got_without_its_frames_which_come_by_the_page() {
    let scratch = Scratch::new();
    let (client, store, _) = bench(&scratch).await;
    let id = rgb(&store);
    let got = asked(&client, "/datasets/get", json!({ "id": id }))
        .await
        .unwrap();
    assert_eq!(got["metadata"]["spec"]["frames"], 3);
    assert_eq!(got["info"]["frames"], 3);
    for of_each in ["frames", "names", "values"] {
        assert_eq!(got["metadata"].get(of_each), None, "{got}");
    }
    let frames = async |more: Value| {
        let mut body = json!({ "id": id });
        body.as_object_mut()
            .unwrap()
            .extend(more.as_object().unwrap().clone());
        let page = asked(&client, "/datasets/frames", body).await?;
        let each = page.as_array().unwrap().iter();
        Ok::<_, String>(
            each.map(|f| f["index"].as_u64().unwrap())
                .collect::<Vec<_>>(),
        )
    };
    assert_eq!(frames(json!({})).await.unwrap(), [0, 1, 2]);
    assert_eq!(frames(json!({ "count": 2 })).await.unwrap(), [0, 1]);
    assert_eq!(
        frames(json!({ "from": 2, "count": 1000 })).await.unwrap(),
        [2]
    );
    assert_eq!(frames(json!({ "from": 3 })).await.unwrap(), [0; 0]);
    for count in [0, 1001] {
        let why = frames(json!({ "count": count })).await.unwrap_err();
        assert!(why.contains("its count is 1 to 1000"), "{why}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_project_is_renamed_only_while_no_job_runs_or_waits_and_deleted_with_its_datasets() {
    let scratch = Scratch::new();
    let (client, store, jobs) = bench(&scratch).await;
    let id = rgb(&store);
    let p = project(&client, "p").await["id"].clone();
    let name = |name: &str| json!({ "id": p, "name": name });
    // One running, and one waiting for it.
    let wait = |ctx: &tetera_jobs::JobContext| {
        ctx.sleep(Duration::from_secs(60))?;
        Ok(Value::Null)
    };
    let running = jobs.submit(JobKind::Compute, "denoise", 0, wait).unwrap();
    let waiting = jobs.submit(JobKind::Compute, "stitch", 0, wait).unwrap();
    for (id, name_of) in [(&running, "denoise"), (&waiting, "stitch")] {
        let why = asked(&client, "/datasets/rename_project", name("q"))
            .await
            .unwrap_err();
        assert!(why.starts_with("busy: ") && why.contains(name_of), "{why}");
        jobs.cancel(id).unwrap();
        jobs.wait(id, Duration::from_secs(30)).unwrap();
    }
    let renamed = asked(&client, "/datasets/rename_project", name("q"))
        .await
        .unwrap();
    assert_eq!(
        (&renamed["name"], &renamed["datasets"]),
        (&json!("q"), &json!(1))
    );
    let listed = asked(&client, "/datasets/list", json!({ "project": "q" }))
        .await
        .unwrap();
    assert_eq!(listed[0]["id"], id.as_str());
    let thumbnail = format!("/api/v1/datasets/{id}/thumbnail.jpg");
    assert_eq!(
        client.get(&thumbnail).await.status,
        200,
        "at its address still"
    );
    let why = asked(&client, "/datasets/rename_project", name("a/b"))
        .await
        .unwrap_err();
    assert!(
        why.starts_with("invalid_argument: a project's name"),
        "{why}"
    );

    asked(&client, "/datasets/delete_project", json!({ "id": p }))
        .await
        .unwrap();
    assert_eq!(client.get("/datasets/projects").await.json(), json!([]));
    assert_eq!(client.get(&thumbnail).await.status, 404);
}
