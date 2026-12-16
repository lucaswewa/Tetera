//! The SDK and the probe on the camera, with `TETERA_TUCSEN=1` and `TETERA_TUCSEN_SDK` naming
//! the kit.

use std::path::PathBuf;
use std::time::Duration;
use tetera_tucsen::probe::{self, Settings};
use tetera_tucsen::sdk::{self, Format, Sdk, capability, info, property};

/// A folder of the test's own for the SDK's files, removed when it drops.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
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
    if !tetera_tucsen::tests_enabled() {
        eprintln!("skipped: set TETERA_TUCSEN=1, with the camera attached, to run it");
        return;
    }
    let _camera = camera();
    let scratch =
        Scratch(std::env::temp_dir().join(format!("tetera-tucsen-probe-{}", std::process::id())));
    std::fs::create_dir_all(&scratch.0).unwrap();
    let dir = sdk::sdk_dir(std::env::var_os(sdk::SDK_VAR)).unwrap();
    let sdk = Sdk::load(&dir, &scratch.0).unwrap();
    assert_eq!(sdk.cameras(), 1);
    assert!(sdk.open(1).is_err(), "one camera, so no second");

    let mut device = sdk.open(0).unwrap();
    assert_eq!(device.info(info::VENDOR).unwrap().0, 0x5453);
    assert_eq!(device.info(info::PRODUCT).unwrap().0, 0xec0b);
    let (_, version) = device.info(info::VERSION_API).unwrap();
    assert!(
        !version.contains('\0'),
        "the text ends at its NUL: {version:?}"
    );
    let modes = device.capability_range(capability::RESOLUTION).unwrap();
    assert_eq!((modes.min, modes.max), (0, 2));
    let depths = device.capability_range(capability::BIT_DEPTH).unwrap();
    assert_eq!((depths.min, depths.max), (8, 16));
    device.set_capability(capability::RESOLUTION, 2).unwrap();
    assert_eq!(device.capability(capability::RESOLUTION).unwrap(), 2);
    device.set_capability(capability::AUTO_EXPOSURE, 0).unwrap();
    let exposure = device.property_range(property::EXPOSURE_MS).unwrap();
    assert!(exposure.min < 1.0 && exposure.max > 1_000.0, "{exposure:?}");
    device.set_property(property::EXPOSURE_MS, 2.0).unwrap();
    let set = device.property(property::EXPOSURE_MS).unwrap();
    assert!((set - 2.0).abs() <= exposure.step, "{set}");

    // Mode 1 at 16 bits, then mode 2 at 8: each capture stopped before the next starts.
    let wide = Settings {
        mode: 1,
        bits: 16,
        duration: Duration::from_secs(1),
        ..Settings::default()
    };
    let report = probe::run(&mut device, &wide).unwrap();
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
    let report = probe::run(&mut device, &settings).unwrap();
    eprintln!("{report}");
    assert_eq!(report.size, (1824, 1216));
    let intervals = report.intervals.as_ref().expect("frames came");
    // Q103's line: at least 95% of the rate on Windows, 67.26 fps. A single late frame may
    // count as a gap, as on Windows, so gaps aren't asserted here.
    assert!(intervals.rate > 0.95 * 67.26, "{report}");
    assert_eq!(report.broken, 0, "{report}");
    assert!(report.lowest_green.is_some_and(|g| g > 0.5), "{report}");
    let mut capture = device.start(Format::Rgb888).unwrap();
    let frame = capture.wait(3_000).unwrap();
    assert_eq!((frame.channels, frame.data.len()), (3, 1824 * 1216 * 3));
    drop(capture);

    // Closed, the camera opens again; the SDK unloaded, it loads again.
    drop(device);
    drop(sdk.open(0).unwrap());
    drop(sdk);
    let sdk = Sdk::load(&dir, &scratch.0).unwrap();
    let mut device = sdk.open(0).unwrap();
    assert_eq!(device.info(info::VENDOR).unwrap().0, 0x5453);
}
