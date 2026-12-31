//! Captures and scans straightened on the vibrating virtual camera, on the CPU, their ripples
//! against the simulator's truth; both datasets, and what each frame's metadata says; the frames
//! left as they came; and what a cancel leaves.

use super::*;
use crate::scan::tests::{Bench, FOCUS, at, bench, bench_of, request};
use crate::scan::{Pattern, ScanControl, scan};
use crate::tests::{alone, fake, shared};
use crate::{CaptureKind, CaptureRequest, Rig, capture};
use std::path::Path;
use tetera_core::frame::format::PixelFormat;
use tetera_core::{ErrorKind, StagePos, Um};
use tetera_hal::camera::Camera;
use tetera_hal::stage::Stage;
use tetera_sim::Vibration;
use tetera_store::FrameLogWriter;

/// As far as the microscope's (P5.06c), but at 34.5 Hz: 4.8 cycles down a frame, for which a
/// sensor this small has bands enough. The `straighten` example has the mains' 50 on a taller
/// one. Its phase steps by about 0.38 or −0.24 of a turn a frame, at 8 bits and at 12: however
/// many a busy machine loses between those seen, they aren't all in step with it.
const SHAKING: Vibration = Vibration {
    amplitude_um: [0.6, 0.35],
    frequency: 34.5,
    lag: 0.25,
};

/// An exposure, ms, that fills over half the counts, as a slide is taken.
const LIT: f64 = 25.0;

/// A virtual instrument over dense tissue, shaken or still.
fn dense(vibration: Option<Vibration>) -> Bench {
    bench_of(at(5_000.0, 8_000.0, FOCUS), (912, 608), vibration)
}

fn shaking() -> Bench {
    dense(Some(SHAKING))
}

fn rig<'a>(b: &'a Bench, camera: &'a dyn Camera, logs: &'a Path) -> Rig<'a> {
    Rig {
        camera,
        bus: &b.bus,
        store: &b.store,
        scratch: logs,
        live: None,
        pixel_size_um: 0.12,
        instrument: serde_json::json!({}),
    }
}

fn asked(kind: CaptureKind) -> CaptureRequest {
    CaptureRequest {
        project: "p".into(),
        name: "a capture".into(),
        kind,
        mode: None,
        bit_depth: None,
        exposure_ms: Some(LIT),
        straighten: true,
    }
}

fn going(_: f64, _: &str) -> Result<()> {
    Ok(())
}

/// How far `ripple` is off the simulator's own vibration through the frame of `meta`, 608 rows,
/// rms over them, over the vibration's.
fn off(ripple: &Ripple, meta: &FrameMeta) -> f64 {
    let line = meta.line_time.unwrap();
    let (mut wrong, mut all) = (0.0, 0.0);
    for r in 0..608 {
        let t = meta.midpoint().as_duration() + line * r;
        // At 20×, on sites of 2.4 µm.
        let truth = SHAKING.at(t.as_secs_f64()).map(|um| um * 20.0 / 2.4);
        let told = ripple.at(line, f64::from(r));
        wrong += (told[0] - truth[0]).powi(2) + (told[1] - truth[1]).powi(2);
        all += truth[0].powi(2) + truth[1].powi(2);
    }
    (wrong / all).sqrt()
}

/// A pair of datasets checked: named, the straightened its raw's; each frame the raw's, its rows
/// moved back by what its metadata says, within a fifth of the ripple, or as they were. The
/// reasons of those left.
fn checked(b: &Bench, info: &DatasetInfo, s: &Straightened) -> Vec<WhyLeft> {
    let (straight, raw) = (
        b.store.read(&info.id).unwrap(),
        b.store.read(&s.raw.id).unwrap(),
    );
    assert_eq!(s.raw.name, format!("{} (raw)", info.name));
    assert_eq!(
        (info.kind.as_str(), info.frames),
        (s.raw.kind.as_str(), s.raw.frames)
    );
    assert!(info.source.is_none(), "an ordinary dataset, not a result");
    assert_eq!(b.store.about(&info.id).unwrap().raw, Some(s.raw.id.clone()));
    assert_eq!(straight.metadata().raw, Some(s.raw.id.clone()));
    assert_eq!(b.store.about(&s.raw.id).unwrap().raw, None);
    let (mut left, mut wrong) = (Vec::new(), Vec::new());
    let frames = straight
        .metadata()
        .frames
        .iter()
        .zip(&raw.metadata().frames);
    for (i, (meta, raw_meta)) in frames.enumerate() {
        let i = i as u64;
        assert_eq!(raw_meta.straightened, None);
        let same = FrameMeta {
            straightened: None,
            ..meta.clone()
        };
        assert_eq!(same, *raw_meta);
        let (got, was) = (straight.read(i).unwrap(), raw.read(i).unwrap());
        match meta.straightened.expect("each frame says") {
            Straightening::Moved(ripple) => {
                wrong.push((off(&ripple, meta) * 1e3).round() / 1e3);
                let spec = &straight.metadata().spec;
                let packed: Vec<u8> = match &was {
                    Samples::U8(v) => v.clone(),
                    Samples::U16(v) => v.iter().flat_map(|v| v.to_le_bytes()).collect(),
                };
                let mosaic =
                    Mosaic::from_packed(spec.format, spec.width, spec.height, &packed).unwrap();
                let back = rows_moved_back(&mosaic, &ripple, meta.line_time.unwrap()).unwrap();
                let back = match &got {
                    Samples::U8(_) => Samples::U8(back.sites().iter().map(|&v| v as u8).collect()),
                    Samples::U16(_) => Samples::U16(back.sites().to_vec()),
                };
                assert_eq!(back, got, "frame {i}");
                assert_ne!(got, was, "frame {i}");
            }
            Straightening::Left { why } => {
                assert_eq!(got, was, "frame {i}");
                left.push(why);
            }
        }
    }
    assert!(
        wrong.iter().all(|w| *w < 0.2),
        "of the ripple left: {wrong:?}"
    );
    assert_eq!((s.moved, s.left), (wrong.len() as u64, left.len() as u64));
    left
}

