//! A saved frame developed (P4.08b), on a real store: each part of its calibration used where
//! there is one and left out where there is none, against the arithmetic by hand; frames that
//! aren't raw as they are; and what isn't there refused.

use super::*;
use crate::tests::{Scratch, shared};
use serde_json::{Value as Json, json};
use std::time::Duration;
use tetera_core::PixelFormat;
use tetera_core::frame::format::{BayerPattern, Binning};
use tetera_imaging::{MasterDark, MosaicLayout};
use tetera_store::calibration::Measurement;
use tetera_store::{DatasetInfo, Samples};

const SIZE: [u32; 2] = [16, 12];

struct Bench {
    store: Store,
    calibrations: Calibrations,
    registry: Registry,
    compute: Compute,
    _scratch: Scratch,
}

fn bench() -> Bench {
    let scratch = Scratch::new();
    let root = scratch.0.join("data");
    let store = Store::open(&root).unwrap();
    store.create_project("p").unwrap();
    Bench {
        calibrations: Calibrations::open(&root, &root.join("tetera.db")).unwrap(),
        store,
        registry: Registry::stock(),
        compute: Compute::cpu_only().unwrap(),
        _scratch: scratch,
    }
}

impl Bench {
    /// A dataset of `frames` in `format`, naming 10×'s calibration `version`, if any.
    fn saved(
        &self,
        format: PixelFormat,
        version: Option<u32>,
        frames: Vec<Samples>,
    ) -> DatasetInfo {
        let calibration = version.map(|v| json!({ "objective": "10x", "version": v }));
        let spec = DatasetSpec {
            name: "frames".into(),
            kind: "capture".into(),
            format,
            width: SIZE[0],
            height: SIZE[1],
            frames: frames.len() as u64,
            pixel_size_um: 0.65,
            interval_s: 0.0,
            z_step_um: None,
            instrument: json!({ "instrument": { "calibration": calibration } }),
        };
        let mut writer = self.store.create_dataset("p", spec).unwrap();
        for samples in frames {
            let meta = FrameMeta {
                exposure: Duration::from_millis(20),
                gain: 2.0,
                ..FrameMeta::default()
            };
            writer.append_samples(samples, meta).unwrap();
        }
        writer.finish().unwrap()
    }

    fn developed(&self, id: &str, index: u64) -> Result<Region> {
        let rig = Darkroom {
            store: &self.store,
            calibrations: Some(&self.calibrations),
            registry: &self.registry,
            compute: &self.compute,
        };
        develop(rig, id, index)
    }

    /// The one colour that frame 0 of `id` is developed as, all over.
    fn colour(&self, id: &str) -> [u8; 3] {
        let region = self.developed(id, 0).unwrap();
        assert_eq!((region.size, region.channels), (SIZE, 3));
        let Pixels::U8(samples) = &region.planes else {
            panic!("{:?}", region.planes);
        };
        let planes: Vec<&[u8]> = samples.chunks(samples.len() / 3).collect();
        let first = [0, 1, 2].map(|c| planes[c][0]);
        for (c, plane) in planes.iter().enumerate() {
            let off = plane.iter().find(|v| v.abs_diff(first[c]) > 1);
            assert_eq!(off, None, "channel {c}, of {}", first[c]);
        }
        first
    }

    fn record(&self, measured: Measurement) -> u32 {
        self.calibrations.record("10x", measured).unwrap().version
    }
}

fn layout([width, height]: [u32; 2], significant_bits: u8) -> MosaicLayout {
    MosaicLayout {
        width,
        height,
        pattern: BayerPattern::Rggb,
        significant_bits,
    }
}

fn bayer() -> PixelFormat {
    PixelFormat::bayer16(BayerPattern::Rggb, 12).unwrap()
}

fn even(level: u16) -> Samples {
    Samples::U16(vec![level; (SIZE[0] * SIZE[1]) as usize])
}

