//! Installs and restarts, against a server of the test's own that answers as it is told.

use super::*;
use std::collections::VecDeque;
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

/// What the server does with a request.
#[derive(Debug, Clone)]
enum Does {
    /// Answers with a status and JSON.
    Answers(u16, Value),
    /// Cuts the line, the request read.
    Cuts,
    /// Answers before it has read the request's body, then cuts the line.
    Early(u16, Value),
    /// Says what isn't HTTP.
    Babbles,
    /// Keeps the line, reads no more, and says nothing.
    Hangs,
}
use Does::{Answers, Babbles, Cuts, Early, Hangs};

/// A path's answers, in order: the last one again and again.
type Script = Vec<(&'static str, Vec<Does>)>;

/// The requests made: each one's path, and its content type and body.
type Asked = Arc<Mutex<Vec<(String, (String, Vec<u8>))>>>;

/// A server that does as `script` says: it, and each request's path and body.
struct Fake {
    server: Server,
    asked: Asked,
}

impl Fake {
    fn new(script: Script) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let asked = Arc::new(Mutex::new(Vec::new()));
        let told = asked.clone();
        let mut script: Vec<(&str, VecDeque<Does>)> =
            script.into_iter().map(|(p, d)| (p, d.into())).collect();
        // It ends with the test's process.
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                serve(stream.unwrap(), &mut script, &told);
            }
        });
        Self {
            server: Server::at(&url).unwrap(),
            asked,
        }
    }

    /// The content types and bodies sent to `path`.
    fn posted(&self, path: &str) -> Vec<(String, Vec<u8>)> {
        let asked = self.asked.lock().unwrap();
        let at = asked.iter().filter(|(p, _)| p == path);
        at.map(|(_, sent)| sent.clone()).collect()
    }
}

fn serve(mut stream: TcpStream, script: &mut [(&str, VecDeque<Does>)], told: &Asked) {
    let mut got = Vec::new();
    let mut buffer = [0; 4_096];
    let end = loop {
        match got.windows(4).position(|w| w == b"\r\n\r\n") {
            Some(end) => break end,
            None => match stream.read(&mut buffer) {
                Ok(n) if n > 0 => got.extend_from_slice(&buffer[..n]),
                _ => return,
            },
        }
    };
    let head = String::from_utf8_lossy(&got[..end]).into_owned();
    let path = head
        .split_whitespace()
        .nth(1)
        .unwrap_or_default()
        .to_owned();
    let does = script
        .iter_mut()
        .find(|(p, _)| *p == path)
        .map(|(_, answers)| match answers.len() {
            1 => answers[0].clone(),
            _ => answers.pop_front().unwrap(),
        })
        .unwrap_or(Answers(404, json!({ "detail": "Not Found" })));
    let header = |name| head.lines().find_map(|l| l.strip_prefix(name));
    let length: usize = header("Content-Length: ").map_or(0, |l| l.parse().unwrap());
    let kind = header("Content-Type: ").unwrap_or_default().to_owned();
    if !matches!(does, Early(..) | Hangs) {
        while got.len() < end + 4 + length {
            match stream.read(&mut buffer) {
                Ok(n) if n > 0 => got.extend_from_slice(&buffer[..n]),
                _ => break,
            }
        }
    }
    let sent = (kind, got[end + 4..].to_vec());
    told.lock().unwrap().push((path, sent));
    let _ = match does {
        Answers(status, json) | Early(status, json) => {
            // In one piece, so that a line cut early loses all of it or none.
            let head = "Content-Type: application/json";
            let answer = format!("HTTP/1.0 {status} X\r\n{head}\r\n\r\n{json}");
            stream.write_all(answer.as_bytes())
        }
        Cuts => Ok(()),
        Babbles => write!(stream, "hello"),
        Hangs => {
            std::mem::forget(stream);
            Ok(())
        }
    };
}

/// A file of the test's own, removed when it drops.
struct File(PathBuf);

impl File {
    fn new(name: &str, bytes: &[u8]) -> Self {
        let name = format!("tetera-kit-install-{}-{name}", std::process::id());
        let path = std::env::temp_dir().join(name);
        fs::write(&path, bytes).unwrap();
        Self(path)
    }
}

