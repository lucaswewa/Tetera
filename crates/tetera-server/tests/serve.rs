//! The binary serving, as a user and the app's end-to-end tests run it: on port 0, read from
//! its listening line; the built app at `/` beside the Things; an app's folder without its
//! page refused at start; a SIGTERM as soon as it listens; a scan far below focus given its
//! frame, as a debug server's simulator renders it; and the Tucsen camera from a session
//! played back, and, with `TETERA_TUCSEN=1`, on the camera unplugged while it streams
//! (P5.03c″). Each server is stopped by its process's id.

use serde_json::Value;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// How long a server may take to say it listens: it assembles the instrument first.
const READY: Duration = Duration::from_secs(120);

/// How long an action, or a job, may take to end on a loaded machine.
const ENDS: Duration = Duration::from_secs(120);

/// A folder of the test's own, removed when it drops.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("tetera-serve-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A configuration in `dir`: port 0, its own data root, the simulator on the CPU with the
/// small sensor, power as dry runs.
fn config(dir: &Path) -> PathBuf {
    config_with(dir, "driver = \"virtual\"", "")
}

/// The same, with `camera`'s lines as the camera's table, and `simulator`'s added to its.
fn config_with(dir: &Path, camera: &str, simulator: &str) -> PathBuf {
    let catalogue = concat!(env!("CARGO_MANIFEST_DIR"), "/../../configs/objectives.toml");
    let text = format!(
        "[server]\nport = 0\n[data]\nroot = {:?}\n[camera]\n{camera}\n\
         [simulator]\ngpu = false\nsensor = \"small\"\n{simulator}\n\
         [objectives]\ncatalogue = {catalogue:?}\n[power]\ndry_run = true\n",
        dir.join("data").display().to_string(),
    );
    let path = dir.join("tetera.toml");
    std::fs::write(&path, text).unwrap();
    path
}

/// The server, started with `args`, and the address its listening line names; or how it
/// ended, with what it said, if it ended first.
fn start(args: &[&str]) -> Result<(Child, String), (ExitStatus, String)> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_tetera-server"))
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the binary starts");
    let stdout = child.stdout.take().unwrap();
    let (said, heard) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(address) = line.strip_prefix("tetera-server: listening on http://") {
                let _ = said.send(address.to_string());
            }
        }
    });
    let began = Instant::now();
    loop {
        if let Ok(address) = heard.recv_timeout(Duration::from_millis(50)) {
            return Ok((child, address));
        }
        if let Some(status) = child.try_wait().unwrap() {
            let mut stderr = String::new();
            child
                .stderr
                .take()
                .unwrap()
                .read_to_string(&mut stderr)
                .unwrap();
            return Err((status, stderr));
        }
        if began.elapsed() > READY {
            child.kill().unwrap();
            panic!("no listening line within {READY:?}");
        }
    }
}

/// A server killed when the test ends, unless it was stopped: a test that fails leaves none
/// running.
struct Serving(Option<Child>);