/// A master dark of `level`, for the frames' settings but an exposure of `ms`.
fn dark(level: u16, ms: u64) -> Measurement {
    let dark = MasterDark {
        exposure: Duration::from_millis(ms),
        gain: 2.0,
        mode: 0,
        binning: Binning::default(),
        mosaic: Mosaic::new(layout(SIZE, 12), vec![level; (SIZE[0] * SIZE[1]) as usize]).unwrap(),
    };
    Measurement::Darks(vec![(dark, Json::Null)])
}

/// `linear`, 0 to 1, as sRGB shows it in 8 bits (IEC 61966-2-1).
fn srgb(linear: f64) -> u8 {
    let shown = if linear <= 0.003_130_8 {
        12.92 * linear
    } else {
        1.055 * linear.powf(1.0 / 2.4) - 0.055
    };
    (shown * 255.0).round() as u8
}

/// `got` is `wanted` within one level, which the pipeline's floats may round.
fn close(got: [u8; 3], wanted: [f64; 3]) {
    let wanted = wanted.map(srgb);
    let off = [0, 1, 2].map(|c| got[c].abs_diff(wanted[c]));
    assert!(off.iter().all(|v| *v <= 1), "{got:?}, not {wanted:?}");
}

#[test]
fn a_raw_frame_takes_what_its_calibration_has_and_goes_without_the_rest() {
    let _cpu = shared();
    let b = bench();
    let level = |v: f64| [v / 4_095.0; 3];
    // None named: demosaicked and shown, no more.
    let none = b.saved(bayer(), None, vec![even(1_064)]);
    close(b.colour(&none.id), level(1_064.0));
    // One named that isn't here, as of a dataset brought from elsewhere: the same.
    let elsewhere = b.saved(bayer(), Some(7), vec![even(1_064)]);
    close(b.colour(&elsewhere.id), level(1_064.0));
    // A dark for its settings, and no flat.
    let version = b.record(dark(64, 20));
    let darkened = b.saved(bayer(), Some(version), vec![even(1_064)]);
    close(b.colour(&darkened.id), level(1_000.0));
    // A flat too, twice as bright on the left: a frame as uneven is even.
    let uneven = |dark: u16, left: u16| {
        let at = |i: u32| {
            dark + if i % SIZE[0] < SIZE[0] / 2 {
                left
            } else {
                left / 2
            }
        };
        (0..SIZE[0] * SIZE[1]).map(at).collect::<Vec<u16>>()
    };
    let flat = Mosaic::new(layout(SIZE, 12), uneven(0, 3_000)).unwrap();
    let version = b.record(Measurement::Flat(flat, Json::Null));
    let evened = b.saved(
        bayer(),
        Some(version),
        vec![Samples::U16(uneven(64, 1_200))],
    );
    // The flat's mean is 2,250, so its two halves give 1,200 / (3,000 / 2,250) = 900.
    close(b.colour(&evened.id), level(900.0));
    // The colours: balanced, then through the matrix, which here takes a tenth of green from red.
    let version = b.record(Measurement::Colour {
        white_balance: [2.0, 1.0, 1.5],
        ccm: [[1.0, -0.1, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        error: 1.0,
        report: Json::Null,
    });
    let coloured = b.saved(
        bayer(),
        Some(version),
        vec![Samples::U16(uneven(64, 1_200))],
    );
    let v = 900.0 / 4_095.0;
    close(b.colour(&coloured.id), [2.0 * v - 0.1 * v, v, 1.5 * v]);
}

#[test]
fn a_master_that_isnt_for_the_frames_is_left_out() {
    let _cpu = shared();
    let b = bench();
    // A dark at another exposure, and a flat of another size.
    b.record(dark(500, 40));
    let small = Mosaic::new(layout([6, 4], 12), vec![100; 24]).unwrap();
    let version = b.record(Measurement::Flat(small, Json::Null));
    let id = b.saved(bayer(), Some(version), vec![even(1_064)]).id;
    close(b.colour(&id), [1_064.0 / 4_095.0; 3]);
}

#[test]
fn a_flat_is_taken_though_there_is_no_dark_for_the_frames() {
    let _cpu = shared();
    let b = bench();
    // A dark at another exposure, left out; and a flat of the frames' size, twice as bright on the
    // left, taken all the same.
    b.record(dark(500, 40));
    let halves = |left: u16| {
        let at = |i: u32| {
            if i % SIZE[0] < SIZE[0] / 2 {
                left
            } else {
                left / 2
            }
        };
        (0..SIZE[0] * SIZE[1]).map(at).collect::<Vec<u16>>()
    };
    let flat = Mosaic::new(layout(SIZE, 12), halves(3_000)).unwrap();
    let version = b.record(Measurement::Flat(flat, Json::Null));
    let id = b
        .saved(bayer(), Some(version), vec![Samples::U16(halves(1_200))])
        .id;
    // The flat's mean is 2,250: 1,200 / (3,000 / 2,250) = 600 / (1,500 / 2,250) = 900.
    close(b.colour(&id), [900.0 / 4_095.0; 3]);
}

#[test]
fn a_calibration_that_cant_be_read_is_an_error_not_left_out() {
    let _cpu = shared();
    let b = bench();
    let version = b.record(dark(64, 20));
    let id = b.saved(bayer(), Some(version), vec![even(1_064)]).id;
    // The dark's file cut short: not missing, but wrong, which the viewer doesn't hide.
    let dir = b._scratch.0.join(format!("data/calibration/10x/{version}"));
    let file = std::fs::read_dir(&dir)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .find(|path| path.extension().is_some_and(|e| e == "raw"))
        .expect("the dark's file");
    let bytes = std::fs::read(&file).unwrap();
    std::fs::write(&file, &bytes[..bytes.len() / 2]).unwrap();
    let e = b.developed(&id, 0).unwrap_err();
    assert_ne!(e.kind(), ErrorKind::NotFound, "{e}");
}

#[test]
fn white_is_the_most_a_raw_frames_bits_hold() {
    let _cpu = shared();
    let b = bench();
    let eight = PixelFormat::Bayer8 {
        pattern: BayerPattern::Rggb,
    };
    let n = (SIZE[0] * SIZE[1]) as usize;
    let frames = [255, 51].map(|v| Samples::U8(vec![v; n])).to_vec();
    let id = b.saved(eight, None, frames).id;
    assert_eq!(b.colour(&id), [255; 3]);
    // Its second frame, not its first.
    let Pixels::U8(second) = b.developed(&id, 1).unwrap().planes else {
        panic!("8 bits");
    };
    assert!(second.iter().all(|v| v.abs_diff(srgb(0.2)) <= 1));
}

#[test]
fn a_frame_that_isnt_raw_is_as_it_is_a_plane_for_each_channel() {
    let b = bench();
    let n = SIZE[0] * SIZE[1];
    let rgb: Vec<u8> = (0..n).flat_map(|i| [i as u8, 7, 255 - i as u8]).collect();
    let id = b.saved(PixelFormat::Rgb8, None, vec![Samples::U8(rgb)]).id;
    let planes = (0..n)
        .map(|i| i as u8)
        .chain((0..n).map(|_| 7))
        .chain((0..n).map(|i| 255 - i as u8));
    assert_eq!(
        b.developed(&id, 0).unwrap(),
        Region {
            size: SIZE,
            channels: 3,
            planes: Pixels::U8(planes.collect()),
        }
    );
    let grey: Vec<u16> = (0..n).map(|i| 300 * i as u16).collect();
    let saved = Samples::U16(grey.clone());
    let id = b.saved(PixelFormat::Mono16, None, vec![saved]).id;
    let region = b.developed(&id, 0).unwrap();
    assert_eq!((region.channels, region.planes), (1, Pixels::U16(grey)));
}

#[test]
fn a_frame_or_a_dataset_that_isnt_there_is_not_found() {
    let b = bench();
    let id = b.saved(bayer(), None, vec![even(1), even(2)]).id;
    let why = b.developed(&id, 2).unwrap_err();
    assert_eq!(why.kind(), ErrorKind::NotFound);
    assert_eq!(
        why.message(),
        format!("dataset {id} has 2 frames, from 0: there is no frame 2")
    );
    let why = b.developed("nothing", 0).unwrap_err();
    assert_eq!(why.kind(), ErrorKind::NotFound);
}
