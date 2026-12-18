//! The driver on the camera, with `TETERA_TUCSEN=1`: the camera left as another program might
//! leave it, then opened as Tetera sets it, its capabilities read; each mode's rate at both
//! depths against its capability; an open recorded and played back; each mode at each depth
//! configured and read back. And the crate's sessions of an open, and of an open and a
//! configuration, played back without it.

mod common;

use common::{Scratch, camera, enabled, within};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tetera_core::{ErrorKind, Rect};
use tetera_hal::camera::CameraConfig;
use tetera_tucsen::capabilities::{self, Capabilities, MICHROME_20};
use tetera_tucsen::configure::Configured;
use tetera_tucsen::driver::Tucsen;
use tetera_tucsen::kit::Kit;
use tetera_tucsen::probe::{self, Settings};
use tetera_tucsen::sdk::{self, Roi, Sdk, capability, property};
use tetera_tucsen::session::{Recorder, Replay};
use tetera_tucsen::settings::{AT_OPEN, Want};

/// The settings the MIChrome 20 doesn't offer, as the survey found (P5.03a′).
const NOT_OFFERED: [&str; 7] = [
    "enhancement",
    "defect correction",
    "denoising",
    "binning, averaged",
    "image processing",
    "noise level",
    "the black level",
];

/// Checks an open's settings: each the camera offers as Tetera wants it, the rest those it
/// doesn't offer; the exposure mode 0's default at 16 bits, 830 rows.
fn as_tetera_says(camera: &Tucsen) {
    let settings = camera.settings();
    assert_eq!(settings.len(), AT_OPEN.len());
    let not_offered: Vec<&str> = settings
        .iter()
        .filter(|r| r.values.is_none())
        .map(|r| r.setting.name)
        .collect();
    assert_eq!(not_offered, NOT_OFFERED);
    for read in &settings {
        if let (Want::Value(want), Some((_, now))) = (read.setting.want, read.values) {
            assert_eq!(now, want, "{read}");
        }
    }
    let said = |name: &str| {
        settings
            .iter()
            .find(|r| r.setting.name == name)
            .unwrap()
            .values
            .unwrap()
            .1
    };
    assert_eq!(said("the levels' white"), 65535.0, "16 bits' levels, none");
    let row = camera
        .capabilities()
        .ranges(0, 16)
        .unwrap()
        .exposure_ms
        .step;
    let rows = said("the exposure") / row;
    assert!(
        (rows - 830.0).abs() < 1e-3,
        "mode 0's default at 16 bits: {rows} rows"
    );
}

/// The exposure's range in each mode at 8 bits, then 16, as the survey read it (P5.03a′): its
/// least and its most, in ms.
const EXPOSURES: [[(f64, f64); 3]; 2] = [
    [
        (0.018444444649503566, 19340.106903076172),
        (0.005027777833674918, 5271.926731109619),
        (0.003944444488297449, 4135.986717224121),
    ],
    [
        (0.03688888929900713, 38680.213806152344),
        (0.010055555667349836, 10543.853462219238),
        (0.007888888976594899, 8271.973434448242),
    ],
];

