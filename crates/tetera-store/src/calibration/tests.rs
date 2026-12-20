//! Calibration sets: versions made by each routine's result, their other parts kept; the
//! current version, chosen and not; darks replaced by configuration; masters read back; and
//! the sets surviving the store's reopening.

use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

/// A folder of the test's own, removed when it drops.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "tetera-calibration-test-{}-{n}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn open(&self) -> Calibrations {
        Calibrations::open(&self.0, &self.0.join("tetera.db")).unwrap()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn mosaic(width: u32, height: u32, base: u16) -> Mosaic {
    let layout = MosaicLayout {
        width,
        height,
        pattern: BayerPattern::Rggb,
        significant_bits: 12,
    };
    Mosaic::new(
        layout,
        (0..width * height).map(|k| base + (k % 7) as u16).collect(),
    )
    .unwrap()
}

fn dark(mode: u32, ms: u64, base: u16) -> MasterDark {
    MasterDark {
        exposure: Duration::from_millis(ms),
        gain: 1.0,
        mode,
        binning: Binning::default(),
        mosaic: mosaic(8, 6, base),
    }
}

fn geometry(pixel_um: f64) -> Measurement {
    Measurement::Geometry {
        pixel_um,
        angle_deg: 0.6,
        camera_to_stage: [[pixel_um, 0.0], [0.0, pixel_um]],
        checkerboard: None,
        report: serde_json::json!({"residual_px": 0.01}),
    }
}

#[test]
fn each_measurement_makes_the_next_version_keeping_the_rest() {
    let scratch = Scratch::new();
    let sets = scratch.open();
    assert_eq!(sets.current("10x").unwrap(), None, "none before the first");
    let v1 = sets
        .record(
            "10x",
            Measurement::Darks(vec![
                (dark(1, 5, 100), serde_json::json!({"hot": 3})),
                (dark(0, 5, 200), serde_json::json!({"hot": 4})),
            ]),
        )
        .unwrap();
    assert_eq!((v1.version, v1.darks.len()), (1, 2));
    assert_eq!(v1.darks[0].measured.report["hot"], 3);
    let v2 = sets
        .record(
            "10x",
            Measurement::Flat(mosaic(8, 6, 900), serde_json::json!({})),
        )
        .unwrap();
    assert_eq!(v2.version, 2);
    assert_eq!(
        v2.darks, v1.darks,
        "the darks kept, their files version 1's"
    );
    assert_eq!(v2.flat.as_ref().unwrap().file.version, 2);
    let v3 = sets.record("10x", geometry(0.2429)).unwrap();
    let v4 = sets
        .record(
            "10x",
            Measurement::Colour {
                white_balance: [1.04, 1.0, 2.26],
                ccm: [
                    [1.16, -0.15, -0.01],
                    [-0.15, 1.23, -0.08],
                    [-0.05, -0.46, 1.51],
                ],
                error: 0.15,
                report: serde_json::json!({}),
            },
        )
        .unwrap();
    assert_eq!(v4.version, 4);
    assert_eq!(
        (v4.flat.clone(), v4.geometry.clone()),
        (v2.flat.clone(), v3.geometry.clone())
    );
    assert_eq!(v4.colour.as_ref().unwrap().white_balance, [1.04, 1.0, 2.26]);
    // Another objective's are its own.
    let other = sets.record("20x", geometry(0.12)).unwrap();
    assert_eq!((other.version, other.darks.len()), (1, 0));
    assert_eq!(sets.sets(Some("10x")).unwrap().len(), 4);
    assert_eq!(sets.sets(None).unwrap().len(), 5);
    assert_eq!(sets.current("10x").unwrap().unwrap(), v4, "the newest");
    assert_eq!(sets.set("10x", 2).unwrap(), v2);
    assert!(sets.set("10x", 9).is_err());
}

#[test]
fn the_current_version_is_the_one_chosen_until_another_is_measured() {
    let scratch = Scratch::new();
    let sets = scratch.open();
    sets.record("10x", geometry(0.240)).unwrap();
    sets.record("10x", geometry(0.243)).unwrap();
    let chosen = sets.choose("10x", Some(1)).unwrap().unwrap();
    assert_eq!(chosen.version, 1);
    assert_eq!(sets.current("10x").unwrap().unwrap().version, 1);
    assert!(sets.choose("10x", Some(7)).is_err(), "no such version");
    assert_eq!(
        sets.current("10x").unwrap().unwrap().version,
        1,
        "still the one chosen"
    );
    // The newest again.
    assert_eq!(sets.choose("10x", None).unwrap().unwrap().version, 2);
    // Chosen, then measured: the new version is current.
    sets.choose("10x", Some(1)).unwrap();
    let v3 = sets.record("10x", geometry(0.2429)).unwrap();
    assert_eq!(sets.current("10x").unwrap().unwrap(), v3);
    // A version never changes once written: version 1 is as it was.
    let g = sets.set("10x", 1).unwrap().geometry.unwrap();
    assert_eq!(g.pixel_um, 0.240);
}

