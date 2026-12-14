//! The `extensions` Thing and the upload route, over HTTP, across restarts.

use super::*;
use crate::instrument::tests::instrument;
use crate::server::{Options, Roots, build_from};
use crate::tests::{Scratch, invoke};
use serde_json::{Value, json};
use std::time::Duration;
use teta_wot::http::axum::http::Method;
use teta_wot::testing::TestClient;
use tetera_ext::Writer;

const ID: &str = "org.example.invert";

/// A package of `org.example.invert` at `version`, its README saying `readme`, its library
/// `ext-hello`'s, built by cargo once a run, so that a start loads it.
fn package(version: &str, readme: &str) -> Vec<u8> {
    let manifest = format!(
        r#"id = "{ID}"
name = "Invert"
publisher = "Example"
version = "{version}"
license = "MIT"
description = "Inverts an image's samples."
extension-api = "^1"
kind = "rust"
permissions = ["gpu"]

[provides]
nodes = ["hello.greet"]

[rust]
library = "lib/libinvert.so"
"#
    );
    let library = std::fs::read(libraries::library("ext-hello")).unwrap();
    let mut writer = Writer::new();
    writer
        .file("manifest.toml", manifest.as_bytes())
        .unwrap()
        .file("lib/libinvert.so", &library)
        .unwrap()
        .file("README.md", readme.as_bytes())
        .unwrap();
    writer.finish().unwrap()
}

/// A start: the server for a test instrument, its roots in `scratch`, its uploads limited to
/// `limit` bytes.
async fn start(scratch: &Scratch, limit: u64) -> TestClient {
    let roots = Roots::make(scratch.0.join("data"), scratch.0.join("scratch")).unwrap();
    let options = Options {
        upload_limit: limit,
        ..Options::default()
    };
    let service = build_from(Arc::new(instrument()), roots, options).unwrap();
    TestClient::start(service.into_inner()).await.unwrap()
}

/// Uploads `bytes`: the status and the answer.
async fn upload(client: &TestClient, bytes: Vec<u8>) -> (u16, Value) {
    let answer = client
        .request(
            Method::POST,
            PACKAGES,
            &[("content-type", "application/octet-stream")],
            Some(bytes),
        )
        .await;
    (answer.status.as_u16(), answer.json())
}

/// The names in the incoming folder.
fn incoming(scratch: &Scratch) -> Vec<String> {
    std::fs::read_dir(scratch.0.join("data/extensions/.incoming"))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect()
}

