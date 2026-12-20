//! The instrument for workflows, on a small virtual instrument on the CPU: each call; a cancel
//! heard in the middle of one; the camera put back; what is refused; and the fixture's workflow
//! run on it.

use super::*;
use crate::scan::tests::{Bench, FOCUS, bench};
use crate::tests::{alone, shared};
use serde_json::{Value as Json, json};
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use tetera_core::{ErrorKind, Frame};
use tetera_ext::{Data, Extensions, Writer};
use tetera_hal::objective::ObjectiveMount;
use tetera_imaging::{MasterDark, MosaicLayout};
use tetera_sim::light::CHANNEL;
use tetera_store::calibration::Measurement;

#[allow(
    dead_code,
    reason = "these tests take what they need of tetera-ext's library builder"
)]
#[path = "../../../tetera-ext/src/tests/libraries.rs"]
mod libraries;

/// A recipe that bins a frame and measures it; ones that take the dark away or divide by the
/// flat; ones that a workflow's frame can't go through; and the stock recipes.
pub(crate) fn recipe(name: &str) -> Result<Recipe> {
    let json = match name {
        "view" => json!({
            "name": "view",
            "inputs": { "raw": { "kind": "raw" } },
            "nodes": [
                { "id": "small", "node": "tetera.bin", "params": { "factor": 2 },
                  "inputs": { "raw": "raw" } },
                { "id": "rgb", "node": "tetera.demosaic", "inputs": { "raw": "raw" } },
                { "id": "stats", "node": "tetera.statistics", "inputs": { "image": "rgb.image" } }
            ],
            "outputs": { "small": "small.raw", "stats": "stats.table" }
        }),
        "two images" => json!({
            "name": "two images",
            "inputs": { "raw": { "kind": "raw" } },
            "nodes": [
                { "id": "small", "node": "tetera.bin", "params": { "factor": 2 },
                  "inputs": { "raw": "raw" } },
                { "id": "rgb", "node": "tetera.demosaic", "inputs": { "raw": "raw" } }
            ],
            "outputs": { "small": "small.raw", "rgb": "rgb.image" }
        }),
        "less dark" => json!({
            "name": "less dark",
            "inputs": { "raw": { "kind": "raw" }, "dark": { "kind": "raw" } },
            "nodes": [ { "id": "less", "node": "tetera.dark",
                         "inputs": { "raw": "raw", "dark": "dark" } } ],
            "outputs": { "raw": "less.raw" }
        }),
        "even" => json!({
            "name": "even",
            "inputs": { "raw": { "kind": "raw" }, "flat": { "kind": "raw" } },
            "nodes": [ { "id": "even", "node": "tetera.flat",
                         "inputs": { "raw": "raw", "flat": "flat" } } ],
            "outputs": { "raw": "even.raw" }
        }),
        // Its `background` is neither the frame, nor a master the calibration has.
        "less background" => json!({
            "name": "less background",
            "inputs": { "raw": { "kind": "raw" }, "background": { "kind": "raw" } },
            "nodes": [ { "id": "less", "node": "tetera.dark",
                         "inputs": { "raw": "raw", "dark": "background" } } ],
            "outputs": { "raw": "less.raw" }
        }),
        "takes an image" => json!({
            "name": "takes an image",
            "inputs": { "image": { "kind": "image", "channels": 1, "sample": "u16" } },
            "nodes": [ { "id": "smooth", "node": "tetera.bilateral",
                         "params": { "sigma_spatial": 1.0, "sigma_range": 200 },
                         "inputs": { "image": "image" } } ],
            "outputs": { "smooth": "smooth.image" }
        }),
        _ => {
            return tetera_pipeline::recipe::stock()
                .into_iter()
                .find(|r| r.name == name)
                .ok_or_else(|| Error::not_found(format!("there is no recipe `{name}`")));
        }
    };
    Recipe::from_json(&json.to_string())
}

/// What a run is told, and whether it is cancelled.
#[derive(Default)]
pub(crate) struct Heard {
    pub(crate) cancel: AtomicBool,
    pub(crate) progress: Mutex<Vec<(f64, String)>>,
    pub(crate) made: Mutex<Vec<DatasetInfo>>,
    pub(crate) overdue: AtomicUsize,
    /// Cancels it once it has told so much progress.
    pub(crate) cancel_at: Option<usize>,
}

