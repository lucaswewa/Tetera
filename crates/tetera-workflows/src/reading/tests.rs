//! Saved datasets read by a workflow (P3.02a), on a real store: a compute run's reads, what it
//! is refused, and a run with the instrument reading too.

use super::*;
use crate::instrument::run_workflow;
use crate::instrument::tests::{Heard, fixture_with, with};
use crate::scan::tests::{Bench, FOCUS, bench};
use crate::tests::shared;
use serde_json::{Value as Json, json};
use tetera_core::frame::format::BayerPattern;
use tetera_core::frame::meta::FrameMeta;
use tetera_core::{Timestamp, Um};
use tetera_store::{DatasetSpec, Samples};

const W: u32 = 8;
const H: u32 = 4;
const FRAMES: u64 = 5;
const READS: &str = r#"workflows = ["fixture.reads"]"#;

/// A saved scan of five Bayer frames in `store`: its ID. Frame `k`'s samples are all `100 + k`.
/// It was taken at (100 k, −50 k, 7) µm, 40 k ms after the first.
fn scan(store: &Store) -> String {
    let objective = json!({
        "name": "10x", "model": "Plan", "magnification": 10.0, "numerical_aperture": 0.25,
        "working_distance_mm": 10.6,
    });
    let spec = DatasetSpec {
        name: "scan".into(),
        kind: "scan".into(),
        format: PixelFormat::Bayer16 {
            pattern: BayerPattern::Rggb,
            significant_bits: 12,
        },
        width: W,
        height: H,
        frames: FRAMES,
        pixel_size_um: 0.65,
        interval_s: 0.0,
        z_step_um: None,
        instrument: json!({ "instrument": { "objective": objective } }),
    };
    let mut writer = store.create_dataset("p", spec).unwrap();
    for k in 0..FRAMES {
        let at = StagePos::new(Um(100.0 * k as f64), Um(-50.0 * k as f64), Um(7.0));
        let meta = FrameMeta {
            seq: k,
            exposure_start: Timestamp(1_000_000_000 + k * 40_000_000),
            position: Some(at),
            ..FrameMeta::default()
        };
        let samples = vec![100 + k as u16; (W * H) as usize];
        writer.append_samples(Samples::U16(samples), meta).unwrap();
    }
    writer.finish().unwrap().id
}

/// `fixture.reads`, its extension given `permissions`, loaded in `b`'s scratch folder.
fn reader(b: &Bench, permissions: &str) -> ExtensionWorkflow {
    let extensions = fixture_with(&b.scratch.0, "reader", READS, permissions);
    extensions.workflow("fixture.reads").unwrap().clone()
}

/// `workflow` run as a compute run on `b`'s store, with `params`.
fn compute(
    b: &Bench,
    workflow: &ExtensionWorkflow,
    heard: &Heard,
    params: Json,
) -> Result<WorkflowResult> {
    with(b, heard, |rig, control| {
        run_compute(rig.store, workflow, &params, control)
    })
}

#[test]
fn a_compute_run_reads_every_frame_of_a_saved_scan_and_where_each_was_taken() {
    let _cpu = shared();
    let b = bench(FOCUS);
    let id = scan(&b.store);
    let workflow = reader(&b, "[]");
    assert!(!workflow.uses_instrument());
    let heard = Heard::default();
    let params = json!({ "does": "reads", "dataset": id, "table": true });
    let done = compute(&b, &workflow, &heard, params).unwrap();
    let result = &done.result;
    let about = json!({
        "frames": 5, "width": 8, "height": 4, "bayer": "RGGB", "bits": 12,
        "pixel_size_um": 0.65, "objective": "10x",
    });
    assert_eq!(result["about"], about);
    for k in 0..FRAMES {
        let i = k as usize;
        let at = json!([100.0 * k as f64, -50.0 * k as f64, 7.0]);
        assert_eq!(result["positions"][i], at, "frame {k}");
        assert_eq!(result["each"][i]["ms"], json!(40.0 * k as f64), "frame {k}");
        let sum = u64::from(W * H) * (100 + k);
        assert_eq!(result["sums"][i], json!(sum), "frame {k}");
    }
    // It made no dataset, and its table is kept with the scan it names.
    assert!(done.datasets.is_empty());
    let kept = b.store.artifacts(&id).unwrap();
    let names: Vec<&str> = kept.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["positions"]);
    let progress = heard.progress.lock().unwrap();
    assert_eq!(progress.last(), Some(&(1.0, "reading".to_owned())));
}

