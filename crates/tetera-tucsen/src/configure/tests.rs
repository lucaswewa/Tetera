use super::*;
use crate::driver::Tucsen;
use crate::session::{Recorder, Replay};
use crate::settings::AT_OPEN;
use crate::testing::Made;
use std::sync::Arc;
use tetera_core::ErrorKind;

/// The configuration `cameras`'s Try it gives: mode 2 at 8 bits, 5 ms, a gain of 10, and the
/// top left quarter.
fn try_it(camera: &Tucsen) -> CameraConfig {
    CameraConfig {
        mode: 2,
        bit_depth: 8,
        roi: Some(Rect::new(0, 0, 912, 608)),
        exposure: Duration::from_millis(5),
        gain: 10.0,
        ..camera.config()
    }
}

/// A made-up camera, opened.
fn opened(made: Made) -> (Arc<Made>, Tucsen) {
    let made = Arc::new(made);
    let camera = Tucsen::open(made.clone(), 0).unwrap();
    (made, camera)
}

/// The exposure on `made`, in ms.
fn exposure(made: &Made) -> f64 {
    made.value(EXPOSURE).unwrap()
}

#[test]
fn the_open_leaves_its_configuration_said() {
    let (made, camera) = opened(Made::left());
    let config = camera.config();
    assert_eq!((config.mode, config.bit_depth), (0, 16));
    assert_eq!(config.roi, None);
    assert_eq!(config.binning, Binning::NONE);
    assert_eq!(config.trigger, Trigger::FreeRun);
    assert_eq!(config.gain, 30.0, "the gain's default");
    // The exposure's default, 830 rows of mode 0 at 16 bits, to the nanosecond.
    assert!((config.exposure.as_secs_f64() * 1e3 - exposure(&made)).abs() < 1e-6);
    camera.capabilities().hal.check(&config).unwrap();
}

#[test]
fn each_mode_at_each_depth_configures_and_reads_back() {
    let (made, camera) = opened(Made::michrome());
    let hal = camera.capabilities().hal.clone();
    for mode in &hal.modes {
        for &bit_depth in &mode.bit_depths {
            let config = CameraConfig {
                mode: mode.id,
                bit_depth,
                ..hal.default_config()
            };
            camera.configure(&config).unwrap();
            assert_eq!(camera.config(), config);
            assert_eq!(made.value(MODE), Some(f64::from(mode.id)));
            assert_eq!(made.value(BIT_DEPTH), Some(f64::from(bit_depth)));
            assert_eq!(made.roi_now().enabled, 0);
            // 10 ms, to the nearest row's time.
            let capabilities = camera.capabilities();
            let row = capabilities.ranges(mode.id, bit_depth).unwrap();
            let row = row.exposure_ms.step;
            assert!((exposure(&made) - 10.0).abs() <= row / 2.0, "{mode:?}");
            assert_eq!(made.value(GAIN), Some(0.0));
        }
    }
}

#[test]
fn the_mode_comes_before_what_it_bounds_and_each_is_set_once() {
    let (made, camera) = opened(Made::michrome());
    let before = made.sets().len();
    let config = try_it(&camera);
    let done = camera.configure(&config).unwrap();
    let sets: Vec<Knob> = made.sets()[before..].iter().map(|(k, _)| *k).collect();
    assert_eq!(sets, [MODE, BIT_DEPTH, Knob::Roi, EXPOSURE, GAIN]);
    // The mode's change turned the ROI off: set after it, it holds.
    assert_eq!(
        made.roi_now(),
        Roi {
            enabled: 1,
            x: 0,
            y: 0,
            width: 912,
            height: 608
        }
    );
    assert_eq!(text(&done.roi), "912 × 608 at (0, 0)");
    // 5 ms is 1,267.6 of mode 2's rows at 8 bits: 1,268, as the real camera rounds it.
    let row = camera.capabilities().ranges(2, 8).unwrap().exposure_ms.step;
    assert_eq!(exposure(&made), 1268.0 * row);
    assert_eq!(camera.config(), config, "as asked, not as rounded");
    let said: Vec<String> = done.settings.iter().map(ToString::to_string).collect();
    assert_eq!(said[0], "the mode: 2, was 0");
    assert_eq!(said[1], "the bit depth: 8, was 16");
    // The depth changed, so the levels were read again: the SDK put them back to 8 bits'.
    assert_eq!(said[2], "the levels' black: 0");
    assert_eq!(said[3], "the levels' white: 255");
    assert!(said[4].starts_with("the exposure: 5.00"), "{}", said[4]);
    assert_eq!(said[5], "the gain: 10, was 30");
    assert_eq!(said.len(), 6);
}

