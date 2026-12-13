//! Uploads: a file staged by id, its name checked as Windows would; past its limit or its
//! reserve, refused, leaving nothing; cut short by a client that goes, leaving nothing; a day
//! after it came, gone, and a restart forgets them all. And `datasets.import`: an upload
//! imported as a job, used up however the job ends; what is refused at once.

use super::*;
use crate::instrument::tests::instrument;
use crate::server::{Options, Roots, build_from};
use crate::tests::{Scratch, ended, invoke};
use serde_json::Value;
use teta_wot::http::axum::http::Method;
use teta_wot::testing::TestClient;
use tetera_core::{ManualClock, UtcTime};
use tetera_store::{Samples, Store};

/// The server on `scratch`'s roots, its uploads as `options` say: its client and its store.
async fn start(scratch: &Scratch, options: UploadOptions) -> (TestClient, Arc<Store>) {
    let roots = Roots::make(scratch.0.join("data"), scratch.0.join("scratch")).unwrap();
    let options = Options {
        uploads: options,
        ..Options::default()
    };
    let service = build_from(Arc::new(instrument()), roots, options).unwrap();
    let store = service.store().clone();
    (
        TestClient::start(service.into_inner()).await.unwrap(),
        store,
    )
}

/// `name` for a query: each byte but letters, digits and `-._~` as `%XX` (RFC 3986 §2.1).
fn query(name: &str) -> String {
    name.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                char::from(b).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

/// Uploads `bytes` as `name`, their length said or not: the status and the answer.
async fn upload(client: &TestClient, name: &str, bytes: Vec<u8>, said: bool) -> (u16, Value) {
    let len = bytes.len().to_string();
    let mut headers = vec![("content-type", "application/octet-stream")];
    if said {
        headers.push(("content-length", len.as_str()));
    }
    let path = format!("{UPLOADS}?name={}", query(name));
    let answer = client
        .request(Method::POST, &path, &headers, Some(bytes))
        .await;
    (answer.status.as_u16(), answer.json())
}

/// What the scratch root's uploads folder holds, by name, sorted.
fn staged(scratch: &Scratch) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(scratch.0.join("scratch").join(FOLDER))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

/// Waits, within a minute, until `holds`, saying `what` if it never does.
async fn until(what: &str, holds: impl Fn() -> bool) {
    for _ in 0..6_000 {
        if holds() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("never: {what}");
}

#[test]
fn a_files_name_is_checked_as_windows_would() {
    let long = "x".repeat(255);
    for good in [
        "cells.png",
        "a b.tif",
        "COM10.png",
        "CONSOLE.jpg",
        "con-1.png",
        ".hidden.png",
        "été.tif",
        long.as_str(),
    ] {
        assert!(check_name(good).is_ok(), "{good}");
    }
    let longer = "x".repeat(256);
    for (bad, says) in [
        ("", "1 to 255 bytes"),
        (longer.as_str(), "1 to 255 bytes"),
        ("a/b.png", "no folder"),
        ("a\\b.png", "no folder"),
        ("c:b.png", "no folder"),
        ("what?.png", "no folder"),
        ("a*.png", "no folder"),
        ("say \"so\".png", "no folder"),
        ("<a>.png", "no folder"),
        ("a|b.png", "no folder"),
        ("a\u{1}.png", "no folder"),
        ("x.", "a dot or a space"),
        ("x ", "a dot or a space"),
        ("CON", "for a device"),
        ("con.png", "for a device"),
        ("Lpt9.tif", "for a device"),
        ("COM1.tar.gz", "for a device"),
        ("NUL .png", "for a device"),
        ("aux", "for a device"),
        ("prn.jpg", "for a device"),
    ] {
        let e = check_name(bad).unwrap_err();
        assert_eq!(e.kind(), tetera_core::ErrorKind::InvalidArgument);
        assert!(e.to_string().contains(says), "{bad:?}: {e}\nnot: {says}");
    }
}

#[tokio::test]
async fn an_upload_is_staged_by_id_with_its_name_and_bytes() {
    let scratch = Scratch::new();
    let (client, _) = start(&scratch, UploadOptions::default()).await;
    let bytes = b"some picture's bytes".to_vec();
    let (status, answer) = upload(&client, "cells 1.png", bytes.clone(), true).await;
    assert_eq!(status, 201, "{answer}");
    assert_eq!(answer["name"], "cells 1.png");
    assert_eq!(answer["bytes"], bytes.len());
    let id = answer["id"].as_str().unwrap().to_owned();
    assert_eq!(staged(&scratch), std::slice::from_ref(&id));
    let file = scratch.0.join("scratch").join(FOLDER).join(&id);
    assert_eq!(std::fs::read(file).unwrap(), bytes);
    // Its length unsaid: received as it comes, the same.
    let (status, again) = upload(&client, "b.png", bytes.clone(), false).await;
    assert_eq!((status, &again["bytes"]), (201, &json!(bytes.len())));
    assert_ne!(again["id"], answer["id"]);
    // Names refused, and none said: nothing more staged.
    for name in ["../up.png", "CON.png", "x."] {
        let (status, refused) = upload(&client, name, bytes.clone(), true).await;
        assert_eq!(status, 422, "{name}: {refused}");
        assert_eq!(refused["kind"], "invalid_argument", "{refused}");
    }
    let unnamed = client
        .request(Method::POST, UPLOADS, &[], Some(bytes))
        .await;
    assert_eq!(unnamed.status, 422);
    assert!(unnamed.json()["error"].as_str().unwrap().contains("?name="));
    assert_eq!(staged(&scratch).len(), 2);
}

#[tokio::test]
async fn an_upload_past_its_limit_or_its_reserve_is_refused_leaving_nothing() {
    let scratch = Scratch::new();
    let limited = UploadOptions {
        limit: 1_000,
        ..UploadOptions::default()
    };
    let (client, _) = start(&scratch, limited).await;
    // Refused at once by its length said, and as it comes when unsaid.
    for said in [true, false] {
        let (status, refused) = upload(&client, "big.tif", vec![7; 1_001], said).await;
        assert_eq!(status, 413, "said {said}: {refused}");
        assert_eq!(refused["kind"], "too_large");
        assert!(refused["error"].as_str().unwrap().contains("1000 bytes"));
        assert!(staged(&scratch).is_empty(), "said {said}");
    }
    for said in [true, false] {
        let (status, _) = upload(&client, "exact.tif", vec![7; 1_000], said).await;
        assert_eq!(status, 201, "said {said}");
    }
    // A reserve no disk has.
    let other = Scratch::new();
    let reserved = UploadOptions {
        reserve: u64::MAX / 2,
        ..UploadOptions::default()
    };
    let (client, _) = start(&other, reserved).await;
    let (status, refused) = upload(&client, "x.png", vec![7; 10], true).await;
    assert_eq!(status, 507, "{refused}");
    assert_eq!(refused["kind"], "no_room");
    assert!(staged(&other).is_empty());
}

#[test]
fn a_disk_has_room_for_a_file_and_its_reserve_to_the_byte() {
    assert!(room(110, 100, 10));
    assert!(!room(109, 100, 10));
    assert!(!room(u64::MAX - 1, u64::MAX, 1), "past u64's end");
}

#[tokio::test(flavor = "multi_thread")]
async fn an_upload_cut_short_by_a_client_that_goes_leaves_nothing() {
    use tokio::io::AsyncWriteExt;
    let scratch = Scratch::new();
    let roots = Roots::make(scratch.0.join("data"), scratch.0.join("scratch")).unwrap();
    let service = build_from(Arc::new(instrument()), roots, Options::default()).unwrap();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let serving = tokio::spawn(service.serve(listener, async move {
        let _ = stopped.await;
    }));
    let mut stream = tokio::net::TcpStream::connect(address).await.unwrap();
    let head = format!(
        "POST {UPLOADS}?name=cut.tif HTTP/1.1\r\nHost: {address}\r\nContent-Type: application/octet-stream\r\nContent-Length: 10000000\r\n\r\n"
    );
    stream.write_all(head.as_bytes()).await.unwrap();
    stream.write_all(&vec![1u8; 1 << 16]).await.unwrap();
    stream.flush().await.unwrap();
    // Being received: its file there, with what came.
    let folder = scratch.0.join("scratch").join(FOLDER);
    until("the upload's file, part written", || {
        std::fs::read_dir(&folder)
            .unwrap()
            .any(|e| e.unwrap().metadata().unwrap().len() > 0)
    })
    .await;
    // The client goes: nothing left.
    drop(stream);
    until("the folder empty", || staged(&scratch).is_empty()).await;
    stop.send(()).unwrap();
    serving.await.unwrap().unwrap();
}

#[tokio::test]
async fn a_staged_file_goes_a_day_after_it_came_and_a_restart_forgets_them() {
    let scratch = Scratch::new();
    let clock = Arc::new(ManualClock::new(UtcTime::now()));
    let options = UploadOptions {
        clock: clock.clone(),
        ..UploadOptions::default()
    };
    let (client, store) = start(&scratch, options.clone()).await;
    store.create_project("p").unwrap();
    let id = |answer: &Value| answer["id"].as_str().unwrap().to_owned();
    let first = id(&upload(&client, "first.png", vec![1; 10], true).await.1);
    clock.advance(Duration::from_secs(23 * 60 * 60));
    let second = id(&upload(&client, "second.png", vec![2; 10], true).await.1);
    // The first a day old to the nanosecond: kept, as a day isn't yet past.
    clock.advance(Duration::from_secs(60 * 60));
    let edge = id(&upload(&client, "edge.png", vec![4; 10], true).await.1);
    assert_eq!(staged(&scratch).len(), 3, "a day not yet past");
    // The first a day and an hour old, the second two hours: the next upload sweeps the first.
    clock.advance(Duration::from_secs(60 * 60));
    let third = id(&upload(&client, "third.png", vec![3; 10], true).await.1);
    assert_eq!(
        staged(&scratch),
        [second.clone(), edge.clone(), third.clone()]
    );
    let gone = invoke(
        &client,
        "/datasets/import",
        json!({ "project": "p", "upload": first }),
    )
    .await;
    assert_eq!(gone["status"], "error", "{gone}");
    assert!(
        gone["error"]
            .to_string()
            .contains("none is staged by that id"),
        "{gone}"
    );
    // An import sweeps too: the second a day and an hour old, the edge's a day, the third 23
    // hours.
    clock.advance(Duration::from_secs(23 * 60 * 60));
    let _ = invoke(
        &client,
        "/datasets/import",
        json!({ "project": "p", "upload": "nothing" }),
    )
    .await;
    assert_eq!(staged(&scratch), [edge, third]);
    // A restart: none.
    drop(client);
    let (_client, _) = start(&scratch, options).await;
    assert!(staged(&scratch).is_empty());
}

/// A grey PNG of 16 × 8, and its samples.
fn picture() -> (Vec<u8>, Samples) {
    let samples = Samples::U8((0..128).map(|v| v as u8 * 2).collect());
    let png = tetera_store::export::png::encode(16, 8, 1, &samples).unwrap();
    (png, samples)
}

/// Imports `body` and waits for its job: the job, ended.
async fn imported(client: &TestClient, body: Value) -> Value {
    let started = invoke(client, "/datasets/import", body).await;
    assert_eq!(started["status"], "completed", "{started}");
    let job = &started["output"];
    assert_eq!(job["kind"], "compute", "{job}");
    ended(client, job["id"].as_str().unwrap()).await
}

#[tokio::test]
async fn an_upload_imports_as_a_job_into_a_dataset_and_is_used_up() {
    let scratch = Scratch::new();
    let (client, store) = start(&scratch, UploadOptions::default()).await;
    store.create_project("p").unwrap();
    let (png, samples) = picture();
    let (_, up) = upload(&client, "cells.png", png.clone(), true).await;
    let id = up["id"].as_str().unwrap().to_owned();
    let job = imported(&client, json!({ "project": "p", "upload": id })).await;
    assert_eq!(job["state"], "succeeded", "{job}");
    assert_eq!(job["name"], "import cells.png");
    let dataset = job["result"]["dataset"].as_str().unwrap();
    let info = store.dataset(dataset).unwrap();
    assert_eq!(
        (info.kind.as_str(), info.name.as_str(), info.frames),
        ("import", "cells", 1)
    );
    assert_eq!(store.read(dataset).unwrap().read(0).unwrap(), samples);
    assert!(staged(&scratch).is_empty());
    // Used up.
    let again = invoke(
        &client,
        "/datasets/import",
        json!({ "project": "p", "upload": id }),
    )
    .await;
    assert_eq!(again["status"], "error", "{again}");
    // A name given, trimmed; one of spaces, the file's; and a file named by its extension
    // alone, all of it.
    for (file, given, name) in [
        ("cells.png", " my cells ", "my cells"),
        ("cells.png", "  ", "cells"),
        (".png", "", ".png"),
    ] {
        let (_, up) = upload(&client, file, png.clone(), true).await;
        let job = imported(
            &client,
            json!({ "project": "p", "upload": up["id"], "name": given }),
        )
        .await;
        let dataset = job["result"]["dataset"].as_str().unwrap();
        assert_eq!(store.dataset(dataset).unwrap().name, name);
    }
    // A picture that fails in its job, a pixel wide: the job failed, the upload removed.
    let narrow = tetera_store::export::png::encode(1, 4, 1, &Samples::U8(vec![0; 4])).unwrap();
    let (_, up) = upload(&client, "narrow.png", narrow, true).await;
    let job = imported(&client, json!({ "project": "p", "upload": up["id"] })).await;
    assert_eq!(job["state"], "failed", "{job}");
    assert!(staged(&scratch).is_empty());
    assert_eq!(store.datasets("p").unwrap().len(), 4);
}

#[tokio::test]
async fn an_import_of_no_project_no_upload_or_no_picture_is_refused_at_once() {
    let scratch = Scratch::new();
    let (client, store) = start(&scratch, UploadOptions::default()).await;
    store.create_project("p").unwrap();
    let (_, up) = upload(&client, "notes.txt", b"not a picture".to_vec(), true).await;
    let id = up["id"].as_str().unwrap().to_owned();
    let refused = async |body: Value| {
        let answer = invoke(&client, "/datasets/import", body).await;
        assert_eq!(answer["status"], "error", "{answer}");
        answer["error"].to_string()
    };
    // No such project: refused, the upload kept for another.
    let why = refused(json!({ "project": "nowhere", "upload": id })).await;
    assert!(why.contains("no project named"), "{why}");
    assert_eq!(staged(&scratch), std::slice::from_ref(&id));
    // Not a picture: refused, and removed.
    let why = refused(json!({ "project": "p", "upload": id })).await;
    assert!(why.contains("not a PNG, a TIFF or a JPEG"), "{why}");
    assert!(staged(&scratch).is_empty());
    // No such upload.
    let why = refused(json!({ "project": "p", "upload": "nothing" })).await;
    assert!(why.contains("upload nothing"), "{why}");
    assert!(store.datasets("p").unwrap().is_empty());
}
