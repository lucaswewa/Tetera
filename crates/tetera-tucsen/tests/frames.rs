//! Frames from the camera (P5.03b), with `TETERA_TUCSEN=1`: `tetera-hal`'s contract for a
//! camera, each check on a camera opened for it; a stop during a long exposure; and the
//! contract's checks on one camera, recorded and played back. And the crate's session of the
//! contract, played back without it.

mod common;

use common::{Scratch, camera, enabled, within};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tetera_hal::camera::{Camera, CameraConfig, CameraEvent};
use tetera_hal::contract::camera::{self as contract, channel_sink};
use tetera_tucsen::driver::Tucsen;
use tetera_tucsen::kit::Kit;
use tetera_tucsen::sdk::{self, Sdk};
use tetera_tucsen::session::{Recorder, Replay};

/// The contract's checks, each on the one `camera`, as a session of one open holds them: the
/// same checks as `contract::camera::all`, which opens a camera for each.
fn every_check(camera: &dyn Camera) {
    contract::capabilities_are_sound(camera);
    contract::configurations_round_trip(camera);
    contract::bad_configurations_are_refused(camera);
    contract::a_snap_is_the_configured_frame(camera);
    contract::a_stream_runs_in_order_and_stops_dead(camera);
    contract::stopping_a_camera_not_streaming_does_nothing(camera);
    contract::a_software_trigger_gives_one_frame_each(camera);
}

/// The kit, its profile in `scratch`.
fn kit(scratch: &Scratch) -> Arc<Kit> {
    Kit::shared(&sdk::locate_from_env().unwrap(), &scratch.0).unwrap()
}

#[test]
fn the_contract_holds_on_the_camera() {
    if !enabled() {
        return;
    }
    let _camera = camera();
    within(|| {
        let scratch = Scratch::new("contract");
        let kit: Arc<dyn Sdk> = kit(&scratch);
        contract::all(&|| Box::new(Tucsen::open(kit.clone(), 0).unwrap()));
    });
}

#[test]
fn a_stop_ends_a_long_exposure_on_the_camera() {
    if !enabled() {
        return;
    }
    let _camera = camera();
    within(|| {
        let scratch = Scratch::new("long");
        let camera = Tucsen::open(kit(&scratch), 0).unwrap();
        let config = CameraConfig {
            mode: 2,
            bit_depth: 8,
            exposure: Duration::from_secs(3),
            ..camera.config()
        };
        camera.configure(&config).unwrap();
        let events = camera.subscribe();
        // Stopped before a frame comes: the SDK's wait holds for 3 s, whatever its timeout.
        let (sink, frames) = channel_sink();
        camera.start(sink).unwrap();
        let began = Instant::now();
        Camera::stop(&camera).unwrap();
        let took = began.elapsed();
        assert!(took < Duration::from_secs(1), "the stop took {took:?}");
        assert!(frames.try_recv().is_err());
        // Stopped during the second frame's exposure, the first come.
        let (sink, frames) = channel_sink();
        camera.start(sink).unwrap();
        frames.recv_timeout(Duration::from_secs(10)).unwrap();
        let began = Instant::now();
        Camera::stop(&camera).unwrap();
        let took = began.elapsed();
        assert!(took < Duration::from_secs(1), "the stop took {took:?}");
        let seen: Vec<CameraEvent> = events.try_iter().collect();
        assert_eq!(
            seen,
            [
                CameraEvent::Started,
                CameraEvent::Stopped,
                CameraEvent::Started,
                CameraEvent::Stopped
            ]
        );
        // And it streams again, at once.
        camera
            .configure(&CameraConfig {
                exposure: Duration::from_millis(1),
                ..config
            })
            .unwrap();
        let (sink, frames) = channel_sink();
        camera.start(sink).unwrap();
        frames.recv_timeout(Duration::from_secs(10)).unwrap();
        Camera::stop(&camera).unwrap();
    });
}

#[test]
fn the_contracts_checks_recorded_on_the_camera_replay_without_it() {
    if !enabled() {
        return;
    }
    let _camera = camera();
    within(|| {
        let scratch = Scratch::new("contract-recorded");
        let dir = sdk::locate_from_env().unwrap();
        let recorder = Arc::new(Recorder::new(
            kit(&scratch),
            sdk::version(&dir),
            "the HAL's contract, each check on the camera",
            Vec::new(),
        ));
        let camera = Tucsen::open(recorder.clone(), 0).unwrap();
        every_check(&camera);
        drop(camera);
        let replay = Arc::new(Replay::parse(&recorder.text()).unwrap());
        let camera = Tucsen::open(replay.clone(), 0).unwrap();
        every_check(&camera);
        drop(camera);
        assert!(replay.finished(), "every call made, and none more");
    });
}

#[test]
fn the_crates_contract_session_replays_through_the_checks() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/sessions/contract.jsonl");
    let replay = Arc::new(Replay::load(&path).unwrap());
    let camera = Tucsen::open(replay.clone(), 0).unwrap();
    every_check(&camera);
    drop(camera);
    assert!(replay.finished(), "every call made, and none more");
}