/// Checks the capabilities are the MIChrome 20's: its modes' sizes; its ranges in each mode at
/// each depth, in rows, a row's time 16 bits' twice 8's; its rates, from its rows' time, no
/// faster than read out in full; and the span every mode takes. Read out in full, the ranges are
/// the survey's; slowed by the SDK for a slower USB link, only their rows are known.
fn the_michrome_20s(capabilities: &Capabilities) {
    let hal = &capabilities.hal;
    assert_eq!(hal.model, "Tucsen MIChrome 20");
    let sizes: Vec<_> = hal
        .modes
        .iter()
        .map(|m| (m.id, m.width, m.height))
        .collect();
    assert_eq!(sizes, [(0, 5472, 3648), (1, 2736, 1824), (2, 1824, 1216)]);
    let mut full = true;
    for (mode, known) in hal.modes.iter().zip(MICHROME_20) {
        for (bits, fps, windows) in [
            (8, mode.max_fps, known.fps_8),
            (16, mode.max_fps_16, known.fps_16),
        ] {
            let ranges = capabilities.ranges(mode.id, bits).unwrap();
            let exposure = ranges.exposure_ms;
            // The least a row, the most 1,048,560 rows.
            assert_eq!(
                exposure.min, exposure.step,
                "mode {} at {bits} bits",
                mode.id
            );
            assert!(
                (exposure.max / exposure.min - 1_048_560.0).abs() < 0.01,
                "{exposure:?}"
            );
            if bits == 16 {
                let at_8 = capabilities.ranges(mode.id, 8).unwrap().exposure_ms.min;
                assert!((exposure.min / at_8 - 2.0).abs() < 1e-9, "{exposure:?}");
            }
            assert_eq!((ranges.gain.min, ranges.gain.max), (0.0, 240.0));
            assert!(
                fps < windows * 1.01,
                "mode {} at {bits} bits: {fps}",
                mode.id
            );
            full &= fps > windows * 0.99;
        }
    }
    let span = (hal.exposure_ms.min, hal.exposure_ms.max);
    assert_eq!(
        span,
        (
            capabilities.ranges(0, 16).unwrap().exposure_ms.min,
            capabilities.ranges(2, 8).unwrap().exposure_ms.max
        )
    );
    if full {
        for (depth, bits) in [8, 16].into_iter().enumerate() {
            for mode in 0..3 {
                let exposure = capabilities.ranges(mode, bits).unwrap().exposure_ms;
                assert_eq!(
                    (exposure.min, exposure.max),
                    EXPOSURES[depth][mode as usize],
                    "mode {mode} at {bits} bits"
                );
            }
        }
    } else {
        eprintln!(
            "the camera's readout is slowed by the SDK, mode 0 at {:.0}% of its full rate: its \
             ranges are checked in rows, not against the survey's",
            hal.modes[0].max_fps_16 / MICHROME_20[0].fps_16 * 100.0
        );
    }
}

#[test]
fn a_camera_left_as_another_program_left_it_opens_as_tetera_sets_it() {
    if !enabled() {
        return;
    }
    let _camera = camera();
    within(|| {
        let scratch = Scratch::new("left");
        let dir = sdk::locate_from_env().unwrap();
        {
            // Left as another program might leave it, and the SDK keeps it in its profile.
            let kit = Kit::shared(&dir, &scratch.0).unwrap();
            let camera = kit.open(0).unwrap();
            for (id, value) in [
                (capability::RESOLUTION, 2),
                (capability::FLIP_HORIZONTAL, 1),
                (capability::AUTO_EXPOSURE, 1),
                (capability::AUTO_WHITE_BALANCE, 2),
            ] {
                kit.set_capability(camera, id, value).unwrap();
            }
            for (id, channel, value) in [
                (property::GAMMA, 0, 200.0),
                (property::CHANNEL_GAIN, 1, 700.0),
                (property::SHARPNESS, 0, 60.0),
                (property::GAIN, 0, 100.0),
            ] {
                kit.set_property(camera, id, channel, value).unwrap();
            }
            let region = Roi {
                enabled: 1,
                x: 0,
                y: 0,
                width: 912,
                height: 608,
            };
            kit.set_roi(camera, region).unwrap();
            kit.close(camera).unwrap();
        }
        let kit = Kit::shared(&dir, &scratch.0).unwrap();
        let camera = Tucsen::open(kit.clone(), 0).unwrap();
        assert_eq!(camera.model(), "Tucsen MIChrome 20");
        the_michrome_20s(&camera.capabilities());
        as_tetera_says(&camera);
        // What the SDK kept, put right.
        let was = |name: &str| {
            camera
                .settings()
                .iter()
                .find(|r| r.setting.name == name)
                .unwrap()
                .to_string()
        };
        for line in [
            "the mode: 0, was 2",
            "the horizontal flip: 0, was 1",
            "gamma: 128, was 200",
            "red's gain: 256, was 700",
            "sharpness: 0, was 60",
            // Automatic exposure, turned off, left the gain at 0.
            "the gain: 30, was 0",
        ] {
            assert_eq!(was(line.split(':').next().unwrap()), line);
        }
        drop(camera);
        // Opened again, everything holds: nothing to set.
        let again = Tucsen::open(kit, 0).unwrap();
        as_tetera_says(&again);
        let changed: Vec<String> = again
            .settings()
            .iter()
            .filter(|r| r.changed())
            .map(|r| r.to_string())
            .collect();
        assert!(changed.is_empty(), "{changed:?}");
    });
}