/// Drives `b` as a run would: `f`'s result, the driver ended.
fn drive<T>(b: &Bench, heard: &Heard, f: impl FnOnce(&mut Driver<'_>) -> T) -> T {
    drive_calibrated(b, heard, (None, None), f)
}

/// Drives `b` as [`drive`] does, `calibration` the sets and the one in use.
fn drive_calibrated<T>(
    b: &Bench,
    heard: &Heard,
    calibration: Calibration<'_>,
    f: impl FnOnce(&mut Driver<'_>) -> T,
) -> T {
    with_calibration(b, heard, calibration, |rig, control| {
        let mut driver = Driver::new(rig, control, json!({ "id": "test.drive" }));
        let given = f(&mut driver);
        driver.end().unwrap();
        given
    })
}

/// `f`, given `b`'s rig and `heard`'s control.
pub(crate) fn with<T>(
    b: &Bench,
    heard: &Heard,
    f: impl FnOnce(&WorkflowRig<'_>, &WorkflowControl<'_>) -> T,
) -> T {
    with_calibration(b, heard, (None, None), f)
}

/// The calibration sets, and the one in use.
pub(crate) type Calibration<'a> = (Option<&'a Calibrations>, Option<&'a CalibrationSet>);

/// `f`, given `b`'s rig, with `calibration`, and `heard`'s control.
pub(crate) fn with_calibration<T>(
    b: &Bench,
    heard: &Heard,
    (calibrations, calibration): Calibration<'_>,
    f: impl FnOnce(&WorkflowRig<'_>, &WorkflowControl<'_>) -> T,
) -> T {
    let (registry, compute) = (Registry::stock(), Compute::cpu_only().unwrap());
    let rig = WorkflowRig {
        camera: &b.camera,
        stage: b.stage.as_ref(),
        light: b.light.as_ref(),
        bus: &b.bus,
        store: &b.store,
        live: None,
        objective: b.mount.fitted(),
        sensor_pixel_um: 2.4,
        // As the server has it: the calibration's, if it measured it.
        pixel_size_um: calibration
            .and_then(|s| s.geometry.as_ref())
            .map(|g| g.pixel_um),
        instrument: json!({ "simulated": true }),
        recipes: &recipe,
        registry: &registry,
        compute: &compute,
        calibrations,
        calibration,
    };
    let control = WorkflowControl {
        cancelled: &|| {
            let told = || heard.progress.lock().unwrap().len();
            heard.cancel.load(Ordering::Relaxed) || heard.cancel_at.is_some_and(|n| told() >= n)
        },
        progress: &|done, message| {
            heard
                .progress
                .lock()
                .unwrap()
                .push((done, message.to_owned()));
        },
        made: &|info| heard.made.lock().unwrap().push(info.clone()),
        overdue: &|| {
            heard.overdue.fetch_add(1, Ordering::Relaxed);
        },
        grace: Duration::from_secs(10),
    };
    f(&rig, &control)
}

/// What `request` is answered, as JSON.
fn ask(driver: &mut Driver<'_>, request: Request) -> Result<Json> {
    driver.ask(request).map(|a| a.json)
}

fn snap(driver: &mut Driver<'_>, settle_ms: f64) -> Result<(calls::Snapped, Data)> {
    let how = calls::Snap {
        recipe: None,
        settle_ms: Some(settle_ms),
    };
    let answer = driver.ask(Request::Snap(how))?;
    let snapped = serde_json::from_value(answer.json).unwrap();
    Ok((snapped, answer.frame.unwrap()))
}

/// The mean of a raw frame's sites.
fn mean(frame: &Data) -> f64 {
    let Data::Raw { sites, .. } = frame else {
        panic!("not raw")
    };
    sites.iter().map(|s| f64::from(*s)).sum::<f64>() / sites.len() as f64
}

fn to(x: f64, y: f64, z: f64) -> Request {
    Request::Move {
        to: calls::Position { x, y, z },
    }
}

fn new_dataset(frames: u64) -> Request {
    Request::Dataset(calls::NewDataset::new("p", "d", frames))
}

/// Adds frame `frame` to the dataset, without a name.
fn add(frame: u64) -> Request {
    Request::Add { frame, name: None }
}

/// Adds frame `frame` to the dataset, named `name`.
fn add_named(frame: u64, name: &str) -> Request {
    let name = Some(name.to_owned());
    Request::Add { frame, name }
}

#[test]
fn its_state_is_the_instruments() {
    let b = bench(FOCUS);
    drive(&b, &Heard::default(), |d| {
        let state = ask(d, Request::State).unwrap();
        assert_eq!(
            state["position"],
            json!({ "x": 2000.0, "y": 2000.0, "z": FOCUS })
        );
        assert_eq!(
            state["objective"],
            json!({ "name": "20x", "magnification": 20.0, "numerical_aperture": 0.42 })
        );
        assert_eq!(
            state["lights"],
            json!([{
                "channel": CHANNEL, "on": true, "intensity": 1.0, "colour_temperature_k": 3200.0
            }])
        );
        let config = b.camera.config();
        assert_eq!(state["camera"]["gain"], config.gain);
        assert_eq!(state["camera"]["exposure_ms"], ms(config.exposure));
        // 192 × 128 pixels of 2.4 µm, at 20×, though the live view is binned.
        let field: [f64; 2] = serde_json::from_value(state["field"].clone()).unwrap();
        assert!((field[0] - 23.04).abs() < 1e-9 && (field[1] - 15.36).abs() < 1e-9);
        // The virtual stage's travel, 100 × 75 mm and 10 mm of focus (P3.04a).
        assert_eq!(
            state["travel"],
            json!({ "x": [0.0, 100_000.0], "y": [0.0, 75_000.0], "z": [0.0, 10_000.0] })
        );
        // The depth of field autofocus counts in (P3.05b).
        let d = depth_of_field(20.0, 0.42, 2.4);
        assert_eq!(state["depth_of_field_um"], json!(d));
    });
    b.mount.fit(None).unwrap();
    drive(&b, &Heard::default(), |d| {
        let state = ask(d, Request::State).unwrap();
        assert_eq!(state["objective"], json!(null));
        assert_eq!(state["depth_of_field_um"], json!(null));
        assert!((state["field"][0].as_f64().unwrap() - 460.8).abs() < 1e-9);
    });
}

#[test]
fn a_move_ends_where_it_was_asked() {
    let b = bench(FOCUS);
    drive(&b, &Heard::default(), |d| {
        let began = Instant::now();
        let moved = ask(d, to(2_050.0, 2_010.0, FOCUS + 2.5)).unwrap();
        assert_eq!(moved, json!({ "x": 2050.0, "y": 2010.0, "z": FOCUS + 2.5 }));
        assert_eq!(position(b.here()), serde_json::from_value(moved).unwrap());
        assert!(
            began.elapsed() < MOVE / 2,
            "it ends once the stage is still"
        );
        for beyond in [
            to(-1.0, 0.0, 0.0),
            to(f64::NAN, 0.0, 0.0),
            to(0.0, 0.0, 1e9),
        ] {
            let e = ask(d, beyond).unwrap_err();
            assert_eq!(e.kind(), ErrorKind::InvalidArgument);
        }
    });
}

#[test]
fn a_frame_is_the_whole_sensors_taken_once_the_stage_has_settled() {
    let _cpu = alone();
    let b = bench(FOCUS);
    let live = b.camera.config();
    drive(&b, &Heard::default(), |d| {
        ask(d, to(2_020.0, 2_000.0, FOCUS)).unwrap();
        let (_, since) = d.still.unwrap();
        let (first, frame) = snap(d, 200.0).unwrap();
        assert_eq!((first.frame, first.position.x), (1, 2_020.0));
        let Data::Raw {
            width,
            height,
            bits,
            ..
        } = frame
        else {
            panic!("not raw")
        };
        assert_eq!((width, height, bits), (192, 128, 12));
        let meta = &d.originals[&1].1;
        assert!(meta.exposure_start >= since.saturating_add(Duration::from_millis(200)));
        assert_eq!(meta.position, Some(b.here()));
        // The next is another, its stage as still as it was.
        let start = meta.exposure_start;
        let (second, _) = snap(d, 0.0).unwrap();
        assert_eq!(second.frame, 2);
        assert!(d.originals[&2].1.exposure_start > start);
        assert_eq!(d.originals[&1].0.layout().width, 192);
        // Freed.
        ask(d, Request::Release { frame: 1 }).unwrap();
        assert_eq!(d.originals.keys().copied().collect::<Vec<_>>(), [2]);
    });
    assert_eq!(b.camera.config(), live);
    assert!(!b.camera.is_streaming());
}

#[test]
fn a_settle_counts_from_when_the_stage_was_last_still() {
    let _cpu = alone();
    let b = bench(FOCUS);
    drive(&b, &Heard::default(), |d| {
        ask(d, to(2_020.0, 2_000.0, FOCUS)).unwrap();
        let (_, since) = d.still.unwrap();
        // Still for longer than the settle: the frame comes at once.
        let settle = Duration::from_secs(3);
        while b.stage.reading().unwrap().at < since.saturating_add(settle) {
            let n = snap(d, 0.0).unwrap().0.frame;
            ask(d, Request::Release { frame: n }).unwrap();
        }
        let now = b.stage.reading().unwrap().at;
        let n = snap(d, 3_000.0).unwrap().0.frame;
        let start = d.originals[&n].1.exposure_start;
        assert!(
            start < now.saturating_add(settle),
            "no settle is waited out twice"
        );
        // Moved by something else since: it settles again, at the new place.
        let away = StagePos::new(Um(2_030.0), Um(2_000.0), Um(FOCUS));
        b.stage.move_to(away, None).unwrap();
        let still = b.stage.wait(MOVE).unwrap().at;
        let (snapped, _) = snap(d, 500.0).unwrap();
        assert_eq!(snapped.position.x, 2_030.0);
        let start = d.originals[&snapped.frame].1.exposure_start;
        assert!(start >= still.saturating_add(Duration::from_millis(500)));
    });
}

#[test]
fn a_frame_is_waited_for_only_so_long() {
    let seconds = Duration::from_secs;
    assert_eq!(patience(seconds(3), seconds(4)), seconds(21));
    let b = bench(FOCUS);
    let heard = Heard::default();
    let e = drive(&b, &heard, |d| {
        std::thread::scope(|s| {
            let (ends, ended) = std::sync::mpsc::channel::<()>();
            // A wait that never ends is cancelled, and the test fails.
            s.spawn(|| {
                let ended = ended;
                if ended.recv_timeout(seconds(20)).is_err() {
                    heard.cancel.store(true, Ordering::Relaxed);
                }
            });
            let e = wait::frame(&b.bus, Timestamp::default(), wait::SLICE, &|| d.check());
            let _ = ends.send(());
            e.map(drop).unwrap_err()
        })
    });
    assert_eq!(e.kind(), ErrorKind::Timeout);
}

#[test]
fn a_live_view_of_a_part_of_the_sensor_doesnt_make_its_frames_smaller() {
    let b = bench(FOCUS);
    // Its live view is a region of its small mode, binned 2 × 2.
    let camera = crate::tests::fake();
    with(&b, &Heard::default(), |rig, control| {
        let rig = WorkflowRig {
            camera: &camera,
            live: None,
            instrument: json!(null),
            objective: None,
            ..*rig
        };
        let driver = Driver::new(&rig, control, json!(null));
        let config = driver.config(&calls::Camera::default()).unwrap();
        let live = camera.config();
        assert!(live.roi.is_some() && live.binning.x == 2);
        assert_eq!((config.mode, config.bit_depth, config.roi), (0, 12, None));
        assert_eq!(config.binning, Default::default());
    });
}

#[test]
fn many_frames_held_dont_stop_the_camera() {
    let _cpu = alone();
    let b = bench(FOCUS);
    drive(&b, &Heard::default(), |d| {
        for n in 1..=8 {
            assert_eq!(snap(d, 0.0).unwrap().0.frame, n);
        }
        assert_eq!(d.originals.len(), 8);
        snap(d, 0.0).unwrap();
    });
}

#[test]
fn a_frame_through_a_recipe_is_its_image_and_its_numbers() {
    let _cpu = alone();
    let b = bench(FOCUS);
    drive(&b, &Heard::default(), |d| {
        for n in 1..=2 {
            let answer = d
                .ask(Request::Snap(calls::Snap {
                    recipe: Some("view".into()),
                    settle_ms: Some(0.0),
                }))
                .unwrap();
            let Some(Data::Raw { width, height, .. }) = answer.frame else {
                panic!("not raw")
            };
            assert_eq!((width, height), (96, 64), "binned by the recipe");
            assert_eq!(answer.json["frame"], n);
            assert_eq!(answer.json["numbers"]["stats.pixels"], 192.0 * 128.0);
        }
        // The original is the camera's own.
        assert_eq!(d.originals[&2].0.layout().width, 192);
        assert_eq!(d.recipes.planned(), 1);
    });
}

/// A master dark of `level` everywhere, for frames of `meta`'s mode and binning and of
/// `layout`, taken at `exposure` and `gain`.
fn dark(
    meta: &FrameMeta,
    layout: &MosaicLayout,
    (exposure, gain): (Duration, f64),
    level: u16,
) -> (MasterDark, Json) {
    let sites = vec![level; (layout.width * layout.height) as usize];
    let dark = MasterDark {
        exposure,
        gain,
        mode: meta.mode,
        binning: meta.binning,
        mosaic: Mosaic::new(*layout, sites).unwrap(),
    };
    (dark, json!({}))
}

/// The calibration sets in `b`'s data root.
fn calibrations(b: &Bench) -> Calibrations {
    let root = b.scratch.0.join("data");
    Calibrations::open(&root, &root.join("tetera.db")).unwrap()
}

/// A snap through `recipe`, once the stage is still.
fn through(recipe: &str) -> Request {
    Request::Snap(calls::Snap {
        recipe: Some(recipe.into()),
        settle_ms: Some(0.0),
    })
}

/// Sets the camera's exposure.
fn exposure(d: &mut Driver<'_>, exposure: Duration) {
    let exposure_ms = Some(exposure.as_secs_f64() * 1e3);
    let camera = calls::Camera {
        exposure_ms,
        gain: None,
        binning: None,
    };
    ask(d, Request::Camera(camera)).unwrap();
}

#[test]
fn a_frame_through_a_recipe_takes_the_dark_at_its_exposure_and_gain() {
    let _cpu = alone();
    let b = bench(FOCUS);
    // A raw frame first: a snap's mode, binning, gain and exposure, and its size.
    let (meta, layout) = drive(&b, &Heard::default(), |d| {
        snap(d, 0.0).unwrap();
        let (mosaic, meta) = &d.originals[&1];
        (meta.clone(), *mosaic.layout())
    });
    let (at, gain) = (meta.exposure, meta.gain);
    let calibrations = calibrations(&b);
    let darks = vec![
        dark(&meta, &layout, (at, gain), 5),
        dark(&meta, &layout, (at * 2, gain), 12),
        // At another gain: never the one for these frames.
        dark(&meta, &layout, (at, gain * 2.0), 18),
    ];
    let set = calibrations
        .record("20x", Measurement::Darks(darks))
        .unwrap();
    drive_calibrated(
        &b,
        &Heard::default(),
        (Some(&calibrations), Some(&set)),
        |d| {
            for (at, level) in [(at, 5.0), (at * 2, 12.0)] {
                exposure(d, at);
                let (_, raw) = snap(d, 0.0).unwrap();
                let less = d.ask(through("less dark")).unwrap().frame.unwrap();
                let taken = mean(&raw) - mean(&less);
                assert!(
                    (taken - level).abs() < 1.0,
                    "{taken:.2} taken away at {at:?}: its dark is {level}"
                );
            }
            // No dark within 2 % of this exposure: said.
            exposure(d, at.mul_f64(1.5));
            let why = d.ask(through("less dark")).unwrap_err();
            assert!(
                why.message().starts_with("no master dark for mode"),
                "{why}"
            );
        },
    );
}

#[test]
fn a_recipe_whose_inputs_the_calibration_cant_fill_is_refused_before_the_camera_is_touched() {
    let b = bench(FOCUS);
    let calibrations = calibrations(&b);
    // A set with the geometry alone: no dark, no flat.
    let measured = Measurement::Geometry {
        pixel_um: 0.121,
        angle_deg: 0.0,
        camera_to_stage: [[0.121, 0.0], [0.0, 0.121]],
        checkerboard: None,
        report: json!({}),
    };
    let set = calibrations.record("20x", measured).unwrap();
    let cant = "recipe `less background` can't take a workflow's frame: such a recipe takes one \
        raw frame, and may take its `dark` and `flat`";
    let none = |what| format!("the recipe takes `{what}`, and the calibration in use has none");
    let with = (Some(&calibrations), Some(&set));
    for (calibration, recipe, said) in [
        (with, "less background", cant.to_owned()),
        (with, "less dark", none("dark")),
        (with, "even", none("flat")),
        ((Some(&calibrations), None), "raw-to-colour", none("dark")),
        ((None, None), "even", none("flat")),
    ] {
        drive_calibrated(&b, &Heard::default(), calibration, |d| {
            let why = d.ask(through(recipe)).unwrap_err();
            assert_eq!(why.kind(), ErrorKind::InvalidArgument, "{recipe}");
            assert!(why.message().contains(&said), "{recipe}: {why}");
            assert!(d.before.is_none() && !b.camera.is_streaming(), "{recipe}");
        });
    }
}

#[test]
fn its_state_has_the_geometry_the_calibration_measured_or_else_the_nominal() {
    let b = bench(FOCUS);
    let calibrations = calibrations(&b);
    // The camera turned 0.6° counterclockwise, as pixel_size gives it.
    let (pixel_um, angle_deg) = (0.121, 0.6_f64);
    let (sin, cos) = angle_deg.to_radians().sin_cos();
    let camera_to_stage = [
        [pixel_um * cos, -pixel_um * sin],
        [pixel_um * sin, pixel_um * cos],
    ];
    let measured = Measurement::Geometry {
        pixel_um,
        angle_deg,
        camera_to_stage,
        checkerboard: None,
        report: json!({}),
    };
    let set = calibrations.record("20x", measured).unwrap();
    let geometry = |calibration| {
        drive_calibrated(&b, &Heard::default(), calibration, |d| {
            let state = ask(d, Request::State).unwrap();
            serde_json::from_value::<calls::State>(state)
                .unwrap()
                .geometry
        })
    };
    let found = geometry((Some(&calibrations), Some(&set)));
    let expected = calls::Geometry {
        pixel_size_um: pixel_um,
        width: 192,
        height: 128,
        angle_deg,
        camera_to_stage,
        calibration: Some(set.version),
    };
    assert_eq!(found, expected);
    // A pixel right of the middle lies up the stage's y, as the angle turns it.
    let [[a, _], [c, _]] = found.camera_to_stage;
    assert!((c.atan2(a).to_degrees() - angle_deg).abs() < 1e-9);
    // Without the calibration: 2.4 µm through 20×, and square to the stage.
    let nominal = calls::Geometry {
        pixel_size_um: 0.12,
        angle_deg: 0.0,
        camera_to_stage: [[0.12, 0.0], [0.0, 0.12]],
        calibration: None,
        ..expected
    };
    assert_eq!(geometry((None, None)), nominal);
}

#[test]
fn a_frame_after_the_light_or_the_camera_is_set_shows_it() {
    let _cpu = alone();
    let b = bench(FOCUS);
    drive(&b, &Heard::default(), |d| {
        let lit = mean(&snap(d, 0.0).unwrap().1);
        let dark = calls::Light {
            channel: CHANNEL.into(),
            on: false,
            intensity: 0.0,
            colour_temperature_k: Some(3_200.0),
        };
        let set = ask(d, Request::Light(dark.clone())).unwrap();
        assert_eq!(set, serde_json::to_value(&dark).unwrap());
        let unlit = mean(&snap(d, 0.0).unwrap().1);
        assert!(unlit < lit / 2.0, "{unlit} unlit, {lit} lit");
        assert!(!b.light.state(CHANNEL).unwrap().on);

        // Before the first frame and after it, what is left out stays.
        let gain = b.camera.config().gain;
        let set = |d: &mut Driver<'_>, exposure_ms| {
            let camera = calls::Camera {
                exposure_ms,
                gain: None,
                binning: None,
            };
            ask(d, Request::Camera(camera)).unwrap()
        };
        assert_eq!(
            set(d, Some(3.0)),
            json!({ "exposure_ms": 3.0, "gain": gain })
        );
        assert_eq!(set(d, None), json!({ "exposure_ms": 3.0, "gain": gain }));
        snap(d, 0.0).unwrap();
        let taken = d.originals.keys().last().unwrap();
        assert_eq!(d.originals[taken].1.exposure, Duration::from_millis(3));
        let bad = calls::Camera {
            exposure_ms: Some(-1.0),
            gain: None,
            binning: None,
        };
        let e = ask(d, Request::Camera(bad)).unwrap_err();
        assert_eq!(e.kind(), ErrorKind::InvalidArgument);
        assert_eq!(
            ask(d, Request::State).unwrap()["camera"]["exposure_ms"],
            3.0
        );
        let louder = calls::Camera {
            exposure_ms: None,
            gain: Some(2.0),
            binning: None,
        };
        let set = ask(d, Request::Camera(louder)).unwrap();
        assert_eq!(set, json!({ "exposure_ms": 3.0, "gain": 2.0 }));
        snap(d, 0.0).unwrap();
        let taken = d.originals.keys().last().unwrap();
        assert_eq!(d.originals[taken].1.gain, 2.0);
    });
    // The exposure asked before the first frame is that frame's.
    drive(&b, &Heard::default(), |d| {
        let camera = calls::Camera {
            exposure_ms: Some(4.0),
            gain: None,
            binning: None,
        };
        ask(d, Request::Camera(camera)).unwrap();
        assert!(d.before.is_none(), "the camera isn't switched for it");
        snap(d, 0.0).unwrap();
        assert_eq!(d.originals[&1].1.exposure, Duration::from_millis(4));
    });
}

#[test]
fn autofocus_finds_the_focus_and_leaves_the_stage_there() {
    let _cpu = alone();
    let b = bench(FOCUS + 5.0);
    // As autofocus's own tests expose it: at 10 ms, the live view is too dark to focus.
    b.camera
        .configure(&CameraConfig {
            exposure: Duration::from_millis(30),
            ..b.camera.config()
        })
        .unwrap();
    let found = drive(&b, &Heard::default(), |d| {
        ask(d, Request::Autofocus(calls::FocusOptions::default())).unwrap()
    });
    let z = found["z"].as_f64().unwrap();
    assert!((z - FOCUS).abs() < 1.0, "{z}");
    assert!((b.here().z.um() - z).abs() < 0.5);
    b.mount.fit(None).unwrap();
    let e = drive(&b, &Heard::default(), |d| {
        ask(d, Request::Autofocus(calls::FocusOptions::default())).unwrap_err()
    });
    assert_eq!(e.kind(), ErrorKind::InvalidArgument, "no objective");
}

#[test]
fn autofocus_searches_about_a_z_over_a_range_by_a_step_with_a_measure() {
    let _cpu = alone();
    // Far from the focus, beyond a short search's reach from where the stage is.
    let b = bench(FOCUS + 12.0);
    b.camera
        .configure(&CameraConfig {
            exposure: Duration::from_millis(30),
            ..b.camera.config()
        })
        .unwrap();
    let options = calls::FocusOptions {
        around: Some(FOCUS + 1.0),
        range: Some(3.0),
        step: Some(0.5),
        measure: Some(calls::FocusMeasure::Brenner),
    };
    let found = drive(&b, &Heard::default(), |d| {
        ask(d, Request::Autofocus(options)).unwrap()
    });
    let z = found["z"].as_f64().unwrap();
    assert!((z - FOCUS).abs() < 1.0, "{found}");
    assert!((b.here().z.um() - z).abs() < 0.5);
    assert!(found["sharpness"].as_f64().unwrap() > 0.0, "{found}");
    // Out of range, refused before the stage moves.
    let before = b.here();
    for refused in [
        calls::FocusOptions {
            range: Some(0.0),
            ..options
        },
        calls::FocusOptions {
            range: Some(20.5),
            ..options
        },
        calls::FocusOptions {
            step: Some(0.05),
            ..options
        },
        calls::FocusOptions {
            step: Some(4.0),
            ..options
        },
        calls::FocusOptions {
            around: Some(f64::NAN),
            ..options
        },
        calls::FocusOptions {
            range: Some(f64::INFINITY),
            ..options
        },
    ] {
        let e = drive(&b, &Heard::default(), |d| {
            ask(d, Request::Autofocus(refused)).unwrap_err()
        });
        assert_eq!(e.kind(), ErrorKind::InvalidArgument, "{refused:?}: {e}");
        assert_eq!(b.here(), before, "{refused:?}");
    }
}

#[test]
fn the_stock_autofocus_is_the_one_without_options_and_each_option_changes_its_own() {
    assert_eq!(
        focus_request(calls::FocusOptions::default()).unwrap(),
        AutofocusRequest::default()
    );
    let short = focus_request(calls::FocusOptions {
        range: Some(2.0),
        step: Some(0.4),
        ..calls::FocusOptions::default()
    })
    .unwrap();
    let o = short.options;
    assert_eq!((o.range, o.coarse_step), (2.0, 0.4));
    assert!((o.fine_range - 0.8).abs() < 1e-12 && (o.fine_step - 0.2).abs() < 1e-12);
    // The fine sweep stays within the range.
    let wide = calls::FocusOptions {
        range: Some(1.0),
        step: Some(1.0),
        ..calls::FocusOptions::default()
    };
    assert_eq!(focus_request(wide).unwrap().options.fine_range, 1.0);
    // At the edges: a range of 20 and a step of 0.1 taken.
    let edges = calls::FocusOptions {
        range: Some(20.0),
        step: Some(0.1),
        ..calls::FocusOptions::default()
    };
    assert!(focus_request(edges).is_ok());
    for (named, measure) in [
        (calls::FocusMeasure::Brenner, FocusMeasure::Brenner),
        (
            calls::FocusMeasure::LaplacianVariance,
            FocusMeasure::LaplacianVariance,
        ),
        (
            calls::FocusMeasure::NormalisedVariance,
            FocusMeasure::NormalisedVariance,
        ),
        (calls::FocusMeasure::Tenengrad, FocusMeasure::Tenengrad),
    ] {
        let asked = calls::FocusOptions {
            measure: Some(named),
            ..calls::FocusOptions::default()
        };
        assert_eq!(focus_request(asked).unwrap().measure, measure);
    }
}

#[test]
fn a_dataset_has_the_cameras_frames_with_their_positions_names_and_the_plan() {
    let _cpu = alone();
    let b = bench(FOCUS);
    let heard = Heard::default();
    let plan = json!({ "places": ["A1", "A2"] });
    let (made, about) = drive(&b, &heard, |d| {
        let new = calls::NewDataset::new("p", "d", 3).plan(plan.clone());
        ask(d, Request::Dataset(new)).unwrap();
        assert_eq!(
            ask(d, new_dataset(3)).unwrap_err().kind(),
            ErrorKind::Busy,
            "one at a time"
        );
        for (n, x, name) in [(1, 2_000.0, Some("A1")), (2, 2_030.0, None)] {
            ask(d, to(x, 2_000.0, FOCUS)).unwrap();
            let (snapped, _) = snap(d, 20.0).unwrap();
            let frame = snapped.frame;
            let added = match name {
                Some(name) => ask(d, add_named(frame, name)),
                None => ask(d, add(frame)),
            };
            assert_eq!(added.unwrap(), json!(n));
        }
        assert_eq!(ask(d, add(9)).unwrap_err().message(), "there is no frame 9");
        // Names that can't be: refused, and nothing added.
        for name in [" ", &"x".repeat(calls::MAX_NAME + 1)] {
            let why = ask(d, add_named(1, name)).unwrap_err();
            assert_eq!(why.kind(), ErrorKind::InvalidArgument);
            assert!(
                why.message().contains("up to 64 characters, not blank"),
                "{why}"
            );
        }
        assert_eq!(ask(d, add_named(1, &"é".repeat(64))).unwrap(), json!(3));
        assert_eq!(
            ask(d, add(1)).unwrap_err().message(),
            "dataset d1 holds 3 frames".replace("d1", d.writer.as_ref().unwrap().id())
        );
        let made = ask(d, Request::Finish).unwrap();
        for after in [add(1), Request::Finish] {
            assert_eq!(ask(d, after).unwrap_err().message(), "no dataset is open");
        }
        assert_eq!(
            d.originals[&1].0.sites().len(),
            192 * 128,
            "still the workflow's"
        );
        // Read back by a workflow, with its names.
        let dataset = made["id"].as_str().unwrap().to_owned();
        let about = ask(d, Request::DatasetInfo { dataset }).unwrap();
        (made, about)
    });
    assert_eq!(made["frames"], 3);
    let names: Vec<&Json> = about["each"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| &p["name"])
        .collect();
    assert_eq!(names, [&json!("A1"), &Json::Null, &json!("é".repeat(64))]);
    // Its plan read back too (P3.05b).
    assert_eq!(about["plan"], plan);
    let info = heard.made.lock().unwrap()[0].clone();
    assert_eq!(made["id"], info.id);
    assert_eq!((info.kind.as_str(), info.frames), ("workflow", 3));
    let read = b.store.read(&info.id).unwrap();
    let metadata = read.metadata();
    let xs: Vec<f64> = metadata
        .frames
        .iter()
        .map(|f| f.position.unwrap().x.um())
        .collect();
    assert_eq!(xs, [2_000.0, 2_030.0, 2_000.0]);
    assert_eq!(
        metadata.names,
        [Some("A1".to_owned()), None, Some("é".repeat(64))]
    );
    let spec = &metadata.spec;
    assert_eq!((spec.width, spec.height), (192, 128));
    assert!((spec.pixel_size_um - 0.12).abs() < 1e-9);
    assert_eq!(spec.instrument["workflow"]["id"], "test.drive");
    assert_eq!(spec.instrument["instrument"]["simulated"], true);
    assert_eq!(spec.instrument["plan"], plan);
    let Samples::U16(sites) = read.read(1).unwrap() else {
        panic!("not 16 bits")
    };
    assert_eq!(sites.len(), 192 * 128);
}

/// The dataset `d` is writing broken: its array's folder made a file, so that no frame can be
/// written to it.
fn broken(b: &Bench, d: &Driver<'_>) {
    let id = d.writer.as_ref().unwrap().id();
    let folder = found(&b.scratch.0.join("data"), id).expect("the dataset's folder");
    let array = folder.join(tetera_store::dataset::IMAGE).join("0");
    std::fs::remove_dir_all(&array).unwrap();
    std::fs::write(&array, "not a folder").unwrap();
}

/// The folder named `name` within `dir`, at any depth.
fn found(dir: &Path, name: &str) -> Option<std::path::PathBuf> {
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if entry.file_name() == name {
                return Some(path);
            }
            if let Some(it) = found(&path, name) {
                return Some(it);
            }
        }
    }
    None
}

