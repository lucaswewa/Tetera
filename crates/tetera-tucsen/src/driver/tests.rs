use super::*;
use crate::sdk::property;
use crate::session::{Recorder, Replay, compare};
use crate::settings::{AT_OPEN, Knob};
use crate::testing::Made;
use tetera_core::ErrorKind;

#[test]
fn the_camera_opens_set_as_tetera_says_and_closes_when_it_drops() {
    let made = Arc::new(Made::left());
    let camera = Tucsen::open(made.clone(), 0).unwrap();
    assert_eq!(camera.model(), "Tucsen MIChrome 20");
    assert_eq!(camera.settings().len(), AT_OPEN.len());
    assert!(camera.settings().iter().any(|r| r.changed()));
    assert_eq!(made.value(Knob::Property(property::GAMMA, 0)), Some(128.0));
    assert_eq!(made.closes(), 0);
    drop(camera);
    assert_eq!(made.closes(), 1);
    // Closed, it opens again, with nothing left to set.
    let again = Tucsen::open(made.clone(), 0).unwrap();
    assert!(again.settings().iter().all(|r| !r.changed()));
}

#[test]
fn a_camera_that_wont_be_set_as_tetera_says_is_closed_again() {
    let mut made = Made::left();
    made.stuck = Some(Knob::Property(property::GAMMA, 0));
    let made = Arc::new(made);
    let e = Tucsen::open(made.clone(), 0).err().unwrap();
    assert!(
        e.message().starts_with("the camera's gamma reads 200"),
        "{}",
        e.message()
    );
    assert_eq!(made.closes(), 1, "closed, so it opens again");
    made.open(0).unwrap();
}

#[test]
fn no_camera_is_not_found_and_nothing_is_closed() {
    let mut made = Made::michrome();
    made.cameras = 0;
    let made = Arc::new(made);
    let e = Tucsen::open(made.clone(), 0).err().unwrap();
    assert_eq!(e.kind(), ErrorKind::NotFound);
    assert_eq!(made.closes(), 0);
}

#[test]
fn an_open_recorded_replays_the_same_settings() {
    let recorder = Arc::new(Recorder::new(
        Arc::new(Made::left()),
        Some("2.0.7.0".into()),
        "the cameras",
        Vec::new(),
    ));
    let recorded = Tucsen::open(recorder.clone(), 0).unwrap();
    let settings = recorded.settings().to_vec();
    drop(recorded);
    let text = recorder.text();

    let replay = Arc::new(Replay::parse(&text).unwrap());
    let replayed = Tucsen::open(replay.clone(), 0).unwrap();
    assert_eq!(replayed.settings(), settings);
    assert_eq!(replayed.model(), "Tucsen MIChrome 20");
    drop(replayed);
    assert!(replay.finished(), "every call made, the close too");

    // A camera left otherwise, replayed against this session, is refused where it differs.
    let again = Arc::new(Recorder::new(
        Arc::new(Made::michrome()),
        Some("2.0.7.0".into()),
        "the cameras",
        Vec::new(),
    ));
    drop(Tucsen::open(again.clone(), 0).unwrap());
    let e = compare(&text, &again.text()).unwrap_err();
    assert!(
        e.message().starts_with("the sessions differ at line"),
        "{}",
        e.message()
    );
}

#[test]
fn a_camera_is_named_by_its_usb_ids() {
    assert_eq!(model(0x5453, 0xec0b), "Tucsen MIChrome 20");
    assert_eq!(model(0x5453, 0xec0c), "a Tucsen camera, 5453:ec0c");
    assert_eq!(model(0x5454, 0xec0b), "a Tucsen camera, 5454:ec0b");
}
