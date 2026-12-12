//! The camera Thing's settings, followed and changed while it streams (P4.06a): through
//! teta-wot's in-process client, on the virtual camera.

use crate::instrument::tests::instrument;
use crate::server::Roots;
use crate::tests::{Scratch, client, invoke};
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;
use teta_wot::testing::TestClient;
use tetera_hal::camera::Camera;
use tetera_jobs::{JobKind, JobService};

/// How long a condition may take on a loaded machine, as the stress runs load it.
const WITHIN: Duration = Duration::from_secs(30);

/// `get`'s answer once `done` holds for it, or the last one after `WITHIN`.
async fn until(client: &TestClient, get: &str, done: impl Fn(&Value) -> bool) -> Value {
    let started = std::time::Instant::now();
    loop {
        let value = client.get(get).await.json();
        if done(&value) || started.elapsed() > WITHIN {
            return value;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn configured_tells_every_observer_of_a_change_whoever_made_it() {
    let scratch = Scratch::new();
    let (client, instrument) = client(&scratch).await;
    let first = client.get("/camera/configured").await.json();
    assert_eq!(
        first,
        client.get("/camera/config").await.json(),
        "at the start"
    );
    let mut ws = client.websocket("/camera/ws").await;
    ws.send_json(&json!({"messageType": "addPropertyObservation", "data": {"configured": true}}))
        .await;
    // A bad request after it: its answer means the observation is in place.
    ws.send_json(&json!({"messageType": "addPropertyObservation", "data": {"nothing": true}}))
        .await;
    ws.receive_json().await;
    // Set as a scan sets it, through the HAL, not the Thing.
    let mut config = instrument.camera.config();
    config.exposure = Duration::from_millis(25);
    instrument.camera.configure(&config).unwrap();
    let told = ws
        .receive_json_within(WITHIN)
        .await
        .expect("the change, told");
    assert_eq!(told["messageType"], "propertyStatus", "{told}");
    assert_eq!(
        told["data"]["configured"]["exposure"],
        json!(25.0),
        "{told}"
    );
    // And through the Thing: told once.
    assert_eq!(
        client.put_json("/camera/gain", &json!(2.0)).await.status,
        201
    );
    let told = ws
        .receive_json_within(WITHIN)
        .await
        .expect("the gain, told");
    assert_eq!(
        (
            told["data"]["configured"]["gain"].clone(),
            told["data"]["configured"]["exposure"].clone()
        ),
        (json!(2.0), json!(25.0)),
        "{told}"
    );
    assert_eq!(
        ws.receive_json_within(Duration::from_millis(200)).await,
        None,
        "one change, one message"
    );
    assert_eq!(client.get("/camera/configured").await.json()["gain"], 2.0);
    assert_eq!(
        client.put_json("/camera/configured", &first).await.status,
        405,
        "read-only"
    );
    client.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_write_while_streaming_changes_the_live_camera_and_it_streams_on() {
    let scratch = Scratch::new();
    let (client, instrument) = client(&scratch).await;
    let started = invoke(&client, "/camera/start_streaming", json!({})).await;
    assert_eq!(started["status"], "completed", "{started}");
    let shown = until(&client, "/camera/last_frame", |f| f.is_object()).await;
    assert_eq!(shown["exposure"], json!(10.0), "{shown}");
    let taken = client.put_json("/camera/exposure", &json!(5.0)).await;
    assert_eq!(taken.status, 201, "taken while streaming: {}", taken.json());
    assert!(instrument.camera.is_streaming(), "started again");
    assert_eq!(client.get("/camera/streaming").await.json(), true);
    let after = until(&client, "/camera/last_frame", |f| {
        f["exposure"] == json!(5.0)
    })
    .await;
    assert_eq!(
        after["exposure"],
        json!(5.0),
        "a frame at the new exposure: {after}"
    );
    // A value it doesn't take is refused before the stream stops: it streams on as it was.
    let seq = after["seq"].as_u64().unwrap();
    let refused = client.put_json("/camera/mode", &json!(7)).await;
    assert_eq!(refused.status, 422, "{}", refused.json());
    assert!(instrument.camera.is_streaming());
    assert_eq!(instrument.camera.config().mode, 1);
    let later = until(&client, "/camera/last_frame", |f| {
        f["seq"].as_u64().unwrap_or(0) > seq + 1
    })
    .await;
    assert!(
        later["seq"].as_u64().unwrap() > seq + 1,
        "frames still come: {later}"
    );
    // A configuration all at once, as well.
    let mut config = client.get("/camera/config").await.json();
    config["exposure"] = json!(8.0);
    assert_eq!(client.put_json("/camera/config", &config).await.status, 201);
    assert!(instrument.camera.is_streaming());
    // `configured` follows the camera's event, on a thread of its own: told just after.
    until(&client, "/camera/configured", |c| {
        c["exposure"] == json!(8.0)
    })
    .await;
    client.stop().await;
    assert!(!instrument.camera.is_streaming(), "stopped with the server");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_write_while_a_hardware_job_runs_is_refused_naming_it() {
    let scratch = Scratch::new();
    let roots = Roots::make(scratch.0.join("data"), scratch.0.join("scratch")).unwrap();
    let service = crate::build_with(
        Arc::new(instrument()),
        roots,
        &crate::JobsOptions::default(),
    )
    .unwrap();
    let jobs: Arc<JobService> = service.jobs().clone();
    let client = TestClient::start(service.into_inner()).await.unwrap();
    let (go, gate) = std::sync::mpsc::channel::<()>();
    let held = jobs
        .submit(JobKind::Hardware, "a scan", 0, move |_| {
            gate.recv().unwrap();
            Ok(json!(null))
        })
        .unwrap();
    let active = until(&client, "/jobs/active", |a| a[0]["state"] == "running").await;
    assert_eq!(active[0]["state"], "running", "{active}");
    let refused = client.put_json("/camera/exposure", &json!(5.0)).await;
    assert_eq!(refused.status, 500, "{}", refused.json());
    let why = refused.json().to_string();
    assert!(
        why.contains("busy") && why.contains("a scan") && why.contains(&held),
        "names the job: {why}"
    );
    assert_eq!(
        client.get("/camera/exposure").await.json(),
        json!(10.0),
        "unchanged"
    );
    // A compute job doesn't hold the camera.
    let (done, waiting) = std::sync::mpsc::channel::<()>();
    let compute = jobs
        .submit(JobKind::Compute, "denoise", 0, move |_| {
            waiting.recv().unwrap();
            Ok(json!(null))
        })
        .unwrap();
    go.send(()).unwrap();
    let gone = |a: &Value| {
        a.as_array()
            .is_some_and(|a| a.iter().all(|j| j["id"] != held.as_str()))
    };
    let ended = until(&client, "/jobs/active", gone).await;
    assert!(gone(&ended), "{ended}");
    let taken = client.put_json("/camera/exposure", &json!(5.0)).await;
    assert_eq!(
        taken.status,
        201,
        "with only {compute} running: {}",
        taken.json()
    );
    done.send(()).unwrap();
    client.stop().await;
}
