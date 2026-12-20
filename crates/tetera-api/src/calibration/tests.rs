//! The `calibration` Thing over HTTP, on a small instrument on the CPU: each routine a job
//! making the objective's next version, the steps saying what is done, the version chosen,
//! the objective changed; datasets and the preview taking the current set; and refusals.
//! Beside a camera that isn't the simulator's, the light set by hand and the slide moved by
//! hand (P5.04a). The pixel on the simulator's checkerboard, and beside a camera the stage
//! doesn't move, the checkerboard asked for (P5.04b).

use crate::instrument::{Instrument, ObjectivesConfig, SensorSize, SimulatorConfig};
use crate::tests::{Scratch, ended, invoke, serve};
use serde_json::{Value, json};

/// Runs `action` with `body` as a job, and waits for it: the job, ended.
async fn job(client: &teta_wot::testing::TestClient, action: &str, body: Value) -> Value {
    let started = invoke(client, &format!("/calibration/{action}"), body).await;
    assert_eq!(started["status"], "completed", "{action}: {started}");
    ended(client, started["output"]["id"].as_str().unwrap()).await
}

fn done(steps: &Value) -> Vec<bool> {
    steps
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["done"].as_bool().unwrap())
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn each_routine_makes_the_next_version_which_the_preview_and_datasets_take() {
    let _cpu = crate::tests::CPU.write().await;
    let scratch = Scratch::new();
    let instrument = Instrument::new(
        &SimulatorConfig {
            gpu: false,
            sensor: SensorSize::Small,
            ..SimulatorConfig::default()
        },
        &ObjectivesConfig::default(),
    )
    .unwrap();
    let (client, instrument) = serve(&scratch, instrument).await;
    let steps = client.get("/calibration/steps").await.json();
    assert_eq!(done(&steps), [false; 4], "{steps}");
    assert_eq!(steps[0]["action"], "calibration/dark");
    assert_eq!(client.get("/calibration/current").await.json(), Value::Null);
    let nominal = instrument.pixel_size_um();
    // The exposure first: the blank field about half full scale.
    assert_eq!(
        client
            .put_json("/camera/exposure", &json!(5.0))
            .await
            .status,
        201
    );
    let dark = job(&client, "dark", json!({"frames": 2})).await;
    assert_eq!(dark["state"], "succeeded", "{dark}");
    assert_eq!(dark["result"]["version"], 1);
    assert_eq!(dark["result"]["objective"], "20x");
    // The instrument gives its sets, and the store of them a batch reads (P1.19a).
    let sets = instrument.calibration().expect("attached by the server");
    assert_eq!(
        sets.store().current("20x").unwrap().map(|s| s.version),
        Some(1)
    );
    assert_eq!(
        dark["result"]["result"].as_array().unwrap().len(),
        4,
        "the live view's, and each of the camera's 3 modes at its deepest bits, 12"
    );
    assert_eq!(
        done(&client.get("/calibration/steps").await.json()),
        [true, false, false, false]
    );
    // The preview's calibration: the dark, for 20×.
    let source = instrument.calibration_source();
    let live = source().expect("20×'s calibration");
    assert_eq!(
        (live.name.as_str(), live.darks.darks().len()),
        ("20x v1", 4)
    );
    // The flat, on the blank field.
    invoke(&client, "/simulation/unload", json!({})).await;
    let flat = job(&client, "flat", json!({"frames": 2})).await;
    assert_eq!(
        (flat["state"].clone(), flat["result"]["version"].clone()),
        (json!("succeeded"), json!(2)),
        "{flat}"
    );
    // The stage moved the slide for its second place: the simulator draws it where it is.
    assert_eq!(flat["result"]["result"]["by_hand"], false, "{flat}");
    assert!(
        flat["result"]["result"]["uniformity"]["corrected"][1]
            .as_f64()
            .unwrap()
            < 0.01
    );
    // The pixel, on the section in focus.
    invoke(&client, "/simulation/load", json!({"seed": 7})).await;
    let pixel = job(&client, "pixel_size", json!({})).await;
    assert_eq!(pixel["state"], "succeeded", "{pixel}");
    let truth = client.get("/simulation/truths").await.json();
    let twenty = truth["objectives"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["name"] == "20x")
        .unwrap()["pixel_um"]
        .as_f64()
        .unwrap();
    let found = pixel["result"]["result"]["pixel_um"].as_f64().unwrap();
    assert!(
        (found / twenty - 1.0).abs() < 0.005,
        "{found} against {twenty}"
    );
    // The colour, on the chart.
    invoke(
        &client,
        "/simulation/load_target",
        json!({"kind": "colour_chart"}),
    )
    .await;
    let colour = job(&client, "colour", json!({"measured_um": 50.0})).await;
    assert_eq!(colour["state"], "succeeded", "{colour}");
    assert!(
        colour["result"]["result"]["ccm_error"]["mean"]
            .as_f64()
            .unwrap()
            <= 2.0
    );
    assert_eq!(colour["result"]["version"], 4);
    // Four versions, the newest current, every part in it, every step done.
    let sets = client.get("/calibration/sets").await.json();
    assert_eq!(sets.as_array().unwrap().len(), 4);
    let current = client.get("/calibration/current").await.json();
    assert_eq!(current["version"], 4);
    assert!(
        current["flat"].is_object()
            && current["geometry"].is_object()
            && current["colour"].is_object()
    );
    assert_eq!(current["darks"].as_array().unwrap().len(), 4);
    assert_eq!(
        done(&client.get("/calibration/steps").await.json()),
        [true; 4]
    );
    // Datasets take its pixel and name its version; the preview its colour.
    assert!((instrument.pixel_size_um() - found).abs() < 1e-12 && (found - nominal).abs() > 1e-4);
    assert_eq!(
        instrument.describe()["calibration"],
        json!({"objective": "20x", "version": 4})
    );
    // And record how the camera lies on the stage (P3.02b).
    assert_eq!(instrument.describe()["geometry"], current["geometry"]);
    let live = source().unwrap();
    assert_eq!(live.name, "20x v4");
    assert!(live.colour.is_some() && live.flat.is_some());
    // Version 2 chosen: no geometry, so the nominal pixel.
    let chosen = invoke(
        &client,
        "/calibration/choose",
        json!({"objective": "20x", "version": 2}),
    )
    .await;
    assert_eq!(chosen["output"]["version"], 2, "{chosen}");
    assert_eq!(source().unwrap().name, "20x v2");
    assert!((instrument.pixel_size_um() - nominal).abs() < 1e-12);
    assert_eq!(instrument.describe()["geometry"], Value::Null);
    assert_eq!(
        done(&client.get("/calibration/steps").await.json()),
        [true, true, false, false]
    );
    // Another objective: its own, none yet; back, 20×'s again.
    assert_eq!(
        client
            .put_json("/objective/fitted", &json!("10x"))
            .await
            .status,
        201
    );
    assert_eq!(client.get("/calibration/current").await.json(), Value::Null);
    assert!(source().is_none(), "10× has no calibration");
    let refused = job(&client, "flat", json!({})).await;
    assert_eq!(refused["state"], "failed", "no dark for 10×: {refused}");
    assert_eq!(
        client
            .put_json("/objective/fitted", &json!("20x"))
            .await
            .status,
        201
    );
    assert_eq!(source().unwrap().name, "20x v2");
    // The newest again.
    invoke(&client, "/calibration/choose", json!({"objective": "20x"})).await;
    assert_eq!(source().unwrap().name, "20x v4");
    // Without an objective, refused at once.
    invoke(&client, "/objective/remove", json!({})).await;
    for action in ["dark", "flat", "pixel_size", "colour"] {
        let r = invoke(&client, &format!("/calibration/{action}"), json!({})).await;
        assert_eq!(r["status"], "error", "{action}: {r}");
    }
    assert_eq!(client.get("/calibration/current").await.json(), Value::Null);
    let r = invoke(
        &client,
        "/calibration/choose",
        json!({"objective": "20x", "version": 9}),
    )
    .await;
    assert_eq!(r["status"], "error", "{r}");
    let r = invoke(&client, "/calibration/dark", json!({"frames": 0})).await;
    assert_eq!(r["status"], "error", "{r}");
    client.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn beside_a_real_camera_the_dark_must_be_dark_and_the_flat_takes_two_places_by_hand() {
    use crate::instrument::{CameraDriver, Devices};
    use std::time::Duration;
    use tetera_imaging::Mosaic;
    use tetera_imaging::correct::MasterDark;
    use tetera_store::calibration::Measurement;
    let _cpu = crate::tests::CPU.read().await;
    let scratch = Scratch::new();
    // The fake camera: a ramp about half full scale, whatever the light. At 8 bits it repeats
    // every 16 frames, so a flat of 16 is even, wherever it is taken.
    let instrument = Instrument::build(
        Devices {
            camera: CameraDriver::Fake,
            ..Devices::default()
        },
        &SimulatorConfig {
            gpu: false,
            ..SimulatorConfig::default()
        },
        &ObjectivesConfig::default(),
    )
    .unwrap();
    let (client, instrument) = serve(&scratch, instrument).await;
    assert_eq!(
        client.put_json("/camera/bit_depth", &json!(8)).await.status,
        201
    );
    let steps = client.get("/calibration/steps").await.json();
    assert!(
        steps[0]["first"].as_str().unwrap().contains("cap the lens"),
        "{steps}"
    );
    assert!(
        steps[1]["first"]
            .as_str()
            .unwrap()
            .contains("moved by hand"),
        "{steps}"
    );
    assert_eq!(steps[1]["second_place"], false);
    // The light only told to go off, the ramp still there: the dark refused, saying why.
    let lit = job(&client, "dark", json!({"frames": 2})).await;
    assert_eq!(lit["state"], "failed", "{lit}");
    assert!(
        lit.to_string()
            .contains("switch the light off, or cap the lens"),
        "{lit}"
    );
    assert_eq!(client.get("/calibration/current").await.json(), Value::Null);
    let r = invoke(&client, "/calibration/dark", json!({"configurations": []})).await;
    assert_eq!(r["status"], "error", "{r}");
    // A dark of the live view's, as the lens capped would give.
    let frame = instrument.camera.snap(Duration::from_secs(10)).unwrap();
    let config = instrument.camera.config();
    let layout = *Mosaic::from_frame(&frame).unwrap().layout();
    let sites = (layout.width * layout.height) as usize;
    let sets = instrument.calibration().expect("attached by the server");
    sets.record(
        "20x",
        Measurement::Darks(vec![(
            MasterDark {
                exposure: config.exposure,
                gain: config.gain,
                mode: config.mode,
                binning: config.binning,
                mosaic: Mosaic::new(layout, vec![0; sites]).unwrap(),
            },
            json!({"by": "the test, the lens capped"}),
        )]),
    )
    .unwrap();
    // A second place before the first: refused at once.
    let r = invoke(&client, "/calibration/flat", json!({"places": "second"})).await;
    assert_eq!(r["status"], "error", "{r}");
    // The first place: kept, no version made, the step's second next.
    let first = job(&client, "flat", json!({})).await;
    assert_eq!(first["state"], "succeeded", "{first}");
    assert_eq!(first["result"]["version"], Value::Null, "{first}");
    assert_eq!(first["result"]["result"]["place"], "first");
    let level = first["result"]["result"]["level"].as_f64().unwrap();
    assert!((level - 120.0 / 255.0).abs() < 1e-9, "{first}");
    let steps = client.get("/calibration/steps").await.json();
    assert_eq!(steps[1]["second_place"], true, "{steps}");
    assert!(
        steps[1]["first"].as_str().unwrap().contains("second place"),
        "{steps}"
    );
    assert_eq!(done(&steps), [true, false, false, false]);
    // Another objective has no first place: its flat would be a first again.
    assert_eq!(
        client
            .put_json("/objective/fitted", &json!("10x"))
            .await
            .status,
        201
    );
    let steps = client.get("/calibration/steps").await.json();
    assert_eq!(steps[1]["second_place"], false, "{steps}");
    assert_eq!(
        client
            .put_json("/objective/fitted", &json!("20x"))
            .await
            .status,
        201
    );
    // The second place, the slide moved by hand: the master made from the two.
    let second = job(&client, "flat", json!({})).await;
    assert_eq!(second["state"], "succeeded", "{second}");
    assert_eq!(second["result"]["version"], 2, "{second}");
    let report = &second["result"]["result"];
    assert_eq!(report["by_hand"], true, "{report}");
    assert_eq!(report["moved"], 0.0, "{report}");
    assert_eq!(report["levels"][0], report["levels"][1], "{report}");
    let steps = client.get("/calibration/steps").await.json();
    assert_eq!(steps[1]["second_place"], false, "the first used: {steps}");
    assert_eq!(done(&steps), [true, true, false, false]);
    // The pixel: by the stage's moves, refused at once, the stage not moving what the camera
    // sees; the checkerboard asked for.
    assert!(
        steps[2]["first"]
            .as_str()
            .unwrap()
            .contains("doesn't move the slide"),
        "{steps}"
    );
    let r = invoke(&client, "/calibration/pixel_size", json!({})).await;
    assert_eq!(r["status"], "error", "{r}");
    assert!(r.to_string().contains("a checkerboard instead"), "{r}");
    // The fake camera's ramp is no checkerboard.
    let ramp = job(&client, "pixel_size", json!({"pitch_um": 10.0})).await;
    assert_eq!(ramp["state"], "failed", "{ramp}");
    let said = ramp.to_string();
    assert!(said.contains("grid") || said.contains("squares"), "{ramp}");
    client.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_simulators_checkerboard_gives_the_pixel_without_the_cameras_rotation() {
    let _cpu = crate::tests::CPU.read().await;
    let scratch = Scratch::new();
    let instrument = Instrument::new(
        &SimulatorConfig {
            gpu: false,
            sensor: SensorSize::Small,
            ..SimulatorConfig::default()
        },
        &ObjectivesConfig::default(),
    )
    .unwrap();
    let (client, instrument) = serve(&scratch, instrument).await;
    // At 10×, the small sensor sees ten of the board's diagonal periods down its field.
    assert_eq!(
        client
            .put_json("/objective/fitted", &json!("10x"))
            .await
            .status,
        201
    );
    let steps = client.get("/calibration/steps").await.json();
    assert!(
        steps[2]["first"]
            .as_str()
            .unwrap()
            .contains("Or a checkerboard"),
        "{steps}"
    );
    let truth = client.get("/simulation/truths").await.json();
    let side = truth["checkerboard"]["side_um"].as_f64().unwrap();
    assert_eq!(side, 10.0);
    assert_eq!(truth["checkerboard"]["extent_um"], 6_000.0);
    let ten = truth["objectives"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["name"] == "10x")
        .unwrap()["pixel_um"]
        .as_f64()
        .unwrap();
    let loaded = invoke(
        &client,
        "/simulation/load_target",
        json!({"kind": "checkerboard"}),
    )
    .await;
    assert_eq!(loaded["status"], "completed", "{loaded}");
    let pixel = job(&client, "pixel_size", json!({"pitch_um": side})).await;
    assert_eq!(pixel["state"], "succeeded", "{pixel}");
    assert_eq!(pixel["result"]["version"], 1);
    let found = &pixel["result"]["result"];
    let pixel_um = found["pixel_um"].as_f64().unwrap();
    assert!(
        (pixel_um / ten - 1.0).abs() < 0.002,
        "{pixel_um} against {ten}"
    );
    assert_eq!(found["nominal_pixel_um"], 0.24);
    assert!((found["ratio"].as_f64().unwrap() - pixel_um / 0.24).abs() < 1e-12);
    // The camera's mounting turns the board against the sensor; it isn't kept as the
    // camera's rotation against the stage.
    let mounted = truth["truths"]["mounting_angle_deg"].as_f64().unwrap();
    let board = found["board_angle_deg"].as_f64().unwrap();
    assert!((board + mounted).abs() < 0.1, "{board} against {mounted}");
    let current = client.get("/calibration/current").await.json();
    let geometry = &current["geometry"];
    assert_eq!(geometry["pixel_um"], pixel_um);
    assert_eq!(geometry["angle_deg"], 0.0);
    assert_eq!(
        geometry["camera_to_stage"],
        json!([[pixel_um, 0.0], [0.0, pixel_um]])
    );
    assert_eq!(geometry["checkerboard"]["pitch_um"], side);
    assert_eq!(geometry["checkerboard"]["board_angle_deg"], board);
    assert_eq!(geometry["checkerboard"]["periods_px"], found["periods_px"]);
    assert!((instrument.pixel_size_um() - pixel_um).abs() < 1e-12);
    let steps = client.get("/calibration/steps").await.json();
    assert_eq!(done(&steps), [false, false, true, false], "{steps}");
    // A side of none: the job refused, no version made.
    let r = job(&client, "pixel_size", json!({"pitch_um": 0.0})).await;
    assert_eq!(r["state"], "failed", "{r}");
    assert!(r.to_string().contains("more than 0"), "{r}");
    assert_eq!(
        client.get("/calibration/current").await.json()["version"],
        1
    );
    client.stop().await;
}
