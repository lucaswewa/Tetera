//! Saved datasets read by a workflow (P3.02a), on a real store: a compute run's reads, what it
//! is refused, and a run with the instrument reading too.

use super::*;
use crate::instrument::tests::{Heard, fixture_with, with, with_calibration};
use crate::instrument::{WorkflowRig, run_workflow};
use crate::scan::tests::{Bench, FOCUS, bench};
use crate::tests::shared;
use serde_json::{Value as Json, json};
use std::time::Duration;
use tetera_core::frame::format::{BayerPattern, Binning};
use tetera_core::frame::meta::FrameMeta;
use tetera_core::{Timestamp, Um};
use tetera_imaging::{MasterDark, Mosaic, MosaicLayout};
use tetera_store::calibration::Measurement;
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
        run_compute(&compute_rig(rig), workflow, &params, control)
    })
}

/// What a compute run is lent of `rig`.
fn compute_rig<'a>(rig: &WorkflowRig<'a>) -> ComputeRig<'a> {
    ComputeRig {
        store: rig.store,
        calibrations: rig.calibrations,
        recipes: rig.recipes,
        registry: rig.registry,
        compute: rig.compute,
    }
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
        let rig = compute_rig(rig);
        let mut reader = Reader {
            rig: &rig,
            control,
            reads: Reads::default(),
            recipes: Recipes::new(rig.recipes, rig.registry, rig.compute, rig.calibrations),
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
        let why = reader
            .ask(Request::Autofocus(Default::default()))
            .unwrap_err();
        assert!(why.message().contains("no microscope"), "{why}");
    });
}

/// 10×'s calibration sets, in `b`'s data root.
fn calibrations(b: &Bench) -> Calibrations {
    let root = b.scratch.0.join("data");
    Calibrations::open(&root, &root.join("tetera.db")).unwrap()
}

/// How a saved dataset's frames were taken.
struct Taken {
    /// Their width and height.
    size: (u32, u32),
    /// Their exposure, and gain.
    exposure: Duration,
    gain: f64,
    /// A pixel's size at the sample, µm.
    pixel_um: f64,
    /// The instrument, as the dataset recorded it.
    instrument: Json,
}

impl Taken {
    /// Frames of 8 × 4 at 20 ms and a gain of 2, 0.65 µm a pixel, naming 10×'s calibration
    /// `version`, if any.
    fn named(version: Option<u32>) -> Self {
        let calibration = version.map(|v| json!({ "objective": "10x", "version": v }));
        Self {
            size: (W, H),
            exposure: Duration::from_millis(20),
            gain: 2.0,
            pixel_um: 0.65,
            instrument: json!({ "instrument": { "calibration": calibration } }),
        }
    }
}

/// The layout of an RGGB frame, 12 bits, of `(width, height)`.
fn rggb((width, height): (u32, u32)) -> MosaicLayout {
    MosaicLayout {
        width,
        height,
        pattern: BayerPattern::Rggb,
        significant_bits: 12,
    }
}

/// A saved dataset of `FRAMES` RGGB frames, 12 bits, in `store`, taken as `taken` says: its ID.
/// Frame `k`'s sample at `(x, y)` is `sample(k, x, y)`.
fn saved(store: &Store, taken: Taken, sample: impl Fn(u64, u32, u32) -> u16) -> String {
    let (w, h) = taken.size;
    let spec = DatasetSpec {
        name: "calibrated".into(),
        kind: "scan".into(),
        format: PixelFormat::Bayer16 {
            pattern: BayerPattern::Rggb,
            significant_bits: 12,
        },
        width: w,
        height: h,
        frames: FRAMES,
        pixel_size_um: taken.pixel_um,
        interval_s: 0.0,
        z_step_um: None,
        instrument: taken.instrument,
    };
    let mut writer = store.create_dataset("p", spec).unwrap();
    for k in 0..FRAMES {
        let meta = FrameMeta {
            seq: k,
            exposure: taken.exposure,
            gain: taken.gain,
            ..FrameMeta::default()
        };
        let samples = (0..w * h).map(|i| sample(k, i % w, i / w)).collect();
        writer.append_samples(Samples::U16(samples), meta).unwrap();
    }
    writer.finish().unwrap().id
}

/// A master dark of `level` everywhere, for frames of `size`, taken at `exposure` ms and `gain`.
fn dark(size: (u32, u32), (exposure, gain): (u64, f64), level: u16) -> (MasterDark, Json) {
    let dark = MasterDark {
        exposure: Duration::from_millis(exposure),
        gain,
        mode: 0,
        binning: Binning::default(),
        mosaic: Mosaic::new(rggb(size), vec![level; (size.0 * size.1) as usize]).unwrap(),
    };
    (dark, json!({}))
}

