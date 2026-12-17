use super::*;
use crate::settings::Knob;
use crate::testing::Made;
use tetera_core::ErrorKind;
use tetera_hal::camera::CameraConfig;

fn opened(made: &Made) -> Handle {
    made.open(0).unwrap()
}

fn mode_and_depth(made: &Made) -> (Option<f64>, Option<f64>) {
    (
        made.value(Knob::Capability(c::RESOLUTION)),
        made.value(Knob::Capability(c::BIT_DEPTH)),
    )
}

#[test]
fn the_michrome_20s_capabilities_are_read_from_it() {
    let made = Made::michrome();
    let camera = opened(&made);
    let read = read(&made, camera, "Tucsen MIChrome 20").unwrap();
    let hal = &read.hal;
    assert_eq!(hal.model, "Tucsen MIChrome 20");
    assert_eq!(hal.pattern, BayerPattern::Rggb);
    let modes: Vec<_> = hal
        .modes
        .iter()
        .map(|m| (m.id, m.name.as_str(), m.width, m.height, m.pixel_um))
        .collect();
    assert_eq!(
        modes,
        [
            (0, "full", 5472, 3648, Some(2.4)),
            (1, "binned 2 × 2", 2736, 1824, Some(4.8)),
            (2, "binned 3 × 3", 1824, 1216, Some(7.199999999999999)),
        ]
    );
    assert!(hal.modes.iter().all(|m| m.bit_depths == [8, 16]));
    // Each mode's rates from its rows' time at each depth, and those of the camera read out in
    // full, as it was surveyed, within 1% of Windows'.
    for (mode, known) in hal.modes.iter().zip(MICHROME_20) {
        for (bits, fps, windows) in [
            (8, mode.max_fps, known.fps_8),
            (16, mode.max_fps_16, known.fps_16),
        ] {
            let row = read.ranges(mode.id, bits).unwrap().exposure_ms.step;
            assert_eq!(
                fps,
                1e3 / (ROWS_A_FRAME * row),
                "mode {} at {bits} bits",
                mode.id
            );
            assert!(
                (fps / windows - 1.0).abs() < 0.01,
                "mode {} at {bits} bits: {fps}",
                mode.id
            );
        }
    }
    assert!(hal.binnings.is_empty(), "the modes bin, not the SDK");
    assert_eq!(hal.roi_step, Some((2, 2)));
    assert_eq!(hal.triggers, [Trigger::FreeRun]);
    // The part every mode at every depth takes: mode 0's least at 16 bits, a row's time, and
    // mode 2's most at 8.
    assert_eq!(
        hal.exposure_ms,
        Span {
            min: 0.03688888929900713,
            max: 4135.986717224121
        }
    );
    assert_eq!(
        hal.gain,
        Span {
            min: 0.0,
            max: 240.0
        }
    );
    // Each mode's own, at each depth.
    assert_eq!(read.ranges.len(), 6);
    let mode_2 = read.ranges(2, 8).unwrap().exposure_ms;
    assert_eq!(
        (mode_2.min, mode_2.step),
        (0.003944444488297449, 0.003944444488297449)
    );
    assert_eq!(
        read.ranges(0, 16).unwrap().exposure_ms.max,
        38680.213806152344
    );
    assert_eq!(read.ranges(1, 16).unwrap().gain.max, 240.0);
    assert!(read.ranges(3, 8).is_none());
    assert!(read.ranges(0, 12).is_none());
}

#[test]
fn the_hal_takes_its_default_configuration_from_them() {
    let made = Made::michrome();
    let camera = opened(&made);
    let hal = read(&made, camera, "Tucsen MIChrome 20").unwrap().hal;
    let config = hal.default_config();
    assert_eq!((config.mode, config.bit_depth, config.gain), (0, 16, 0.0));
    assert_eq!(config.exposure.as_secs_f64(), 0.01);
    hal.check(&config).unwrap();
    let too_long = CameraConfig {
        exposure: std::time::Duration::from_secs(5),
        ..config
    };
    assert_eq!(
        hal.check(&too_long).unwrap_err().kind(),
        ErrorKind::InvalidArgument
    );
}

