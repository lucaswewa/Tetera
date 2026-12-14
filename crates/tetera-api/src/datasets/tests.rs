//! Exports over HTTP: an OME-TIFF and a PNG as compute jobs, listed with the dataset's files
//! and downloaded whole; what can't be exported or downloaded refused; a queued export
//! cancelled through the `jobs` Thing, leaving nothing. And artifacts (P2.07a), listed and
//! downloaded.

use crate::JobsOptions;
use crate::instrument::tests::instrument;
use crate::server::{Roots, build_with};
use crate::tests::{Scratch, ended, invoke};
use serde_json::{Value, json};
use std::sync::Arc;
use teta_wot::testing::TestClient;
use tetera_core::PixelFormat;
use tetera_core::frame::meta::FrameMeta;
use tetera_jobs::{JobKind, JobService};
use tetera_store::export::{png, tiff};
use tetera_store::{DatasetSpec, Maker, NewArtifact, Pixels, Samples, Store};

/// The server on the test's own roots, one compute job at a time: its client, its store and
/// its job service.
pub(crate) async fn bench(scratch: &Scratch) -> (TestClient, Arc<Store>, Arc<JobService>) {
    let roots = Roots::make(scratch.0.join("data"), scratch.0.join("scratch")).unwrap();
    let service = build_with(
        Arc::new(instrument()),
        roots,
        &JobsOptions {
            compute_workers: 1,
            ..JobsOptions::default()
        },
    )
    .unwrap();
    let (store, jobs) = (service.store().clone(), service.jobs().clone());
    (
        TestClient::start(service.into_inner()).await.unwrap(),
        store,
        jobs,
    )
}

/// An RGB dataset of three 64 × 48 frames in project `p`: its id.
pub(crate) fn rgb(store: &Store) -> String {
    let _ = store.create_project("p");
    let spec = DatasetSpec {
        name: "a result".into(),
        kind: "capture".into(),
        format: PixelFormat::Rgb8,
        width: 64,
        height: 48,
        frames: 3,
        pixel_size_um: 0.5,
        interval_s: 0.0,
        z_step_um: None,
        instrument: json!({}),
    };
    let mut w = store.create_dataset("p", spec).unwrap();
    for t in 0..3u8 {
        let samples = (0..64 * 48 * 3).map(|i| (i % 251) as u8 ^ t).collect();
        w.append_samples(Samples::U8(samples), FrameMeta::default())
            .unwrap();
    }
    w.finish().unwrap().id
}

/// Exports `body` through `datasets/export` and waits for its job: the job, ended.
async fn export(client: &TestClient, body: Value) -> Value {
    let started = invoke(client, "/datasets/export", body).await;
    assert_eq!(started["status"], "completed", "{started}");
    let job = &started["output"];
    assert_eq!(job["kind"], "compute", "{job}");
    ended(client, job["id"].as_str().unwrap()).await
}

#[tokio::test(flavor = "multi_thread")]
async fn an_export_is_a_job_listed_with_the_files_and_downloaded_whole() {
    let scratch = Scratch::new();
    let (client, store, _) = bench(&scratch).await;
    let id = rgb(&store);
    // An OME-TIFF of every frame.
    let job = export(&client, json!({ "id": id, "format": "ome_tiff" })).await;
    assert_eq!(job["state"], "succeeded", "{job}");
    assert_eq!(job["name"], "export image.ome.tif");
    let file = &job["result"]["file"];
    assert_eq!(file["path"], "exports/image.ome.tif");
    let download = job["result"]["download"].as_str().unwrap();
    assert_eq!(
        download,
        format!("/api/v1/datasets/{id}/files/exports/image.ome.tif")
    );
    let got = invoke(&client, "/datasets/get", json!({ "id": id })).await["output"].clone();
    assert!(
        got["files"].as_array().unwrap().iter().any(|f| f == file),
        "{got}"
    );
    let answer = client.get(download).await;
    assert_eq!(answer.status, 200);
    assert_eq!(answer.header("content-type"), Some("image/tiff"));
    assert_eq!(
        answer.header("content-length").map(str::to_string),
        Some(file["bytes"].to_string())
    );
    assert_eq!(
        answer.header("content-disposition"),
        Some("attachment; filename=\"image.ome.tif\"")
    );
    let on_disk = store.file_path(&id, "exports/image.ome.tif").unwrap();
    assert_eq!(&answer.body[..], &std::fs::read(&on_disk).unwrap()[..]);
    let copy = scratch.0.join("downloaded.ome.tif");
    std::fs::write(&copy, &answer.body).unwrap();
    let mut r = tiff::TiffReader::open(&copy).unwrap();
    assert_eq!(r.pages.len(), 3);
    assert_eq!(
        r.read(2).unwrap(),
        store.read(&id).unwrap().read(2).unwrap()
    );
    assert!(
        r.pages[0]
            .description
            .as_deref()
            .unwrap()
            .contains("SizeT=\"3\"")
    );
    // A PNG of frame 1.
    let job = export(&client, json!({ "id": id, "format": "png", "frame": 1 })).await;
    assert_eq!(job["state"], "succeeded", "{job}");
    let answer = client
        .get(job["result"]["download"].as_str().unwrap())
        .await;
    assert_eq!(answer.header("content-type"), Some("image/png"));
    let back = png::decode(&answer.body).unwrap();
    assert_eq!(back.samples, store.read(&id).unwrap().read(1).unwrap());
}