impl Drop for File {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

const PACKAGES: &str = "/extensions/packages";
const PLAN: &str = "/extensions/plan";
const REQUEST: &str = "/power/request";
const CONFIRM: &str = "/power/confirm";

/// The plan, with the extension at `version`, and what the start `does` with it.
fn plan(version: &str, does: &str, why: Value) -> Does {
    let other = json!({ "id": "org.example.other", "version": "1.2.3", "does": "load" });
    let ours = json!({ "id": "org.example.a", "version": version, "does": does, "why": why });
    Answers(200, json!([other, ours]))
}

fn invocation(status: &str, output: Value, error: Value) -> Does {
    let href = "http://127.0.0.1:1/action_invocations/7";
    let now = json!({ "status": status, "href": href, "output": output, "error": error });
    Answers(201, now)
}

fn installed() -> Installed {
    Installed {
        id: "org.example.a".into(),
        version: "1.2.3".into(),
        changed: true,
    }
}

#[test]
fn a_server_is_named_by_its_url() {
    for (url, host) in [
        ("http://127.0.0.1:8310", "127.0.0.1:8310"),
        ("http://tetera.local:8310/", "tetera.local:8310"),
        ("http://tetera.local", "tetera.local:80"),
    ] {
        assert_eq!(Server::at(url).unwrap().host, host);
    }
    for url in [
        "127.0.0.1:8310",
        "https://tetera.local",
        "http://",
        "http:///",
        "http://tetera.local/a",
        "http://me@tetera.local",
        "http://tetera.local?a",
    ] {
        let why = Server::at(url).unwrap_err();
        assert!(why.contains("isn't a server"), "{url}: {why}");
    }
    let why = Server::at("http://tetera.local:x").unwrap_err();
    assert!(why.contains("has a port that isn't a number"), "{why}");
}

#[test]
fn a_package_is_uploaded_and_a_refusal_says_why() {
    let bytes: Vec<u8> = (0..100_000_u32).map(|i| i as u8).collect();
    let file = File::new("taken", &bytes);
    let taken = json!({ "id": "org.example.a", "version": "1.2.3", "sha256": "", "changed": true });
    let again =
        json!({ "id": "org.example.a", "version": "1.2.3", "sha256": "", "changed": false });
    let fake = Fake::new(vec![(
        PACKAGES,
        vec![Answers(200, taken), Answers(200, again)],
    )]);
    assert_eq!(fake.server.install(&file.0).unwrap(), installed());
    assert!(!fake.server.install(&file.0).unwrap().changed);
    let sent = ("application/octet-stream".to_owned(), bytes);
    assert_eq!(fake.posted(PACKAGES), [sent.clone(), sent]);

    let large = File::new("large", &vec![7; 32 << 20]);
    let error = |why: &str| json!({ "kind": "x", "error": why });
    for (does, file, said) in [
        (
            Answers(422, error("the package is refused: no")),
            &file,
            "the package is refused: no",
        ),
        (Answers(500, Value::Null), &file, ": status 500"),
        (
            Answers(
                409,
                json!({ "id": "a", "version": "1.2.3", "error": "another" }),
            ),
            &file,
            "another",
        ),
        // Taken, it says, and not what.
        (Answers(200, json!({})), &file, ": status 200"),
        (
            Early(413, error("the package is larger")),
            &large,
            "the package is larger",
        ),
        (Babbles, &file, "isn't a web server"),
        (Cuts, &file, "isn't a web server"),
        (Hangs, &large, "doesn't answer"),
    ] {
        let mut fake = Fake::new(vec![(PACKAGES, vec![does.clone()])]);
        fake.server.answer = Duration::from_secs(1);
        let why = fake.server.install(&file.0).unwrap_err();
        assert!(why.contains(said), "{does:?}: {why}");
    }
    let nobody = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}", nobody.local_addr().unwrap());
    drop(nobody);
    let why = Server::at(&url).unwrap().install(&file.0).unwrap_err();
    assert!(why.contains("doesn't answer: "), "{why}");
    let why = fake.server.install(Path::new("/no/such.tetx")).unwrap_err();
    assert!(why.starts_with("reading /no/such.tetx: "), "{why}");
}

#[test]
fn a_start_has_loaded_it_or_not() {
    for (does, start) in [
        (plan("1.2.3", "load", Value::Null), Start::Loaded),
        (plan("1.2.2", "load", Value::Null), Start::Before),
        (Answers(200, json!([])), Start::Before),
        (
            plan("1.2.3", "failed", json!("its library is gone")),
            Start::Not("its library is gone".into()),
        ),
        (
            plan("1.2.3", "disabled", Value::Null),
            Start::Not("disabled".into()),
        ),
    ] {
        let fake = Fake::new(vec![(PLAN, vec![does])]);
        assert_eq!(fake.server.start_of(&installed()).unwrap(), start);
    }
    let fake = Fake::new(vec![]);
    let why = fake.server.start_of(&installed()).unwrap_err();
    assert_eq!(why, "/extensions/plan: status 404");
}