#[test]
fn reading_them_sets_each_mode_at_each_depth_and_puts_back_the_camera_as_found() {
    let made = Made::left();
    let camera = opened(&made);
    assert_eq!(mode_and_depth(&made), (Some(2.0), Some(8.0)));
    read(&made, camera, "Tucsen MIChrome 20").unwrap();
    assert_eq!(mode_and_depth(&made), (Some(2.0), Some(8.0)));
    let set: Vec<(Knob, f64)> = made.sets();
    let depth = |bits| (Knob::Capability(c::BIT_DEPTH), bits);
    let mode = |mode| (Knob::Capability(c::RESOLUTION), mode);
    assert_eq!(
        set,
        [
            depth(8.0),
            mode(0.0),
            mode(1.0),
            mode(2.0),
            depth(16.0),
            mode(0.0),
            mode(1.0),
            mode(2.0),
            depth(8.0),
            mode(2.0),
        ]
    );
}

#[test]
fn a_range_that_cant_be_read_still_puts_back_the_mode_and_depth() {
    let mut made = Made::left();
    made.broken = Some(Knob::Property(p::GAIN, 0));
    let camera = opened(&made);
    let e = read(&made, camera, "Tucsen MIChrome 20").unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Hardware);
    assert_eq!(
        e.contexts().collect::<Vec<_>>(),
        ["reading the camera's ranges in each mode"]
    );
    assert_eq!(mode_and_depth(&made), (Some(2.0), Some(8.0)));
}

#[test]
fn a_mode_that_wont_be_put_back_says_so() {
    // Found in a mode its range doesn't hold, the camera can't be put back in it.
    let made = Made::michrome();
    made.put(Knob::Capability(c::RESOLUTION), 5.0);
    let camera = opened(&made);
    let e = read(&made, camera, "Tucsen MIChrome 20").unwrap_err();
    assert_eq!(e.kind(), ErrorKind::InvalidArgument);
    assert_eq!(
        e.contexts().collect::<Vec<_>>(),
        ["putting back the camera's mode and depth"]
    );
}

#[test]
fn a_mode_not_named_by_its_size_is_refused_saying_which() {
    let mut made = Made::michrome();
    made.named = Some((1, "2736 by 1824"));
    let camera = opened(&made);
    let e = read(&made, camera, "Tucsen MIChrome 20").unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Hardware);
    assert_eq!(
        e.message(),
        "the camera names its mode 1 `2736 by 1824`, not a size, as 5472x3648"
    );
    assert_eq!(made.sets(), [], "refused before any mode is set");
}

#[test]
fn a_readout_slowed_by_the_sdk_slows_each_modes_rate() {
    // As the SDK slowed the real camera's on 2026-12-17, for the USB link it reported: every
    // row's time 2.245 times the full readout's.
    let mut made = Made::michrome();
    made.slowed = Some(2.245);
    let camera = opened(&made);
    let hal = read(&made, camera, "Tucsen MIChrome 20").unwrap().hal;
    for (mode, known) in hal.modes.iter().zip(MICHROME_20) {
        assert!(
            (mode.max_fps * 2.245 / known.fps_8 - 1.0).abs() < 0.01,
            "{mode:?}"
        );
        assert!(
            (mode.max_fps_16 * 2.245 / known.fps_16 - 1.0).abs() < 0.01,
            "{mode:?}"
        );
    }
    assert!(
        (hal.modes[0].fps(16) - 3.22).abs() < 0.01,
        "{}",
        hal.modes[0].fps(16)
    );
}

