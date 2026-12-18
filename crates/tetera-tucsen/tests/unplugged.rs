//! The camera unplugged while it streams (P5.03c): the crate's session of it played back, and,
//! with `TETERA_TUCSEN=1`, the camera unplugged by `usbipd detach`, its device gone and back at
//! another address, and opened again once the SDK restarts.

mod common;

use common::{Scratch, camera, enabled, within};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tetera_core::{ErrorKind, Rect};
use tetera_hal::camera::CameraConfig;
use tetera_tucsen::device;
use tetera_tucsen::driver::Tucsen;
use tetera_tucsen::kit::Kit;
use tetera_tucsen::sdk::{self, Sdk};
use tetera_tucsen::session::Replay;
use tetera_tucsen::unplug::{self, Unplugged};

/// As the session was recorded: `cameras --mode 2 --bits 8 --exposure 5 --roi 0,0,912,608
/// --unplug`.
fn configured(config: CameraConfig) -> CameraConfig {
    CameraConfig {
        mode: 2,
        bit_depth: 8,
        exposure: Duration::from_millis(5),
        roi: Some(Rect::new(0, 0, 912, 608)),
        ..config
    }
}

/// `camera`, configured as the session was, unplugged by `unplug`, 20 frames before and after.
fn unplugged(
    sdk: &Arc<dyn Sdk>,
    camera: Tucsen,
    unplug: impl FnOnce() -> tetera_core::Result<()>,
) -> Unplugged {
    camera.configure(&configured(camera.config())).unwrap();
    let (again, u) = unplug::run(sdk, camera, 20, unplug).unwrap();
    assert_eq!(again.config(), configured(again.config()), "set as it was");
    assert_ne!(u.after, u.before, "back at another address");
    assert!(u.gone < u.back, "{u:?}");
    u
}

#[test]
fn a_session_of_the_camera_unplugged_while_it_streamed_replays() {
    within(|| {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/sessions/unplugged.jsonl");
        let replay = Arc::new(Replay::load(&path).unwrap());
        let sdk: Arc<dyn Sdk> = replay.clone();
        let camera = Tucsen::open(sdk.clone(), 0).unwrap();
        let u = unplugged(&sdk, camera, || Ok(()));
        // As recorded: its device back 2.4 s after its last frame, the camera open at the
        // first restart.
        assert!(u.back >= Duration::from_millis(2_300), "{u:?}");
        assert_eq!(u.tries, 1);
        assert!(
            replay.finished(),
            "every call made, in the recording's order"
        );
    });
}

#[test]
fn the_camera_unplugged_goes_comes_back_elsewhere_and_opens_once_the_sdk_restarts() {
    if !enabled() {
        return;
    }
    let _camera = camera();
    within(|| {
        let scratch = Scratch::new("unplugged");
        let kit: Arc<dyn Sdk> = Kit::shared(&sdk::locate_from_env().unwrap(), &scratch.0).unwrap();
        let camera = Tucsen::open(kit.clone(), 0).unwrap();
        let e = kit.restart().unwrap_err();
        assert_eq!(e.kind(), ErrorKind::Busy, "not while it is open: {e}");
        let u = unplugged(&kit, camera, device::detach);
        println!("{u:?}");
        assert!(
            u.gone <= Duration::from_millis(500),
            "its device seen gone within half a second: {u:?}"
        );
    });
}

#[test]
fn the_driver_says_the_camera_gone_and_back_and_streams_again_on_the_session() {
    within(|| {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/sessions/unplugged.jsonl");
        let replay = Arc::new(Replay::load(&path).unwrap());
        let sdk: Arc<dyn Sdk> = replay.clone();
        let camera = Tucsen::open(sdk.clone(), 0).unwrap();
        camera.configure(&configured(camera.config())).unwrap();
        let s = unplug::streamed(&sdk, &camera, 20, || Ok(())).unwrap();
        assert_eq!(
            (s.before, s.after),
            (Some(at(6)), Some(at(7))),
            "back at another address"
        );
        // As recorded: its device gone 122 ms after its last frame, back 2.4 s after.
        assert!(s.said >= Duration::from_millis(100), "{s:?}");
        assert!(s.back >= Some(Duration::from_millis(2_300)), "{s:?}");
        // Opened again at once, its answers replayed.
        assert!(s.reconnected < Duration::from_secs(1), "{s:?}");
        assert_eq!(
            camera.config(),
            configured(camera.config()),
            "set as it was"
        );
        drop(camera);
        assert!(
            replay.finished(),
            "every call made, in the recording's order"
        );
    });
}

#[test]
fn the_driver_says_the_camera_gone_and_back_and_streams_again_on_the_camera() {
    if !enabled() {
        return;
    }
    let _camera = camera();
    within(|| {
        let scratch = Scratch::new("reconnected");
        let kit: Arc<dyn Sdk> = Kit::shared(&sdk::locate_from_env().unwrap(), &scratch.0).unwrap();
        let camera = Tucsen::open(kit.clone(), 0).unwrap();
        camera.configure(&configured(camera.config())).unwrap();
        let s = unplug::streamed(&kit, &camera, 20, device::detach).unwrap();
        println!("{s:?}");
        assert_ne!(s.after, s.before, "back at another address");
        assert!(
            s.said <= Duration::from_secs(2),
            "said gone within 2 s: {s:?}"
        );
        assert!(
            s.reconnected + s.first <= Duration::from_secs(10),
            "streaming again within 10 s of its device's coming back: {s:?}"
        );
        assert_eq!(
            camera.config(),
            configured(camera.config()),
            "set as it was"
        );
    });
}

/// The camera's device, at `address` on bus 2, as recorded.
fn at(address: u32) -> tetera_tucsen::sdk::UsbAddress {
    tetera_tucsen::sdk::UsbAddress { bus: 2, address }
}
