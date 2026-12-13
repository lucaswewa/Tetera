//! The `pipeline` Thing over HTTP: the catalogue and the recipes; a recipe checked, saved,
//! changed and deleted, Tetera's own kept; a saved recipe run on a dataset as a compute job,
//! then reused; a queued run cancelled through the `jobs` Thing, leaving nothing; the saved
//! recipes after a restart; and what it refuses at once.

use crate::JobsOptions;
use crate::instrument::tests::instrument;
use crate::server::{Roots, build_with};
use crate::tests::{Scratch, ended, invoke};
use serde_json::{Value, json};
use std::sync::Arc;
use teta_wot::testing::TestClient;
use tetera_core::PixelFormat;
use tetera_core::frame::format::BayerPattern;
use tetera_core::frame::meta::FrameMeta;
use tetera_jobs::{JobKind, JobService};
use tetera_store::{DatasetSpec, Samples, Store};

/// The server on the test's own roots, one compute job at a time: its client, its store and
/// its job service.
async fn bench(scratch: &Scratch) -> (TestClient, Arc<Store>, Arc<JobService>) {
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
    let client = TestClient::start(service.into_inner()).await.unwrap();
    (client, store, jobs)
}

/// A raw dataset of three 64 × 48 frames in project `p`: its id.
fn raw(store: &Store) -> String {
    let _ = store.create_project("p");
    let spec = DatasetSpec {
        name: "a scan".into(),
        kind: "scan".into(),
        format: PixelFormat::bayer16(BayerPattern::Rggb, 12).unwrap(),
        width: 64,
        height: 48,
        frames: 3,
        pixel_size_um: 0.5,
        interval_s: 0.0,
        z_step_um: None,
        instrument: json!({ "instrument": { "calibration": null } }),
    };
    let mut w = store.create_dataset("p", spec).unwrap();
    for t in 0..3u64 {
        let sites = (0..64 * 48u32)
            .map(|i| (200 + (i % 64) * 30 + (i / 64) * 20 + t as u32 * 40) as u16)
            .collect();
        w.append_samples(
            Samples::U16(sites),
            FrameMeta {
                seq: t,
                ..FrameMeta::default()
            },
        )
        .unwrap();
    }
    w.finish().unwrap().id
}

/// Demosaicked, smoothed and shown in 8 bits: it takes no master.
fn smoothed(sigma_range: f64) -> Value {
    json!({
        "name": "smoothed",
        "summary": "Demosaicked, smoothed, shown.",
        "inputs": { "raw": { "kind": "raw" } },
        "nodes": [
            { "id": "rgb", "node": "tetera.demosaic", "inputs": { "raw": "raw" } },
            { "id": "smooth", "node": "tetera.bilateral",
              "params": { "sigma_spatial": 1.0, "sigma_range": sigma_range },
              "inputs": { "image": "rgb.image" } },
            { "id": "show", "node": "tetera.display",
              "params": { "levels": [{ "black": 0, "white": 4095 }] },
              "inputs": { "image": "smooth.image" } }
        ],
        "outputs": { "shown": "show.image" }
    })
}

fn names(recipes: &Value) -> Vec<(String, bool)> {
    recipes
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            (
                r["name"].as_str().unwrap().into(),
                r["stock"].as_bool().unwrap(),
            )
        })
        .collect()
}

fn stock() -> Vec<(String, bool)> {
    [
        "live chain",
        "crop and measure",
        "denoise",
        "denoise and colour",
        "raw-to-colour",
    ]
    .map(|n| (n.to_string(), true))
    .to_vec()
}

