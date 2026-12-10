//! The binary serving, as a user and the app's end-to-end tests run it: on port 0, read from
//! its listening line; the built app at `/` beside the Things; and an app's folder without its
//! page refused at start. Each server is stopped by its process's id.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// How long a server may take to say it listens: it assembles the instrument first.
const READY: Duration = Duration::from_secs(120);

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
    let catalogue = concat!(env!("CARGO_MANIFEST_DIR"), "/../../configs/objectives.toml");
    let text = format!(
        "[server]\nport = 0\n[data]\nroot = {:?}\n[simulator]\ngpu = false\nsensor = \"small\"\n\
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
    let mut stream = TcpStream::connect(address).unwrap();
    let request = format!("GET {path} HTTP/1.1\r\nHost: {address}\r\nConnection: close\r\n\r\n");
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
    assert!(stop(server).success());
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