/// `workflow` run as a compute run on `b`'s store with `params`, `calibrations` given.
fn compute_calibrated(
    b: &Bench,
    workflow: &ExtensionWorkflow,
    calibrations: &Calibrations,
    params: Json,
) -> Result<Json> {
    let heard = Heard::default();
    with_calibration(b, &heard, (Some(calibrations), None), |rig, control| {
        run_compute(&compute_rig(rig), workflow, &params, control)
    })
    .map(|done| done.result)
}

#[test]
fn a_frame_read_through_a_recipe_takes_the_masters_of_the_calibration_its_dataset_names() {
    let _cpu = shared();
    let b = bench(FOCUS);
    let workflow = reader(&b, "[]");
    let calibrations = calibrations(&b);
    let size = (W, H);
    let darks = vec![
        dark(size, (20, 1.0), 10),
        dark(size, (40, 2.0), 30),
        dark(size, (20, 2.0), 50),
    ];
    let named = calibrations
        .record("10x", Measurement::Darks(darks))
        .unwrap();
    // A newer set, the one in use now, whose dark for these frames differs.
    let newer = Measurement::Darks(vec![dark(size, (20, 2.0), 70)]);
    calibrations.record("10x", newer).unwrap();
    let id = saved(&b.store, Taken::named(Some(named.version)), |k, _, _| {
        100 + k as u16
    });
    let read = |id: &str, index: u64, recipe: &str| {
        let params = json!({ "does": "frame", "dataset": id, "index": index, "recipe": recipe });
        compute_calibrated(&b, &workflow, &calibrations, params)
    };
    // The dark at 20 ms and a gain of 2, of the set the dataset names.
    for k in 0..FRAMES {
        let read = read(&id, k, "less dark").unwrap();
        assert_eq!(
            [&read["least"], &read["most"]],
            [&json!(50 + k); 2],
            "frame {k}"
        );
    }
    // Frames at an exposure that no dark is within 2 % of: said.
    let other = Taken {
        exposure: Duration::from_millis(30),
        ..Taken::named(Some(named.version))
    };
    let other = saved(&b.store, other, |_, _, _| 100);
    let why = read(&other, 0, "less dark").unwrap_err();
    let said = "no master dark for mode 0, binning 1 × 1, gain 2, 30.000 ms, 8 × 4 and 12 bits";
    assert!(why.message().contains(said), "{why}");
    // A dataset that names no calibration has no masters.
    let unnamed = saved(&b.store, Taken::named(None), |_, _, _| 100);
    let why = read(&unnamed, 0, "less dark").unwrap_err();
    let said = format!("the recipe takes `dark`, and dataset {unnamed}'s calibration has none");
    assert!(why.message().contains(&said), "{why}");
}

#[test]
fn a_blank_frame_read_through_raw_to_colour_is_even_once_its_flat_divides_it() {
    let _cpu = shared();
    let b = bench(FOCUS);
    let workflow = reader(&b, "[]");
    let calibrations = calibrations(&b);
    let size = (32, 24);
    // A lens's vignetting: the corners a third darker than the middle.
    let vignette = |x: u32, y: u32| {
        let (dx, dy) = (f64::from(x) - 15.5, f64::from(y) - 11.5);
        2_000.0 * (1.0 - (dx * dx + dy * dy) / 1_000.0)
    };
    let flat = (0..size.0 * size.1).map(|i| vignette(i % size.0, i / size.0) as u16);
    let flat = Mosaic::new(rggb(size), flat.collect()).unwrap();
    let darks = Measurement::Darks(vec![dark(size, (20, 2.0), 64)]);
    calibrations.record("10x", darks).unwrap();
    let set = calibrations
        .record("10x", Measurement::Flat(flat, json!({})))
        .unwrap();
    // A blank slide through the same lens, the dark on top.
    let taken = Taken {
        size,
        ..Taken::named(Some(set.version))
    };
    let id = saved(&b.store, taken, |_, x, y| {
        64 + (0.9 * vignette(x, y)) as u16
    });
    let read = |recipe: Option<&str>| {
        let params = json!({ "does": "frame", "dataset": id, "index": 0, "recipe": recipe });
        compute_calibrated(&b, &workflow, &calibrations, params).unwrap()
    };
    let raw = read(None);
    // Its patches' means are 11 % apart before the flat.
    assert!(raw["evenness"].as_f64().unwrap() > 0.08, "{raw}");
    let colour = read(Some("raw-to-colour"));
    assert_eq!(colour["channels"], 3, "8-bit RGB");
    let evenness = colour["evenness"].as_f64().unwrap();
    assert!(evenness < 0.02, "even within {:.1} %", evenness * 100.0);
}

