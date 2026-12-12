//! The illumination Thing's `state`, followed whoever sets the light, and its changes refused
//! while a hardware job runs (P4.06c): through teta-wot's in-process client, on the virtual
//! instrument.

use crate::tests::{Scratch, client, ended, holding, observe};
use serde_json::json;
use std::time::Duration;
use tetera_core::frame::meta::LightState;
use tetera_hal::illumination::Illumination;
use tetera_sim::light::CHANNEL;

/// How long a change may take to be told on a loaded machine, as the stress runs load it.
const WITHIN: Duration = Duration::from_secs(30);

#[tokio::test(flavor = "multi_thread")]
async fn state_tells_every_observer_of_a_change_whoever_made_it() {
    let scratch = Scratch::new();
    let (client, instrument) = client(&scratch).await;
    let first = client.get("/illumination/state").await.json();
    assert_eq!(
        (
            first["on"].clone(),
            first["intensity"].clone(),
            first["colour_temperature_k"].clone()
        ),
        (
            client.get("/illumination/on").await.json(),
            client.get("/illumination/intensity").await.json(),
            client.get("/illumination/colour_temperature").await.json()
        ),
        "at the start: {first}"
    );
    let mut ws = observe(&client, "/illumination/ws", "state").await;
    // Set as calibration's dark sets it, through the HAL, not the Thing.
    let off = LightState {
        on: false,
        ..serde_json::from_value(first.clone()).unwrap()
    };
    instrument.light.set(CHANNEL, off).unwrap();
    let told = ws.receive_json_within(WITHIN).await.expect("off, told");
    assert_eq!(told["messageType"], "propertyStatus", "{told}");
    assert_eq!(told["data"]["state"]["on"], false, "{told}");
    // Through the Thing: told once, the rest kept.
    let taken = client
        .put_json("/illumination/intensity", &json!(0.25))
        .await;
    assert_eq!(taken.status, 201, "{}", taken.json());
    let told = ws.receive_json_within(WITHIN).await.expect("0.25, told");
    assert_eq!(
        (
            told["data"]["state"]["intensity"].clone(),
            told["data"]["state"]["on"].clone()
        ),
        (json!(0.25), json!(false)),
        "{told}"
    );
    assert_eq!(
        ws.receive_json_within(Duration::from_millis(200)).await,
        None,
        "one change, one message"
    );
    assert_eq!(
        client.put_json("/illumination/state", &first).await.status,
        405,
        "read-only"
    );
    client.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_while_a_hardware_job_runs_is_refused_naming_it() {
    let scratch = Scratch::new();
    let (client, _, held, go) = holding(&scratch, "a scan").await;
    let before = client.get("/illumination/state").await.json();
    for (property, value) in [
        ("on", json!(false)),
        ("intensity", json!(0.25)),
        ("colour_temperature", json!(4000.0)),
    ] {
        let path = format!("/illumination/{property}");
        let refused = client.put_json(&path, &value).await;
        assert_eq!(refused.status, 500, "{property}: {}", refused.json());
        let why = refused.json().to_string();
        assert!(
            why.contains("busy") && why.contains("a scan") && why.contains(&held),
            "{property} names the job: {why}"
        );
    }
    assert_eq!(
        client.get("/illumination/state").await.json(),
        before,
        "unchanged"
    );
    go.send(()).unwrap();
    ended(&client, &held).await;
    let taken = client
        .put_json("/illumination/intensity", &json!(0.25))
        .await;
    assert_eq!(taken.status, 201, "after the job: {}", taken.json());
    client.stop().await;
}