/// Waits until the dataset `d` is writing has stopped, a write having failed.
fn stopped(d: &Driver<'_>) {
    let until = Instant::now() + Duration::from_secs(20);
    while !d.writer.as_ref().unwrap().stopped() {
        assert!(Instant::now() < until, "the writing never stopped");
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn a_frame_that_cant_be_written_is_said_at_the_next_add_or_the_finish_and_leaves_no_dataset() {
    let _cpu = alone();
    let b = bench(FOCUS);
    let heard = Heard::default();
    drive(&b, &heard, |d| {
        ask(d, new_dataset(3)).unwrap();
        broken(&b, d);
        let frame = snap(d, 0.0).unwrap().0.frame;
        assert_eq!(ask(d, add(frame)).unwrap(), json!(1), "queued");
        stopped(d);
        let why = ask(d, add(frame)).unwrap_err();
        assert_eq!(why.kind(), ErrorKind::Internal);
        assert!(why.message().starts_with("frame 0 of dataset "), "{why}");
        assert!(why.message().contains(" wasn't written: "), "{why}");
        for after in [add(frame), Request::Finish] {
            assert_eq!(ask(d, after).unwrap_err().message(), "no dataset is open");
        }
        // At the finish, when no add came after it.
        ask(d, new_dataset(3)).unwrap();
        broken(&b, d);
        ask(d, add(frame)).unwrap();
        let why = ask(d, Request::Finish).unwrap_err();
        assert!(why.message().contains(" wasn't written: "), "{why}");
    });
    // And at the run's end, when it wasn't finished: the run's error.
    let why = with(&b, &heard, |rig, control| {
        let mut d = Driver::new(rig, control, json!({ "id": "test.drive" }));
        ask(&mut d, new_dataset(3)).unwrap();
        broken(&b, &d);
        let frame = snap(&mut d, 0.0).unwrap().0.frame;
        ask(&mut d, add(frame)).unwrap();
        d.end().unwrap_err()
    });
    assert!(why.message().contains(" wasn't written: "), "{why}");
    assert!(heard.made.lock().unwrap().is_empty());
    assert_eq!(b.store.datasets("p").unwrap(), [], "each cleared");
}

#[test]
fn a_dataset_left_open_is_finished_with_its_frames_or_cleared() {
    let _cpu = alone();
    let b = bench(FOCUS);
    let heard = Heard::default();
    drive(&b, &heard, |d| {
        ask(d, new_dataset(3)).unwrap();
        let frame = snap(d, 0.0).unwrap().0.frame;
        ask(d, add(frame)).unwrap();
    });
    let made = heard.made.lock().unwrap().clone();
    assert_eq!((made.len(), made[0].frames), (1, 1));
    assert_eq!(b.store.read(&made[0].id).unwrap().frames(), 1);
    drive(&b, &heard, |d| ask(d, new_dataset(3)).unwrap());
    assert_eq!(b.store.datasets("p").unwrap().len(), 1, "the empty one");
}

/// Asks for `request`, cancelled once `when` says so: how long after that it was answered. The
/// camera put back after it isn't counted: the virtual one finishes the frame it renders, which
/// takes a busy CPU a second.
fn cancelled_in(b: &Bench, request: Request, when: impl Fn() -> bool + Sync) -> (Duration, Error) {
    let heard = Heard::default();
    let told = Mutex::new(None);
    let (answered, e) = drive(b, &heard, |d| {
        std::thread::scope(|s| {
            s.spawn(|| {
                let until = Instant::now() + Duration::from_secs(20);
                while !when() && Instant::now() < until {
                    std::thread::sleep(Duration::from_millis(1));
                }
                *told.lock().unwrap() = Some(Instant::now());
                heard.cancel.store(true, Ordering::Relaxed);
            });
            let e = ask(d, request).unwrap_err();
            (Instant::now(), e)
        })
    });
    let told = told.into_inner().unwrap().unwrap();
    (answered.saturating_duration_since(told), e)
}

#[test]
fn a_cancel_stops_a_move_within_a_second() {
    let _cpu = shared();
    let b = bench(FOCUS);
    let far = 90_000.0;
    let moving = || b.here().x.um() > 2_100.0;
    let (after, e) = cancelled_in(&b, to(far, 2_000.0, FOCUS), moving);
    assert_eq!(e.kind(), ErrorKind::Cancelled);
    assert!(after < Duration::from_secs(1), "{after:?}");
    let reading = b.stage.reading().unwrap();
    assert!(reading.state.is_still(), "{reading:?}");
    assert!(reading.position.x.um() < far, "{reading:?}");
}

#[test]
fn a_cancel_stops_a_snap_and_an_autofocus_within_a_second() {
    let _cpu = alone();
    let b = bench(FOCUS + 5.0);
    let live = b.camera.config();
    let settling = calls::Snap {
        recipe: None,
        settle_ms: Some(50_000.0),
    };
    let streaming = || b.bus.published() > 1;
    let (after, e) = cancelled_in(&b, Request::Snap(settling), streaming);
    assert_eq!(e.kind(), ErrorKind::Cancelled);
    assert!(after < Duration::from_secs(1), "{after:?}");
    assert_eq!(b.camera.config(), live);
    // Streaming already, so that autofocus doesn't stop the camera itself.
    b.camera.start(b.bus.clone()).unwrap();
    let before = b.here().z;
    let focusing = || b.here().z != before;
    let (after, e) = cancelled_in(
        &b,
        Request::Autofocus(calls::FocusOptions::default()),
        focusing,
    );
    assert_eq!(e.kind(), ErrorKind::Cancelled);
    assert!(after < Duration::from_secs(1), "{after:?}");
    assert!(b.camera.is_streaming());
    b.camera.stop().unwrap();
}

/// Where frames are lost.
struct Nowhere;

impl FrameSink for Nowhere {
    fn deliver(&self, _: Frame) {}
}

#[test]
fn a_cancel_stops_an_autofocus_that_waits_for_a_frame() {
    let _cpu = alone();
    let b = bench(FOCUS + 5.0);
    let heard = Heard::default();
    let before = b.here().z;
    with(&b, &heard, |rig, control| {
        // No frame comes: it waits for ten seconds, then fails for want of one.
        let rig = WorkflowRig {
            live: Some(Arc::new(Nowhere)),
            instrument: json!(null),
            objective: rig.objective.clone(),
            ..*rig
        };
        let mut driver = Driver::new(&rig, control, json!(null));
        let e = std::thread::scope(|s| {
            s.spawn(|| {
                let until = Instant::now() + Duration::from_secs(20);
                let waiting = || b.here().z != before && b.stage.wait(wait::SLICE).is_ok();
                while !waiting() && Instant::now() < until {
                    std::thread::sleep(Duration::from_millis(1));
                }
                heard.cancel.store(true, Ordering::Relaxed);
            });
            ask(
                &mut driver,
                Request::Autofocus(calls::FocusOptions::default()),
            )
            .unwrap_err()
        });
        assert_eq!(e.kind(), ErrorKind::Cancelled, "{e}");
        driver.end().unwrap();
    });
}

#[test]
fn cancelled_no_call_is_answered_but_a_frame_is_freed() {
    let _cpu = alone();
    let b = bench(FOCUS);
    let heard = Heard::default();
    drive(&b, &heard, |d| {
        snap(d, 0.0).unwrap();
        heard.cancel.store(true, Ordering::Relaxed);
        for request in [
            Request::State,
            to(2_010.0, 2_000.0, FOCUS),
            Request::Autofocus(calls::FocusOptions::default()),
            Request::Snap(calls::Snap::default()),
            new_dataset(1),
        ] {
            let e = ask(d, request).unwrap_err();
            assert_eq!(e.kind(), ErrorKind::Cancelled);
        }
        ask(d, Request::Release { frame: 1 }).unwrap();
        assert!(d.originals.is_empty());
    });
    assert_eq!(b.here().x.um(), 2_000.0);
}

#[test]
fn what_it_cant_do_is_refused_and_the_camera_isnt_touched() {
    let b = bench(FOCUS);
    let heard = Heard::default();
    drive(&b, &heard, |d| {
        let through = |name: &str| {
            Request::Snap(calls::Snap {
                recipe: Some(name.into()),
                settle_ms: None,
            })
        };
        let settling = |settle_ms| {
            Request::Snap(calls::Snap {
                recipe: None,
                settle_ms: Some(settle_ms),
            })
        };
        let cant = "can't take a workflow's frame: such a recipe takes one raw frame";
        for (request, said) in [
            (through("none"), "there is no recipe `none`"),
            (through("two images"), cant),
            (through("takes an image"), cant),
            (settling(-1.0), "a settle of -1 ms: it is from 0 to 60000"),
            (settling(f64::NAN), "a settle of NaN ms"),
            (settling(60_001.0), "a settle of 60001 ms"),
            (add(1), "there is no frame 1"),
            (Request::Finish, "no dataset is open"),
            (
                Request::Progress {
                    done: f64::NAN,
                    message: String::new(),
                },
                "a progress of NaN",
            ),
            (
                Request::Light(calls::Light {
                    channel: "blue".into(),
                    ..calls::Light::default()
                }),
                "the light has no channel named \"blue\"",
            ),
        ] {
            let e = ask(d, request).unwrap_err();
            assert!(e.message().contains(said), "{}: {said}", e.message());
        }
        assert!(d.before.is_none() && !b.camera.is_streaming());
        for (done, message) in [(0.25, "a quarter"), (7.0, "past the end")] {
            let message = message.to_owned();
            ask(d, Request::Progress { done, message }).unwrap();
        }
    });
    assert_eq!(
        *heard.progress.lock().unwrap(),
        [(0.25, "a quarter".into()), (1.0, "past the end".into())]
    );
}

#[test]
fn a_stage_moved_by_something_else_during_a_frame_fails_it() {
    let _cpu = alone();
    let b = bench(FOCUS);
    let moved = AtomicBool::new(false);
    // The first look for a cancel once the camera streams is in the wait for the frame.
    let moving = || {
        if b.camera.is_streaming() && !moved.swap(true, Ordering::Relaxed) {
            let here = b.here();
            let away = StagePos::new(here.x + Um(5.0), here.y, here.z);
            b.stage.move_to(away, None).unwrap();
            b.stage.wait(MOVE).unwrap();
        }
        false
    };
    let why = with(&b, &Heard::default(), |rig, control| {
        let control = WorkflowControl {
            cancelled: &moving,
            ..*control
        };
        let mut driver = Driver::new(rig, &control, json!(null));
        let why = snap(&mut driver, 0.0).map(drop).unwrap_err();
        driver.end().unwrap();
        why
    });
    assert_eq!(why.kind(), ErrorKind::Hardware);
    assert!(
        why.message().starts_with("the stage moved from"),
        "{}",
        why.message()
    );
}

/// Fixture `name`, `ext-fixture-<name>`, loaded from `scratch`, as the manifest's `provides` says.
pub(crate) fn fixture(scratch: &Path, name: &str, provides: &str) -> Extensions {
    fixture_with(scratch, name, provides, r#"["instrument"]"#)
}

/// The same, with `permissions`.
pub(crate) fn fixture_with(
    scratch: &Path,
    name: &str,
    provides: &str,
    permissions: &str,
) -> Extensions {
    let root = scratch.join("extensions");
    let mut writer = Writer::new();
    let file = format!("lib/libext_fixture_{name}.so");
    let manifest = format!(
        r#"id = "org.example.{name}"
name = "Fixture"
publisher = "Example"
version = "0.1.0"
license = "MIT"
description = "Does as its parameters say."
extension-api = "^1"
kind = "rust"
permissions = {permissions}

[provides]
{provides}

[rust]
library = "{file}"
"#
    );
    let library = libraries::library(&format!("ext-fixture-{name}"));
    writer
        .file("manifest.toml", manifest.as_bytes())
        .unwrap()
        .file(&file, &std::fs::read(library).unwrap())
        .unwrap();
    let package = std::io::Cursor::new(writer.finish().unwrap());
    Extensions::open(&root).unwrap().install(package).unwrap();
    let mut extensions = Extensions::open(&root).unwrap();
    extensions.load();
    extensions.register_workflows();
    extensions
}

fn run(b: &Bench, heard: &Heard, params: Json) -> Result<WorkflowResult> {
    let extensions = fixture(&b.scratch.0, "workflow", "workflows = [\"fixture.does\"]");
    let workflow = extensions.workflow("fixture.does").unwrap().clone();
    with(b, heard, |rig, control| {
        run_workflow(rig, &workflow, &params, control)
    })
}

#[test]
fn an_extensions_workflow_drives_it_through_every_call() {
    let _cpu = alone();
    let b = bench(FOCUS);
    b.camera.start(b.bus.clone()).unwrap();
    let live = b.camera.config();
    let heard = Heard::default();
    let done = run(&b, &heard, json!({ "does": "tour", "x": 2_020.0 })).unwrap();
    let result = &done.result;
    assert_eq!(result["moved"]["x"], 2_020.0);
    assert_eq!(result["light"]["intensity"], 0.5);
    assert_eq!(result["camera"]["exposure_ms"], 4.0);
    assert_eq!(result["refused"], "there is no recipe `missing`");
    assert_eq!(result["at"]["x"], 2_020.0);
    assert!(result["sums"][0].as_u64().unwrap() > 0);
    assert_eq!(result["numbers"]["stats.pixels"], 192.0 * 128.0);
    assert_eq!(result["added"], 1);
    assert_eq!(done.datasets.len(), 1);
    assert_eq!(result["made"]["id"], done.datasets[0].id);
    assert!(done.seconds > 0.0);
    let read = b.store.read(&done.datasets[0].id).unwrap();
    assert_eq!(
        read.metadata().spec.instrument["workflow"],
        json!({
            "id": "fixture.does", "extension": "org.example.workflow", "version": "0.1.0",
            "parameters": { "does": "tour", "x": 2_020.0 },
        })
    );
    assert_eq!(read.metadata().spec.instrument["camera"]["exposure"], 4.0);
    // As it was: the binned mode, streaming.
    assert_eq!(b.camera.config(), live);
    assert!(b.camera.is_streaming());
    assert_eq!(heard.progress.lock().unwrap().len(), 1);
    b.camera.stop().unwrap();
}

/// Bins the camera `factor` times each way, or `None` to leave it.
fn bin(d: &mut Driver<'_>, factor: Option<u32>) -> Result<Json> {
    let camera = calls::Camera {
        binning: factor,
        ..calls::Camera::default()
    };
    ask(d, Request::Camera(camera))
}

#[test]
fn a_run_bins_the_camera_as_asked_and_says_what_its_frames_are() {
    let _cpu = alone();
    let b = bench(FOCUS);
    let live = b.camera.config();
    drive(&b, &Heard::default(), |d| {
        let whole = ask(d, Request::State).unwrap();
        // Unbinned, the answer has no binning, as a host's before P3.09a.
        assert!(whole["camera"].get("binning").is_none(), "{whole}");
        let pixel = whole["geometry"]["pixel_size_um"].as_f64().unwrap();
        assert_eq!(whole["geometry"]["width"], 192);
        // The bench's sensor is 192 × 128: binned 2, 96 × 64; 3, 64 × 42, rounded down.
        for (factor, mode, [width, height]) in [(2, 1, [96, 64]), (3, 2, [64, 42])] {
            let set = bin(d, Some(factor)).unwrap();
            assert_eq!(set["binning"], factor, "{set}");
            let state = ask(d, Request::State).unwrap();
            assert_eq!(state["camera"]["binning"], factor);
            let geometry = &state["geometry"];
            assert_eq!([&geometry["width"], &geometry["height"]], [width, height]);
            let binned = geometry["pixel_size_um"].as_f64().unwrap();
            assert!((binned - pixel * 192.0 / f64::from(width)).abs() < 1e-12);
            assert_eq!(state["field"][0], whole["field"][0], "the same field");
            assert_eq!(state["depth_of_field_um"], whole["depth_of_field_um"]);
            snap(d, 0.0).unwrap();
            let taken = d.originals.keys().last().unwrap();
            let (mosaic, meta) = &d.originals[taken];
            assert_eq!(meta.mode, mode);
            let layout = mosaic.layout();
            assert_eq!([layout.width, layout.height], [width, height]);
            assert_eq!(layout.significant_bits, 12);
        }
        // What is left out stays: the exposure asked keeps the binning.
        let camera = calls::Camera {
            exposure_ms: Some(5.0),
            ..calls::Camera::default()
        };
        assert_eq!(ask(d, Request::Camera(camera)).unwrap()["binning"], 3);
        // Back to the whole sensor: the binning left out again.
        let set = bin(d, Some(1)).unwrap();
        assert!(set.get("binning").is_none(), "{set}");
        snap(d, 0.0).unwrap();
        let taken = d.originals.keys().last().unwrap();
        assert_eq!(d.originals[taken].1.mode, 0);
        // A binning the camera has no mode for is refused, and nothing changes.
        for factor in [0, 4] {
            let e = bin(d, Some(factor)).unwrap_err();
            assert_eq!(e.kind(), ErrorKind::InvalidArgument);
            let said = format!("no mode binned {factor} × {factor}: its binnings are 1, 2, 3");
            assert!(e.message().contains(&said), "{e}");
        }
        assert!(
            ask(d, Request::State).unwrap()["camera"]
                .get("binning")
                .is_none()
        );
        // Left binned 3 × 3 at the end, a mode the live view's isn't: the camera is put back
        // all the same, its mode with the rest.
        bin(d, Some(3)).unwrap();
    });
    assert_eq!(b.camera.config(), live, "put back");
}

#[test]
fn a_mode_is_a_binning_only_when_both_its_sides_are_the_whole_sensors_divided() {
    let _cpu = alone();
    let b = bench(FOCUS);
    let mut capabilities = b.camera.capabilities();
    let whole = capabilities.modes[0].clone();
    assert_eq!([whole.width, whole.height], [192, 128]);
    let mode = |id, width, height| CameraMode {
        id,
        name: format!("{width} × {height}"),
        width,
        height,
        ..whole.clone()
    };
    // A crop as wide as a binning's but not as high, listed first; and one wider than the
    // sensor, no binning at all.
    capabilities.modes = vec![
        mode(0, 192, 128),
        mode(5, 96, 40),
        mode(6, 96, 64),
        mode(7, 400, 300),
    ];
    assert_eq!(binned_mode(&capabilities, 2).unwrap(), 6);
    assert_eq!(binned_mode(&capabilities, 1).unwrap(), 0);
    let e = binned_mode(&capabilities, 3).unwrap_err();
    assert!(e.message().contains("its binnings are 1, 2"), "{e}");
    capabilities.modes.clear();
    let e = binned_mode(&capabilities, 1).unwrap_err();
    assert!(e.message().contains("no modes"), "{e}");
}

#[test]
fn a_datasets_frames_are_one_size_and_its_pixel_theirs() {
    let _cpu = alone();
    let b = bench(FOCUS);
    let ids = drive(&b, &Heard::default(), |d| {
        bin(d, Some(2)).unwrap();
        let state = ask(d, Request::State).unwrap();
        let pixel = state["geometry"]["pixel_size_um"].as_f64().unwrap();
        ask(d, new_dataset(1)).unwrap();
        // The same binning again is no change; another is refused while it is open.
        bin(d, Some(2)).unwrap();
        let e = bin(d, Some(3)).unwrap_err();
        assert_eq!(e.kind(), ErrorKind::Busy);
        assert!(e.message().contains("its frames all one size"), "{e}");
        assert_eq!(ask(d, Request::State).unwrap()["camera"]["binning"], 2);
        let (snapped, _) = snap(d, 0.0).unwrap();
        ask(d, add(snapped.frame)).unwrap();
        let made = ask(d, Request::Finish).unwrap();
        // Once it is finished, the camera may be binned again.
        bin(d, Some(3)).unwrap();
        (made["id"].as_str().unwrap().to_owned(), pixel)
    });
    let (id, pixel) = ids;
    let read = b.store.read(&id).unwrap();
    let spec = &read.metadata().spec;
    assert_eq!([spec.width, spec.height], [96, 64]);
    assert!(
        (spec.pixel_size_um - pixel).abs() < 1e-12,
        "{}",
        spec.pixel_size_um
    );
}

#[test]
fn after_a_run_that_fails_or_is_cancelled_the_camera_is_as_it_was() {
    let _cpu = alone();
    let b = bench(FOCUS);
    b.camera.start(b.bus.clone()).unwrap();
    let live = b.camera.config();
    // Nine frames kept: the ninth is refused, so the run fails with the camera switched.
    let heard = Heard::default();
    let params = json!({ "does": "frames", "count": 9, "kept": 9 });
    let e = run(&b, &heard, params).unwrap_err();
    assert!(e.message().contains("frames are lent already"), "{e}");
    assert_eq!(b.camera.config(), live);
    assert!(b.camera.is_streaming());
    // The same, binned 3 × 3 (P3.09a): the camera back in the live view's mode and bits.
    let heard = Heard::default();
    let params = json!({ "does": "frames", "count": 9, "kept": 9, "binning": 3 });
    let e = run(&b, &heard, params).unwrap_err();
    assert!(e.message().contains("frames are lent already"), "{e}");
    assert_eq!(b.camera.config(), live);
    assert!(b.camera.is_streaming());
    // Cancelled while it moves.
    let heard = Heard::default();
    std::thread::scope(|s| {
        s.spawn(|| {
            let until = Instant::now() + Duration::from_secs(20);
            while b.here().x.um() > 1_900.0 && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(1));
            }
            heard.cancel.store(true, Ordering::Relaxed);
        });
        let e = run(&b, &heard, json!({ "does": "moves" })).unwrap_err();
        assert_eq!(e.kind(), ErrorKind::Cancelled);
    });
    assert!(b.stage.reading().unwrap().state.is_still());
    assert_eq!(heard.overdue.load(Ordering::Relaxed), 0);
    assert_eq!(b.camera.config(), live);
    assert!(b.camera.is_streaming());
    b.camera.stop().unwrap();
}

/// A table named `name`, for the artifacts' fixture to make.
fn table(name: &str) -> Json {
    json!({ "make": { "artifact": { "name": name, "contents": {
        "kind": "table", "columns": [{ "name": "n", "type": "integer" }], "rows": [[1]],
    }}}})
}

/// Runs the artifacts' fixture: what each of its `acts` says.
fn acts(b: &Bench, heard: &Heard, acts: Json) -> Result<WorkflowResult> {
    let provides = "nodes = [\"fixture.makes\"]\nworkflows = [\"fixture.keeps\"]";
    let extensions = fixture(&b.scratch.0, "artifacts", provides);
    let workflow = extensions.workflow("fixture.keeps").unwrap().clone();
    with(b, heard, |rig, control| {
        run_workflow(rig, &workflow, &json!({ "acts": acts }), control)
    })
}

#[test]
fn a_workflows_artifacts_are_kept_with_the_dataset_it_makes_or_the_last_it_made() {
    let _cpu = alone();
    let b = bench(FOCUS);
    b.camera.start(b.bus.clone()).unwrap();
    let heard = Heard::default();
    let done = acts(
        &b,
        &heard,
        json!([
            { "dataset": "first" }, table("while it is open"), "frame", "finish",
            table("after it"),
            { "dataset": "second" }, table("while the second is open"), "frame", "finish",
            table("after the second"),
        ]),
    )
    .unwrap();
    let [first, second] = &done.datasets[..] else {
        panic!("{:?}", done.datasets)
    };
    let kept = |id: &str| b.store.artifacts(id).unwrap();
    let names = |id: &str| -> Vec<String> { kept(id).into_iter().map(|a| a.name).collect() };
    assert_eq!(names(&first.id), ["while it is open", "after it"]);
    assert_eq!(
        names(&second.id),
        ["while the second is open", "after the second"]
    );
    // Its ids are those the workflow was given, and what made each is known.
    let ids: Vec<String> = [first, second]
        .iter()
        .flat_map(|d| kept(&d.id))
        .map(|a| a.id)
        .collect();
    assert_eq!(done.result, json!(ids));
    let one = &kept(&first.id)[0];
    assert_eq!(
        one.maker.extension.as_deref(),
        Some("org.example.artifacts")
    );
    assert_eq!(one.maker.id, "fixture.keeps");
    assert_eq!((one.frame, one.key.as_deref()), (None, None));
    b.camera.stop().unwrap();
}

#[test]
fn a_workflows_artifact_without_a_dataset_is_refused_and_one_dropped_takes_its_own_with_it() {
    let _cpu = alone();
    let b = bench(FOCUS);
    b.camera.start(b.bus.clone()).unwrap();
    let heard = Heard::default();
    let why = acts(&b, &heard, json!([table("early")])).unwrap_err();
    assert!(
        why.message()
            .contains("the run has made no dataset to keep artifact \"early\" with"),
        "{why}"
    );
    // A dataset left without a frame is cleared, and its artifact with it.
    let why = acts(
        &b,
        &heard,
        json!([{ "dataset": "empty" }, table("a"), "fail"]),
    )
    .unwrap_err();
    assert!(why.message().contains("it is meant to fail"), "{why}");
    assert_eq!(b.store.datasets("p").unwrap(), []);
    // One that has a frame is kept by a run that fails, and so is its artifact.
    let left = json!([{ "dataset": "kept" }, "frame", table("a"), "fail"]);
    acts(&b, &heard, left).unwrap_err();
    let [kept] = &b.store.datasets("p").unwrap()[..] else {
        panic!("not one dataset")
    };
    assert_eq!(b.store.artifacts(&kept.id).unwrap().len(), 1);
    b.camera.stop().unwrap();
}

/// A colour pyramid of `size`, which the artifacts' fixture writes by regions, in tiles of 256.
fn mosaic(size: [u32; 2]) -> Json {
    json!({ "regions": {
        "name": "mosaic", "size": size, "channels": 3, "sample": "u8", "tiles": 256,
    }})
}

/// What is in each folder named `artifacts` under `dir`.
fn artifacts_left(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut left = Vec::new();
    for path in std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()) {
        if path.file_name() == Some("artifacts".as_ref()) {
            left.extend(
                std::fs::read_dir(&path)
                    .unwrap()
                    .flatten()
                    .map(|e| e.path()),
            );
        } else if path.is_dir() {
            left.extend(artifacts_left(&path));
        }
    }
    left
}