#[test]
fn a_datasets_geometry_is_the_one_it_recorded_or_its_calibrations_or_else_the_nominal() {
    let _cpu = shared();
    let b = bench(FOCUS);
    let calibrations = calibrations(&b);
    // The camera against the stage, as pixel_size gives it: 0.243 µm a sensor pixel.
    let turned = |angle_deg: f64, m: f64| {
        let (sin, cos) = angle_deg.to_radians().sin_cos();
        [[m * cos, -m * sin], [m * sin, m * cos]]
    };
    let measured = Measurement::Geometry {
        pixel_um: 0.243,
        angle_deg: 0.58,
        camera_to_stage: turned(0.58, 0.243),
        checkerboard: None,
        report: json!({}),
    };
    let old = calibrations.record("10x", measured).unwrap();
    // As a dataset records it: the same, but turned 0.61°.
    let mut part = old.geometry.clone().unwrap();
    (part.angle_deg, part.camera_to_stage) = (0.61, turned(0.61, 0.243));
    // A new dataset records its geometry: that one is given, though the set has another.
    let mut new = Taken {
        pixel_um: 0.243,
        ..Taken::named(Some(old.version))
    };
    new.instrument["instrument"]["geometry"] = serde_json::to_value(part).unwrap();
    let new = saved(&b.store, new, |_, _, _| 100);
    // An older one names its calibration, of frames binned 2 × 2; the oldest names none.
    let binned = Taken {
        pixel_um: 0.486,
        ..Taken::named(Some(old.version))
    };
    let binned = saved(&b.store, binned, |_, _, _| 100);
    let oldest = saved(&b.store, Taken::named(None), |_, _, _| 100);
    let heard = Heard::default();
    with_calibration(&b, &heard, (Some(&calibrations), None), |rig, control| {
        let rig = compute_rig(rig);
        let mut reader = Reader {
            rig: &rig,
            control,
            reads: Reads::default(),
            recipes: Recipes::new(rig.recipes, rig.registry, rig.compute, rig.calibrations),
            lent: 0,
        };
        let mut geometry = |dataset: &str| {
            let request = Request::DatasetInfo {
                dataset: dataset.to_owned(),
            };
            let about = reader.ask(request).unwrap().json;
            serde_json::from_value::<calls::DatasetAbout>(about)
                .unwrap()
                .geometry
        };
        let recorded = geometry(&new);
        assert_eq!(recorded.angle_deg, 0.61);
        assert_eq!(recorded.calibration, Some(old.version));
        // Twice the sensor pixel's size, and the same angle.
        let from_set = geometry(&binned);
        assert_eq!((from_set.angle_deg, from_set.pixel_size_um), (0.58, 0.486));
        let expected = turned(0.58, 0.486);
        for (row, want) in from_set.camera_to_stage.iter().zip(expected) {
            for (v, w) in row.iter().zip(want) {
                assert!((v - w).abs() < 1e-12, "{:?}", from_set.camera_to_stage);
            }
        }
        let nominal = calls::Geometry {
            pixel_size_um: 0.65,
            width: W,
            height: H,
            angle_deg: 0.0,
            camera_to_stage: [[0.65, 0.0], [0.0, 0.65]],
            calibration: None,
        };
        assert_eq!(geometry(&oldest), nominal);
    });
}

#[test]
fn a_compute_runs_pyramid_by_regions_is_kept_with_the_dataset_it_names() {
    let b = bench(FOCUS);
    let scan = scan(&b.store);
    let provides = "nodes = [\"fixture.makes\"]\nworkflows = [\"fixture.keeps\"]";
    let extensions = fixture_with(&b.scratch.0, "artifacts", provides, "[]");
    let keeps = extensions.workflow("fixture.keeps").unwrap().clone();
    let pyramid = |dataset: Json| {
        json!({ "acts": [{ "regions": {
            "name": "mosaic", "size": [300, 200], "channels": 1, "sample": "u8", "tiles": 256,
            "dataset": dataset,
        }}]})
    };
    let heard = Heard::default();
    let why = compute(&b, &keeps, &heard, pyramid(Json::Null)).unwrap_err();
    assert!(
        why.message()
            .contains("artifact \"mosaic\" must name the one it is kept with"),
        "{why}"
    );
    compute(&b, &keeps, &heard, pyramid(json!(scan))).unwrap();
    let [kept] = &b.store.artifacts(&scan).unwrap()[..] else {
        panic!("not one artifact")
    };
    assert_eq!(kept.about["levels"], json!([[300, 200], [150, 100]]));
}