#[tokio::test(flavor = "multi_thread")]
async fn what_cant_be_exported_or_downloaded_is_refused() {
    let scratch = Scratch::new();
    let (client, store, _) = bench(&scratch).await;
    let id = rgb(&store);
    for (body, says) in [
        (
            json!({ "id": "nothing", "format": "ome_tiff" }),
            "no dataset",
        ),
        (
            json!({ "id": id, "format": "tiff", "frame": 3 }),
            "frame 3 of a dataset of 3",
        ),
    ] {
        let refused = invoke(&client, "/datasets/export", body.clone()).await;
        assert_eq!(refused["status"], "error", "{body}: {refused}");
        assert!(refused["error"].to_string().contains(says), "{refused}");
    }
    let refused = client
        .post_json(
            "/datasets/export",
            Some(&json!({ "id": id, "format": "gif" })),
        )
        .await;
    assert_eq!(refused.status, 422, "an unknown format");
    // Files it doesn't list, a folder, and a dataset that isn't there.
    for path in [
        format!("/api/v1/datasets/{id}/files/exports/nothing.png"),
        format!("/api/v1/datasets/{id}/files/image.ome.zarr"),
        format!("/api/v1/datasets/{id}/files/exports/../metadata.json"),
        "/api/v1/datasets/nothing/files/metadata.json".to_string(),
    ] {
        assert_eq!(client.get(&path).await.status, 404, "{path}");
    }
    let listed = client
        .get(&format!("/api/v1/datasets/{id}/files/metadata.json"))
        .await;
    assert_eq!(listed.status, 200);
    assert_eq!(listed.header("content-type"), Some("application/json"));
    let thumbnail = client
        .get(&format!("/api/v1/datasets/{id}/files/thumbnail.jpg"))
        .await;
    assert_eq!(thumbnail.header("content-type"), Some("image/jpeg"));
    // A dataset being written: busy.
    let spec = store.read(&id).unwrap().metadata().spec.clone();
    let writing = store.create_dataset("p", spec).unwrap();
    let busy = client
        .get(&format!(
            "/api/v1/datasets/{}/files/metadata.json",
            writing.id()
        ))
        .await;
    assert_eq!(busy.status, 409);
    drop(writing);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_queued_export_is_cancelled_through_the_jobs_thing_leaving_nothing() {
    let scratch = Scratch::new();
    let (client, store, jobs) = bench(&scratch).await;
    let id = rgb(&store);
    // The one compute worker held by a job of the test's own, until it lets it go.
    let (release, held) = std::sync::mpsc::channel::<()>();
    let held = std::sync::Mutex::new(held);
    let blocker = jobs
        .submit(JobKind::Compute, "held", 0, move |_| {
            let _ = held.lock().unwrap().recv();
            Ok(Value::Null)
        })
        .unwrap();
    let started = invoke(
        &client,
        "/datasets/export",
        json!({ "id": id, "format": "ome_tiff" }),
    )
    .await;
    let job = started["output"]["id"].as_str().unwrap().to_string();
    assert_eq!(started["output"]["state"], "queued", "{started}");
    invoke(&client, "/jobs/cancel", json!({ "id": job })).await;
    release.send(()).unwrap();
    assert_eq!(ended(&client, &job).await["state"], "cancelled");
    assert_eq!(ended(&client, &blocker).await["state"], "succeeded");
    let files = store.files(&id).unwrap();
    assert!(files.iter().all(|f| f.kind != "export"), "{files:?}");
}

/// Keeps an artifact with dataset `id`, its `contents` as JSON and its `parts`.
pub(crate) fn keep(
    store: &Store,
    id: &str,
    name: &str,
    contents: Value,
    parts: Vec<Pixels>,
) -> tetera_store::ArtifactInfo {
    let new = json!({ "name": name, "summary": "As a test made it.", "contents": contents });
    let new: NewArtifact = serde_json::from_value(new).unwrap();
    let maker = Maker {
        extension: Some("org.example.cells".into()),
        version: "1.2.0".into(),
        id: "cells.count".into(),
        parameters: json!({ "least": 3 }),
    };
    let mut w = store.create_artifact(id, new, maker, None).unwrap();
    for (n, part) in parts.into_iter().enumerate() {
        w.pixels(n as u32, part).unwrap();
    }
    w.finish().unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_datasets_artifacts_are_listed_with_their_makers_and_downloaded() {
    let scratch = Scratch::new();
    let (client, store, _) = bench(&scratch).await;
    let id = rgb(&store);
    let none = invoke(&client, "/datasets/artifacts", json!({ "id": id })).await;
    assert_eq!(none["output"], json!([]), "{none}");
    let table = json!({
        "kind": "table",
        "columns": [{ "name": "area", "type": "number", "unit": "µm²" }],
        "rows": [[1.5], [2]],
    });
    let shapes = json!({ "kind": "annotations", "width": 64, "height": 48, "shapes": [] });
    let report = json!({ "kind": "report", "markdown": "# Cells\n" });
    let image = json!({
        "kind": "image", "width": 4, "height": 1, "channels": 1, "sample": "u8",
    });
    keep(&store, &id, "cells", table, vec![]);
    keep(&store, &id, "outlines", shapes, vec![]);
    keep(&store, &id, "text", report, vec![]);
    let pixels = vec![Pixels::U8(vec![1, 2, 3, 4])];
    let image = keep(&store, &id, "map", image, pixels);

    let listed = invoke(&client, "/datasets/artifacts", json!({ "id": id })).await;
    let listed = listed["output"].as_array().unwrap().clone();
    let of = |key: &str| {
        listed
            .iter()
            .map(|a| a["info"][key].clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(
        json!(of("name")),
        json!(["cells", "outlines", "text", "map"])
    );
    assert_eq!(
        json!(of("kind")),
        json!(["table", "annotations", "report", "image"])
    );
    assert_eq!(listed[0]["info"]["maker"]["extension"], "org.example.cells");
    assert_eq!(listed[0]["info"]["maker"]["parameters"]["least"], 3);
    assert_eq!(listed[0]["info"]["about"]["columns"][0]["unit"], "µm²");
    let mut bodies = Vec::new();
    for (n, kind) in [
        (0, "text/csv; charset=utf-8"),
        (1, "application/json"),
        (2, "text/markdown; charset=utf-8"),
    ] {
        let path = listed[n]["downloads"][0].as_str().unwrap();
        let answer = client.get(path).await;
        assert_eq!(answer.status, 200, "{path}");
        assert_eq!(answer.header("content-type"), Some(kind));
        bodies.push(String::from_utf8(answer.body.to_vec()).unwrap());
    }
    assert_eq!(bodies[0], "area\r\n1.5\r\n2\r\n");
    let shapes: Value = serde_json::from_str(&bodies[1]).unwrap();
    assert_eq!(shapes, json!({ "width": 64, "height": 48, "shapes": [] }));
    assert_eq!(bodies[2], "# Cells\n");
    // An image's files, from its folder's path.
    let folder = listed[3]["downloads"][0].as_str().unwrap();
    assert_eq!(client.get(folder).await.status, 404, "a folder");
    let array = client.get(&format!("{folder}/0/zarr.json")).await;
    assert_eq!(array.status, 200);
    let array: Value = serde_json::from_slice(&array.body).unwrap();
    assert_eq!(array["shape"], json!([1, 1, 4]));
    let chunk = client.get(&format!("{folder}/0/c/0/0/0")).await;
    assert_eq!(chunk.status, 200);
    let on_disk = store.file_path(&id, &format!("{}/0/c/0/0/0", image.files[0].path));
    assert_eq!(
        &chunk.body[..],
        &std::fs::read(on_disk.unwrap()).unwrap()[..]
    );
    for odd in [
        "/../artifact.json",
        "/%2e%2e/artifact.json",
        "/0/c/9/9/9",
        "/../../../../../../tetera.db",
    ] {
        assert_eq!(
            client.get(&format!("{folder}{odd}")).await.status,
            404,
            "{odd}"
        );
    }
    // Those of a dataset that isn't there.
    let refused = invoke(&client, "/datasets/artifacts", json!({ "id": "nothing" })).await;
    assert_eq!(refused["status"], "error", "{refused}");
}