#[test]
fn a_burst_is_straightened_beside_its_raw() {
    let _cpu = shared();
    let b = shaking();
    let logs = b.scratch.0.join("scratch");
    let before = b.camera.config();
    let taken = capture(
        &rig(&b, &b.camera, &logs),
        &asked(CaptureKind::Burst { count: 12 }),
        &mut going,
    )
    .unwrap();
    let s = taken.straightened.expect("asked for");
    assert_eq!(checked(&b, &taken.dataset, &s), []);
    assert_eq!((s.moved, taken.dataset.frames), (12, 12));
    assert_eq!(b.store.datasets("p").unwrap().len(), 2);
    assert_eq!(std::fs::read_dir(&logs).unwrap().count(), 0, "its log gone");
    assert_eq!(b.camera.config(), before);
    let said = s.said();
    assert!(
        said.contains("12 straightened, 0 left") && said.contains(&s.raw.id),
        "{said}"
    );
}

#[test]
fn a_burst_at_8_bits_is_straightened_in_the_samples_it_came_in_and_past_bare_glass() {
    let _cpu = shared();
    let b = shaking();
    let logs = b.scratch.0.join("scratch");
    let mut eight = asked(CaptureKind::Burst { count: 12 });
    eight.bit_depth = Some(8);
    let taken = capture(&rig(&b, &b.camera, &logs), &eight, &mut going).unwrap();
    let s = taken.straightened.expect("asked for");
    assert_eq!(checked(&b, &taken.dataset, &s), []);
    assert_eq!(s.moved, 12);
    // The cameras' 8 bits are in words. The same frames in bytes, as a log may hold them too,
    // but the first, of bare glass: it is left, and those after it told by one another.
    let raw = b.store.read(&s.raw.id).unwrap();
    let spec = &raw.metadata().spec;
    let PixelFormat::Bayer16 { pattern, .. } = spec.format else {
        panic!("{:?}", spec.format);
    };
    let format = PixelFormat::Bayer8 { pattern };
    let dir = logs.join("bytes");
    let mut log = FrameLogWriter::create(&dir, format, spec.width, spec.height, 64).unwrap();
    for (i, meta) in raw.metadata().frames.iter().enumerate() {
        let Samples::U16(words) = raw.read(i as u64).unwrap() else {
            panic!("words");
        };
        let bytes: Vec<u8> = match i {
            0 => vec![200; words.len()],
            _ => words.iter().map(|&v| v as u8).collect(),
        };
        log.append_packed(meta, &bytes).unwrap();
    }
    log.finish().unwrap();
    let log = FrameLog::open(&dir).unwrap();
    // Its size and how many it holds are the log's, whatever is said.
    let spec = DatasetSpec {
        name: "bytes".into(),
        width: 2,
        height: 2,
        frames: 99,
        ..spec.clone()
    };
    let (info, s) = ingest(&b.store, "p", &log, 99, spec, |_, _| Ok(())).unwrap();
    assert_eq!(checked(&b, &info, &s), [WhyLeft::Blank]);
    assert_eq!((s.moved, info.frames), (11, 12));
    for id in [&info.id, &s.raw.id] {
        let read = b.store.read(id).unwrap();
        assert!(matches!(read.read(0).unwrap(), Samples::U8(_)));
    }
}