#[test]
fn a_dark_replaces_the_one_for_its_configuration_and_masters_read_back() {
    let scratch = Scratch::new();
    let sets = scratch.open();
    sets.record(
        "10x",
        Measurement::Darks(vec![
            (dark(1, 5, 100), serde_json::json!({})),
            (dark(0, 5, 200), serde_json::json!({})),
        ]),
    )
    .unwrap();
    // Mode 1 at 5 ms again, and at 20 ms: the first replaced, the second added.
    let v2 = sets
        .record(
            "10x",
            Measurement::Darks(vec![
                (dark(1, 5, 300), serde_json::json!({})),
                (dark(1, 20, 400), serde_json::json!({})),
            ]),
        )
        .unwrap();
    assert_eq!(v2.darks.len(), 3);
    let masters = sets.masters(&v2).unwrap();
    let mode1_5ms = masters
        .darks
        .darks()
        .iter()
        .find(|d| d.mode == 1 && d.exposure == Duration::from_millis(5))
        .unwrap();
    assert_eq!(mode1_5ms.mosaic, mosaic(8, 6, 300), "the new one");
    let mode0 = masters.darks.darks().iter().find(|d| d.mode == 0).unwrap();
    assert_eq!(mode0.mosaic, mosaic(8, 6, 200), "kept from version 1");
    assert_eq!(masters.flat, None);
    // Reopened: the same sets, and their masters.
    drop(sets);
    let again = scratch.open();
    assert_eq!(again.current("10x").unwrap().unwrap(), v2);
    assert_eq!(again.masters(&v2).unwrap(), masters);
    // A missing file is said.
    std::fs::remove_file(scratch.0.join("calibration/10x/1/master-1.raw")).unwrap();
    assert!(again.masters(&v2).is_err());
    // Within 2 % of an exposure is that exposure's: mode 0 at 5.05 ms replaces 5 ms's.
    let near = MasterDark {
        exposure: Duration::from_micros(5_050),
        ..dark(0, 5, 500)
    };
    let v3 = again
        .record(
            "10x",
            Measurement::Darks(vec![(near, serde_json::json!({}))]),
        )
        .unwrap();
    assert_eq!(v3.darks.len(), 3, "{:?}", v3.darks);
    assert!(
        v3.darks
            .iter()
            .any(|d| d.mode == 0 && (d.exposure_ms - 5.05).abs() < 1e-9)
    );
    // Mode 1 at 5 ms read at 8 bits, as the live view reads it, beside the 12-bit one: both
    // kept, as each is chosen for its own frames (P3.09a).
    let eight = MasterDark {
        mosaic: Mosaic::new(
            MosaicLayout {
                significant_bits: 8,
                ..*mosaic(8, 6, 0).layout()
            },
            vec![6; 48],
        )
        .unwrap(),
        ..dark(1, 5, 0)
    };
    let v4 = again
        .record(
            "10x",
            Measurement::Darks(vec![(eight, serde_json::json!({}))]),
        )
        .unwrap();
    assert_eq!(v4.darks.len(), 4, "{:?}", v4.darks);
    let masters = again.masters(&v4).unwrap();
    let mode1_5ms: Vec<u8> = masters
        .darks
        .darks()
        .iter()
        .filter(|d| d.mode == 1 && d.exposure == Duration::from_millis(5))
        .map(|d| d.mosaic.layout().significant_bits)
        .collect();
    assert_eq!(mode1_5ms, [12, 8]);
}

#[test]
fn an_objective_must_name_a_folder() {
    let scratch = Scratch::new();
    let sets = scratch.open();
    for bad in ["", "..", "../x", "a/b", ".hidden"] {
        assert!(sets.record(bad, geometry(0.24)).is_err(), "{bad:?}");
    }
    assert!(sets.record("10x_oil-1.4", geometry(0.24)).is_ok());
}