#[test]
fn a_configuration_set_already_sets_nothing_and_reads_each_again() {
    let (made, camera) = opened(Made::michrome());
    let config = try_it(&camera);
    camera.configure(&config).unwrap();
    let before = made.sets().len();
    let done = camera.configure(&config).unwrap();
    assert_eq!(made.sets().len(), before);
    // No depth changed, so no levels read.
    let names: Vec<&str> = done.settings.iter().map(|r| r.setting.name).collect();
    assert_eq!(
        names,
        ["the mode", "the bit depth", "the exposure", "the gain"]
    );
    assert!(done.settings.iter().all(|r| !r.changed()));
}

#[test]
fn the_roi_turned_off_reads_as_the_whole_frame() {
    let (made, camera) = opened(Made::michrome());
    let mut config = CameraConfig {
        roi: Some(Rect::new(100, 50, 1000, 800)),
        ..camera.config()
    };
    camera.configure(&config).unwrap();
    assert_eq!(made.roi_now().enabled, 1);
    config.roi = None;
    let done = camera.configure(&config).unwrap();
    assert_eq!(text(&done.roi), "off, the whole 5472 × 3648");
    assert_eq!(camera.config().roi, None);
}

#[test]
fn a_configuration_the_camera_doesnt_take_is_refused_before_the_sdk() {
    let (made, camera) = opened(Made::michrome());
    let base = try_it(&camera);
    camera.configure(&base).unwrap();
    let sets = made.sets().len();
    let span = camera.capabilities().hal.exposure_ms;
    let bad = [
        CameraConfig {
            mode: 3,
            ..base.clone()
        },
        CameraConfig {
            bit_depth: 12,
            ..base.clone()
        },
        CameraConfig {
            binning: Binning::new(2, 2).unwrap(),
            ..base.clone()
        },
        CameraConfig {
            roi: Some(Rect::new(1, 0, 912, 608)),
            ..base.clone()
        },
        CameraConfig {
            roi: Some(Rect::new(0, 0, 1826, 608)),
            ..base.clone()
        },
        CameraConfig {
            exposure: Duration::from_secs_f64(span.min / 2e3),
            ..base.clone()
        },
        CameraConfig {
            exposure: Duration::from_secs_f64(span.max * 2e-3),
            ..base.clone()
        },
        CameraConfig {
            gain: -1.0,
            ..base.clone()
        },
        CameraConfig {
            gain: f64::NAN,
            ..base.clone()
        },
        CameraConfig {
            gain: 241.0,
            ..base.clone()
        },
        CameraConfig {
            trigger: Trigger::Software,
            ..base.clone()
        },
    ];
    for config in bad {
        let e = camera.configure(&config).unwrap_err();
        assert_eq!(e.kind(), ErrorKind::InvalidArgument, "{config:?}");
        assert_eq!(camera.config(), base, "{config:?}");
    }
    assert_eq!(made.sets().len(), sets, "nothing set");
}