#[test]
fn a_single_frame_and_a_series_are_each_told_by_the_frames_after_them() {
    let _cpu = alone();
    let b = shaking();
    let logs = b.scratch.0.join("scratch");
    let kinds = [
        CaptureKind::Single,
        CaptureKind::Series {
            count: 3,
            interval_ms: 1_500.0,
        },
    ];
    for kind in kinds {
        let taken = capture(&rig(&b, &b.camera, &logs), &asked(kind), &mut going).unwrap();
        let s = taken.straightened.expect("asked for");
        assert_eq!(checked(&b, &taken.dataset, &s), [], "{kind:?}");
        // Only what was asked for is kept, whatever was taken with it.
        assert_eq!(taken.dataset.frames, u64::from(kind.frames()));
        assert!(!b.camera.is_streaming());
        let read = b.store.read(&taken.dataset.id).unwrap();
        for w in read.metadata().frames.windows(2) {
            let apart = w[1].exposure_start.saturating_since(w[0].exposure_start);
            // No sooner than asked, to a frame; how much later is the machine's.
            assert!(apart >= Duration::from_millis(1_350), "{apart:?}");
            assert!(w[1].seq > w[0].seq + 1, "taken from one stream");
        }
    }
}

#[test]
fn a_scans_tiles_are_straightened_each_where_it_was_taken() {
    let _cpu = shared();
    let b = shaking();
    let here = b.here();
    // Two by two, 10 % overlapped: a field of 109 × 73 µm.
    let mut asked = request(Pattern::Snake {
        x0: here.x.um() - 100.0,
        y0: here.y.um() - 60.0,
        x1: here.x.um() + 100.0,
        y1: here.y.um() + 60.0,
        overlap: 0.1,
    });
    asked.exposure_ms = Some(LIT);
    asked.straighten = true;
    let mut steps = Vec::new();
    let r = scan(&b.rig(), &asked, &ScanControl::default(), &mut |_, m| {
        steps.push(m.to_string());
        Ok(())
    })
    .unwrap();
    let s = r.straightened.expect("asked for");
    assert_eq!(checked(&b, &r.dataset, &s), []);
    assert_eq!((r.dataset.frames, r.tiles.len()), (4, 4));
    let read = b.store.read(&r.dataset.id).unwrap();
    for (meta, tile) in read.metadata().frames.iter().zip(&r.tiles) {
        assert_eq!(meta.position, Some(tile.recorded));
        assert_eq!(meta.exposure_start, tile.exposure_start);
    }
    // The first tile learns the vibration; the next need its phase alone, but one may take as
    // many where the machine loses frames.
    let more = |tile: usize| {
        let said = format!("tile {tile} of 4: straightening");
        steps.iter().filter(|m| **m == said).count()
    };
    assert!(more(1) >= 5, "{steps:?}");
    let later = [2, 3, 4].map(more);
    assert!(later.iter().all(|n| *n >= 1), "{steps:?}");
    assert!(later.iter().any(|n| *n <= 4), "{steps:?}");
}

#[test]
fn a_cancel_leaves_no_capture_and_a_scans_tiles_so_far_in_both_datasets() {
    let _cpu = shared();
    let b = shaking();
    let logs = b.scratch.0.join("scratch");
    // At the third of the frames that tell the first.
    let mut heard = 0;
    let e = capture(
        &rig(&b, &b.camera, &logs),
        &asked(CaptureKind::Single),
        &mut |_, _| {
            heard += 1;
            if heard > 3 {
                Err(Error::cancelled("enough"))
            } else {
                Ok(())
            }
        },
    )
    .unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Cancelled);
    assert!(b.store.datasets("p").unwrap().is_empty());
    assert!(!b.camera.is_streaming());
    // In the second tile's.
    let here = b.here();
    let mut asked = request(Pattern::ZAround {
        planes: 3,
        step: 1.0,
    });
    asked.exposure_ms = Some(LIT);
    asked.straighten = true;
    let e = scan(&b.rig(), &asked, &ScanControl::default(), &mut |_, m| {
        if m == "tile 2 of 3: straightening" {
            Err(Error::cancelled("enough"))
        } else {
            Ok(())
        }
    })
    .unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Cancelled);
    assert_eq!(b.here().x, here.x);
    let kept = b.store.datasets("p").unwrap();
    assert_eq!(kept.len(), 2, "{kept:?}");
    assert!(kept.iter().all(|d| d.frames == 1 && d.complete), "{kept:?}");
}

