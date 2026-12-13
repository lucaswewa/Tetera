//! P4.10a over HTTP: the user's annotations saved, read back, replaced and deleted, each change
//! told; a shape measured on a grey frame of known values, a table's points counted; and what
//! can't be saved or measured refused.

use crate::datasets::tests::{bench, rgb};
use crate::tests::{Scratch, invoke};
use serde_json::{Value, json};
use std::time::Duration;
use teta_wot::testing::TestClient;
use tetera_core::PixelFormat;
use tetera_core::frame::meta::FrameMeta;
use tetera_store::{DatasetSpec, Maker, NewArtifact, Samples, Store};

/// What `path` answers to `body`: its output, or why it was refused.
async fn asked(client: &TestClient, path: &str, body: Value) -> Result<Value, String> {
    let done = invoke(client, path, body).await;
    match done["status"].as_str() {
        Some("completed") => Ok(done["output"].clone()),
        _ => Err(done["error"]["detail"].as_str().unwrap().to_string()),
    }
}

/// A grey dataset of two 16-bit frames 32 × 16, each pixel `x + 100 y + 1000 t`, a pixel 0.5 µm:
/// its id.
fn grey(store: &Store) -> String {
    let _ = store.create_project("p");
    let spec = DatasetSpec {
        name: "grey".into(),
        kind: "capture".into(),
        format: PixelFormat::Mono16,
        width: 32,
        height: 16,
        frames: 2,
        pixel_size_um: 0.5,
        interval_s: 0.0,
        z_step_um: None,
        instrument: json!({}),
    };
    let mut w = store.create_dataset("p", spec).unwrap();
    for t in 0..2u16 {
        let samples = (0..16u16).flat_map(|y| (0..32).map(move |x| x + 100 * y + 1000 * t));
        w.append_samples(Samples::U16(samples.collect()), FrameMeta::default())
            .unwrap();
    }
    w.finish().unwrap().id
}

fn a_box(x: f64, y: f64, width: f64, height: f64) -> Value {
    json!({ "at": { "shape": "box", "x": x, "y": y, "width": width, "height": height }, "label": "a nucleus" })
}