#[test]
fn an_open_recorded_on_the_camera_replays_its_calls_and_answers() {
    if !enabled() {
        return;
    }
    let _camera = camera();
    within(|| {
        let scratch = Scratch::new("opened");
        let dir = sdk::locate_from_env().unwrap();
        let kit = Kit::shared(&dir, &scratch.0).unwrap();
        let recorder = Arc::new(Recorder::new(
            kit,
            sdk::version(&dir),
            "the camera opened",
            Vec::new(),
        ));
        let recorded = Tucsen::open(recorder.clone(), 0).unwrap();
        let settings = recorded.settings().to_vec();
        let capabilities = recorded.capabilities().clone();
        drop(recorded);

        let replay = Arc::new(Replay::parse(&recorder.text()).unwrap());
        let replayed = Tucsen::open(replay.clone(), 0).unwrap();
        assert_eq!(replayed.settings(), settings);
        assert_eq!(replayed.capabilities(), capabilities);
        drop(replayed);
        assert!(replay.finished());
    });
}

#[test]
fn the_crates_session_opens_through_the_driver() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/sessions/opened.jsonl");
    let replay = Arc::new(Replay::load(&path).unwrap());
    let camera = Tucsen::open(replay.clone(), 0).unwrap();
    assert_eq!(camera.model(), "Tucsen MIChrome 20");
    the_michrome_20s(&camera.capabilities());
    as_tetera_says(&camera);
    // Recorded from a new profile: the camera's defaults put right.
    assert!(camera.settings().iter().filter(|r| r.changed()).count() >= 9);
    drop(camera);
    assert!(replay.finished());
}

/// `cameras`'s Try it: the top left quarter of mode 2 at 8 bits, 5 ms, a gain of 10.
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

/// Checks that `done` read back `config`: the mode, depth and gain as set, the exposure within
/// half a row's time, as the SDK rounds it, and the ROI.
fn read_back(camera: &Tucsen, config: &CameraConfig, done: &Configured) {
    let now = |name: &str| {
        done.settings
            .iter()
            .find(|r| r.setting.name == name)
            .unwrap_or_else(|| panic!("no {name}"))
            .values
            .unwrap()
            .1
    };
    assert_eq!(now("the mode"), f64::from(config.mode));
    assert_eq!(now("the bit depth"), f64::from(config.bit_depth));
    assert_eq!(now("the gain"), config.gain);
    let capabilities = camera.capabilities();
    let row = capabilities.ranges(config.mode, config.bit_depth);
    let row = row.unwrap().exposure_ms.step;
    let ms = config.exposure.as_secs_f64() * 1e3;
    assert!((now("the exposure") - ms).abs() <= row / 2.0, "{done:?}");
    let roi = config.roi.map_or(
        Roi {
            enabled: 0,
            ..done.roi
        },
        |r| Roi {
            enabled: 1,
            x: r.x as i32,
            y: r.y as i32,
            width: r.width as i32,
            height: r.height as i32,
        },
    );
    assert_eq!(done.roi, roi);
    assert_eq!(&camera.config(), config);
}

