//! The `logs` Thing over HTTP: the ring searched, and after a record; each new record as an
//! event, the tail; the ring and the filter; and the log's files, listed and downloaded, only
//! those it lists.

use crate::instrument::tests::instrument;
use crate::server::{Options, Roots, build_from};
use crate::tests::{Scratch, invoke};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;
use teta_wot::testing::TestClient;
use tetera_core::{LogLevel, LogRecord, UtcTime};
use tetera_log::{FileConfig, LogConfig, LogHandle, Toggle};

async fn served(scratch: &Scratch, logs: LogHandle) -> TestClient {
    let roots = Roots::make(scratch.0.join("data"), scratch.0.join("scratch")).unwrap();
    let service = build_from(
        Arc::new(instrument()),
        roots,
        Options {
            logs,
            ..Options::default()
        },
    )
    .unwrap();
    TestClient::start(service.into_inner()).await.unwrap()
}

fn record(level: LogLevel, target: &str, message: &str) -> LogRecord {
    LogRecord {
        time: UtcTime::now(),
        level,
        target: target.into(),
        message: message.into(),
        fields: BTreeMap::from([("objective".to_string(), "10x".to_string())]),
    }
}

fn messages(found: &Value) -> Vec<&str> {
    found["output"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["record"]["message"].as_str().unwrap())
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn the_ring_is_searched_and_its_new_records_come_as_they_come() {
    let scratch = Scratch::new();
    let logs = LogHandle::detached(100, "info");
    let ring = logs.ring().clone();
    let client = served(&scratch, logs).await;
    let mut tail = client.events("/logs/record").await;
    ring.push(record(LogLevel::Info, "tetera_api::scan", "a scan began"));
    ring.push(record(
        LogLevel::Warn,
        "tetera_api::stage",
        "the stage was slow",
    ));
    ring.push(record(LogLevel::Error, "tetera_store", "the disk is FULL"));
    // The tail: each new record, in order.
    let mut seen = Vec::new();
    while seen.len() < 3 {
        let e = tail
            .next_within(Duration::from_secs(10))
            .await
            .expect("a record");
        seen.push(e["record"]["message"].as_str().unwrap().to_string());
    }
    assert_eq!(
        seen,
        ["a scan began", "the stage was slow", "the disk is FULL"]
    );
    // Searched: by level, target, text and limit; every record when nothing is asked.
    let search = |body: Value| invoke(&client, "/logs/search", body);
    assert_eq!(messages(&search(json!({})).await).len(), 3);
    assert_eq!(
        messages(&search(json!({ "level": "warn" })).await),
        ["the stage was slow", "the disk is FULL"]
    );
    assert_eq!(
        messages(&search(json!({ "target": "tetera_api" })).await),
        ["a scan began", "the stage was slow"]
    );
    assert_eq!(
        messages(&search(json!({ "text": "IS full" })).await),
        ["the disk is FULL"]
    );
    assert_eq!(
        messages(&search(json!({ "limit": 1 })).await),
        ["the disk is FULL"]
    );
    let after = UtcTime::from_unix_nanos(UtcTime::now().unix_nanos() + 60_000_000_000);
    assert!(messages(&search(json!({ "since": after })).await).is_empty());
    let bad = client
        .post_json("/logs/search", Some(&json!({ "level": "loud" })))
        .await;
    assert_eq!(bad.status, 422, "a level that isn't one");
    // The ring and the filter.
    let info = client.get("/logs/ring").await.json();
    assert_eq!(info["capacity"], 100);
    assert_eq!(info["held"], 3);
    assert_eq!(info["last_seq"], 3);
    assert_eq!(client.get("/logs/filter").await.json(), "info");
    assert_eq!(
        client.get("/logs/files").await.json(),
        json!([]),
        "a detached ring has none"
    );
    // The default limit: the newest 200.
    for n in 0..250 {
        ring.push(record(LogLevel::Debug, "tetera_api", &format!("line {n}")));
    }
    let many = search(json!({})).await;
    let got = messages(&many);
    assert_eq!(got.len(), 100, "the ring holds 100");
    assert_eq!(got[99], "line 249");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_logs_files_are_listed_and_downloaded_only_as_listed() {
    let scratch = Scratch::new();
    let dir = scratch.0.join("logs");
    let config = LogConfig {
        stderr: Toggle::Off,
        file: Some(FileConfig {
            dir: dir.clone(),
            keep: 2,
            ..FileConfig::default()
        }),
        ..LogConfig::default()
    };
    // Built, not installed: its files are what it made and what is put beside them.
    let (_subscriber, logs) = tetera_log::build(&config, &tetera_log::Env::from_process()).unwrap();
    std::fs::write(dir.join("tetera.log"), "{\"current\":1}\n").unwrap();
    std::fs::write(dir.join("tetera.log.1"), "{\"older\":1}\n").unwrap();
    std::fs::write(dir.join("secret.txt"), "not the log's").unwrap();
    let client = served(&scratch, logs).await;
    let files = client.get("/logs/files").await.json();
    let names: Vec<&str> = files
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["tetera.log", "tetera.log.1"]);
    assert_eq!(files[1]["bytes"], 12);
    let older = client.get("/api/v1/logs/files/tetera.log.1").await;
    assert_eq!(older.status, 200);
    assert_eq!(&older.body[..], b"{\"older\":1}\n");
    assert_eq!(
        older.header("content-disposition"),
        Some("attachment; filename=\"tetera.log.1\"")
    );
    assert_eq!(
        older.header("content-type"),
        Some("text/plain; charset=utf-8"),
        "rotated, still the log's lines"
    );
    for name in ["secret.txt", "tetera.log.2", "..%2Fsecret.txt"] {
        let refused = client.get(&format!("/api/v1/logs/files/{name}")).await;
        assert_eq!(refused.status, 404, "{name}");
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_records_after_one_fill_a_gap_oldest_first_and_filtered() {
    let scratch = Scratch::new();
    let logs = LogHandle::detached(100, "info");
    let ring = logs.ring().clone();
    let client = served(&scratch, logs).await;
    for n in 1..=10 {
        let level = if n % 2 == 0 {
            LogLevel::Warn
        } else {
            LogLevel::Info
        };
        ring.push(record(level, "tetera_api::scan", &format!("line {n}")));
    }
    let search = |body: Value| invoke(&client, "/logs/search", body);
    // After record 7: 8, 9 and 10, oldest first.
    assert_eq!(
        messages(&search(json!({ "after_seq": 7 })).await),
        ["line 8", "line 9", "line 10"]
    );
    // The oldest `limit` after it, not the newest: asked again after the last, the rest.
    let first = search(json!({ "after_seq": 2, "limit": 3 })).await;
    assert_eq!(messages(&first), ["line 3", "line 4", "line 5"]);
    let last = first["output"][2]["seq"].as_u64().unwrap();
    assert_eq!(
        messages(&search(json!({ "after_seq": last, "limit": 3 })).await),
        ["line 6", "line 7", "line 8"]
    );
    // Filtered as any search is.
    assert_eq!(
        messages(&search(json!({ "after_seq": 2, "level": "warn" })).await),
        ["line 4", "line 6", "line 8", "line 10"]
    );
    // After the newest, or after the ring's end: none.
    assert!(messages(&search(json!({ "after_seq": 10 })).await).is_empty());
    assert!(messages(&search(json!({ "after_seq": 99 })).await).is_empty());
    // Before the oldest the ring holds: all it holds, the gap it can't fill left as it is.
    for n in 11..=120 {
        ring.push(record(LogLevel::Info, "tetera_api", &format!("line {n}")));
    }
    let held = search(json!({ "after_seq": 0, "limit": 1000 })).await;
    assert_eq!(messages(&held).len(), 100);
    assert_eq!(held["output"][0]["seq"], 21);
}
