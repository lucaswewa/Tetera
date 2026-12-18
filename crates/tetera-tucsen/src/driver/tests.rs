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
    let hal = &camera.capabilities().hal;
    assert_eq!(hal.model, "Tucsen MIChrome 20");
    assert_eq!(hal.modes.len(), 3);
    assert_eq!(camera.capabilities().ranges.len(), 6);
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
    let capabilities = recorded.capabilities().clone();
    drop(recorded);
    let text = recorder.text();

    let replay = Arc::new(Replay::parse(&text).unwrap());
    let replayed = Tucsen::open(replay.clone(), 0).unwrap();
    assert_eq!(replayed.settings(), settings);
    assert_eq!(replayed.capabilities(), &capabilities);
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

#[test]
fn a_camera_whose_capabilities_cant_be_read_is_closed_again() {
    let mut made = Made::michrome();
    made.named = Some((0, "full"));
    let made = Arc::new(made);
    let e = Tucsen::open(made.clone(), 0).err().unwrap();
    assert!(
        e.message().starts_with("the camera names its mode 0"),
        "{}",
        e.message()
    );
    assert_eq!(made.closes(), 1);
    assert_eq!(made.sets(), [], "nothing set before the capabilities");
}

#[test]
fn the_made_up_camera_unplugged_holds_its_wait_answers_its_old_handle_and_opens_after_a_restart() {
    // As P5.03c's survey found the MIChrome 20.
    let made = Arc::new(Made::left());
    let at = |address| Some(crate::sdk::UsbAddress { bus: 2, address });
    assert_eq!(made.device(), at(3));
    let camera = made.open(0).unwrap();
    made.start(camera, crate::sdk::Format::Raw).unwrap();
    made.wait(camera, 1_000, &mut |_, _| {}).unwrap();
    made.unplug();
    assert_eq!(made.device(), None);
    let held = {
        let made = made.clone();
        std::thread::spawn(move || made.wait(camera, 1_000, &mut |_, _| {}))
    };
    while !made.waiting() {
        std::thread::yield_now();
    }
    made.plug();
    assert_eq!(made.device(), at(4), "at another address");
    assert!(
        made.waiting(),
        "plugged in again, its old capture still sends nothing"
    );
    made.abort(camera);
    let e = held.join().unwrap().unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Cancelled);
    // Its old handle answers as if it were there.
    assert_eq!(
        made.info(camera, crate::sdk::info::VENDOR).unwrap().0,
        0x5453
    );
    made.stop(camera).unwrap();
    let e = made.restart().unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Busy, "not while a camera is open");
    made.close(camera).unwrap();
    let e = made.open(0).unwrap_err();
    assert!(e.message().contains("FAILOPEN_CAMERA"), "{}", e.message());
    // Unplugged again, a restart finds none; plugged in, one, which opens and streams.
    made.unplug();
    assert_eq!(made.restart().unwrap(), 0);
    assert_eq!(made.cameras(), 0);
    assert_eq!(made.open(0).unwrap_err().kind(), ErrorKind::NotFound);
    made.plug();
    assert_eq!(
        made.open(0).unwrap_err().kind(),
        ErrorKind::NotFound,
        "the SDK found none at its last restart, as the kit's"
    );
    assert_eq!(made.restart().unwrap(), 1);
    assert_eq!(made.restarts(), 2, "the one refused not made");
    let camera = Tucsen::open(made.clone(), 0).unwrap();
    camera.snap(Duration::from_secs(5)).unwrap();
    assert_eq!(made.device(), at(5));
}