#[tokio::test(flavor = "multi_thread")]
async fn annotations_are_saved_read_back_replaced_and_deleted_each_told() {
    let scratch = Scratch::new();
    let (client, store, _) = bench(&scratch).await;
    let id = rgb(&store);
    let mut changes = client.events("/workspace/changed").await;
    let mut next = async || {
        changes
            .next_within(Duration::from_secs(10))
            .await
            .expect("a change")
    };
    let read = async || asked(&client, "/workspace/annotations", json!({ "dataset": id })).await;
    assert_eq!(read().await.unwrap(), json!([]));
    let save =
        |frame: u64, shapes: Value| json!({ "dataset": id, "frame": frame, "shapes": shapes });
    let saved = asked(
        &client,
        "/workspace/save_annotations",
        save(1, json!([a_box(2.0, 3.0, 10.0, 5.0)])),
    )
    .await
    .unwrap();
    assert_eq!(next().await, json!({ "dataset": id, "frame": 1 }));
    assert_eq!(saved["frame"], 1);
    assert_eq!(saved["shapes"], json!([a_box(2.0, 3.0, 10.0, 5.0)]));
    // Kept as an artifact of the frame, the user's, which the datasets list.
    let artifacts = asked(&client, "/datasets/artifacts", json!({ "id": id }))
        .await
        .unwrap();
    assert_eq!(artifacts[0]["info"]["id"], saved["artifact"]);
    assert_eq!(artifacts[0]["info"]["maker"]["id"], "user");
    assert_eq!(
        artifacts[0]["info"]["maker"]["version"],
        crate::server::API_VERSION
    );
    // Replaced, and another frame's.
    let point = json!({ "at": { "shape": "point", "x": 1.5, "y": 2.5 } });
    asked(
        &client,
        "/workspace/save_annotations",
        save(1, json!([point])),
    )
    .await
    .unwrap();
    assert_eq!(next().await, json!({ "dataset": id, "frame": 1 }));
    asked(
        &client,
        "/workspace/save_annotations",
        save(0, json!([a_box(0.0, 0.0, 1.0, 1.0)])),
    )
    .await
    .unwrap();
    assert_eq!(next().await, json!({ "dataset": id, "frame": 0 }));
    let all = read().await.unwrap();
    let frames: Vec<_> = all
        .as_array()
        .unwrap()
        .iter()
        .map(|a| (a["frame"].clone(), a["shapes"].clone()))
        .collect();
    assert_eq!(
        frames,
        [
            (json!(0), json!([a_box(0.0, 0.0, 1.0, 1.0)])),
            (json!(1), json!([point]))
        ]
    );
    // Deleted, and told; none left, and not told: the next told is frame 0's.
    let gone = json!({ "dataset": id, "frame": 1 });
    assert_eq!(
        asked(&client, "/workspace/delete_annotations", gone.clone())
            .await
            .unwrap(),
        true
    );
    assert_eq!(next().await, gone);
    assert_eq!(
        asked(&client, "/workspace/delete_annotations", gone)
            .await
            .unwrap(),
        false
    );
    assert_eq!(
        asked(&client, "/workspace/save_annotations", save(0, json!([])))
            .await
            .unwrap(),
        Value::Null
    );
    assert_eq!(next().await, json!({ "dataset": id, "frame": 0 }));
    assert_eq!(read().await.unwrap(), json!([]));
    client.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_shape_is_measured_on_the_frame_and_a_tables_points_counted() {
    let scratch = Scratch::new();
    let (client, store, _) = bench(&scratch).await;
    let id = grey(&store);
    let table = NewArtifact {
        name: "nuclei".into(),
        summary: String::new(),
        frame: Some(1),
        contents: serde_json::from_value(json!({
            "kind": "table",
            "columns": [{ "name": "x", "type": "number" }, { "name": "y", "type": "number" }],
            "rows": [[3, 2], [4.5, 3.5], [20, 10], [5.5, 1]],
        }))
        .unwrap(),
    };
    let maker = Maker {
        extension: Some("org.example".into()),
        version: "1".into(),
        id: "n".into(),
        parameters: Value::Null,
    };
    let table = store
        .create_artifact(&id, table, maker, None)
        .unwrap()
        .finish()
        .unwrap();
    let line = json!({ "at": { "shape": "line", "points": [[0.5, 0.5], [6.5, 0.5]] } });
    let measure = json!({ "dataset": id, "frame": 1, "shapes": [a_box(2.0, 1.0, 3.0, 3.0), line], "table": table.id });
    let measured = asked(&client, "/workspace/measure", measure).await.unwrap();
    // The box: 9 pixels, 2.25 µm²; its perimeter 12 pixels, 6 µm; the frame's values over it.
    let b = &measured[0];
    assert_eq!(
        (b["area_px"].clone(), b["area_um2"].clone()),
        (json!(9.0), json!(2.25))
    );
    assert_eq!(
        (b["length_px"].clone(), b["length_um"].clone()),
        (json!(12.0), json!(6.0))
    );
    assert_eq!(
        (b["pixels"].clone(), b["count"].clone()),
        (json!(9), json!(2))
    );
    let values: Vec<f64> = (1..4)
        .flat_map(|y| (2..5).map(move |x| f64::from(x + 100 * y + 1000)))
        .collect();
    let mean = values.iter().sum::<f64>() / 9.0;
    let std = (values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / 9.0).sqrt();
    assert_eq!(
        b["intensity"],
        json!([{ "mean": mean, "std": std, "min": 1102.0, "max": 1304.0 }])
    );
    // The line: 6 pixels long, 3 µm, through 7; no area, nor a count.
    let l = &measured[1];
    assert_eq!(
        (
            l["length_px"].clone(),
            l["length_um"].clone(),
            l["pixels"].clone()
        ),
        (json!(6.0), json!(3.0), json!(7))
    );
    assert_eq!(
        (l["area_px"].clone(), l["count"].clone()),
        (Value::Null, Value::Null)
    );
    assert_eq!(l["intensity"][0]["mean"], 1003.0);
    // Without a table, nothing counted; frame 0's values.
    let plain = json!({ "dataset": id, "frame": 0, "shapes": [a_box(0.0, 0.0, 2.0, 1.0)] });
    let measured = asked(&client, "/workspace/measure", plain).await.unwrap();
    assert_eq!(measured[0]["count"], Value::Null);
    assert_eq!(measured[0]["intensity"][0]["mean"], 0.5);
    client.stop().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn what_cant_be_saved_or_measured_is_refused() {
    let scratch = Scratch::new();
    let (client, store, _) = bench(&scratch).await;
    let id = grey(&store);
    let refused = async |path: &str, body: Value| asked(&client, path, body).await.unwrap_err();
    let beyond = json!([a_box(30.0, 0.0, 4.0, 4.0)]);
    for path in ["/workspace/save_annotations", "/workspace/measure"] {
        let why = refused(
            path,
            json!({ "dataset": id, "frame": 2, "shapes": [a_box(0.0, 0.0, 1.0, 1.0)] }),
        )
        .await;
        let missing = why.starts_with("not_found") && why.contains("there is no frame 2");
        assert!(missing, "{path}: {why}");
        let why = refused(path, json!({ "dataset": id, "frame": 0, "shapes": beyond })).await;
        assert!(why.starts_with("invalid_argument"), "{path}: {why}");
        let why = refused(
            path,
            json!({ "dataset": "nothing", "frame": 0, "shapes": [] }),
        )
        .await;
        assert!(why.starts_with("not_found"), "{path}: {why}");
    }
    let two_points = json!([{ "at": { "shape": "polygon", "points": [[0, 0], [1, 1]] } }]);
    let why = refused(
        "/workspace/measure",
        json!({ "dataset": id, "frame": 0, "shapes": two_points }),
    )
    .await;
    assert_eq!(
        why,
        "invalid_argument: shape 0: 2 points: there are 3 or more"
    );
    let why = refused(
        "/workspace/measure",
        json!({ "dataset": id, "frame": 0, "shapes": [], "table": "nothing" }),
    )
    .await;
    assert!(why.starts_with("not_found"), "{why}");
    let why = refused("/workspace/annotations", json!({ "dataset": "nothing" })).await;
    assert!(why.starts_with("not_found"), "{why}");
    client.stop().await;
}