#[test]
fn a_workflows_pyramid_by_regions_is_kept_with_its_dataset_its_levels_made() {
    let _cpu = alone();
    let b = bench(FOCUS);
    b.camera.start(b.bus.clone()).unwrap();
    let heard = Heard::default();
    let made = json!([{ "dataset": "scan" }, "frame", "finish", mosaic([700, 300])]);
    let done = acts(&b, &heard, made).unwrap();
    let [scan] = &done.datasets[..] else {
        panic!("{:?}", done.datasets)
    };
    let [kept] = &b.store.artifacts(&scan.id).unwrap()[..] else {
        panic!("not one artifact")
    };
    assert_eq!(done.result, json!([kept.id]));
    assert_eq!(
        (kept.name.as_str(), kept.maker.id.as_str()),
        ("mosaic", "fixture.keeps")
    );
    assert_eq!(
        kept.about["levels"],
        json!([[700, 300], [350, 150], [175, 75]])
    );
    let told = heard.progress.lock().unwrap().clone();
    assert_eq!(told.last(), Some(&(1.0, "tile 6 of 6".to_owned())));
    b.camera.stop().unwrap();
}

#[test]
fn a_pyramid_by_regions_cancelled_half_way_leaves_nothing() {
    let _cpu = alone();
    let b = bench(FOCUS);
    b.camera.start(b.bus.clone()).unwrap();
    let heard = Heard {
        cancel_at: Some(3),
        ..Heard::default()
    };
    let made = json!([{ "dataset": "scan" }, "frame", "finish", mosaic([2_048, 1_024])]);
    let why = acts(&b, &heard, made).unwrap_err();
    assert_eq!(why.kind(), ErrorKind::Cancelled, "{why}");
    assert_eq!(heard.progress.lock().unwrap().len(), 3);
    let [scan] = &b.store.datasets("p").unwrap()[..] else {
        panic!("not one dataset")
    };
    assert_eq!(b.store.artifacts(&scan.id).unwrap(), []);
    assert_eq!(
        artifacts_left(&b.scratch.0),
        Vec::<std::path::PathBuf>::new()
    );
    b.camera.stop().unwrap();
}
