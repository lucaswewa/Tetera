//! The driver on the camera, with `TETERA_TUCSEN=1`: the camera left as another program might
//! leave it, then opened as Tetera sets it; an open recorded and played back. And the crate's
//! session of an open, played back without it.

mod common;

use common::{Scratch, camera, enabled, within};
use std::path::Path;
use std::sync::Arc;
use tetera_tucsen::driver::Tucsen;
use tetera_tucsen::kit::Kit;
use tetera_tucsen::sdk::{self, Roi, Sdk, capability, property};
use tetera_tucsen::session::{Recorder, Replay};
use tetera_tucsen::settings::{AT_OPEN, Read, Want};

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
/// doesn't offer.
fn as_tetera_says(settings: &[Read]) {
    assert_eq!(settings.len(), AT_OPEN.len());
    let not_offered: Vec<&str> = settings
        .iter()
        .filter(|r| r.values.is_none())
        .map(|r| r.setting.name)
        .collect();
    assert_eq!(not_offered, NOT_OFFERED);
    for read in settings {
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
    assert_eq!(
        said("the exposure"),
        30.617777436971664,
        "mode 0's default at 16 bits"
    );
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
        as_tetera_says(camera.settings());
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
        as_tetera_says(again.settings());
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
        drop(recorded);

        let replay = Arc::new(Replay::parse(&recorder.text()).unwrap());
        let replayed = Tucsen::open(replay.clone(), 0).unwrap();
        assert_eq!(replayed.settings(), settings);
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
    as_tetera_says(camera.settings());
    // Recorded from a new profile: the camera's defaults put right.
    assert!(camera.settings().iter().filter(|r| r.changed()).count() >= 9);
    drop(camera);
    assert!(replay.finished());
}