impl Drop for Serving {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// Stops the server by its process's id, as a service manager does: how it ended.
fn stop(mut child: Child) -> ExitStatus {
    let id = child.id().to_string();
    Command::new("kill").args(["-TERM", &id]).status().unwrap();
    let began = Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            return status;
        }
        if began.elapsed() > Duration::from_secs(30) {
            child.kill().unwrap();
            panic!("it didn't stop within 30 s");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// `GET path` on `address`: the status line, the headers in lower case, and the body.
fn get(address: &str, path: &str) -> (String, String, String) {
    send(
        address,
        format!("GET {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n"),
    )
}

/// `POST path` on `address` with the JSON `body`: as `get` answers.
fn post(address: &str, path: &str, body: &str) -> (String, String, String) {
    with_body(address, "POST", path, body)
}

/// `PUT path` on `address` with the JSON `body`, as a property is written: as `get` answers.
fn put(address: &str, path: &str, body: &str) -> (String, String, String) {
    with_body(address, "PUT", path, body)
}

/// `method path` on `address` with the JSON `body`: as `get` answers.
fn with_body(address: &str, method: &str, path: &str, body: &str) -> (String, String, String) {
    send(
        address,
        format!(
            "{method} {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\
             Content-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        ),
    )
}

/// The status's camera line on `address`, its level and its first reason, once the status has
/// one.
fn camera_line(address: &str) -> (String, String) {
    let began = Instant::now();
    loop {
        let status: Value = serde_json::from_str(&get(address, "/status/status").2).unwrap();
        let found = status["subsystems"]
            .as_array()
            .and_then(|s| s.iter().find(|s| s["name"] == "camera").cloned());
        if let Some(camera) = found {
            let text = |v: &Value| v.as_str().unwrap_or_default().to_string();
            return (text(&camera["level"]), text(&camera["reasons"][0]));
        }
        assert!(began.elapsed() < ENDS, "no status: {status}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// Waits up to `limit` for `done`, polling every 20 ms: how long it took; a panic naming
/// `what` if it didn't come.
fn waited(limit: Duration, what: &str, mut done: impl FnMut() -> bool) -> Duration {
    let began = Instant::now();
    while !done() {
        assert!(began.elapsed() < limit, "{what}: not within {limit:?}");
        std::thread::sleep(Duration::from_millis(20));
    }
    began.elapsed()
}

/// `request` sent to `address`: the status line, the headers in lower case, and the body.
fn send(address: &str, request: String) -> (String, String, String) {
    let mut stream = TcpStream::connect(address).unwrap();
    stream.write_all(request.as_bytes()).unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).unwrap();
    let (head, body) = answer.split_once("\r\n\r\n").unwrap_or((&answer, ""));
    let (status, headers) = head.split_once("\r\n").unwrap_or((head, ""));
    (status.to_string(), headers.to_lowercase(), body.to_string())
}

#[test]
fn the_listening_line_names_the_port_it_was_given_and_the_app_is_served_beside_the_things() {
    let scratch = Scratch::new("app");
    let dist = scratch.0.join("dist");
    std::fs::create_dir_all(dist.join("assets")).unwrap();
    std::fs::write(
        dist.join("index.html"),
        "<!doctype html><title>Tetera</title>",
    )
    .unwrap();
    std::fs::write(dist.join("assets/index-1.css"), "body{}").unwrap();
    std::fs::write(
        dist.join(".packages.json"),
        r#"[{"name": "vue", "version": "3.5.13", "licence": "MIT"}]"#,
    )
    .unwrap();
    let config = config(&scratch.0);
    let (server, address) = start(&[
        "--config",
        config.to_str().unwrap(),
        "--web",
        dist.to_str().unwrap(),
    ])
    .expect("it serves");
    let port: u16 = address.rsplit(':').next().unwrap().parse().unwrap();
    assert!(address.starts_with("127.0.0.1:") && port != 0, "{address}");
    let (status, headers, body) = get(&address, "/");
    assert!(status.ends_with("200 OK"), "{status}");
    assert!(headers.contains("cache-control: no-cache"), "{headers}");
    assert_eq!(body, "<!doctype html><title>Tetera</title>");
    let (status, headers, _) = get(&address, "/assets/index-1.css");
    assert!(status.ends_with("200 OK"), "{status}");
    assert!(headers.contains("content-type: text/css"), "{headers}");
    let (status, _, body) = get(&address, "/system/version");
    assert!(
        status.ends_with("200 OK"),
        "the Things answer still: {status}"
    );
    assert!(body.contains(env!("CARGO_PKG_VERSION")), "{body}");
    // What it is built from, as its build script recorded it (P4.11c′): the commit, when the
    // source had its history, and the crates built into it, with their licences.
    let (_, _, body) = get(&address, "/system/build");
    let build: Value = serde_json::from_str(&body).unwrap();
    assert_eq!(build["repository"], env!("CARGO_PKG_REPOSITORY"));
    let commit = &build["commit"];
    assert!(
        commit.is_null()
            || commit
                .as_str()
                .is_some_and(|c| c.len() == 40 && c.chars().all(|d| d.is_ascii_hexdigit())),
        "{build}"
    );
    let (status, headers, body) = get(&address, "/api/v1/about/licences");
    assert!(status.ends_with("200 OK"), "{status}");
    assert!(
        headers.contains("content-type: application/json"),
        "{headers}"
    );
    let licences: Value = serde_json::from_str(&body).unwrap();
    let crates = licences["crates"].as_array().unwrap();
    assert!(crates.len() > 100, "{}", crates.len());
    assert!(
        crates
            .iter()
            .any(|c| c["name"] == "teta-wot" && c["licence"] == "MIT"),
        "{body}"
    );
    assert!(crates.iter().all(|c| c["licence"].is_string()), "{body}");
    assert!(
        !crates.iter().any(|c| c["name"] == "tetera-api"),
        "the workspace's own crates aren't listed"
    );
    assert_eq!(
        licences["packages"],
        serde_json::json!([{"name": "vue", "version": "3.5.13", "licence": "MIT"}])
    );
    let notices = licences["notices"].as_str().unwrap();
    assert!(notices.starts_with("# Third-party notices"), "{notices}");
    let status = stop(server);
    assert!(status.success(), "{status:?}");
}

#[test]
fn a_sigterm_as_soon_as_it_listens_stops_it_as_asked() {
    // The listening line says the server is ready, its signals' handlers too: a service
    // manager may stop it at once, and it stops as asked, not by the signal (P5.03a).
    let scratch = Scratch::new("term");
    let config = config(&scratch.0);
    let (server, _) = start(&["--config", config.to_str().unwrap()]).expect("it serves");
    let status = stop(server);
    assert!(status.success(), "{status:?}");
}

#[test]
fn an_apps_folder_without_its_page_is_refused_at_start_and_says_why() {
    let scratch = Scratch::new("empty");
    let empty = scratch.0.join("dist");
    std::fs::create_dir_all(&empty).unwrap();
    let config = config(&scratch.0);
    let (status, said) = start(&[
        "--config",
        config.to_str().unwrap(),
        "--web",
        empty.to_str().unwrap(),
    ])
    .expect_err("it won't start");
    assert_eq!(status.code(), Some(1));
    assert!(said.contains("holds no index.html"), "{said}");
}

/// The server with the fake camera beside the virtual stage (P5.01a): serving, its camera the
/// fake one, its simulation without a sample, its dataset's metadata saying so.
#[test]
fn a_server_serves_a_camera_that_isnt_the_simulators_beside_the_virtual_stage() {
    let scratch = Scratch::new("fake");
    let config = config_with(&scratch.0, "driver = \"fake\"", "");
    let (server, address) = start(&["--config", config.to_str().unwrap()]).expect("it serves");
    let mut server = Serving(Some(server));
    let capabilities: Value =
        serde_json::from_str(&get(&address, "/camera/capabilities").2).unwrap();
    assert_eq!(capabilities["model"], "Tetera fake camera");
    let loaded = invoke(&address, "/simulation/load", r#"{"seed": 1}"#);
    assert_eq!(loaded["status"], "error", "{loaded}");
    assert!(
        loaded["error"]["detail"].as_str().is_some_and(
            |d| d.ends_with("a sample needs the simulator's camera, and this camera is `fake`")
        ),
        "{loaded}"
    );
    let status = stop(server.0.take().unwrap());
    assert!(status.success(), "{status:?}");
}

/// The session `tetera-tucsen` recorded of the camera opened, and closed.
const OPENED: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../tetera-tucsen/tests/sessions/opened.jsonl"
);

/// The server with the Tucsen camera, a session played back in its place, beside the virtual
/// stage (P5.03c″): its capabilities the MIChrome 20's, the status's camera line there, and
/// not disconnected; stopped as asked, the camera closed.
#[test]
fn a_server_serves_the_tucsen_camera_from_a_session() {
    let scratch = Scratch::new("tucsen");
    let camera = format!("driver = \"tucsen\"\nsession = {OPENED:?}");
    let config = config_with(&scratch.0, &camera, "");
    let (server, address) = start(&["--config", config.to_str().unwrap()]).expect("it serves");
    let mut server = Serving(Some(server));
    let capabilities: Value =
        serde_json::from_str(&get(&address, "/camera/capabilities").2).unwrap();
    assert_eq!(
        capabilities["model"], "Tucsen MIChrome 20",
        "{capabilities}"
    );
    assert_eq!(capabilities["modes"].as_array().map(Vec::len), Some(3));
    assert_eq!(get(&address, "/camera/disconnected").2, "null");
    assert_eq!(camera_line(&address), ("ok".into(), "not streaming".into()));
    let status = stop(server.0.take().unwrap());
    assert!(status.success(), "{status:?}");
    assert!(
        !scratch.0.join("data/settings/tucsen").exists(),
        "a session played back writes no profile"
    );
}

/// With `TETERA_TUCSEN=1`, the camera attached: the server on it, streaming, the camera
/// unplugged by `usbipd detach`, and attached again by the task that attaches it (P5.01c).
/// The status says so within 2 s of the camera's going, and it streams again within 10 s of
/// its coming back, set as it was (P5.03c″).
#[test]
fn the_camera_unplugged_while_it_streams_is_a_fault_until_it_streams_again_once_back() {
    if !tetera_tucsen::tests_enabled() {
        eprintln!("skipped: set TETERA_TUCSEN=1, with the camera attached, to run it");
        return;
    }
    use tetera_tucsen::device;
    let scratch = Scratch::new("unplugged");
    let config = config_with(&scratch.0, "driver = \"tucsen\"", "");
    let (server, address) = start(&["--config", config.to_str().unwrap()]).expect("it serves");
    let mut server = Serving(Some(server));
    // The binned 3 × 3 mode at 8 bits: its frames come quickly over this link.
    for (name, value) in [("mode", "2"), ("bit_depth", "8"), ("exposure", "5.0")] {
        let (status, _, body) = put(&address, &format!("/camera/{name}"), value);
        assert!(status.contains(" 20"), "{name}: {status} {body}");
    }
    let set = get(&address, "/camera/configured").2;
    let (status, _, body) = post(&address, "/camera/start_streaming", "{}");
    assert!(status.contains(" 20"), "{status} {body}");
    let delivered = || {
        let frames: Value = serde_json::from_str(&get(&address, "/camera/frames").2).unwrap();
        frames["delivered"].as_u64().unwrap()
    };
    waited(ENDS, "frames", || delivered() >= 5);
    let streaming = ("ok".to_string(), "streaming".to_string());
    waited(ENDS, "the status saying so", || {
        camera_line(&address) == streaming
    });

    let plugged = || device::plugged(Path::new(device::SYS)).is_some();
    device::detach().unwrap();
    let gone = waited(Duration::from_secs(10), "its device going", || !plugged());
    let said = waited(
        Duration::from_secs(2),
        "the status saying it's gone",
        || camera_line(&address).0 == "fault",
    );
    let (_, why) = camera_line(&address);
    assert!(why.starts_with("disconnected since "), "{why}");
    assert!(why.ends_with("its USB device has gone"), "{why}");
    assert_ne!(get(&address, "/camera/disconnected").2, "null");
    waited(Duration::from_secs(30), "its device back", plugged);
    let before = delivered();
    let back = waited(Duration::from_secs(10), "it streaming again", || {
        camera_line(&address) == streaming && delivered() > before
    });
    eprintln!(
        "its device gone {gone:?} after the detach; said {said:?} later; streaming {back:?} after its coming back"
    );
    assert_eq!(get(&address, "/camera/configured").2, set, "set as it was");
    assert_eq!(get(&address, "/camera/disconnected").2, "null");
    let status = stop(server.0.take().unwrap());
    assert!(status.success(), "{status:?}");
}

/// The Tucsen camera's kit or session not there, and a clock faster than real time beside a
/// device that isn't virtual, each refuse the start and say why.
#[test]
fn a_camera_not_found_and_a_fast_clock_beside_a_real_device_are_refused_at_start() {
    for (name, camera, simulator, says) in [
        (
            "no-kit",
            "driver = \"tucsen\"\nsdk = \"no-kit\"",
            "",
            "has no `libTUCam.so.1`",
        ),
        (
            "no-session",
            "driver = \"tucsen\"\nsession = \"none.jsonl\"",
            "",
            "none.jsonl` can't be read",
        ),
        (
            "fast",
            "driver = \"fake\"",
            "clock_rate = 10.0",
            "the camera (`fake`) isn't the simulator's, so the clock runs at real time",
        ),
    ] {
        let scratch = Scratch::new(name);
        let config = config_with(&scratch.0, camera, simulator);
        let (status, said) =
            start(&["--config", config.to_str().unwrap()]).expect_err("it won't start");
        assert_eq!(status.code(), Some(1), "{name}: {said}");
        assert!(said.contains(says), "{name}: {said}");
    }
}

/// Invokes the action at `path` with the JSON `body`, and waits for the invocation to end:
/// its last state.
fn invoke(address: &str, path: &str, body: &str) -> Value {
    let (status, _, started) = post(address, path, body);
    assert!(
        status.ends_with("201 Created"),
        "{path}: {status} {started}"
    );
    let started: Value = serde_json::from_str(&started).unwrap();
    let href = format!("/action_invocations/{}", started["id"].as_str().unwrap());
    let began = Instant::now();
    loop {
        let now: Value = serde_json::from_str(&get(address, &href).2).unwrap();
        if !matches!(now["status"].as_str(), Some("pending" | "running")) {
            return now;
        }
        assert!(
            began.elapsed() < ENDS,
            "{path} didn't end within {ENDS:?}: {now}"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The scan that found a debug build's simulator too slow, on the binary as a debug server
/// runs it: one plane 900 µm below focus, where the simulator blurs a frame as far as it
/// blurs, from the small sensor on the CPU. The scan waits 10 s for a frame exposed after its
/// settle; with the simulator built unoptimised, each such frame took 6 to 17 s, and every
/// scan there failed.
#[test]
fn a_plane_far_below_focus_is_scanned_from_the_small_sensor_on_the_cpu() {
    let scratch = Scratch::new("scan");
    let config = config(&scratch.0);
    let (server, address) = start(&["--config", config.to_str().unwrap()]).expect("it serves");
    let mut server = Serving(Some(server));
    let made = invoke(&address, "/datasets/create_project", r#"{"name": "p"}"#);
    assert_eq!(made["status"], "completed", "{made}");
    let started = invoke(
        &address,
        "/scan/scan",
        r#"{"project": "p", "name": "far", "pattern": {"kind": "z_range", "from": 100, "to": 100, "step": 10}}"#,
    );
    assert_eq!(started["status"], "completed", "{started}");
    let id = started["output"]["id"].as_str().unwrap();
    let began = Instant::now();
    let job = loop {
        let job = invoke(&address, "/jobs/get", &format!(r#"{{"id": "{id}"}}"#))["output"].clone();
        if matches!(
            job["state"].as_str(),
            Some("succeeded" | "failed" | "cancelled")
        ) {
            break job;
        }
        assert!(
            began.elapsed() < ENDS,
            "the scan didn't end within {ENDS:?}: {job}"
        );
        std::thread::sleep(Duration::from_millis(50));
    };
    assert_eq!(job["state"], "succeeded", "{job}");
    let tiles = job["result"]["tiles"].as_array().unwrap();
    assert_eq!(tiles.len(), 1, "{job}");
    let z = tiles[0]["recorded"]["z"].as_f64().unwrap();
    assert!((z - 100.0).abs() < 1.0, "{job}");
    let status = stop(server.0.take().unwrap());
    assert!(status.success(), "{status:?}");
}