#[test]
fn a_gain_between_its_steps_is_refused_as_the_camera_would_cut_it() {
    let (made, camera) = opened(Made::michrome());
    let sets = made.sets().len();
    let config = CameraConfig {
        gain: 10.5,
        ..camera.config()
    };
    let e = camera.configure(&config).unwrap_err();
    assert_eq!(e.kind(), ErrorKind::InvalidArgument);
    assert_eq!(
        e.message(),
        "the camera's gain comes in steps of 1 from 0, not 10.5, which it would cut to a step"
    );
    assert_eq!(made.sets().len(), sets);
    // A whole step takes, and so does the top of the range.
    for gain in [11.0, 240.0] {
        camera
            .configure(&CameraConfig {
                gain,
                ..camera.config()
            })
            .unwrap();
    }
}

#[test]
fn a_gains_step_is_counted_from_its_least_and_a_range_without_one_isnt_checked() {
    let (_, camera) = opened(Made::michrome());
    let config = |gain| CameraConfig {
        gain,
        ..camera.config()
    };
    let with = |min, step| {
        let mut capabilities = camera.capabilities().clone();
        for r in &mut capabilities.ranges {
            (r.gain.min, r.gain.step) = (min, step);
        }
        capabilities
    };
    // Steps of 3 from 1: 4 and 7, not 5 or 6.
    let threes = with(1.0, 3.0);
    for gain in [4.0, 7.0] {
        check(&threes, &config(gain)).unwrap();
    }
    for gain in [5.0, 6.0] {
        let e = check(&threes, &config(gain)).unwrap_err();
        assert_eq!(
            e.message(),
            format!(
                "the camera's gain comes in steps of 3 from 1, not {gain}, which it would cut to a step"
            )
        );
    }
    // A step of 0, or below, or none, says nothing of the gain: the span alone checks it.
    for step in [0.0, -3.0, f64::NAN, f64::INFINITY] {
        for gain in [4.0, 5.0, 5.5] {
            check(&with(1.0, step), &config(gain)).unwrap();
        }
    }
}

#[test]
fn a_setting_that_doesnt_hold_refuses_by_its_name_and_the_camera_is_set_back() {
    let cases = [
        (MODE, "the camera's mode reads 0 where Tetera set 2"),
        (
            BIT_DEPTH,
            "the camera's bit depth reads 16 where Tetera set 8",
        ),
        (
            Knob::Roi,
            "the camera's ROI reads off, the whole 1824 × 1216 where Tetera set 912 × 608 at \
             (0, 0)",
        ),
        (EXPOSURE, "the camera's exposure reads "),
        (GAIN, "the camera's gain reads 30 where Tetera set 10"),
    ];
    for (knob, said) in cases {
        let (made, camera) = opened(Made::michrome());
        let before = camera.config();
        let was = (made.value(MODE), made.value(BIT_DEPTH), exposure(&made));
        made.stick(knob);
        let e = camera.configure(&try_it(&camera)).unwrap_err();
        assert_eq!(e.kind(), ErrorKind::Hardware, "{knob:?}");
        assert!(e.message().starts_with(said), "{knob:?}: {}", e.message());
        assert_eq!(
            e.contexts().collect::<Vec<_>>(),
            ["configuring the camera, which was set back as it was"],
            "{knob:?}"
        );
        assert_eq!(camera.config(), before, "{knob:?}");
        let now = (made.value(MODE), made.value(BIT_DEPTH), exposure(&made));
        assert_eq!((now.0, now.1), (was.0, was.1), "{knob:?}");
        // Kept in ms through the modes' rows, within a row's time of what it was.
        assert!((now.2 - was.2).abs() < 1e-3, "{knob:?}: {now:?}");
        assert_eq!(made.roi_now().enabled, 0, "{knob:?}");
        assert_eq!(made.value(GAIN), Some(30.0), "{knob:?}");
    }
}

