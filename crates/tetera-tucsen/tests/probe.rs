//! The SDK and the probe on the camera, with `TETERA_TUCSEN=1`, the kit under `~/sdk/tucam` or
//! where `TETERA_TUCSEN_SDK` says; and the crate's session played back, without it.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tetera_core::ErrorKind;
use tetera_tucsen::kit::Kit;
use tetera_tucsen::probe::{self, Options, Settings};
use tetera_tucsen::sdk::{self, Format, Roi, Sdk, capability, info, property};
use tetera_tucsen::session::{self, Recorder, Replay};

/// A folder of the test's own for the SDK's files, removed when it drops.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

impl Scratch {
    fn new(name: &str) -> Scratch {
        let dir = std::env::temp_dir().join(format!("tetera-tucsen-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }
}

/// Whether the camera's tests run; if not, says so.
fn enabled() -> bool {
    let on = tetera_tucsen::tests_enabled();
    if !on {
        eprintln!("skipped: set TETERA_TUCSEN=1, with the camera attached, to run it");
    }
    on
}

/// How long a camera test may take: the probe's, the longest, takes about 10 s.
const LIMIT: Duration = Duration::from_secs(120);

/// Runs a camera test's `body` on a thread of its own, and fails it if it isn't done within
/// [`LIMIT`]. When the camera stops sending, the SDK's wait for a frame blocks for ever,
/// whatever its timeout (P5.03a), and the test would hold the gate as long.
fn within(body: impl FnOnce() + Send + 'static) {
    let (done, finished) = std::sync::mpsc::channel();
    let test = std::thread::current()
        .name()
        .unwrap_or("a camera test")
        .to_string();
    let thread = std::thread::Builder::new()
        .name(test.clone())
        .spawn(move || {
            body();
            let _ = done.send(());
        })
        .unwrap();
    match finished.recv_timeout(LIMIT) {
        Ok(()) => thread.join().unwrap(),
        Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
            if let Err(panic) = thread.join() {
                std::panic::resume_unwind(panic);
            }
        }
        Err(std::sync::mpsc::RecvTimeoutError::Timeout) => panic!(
            "{test} wasn't done in {} s: is the camera sending frames? The SDK's wait blocks \
             for ever when it stops; unplug it and plug it back in",
            LIMIT.as_secs()
        ),
    }
}

/// The camera, held: it opens in one process at a time, so a run of this test waits for
/// another's to let it go (the gate's stress runs each test binary three at once).
fn camera() -> std::fs::File {
    let path = std::env::temp_dir().join("tetera-tucsen-camera.lock");
    let file = std::fs::File::create(&path).unwrap();
    file.lock().unwrap();
    file
}

#[test]
fn the_probe_runs_on_the_camera_and_the_sdk_opens_it_again() {
    if !enabled() {
        return;
    }
    let _camera = camera();
    within(|| {
        let scratch = Scratch::new("probe");
        let dir = sdk::locate_from_env().unwrap();
        let kit = Kit::shared(&dir, &scratch.0).unwrap();
        assert_eq!(kit.cameras(), 1);
        assert_eq!(
            kit.open(1).unwrap_err().kind(),
            ErrorKind::NotFound,
            "one camera"
        );

        let camera = kit.open(0).unwrap();
        assert_eq!(kit.info(camera, info::VENDOR).unwrap().0, 0x5453);
        assert_eq!(kit.info(camera, info::PRODUCT).unwrap().0, 0xec0b);
        let (_, version) = kit.info(camera, info::VERSION_API).unwrap();
        assert!(
            !version.contains('\0'),
            "the text ends at its NUL: {version:?}"
        );
        let modes = kit
            .capability_range(camera, capability::RESOLUTION)
            .unwrap();
        assert_eq!((modes.min, modes.max), (0, 2));
        let depths = kit.capability_range(camera, capability::BIT_DEPTH).unwrap();
        assert_eq!((depths.min, depths.max), (8, 16));
        kit.set_capability(camera, capability::RESOLUTION, 2)
            .unwrap();
        assert_eq!(kit.capability(camera, capability::RESOLUTION).unwrap(), 2);
        kit.set_capability(camera, capability::AUTO_EXPOSURE, 0)
            .unwrap();
        let exposure = kit
            .property_range(camera, property::EXPOSURE_MS, 0)
            .unwrap();
        assert!(exposure.min < 1.0 && exposure.max > 1_000.0, "{exposure:?}");
        kit.set_property(camera, property::EXPOSURE_MS, 0, 2.0)
            .unwrap();
        let set = kit.property(camera, property::EXPOSURE_MS, 0).unwrap();
        assert!((set - 2.0).abs() <= exposure.step, "{set}");
        let red = kit.property(camera, property::CHANNEL_GAIN, 1).unwrap();
        assert!((0.0..=1366.0).contains(&red), "{red}");
        let blue = kit
            .property_range(camera, property::CHANNEL_GAIN, 3)
            .unwrap();
        assert_eq!((blue.id(), blue.channel(), blue.max), (0x0C, 3, 1366.0));
        let text = kit
            .capability_text(camera, capability::RESOLUTION, 2)
            .unwrap();
        assert_eq!(text, "1824x1216");
        // Off, the region is the mode's whole frame: mode 2's, set above.
        let whole = kit.roi(camera).unwrap();
        assert_eq!((whole.enabled, whole.width, whole.height), (0, 1824, 1216));

        // Mode 1 at 16 bits, then mode 2 at 8: each capture stopped before the next starts.
        let wide = Settings {
            mode: 1,
            bits: 16,
            duration: Duration::from_secs(1),
            ..Settings::default()
        };
        let report = probe::run(kit.as_ref(), camera, &wide).unwrap();
        eprintln!("{report}");
        assert_eq!(report.size, (2736, 1824));
        let frames = report.intervals.as_ref().expect("frames came").frames as u64;
        assert_eq!(
            report.bytes,
            frames * 2736 * 1824 * 2,
            "16 bits, two bytes a sample"
        );
        let settings = Settings {
            duration: Duration::from_secs(2),
            ..Settings::default()
        };
        let report = probe::run(kit.as_ref(), camera, &settings).unwrap();
        eprintln!("{report}");
        assert_eq!(report.size, (1824, 1216));
        let intervals = report.intervals.as_ref().expect("frames came");
        // Q103's line: at least 95% of the rate on Windows, 67.26 fps. A single late frame may
        // count as a gap, as on Windows, so gaps aren't asserted here.
        assert!(intervals.rate > 0.95 * 67.26, "{report}");
        assert_eq!(report.broken, 0, "{report}");
        assert!(report.lowest_green.is_some_and(|g| g > 0.5), "{report}");
        kit.start(camera, Format::Rgb888).unwrap();
        let e = kit.start(camera, Format::Rgb888).unwrap_err();
        assert_eq!(e.kind(), ErrorKind::Busy, "one capture at a time");
        let mut lent = (0, 0);
        kit.wait(camera, 3_000, &mut |frame, data| {
            lent = (frame.channels, data.len())
        })
        .unwrap();
        assert_eq!(lent, (3, 1824 * 1216 * 3));
        kit.stop(camera).unwrap();
        let e = kit.wait(camera, 100, &mut |_, _| {}).unwrap_err();
        assert_eq!(e.kind(), ErrorKind::InvalidArgument, "stopped, no frame");

        // A region read out, set before a capture: read back, and its frames its size. Then the
        // whole sensor again, as the SDK may remember it for the next open.
        let region = Roi {
            enabled: 1,
            x: 0,
            y: 0,
            width: 912,
            height: 608,
        };
        kit.set_roi(camera, region).unwrap();
        let read = kit.roi(camera);
        kit.start(camera, Format::Raw).unwrap();
        let mut size = (0, 0);
        let waited = kit.wait(camera, 3_000, &mut |frame, _| {
            size = (frame.width, frame.height)
        });
        kit.stop(camera).unwrap();
        kit.set_roi(camera, whole).unwrap();
        eprintln!("the region set {region:?}, read {read:?}, its frames {size:?}");
        waited.unwrap();
        assert_eq!(read.unwrap(), region);
        assert_eq!(size, (912, 608));
        assert_eq!(kit.roi(camera).unwrap(), whole);

        // Closed, the camera opens again, by a new number; the SDK closed, it opens again.
        kit.close(camera).unwrap();
        assert_eq!(
            kit.info(camera, info::VENDOR).unwrap_err().kind(),
            ErrorKind::InvalidArgument
        );
        let again = kit.open(0).unwrap();
        assert_ne!(again, camera);
        assert!(tetera_tucsen::kit::initialised());
        drop(kit);
        assert!(
            !tetera_tucsen::kit::initialised(),
            "the last user closed it"
        );
        let kit = Kit::shared(&dir, &scratch.0).unwrap();
        let camera = kit.open(0).unwrap();
        assert_eq!(kit.info(camera, info::VENDOR).unwrap().0, 0x5453);
    });
}

#[test]
fn the_sdk_is_one_a_process_and_its_camera_one_at_a_time() {
    if !enabled() {
        return;
    }
    let _camera = camera();
    within(|| {
        let scratch = Scratch::new("one");
        let dir = sdk::locate_from_env().unwrap();
        let kit = Kit::shared(&dir, &scratch.0).unwrap();
        let same = Kit::shared(&dir, &scratch.0).unwrap();
        assert!(Arc::ptr_eq(&kit, &same), "one SDK, shared");
        let camera = kit.open(0).unwrap();
        let e = same.open(0).unwrap_err();
        assert_eq!(e.kind(), ErrorKind::Busy);
        assert!(e.message().contains("open already"), "{e}");
        // The same kit by another folder: the process has one loaded already.
        let elsewhere = scratch.0.join("sdk");
        std::fs::create_dir_all(&elsewhere).unwrap();
        for name in [sdk::LIBRARY, sdk::GRABBER] {
            let _ = std::fs::remove_file(elsewhere.join(name));
            std::os::unix::fs::symlink(dir.join(name), elsewhere.join(name)).unwrap();
        }
        let e = Kit::shared(&elsewhere, &scratch.0).err().unwrap();
        assert_eq!(e.kind(), ErrorKind::Busy);
        assert!(e.message().contains("loaded Tucsen's SDK from"), "{e}");
        drop(same);
        // One user left: the camera still answers.
        assert_eq!(kit.info(camera, info::VENDOR).unwrap().0, 0x5453);
    });
}

/// The probe's calls: the camera described, and `frames` frames of `settings`; the camera
/// closed after.
fn probed(sdk: &dyn Sdk, settings: &Settings) -> (Vec<String>, probe::Report) {
    let camera = sdk.open(0).unwrap();
    let described = probe::describe(sdk, camera).unwrap();
    let report = probe::run(sdk, camera, settings).unwrap();
    sdk.close(camera).unwrap();
    (described, report)
}

#[test]
fn a_session_recorded_on_the_camera_replays_its_calls_and_answers() {
    if !enabled() {
        return;
    }
    let _camera = camera();
    within(|| {
        let scratch = Scratch::new("record");
        let dir = sdk::locate_from_env().unwrap();
        let kit = Kit::shared(&dir, &scratch.0).unwrap();
        let args: Vec<String> = ["--frames", "30"].map(String::from).to_vec();
        let settings = Options::parse(&args).unwrap().settings;
        let recorder = Recorder::new(kit, sdk::version(&dir), "the probe", args.clone());
        let (described, report) = probed(&recorder, &settings);
        eprintln!("{}\n{report}", described.join("\n"));
        let text = recorder.text();

        let replay = Arc::new(Replay::parse(&text).unwrap());
        assert_eq!(replay.frames(), 30);
        let again = Recorder::new(replay.clone(), sdk::version(&dir), "the probe", args);
        let (replayed, replayed_report) = probed(&again, &settings);
        assert!(replay.finished());
        session::compare(&text, &again.text()).unwrap();
        assert_eq!(replayed, described);
        assert_eq!(replayed_report.size, report.size);
        assert_eq!(replayed_report.bytes, report.bytes);
        assert_eq!(replayed_report.broken, 0);
        // Paced as it came: the replay's rate is the camera's, within a tenth.
        let (rate, replayed_rate) = (
            report.intervals.unwrap().rate,
            replayed_report.intervals.unwrap().rate,
        );
        assert!(
            (replayed_rate - rate).abs() < 0.1 * rate,
            "{replayed_rate} for {rate}"
        );
    });
}

/// The crate's session: the probe, recorded on the camera.
fn kept() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/sessions/probe.jsonl")
}

#[test]
fn the_crates_session_replays_through_the_probe() {
    let replay = Arc::new(Replay::load(&kept()).unwrap());
    let header = replay.header().clone();
    assert_eq!(header.kit.as_deref(), Some(tetera_tucsen::sdk::MIN_VERSION));
    let options = Options::parse(&header.args).unwrap();
    let again = Recorder::new(
        replay.clone(),
        header.kit.clone(),
        header.about,
        header.args,
    );
    let (described, report) = probed(&again, &options.settings);
    assert!(replay.finished(), "every call the session holds was made");
    session::compare(&std::fs::read_to_string(kept()).unwrap(), &again.text()).unwrap();
    eprintln!("{}\n{report}", described.join("\n"));
    assert!(described[0].starts_with("The camera: 5453:ec0b on a bus of 0x310"));
    assert_eq!(report.size, (1824, 1216));
    assert_eq!(report.broken, 0);
    let frames = report.intervals.as_ref().unwrap().frames;
    assert_eq!(frames, replay.frames(), "{report}");
}
