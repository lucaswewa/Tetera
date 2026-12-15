use super::*;
use crate::instrument::tests::instrument;
use crate::server::{Options, Roots, build_from};
use crate::tests::Scratch;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use teta_wot::testing::TestClient;

/// A build of two crates, its commit known.
fn made() -> Build {
    Build {
        commit: Some("0123456789abcdef0123456789abcdef01234567".into()),
        committed: Some("2026-12-15T09:00:00-07:00".into()),
        repository: Some("https://example.org/tetera".into()),
        crates: vec![
            Package {
                name: "serde".into(),
                version: "1.0.0".into(),
                licence: Some("MIT OR Apache-2.0".into()),
            },
            Package {
                name: "teta-wot".into(),
                version: "0.2.0".into(),
                licence: Some("MIT".into()),
            },
        ],
        notices: "# Third-party notices\n".into(),
    }
}

/// An app's folder in `scratch`, its page and its record of `packages`; and a record of other
/// packages beside the folder, which the route mustn't read.
fn app(scratch: &Scratch, packages: &str) -> PathBuf {
    let dist = scratch.0.join("dist");
    std::fs::create_dir_all(&dist).unwrap();
    std::fs::write(dist.join(crate::web::INDEX), "<!doctype html>").unwrap();
    std::fs::write(dist.join(PACKAGES), packages).unwrap();
    std::fs::write(
        scratch.0.join(PACKAGES),
        r#"[{"name": "elsewhere", "version": "9.9.9"}]"#,
    )
    .unwrap();
    dist
}

/// The server, built from `build`, serving the app in `web` if any.
async fn served(scratch: &Scratch, build: Build, web: Option<&Path>) -> TestClient {
    let roots = Roots::make(scratch.0.join("data"), scratch.0.join("scratch")).unwrap();
    let options = Options {
        build,
        web: web.map(|w| WebRoot::new(w).unwrap()),
        ..Options::default()
    };
    let service = build_from(Arc::new(instrument()), roots, options).unwrap();
    TestClient::start(service.into_inner()).await.unwrap()
}

async fn licences(client: &TestClient) -> Value {
    let answer = client.get(LICENCES).await;
    assert_eq!(answer.status, 200);
    answer.json()
}

#[tokio::test]
async fn the_licences_are_the_builds_crates_and_notices_and_the_apps_packages_as_now() {
    let scratch = Scratch::new();
    let dist = app(
        &scratch,
        r#"[{"name": "vue", "version": "3.5.13", "licence": "MIT"},
            {"name": "unsaid", "version": "1.0.0"}]"#,
    );
    let client = served(&scratch, made(), Some(&dist)).await;
    assert_eq!(
        licences(&client).await,
        json!({
            "crates": [
                {"name": "serde", "version": "1.0.0", "licence": "MIT OR Apache-2.0"},
                {"name": "teta-wot", "version": "0.2.0", "licence": "MIT"},
            ],
            "packages": [
                {"name": "vue", "version": "3.5.13", "licence": "MIT"},
                {"name": "unsaid", "version": "1.0.0", "licence": null},
            ],
            "packages_unread": null,
            "notices": "# Third-party notices\n",
        })
    );
    // The app built again: its record read again.
    std::fs::write(
        dist.join(PACKAGES),
        r#"[{"name": "pinia", "version": "3.0.1", "licence": "MIT"}]"#,
    )
    .unwrap();
    let read = licences(&client).await;
    assert_eq!(
        read["packages"],
        json!([{"name": "pinia", "version": "3.0.1", "licence": "MIT"}])
    );
    // A record that isn't a list, then none: none listed, and why.
    std::fs::write(dist.join(PACKAGES), r#"{"vue": "3"}"#).unwrap();
    let read = licences(&client).await;
    assert_eq!(read["packages"], json!([]));
    let why = read["packages_unread"].as_str().unwrap();
    assert!(
        why.starts_with("the app's .packages.json isn't a list: "),
        "{why}"
    );
    std::fs::remove_file(dist.join(PACKAGES)).unwrap();
    let read = licences(&client).await;
    let why = read["packages_unread"].as_str().unwrap();
    assert!(
        why.starts_with("the app's .packages.json can't be read: "),
        "{why}"
    );
    assert_eq!(read["crates"].as_array().unwrap().len(), 2);
    client.stop().await;
}

#[tokio::test]
async fn a_server_serving_no_app_lists_no_packages_and_says_why() {
    let scratch = Scratch::new();
    let client = served(&scratch, made(), None).await;
    let read = licences(&client).await;
    assert_eq!(read["packages"], json!([]));
    assert_eq!(read["packages_unread"], "the server serves no app");
    assert_eq!(read["notices"], "# Third-party notices\n");
    client.stop().await;
}

#[tokio::test]
async fn the_system_thing_says_the_build_and_how_long_it_has_run() {
    let scratch = Scratch::new();
    let client = served(&scratch, made(), None).await;
    assert_eq!(
        client.get("/system/build").await.json(),
        json!({
            "commit": "0123456789abcdef0123456789abcdef01234567",
            "committed": "2026-12-15T09:00:00-07:00",
            "repository": "https://example.org/tetera",
        })
    );
    let uptime = || async { client.get("/system/uptime").await.json().as_u64().unwrap() };
    let first = uptime().await;
    assert!(first < 60, "{first}");
    // A second later, a second more.
    let deadline = Instant::now() + Duration::from_secs(10);
    while uptime().await <= first {
        assert!(Instant::now() < deadline, "the uptime doesn't count");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    client.stop().await;
    // A build that knows nothing says so.
    let client = served(&scratch, Build::default(), None).await;
    assert_eq!(
        client.get("/system/build").await.json(),
        json!({"commit": null, "committed": null, "repository": null})
    );
    client.stop().await;
}

#[test]
fn a_build_is_read_from_its_record_and_what_is_unknown_is_none() {
    let crates = r#"[{"name": "serde", "version": "1.0.0", "licence": "MIT OR Apache-2.0"},
                     {"name": "odd", "version": "0.1.0", "licence": null}]"#;
    let build = Build::recorded(
        "0123456789abcdef0123456789abcdef01234567",
        "2026-12-15T09:00:00-07:00",
        "https://example.org/tetera",
        crates,
        "notices",
    );
    assert_eq!(
        build.commit.as_deref(),
        Some("0123456789abcdef0123456789abcdef01234567")
    );
    assert_eq!(
        build.committed.as_deref(),
        Some("2026-12-15T09:00:00-07:00")
    );
    assert_eq!(
        build.repository.as_deref(),
        Some("https://example.org/tetera")
    );
    assert_eq!(build.crates.len(), 2);
    assert_eq!(build.crates[1].licence, None);
    assert_eq!(build.notices, "notices");
    let unknown = Build::recorded("", "", "", "not JSON", "");
    assert_eq!(unknown, Build::default());
}