#[tokio::test(flavor = "multi_thread")]
async fn the_catalogue_and_tetera_s_own_recipes() {
    let scratch = Scratch::new();
    let (client, _, _) = bench(&scratch).await;
    let catalogue = client.get("/pipeline/catalogue").await.json();
    let ids: Vec<&str> = catalogue
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["id"].as_str().unwrap())
        .collect();
    for node in [
        "tetera.dark",
        "tetera.demosaic",
        "tetera.bilateral",
        "tetera.colour",
    ] {
        assert!(ids.contains(&node), "{node}: {ids:?}");
    }
    // Typed in the OpenAPI document: each entry's descriptor, and why it is unavailable.
    let doc = client.get("/openapi.json").await.json();
    let schemas = &doc["components"]["schemas"];
    let value = &schemas["pipeline_catalogue_value"];
    assert_eq!(value["type"], "array", "{value}");
    let entry = match value["items"]["$ref"].as_str() {
        Some(r) => &schemas[r.trim_start_matches("#/components/schemas/")],
        None => &value["items"],
    };
    for field in [
        "id",
        "version",
        "inputs",
        "outputs",
        "parameters",
        "unavailable",
    ] {
        assert!(entry["properties"].get(field).is_some(), "{field}: {entry}");
    }
    let recipes = client.get("/pipeline/recipes").await.json();
    assert_eq!(names(&recipes), stock());
    assert!(
        recipes[3]["summary"]
            .as_str()
            .unwrap()
            .contains("bilateral")
    );
    let got = invoke(
        &client,
        "/pipeline/get_recipe",
        json!({ "name": "denoise and colour" }),
    )
    .await;
    assert_eq!(got["output"]["nodes"].as_array().unwrap().len(), 4, "{got}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_recipe_is_checked_saved_changed_and_deleted_and_kept_across_a_restart() {
    let scratch = Scratch::new();
    {
        let (client, _, _) = bench(&scratch).await;
        // Checked: none for a good recipe; each problem, where and what, for a bad one.
        let fine = invoke(
            &client,
            "/pipeline/check",
            json!({ "recipe": smoothed(150.0) }),
        )
        .await;
        assert_eq!(fine["output"], json!([]), "{fine}");
        let mut bad = smoothed(150.0);
        bad["nodes"][1]["inputs"]["image"] = json!("rgb.nothing");
        bad["nodes"][2]["node"] = json!("tetera.nothing");
        let problems = invoke(&client, "/pipeline/check", json!({ "recipe": bad })).await;
        let problems = problems["output"].as_array().unwrap().clone();
        assert_eq!(problems.len(), 2, "{problems:?}");
        assert!(
            problems
                .iter()
                .all(|p| p["at"].is_string() && p["message"].is_string())
        );
        // Each placed by structure: the node it names, and the input nothing real feeds.
        let places: Vec<&Value> = problems.iter().map(|p| &p["place"]).collect();
        assert_eq!(
            places,
            [
                &json!({ "kind": "node", "node": "show" }),
                &json!({ "kind": "port", "node": "smooth", "port": "image" }),
            ]
        );
        // A parameter, pointed at.
        let mut wrong = smoothed(150.0);
        wrong["nodes"][2]["params"]["levels"][0]["white"] = json!(-1);
        let problems = invoke(&client, "/pipeline/check", json!({ "recipe": wrong })).await;
        assert_eq!(
            problems["output"][0]["place"],
            json!({ "kind": "parameters", "node": "show", "pointer": "/levels/0/white" }),
            "{problems}"
        );
        // Saved: a recipe with a problem refused, saying each (broken on purpose: a save that
        // didn't check took it).
        let refused = invoke(&client, "/pipeline/save_recipe", json!({ "recipe": bad })).await;
        assert_eq!(refused["status"], "error", "{refused}");
        assert!(
            refused["error"].to_string().contains("2 problems"),
            "{refused}"
        );
        let saved = invoke(
            &client,
            "/pipeline/save_recipe",
            json!({ "recipe": smoothed(150.0) }),
        )
        .await;
        let info = saved["output"].clone();
        assert_eq!(
            (info["name"].as_str(), info["stock"].as_bool()),
            (Some("smoothed"), Some(false)),
            "{saved}"
        );
        assert_eq!(info["created"], info["changed"]);
        // Changed: the same name, a new parameter; first saved when it was.
        let again = invoke(
            &client,
            "/pipeline/save_recipe",
            json!({ "recipe": smoothed(90.0) }),
        )
        .await;
        assert_eq!(again["output"]["created"], info["created"], "{again}");
        let got = invoke(
            &client,
            "/pipeline/get_recipe",
            json!({ "name": "smoothed" }),
        )
        .await;
        assert_eq!(
            got["output"]["nodes"][1]["params"]["sigma_range"], 90.0,
            "{got}"
        );
        let mut all = stock();
        all.push(("smoothed".into(), false));
        assert_eq!(names(&client.get("/pipeline/recipes").await.json()), all);
        // Tetera's own neither saved over nor deleted.
        let mut own = smoothed(150.0);
        own["name"] = json!("denoise");
        let refused = invoke(&client, "/pipeline/save_recipe", json!({ "recipe": own })).await;
        assert!(
            refused["error"].to_string().contains("Tetera's own"),
            "{refused}"
        );
        let refused = invoke(
            &client,
            "/pipeline/delete_recipe",
            json!({ "name": "denoise" }),
        )
        .await;
        assert!(
            refused["error"].to_string().contains("Tetera's own"),
            "{refused}"
        );
        let mut other = smoothed(150.0);
        other["name"] = json!("to go");
        invoke(&client, "/pipeline/save_recipe", json!({ "recipe": other })).await;
        let gone = invoke(
            &client,
            "/pipeline/delete_recipe",
            json!({ "name": "to go" }),
        )
        .await;
        assert_eq!(gone["status"], "completed", "{gone}");
        let none = invoke(&client, "/pipeline/get_recipe", json!({ "name": "to go" })).await;
        assert!(none["error"].to_string().contains("not_found"), "{none}");
    }
    // After a restart, the saved one is still there, changed.
    let (client, _, _) = bench(&scratch).await;
    let mut all = stock();
    all.push(("smoothed".into(), false));
    assert_eq!(names(&client.get("/pipeline/recipes").await.json()), all);
    let got = invoke(
        &client,
        "/pipeline/get_recipe",
        json!({ "name": "smoothed" }),
    )
    .await;
    assert_eq!(
        got["output"]["nodes"][1]["params"]["sigma_range"], 90.0,
        "{got}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_saved_recipe_runs_on_a_dataset_as_a_job_and_again_is_reused() {
    let scratch = Scratch::new();
    let (client, store, _) = bench(&scratch).await;
    let dataset = raw(&store);
    invoke(
        &client,
        "/pipeline/save_recipe",
        json!({ "recipe": smoothed(150.0) }),
    )
    .await;
    let started = invoke(
        &client,
        "/pipeline/run",
        json!({ "dataset": dataset, "recipe": "smoothed", "tile": [16, 16] }),
    )
    .await;
    let job = &started["output"];
    assert_eq!(
        (job["kind"].as_str(), job["name"].as_str()),
        (Some("compute"), Some("batch smoothed")),
        "{started}"
    );
    assert!(job["vram"].as_u64().unwrap() > 0, "{job}");
    let job = ended(&client, job["id"].as_str().unwrap()).await;
    assert_eq!(job["state"], "succeeded", "{job}");
    assert_eq!(job["progress"], 1.0);
    assert_eq!(job["message"], "keeping the results");
    let first = job["result"].clone();
    assert_eq!(first["reused"], false);
    assert_eq!(first["frames"], 3);
    assert_eq!(first["provenance"]["tiles"], json!([16, 16]));
    let made = first["results"][0]["dataset"]["id"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        job["log"][0]["text"].as_str().unwrap().contains("made"),
        "{job}"
    );
    // The dataset's results, with their provenance.
    let results = invoke(&client, "/pipeline/results", json!({ "dataset": dataset })).await;
    let results = results["output"].as_array().unwrap().clone();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0]["output"], "shown");
    assert_eq!(results[0]["dataset"]["id"], made.as_str());
    assert_eq!(results[0]["provenance"], first["provenance"]);
    // Again, in whole frames: the same recipe and inputs, reused.
    let started = invoke(
        &client,
        "/pipeline/run",
        json!({ "dataset": dataset, "recipe": "smoothed", "whole": true }),
    )
    .await;
    let job = ended(&client, started["output"]["id"].as_str().unwrap()).await;
    assert_eq!(job["result"]["reused"], true, "{job}");
    assert_eq!(job["result"]["results"][0]["dataset"]["id"], made.as_str());
    assert_eq!(
        job["result"]["provenance"], first["provenance"],
        "the run's that made it"
    );
    assert!(
        job["log"][0]["text"].as_str().unwrap().contains("reused"),
        "{job}"
    );
    // A stock recipe runs as well; this one takes RGB, which the dataset's frames aren't.
    let refused = invoke(
        &client,
        "/pipeline/run",
        json!({ "dataset": dataset, "recipe": "denoise" }),
    )
    .await;
    assert!(
        refused["error"].to_string().contains("raw frame"),
        "{refused}"
    );
    assert_eq!(store.results(&dataset).unwrap().len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_queued_run_is_cancelled_through_the_jobs_thing_leaving_nothing() {
    let scratch = Scratch::new();
    let (client, store, jobs) = bench(&scratch).await;
    let dataset = raw(&store);
    invoke(
        &client,
        "/pipeline/save_recipe",
        json!({ "recipe": smoothed(150.0) }),
    )
    .await;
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
        "/pipeline/run",
        json!({ "dataset": dataset, "recipe": "smoothed" }),
    )
    .await;
    let id = started["output"]["id"].as_str().unwrap().to_string();
    assert_eq!(started["output"]["state"], "queued", "{started}");
    let cancelled = invoke(&client, "/jobs/cancel", json!({ "id": id })).await;
    assert_eq!(cancelled["status"], "completed", "{cancelled}");
    release.send(()).unwrap();
    let job = ended(&client, &id).await;
    assert_eq!(job["state"], "cancelled", "{job}");
    assert_eq!(ended(&client, &blocker).await["state"], "succeeded");
    assert!(store.results(&dataset).unwrap().is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn what_a_run_cant_do_is_refused_at_once() {
    let scratch = Scratch::new();
    let (client, store, _) = bench(&scratch).await;
    let dataset = raw(&store);
    let recent = || jobs_count(&client);
    let before = recent().await;
    for (body, says) in [
        (
            json!({ "dataset": "nothing", "recipe": "denoise and colour" }),
            "no dataset",
        ),
        (
            json!({ "dataset": dataset, "recipe": "nothing" }),
            "no recipe named",
        ),
        // The dataset names no calibration, and the recipe takes a dark.
        (
            json!({ "dataset": dataset, "recipe": "denoise and colour" }),
            "calibration has none",
        ),
        (
            json!({ "dataset": dataset, "recipe": "live chain", "tile": [0, 8] }),
            "takes `dark`",
        ),
    ] {
        let refused = invoke(&client, "/pipeline/run", body.clone()).await;
        assert_eq!(refused["status"], "error", "{body}: {refused}");
        assert!(
            refused["error"].to_string().contains(says),
            "{body}: {refused}"
        );
    }
    assert_eq!(recent().await, before, "no job queued");
}

/// The jobs the `jobs` Thing has in its history.
async fn jobs_count(client: &TestClient) -> usize {
    invoke(client, "/jobs/list", json!({ "limit": 100 })).await["output"]
        .as_array()
        .map_or(0, Vec::len)
}
