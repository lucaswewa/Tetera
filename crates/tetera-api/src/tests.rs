//! The Things over HTTP, through teta-wot's in-process test client.

use crate::instrument::Instrument;
use crate::instrument::tests::{instrument, stepped};
use crate::server::{Roots, THINGS, build};
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use teta_wot::testing::TestClient;
use tetera_core::Clock;
use tetera_sim::GrblState;

/// The CPU, as the tests share it: autofocus's take it alone, as the virtual camera renders
/// every frame of its live stream on the CPU; the preview's, whose times a busy CPU would
/// spoil, share it.
pub(crate) static CPU: tokio::sync::RwLock<()> = tokio::sync::RwLock::const_new(());

/// A folder of the test's own, removed when it drops.
pub(crate) struct Scratch(pub(crate) PathBuf);

impl Scratch {
    pub(crate) fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        Self(std::env::temp_dir().join(format!("tetera-api-test-{}-{n}", std::process::id())))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The server for a test instrument, in-process, its roots in `scratch`.
pub(crate) async fn client(scratch: &Scratch) -> (TestClient, Arc<Instrument>) {
    serve(scratch, instrument()).await
}

/// The server for `instrument`, in-process, its roots in `scratch`.
pub(crate) async fn serve(
    scratch: &Scratch,
    instrument: Instrument,
) -> (TestClient, Arc<Instrument>) {
    let roots = Roots::make(scratch.0.join("data"), scratch.0.join("scratch")).unwrap();
    let instrument = Arc::new(instrument);
    let service = build(instrument.clone(), roots).unwrap();
    let client = TestClient::start(service.into_inner()).await.unwrap();
    (client, instrument)
}

/// A websocket on `path` observing `property`, once the observation is in place.
pub(crate) async fn observe(
    client: &TestClient,
    path: &str,
    property: &str,
) -> teta_wot::testing::TestWebSocket {
    let mut ws = client.websocket(path).await;
    ws.send_json(&json!({"messageType": "addPropertyObservation", "data": {property: true}}))
        .await;
    // A bad request after it: its answer means the observation is in place.
    ws.send_json(&json!({"messageType": "addPropertyObservation", "data": {"nothing": true}}))
        .await;
    ws.receive_json().await;
    ws
}

/// A server whose hardware job `name` runs until the sender sends or drops: the client, the
/// instrument, the job's id and the sender (P4.06c). The job is running when it returns.
pub(crate) async fn holding(
    scratch: &Scratch,
    name: &str,
) -> (
    TestClient,
    Arc<Instrument>,
    String,
    std::sync::mpsc::Sender<()>,
) {
    let roots = Roots::make(scratch.0.join("data"), scratch.0.join("scratch")).unwrap();
    let instrument = Arc::new(instrument());
    let service =
        crate::build_with(instrument.clone(), roots, &crate::JobsOptions::default()).unwrap();
    let jobs = service.jobs().clone();
    let client = TestClient::start(service.into_inner()).await.unwrap();
    let (go, gate) = std::sync::mpsc::channel::<()>();
    let id = jobs
        .submit(tetera_jobs::JobKind::Hardware, name, 0, move |_| {
            let _ = gate.recv();
            Ok(json!(null))
        })
        .unwrap();
    for _ in 0..6_000 {
        let job = invoke(&client, "/jobs/get", json!({ "id": id })).await["output"].clone();
        if job["state"] == "running" {
            return (client, instrument, id, go);
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("job {id} never ran");
}

/// Job `id`, once it has ended, within a minute.
pub(crate) async fn ended(client: &TestClient, id: &str) -> Value {
    for _ in 0..6_000 {
        let job = invoke(client, "/jobs/get", json!({ "id": id })).await["output"].clone();
        if matches!(
            job["state"].as_str(),
            Some("succeeded" | "failed" | "cancelled")
        ) {
            return job;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("job {id} never ended");
}

/// Invokes `path` with `body`, and waits for the invocation to end, within a minute, as a
/// loaded machine's stress runs need: its last state.
pub(crate) async fn invoke(client: &TestClient, path: &str, body: Value) -> Value {
    let started = client.post_json(path, Some(&body)).await;
    assert_eq!(started.status, 201, "{path}: {}", started.json());
    let href = started.json()["href"]
        .as_str()
        .expect("an invocation's href")
        .replace("http://testserver", "");
    for _ in 0..6_000 {
        let now = client.get(&href).await.json();
        if !matches!(now["status"].as_str(), Some("pending" | "running")) {
            return now;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("{path} never finished");
}

/// What `path` answers to `body`: its output, or why it was refused.
pub(crate) async fn asked(client: &TestClient, path: &str, body: Value) -> Result<Value, String> {
    let done = invoke(client, path, body).await;
    match done["status"].as_str() {
        Some("completed") => Ok(done["output"].clone()),
        _ => Err(done["error"]["detail"].as_str().unwrap().to_string()),
    }
}

#[tokio::test]
async fn system_says_what_tetera_runs_on() {
    let scratch = Scratch::new();
    let (client, _) = client(&scratch).await;
    let td = client.get("/system/").await;
    assert_eq!(td.status, 200);
    let td = td.json();
    for property in [
        "version", "build", "uptime", "platform", "compute", "memory", "disks",
    ] {
        assert!(td["properties"][property].is_object(), "{property}: {td}");
    }
    assert_eq!(
        client.get("/system/version").await.json(),
        json!(env!("CARGO_PKG_VERSION"))
    );
    let platform = client.get("/system/platform").await.json();
    assert_eq!(platform["os"], std::env::consts::OS);
    let compute = client.get("/system/compute").await.json();
    assert_eq!(compute["backend"], "cpu");
    assert_eq!(compute["sensor"], json!([96, 72]));
    assert!(
        compute["reason"]
            .as_str()
            .is_some_and(|r| r.contains("CPU"))
    );
    let memory = client.get("/system/memory").await.json();
    assert!(memory["total"].as_u64().is_some_and(|t| t > 0), "{memory}");
    let disks = client.get("/system/disks").await.json();
    let roles: Vec<&str> = disks
        .as_array()
        .expect("a list")
        .iter()
        .filter_map(|d| d["role"].as_str())
        .collect();
    assert_eq!(roles, ["data", "scratch"], "{disks}");
    assert_eq!(
        client
            .put_json("/system/version", &json!("9.9"))
            .await
            .status,
        405,
        "read-only"
    );
    client.stop().await;
}

#[tokio::test]
async fn the_openapi_document_and_the_docs_cover_every_thing() {
    let scratch = Scratch::new();
    let (client, _) = client(&scratch).await;
    let doc = client.get("/openapi.json").await;
    assert_eq!(doc.status, 200);
    let doc = doc.json();
    assert_eq!(doc["info"]["title"], "Tetera");
    let paths = doc["paths"].as_object().expect("paths");
    let mut expected = vec![
        "/system/",
        "/system/version",
        "/system/platform",
        "/system/compute",
        "/system/memory",
        "/system/disks",
        "/simulation/",
        "/simulation/sample",
        "/simulation/target",
        "/simulation/truths",
        "/simulation/load",
        "/simulation/load_target",
        "/simulation/unload",
        "/simulation/ground_truth",
        "/simulation/inject",
    ];
    let devices: [(&str, &[&str]); 10] = [
        (
            "camera",
            &[
                "capabilities",
                "config",
                "mode",
                "exposure",
                "gain",
                "bit_depth",
                "pixel_format",
                "binning",
                "roi",
                "white_balance",
                "streaming",
                "frames",
                "last_frame",
                "start_streaming",
                "stop_streaming",
            ],
        ),
        (
            "stage",
            &[
                "capabilities",
                "position",
                "state",
                "moving",
                "speed",
                "move_to",
                "move_by",
                "jog",
                "stop_jog",
                "halt",
                "home",
            ],
        ),
        ("objective", &["catalogue", "fitted", "objective", "remove"]),
        (
            "illumination",
            &["capabilities", "on", "intensity", "colour_temperature"],
        ),
        (
            "preview",
            &[
                "defaults",
                "sessions",
                "statistics",
                "statistics_region",
                "stream",
            ],
        ),
        ("jobs", &["active", "get", "list", "cancel"]),
        ("capture", &["last", "capture"]),
        (
            "datasets",
            &["projects", "create_project", "list", "get", "delete"],
        ),
        ("autofocus", &["last", "autofocus"]),
        (
            "calibration",
            &[
                "sets",
                "current",
                "steps",
                "dark",
                "flat",
                "pixel_size",
                "colour",
                "choose",
            ],
        ),
    ];
    let named: Vec<String> = devices
        .iter()
        .flat_map(|(thing, affordances)| {
            std::iter::once(format!("/{thing}/"))
                .chain(affordances.iter().map(move |a| format!("/{thing}/{a}")))
        })
        .collect();
    expected.extend(named.iter().map(String::as_str));
    for path in expected {
        assert!(
            paths.contains_key(path),
            "{path} missing from {:?}",
            paths.keys()
        );
    }
    for thing in THINGS {
        assert_eq!(
            client.get(&format!("/{thing}/")).await.status,
            200,
            "{thing}"
        );
    }
    assert_eq!(client.get("/docs").await.status, 200);
    client.stop().await;
}

#[tokio::test]
async fn the_document_made_without_serving_is_the_one_served() {
    let scratch = Scratch::new();
    let roots = Roots::make(scratch.0.join("data"), scratch.0.join("scratch")).unwrap();
    let service = build(Arc::new(instrument()), roots).unwrap();
    let made = service.openapi();
    assert_eq!(made["info"]["version"], env!("CARGO_PKG_VERSION"));
    let client = TestClient::start(service.into_inner()).await.unwrap();
    let served = client.get("/openapi.json").await;
    assert_eq!(served.status, 200);
    assert!(
        served.json() == made,
        "the document made differs from the one served"
    );
    client.stop().await;
}

#[tokio::test]
async fn simulation_puts_a_calibration_target_on_the_stage_and_says_its_truths() {
    let scratch = Scratch::new();
    let (client, instrument) = client(&scratch).await;
    let truths = client.get("/simulation/truths").await.json();
    assert_eq!(truths["truths"]["mounting_angle_deg"], 0.6, "{truths}");
    let ten = truths["objectives"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["name"] == "10x")
        .expect("10x")
        .clone();
    assert!((ten["magnification"].as_f64().unwrap() - 9.88).abs() < 1e-9);
    assert!((ten["pixel_um"].as_f64().unwrap() - 2.4 / 9.88).abs() < 1e-9);
    assert_eq!(truths["micrometer"]["pitch_um"], 10.0);
    assert_eq!(truths["micrometer"]["side_um"], 2_000.0);
    assert_eq!(truths["chart"]["patches"].as_array().unwrap().len(), 24);
    assert_eq!(truths["chart"]["patches"][18], json!([0.9, 0.9, 0.9]));
    // A micrometer under the objective, in the sample's place.
    let loaded = invoke(
        &client,
        "/simulation/load_target",
        json!({"kind": "micrometer"}),
    )
    .await;
    assert_eq!(loaded["status"], "completed", "{loaded}");
    assert_eq!(
        loaded["output"],
        json!({"kind": "micrometer", "centre": [2_000.0, 2_000.0]})
    );
    assert_eq!(client.get("/simulation/sample").await.json(), Value::Null);
    assert_eq!(
        client.get("/simulation/target").await.json(),
        loaded["output"]
    );
    assert_eq!(instrument.virtual_camera().unwrap().sample(), None);
    assert_eq!(
        instrument.virtual_camera().unwrap().target(),
        Some(tetera_sim::Target::Micrometer {
            centre: (2_000.0, 2_000.0)
        })
    );
    // The chart where it is asked for; half a place refused.
    let chart = invoke(
        &client,
        "/simulation/load_target",
        json!({"kind": "colour_chart", "x": 2_500.0, "y": 2_600.0}),
    )
    .await;
    assert_eq!(chart["output"]["centre"], json!([2_500.0, 2_600.0]));
    let half = invoke(
        &client,
        "/simulation/load_target",
        json!({"kind": "micrometer", "x": 1.0}),
    )
    .await;
    assert_eq!(half["status"], "error", "{half}");
    assert_eq!(
        client.get("/simulation/target").await.json()["kind"],
        "colour_chart"
    );
    // A sample loaded takes it away; unloaded, the slide is bare.
    invoke(&client, "/simulation/load", json!({"seed": 7})).await;
    assert_eq!(client.get("/simulation/target").await.json(), Value::Null);
    assert_eq!(instrument.virtual_camera().unwrap().target(), None);
    invoke(
        &client,
        "/simulation/load_target",
        json!({"kind": "micrometer"}),
    )
    .await;
    invoke(&client, "/simulation/unload", json!({})).await;
    assert_eq!(client.get("/simulation/target").await.json(), Value::Null);
    assert_eq!(
        (
            instrument.virtual_camera().unwrap().target(),
            instrument.virtual_camera().unwrap().sample()
        ),
        (None, None)
    );
    assert_eq!(instrument.describe()["target"], Value::Null);
    client.stop().await;
}

#[tokio::test]
async fn simulation_loads_and_unloads_a_sample() {
    let scratch = Scratch::new();
    let (client, instrument) = client(&scratch).await;
    assert_eq!(
        client.get("/simulation/sample").await.json(),
        json!({"seed": 7, "thickness": 4.0, "folds": false})
    );
    let done = invoke(
        &client,
        "/simulation/load",
        json!({"seed": 8, "folds": true}),
    )
    .await;
    assert_eq!(done["status"], "completed", "{done}");
    assert_eq!(
        done["output"],
        json!({"seed": 8, "thickness": 4.0, "folds": true})
    );
    assert_eq!(instrument.sample().map(|s| s.seed), Some(8));
    assert_eq!(
        instrument
            .virtual_camera()
            .unwrap()
            .sample()
            .map(|s| s.section().folds),
        Some(true)
    );
    assert_eq!(client.get("/simulation/sample").await.json()["seed"], 8);
    // A section the simulator doesn't make: refused, and nothing changes.
    let refused = invoke(
        &client,
        "/simulation/load",
        json!({"seed": 1, "thickness": 9.0}),
    )
    .await;
    assert_eq!(refused["status"], "error", "{refused}");
    assert!(
        refused["error"].to_string().contains("invalid_argument"),
        "{refused}"
    );
    assert_eq!(instrument.sample().map(|s| s.seed), Some(8));
    // A surface of its own (P3.05a), tilted about the start; and one too steep, refused.
    let surface = json!({"tilt_um_per_mm": [-4.0, 1.5], "bow_um": 0.0});
    let done = invoke(
        &client,
        "/simulation/load",
        json!({"seed": 9, "surface": surface}),
    )
    .await;
    assert_eq!(done["status"], "completed", "{done}");
    assert_eq!(
        done["output"]["surface"]["tilt_um_per_mm"],
        json!([-4.0, 1.5])
    );
    let tilt = instrument.surface().map(|s| s.tilt);
    assert_eq!(tilt, Some([-4.0, 1.5]));
    let steep = invoke(
        &client,
        "/simulation/load",
        json!({"seed": 1, "surface": {"tilt_um_per_mm": [0.0, 21.0]}}),
    )
    .await;
    assert_eq!(steep["status"], "error", "{steep}");
    assert!(steep["error"].to_string().contains("20 µm/mm"), "{steep}");
    assert_eq!(instrument.sample().map(|s| s.seed), Some(9));
    // A section in pieces (P3.09b″), and one in too many, refused.
    let pieces = json!([{"centre_um": [1_000.0, 2_000.0], "radii_um": [600.0, 400.0]}]);
    let done = invoke(
        &client,
        "/simulation/load",
        json!({"seed": 10, "pieces": pieces}),
    )
    .await;
    assert_eq!(done["status"], "completed", "{done}");
    assert_eq!(done["output"]["pieces"], pieces);
    assert_eq!(
        client.get("/simulation/sample").await.json()["pieces"],
        pieces
    );
    let seen = instrument.virtual_camera().unwrap().sample().unwrap();
    assert_eq!(seen.section().pieces.as_slice().len(), 1);
    assert_eq!(seen.tissue(3_000.0, 2_000.0), 0.0, "glass beyond it");
    // The ground truth reads it: glass beyond the piece, and no nucleus there.
    let beyond = json!({"x": [1_800.0, 2_400.0], "y": [1_900.0, 2_100.0]});
    let truth = invoke(
        &client,
        "/simulation/ground_truth",
        json!({"region": beyond, "step": 50.0}),
    )
    .await;
    assert_eq!(truth["status"], "completed", "{truth}");
    let tissue: Vec<f64> = serde_json::from_value(truth["output"]["tissue"].clone()).unwrap();
    assert!(
        !tissue.is_empty() && tissue.iter().all(|t| *t == 0.0),
        "{truth}"
    );
    assert_eq!(truth["output"]["nuclei"], json!([]));
    let piece = json!({"centre_um": [0.0, 0.0], "radii_um": [500.0, 500.0]});
    let many = invoke(
        &client,
        "/simulation/load",
        json!({"seed": 1, "pieces": [piece, piece, piece, piece, piece]}),
    )
    .await;
    assert_eq!(many["status"], "error", "{many}");
    assert!(many["error"].to_string().contains("at most 4"), "{many}");
    assert_eq!(instrument.sample().map(|s| s.seed), Some(10));
    // Not a seed at all: refused before it runs.
    let invalid = client
        .post_json("/simulation/load", Some(&json!({"seed": "seven"})))
        .await;
    assert_eq!(invalid.status, 422);
    let done = invoke(&client, "/simulation/unload", json!({})).await;
    assert_eq!(done["status"], "completed", "{done}");
    assert_eq!(client.get("/simulation/sample").await.json(), Value::Null);
    assert_eq!(instrument.virtual_camera().unwrap().sample(), None);
    client.stop().await;
}

#[tokio::test]
async fn simulation_gives_the_ground_truth_of_the_sample_on_the_stage() {
    let scratch = Scratch::new();
    let (client, instrument) = client(&scratch).await;
    let region = json!({"x": [1_900.0, 2_100.0], "y": [1_950.0, 2_050.0]});
    let done = invoke(
        &client,
        "/simulation/ground_truth",
        json!({"region": region, "step": 50.0}),
    )
    .await;
    assert_eq!(done["status"], "completed", "{done}");
    let truth = &done["output"];
    assert_eq!(truth["size"], json!([5, 3]));
    assert_eq!(truth["origin_um"], json!([1_900.0, 1_950.0]));
    // At the start, the pivot, the section's lower face is in focus at `section_z`; the
    // grid's middle point is there.
    assert_eq!(truth["lower_face_z_um"][7], 1_000.0);
    assert_eq!(truth["middle_z_um"][7], 1_002.0);
    let seen = instrument.virtual_camera().unwrap().sample().unwrap();
    let nuclei = truth["nuclei"].as_array().unwrap();
    assert!(!nuclei.is_empty(), "{truth}");
    let n = &nuclei[0];
    let (x, y) = (
        n["centre_um"][0].as_f64().unwrap(),
        n["centre_um"][1].as_f64().unwrap(),
    );
    let depth = n["depth_um"].as_f64().unwrap();
    assert_eq!(
        n["z_um"].as_f64().unwrap(),
        1_000.0 + seen.lower_face(x, y) + depth
    );
    // Without the nuclei; a grid too large, refused; no sample, none.
    let surface_only = invoke(
        &client,
        "/simulation/ground_truth",
        json!({"region": region, "step": 50.0, "nuclei": false}),
    )
    .await;
    assert_eq!(surface_only["output"]["nuclei"], json!([]));
    let large = invoke(
        &client,
        "/simulation/ground_truth",
        json!({"region": region, "step": 0.1}),
    )
    .await;
    assert_eq!(large["status"], "error", "{large}");
    assert!(
        large["error"].to_string().contains("invalid_argument"),
        "{large}"
    );
    invoke(&client, "/simulation/unload", json!({})).await;
    let none = invoke(
        &client,
        "/simulation/ground_truth",
        json!({"region": region, "step": 50.0}),
    )
    .await;
    assert!(none["error"].to_string().contains("not_found"), "{none}");
    client.stop().await;
}

#[test]
fn the_roots_are_made_and_the_settings_kept_in_the_data_root() {
    let scratch = Scratch::new();
    let roots = Roots::make(scratch.0.join("d"), scratch.0.join("s")).unwrap();
    assert!(roots.data.is_dir() && roots.scratch.is_dir());
    assert_eq!(roots.settings(), scratch.0.join("d").join("settings"));
    std::fs::write(scratch.0.join("file"), "").unwrap();
    assert!(Roots::make(scratch.0.join("file").join("d"), scratch.0.join("s")).is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn the_service_serves_on_a_port_until_asked_to_stop() {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let scratch = Scratch::new();
    let roots = Roots::make(scratch.0.join("data"), scratch.0.join("scratch")).unwrap();
    let service = build(Arc::new(instrument()), roots).unwrap();
    assert!(format!("{service:?}").contains("Service"));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let serving = tokio::spawn(service.serve(listener, async move {
        let _ = stopped.await;
    }));
    let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
    let request =
        format!("GET /system/version HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n");
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.unwrap();
    assert!(answer.starts_with("HTTP/1.1 200"), "{answer}");
    assert!(!serving.is_finished(), "serving until asked to stop");
    stop.send(()).unwrap();
    tokio::time::timeout(Duration::from_secs(10), serving)
        .await
        .expect("it stops within its grace")
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn simulation_shows_imperfections_on_demand() {
    let scratch = Scratch::new();
    let (client, instrument) = client(&scratch).await;
    let done = invoke(
        &client,
        "/simulation/inject",
        json!({"imperfection": "stage_alarm"}),
    )
    .await;
    assert_eq!(done["status"], "completed", "{done}");
    assert_eq!(
        instrument.virtual_stage().unwrap().grbl_state(),
        GrblState::Alarm
    );
    let unknown = client
        .post_json(
            "/simulation/inject",
            Some(&json!({"imperfection": "camera_fire"})),
        )
        .await;
    assert_eq!(unknown.status, 422);
    client.stop().await;
}

/// Steps `instrument`'s clock a millisecond at a time while `work` runs: its result.
async fn stepping<T>(instrument: &Instrument, work: impl std::future::Future<Output = T>) -> T {
    let clock = instrument.clock.clone();
    let (stop, mut stopped) = tokio::sync::oneshot::channel::<()>();
    let stepper = tokio::spawn(async move {
        loop {
            if stopped.try_recv().is_ok() {
                break;
            }
            clock.step(Duration::from_millis(1)).unwrap();
            tokio::time::sleep(Duration::from_micros(300)).await;
        }
    });
    let out = work.await;
    let _ = stop.send(());
    stepper.await.unwrap();
    out
}

/// A position as JSON's x, y and z.
fn xyz(v: &Value) -> [f64; 3] {
    ["x", "y", "z"].map(|k| v[k].as_f64().unwrap_or(f64::NAN))
}

#[tokio::test(flavor = "multi_thread")]
async fn a_move_through_http_takes_the_time_the_stage_says_and_is_watched_as_it_goes() {
    use tetera_core::{StagePos, Um};
    use tetera_sim::Profile;
    let scratch = Scratch::new();
    let (client, instrument) = serve(&scratch, stepped()).await;
    assert_eq!(
        xyz(&client.get("/stage/position").await.json()),
        [2_000.0, 2_000.0, 1_002.0]
    );
    assert_eq!(client.get("/stage/state").await.json(), "idle");
    let mut ws = client.websocket("/stage/ws").await;
    ws.send_json(&json!({"messageType": "addPropertyObservation", "data": {"position": true}}))
        .await;
    // A bad request after it: its answer means the observation is in place.
    ws.send_json(&json!({"messageType": "addPropertyObservation", "data": {"nothing": true}}))
        .await;
    ws.receive_json().await;
    let config = instrument.virtual_stage().unwrap().config();
    let limits = config.axes.map(|a| a.limits);
    let (from, to) = (
        StagePos::new(Um(2_000.0), Um(2_000.0), Um(1_002.0)),
        StagePos::new(Um(2_500.0), Um(2_000.0), Um(1_002.0)),
    );
    let expected = Profile::new(from, to, Some(5_000.0), &limits)
        .unwrap()
        .duration();
    let start = instrument.clock.now();
    let done = stepping(
        &instrument,
        invoke(
            &client,
            "/stage/move_to",
            json!({"x": 2_500.0, "y": 2_000.0, "z": 1_002.0, "speed": 5_000.0}),
        ),
    )
    .await;
    assert_eq!(done["status"], "completed", "{done}");
    assert_eq!(
        xyz(&done["output"]["position"]),
        [2_500.0, 2_000.0, 1_002.0]
    );
    // Its reading is the first report after the stage stopped: within a report's period
    // and latency of the move's own time.
    let at = Duration::from_nanos(done["output"]["at"].as_u64().unwrap());
    let took = at.saturating_sub(start.as_duration());
    let late = config.report_period + config.report_latency;
    assert!(
        took >= expected && took <= expected + late + Duration::from_millis(2),
        "took {took:?}, the move {expected:?}"
    );
    // Watched over WebSocket: the position on its way.
    let mut seen = Vec::new();
    while let Some(message) = ws.receive_json_within(Duration::from_millis(200)).await {
        if message["messageType"] == "propertyStatus" {
            seen.push(xyz(&message["data"]["position"])[0]);
        }
    }
    let between = seen
        .iter()
        .filter(|x| **x > 2_000.0 && **x < 2_500.0)
        .count();
    assert!(between >= 3, "positions on the way: {seen:?}");
    assert!(seen.windows(2).all(|w| w[1] >= w[0]), "in order: {seen:?}");
    assert_eq!(seen.last().copied(), Some(2_500.0));
    assert_eq!(client.get("/stage/state").await.json(), "idle");
    client.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stage_alarm_is_a_hardware_error_and_homing_clears_it() {
    let scratch = Scratch::new();
    let (client, instrument) = serve(&scratch, stepped()).await;
    invoke(
        &client,
        "/simulation/inject",
        json!({"imperfection": "stage_alarm"}),
    )
    .await;
    // The alarm, and why, as the stage said it. Why comes on a thread of its own: an alarm the
    // watcher sees first says the stage didn't say why, until its next look.
    let alarm = stepping(&instrument, async {
        let mut alarm = Value::Null;
        for _ in 0..3_000 {
            alarm = client.get("/stage/alarm").await.json();
            if alarm == "an alarm stopped the stage" {
                break;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        alarm
    })
    .await;
    assert_eq!(alarm, "an alarm stopped the stage");
    assert_eq!(client.get("/stage/state").await.json(), "alarm");
    let refused = stepping(
        &instrument,
        invoke(&client, "/stage/move_by", json!({"dx": 100.0})),
    )
    .await;
    assert_eq!(refused["status"], "error", "{refused}");
    let said = refused["error"].to_string();
    assert!(said.contains("hardware"), "{said}");
    let homed = stepping(&instrument, invoke(&client, "/stage/home", json!({}))).await;
    assert_eq!(homed["status"], "completed", "{homed}");
    assert_eq!(xyz(&homed["output"]["position"]), [0.0, 0.0, 0.0]);
    assert_eq!(
        client.get("/stage/alarm").await.json(),
        Value::Null,
        "homed"
    );
    let moved = stepping(
        &instrument,
        invoke(&client, "/stage/move_by", json!({"dx": 100.0})),
    )
    .await;
    assert_eq!(moved["status"], "completed", "{moved}");
    // A target beyond the travel: refused as an invalid argument.
    let beyond = stepping(
        &instrument,
        invoke(
            &client,
            "/stage/move_to",
            json!({"x": 1e9, "y": 0.0, "z": 0.0}),
        ),
    )
    .await;
    assert!(
        beyond["error"].to_string().contains("invalid_argument"),
        "{beyond}"
    );
    client.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cancelled_move_stops_the_stage_and_a_jog_ends_on_request() {
    let scratch = Scratch::new();
    let (client, instrument) = client(&scratch).await;
    let started = client
        .post_json(
            "/stage/move_to",
            Some(&json!({"x": 60_000.0, "y": 2_000.0, "z": 1_002.0, "speed": 2_000.0})),
        )
        .await;
    let href = started.json()["href"]
        .as_str()
        .unwrap()
        .replace("http://testserver", "");
    for _ in 0..200 {
        if client.get("/stage/state").await.json() == "moving" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert_eq!(client.get("/stage/state").await.json(), "moving");
    assert_eq!(
        client.get("/stage/moving").await.json(),
        true,
        "moving as it moves"
    );
    client.delete(&href).await;
    let mut status = Value::Null;
    for _ in 0..500 {
        status = client.get(&href).await.json();
        if !matches!(status["status"].as_str(), Some("pending" | "running")) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(status["status"], "cancelled", "{status}");
    let x = instrument.virtual_stage().unwrap().position().x.um();
    assert!(x > 2_000.0 && x < 60_000.0, "stopped on the way, at {x}");
    assert!(instrument.virtual_stage().unwrap().grbl_state() == GrblState::Idle);
    // A jog, then its end.
    let jog = invoke(
        &client,
        "/stage/jog",
        json!({"axis": "y", "speed": 1_000.0}),
    )
    .await;
    assert_eq!(jog["status"], "completed", "{jog}");
    assert_eq!(
        instrument.virtual_stage().unwrap().grbl_state(),
        GrblState::Jog
    );
    let ended = invoke(&client, "/stage/stop_jog", json!({})).await;
    assert_eq!(ended["status"], "completed", "{ended}");
    assert_eq!(ended["output"]["state"], "idle");
    let halted = invoke(&client, "/stage/halt", json!({})).await;
    assert_eq!(halted["status"], "completed", "{halted}");
    assert_eq!(client.get("/stage/moving").await.json(), false, "still");
    // The speed of moves that name none.
    assert_eq!(client.get("/stage/speed").await.json(), json!(5_000.0));
    assert_eq!(
        client.put_json("/stage/speed", &json!(0.0)).await.status,
        422
    );
    assert_eq!(
        client
            .put_json("/stage/speed", &json!(10_000.0))
            .await
            .status,
        201
    );
    assert_eq!(client.get("/stage/speed").await.json(), json!(10_000.0));
    let caps = client.get("/stage/capabilities").await.json();
    assert_eq!(caps["axes"].as_array().map(Vec::len), Some(3), "{caps}");
    client.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_camera_is_configured_property_by_property_and_streams() {
    let scratch = Scratch::new();
    let (client, instrument) = client(&scratch).await;
    let caps = client.get("/camera/capabilities").await.json();
    assert_eq!(caps["modes"].as_array().map(Vec::len), Some(3), "{caps}");
    assert_eq!(
        client.get("/camera/mode").await.json(),
        1,
        "the binned live mode (D5)"
    );
    assert_eq!(client.get("/camera/bit_depth").await.json(), 8);
    assert_eq!(client.get("/camera/exposure").await.json(), json!(10.0));
    assert_eq!(
        client
            .put_json("/camera/exposure", &json!(20.0))
            .await
            .status,
        201
    );
    assert_eq!(client.get("/camera/exposure").await.json(), json!(20.0));
    assert_eq!(
        client.get("/camera/config").await.json()["exposure"],
        json!(20.0)
    );
    for (path, refused) in [
        ("/camera/exposure", json!(50_000.0)),
        ("/camera/exposure", json!(-1.0)),
        ("/camera/mode", json!(7)),
        ("/camera/gain", json!(100.0)),
        ("/camera/bit_depth", json!(10)),
        ("/camera/binning", json!({"x": 4, "y": 4})),
        // The virtual camera takes an ROI on its step of 2 (P4.06a′).
        (
            "/camera/roi",
            json!({"x": 1, "y": 0, "width": 8, "height": 8}),
        ),
    ] {
        let answer = client.put_json(path, &refused).await;
        assert_eq!(answer.status, 422, "{path} = {refused}: {}", answer.json());
    }
    assert_eq!(
        client.put_json("/camera/bit_depth", &json!(8)).await.status,
        201
    );
    assert_eq!(client.get("/camera/bit_depth").await.json(), 8);
    let format = client.get("/camera/pixel_format").await.json();
    assert!(format.to_string().contains('8'), "{format}");
    assert_eq!(client.put_json("/camera/mode", &json!(2)).await.status, 201);
    assert_eq!(client.get("/camera/mode").await.json(), 2);
    // All at once: the configuration with its exposure changed.
    let mut config = client.get("/camera/config").await.json();
    config["exposure"] = json!(30.0);
    assert_eq!(client.put_json("/camera/config", &config).await.status, 201);
    assert_eq!(client.get("/camera/exposure").await.json(), json!(30.0));
    config["mode"] = json!(9);
    assert_eq!(client.put_json("/camera/config", &config).await.status, 422);
    assert_eq!(
        client.put_json("/camera/gain", &json!(4.0)).await.status,
        201
    );
    assert_eq!(client.get("/camera/gain").await.json(), json!(4.0));
    assert_eq!(
        client.get("/camera/binning").await.json(),
        json!({"x": 1, "y": 1})
    );
    // An ROI on the step is taken, and cleared with the configuration: teta-wot takes a body
    // of `null` for none.
    let roi = json!({"x": 2, "y": 4, "width": 8, "height": 6});
    assert_eq!(client.put_json("/camera/roi", &roi).await.status, 201);
    assert_eq!(client.get("/camera/roi").await.json(), roi);
    assert_eq!(
        client.put_json("/camera/roi", &Value::Null).await.status,
        422
    );
    let mut config = client.get("/camera/config").await.json();
    config["roi"] = Value::Null;
    assert_eq!(client.put_json("/camera/config", &config).await.status, 201);
    assert_eq!(client.get("/camera/roi").await.json(), Value::Null);
    let start = client.get("/camera/white_balance").await.json();
    let gains = [&start["red"], &start["green"], &start["blue"]].map(|g| g.as_f64().unwrap());
    assert!(
        gains
            .iter()
            .zip(instrument.white_balance())
            .all(|(a, b)| (a - b).abs() < 1e-12),
        "balanced for the light at the start: {gains:?}"
    );
    let balance = json!({"red": 1.5, "green": 1.0, "blue": 0.8});
    assert_eq!(
        client
            .put_json("/camera/white_balance", &balance)
            .await
            .status,
        201
    );
    assert_eq!(client.get("/camera/white_balance").await.json(), balance);
    assert_eq!(
        client
            .put_json("/camera/white_balance", &json!({"red": 1.5}))
            .await
            .status,
        422
    );
    // The stream, into the frame bus.
    assert_eq!(client.get("/camera/streaming").await.json(), false);
    let latest = instrument.bus.latest();
    let started = invoke(&client, "/camera/start_streaming", json!({})).await;
    assert_eq!(started["status"], "completed", "{started}");
    assert_eq!(client.get("/camera/streaming").await.json(), true);
    let mut frames = Value::Null;
    for _ in 0..500 {
        frames = client.get("/camera/frames").await.json();
        if frames["delivered"].as_u64().unwrap_or(0) >= 3 {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(frames["delivered"].as_u64().unwrap_or(0) >= 3, "{frames}");
    let on_the_bus = latest
        .recv(Duration::from_secs(5))
        .expect("a frame on the bus");
    assert_eq!(on_the_bus.meta().mode, 2);
    assert!(instrument.bus.published() >= 3);
    drop((on_the_bus, latest));
    let last = client.get("/camera/last_frame").await.json();
    assert_eq!(last["mode"], 2, "{last}");
    assert!(last["position"].is_object(), "{last}");
    let live = client.put_json("/camera/exposure", &json!(5.0)).await;
    assert_eq!(live.status, 201, "taken while streaming (P4.06a)");
    let again = invoke(&client, "/camera/start_streaming", json!({})).await;
    assert_eq!(again["status"], "error", "a second start: {again}");
    let stopped = invoke(&client, "/camera/stop_streaming", json!({})).await;
    assert_eq!(stopped["status"], "completed", "{stopped}");
    assert_eq!(client.get("/camera/streaming").await.json(), false);
    let after = client.get("/camera/frames").await.json()["delivered"].clone();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(
        client.get("/camera/frames").await.json()["delivered"],
        after
    );
    // Streaming when the server stops: the stream stops with it.
    let started = invoke(&client, "/camera/start_streaming", json!({})).await;
    assert_eq!(started["status"], "completed", "{started}");
    client.stop().await;
    assert!(!instrument.camera.is_streaming(), "stopped with the server");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_white_balance_is_balanced_for_the_light_as_it_is_now_and_saved() {
    let scratch = Scratch::new();
    let (started, now);
    {
        let (client, instrument) = client(&scratch).await;
        started = client.get("/camera/white_balance").await.json();
        let gains =
            |balance: &Value| ["red", "green", "blue"].map(|c| balance[c].as_f64().unwrap());
        let own = json!({"red": 1.5, "green": 1.0, "blue": 0.8});
        assert_eq!(
            client.put_json("/camera/white_balance", &own).await.status,
            201
        );
        // The light made cooler: balanced for it as it is now, not as it was at the start.
        let cooler = client
            .put_json("/illumination/colour_temperature", &json!(6_000.0))
            .await;
        assert!(cooler.status.is_success(), "{}", cooler.json());
        let balanced = invoke(&client, "/camera/balance_for_light", json!({})).await;
        assert_eq!(balanced["status"], "completed", "{balanced}");
        now = client.get("/camera/white_balance").await.json();
        assert_eq!(balanced["output"], now);
        assert_eq!(gains(&now), instrument.white_balance());
        assert!(
            (gains(&now)[2] - gains(&started)[2]).abs() > 1e-3,
            "for 6000 K, not the start's 3200 K: {now} against {started}"
        );
        client.stop().await;
    }
    // Saved: the next start has it, not the balance set before it.
    let (client, _) = client(&scratch).await;
    assert_eq!(client.get("/camera/white_balance").await.json(), now);
    client.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_stages_watcher_ends_with_the_server() {
    use crate::stage::StageThing;
    use tetera_core::{StagePos, Um};
    let scratch = Scratch::new();
    let (client, instrument) = client(&scratch).await;
    let thing = client
        .runtime()
        .thing_ref::<StageThing>("stage")
        .expect("the stage Thing");
    let thing = Arc::clone(teta_wot::prelude::ThingRef::thing(&thing));
    let shown = thing.shown_position();
    client.stop().await;
    instrument
        .stage
        .move_to(StagePos::new(Um(2_200.0), Um(2_000.0), Um(1_002.0)), None)
        .unwrap();
    instrument.stage.wait(Duration::from_secs(10)).unwrap();
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(
        thing.shown_position(),
        shown,
        "nothing watches once it stops"
    );
}

#[test]
fn a_streams_frames_and_drops_are_counted() {
    use crate::camera::CameraThing;
    use tetera_core::frame::pool::HostAllocator;
    use tetera_core::{FrameLayout, FramePool, PixelFormat};
    let thing = Arc::new(CameraThing::default());
    let sink = thing.sink_for_tests();
    let layout = FrameLayout::new(PixelFormat::Mono8, 4, 4).unwrap();
    let pool = FramePool::new(layout, 2, &HostAllocator).unwrap();
    for (seq, dropped) in [(0, 0), (3, 2), (7, 3)] {
        let mut frame = pool.try_take().expect("a buffer");
        frame.meta_mut().seq = seq;
        frame.meta_mut().dropped_before = dropped;
        teta_wot_sink_deliver(&*sink, frame.freeze());
    }
    let count = thing.frame_count();
    assert_eq!((count.delivered, count.dropped), (3, 5));
    assert_eq!(thing.last_seq(), Some(7));
    assert_eq!(pool.stats().in_use, 0, "the bus keeps no frame");
}

fn teta_wot_sink_deliver(sink: &dyn tetera_hal::camera::FrameSink, frame: tetera_core::Frame) {
    sink.deliver(frame);
}

#[tokio::test]
async fn the_objective_fitted_is_said_by_name() {
    let scratch = Scratch::new();
    let (client, instrument) = client(&scratch).await;
    let names: Vec<String> = client
        .get("/objective/catalogue")
        .await
        .json()
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["name"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(names, ["5x", "10x", "20x", "50x"]);
    assert_eq!(client.get("/objective/fitted").await.json(), "20x");
    assert_eq!(
        client
            .put_json("/objective/fitted", &json!("50x"))
            .await
            .status,
        201
    );
    assert_eq!(
        client.get("/objective/objective").await.json()["magnification"],
        50.0
    );
    assert_eq!(
        instrument.camera.capabilities().model,
        "Tetera virtual MIChrome 20"
    );
    assert_eq!(
        client
            .put_json("/objective/fitted", &json!("7x"))
            .await
            .status,
        422
    );
    assert_eq!(
        client.get("/objective/fitted").await.json(),
        "50x",
        "unchanged"
    );
    // teta-wot takes a `null` body as missing, as FastAPI does: `remove` says none is.
    assert_eq!(
        client
            .put_json("/objective/fitted", &Value::Null)
            .await
            .status,
        422
    );
    let removed = invoke(&client, "/objective/remove", json!({})).await;
    assert_eq!(removed["status"], "completed", "{removed}");
    assert_eq!(client.get("/objective/fitted").await.json(), Value::Null);
    assert_eq!(client.get("/objective/objective").await.json(), Value::Null);
    client.stop().await;
}

#[tokio::test]
async fn the_light_is_turned_dimmed_and_warmed() {
    let scratch = Scratch::new();
    let (client, instrument) = client(&scratch).await;
    assert_eq!(client.get("/illumination/on").await.json(), true);
    assert_eq!(
        client.get("/illumination/intensity").await.json(),
        json!(1.0)
    );
    assert_eq!(
        client
            .put_json("/illumination/intensity", &json!(0.25))
            .await
            .status,
        201
    );
    assert_eq!(
        client.get("/illumination/intensity").await.json(),
        json!(0.25)
    );
    assert!((instrument.virtual_light().unwrap().light().intensity - 250.0).abs() < 1e-3);
    assert_eq!(
        client
            .put_json("/illumination/intensity", &json!(1.5))
            .await
            .status,
        422
    );
    assert_eq!(
        client
            .put_json("/illumination/colour_temperature", &json!(5_000.0))
            .await
            .status,
        201
    );
    assert_eq!(
        client.get("/illumination/colour_temperature").await.json(),
        json!(5_000.0)
    );
    assert_eq!(
        client
            .put_json("/illumination/colour_temperature", &json!(9_000.0))
            .await
            .status,
        422
    );
    assert_eq!(
        client
            .put_json("/illumination/on", &json!(false))
            .await
            .status,
        201
    );
    assert_eq!(instrument.virtual_light().unwrap().light().intensity, 0.0);
    assert_eq!(client.get("/illumination/on").await.json(), false);
    let caps = client.get("/illumination/capabilities").await.json();
    assert_eq!(caps["channels"][0]["name"], "transmitted", "{caps}");
    client.stop().await;
}

/// Publishes `n` frames into `instrument`'s bus, 10 ms apart, each exposed now.
fn publish_frames(instrument: &Instrument, n: u64) {
    use tetera_core::frame::format::BayerPattern;
    use tetera_core::frame::pool::HostAllocator;
    use tetera_core::{FrameLayout, FramePool, PixelFormat};
    let format = PixelFormat::Bayer8 {
        pattern: BayerPattern::Rggb,
    };
    let pool = FramePool::new(
        FrameLayout::new(format, 256, 192).unwrap(),
        8,
        &HostAllocator,
    )
    .unwrap();
    for seq in 1..=n {
        let mut f = pool.take(Duration::from_secs(5)).unwrap();
        f.data_mut().fill(if seq % 2 == 0 { 255 } else { 90 });
        let now = instrument.clock.now();
        let meta = f.meta_mut();
        meta.seq = seq;
        meta.exposure_start = now;
        meta.exposure_end = now;
        instrument.bus.publish(f.freeze());
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_preview_plays_as_mjpeg_and_bad_queries_are_refused() {
    use futures_util::StreamExt;
    let scratch = Scratch::new();
    let (client, instrument) = client(&scratch).await;
    let response = client
        .stream("/api/v1/preview/mjpeg?width=64&height=64&quality=60")
        .await;
    assert_eq!(response.status(), 200);
    assert_eq!(
        response.headers()["content-type"],
        "multipart/x-mixed-replace; boundary=tetera-frame"
    );
    let publisher = {
        let instrument = instrument.clone();
        std::thread::spawn(move || publish_frames(&instrument, 30))
    };
    let mut body = response.into_body().into_data_stream();
    let mut parts = Vec::new();
    while parts.len() < 3 {
        let chunk = tokio::time::timeout(Duration::from_secs(10), body.next())
            .await
            .expect("a part within 10 s")
            .expect("the stream goes on")
            .unwrap();
        parts.push(chunk);
    }
    for part in &parts {
        let text = String::from_utf8_lossy(&part[..part.len().min(80)]).to_string();
        assert!(
            text.starts_with("--tetera-frame\r\nContent-Type: image/jpeg\r\nContent-Length: "),
            "{text}"
        );
        let head_end = part.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
        let length: usize = text
            ["--tetera-frame\r\nContent-Type: image/jpeg\r\nContent-Length: ".len()..]
            .split("\r\n")
            .next()
            .unwrap()
            .parse()
            .unwrap();
        assert_eq!(part.len(), head_end + length + 2, "the JPEG, then CRLF");
        let jpeg = tetera_imaging::jpeg::decode_rgb(&part[head_end..head_end + length]).unwrap();
        assert_eq!((jpeg.width(), jpeg.height()), (64, 48));
    }
    publisher.join().unwrap();
    for bad in [
        "zoom=2",
        "quality=0",
        "width=8",
        "height=9000",
        "max_rate=0",
    ] {
        let r = client.stream(&format!("/api/v1/preview/mjpeg?{bad}")).await;
        assert_eq!(r.status(), 400, "{bad}");
    }
    // Its end with the server is tested over a real socket, in `preview::tests`: the
    // in-process client has no shutdown.
    drop(body);
    client.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_live_statistics_and_the_page_are_served() {
    let scratch = Scratch::new();
    let (client, instrument) = client(&scratch).await;
    assert_eq!(client.get("/preview/statistics").await.json(), Value::Null);
    let publisher = {
        let instrument = instrument.clone();
        std::thread::spawn(move || publish_frames(&instrument, 30))
    };
    publisher.join().unwrap();
    let mut stats = Value::Null;
    for _ in 0..200 {
        stats = client.get("/preview/statistics").await.json();
        if !stats.is_null() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(
        stats["histogram"][1].as_array().map(Vec::len),
        Some(256),
        "{stats}"
    );
    assert_eq!(stats["mask"], json!([48, 32]));
    assert!(stats["seq"].as_u64().is_some_and(|s| s >= 1));
    let page = client.get("/live-view").await;
    assert_eq!(page.status, 200);
    assert!(
        page.header("content-type")
            .is_some_and(|t| t.starts_with("text/html"))
    );
    let html = page.text();
    assert!(
        html.contains("/preview/stream") && html.contains("TPV1") && html.contains("/stage/jog")
    );
    // Nothing works them out once the server stops.
    let thing = client
        .runtime()
        .thing_ref::<crate::preview::PreviewThing>("preview")
        .expect("the preview Thing");
    let thing = Arc::clone(teta_wot::prelude::ThingRef::thing(&thing));
    assert!(thing.statistics_running());
    client.stop().await;
    assert!(
        !thing.statistics_running(),
        "the statistics' thread stopped"
    );
    let before = thing.statistics_seq();
    publish_frames(&instrument, 30);
    assert_eq!(thing.statistics_seq(), before, "nothing new");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_jobs_are_followed_listed_and_cancelled_over_http() {
    use tetera_jobs::{JobKind, JobService};
    let scratch = Scratch::new();
    let roots = Roots::make(scratch.0.join("data"), scratch.0.join("scratch")).unwrap();
    let service = crate::build_with(
        Arc::new(instrument()),
        roots,
        &crate::JobsOptions {
            compute_workers: 1,
            ..crate::JobsOptions::default()
        },
    )
    .unwrap();
    let jobs: Arc<JobService> = service.jobs().clone();
    assert_eq!(jobs.config().compute_workers, 1, "the server's own options");
    assert!(
        scratch
            .0
            .join("data")
            .join(crate::server::DATABASE)
            .exists()
    );
    let client = TestClient::start(service.into_inner()).await.unwrap();
    let mut changes = client.events("/jobs/changed").await;
    assert_eq!(client.get("/jobs/active").await.json(), json!([]));
    let (go, gate) = std::sync::mpsc::channel::<()>();
    let gated = jobs
        .submit(JobKind::Hardware, "capture", 0, move |ctx| {
            gate.recv().unwrap();
            ctx.progress(0.5, "half way");
            Ok(json!({"frames": 2}))
        })
        .unwrap();
    // Each change comes as an event, and `active` follows.
    let first = changes.next_within(Duration::from_secs(10)).await.unwrap();
    assert_eq!(
        (first["id"].as_str(), first["state"].as_str()),
        (Some(gated.as_str()), Some("queued"))
    );
    let mut active = Value::Null;
    for _ in 0..500 {
        active = client.get("/jobs/active").await.json();
        if active[0]["state"] == "running" {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert_eq!(active[0]["id"], gated.as_str(), "{active}");
    assert_eq!(active[0]["state"], "running", "{active}");
    go.send(()).unwrap();
    let mut states = Vec::new();
    while states.last().map(String::as_str) != Some("succeeded") {
        let e = changes
            .next_within(Duration::from_secs(10))
            .await
            .expect("a change");
        states.push(e["state"].as_str().unwrap().to_string());
    }
    assert!(states.contains(&"running".to_string()), "{states:?}");
    let got = invoke(&client, "/jobs/get", json!({"id": gated})).await;
    assert_eq!(got["output"]["state"], "succeeded", "{got}");
    assert_eq!(got["output"]["result"], json!({"frames": 2}));
    // A running job, cancelled.
    let busy = jobs
        .submit(JobKind::Compute, "denoise", 0, |ctx| {
            ctx.sleep(Duration::from_secs(60))?;
            Ok(json!(null))
        })
        .unwrap();
    while jobs.get(&busy).unwrap().state != tetera_jobs::JobState::Running {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    let cancelled = invoke(&client, "/jobs/cancel", json!({"id": busy})).await;
    assert_eq!(cancelled["output"]["cancel_requested"], true, "{cancelled}");
    let ended = jobs.wait(&busy, Duration::from_secs(5)).unwrap();
    assert_eq!(ended.state, tetera_jobs::JobState::Cancelled);
    let listed = invoke(&client, "/jobs/list", json!({"limit": 1})).await;
    assert_eq!(
        listed["output"][0]["id"],
        busy.as_str(),
        "the newest: {listed}"
    );
    let all = invoke(&client, "/jobs/list", json!({})).await;
    assert_eq!(all["output"].as_array().map(Vec::len), Some(2));
    let thing = client
        .runtime()
        .thing_ref::<crate::jobs::JobsThing>("jobs")
        .expect("the jobs Thing");
    let thing = Arc::clone(teta_wot::prelude::ThingRef::thing(&thing));
    assert!(thing.following());
    for (path, body) in [
        ("/jobs/get", json!({"id": "no such job"})),
        ("/jobs/cancel", json!({"id": "no such job"})),
        ("/jobs/cancel", json!({"id": gated})),
    ] {
        let refused = invoke(&client, path, body.clone()).await;
        assert_eq!(refused["status"], "error", "{path} {body}: {refused}");
    }
    client.stop().await;
    assert!(!thing.following(), "it stops following with the server");
}