#[test]
fn a_camera_that_cant_be_set_back_says_so() {
    let (made, camera) = opened(Made::michrome());
    let first = try_it(&camera);
    camera.configure(&first).unwrap();
    // The ROI sticks: mode 1 turns it off, and neither the new one nor the old one takes.
    made.stick(Knob::Roi);
    let e = camera
        .configure(&CameraConfig {
            mode: 1,
            ..first.clone()
        })
        .unwrap_err();
    assert!(
        e.message().starts_with("the camera's ROI reads off"),
        "{}",
        e.message()
    );
    let contexts: Vec<&str> = e.contexts().collect();
    assert_eq!(contexts.len(), 1);
    assert!(
        contexts[0].starts_with(
            "configuring the camera, which couldn't be set back as it was: the camera's ROI \
             reads off"
        ),
        "{}",
        contexts[0]
    );
    assert_eq!(camera.config(), first, "the last configuration that held");
}

#[test]
fn a_session_replays_a_configuration_and_its_refusals_call_nothing() {
    let recorder = Arc::new(Recorder::new(
        Arc::new(Made::left()),
        Some("2.0.7.0".into()),
        "the camera configured",
        Vec::new(),
    ));
    let camera = Tucsen::open(recorder.clone(), 0).unwrap();
    let config = try_it(&camera);
    let done = camera.configure(&config).unwrap();
    let lines = recorder.text().lines().count();
    let refused = CameraConfig {
        gain: 10.5,
        ..config.clone()
    };
    camera.configure(&refused).unwrap_err();
    assert_eq!(
        recorder.text().lines().count(),
        lines,
        "the refusal called nothing"
    );
    drop(camera);

    let replay = Arc::new(Replay::parse(&recorder.text()).unwrap());
    let camera = Tucsen::open(replay.clone(), 0).unwrap();
    assert_eq!(camera.configure(&config).unwrap(), done);
    assert_eq!(camera.config(), config);
    assert_eq!(
        camera.configure(&refused).unwrap_err().kind(),
        ErrorKind::InvalidArgument
    );
    drop(camera);
    assert!(replay.finished(), "every call made, and none more");
}

#[test]
fn an_roi_is_said_on_or_off() {
    let on = Roi {
        enabled: 1,
        x: 2,
        y: 4,
        width: 912,
        height: 608,
    };
    assert_eq!(text(&on), "912 × 608 at (2, 4)");
    assert_eq!(text(&Roi { enabled: 0, ..on }), "off, the whole 912 × 608");
}

#[test]
fn the_opens_configuration_needs_its_mode_depth_exposure_and_gain() {
    let read = |knob: Knob, now: Option<f64>| Read {
        setting: *AT_OPEN.iter().find(|s| s.knob == knob).unwrap(),
        values: now.map(|v| (v, v)),
    };
    let all = |mode, bits, ms, gain| {
        vec![
            read(MODE, mode),
            read(BIT_DEPTH, bits),
            read(EXPOSURE, ms),
            read(GAIN, gain),
        ]
    };
    let config = at_open(&all(Some(1.0), Some(8.0), Some(2.5), Some(4.0))).unwrap();
    assert_eq!((config.mode, config.bit_depth), (1, 8));
    assert_eq!(config.exposure, Duration::from_micros(2500));
    assert_eq!(config.gain, 4.0);
    for (reads, said) in [
        (
            all(None, Some(8.0), Some(2.5), Some(4.0)),
            "the open didn't read back the camera's mode",
        ),
        (
            all(Some(1.0), Some(8.0), Some(2.5), None),
            "the open didn't read back the camera's gain",
        ),
        (
            all(Some(1.5), Some(8.0), Some(2.5), Some(4.0)),
            "the camera's mode reads 1.5",
        ),
        (
            all(Some(-1.0), Some(8.0), Some(2.5), Some(4.0)),
            "the camera's mode reads -1",
        ),
        (
            all(Some(1.0), Some(300.0), Some(2.5), Some(4.0)),
            "the camera's bit depth reads 300",
        ),
        (
            all(Some(1.0), Some(8.0), Some(-2.5), Some(4.0)),
            "the camera's exposure reads -2.5 ms",
        ),
    ] {
        let e = at_open(&reads).unwrap_err();
        assert_eq!(e.kind(), ErrorKind::Hardware);
        assert_eq!(e.message(), said);
    }
}