#[test]
fn a_burst_too_short_or_moved_midway_is_left_where_it_cant_be_told() {
    let _cpu = shared();
    let b = shaking();
    let logs = b.scratch.0.join("scratch");
    let taken = capture(
        &rig(&b, &b.camera, &logs),
        &asked(CaptureKind::Burst { count: 4 }),
        &mut going,
    )
    .unwrap();
    let s = taken.straightened.expect("asked for");
    assert_eq!(checked(&b, &taken.dataset, &s), [WhyLeft::Short; 4]);

    // Nine frames of one field, the stage moved, and nine of another, in one log.
    let mut config = b.camera.config();
    config.mode = 0;
    config.bit_depth = 12;
    config.exposure = Duration::from_millis(LIT as u64);
    b.camera.configure(&config).unwrap();
    let stream = b.bus.lossless(4).unwrap();
    b.camera.start(b.bus.clone()).unwrap();
    let mut frames = Vec::new();
    for field in 0..2 {
        if field == 1 {
            let here = b.here();
            let there = StagePos::new(Um(here.x.um() + 40.0), here.y, here.z);
            b.stage.move_to(there, None).unwrap();
            crate::wait::still(b.stage.as_ref(), Duration::from_secs(10), &|| Ok(())).unwrap();
        }
        let from = b.stage.reading().unwrap().at;
        while frames.len() < 9 * (field + 1) {
            let frame = stream.recv(Duration::from_secs(10)).expect("a frame");
            if frame.meta().exposure_start >= from {
                let layout = *frame.layout();
                let packed: Vec<u8> = (0..layout.height)
                    .flat_map(|y| tetera_core::PixelView::row(&frame, 0, y).to_vec())
                    .collect();
                frames.push((frame.meta().clone(), packed, layout));
            }
        }
    }
    b.camera.stop().unwrap();
    let layout = frames[0].2;
    let dir = logs.join("moved");
    let mut log =
        FrameLogWriter::create(&dir, layout.format, layout.width, layout.height, 64).unwrap();
    for (meta, packed, _) in &frames {
        log.append_packed(meta, packed).unwrap();
    }
    log.finish().unwrap();
    let log = FrameLog::open(&dir).unwrap();
    let spec = DatasetSpec {
        name: "moved".into(),
        kind: "capture".into(),
        format: layout.format,
        width: layout.width,
        height: layout.height,
        frames: 18,
        pixel_size_um: 0.12,
        interval_s: 0.0,
        z_step_um: None,
        instrument: serde_json::json!({}),
    };
    let mut steps = Vec::new();
    let (info, s) = ingest(&b.store, "p", &log, 18, spec.clone(), |done, of| {
        steps.push((done, of));
        Ok(())
    })
    .unwrap();
    // Each field's by its own first frame, the second's knowing the vibration.
    assert_eq!(checked(&b, &info, &s), []);
    assert_eq!(steps, (0..=18).map(|i| (i, 18)).collect::<Vec<_>>());
    // Fewer asked for than it holds; and stopped, neither dataset.
    let (few, _) = ingest(&b.store, "p", &log, 7, spec.clone(), |_, _| Ok(())).unwrap();
    assert_eq!(few.frames, 7);
    let had = b.store.datasets("p").unwrap().len();
    let stopped = ingest(&b.store, "p", &log, 18, spec, |done, _| match done {
        8 => Err(Error::cancelled("enough")),
        _ => Ok(()),
    });
    assert!(stopped.is_err());
    assert_eq!(b.store.datasets("p").unwrap().len(), had);
}

#[test]
fn a_still_microscopes_frames_are_left_as_they_came() {
    let _cpu = shared();
    let b = dense(None);
    let logs = b.scratch.0.join("scratch");
    let taken = capture(
        &rig(&b, &b.camera, &logs),
        &asked(CaptureKind::Burst { count: 26 }),
        &mut going,
    )
    .unwrap();
    let s = taken.straightened.expect("asked for");
    assert_eq!(checked(&b, &taken.dataset, &s), [WhyLeft::Still; 26]);
}

#[test]
fn a_sensor_too_small_is_said_and_a_camera_without_row_times_refused() {
    let _cpu = shared();
    let b = bench(FOCUS);
    let logs = b.scratch.0.join("scratch");
    let taken = capture(
        &rig(&b, &b.camera, &logs),
        &asked(CaptureKind::Single),
        &mut going,
    )
    .unwrap();
    let s = taken.straightened.expect("asked for");
    assert_eq!(checked(&b, &taken.dataset, &s), [WhyLeft::Small]);
    let had = b.store.datasets("p").unwrap().len();
    // The fake camera's shutter doesn't roll.
    let global = fake();
    let before = global.config();
    for kind in [CaptureKind::Single, CaptureKind::Burst { count: 3 }] {
        let e = capture(&rig(&b, &global, &logs), &asked(kind), &mut going).unwrap_err();
        assert_eq!(e.kind(), ErrorKind::InvalidArgument, "{e}");
    }
    assert_eq!(b.store.datasets("p").unwrap().len(), had);
    assert_eq!(global.config(), before);
}
