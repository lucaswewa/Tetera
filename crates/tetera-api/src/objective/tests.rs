//! The objective Thing's `current`, followed whoever fits an objective, and its changes refused
//! while a hardware job runs (P4.06c): through teta-wot's in-process client, on the virtual
//! instrument.

use crate::tests::{Scratch, client, ended, holding, invoke, observe};
use serde_json::json;
use std::time::Duration;
use tetera_hal::objective::ObjectiveMount;

/// How long a change may take to be told on a loaded machine, as the stress runs load it.
const WITHIN: Duration = Duration::from_secs(30);

#[tokio::test(flavor = "multi_thread")]
async fn current_tells_every_observer_of_a_fit_whoever_made_it() {
    let scratch = Scratch::new();
    let (client, instrument) = client(&scratch).await;
    assert_eq!(
        client.get("/objective/current").await.json(),
        client.get("/objective/objective").await.json(),
        "at the start"
    );
    let mut ws = observe(&client, "/objective/ws", "current").await;
    // Fitted as a workflow fits it, through the HAL, not the Thing.
    instrument.objectives.fit(Some("5x")).unwrap();
    let told = ws.receive_json_within(WITHIN).await.expect("the fit, told");
    assert_eq!(told["messageType"], "propertyStatus", "{told}");
    assert_eq!(told["data"]["current"]["name"], "5x", "{told}");
    assert_eq!(told["data"]["current"]["magnification"], 5.0, "in full");
    // Through the Thing, and none fitted: each told once.
    let taken = client.put_json("/objective/fitted", &json!("50x")).await;
    assert_eq!(taken.status, 201, "{}", taken.json());
    let told = ws.receive_json_within(WITHIN).await.expect("50x, told");
    assert_eq!(told["data"]["current"]["name"], "50x", "{told}");
    let removed = invoke(&client, "/objective/remove", json!({})).await;
    assert_eq!(removed["status"], "completed", "{removed}");
    let told = ws.receive_json_within(WITHIN).await.expect("none, told");
    assert_eq!(told["data"]["current"], json!(null), "{told}");
    assert_eq!(
        ws.receive_json_within(Duration::from_millis(200)).await,
        None,
        "one change, one message"
    );
    assert_eq!(client.get("/objective/current").await.json(), json!(null));
    assert_eq!(
        client
            .put_json("/objective/current", &json!(null))
            .await
            .status,
        405,
        "read-only"
    );
    client.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_change_while_a_hardware_job_runs_is_refused_naming_it() {
    let scratch = Scratch::new();
    let (client, _, held, go) = holding(&scratch, "a scan").await;
    let fitted = client.get("/objective/fitted").await.json();
    let refused = client.put_json("/objective/fitted", &json!("50x")).await;
    assert_eq!(refused.status, 500, "{}", refused.json());
    let why = refused.json().to_string();
    assert!(
        why.contains("busy") && why.contains("a scan") && why.contains(&held),
        "names the job: {why}"
    );
    let removed = invoke(&client, "/objective/remove", json!({})).await;
    assert_eq!(removed["status"], "error", "{removed}");
    let why = removed["error"].to_string();
    assert!(
        why.contains("busy") && why.contains(&held),
        "names the job: {why}"
    );
    assert_eq!(
        client.get("/objective/fitted").await.json(),
        fitted,
        "unchanged"
    );
    go.send(()).unwrap();
    ended(&client, &held).await;
    let taken = client.put_json("/objective/fitted", &json!("50x")).await;
    assert_eq!(taken.status, 201, "after the job: {}", taken.json());
    let removed = invoke(&client, "/objective/remove", json!({})).await;
    assert_eq!(removed["status"], "completed", "{removed}");
    client.stop().await;
}