#[test]
fn a_mode_whose_exposure_has_no_step_is_refused_as_its_rate_isnt_known() {
    let mut made = Made::michrome();
    made.slowed = Some(0.0);
    let camera = opened(&made);
    let e = read(&made, camera, "Tucsen MIChrome 20").unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Hardware);
    assert_eq!(
        e.message(),
        "the camera gives its mode 0's exposure at 8 bits no step, a row's time, so its rate \
         isn't known"
    );
}

#[test]
fn a_rate_is_a_frame_of_rows_times() {
    let range = |step| PropertyRange {
        step,
        ..PropertyRange::default()
    };
    // Mode 0 at 16 bits, read out in full: 36.89 µs a row, Windows' 7.24 fps.
    assert!((rate(&range(0.03688888929900713)).unwrap() - 7.2424).abs() < 1e-4);
    // A row a 3,743th of a second: a frame a second.
    assert!((rate(&range(1e3 / ROWS_A_FRAME)).unwrap() - 1.0).abs() < 1e-12);
    for not in [0.0, -0.04, f64::NAN, f64::INFINITY] {
        assert_eq!(rate(&range(not)), None, "{not}");
    }
}

#[test]
fn a_mode_tetera_doesnt_know_is_refused_saying_which_it_knows() {
    let mut made = Made::michrome();
    made.named = Some((2, "2048x1536"));
    let camera = opened(&made);
    let e = read(&made, camera, "Tucsen MIChrome 20").unwrap_err();
    assert!(
        e.message()
            .starts_with("the camera's mode 2 is 2048 × 1536: Tetera knows the MIChrome 20's"),
        "{}",
        e.message()
    );
}

#[test]
fn a_size_is_two_whole_numbers_across_an_x() {
    assert_eq!(size("5472x3648"), Some((5472, 3648)));
    assert_eq!(size("1x1"), Some((1, 1)));
    for not in [
        "",
        "x",
        "5472x",
        "x3648",
        "0x3648",
        "5472x0",
        "5472X3648",
        " 5472x3648",
        "5472 x 3648",
        "+5472x3648",
        "5472x3648x2",
        "5472.0x3648",
        "99999999999x1",
    ] {
        assert_eq!(size(not), None, "{not:?}");
    }
}

#[test]
fn the_span_is_the_part_every_range_takes_or_none() {
    let range = |min, max| Ranges {
        mode: 0,
        bits: 8,
        exposure_ms: PropertyRange {
            min,
            max,
            ..PropertyRange::default()
        },
        gain: PropertyRange::default(),
    };
    let exposure = |r: &Ranges| r.exposure_ms;
    let span = |ranges: &[Ranges]| span(ranges, exposure, "exposure");
    assert_eq!(
        span(&[range(1.0, 10.0), range(2.0, 20.0), range(0.5, 8.0)]).unwrap(),
        Span { min: 2.0, max: 8.0 }
    );
    assert_eq!(
        span(&[range(1.0, 2.0), range(2.0, 3.0)]).unwrap(),
        Span { min: 2.0, max: 2.0 },
        "a single value, both ends included"
    );
    let e = span(&[range(1.0, 2.0), range(3.0, 4.0)]).unwrap_err();
    assert_eq!(e.message(), "the camera has no exposure every mode takes");
    assert!(span(&[]).is_err());
}

#[test]
fn depths_outside_8_to_16_are_refused() {
    let made = Made::michrome();
    let camera = opened(&made);
    assert_eq!(depths(&made, camera).unwrap(), [8, 16]);
    // A step of 0, which the SDK might give for one value, taken as 1.
    made.put_capability_range(c::BIT_DEPTH, 8, 10, 0);
    assert_eq!(depths(&made, camera).unwrap(), [8, 9, 10]);
    made.put_capability_range(c::BIT_DEPTH, 8, 24, 8);
    let e = depths(&made, camera).unwrap_err();
    assert_eq!(e.message(), "the camera offers 24 bits, which Tetera can't");
}