#[test]
fn each_mode_and_depth_configures_on_the_camera_and_reads_back() {
    if !enabled() {
        return;
    }
    let _camera = camera();
    within(|| {
        let scratch = Scratch::new("configured");
        let dir = sdk::locate_from_env().unwrap();
        let kit = Kit::shared(&dir, &scratch.0).unwrap();
        let recorder = Arc::new(Recorder::new(
            kit,
            sdk::version(&dir),
            "the camera configured",
            Vec::new(),
        ));
        let camera = Tucsen::open(recorder.clone(), 0).unwrap();
        let hal = camera.capabilities().hal.clone();
        for mode in &hal.modes {
            for &bit_depth in &mode.bit_depths {
                let config = CameraConfig {
                    mode: mode.id,
                    bit_depth,
                    ..hal.default_config()
                };
                let done = camera.configure(&config).unwrap();
                read_back(&camera, &config, &done);
            }
        }
        let config = try_it(&camera);
        let done = camera.configure(&config).unwrap();
        read_back(&camera, &config, &done);
        // A configuration the camera doesn't take is refused before the SDK: no call made.
        let calls = recorder.text().lines().count();
        for bad in [
            CameraConfig {
                gain: 10.5,
                ..config.clone()
            },
            CameraConfig {
                mode: 3,
                ..config.clone()
            },
            CameraConfig {
                roi: Some(Rect::new(1, 0, 912, 608)),
                ..config.clone()
            },
        ] {
            let e = camera.configure(&bad).unwrap_err();
            assert_eq!(e.kind(), ErrorKind::InvalidArgument, "{bad:?}");
        }
        assert_eq!(recorder.text().lines().count(), calls);
        assert_eq!(camera.config(), config);
    });
}

#[test]
fn the_crates_configured_session_replays_through_the_driver() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/sessions/configured.jsonl");
    let replay = Arc::new(Replay::load(&path).unwrap());
    let camera = Tucsen::open(replay.clone(), 0).unwrap();
    let config = try_it(&camera);
    let done = camera.configure(&config).unwrap();
    read_back(&camera, &config, &done);
    drop(camera);
    assert!(replay.finished());
}

#[test]
fn each_modes_rate_at_both_depths_is_its_capabilitys_on_wsls_clock() {
    if !enabled() {
        return;
    }
    // On 2 CPUs, as the gate's stress step pins each run, among a busy PC's, the SDK's ring
    // overflowed and mode 1 at 16 bits came at 84%: that measures the PC, not the camera.
    let cpus = std::thread::available_parallelism().map_or(1, usize::from);
    if cpus < 4 {
        eprintln!("skipped: the camera's rates aren't measured on {cpus} CPUs");
        return;
    }
    let _camera = camera();
    within(|| {
        let scratch = Scratch::new("rates");
        let dir = sdk::locate_from_env().unwrap();
        let kit = Kit::shared(&dir, &scratch.0).unwrap();
        // The capabilities of this open: opened again in the same process, on a link the camera
        // reports slower, the SDK slows the readout again (P5.03a″).
        let camera = kit.open(0).unwrap();
        let modes = capabilities::read(kit.as_ref(), camera, "the camera")
            .unwrap()
            .hal
            .modes;
        // The first run of a session in mode 0 at 8 bits misses frames, on Windows too
        // (P5.01b): a second of it first.
        let warm = Settings {
            mode: 0,
            duration: Duration::from_secs(1),
            ..Settings::default()
        };
        probe::run(kit.as_ref(), camera, &warm).unwrap();
        let mut rates = Vec::new();
        for mode in &modes {
            for &bits in &mode.bit_depths {
                let settings = Settings {
                    mode: mode.id as i32,
                    bits,
                    duration: Duration::from_secs(3),
                    ..Settings::default()
                };
                let report = probe::run(kit.as_ref(), camera, &settings).unwrap();
                // The camera's pace, by the median interval: a short run's first frames may
                // come from the SDK's queue at once, and count as a faster rate.
                let rate = 1e3 / report.intervals.as_ref().expect("frames came").median_ms;
                rates.push((mode.id, bits, rate, rate / mode.fps(bits)));
            }
        }
        kit.close(camera).unwrap();
        eprintln!("each mode's rate, and its share of the capability's: {rates:?}");
        // The capabilities are the camera's rates at this open, from its rows' time, as the SDK
        // reads it out; these are timed on WSL's clock, which has run from 7% slow to 9% fast,
        // stepped to Windows' every 32 s (R11), and has read a rate at 87% to 109% of Windows'
        // (P5.03a″). So 15% either way, where another mode's rate, or the other depth's, is twice
        // away.
        for (mode, bits, rate, share) in rates {
            assert!(
                (0.85..=1.15).contains(&share),
                "mode {mode} at {bits} bits: {rate:.2} fps, {:.0}% of its capability",
                share * 100.0
            );
        }
    });
}