/// The status's `extensions` subsystem, once the status has read it.
async fn extensions_health(client: &TestClient) -> Value {
    for _ in 0..3_000 {
        let status = client.get("/status/status").await.json();
        if let Some(found) = status["subsystems"]
            .as_array()
            .and_then(|v| v.iter().find(|s| s["name"] == "extensions"))
        {
            return found.clone();
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the status never read the extensions");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_upload_installs_a_package_for_the_next_start() {
    let scratch = Scratch::new();
    let client = start(&scratch, UPLOAD_LIMIT).await;
    let bytes = package("1.2.3", "# Invert\n");
    let sha = tetera_ext::Package::read(std::io::Cursor::new(bytes.clone()))
        .unwrap()
        .sha256_hex();
    let (status, done) = upload(&client, bytes.clone()).await;
    assert_eq!(status, 200, "{done}");
    assert_eq!(
        done,
        json!({ "id": ID, "version": "1.2.3", "sha256": sha, "changed": true })
    );
    assert!(incoming(&scratch).is_empty());
    // This start loaded nothing; the next will load it.
    assert_eq!(client.get("/extensions/plan").await.json(), json!([]));
    let installed = client.get("/extensions/installed").await.json();
    assert_eq!(installed[0]["id"], ID);
    assert_eq!(
        installed[0]["state"],
        json!({ "version": "1.2.3", "sha256": sha, "enabled": true, "remove": false })
    );
    assert_eq!(
        installed[0]["next"],
        json!({ "version": "1.2.3", "does": "load", "why": null })
    );
    let about = &installed[0]["about"];
    assert_eq!(about["name"], "Invert");
    assert_eq!(about["kind"], "rust");
    assert_eq!(about["extension_api"], "^1");
    assert_eq!(about["nodes"], json!(["hello.greet"]));
    assert_eq!(about["permissions"], json!(["gpu"]));
    assert_eq!(
        client.get("/extensions/pending").await.json(),
        json!([{ "id": ID, "now": null, "next": { "version": "1.2.3", "does": "load", "why": null } }])
    );
    // A reason to restart, as the settings tell them (P4.11a).
    assert_eq!(
        client.get("/settings/settings").await.json()["restart_needed"],
        json!([{
            "what": "extension",
            "extension": ID,
            "why": format!("{ID} 1.2.3 is installed: it loads at the next start.")
        }])
    );
    // The same package again changes nothing.
    let (status, again) = upload(&client, bytes).await;
    assert_eq!((status, &again["changed"]), (200, &json!(false)), "{again}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restart_loads_it_and_a_removal_and_a_restart_remove_it() {
    let scratch = Scratch::new();
    let client = start(&scratch, UPLOAD_LIMIT).await;
    assert_eq!(upload(&client, package("1.2.3", "# Invert\n")).await.0, 200);
    assert_eq!(
        extensions_health(&client).await["reasons"],
        json!(["0 loaded"])
    );
    drop(client);

    let client = start(&scratch, UPLOAD_LIMIT).await;
    assert_eq!(
        client.get("/extensions/plan").await.json(),
        json!([{ "id": ID, "version": "1.2.3", "does": "load", "why": null }])
    );
    let health = extensions_health(&client).await;
    assert_eq!(
        (&health["level"], &health["reasons"]),
        (&json!("ok"), &json!(["1 loaded"]))
    );
    assert_eq!(client.get("/extensions/pending").await.json(), json!([]));
    let disabled = invoke(&client, "/extensions/disable", json!({ "id": ID })).await;
    assert_eq!(disabled["output"]["enabled"], false, "{disabled}");
    assert_eq!(
        client.get("/extensions/pending").await.json()[0]["next"]["does"],
        "disabled"
    );
    let enabled = invoke(&client, "/extensions/enable", json!({ "id": ID })).await;
    assert_eq!(enabled["output"]["enabled"], true, "{enabled}");
    let removed = invoke(&client, "/extensions/remove", json!({ "id": ID })).await;
    assert_eq!(removed["output"]["remove"], true, "{removed}");
    assert_eq!(
        client.get("/extensions/installed").await.json()[0]["next"]["does"],
        "removed"
    );
    drop(client);

    let client = start(&scratch, UPLOAD_LIMIT).await;
    assert_eq!(
        client.get("/extensions/plan").await.json()[0]["does"],
        "removed"
    );
    assert!(!scratch.0.join("data/extensions").join(ID).exists());
    drop(client);
    let client = start(&scratch, UPLOAD_LIMIT).await;
    assert_eq!(client.get("/extensions/plan").await.json(), json!([]));
    assert_eq!(client.get("/extensions/installed").await.json(), json!([]));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_refused_package_is_the_clients_error_with_why() {
    let scratch = Scratch::new();
    let client = start(&scratch, UPLOAD_LIMIT).await;
    let (status, refused) = upload(&client, b"not a zip at all".to_vec()).await;
    assert_eq!(status, 422, "{refused}");
    assert_eq!(refused["kind"], "invalid_argument");
    assert!(
        refused["error"]
            .as_str()
            .unwrap()
            .contains("the package is refused: the package isn't a zip"),
        "{refused}"
    );
    assert_eq!(upload(&client, package("1.2.3", "# Invert\n")).await.0, 200);
    let (status, conflict) = upload(&client, package("1.2.3", "# Rebuilt\n")).await;
    assert_eq!(status, 422, "{conflict}");
    assert!(
        conflict["error"]
            .as_str()
            .unwrap()
            .contains("installed from another package"),
        "{conflict}"
    );
    drop(client);
    let client = start(&scratch, UPLOAD_LIMIT).await;
    assert_eq!(upload(&client, package("1.3.0", "# Newer\n")).await.0, 200);
    // The version this start loaded, again: its folder is kept until the next start.
    let (status, busy) = upload(&client, package("1.2.3", "# Invert\n")).await;
    assert_eq!((status, &busy["kind"]), (409, &json!("busy")), "{busy}");
    assert!(incoming(&scratch).is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_package_past_the_limit_is_refused_and_kept_nowhere() {
    let scratch = Scratch::new();
    let bytes = package("1.2.3", "# Invert\n");
    let client = start(&scratch, bytes.len() as u64 - 1).await;
    let (status, refused) = upload(&client, bytes.clone()).await;
    assert_eq!(status, 413, "{refused}");
    assert_eq!(
        refused,
        json!({
            "kind": "too_large",
            "error": format!("the package is larger than {} bytes", bytes.len() - 1),
        })
    );
    assert!(incoming(&scratch).is_empty());
    assert_eq!(client.get("/extensions/installed").await.json(), json!([]));
    drop(client);
    // Exactly the limit is taken.
    let client = start(&scratch, bytes.len() as u64).await;
    assert_eq!(upload(&client, bytes).await.0, 200);
}

#[tokio::test(flavor = "multi_thread")]
async fn an_unknown_extension_is_not_found() {
    let scratch = Scratch::new();
    let client = start(&scratch, UPLOAD_LIMIT).await;
    for action in ["enable", "disable", "remove"] {
        let failed = invoke(
            &client,
            &format!("/extensions/{action}"),
            json!({ "id": "org.example.none" }),
        )
        .await;
        assert_eq!(failed["status"], "error", "{failed}");
        assert!(
            failed["error"].to_string().contains("not_found"),
            "{failed}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn an_extension_that_fails_to_load_degrades_the_status() {
    let scratch = Scratch::new();
    let client = start(&scratch, UPLOAD_LIMIT).await;
    assert_eq!(upload(&client, package("1.2.3", "# Invert\n")).await.0, 200);
    drop(client);
    let manifest = scratch
        .0
        .join("data/extensions")
        .join(ID)
        .join("1.2.3/manifest.toml");
    let text = std::fs::read_to_string(&manifest).unwrap();
    std::fs::write(&manifest, text.replace("\"^1\"", "\"^2\"")).unwrap();
    let client = start(&scratch, UPLOAD_LIMIT).await;
    let plan = client.get("/extensions/plan").await.json();
    assert_eq!(plan[0]["does"], "failed");
    assert!(
        plan[0]["why"]
            .as_str()
            .unwrap()
            .contains("needs the extension API ^2"),
        "{plan}"
    );
    let health = extensions_health(&client).await;
    assert_eq!(health["level"], "degraded", "{health}");
    assert_eq!(
        health["reasons"],
        json!([format!(
            "`{ID}` 1.2.3 failed to load: it needs the extension API ^2, and this Tetera offers 1.1.0"
        )])
    );
}

#[test]
fn the_subsystem_counts_what_loaded_and_names_what_failed() {
    let planned = |id: &str, outcome| tetera_ext::Planned {
        id: id.into(),
        state: Some(tetera_ext::State {
            version: "1.0.0".into(),
            sha256: String::new(),
            enabled: true,
            remove: false,
        }),
        manifest: None,
        panels: Vec::new(),
        outcome,
    };
    let plan = |extensions| tetera_ext::Plan { extensions };
    let health = crate::status::extensions(
        &plan(vec![
            planned("org.a.one", Outcome::Load),
            planned("org.a.two", Outcome::Disabled),
            planned("org.a.three", Outcome::Load),
        ]),
        &[],
    );
    assert_eq!(health.name, "extensions");
    assert_eq!(health.level, crate::status::Level::Ok);
    assert_eq!(health.reasons, ["2 loaded"]);
    let one = crate::status::extensions(&plan(vec![planned("org.a.one", Outcome::Load)]), &[]);
    assert_eq!(one.reasons, ["1 loaded"]);
    let failing = crate::status::extensions(
        &plan(vec![
            planned("org.a.one", Outcome::Load),
            planned("org.a.two", Outcome::Failed("its files are missing".into())),
            planned("org.a.three", Outcome::Removed),
        ]),
        &[],
    );
    assert_eq!(failing.level, crate::status::Level::Degraded);
    assert_eq!(
        failing.reasons,
        ["`org.a.two` 1.0.0 failed to load: its files are missing"]
    );

    // The workers: which run, and which fail too often (P2.04e).
    let worker = |id: &str, pid, failures| tetera_ext::worker::WorkerState {
        id: id.into(),
        pid,
        failures,
        last: Some("it crashed. The last it printed:\nTraceback".into()),
        cost: None,
    };
    let loads = plan(vec![planned("org.a.one", Outcome::Load)]);
    let health = |workers: &[_]| crate::status::extensions(&loads, workers);
    let fine = health(&[
        worker("org.a.one", Some(7), 2),
        worker("org.a.two", None, 0),
    ]);
    assert_eq!(fine.level, crate::status::Level::Ok);
    assert_eq!(
        fine.reasons,
        ["1 loaded", "`org.a.one`: its worker is running, process 7"]
    );
    let failing = health(&[worker("org.a.one", Some(7), 3)]);
    assert_eq!(failing.level, crate::status::Level::Degraded);
    assert_eq!(
        failing.reasons[1],
        "`org.a.one`: its worker failed 3 times in a minute, last as it crashed. The last it printed:"
    );
}

#[allow(
    dead_code,
    reason = "the tests take what they need of the loader's library builder"
)]
#[path = "../../../tetera-ext/src/tests/libraries.rs"]
pub(crate) mod libraries;

/// A package of crate `name`'s library as extension `id`, providing `hello.greet`.
fn library_package(name: &str, id: &str) -> Vec<u8> {
    let library = format!("lib/lib{}.so", name.replace('-', "_"));
    let manifest = std::fs::read_to_string(
        libraries::workspace().join("extensions/samples/rust/ext-hello/manifest.toml"),
    )
    .unwrap()
    .replace("org.tetera.samples.hello", id)
    .replace("lib/libext_hello.so", &library);
    let mut writer = Writer::new();
    writer
        .file("manifest.toml", manifest.as_bytes())
        .unwrap()
        .file(&library, &std::fs::read(libraries::library(name)).unwrap())
        .unwrap();
    writer.finish().unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_start_loads_ext_hello_and_a_library_of_another_abi_fails_while_the_server_goes_on() {
    let scratch = Scratch::new();
    let client = start(&scratch, UPLOAD_LIMIT).await;
    for (name, id) in [
        ("ext-hello", "org.tetera.samples.hello"),
        ("ext-fixture-abi2", "org.example.abi"),
    ] {
        let (status, done) = upload(&client, library_package(name, id)).await;
        assert_eq!(status, 200, "{done}");
    }
    drop(client);
    let client = start(&scratch, UPLOAD_LIMIT).await;
    let plan = client.get("/extensions/plan").await.json();
    assert_eq!(
        plan,
        json!([
            {
                "id": "org.example.abi", "version": "0.1.0", "does": "failed",
                "why": "its library is built for ABI 2, and this Tetera loads ABI 1",
            },
            { "id": "org.tetera.samples.hello", "version": "0.1.0", "does": "load", "why": null },
        ])
    );
    let health = extensions_health(&client).await;
    assert_eq!(
        (&health["level"], &health["reasons"]),
        (
            &json!("degraded"),
            &json!([
                "`org.example.abi` 0.1.0 failed to load: its library is built for ABI 2, and this Tetera loads ABI 1"
            ])
        )
    );
    // The server goes on.
    assert_eq!(client.get("/system/version").await.status, 200);
}

/// `ext-invert`'s package, as its manifest says.
fn invert_package() -> Vec<u8> {
    let manifest = std::fs::read_to_string(
        libraries::workspace().join("extensions/samples/rust/ext-invert/manifest.toml"),
    )
    .unwrap();
    let mut writer = Writer::new();
    writer
        .file("manifest.toml", manifest.as_bytes())
        .unwrap()
        .file(
            "lib/libext_invert.so",
            &std::fs::read(libraries::library("ext-invert")).unwrap(),
        )
        .unwrap();
    writer.finish().unwrap()
}

/// A raw dataset of three 64 × 48 frames in project `p`: its id.
fn raw_dataset(store: &tetera_store::Store) -> String {
    use tetera_core::frame::format::BayerPattern;
    let _ = store.create_project("p");
    let spec = tetera_store::DatasetSpec {
        name: "a scan".into(),
        kind: "scan".into(),
        format: tetera_core::PixelFormat::bayer16(BayerPattern::Rggb, 12).unwrap(),
        width: 64,
        height: 48,
        frames: 3,
        pixel_size_um: 0.5,
        interval_s: 0.0,
        z_step_um: None,
        instrument: json!({ "instrument": { "calibration": null } }),
    };
    let mut w = store.create_dataset("p", spec).unwrap();
    for t in 0..3_u64 {
        let sites = (0..64 * 48_u32)
            .map(|i| (200 + i % 64 * 30) as u16)
            .collect();
        let meta = tetera_core::frame::meta::FrameMeta {
            seq: t,
            ..Default::default()
        };
        w.append_samples(tetera_store::Samples::U16(sites), meta)
            .unwrap();
    }
    w.finish().unwrap().id
}

/// The mean of a preview's samples, decoded.
fn mean(preview: &tetera_acquire::preview::Preview) -> f64 {
    let image = tetera_imaging::jpeg::decode_rgb(&preview.jpeg).unwrap();
    image.data().iter().map(|&v| f64::from(v)).sum::<f64>() / image.data().len() as f64
}

#[tokio::test(flavor = "multi_thread")]
async fn ext_invert_runs_in_the_catalogue_a_batch_and_the_live_preview() {
    let scratch = Scratch::new();
    let client = start(&scratch, UPLOAD_LIMIT).await;
    assert_eq!(upload(&client, invert_package()).await.0, 200);
    drop(client);
    // A start, its instrument kept to watch its previews.
    let roots = Roots::make(scratch.0.join("data"), scratch.0.join("scratch")).unwrap();
    let instrument = Arc::new(instrument());
    let service = build_from(instrument.clone(), roots, Options::default()).unwrap();
    let store = service.store().clone();
    let client = TestClient::start(service.into_inner()).await.unwrap();

    // The catalogue says whose the node is.
    let catalogue = client.get("/pipeline/catalogue").await.json();
    let node = catalogue
        .as_array()
        .unwrap()
        .iter()
        .find(|d| d["id"] == "samples.invert")
        .expect("the extension's node in the catalogue")
        .clone();
    assert_eq!(
        node["extension"],
        json!({ "id": "org.tetera.samples.invert", "version": "0.1.0" })
    );

    // A batch: demosaicked, shown in 8 bits, inverted.
    let batch = json!({
        "name": "inverted",
        "inputs": { "raw": { "kind": "raw" } },
        "nodes": [
            { "id": "rgb", "node": "tetera.demosaic", "inputs": { "raw": "raw" } },
            { "id": "show", "node": "tetera.display",
              "params": { "levels": [{ "black": 0, "white": 4095 }] }, "inputs": { "image": "rgb.image" } },
            { "id": "invert", "node": "samples.invert", "inputs": { "image": "show.image" } }
        ],
        "outputs": { "shown": "invert.image" }
    });
    let saved = invoke(&client, "/pipeline/save_recipe", json!({ "recipe": batch })).await;
    assert_eq!(saved["status"], "completed", "{saved}");
    let dataset = raw_dataset(&store);
    let started = invoke(
        &client,
        "/pipeline/run",
        json!({ "dataset": dataset, "recipe": "inverted" }),
    )
    .await;
    let job = crate::tests::ended(&client, started["output"]["id"].as_str().unwrap()).await;
    assert_eq!(job["state"], "succeeded", "{job}");
    assert_eq!(job["result"]["frames"], 3);

    // Live: the preview's image inverted by a recipe the preview names.
    let view = json!({
        "name": "inverted_view",
        "inputs": { "image": { "kind": "image", "channels": 3, "sample": "u8" } },
        "nodes": [{ "id": "invert", "node": "samples.invert", "inputs": { "image": "image" } }],
        "outputs": { "image": "invert.image" }
    });
    let saved = invoke(&client, "/pipeline/save_recipe", json!({ "recipe": view })).await;
    assert_eq!(saved["status"], "completed", "{saved}");
    let watch = |recipe: Option<&str>| {
        let (tx, rx) = std::sync::mpsc::channel();
        let session = tetera_acquire::preview::Session::start_with(
            &instrument.bus,
            instrument.previews.clone(),
            instrument.registry(),
            tetera_acquire::PreviewParams {
                width: 64,
                height: 64,
                recipe: recipe.map(str::to_owned),
                ..tetera_acquire::PreviewParams::default()
            },
            move |p| {
                let _ = tx.send(p);
            },
        )
        .unwrap();
        session.set_recipes(Some(instrument.recipe_source()));
        (session, rx)
    };
    let (plain, plain_rx) = watch(None);
    let (inverted, inverted_rx) = watch(Some("inverted_view"));
    invoke(&client, "/camera/start_streaming", json!({})).await;
    let next = |rx: &std::sync::mpsc::Receiver<tetera_acquire::preview::Preview>,
                s: &tetera_acquire::preview::Session| {
        rx.recv_timeout(Duration::from_secs(30))
            .unwrap_or_else(|_| panic!("no preview: {:?}", s.last_error()))
    };
    let (a, b) = (
        mean(&next(&plain_rx, &plain)),
        mean(&next(&inverted_rx, &inverted)),
    );
    assert!((a + b - 255.0).abs() < 12.0, "plain {a}, inverted {b}");
    plain.stop();
    inverted.stop();
    invoke(&client, "/camera/stop_streaming", json!({})).await;
}

/// `ext-hello`'s package, with a panel and its picture; `node` is what the panel's button runs.
fn panel_package(node: &str) -> Vec<u8> {
    let manifest = std::fs::read_to_string(
        libraries::workspace().join("extensions/samples/rust/ext-hello/manifest.toml"),
    )
    .unwrap()
    .replace("[provides]", "[provides]\npanels = [\"hello.panel\"]");
    // As text, so that its fields are in this order.
    let panel = r#"{
        "id": "hello.panel", "title": "Hello", "tab": "live", "icon": "panels/hello.png",
        "form": { "type": "object", "properties": {
            "times": { "type": "integer", "default": 1 },
            "again": { "type": "boolean" },
            "name": { "type": "string" }
        }, "required": ["name"] },
        "actions": [{ "id": "greet", "label": "Greet", "node": "NODE" }],
        "results": [{ "title": "Greetings", "kind": "table" }]
    }"#
    .replace("NODE", node);
    let library = std::fs::read(libraries::library("ext-hello")).unwrap();
    let mut writer = Writer::new();
    for (name, bytes) in [
        ("manifest.toml", manifest.as_bytes()),
        ("lib/libext_hello.so", &library),
        ("panels/hello.panel.json", panel.as_bytes()),
        ("panels/hello.png", b"a picture"),
    ] {
        writer.file(name, bytes).unwrap();
    }
    writer.finish().unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_panel_is_checked_at_install_and_served_from_the_next_start() {
    const HELLO: &str = "org.tetera.samples.hello";
    let scratch = Scratch::new();
    let client = start(&scratch, UPLOAD_LIMIT).await;
    let (status, refused) = upload(&client, panel_package("tetera.crop")).await;
    assert_eq!(status, 422, "{refused}");
    let why = refused["error"].as_str().unwrap();
    let said = "panel `hello.panel`: action `greet`: its node `tetera.crop` isn't this extension's";
    assert!(why.contains(said), "{why}");
    assert_eq!(upload(&client, panel_package("hello.greet")).await.0, 200);
    let picture = format!("/api/v1/extensions/{HELLO}/pictures/panels/hello.png");
    assert_eq!(client.get("/extensions/panels").await.json(), json!([]));
    assert_eq!(client.get(&picture).await.status, 404);
    drop(client);

    let client = start(&scratch, UPLOAD_LIMIT).await;
    let panels = client.get("/extensions/panels").await.json();
    assert_eq!(
        panels,
        json!([{
            "extension": { "id": HELLO, "version": "0.1.0" },
            "id": "hello.panel", "title": "Hello", "summary": "", "tab": "live",
            "icon": picture,
            "form": { "type": "object", "properties": {
                "times": { "type": "integer", "default": 1 },
                "again": { "type": "boolean" },
                "name": { "type": "string" },
            }, "required": ["name"] },
            "actions": [{ "id": "greet", "label": "Greet", "summary": "",
                          "node": "hello.greet", "workflow": null }],
            "results": [{ "title": "Greetings", "kind": "table", "artifact": null }],
        }])
    );
    let fields = panels[0]["form"]["properties"].as_object().unwrap();
    let fields: Vec<_> = fields.keys().collect();
    assert_eq!(fields, ["times", "again", "name"], "in the panel's order");
    let served = client.get(&picture).await;
    assert_eq!(
        (served.status.as_u16(), &served.body[..]),
        (200, &b"a picture"[..])
    );
    assert_eq!(served.headers["content-type"], "image/png");
    assert_eq!(served.headers["x-content-type-options"], "nosniff");
    for other in [
        "manifest.toml",
        "panels/hello.panel.json",
        "panels/..%2Fmanifest.toml",
    ] {
        let path = format!("/api/v1/extensions/{HELLO}/pictures/{other}");
        assert_eq!(client.get(&path).await.status, 404, "{other}");
    }
    invoke(&client, "/extensions/disable", json!({ "id": HELLO })).await;
    let panels = client.get("/extensions/panels").await.json();
    assert_eq!(panels.as_array().unwrap().len(), 1, "until the next start");
    drop(client);
    let client = start(&scratch, UPLOAD_LIMIT).await;
    assert_eq!(client.get("/extensions/panels").await.json(), json!([]));
    assert_eq!(client.get(&picture).await.status, 404);
}

mod acts;