/// A restart that is asked for and confirmed, then `plans`.
fn restarting(confirm: Does, plans: Vec<Does>) -> Fake {
    let asked = json!({ "token": "t0", "dry_run": false });
    Fake::new(vec![
        (
            REQUEST,
            vec![invocation("pending", Value::Null, Value::Null)],
        ),
        (
            "/action_invocations/7",
            vec![
                Answers(
                    200,
                    json!({ "status": "running", "href": "/action_invocations/7" }),
                ),
                Answers(200, json!({ "status": "completed", "output": asked })),
                Answers(
                    200,
                    json!({ "status": "running", "href": "/action_invocations/7" }),
                ),
            ],
        ),
        (CONFIRM, vec![confirm]),
        (PLAN, plans),
    ])
}

const LONG: Duration = Duration::from_secs(60);

#[test]
fn a_restart_is_waited_for_until_the_start_has_the_version() {
    // Still the old start; stopping; stopped; started, and not all there; and back.
    let plans = || {
        vec![
            plan("1.2.2", "load", Value::Null),
            Hangs,
            Cuts,
            Answers(404, Value::Null),
            plan("1.2.3", "load", Value::Null),
        ]
    };
    for confirm in [invocation("pending", Value::Null, Value::Null), Cuts] {
        let mut fake = restarting(confirm, plans());
        fake.server.answer = Duration::from_secs(1);
        let start = fake.server.restart(&installed(), LONG).unwrap();
        assert_eq!(start, Start::Loaded);
        assert_eq!(fake.posted(PLAN).len(), 5);
        for (path, said) in [
            (REQUEST, json!({ "action": "restart_service" })),
            (CONFIRM, json!({ "token": "t0" })),
        ] {
            let (kind, body) = fake.posted(path).remove(0);
            let body: Value = serde_json::from_slice(&body).unwrap();
            assert_eq!((&*kind, body), ("application/json", said));
        }
    }
    let fake = restarting(Cuts, vec![plan("1.2.3", "failed", json!("no"))]);
    let start = fake.server.restart(&installed(), LONG).unwrap();
    assert_eq!(start, Start::Not("no".into()));
}

#[test]
fn a_restart_that_cant_be_says_why() {
    let error = json!({ "detail": "invalid_argument: no" });
    let fake = Fake::new(vec![(
        REQUEST,
        vec![invocation("error", Value::Null, error.clone())],
    )]);
    let why = fake.server.restart(&installed(), LONG).unwrap_err();
    assert_eq!(why, "/power/request: invalid_argument: no");

    let fake = Fake::new(vec![]);
    let why = fake.server.restart(&installed(), LONG).unwrap_err();
    assert_eq!(why, "/power/request: status 404");

    // The request never ends.
    let running = invocation("running", Value::Null, Value::Null);
    let still = Answers(
        200,
        json!({ "status": "running", "href": "/action_invocations/7" }),
    );
    let mut fake = Fake::new(vec![
        (REQUEST, vec![running]),
        ("/action_invocations/7", vec![still]),
    ]);
    fake.server.answer = Duration::from_secs(1);
    let why = fake.server.restart(&installed(), LONG).unwrap_err();
    assert_eq!(why, "/power/request doesn't end");

    let dry = json!({ "token": "t0", "dry_run": true });
    let fake = Fake::new(vec![(
        REQUEST,
        vec![invocation("completed", dry, Value::Null)],
    )]);
    let why = fake.server.restart(&installed(), LONG).unwrap_err();
    assert!(why.ends_with("only says what a restart would do"), "{why}");
    assert!(fake.posted(CONFIRM).is_empty());

    let asked = json!({ "token": "t0", "dry_run": false });
    let failed = json!({ "status": "error", "error": { "detail": "systemctl: not found" } });
    let fake = Fake::new(vec![
        (REQUEST, vec![invocation("completed", asked, Value::Null)]),
        (
            CONFIRM,
            vec![invocation("pending", Value::Null, Value::Null)],
        ),
        ("/action_invocations/7", vec![Answers(200, failed)]),
        (PLAN, vec![plan("1.2.2", "load", Value::Null)]),
    ]);
    let why = fake.server.restart(&installed(), LONG).unwrap_err();
    assert_eq!(why, "it can't restart: systemctl: not found");

    // It never is back.
    let fake = restarting(Cuts, vec![plan("1.2.2", "load", Value::Null), Cuts]);
    let why = fake
        .server
        .restart(&installed(), Duration::from_millis(600))
        .unwrap_err();
    assert!(
        why.ends_with("isn't back with org.example.a 1.2.3 after 0 s"),
        "{why}"
    );
}

#[test]
fn an_actions_path_is_found_in_its_href() {
    for (href, path) in [("http://a:1/b/c", "/b/c"), ("http://a", "/"), ("/b", "/b")] {
        assert_eq!(path_of(href), path);
    }
}
