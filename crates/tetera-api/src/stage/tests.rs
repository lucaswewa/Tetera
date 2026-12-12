//! The stage Thing's jog held by its page, and the stage refused while a hardware job runs
//! (P4.06b): through teta-wot's in-process client, on the virtual stage, whose clock runs ten
//! times real time; the holds are real time, as a page's are.

use crate::instrument::tests::instrument;
use crate::server::Roots;
use crate::tests::{Scratch, client, ended, invoke};
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::{Duration, Instant};
use teta_wot::testing::TestClient;
use tetera_core::{StagePos, Um};
use tetera_hal::stage::{Stage, StageEvent, StageState};
use tetera_jobs::{JobKind, JobService};

/// How long a condition may take on a loaded machine, as the stress runs load it.
const WITHIN: Duration = Duration::from_secs(30);

/// `get`'s answer once `done` holds for it, or the last one after `WITHIN`.
async fn until(client: &TestClient, get: &str, done: impl Fn(&Value) -> bool) -> Value {
    let started = Instant::now();
    loop {
        let value = client.get(get).await.json();
        if done(&value) || started.elapsed() > WITHIN {
            return value;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}

/// Where the stage is along y, µm, as its property shows it.
async fn y(client: &TestClient) -> f64 {
    client.get("/stage/position").await.json()["y"]
        .as_f64()
        .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_jog_not_asked_for_again_stops_within_its_hold() {
    let scratch = Scratch::new();
    let (client, _instrument) = client(&scratch).await;
    let asked = Instant::now();
    let jog = invoke(
        &client,
        "/stage/jog",
        json!({"axis": "y", "speed": 200.0, "hold_ms": 300}),
    )
    .await;
    assert_eq!(jog["status"], "completed", "{jog}");
    let jogging = until(&client, "/stage/state", |s| s != "idle").await;
    assert_eq!(jogging, "jogging");
    let still = until(&client, "/stage/state", |s| s == "idle").await;
    let took = asked.elapsed();
    assert_eq!(still, "idle", "stopped, after {took:?}");
    assert!(
        took >= Duration::from_millis(300),
        "not before its hold: {took:?}"
    );
    assert!(
        took < Duration::from_millis(300 + 1_000),
        "within its hold and a second: {took:?}"
    );
    // A hold out of its range is refused.
    for hold in [0, 49, 10_001] {
        let refused = invoke(
            &client,
            "/stage/jog",
            json!({"axis": "x", "speed": 200.0, "hold_ms": hold}),
        )
        .await;
        let why = refused["error"].to_string();
        assert!(
            why.contains("invalid_argument") && why.contains("50 to 10000 ms"),
            "{hold}: {refused}"
        );
    }
    assert_eq!(client.get("/stage/state").await.json(), "idle");
    client.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_jog_asked_for_again_goes_on_unbroken_and_stops_when_it_isnt() {
    let scratch = Scratch::new();
    let (client, instrument) = client(&scratch).await;
    let jog = json!({"axis": "y", "speed": 200.0, "hold_ms": 300});
    assert_eq!(
        invoke(&client, "/stage/jog", jog.clone()).await["status"],
        "completed"
    );
    // Told of every change of the stage's state from here.
    let told = instrument.stage.subscribe();
    // Asked for again every 100 ms for ten of its holds: it goes on, and moves throughout.
    let started = Instant::now();
    let (mut seen, mut asked, mut moved) = (y(&client).await, 0, 0);
    while started.elapsed() < Duration::from_secs(3) {
        tokio::time::sleep(Duration::from_millis(100)).await;
        let again = invoke(&client, "/stage/jog", jog.clone()).await;
        assert_eq!(again["status"], "completed", "{again}");
        let now = y(&client).await;
        asked += 1;
        if now > seen {
            moved += 1;
        }
        seen = now;
    }
    assert!(moved * 10 >= asked * 8, "moving: {moved} of {asked}");
    let stops: Vec<StageEvent> = told
        .try_iter()
        .filter(|e| matches!(e, StageEvent::State { state, .. } if state != &StageState::Jogging))
        .collect();
    assert_eq!(stops, [], "never stopped in {asked} asks");
    // Any other jog is refused while it jogs: another axis, the other way, another speed.
    for other in [
        json!({"axis": "x", "speed": 200.0}),
        json!({"axis": "y", "speed": -200.0}),
        json!({"axis": "y", "speed": 300.0}),
    ] {
        let refused = invoke(&client, "/stage/jog", other.clone()).await;
        assert!(
            refused["error"].to_string().contains("busy"),
            "{other}: {refused}"
        );
    }
    // Asked for no more, it stops within its hold.
    let last = Instant::now();
    invoke(&client, "/stage/jog", jog).await;
    let still = until(&client, "/stage/state", |s| s == "idle").await;
    assert_eq!(still, "idle");
    assert!(
        last.elapsed() < Duration::from_millis(300 + 1_000),
        "within its hold and a second: {:?}",
        last.elapsed()
    );
    client.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_ended_jogs_hold_leaves_the_next_jog_alone() {
    let scratch = Scratch::new();
    let (client, _instrument) = client(&scratch).await;
    let first = invoke(
        &client,
        "/stage/jog",
        json!({"axis": "y", "speed": 200.0, "hold_ms": 300}),
    )
    .await;
    assert_eq!(first["status"], "completed", "{first}");
    let ended = invoke(&client, "/stage/stop_jog", json!({})).await;
    assert_eq!(ended["output"]["state"], "idle", "{ended}");
    // The next, along the same axis at the same speed, held for 5 s.
    let next = invoke(
        &client,
        "/stage/jog",
        json!({"axis": "y", "speed": 200.0, "hold_ms": 5_000}),
    )
    .await;
    assert_eq!(next["status"], "completed", "{next}");
    let begun = Instant::now();
    // Past the first's hold, and twice over: still jogging.
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(
        client.get("/stage/state").await.json(),
        "jogging",
        "after {:?}",
        begun.elapsed()
    );
    // Then another, after a halt, along x.
    let halted = invoke(&client, "/stage/halt", json!({})).await;
    assert_eq!(halted["output"]["state"], "idle", "{halted}");
    let other = invoke(
        &client,
        "/stage/jog",
        json!({"axis": "x", "speed": 200.0, "hold_ms": 5_000}),
    )
    .await;
    assert_eq!(other["status"], "completed", "{other}");
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert_eq!(client.get("/stage/state").await.json(), "jogging");
    let ended = invoke(&client, "/stage/stop_jog", json!({})).await;
    assert_eq!(ended["output"]["state"], "idle", "{ended}");
    client.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn while_a_hardware_job_runs_the_stage_is_refused_naming_it_but_halts() {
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
    let before = client.get("/stage/position").await.json();
    for (path, body) in [
        (
            "/stage/move_to",
            json!({"x": 2_000.0, "y": 2_000.0, "z": 1_000.0}),
        ),
        ("/stage/move_by", json!({"dx": 100.0})),
        ("/stage/jog", json!({"axis": "x", "speed": 200.0})),
        ("/stage/home", json!({})),
    ] {
        let refused = invoke(&client, path, body).await;
        assert_eq!(refused["status"], "error", "{path}: {refused}");
        let why = refused["error"].to_string();
        assert!(
            why.contains("busy: a scan is using the stage, as job")
                && why.contains(&held)
                && why.contains("move it when the job has ended"),
            "{path}: {why}"
        );
    }
    assert_eq!(client.get("/stage/state").await.json(), "idle");
    assert_eq!(client.get("/stage/position").await.json(), before);
    // A halt, and a jog's end, never are.
    for path in ["/stage/halt", "/stage/stop_jog"] {
        let taken = invoke(&client, path, json!({})).await;
        assert_eq!(taken["status"], "completed", "{path}: {taken}");
    }
    go.send(()).unwrap();
    let gone = |a: &Value| {
        a.as_array()
            .is_some_and(|a| a.iter().all(|j| j["id"] != held.as_str()))
    };
    let ended = until(&client, "/jobs/active", gone).await;
    assert!(gone(&ended), "{ended}");
    let moved = invoke(&client, "/stage/move_by", json!({"dx": 100.0})).await;
    assert_eq!(moved["status"], "completed", "once it has ended: {moved}");
    client.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_halt_cancels_the_hardware_jobs_and_stops_a_move_one_makes_after_it() {
    let scratch = Scratch::new();
    let roots = Roots::make(scratch.0.join("data"), scratch.0.join("scratch")).unwrap();
    let instrument = Arc::new(instrument());
    let stage = instrument.stage.clone();
    let service = crate::build_with(instrument, roots, &crate::JobsOptions::default()).unwrap();
    let jobs: Arc<JobService> = service.jobs().clone();
    let client = TestClient::start(service.into_inner()).await.unwrap();
    // The latest a job could hear its cancel: it sets off after the halt, 18 s of the stage's
    // clock across the slide, and only then looks.
    let far = StagePos::new(Um(20_000.0), Um(2_000.0), Um(1_000.0));
    let running = jobs
        .submit(JobKind::Hardware, "late", 0, move |ctx| {
            while !ctx.is_cancelled() {
                std::thread::sleep(Duration::from_millis(1));
            }
            // After the halt's own stop.
            std::thread::sleep(Duration::from_millis(100));
            stage.move_to(far, Some(1_000.0))?;
            let reached = stage.wait(WITHIN)?;
            Ok(json!(reached.position.x.um()))
        })
        .unwrap();
    let waiting = jobs
        .submit(JobKind::Hardware, "waiting", 0, |_| Ok(json!("ran")))
        .unwrap();
    until(&client, "/jobs/active", |a| a[0]["state"] == "running").await;
    let halted = invoke(&client, "/stage/halt", json!({})).await;
    assert_eq!(halted["status"], "completed", "{halted}");
    let late = ended(&client, &running).await;
    let x = late["result"].as_f64().unwrap_or_else(|| panic!("{late}"));
    assert!(x < far.x.um() - 1_000.0, "stopped on its way, at {x}");
    let waited = ended(&client, &waiting).await;
    assert_eq!(
        (waited["state"].as_str(), waited["error"].as_str()),
        (Some("cancelled"), Some("cancelled before it ran")),
        "{waited}"
    );
    // Over, the stage is the next caller's, and isn't stopped again: 5 s of its clock.
    let on = json!({"dx": 5_000.0, "speed": 1_000.0});
    let moved = invoke(&client, "/stage/move_by", on).await;
    assert_eq!(moved["status"], "completed", "{moved}");
    let to = moved["output"]["position"]["x"].as_f64().unwrap();
    assert!((to - x - 5_000.0).abs() < 1.0, "from {x} to {to}");
    client.stop().await;
}