#[test]
fn a_compute_run_is_refused_what_isnt_there_and_the_microscope() {
    let _cpu = shared();
    let b = bench(FOCUS);
    let id = scan(&b.store);
    let workflow = reader(&b, "[]");
    let heard = Heard::default();
    let refused = |params: Json| {
        let why = compute(&b, &workflow, &heard, params).unwrap_err();
        why.message().to_owned()
    };
    let why = refused(json!({ "does": "frame", "dataset": id, "index": FRAMES }));
    let past = format!("dataset {id} has 5 frames: there is no frame 5");
    assert!(why.contains(&past), "{why}");
    let why = refused(json!({ "does": "reads", "dataset": "missing" }));
    assert!(why.contains("missing"), "{why}");
    let why = refused(json!({ "does": "moves" }));
    assert!(why.contains("the instrument isn't lent"), "{why}");
    // Eight frames read are lent at once, and no more.
    let why = refused(json!({ "does": "holds", "dataset": id, "count": 9 }));
    assert!(why.contains("8 frames are lent already"), "{why}");
    let params = json!({ "does": "holds", "dataset": id, "count": 8 });
    let held = compute(&b, &workflow, &heard, params).unwrap();
    assert_eq!(held.result["held"], 8);
    // With no dataset of its own, its artifact must name one.
    let unnamed = json!({ "does": "reads", "dataset": id, "table": true, "unnamed": true });
    let why = refused(unnamed);
    assert!(why.contains("must name the one it is kept with"), "{why}");
    assert!(b.store.artifacts(&id).unwrap().is_empty());
}

#[test]
fn a_run_with_the_instrument_reads_a_saved_scan_too_but_never_as_a_compute_run() {
    let _cpu = shared();
    let b = bench(FOCUS);
    let id = scan(&b.store);
    let workflow = reader(&b, r#"["instrument"]"#);
    assert!(workflow.uses_instrument());
    let heard = Heard::default();
    let params = json!({ "does": "frame", "dataset": id, "index": 3 });
    let done = with(&b, &heard, |rig, control| {
        run_workflow(rig, &workflow, &params, control)
    })
    .unwrap();
    assert_eq!(done.result["sum"], json!(u64::from(W * H) * 103));
    let at = json!({ "x": 300.0, "y": -150.0, "z": 7.0 });
    assert_eq!(done.result["at"], at);
    let why = compute(&b, &workflow, &heard, params).unwrap_err();
    assert!(why.message().contains("runs as a hardware job"), "{why}");
}

/// A saved series of two grey frames in `store`, with no positions and no objective: its ID.
/// Each sample is 7; the second frame was taken 5 ms after the first.
fn grey(store: &Store) -> String {
    let spec = DatasetSpec {
        name: "grey".into(),
        kind: "series".into(),
        format: PixelFormat::Mono16,
        width: W,
        height: H,
        frames: 2,
        pixel_size_um: 0.65,
        interval_s: 0.005,
        z_step_um: None,
        instrument: json!({}),
    };
    let mut writer = store.create_dataset("p", spec).unwrap();
    for k in 0..2 {
        let meta = FrameMeta {
            seq: k,
            exposure_start: Timestamp(1_000_000_000 + k * 5_000_000),
            ..FrameMeta::default()
        };
        let samples = vec![7; (W * H) as usize];
        writer.append_samples(Samples::U16(samples), meta).unwrap();
    }
    writer.finish().unwrap().id
}

#[test]
fn a_grey_dataset_is_read_and_what_it_didnt_record_is_said_not_made_up() {
    let _cpu = shared();
    let b = bench(FOCUS);
    let id = grey(&b.store);
    let workflow = reader(&b, "[]");
    let heard = Heard::default();
    let params = json!({ "does": "reads", "dataset": id });
    let done = compute(&b, &workflow, &heard, params).unwrap();
    let result = &done.result;
    let about = json!({
        "frames": 2, "width": 8, "height": 4, "bayer": null, "bits": 16,
        "pixel_size_um": 0.65, "objective": null,
    });
    assert_eq!(result["about"], about);
    // No place is made up: none in what it holds, and NaN for each frame read, which JSON
    // gives as null.
    let each = json!([{ "at": null, "ms": 0.0 }, { "at": null, "ms": 5.0 }]);
    assert_eq!(result["each"], each);
    let nowhere = json!([null, null, null]);
    assert_eq!(result["positions"], json!([nowhere, nowhere]));
    let sum = u64::from(W * H) * 7;
    assert_eq!(result["sums"], json!([sum, sum]));
}

#[test]
fn a_compute_runs_instrument_frees_frames_and_has_no_microscope_to_use() {
    // Asked directly, as the host refuses the microscope's calls before they reach it.
    let _cpu = shared();
    let b = bench(FOCUS);
    let heard = Heard::default();
    with(&b, &heard, |rig, control| {
        let mut reader = Reader {
            store: rig.store,
            control,
            reads: Reads::default(),
            lent: 0,
        };
        reader.ask(Request::Release { frame: 1 }).unwrap();
        let to = calls::Position {
            x: 0.0,
            y: 0.0,
            z: 0.0,
        };
        let why = reader.ask(Request::Move { to }).unwrap_err();
        assert!(why.message().contains("no microscope"), "{why}");
        let why = reader.ask(Request::Autofocus).unwrap_err();
        assert!(why.message().contains("no microscope"), "{why}");
    });
}
