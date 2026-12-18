//! The simulation Thing, and the server's work, on a camera that isn't the simulator's
//! (P5.01a): the fake camera beside the virtual stage. The stage's faults are offered; the
//! sample, the targets, the ground truth, the truths and the camera's stall are refused, each
//! saying why; the preview, a capture and a scan run on the fake camera's frames.

use crate::instrument::tests::fake;
use crate::tests::{Scratch, asked, ended, invoke, serve};
use serde_json::{Value, json};
use std::time::Duration;
use teta_wot::testing::TestClient;
use tetera_sim::GrblState;

/// The camera's frames delivered, once they have grown past `past`.
async fn delivered_past(client: &TestClient, past: u64) -> u64 {
    for _ in 0..1_000 {
        let n = client.get("/camera/frames").await.json()["delivered"]
            .as_u64()
            .unwrap();
        if n > past {
            return n;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the camera never went on past {past} frames");
}

#[tokio::test]
async fn with_a_camera_that_isnt_the_simulators_only_the_stages_faults_are_offered() {
    let scratch = Scratch::new();
    let (client, instrument) = serve(&scratch, fake()).await;
    assert_eq!(client.get("/simulation/sample").await.json(), Value::Null);
    assert_eq!(client.get("/simulation/target").await.json(), Value::Null);
    // Which is which, for the app to offer only what each device takes (P5.03c″).
    assert_eq!(
        client.get("/simulation/devices").await.json(),
        json!({"camera": "fake", "stage": "virtual"})
    );
    // The stage's faults, as on the virtual instrument.
    asked(
        &client,
        "/simulation/inject",
        json!({"imperfection": "stage_alarm"}),
    )
    .await
    .unwrap();
    assert_eq!(
        instrument.virtual_stage().unwrap().grbl_state(),
        GrblState::Alarm
    );
    // What acts on the camera, refused, saying why.
    let refused = |what: &str| {
        format!("invalid_argument: {what} needs the simulator's camera, and this camera is `fake`")
    };
    for (path, body, what) in [
        ("/simulation/load", json!({"seed": 7}), "a sample"),
        (
            "/simulation/load_target",
            json!({"kind": "micrometer"}),
            "a calibration target",
        ),
        (
            "/simulation/ground_truth",
            json!({"region": {"x": [0.0, 10.0], "y": [0.0, 10.0]}, "step": 5.0}),
            "a ground truth",
        ),
        (
            "/simulation/unload",
            json!({}),
            "taking the simulated slide away",
        ),
    ] {
        assert_eq!(
            asked(&client, path, body).await,
            Err(refused(what)),
            "{path}"
        );
    }
    assert_eq!(
        asked(
            &client,
            "/simulation/inject",
            json!({"imperfection": "camera_stall"})
        )
        .await,
        Err(
            "invalid_argument: the camera isn't the simulator's, so it shows no simulated fault"
                .into()
        )
    );
    let truths = client.get("/simulation/truths").await;
    assert_eq!(truths.status, 422);
    assert!(
        truths
            .json()
            .to_string()
            .contains("the camera isn't the simulator's, so the simulator knows no truths of it"),
        "{}",
        truths.json()
    );
    // Nothing to clear on the camera: it clears what it can.
    asked(&client, "/simulation/clear", json!({}))
        .await
        .unwrap();
    assert_eq!(client.get("/simulation/sample").await.json(), Value::Null);
    client.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_preview_a_capture_and_a_scan_run_on_a_camera_that_isnt_the_simulators() {
    use futures_util::StreamExt;
    let _cpu = crate::tests::CPU.read().await;
    let scratch = Scratch::new();
    let (client, _) = serve(&scratch, fake()).await;
    let capabilities = client.get("/camera/capabilities").await.json();
    assert_eq!(capabilities["model"], "Tetera fake camera");
    asked(&client, "/camera/start_streaming", json!({}))
        .await
        .unwrap();
    let live = delivered_past(&client, 0).await;
    // The preview, from the camera's own stream.
    let response = client
        .stream("/api/v1/preview/mjpeg?width=64&height=64&quality=60")
        .await;
    assert_eq!(response.status(), 200);
    let mut body = response.into_body().into_data_stream();
    let part = tokio::time::timeout(Duration::from_secs(30), body.next())
        .await
        .expect("a part within 30 s")
        .expect("the stream goes on")
        .unwrap();
    let head_end = part.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
    let jpeg = tetera_imaging::jpeg::decode_rgb(&part[head_end..part.len() - 2]).unwrap();
    assert_eq!(
        (jpeg.width(), jpeg.height()),
        (64, 48),
        "the fake camera's 4:3"
    );
    drop(body);
    // A burst, as a job.
    asked(&client, "/datasets/create_project", json!({"name": "p"}))
        .await
        .unwrap();
    let started = invoke(
        &client,
        "/capture/capture",
        json!({"project": "p", "name": "a burst", "kind": {"kind": "burst", "count": 3}}),
    )
    .await;
    let job = ended(&client, started["output"]["id"].as_str().unwrap()).await;
    assert_eq!(job["state"], "succeeded", "{job}");
    assert_eq!(job["result"]["dataset"]["frames"], 3, "{job}");
    let id = job["result"]["dataset"]["id"].as_str().unwrap();
    let got = asked(&client, "/datasets/get", json!({ "id": id }))
        .await
        .unwrap();
    assert_eq!(
        got["metadata"]["spec"]["instrument"]["instrument"]["simulated"], false,
        "{got}"
    );
    assert_eq!(
        got["metadata"]["spec"]["instrument"]["instrument"]["devices"]["camera"], "fake",
        "{got}"
    );
    delivered_past(&client, live).await;
    // A z-scan of three planes, into a stack of the fake camera's whole frames.
    let started = invoke(
        &client,
        "/scan/scan",
        json!({"project": "p", "name": "a stack", "pattern": {"kind": "z_around", "planes": 3, "step": 0.5}}),
    )
    .await;
    let job = ended(&client, started["output"]["id"].as_str().unwrap()).await;
    assert_eq!(job["state"], "succeeded", "{job}");
    let info = &job["result"]["dataset"];
    let dir = scratch.0.join("data").join(info["path"].as_str().unwrap());
    let stack = tetera_store::DatasetReader::open(&dir)
        .unwrap()
        .read_stack()
        .unwrap();
    assert_eq!(stack.shape, [3, 480, 640]);
    client.stop().await;
}
