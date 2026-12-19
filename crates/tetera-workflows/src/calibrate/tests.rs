//! Calibration's routines on the virtual instrument, on the CPU, against the simulator's
//! truths: the dark's hot pixels, the flat's evenness, the pixel's size and the camera's
//! rotation, and the chart's colours; each leaving the instrument as it found it; and the
//! refusals.

use super::*;
use crate::autofocus::depth_of_field;
use crate::tests::{alone, shared};
use std::path::Path;
use tetera_core::frame::meta::LightState;
use tetera_hal::illumination::ManualIllumination;
use tetera_hal::objective::{ManualObjectiveMount, ObjectiveCatalogue, ObjectiveMount};
use tetera_sim::camera::{Backend, Scene, VirtualCamera, VirtualCameraConfig};
use tetera_sim::light::CHANNEL;
use tetera_sim::noise::Seed;
use tetera_sim::optics::Sensor;
use tetera_sim::sensor::{FixedPattern, SensorModel, fixed_at};
use tetera_sim::targets::{CHART, CHART_COLUMNS, CHART_ROWS, CHECKERBOARD_SIDE, PATCH_PITCH};
use tetera_sim::{
    HeSample, Rate, SectionConfig, SimClock, StageErrors, Target, VirtualIllumination,
    VirtualStage, VirtualStageConfig,
};

/// The camera's seed, for its fixed pattern.
const SEED: u64 = 21;

/// A sensor's truths, as a fresh instrument's, its hot pixels 1 in 200 so a small frame has
/// some.
fn model() -> SensorModel {
    SensorModel {
        fixed: FixedPattern {
            offset: 3.0,
            response: 0.01,
            hot_fraction: 0.005,
            hot_dark_current: 40_000.0,
        },
        crosstalk: [[0.82, 0.15, 0.03], [0.08, 0.84, 0.08], [0.03, 0.17, 0.80]],
        ..SensorModel::default()
    }
}

/// The virtual instrument's parts for calibration, at `objective` on the CPU, its sensor
/// `width` × `height` at 2.4 µm, mounted at `angle_deg`, its objectives 1.2 % short of their
/// nominal magnification; unbinned at 12 bits, its section in focus.
struct Bench {
    camera: Arc<VirtualCamera>,
    stage: Arc<VirtualStage>,
    light: Arc<VirtualIllumination>,
    mount: Arc<ManualObjectiveMount>,
    bus: Arc<FrameBus>,
}

const SHORT: f64 = 0.988;

fn bench(objective: &str, width: u32, height: u32, angle_deg: f64) -> Bench {
    bench_with(objective, width, height, angle_deg, model())
}

/// The same, its sensor `model`.
fn bench_with(
    objective: &str,
    width: u32,
    height: u32,
    angle_deg: f64,
    model: SensorModel,
) -> Bench {
    bench_erring(
        objective,
        [width, height],
        angle_deg,
        model,
        StageErrors::NONE,
    )
}

/// The same, its stage with `errors` (P3.02e).
fn bench_erring(
    objective: &str,
    [width, height]: [u32; 2],
    angle_deg: f64,
    model: SensorModel,
    errors: StageErrors,
) -> Bench {
    let clock = Arc::new(SimClock::new(Rate::Faster(10.0)).unwrap());
    let stage = Arc::new(
        VirtualStage::new(
            clock,
            VirtualStageConfig {
                start: StagePos::new(Um(2_000.0), Um(2_000.0), Um(1_000.0)),
                errors,
                ..VirtualStageConfig::default()
            },
        )
        .unwrap(),
    );
    let mount = Arc::new(ManualObjectiveMount::new(
        ObjectiveCatalogue::load(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../../configs/objectives.toml"),
        )
        .unwrap(),
    ));
    mount.fit(Some(objective)).unwrap();
    let light = Arc::new(VirtualIllumination::new(1_000.0, 0.05));
    light
        .set(
            CHANNEL,
            LightState {
                on: true,
                intensity: 1.0,
                colour_temperature_k: Some(3_200.0),
            },
        )
        .unwrap();
    let names = ["5x", "10x", "20x", "50x"];
    let camera = VirtualCamera::new(
        Scene {
            stage: stage.clone(),
            objectives: mount.clone(),
            light: light.clone(),
            sample: HeSample::new(7, SectionConfig::default()).unwrap(),
        },
        VirtualCameraConfig {
            sensor: Sensor {
                width,
                height,
                pixel: 2.4,
            },
            model,
            mounting_angle: angle_deg.to_radians(),
            true_magnification: names.iter().map(|n| (n.to_string(), SHORT)).collect(),
            seed: SEED,
            section_z: 1_000.0,
            ..VirtualCameraConfig::default()
        },
        Backend::Cpu,
    )
    .unwrap();
    camera
        .configure(&CameraConfig {
            mode: 0,
            bit_depth: 12,
            ..camera.config()
        })
        .unwrap();
    Bench {
        camera: Arc::new(camera),
        stage,
        light,
        mount,
        bus: FrameBus::new(),
    }
}

impl Bench {
    fn rig(&self) -> CalibrationRig<'_> {
        CalibrationRig {
            camera: self.camera.as_ref(),
            stage: self.stage.as_ref(),
            light: self.light.as_ref(),
            channel: CHANNEL,
            bus: &self.bus,
            live: None,
            objective: self.mount.fitted(),
            sensor_pixel_um: 2.4,
        }
    }

    fn exposed(&self, ms: f64) {
        self.camera
            .configure(&CameraConfig {
                exposure: Duration::from_secs_f64(ms / 1e3),
                ..self.camera.config()
            })
            .unwrap();
    }
}

fn quiet(_: f64, _: &str) -> Result<()> {
    Ok(())
}

/// A routine's progress: from 0 to 1, never back.
fn within(steps: &[f64]) {
    assert!(steps.len() > 1, "{steps:?}");
    assert!(
        steps.iter().all(|s| (0.0..=1.0).contains(s)) && steps.windows(2).all(|w| w[0] <= w[1]),
        "{steps:?}"
    );
}

#[test]
fn a_master_dark_is_each_pixels_mean_with_the_light_off_and_finds_its_hot_pixels() {
    let _cpu = shared();
    let b = bench("10x", 96, 64, 0.0);
    let live = b.camera.config();
    let lit = b.light.state(CHANNEL).unwrap();
    let mut steps = Vec::new();
    let result = master_dark(
        &b.rig(),
        &DarkRequest {
            frames: Some(8),
            configurations: Some(vec![
                live.clone(),
                CameraConfig {
                    mode: 1,
                    bit_depth: 8,
                    ..live.clone()
                },
            ]),
        },
        &mut |done, _| {
            steps.push(done);
            Ok(())
        },
    )
    .unwrap();
    assert_eq!(result.darks.len(), 2);
    assert_eq!(steps.len(), 16);
    assert!((steps[15] - 1.0).abs() < 1e-12 && steps.windows(2).all(|w| w[0] < w[1]));
    // The light and the camera as they were.
    assert_eq!(b.light.state(CHANNEL).unwrap(), lit);
    assert_eq!(b.camera.config(), live);
    // Unbinned at 12 bits: each site its black level, offset and dark current, and the hot
    // pixels the truth's.
    let full = &result.darks[0];
    assert_eq!((full.mode, full.exposure), (0, live.exposure));
    let m = model();
    let ms = live.exposure.as_secs_f64() * 1e3;
    let seed = Seed::new(SEED);
    let mut truly_hot = Vec::new();
    for (k, v) in full.mosaic.sites().iter().enumerate() {
        let (col, row) = ((k % 96) as u32, (k / 96) as u32);
        let (offset, _, hot) = fixed_at(&m.fixed, seed, col, row, 1);
        let electrons = f64::from(offset) + f64::from(m.dark_current + hot) * ms * 1e-3;
        let want = f64::from(m.black_level) + electrons / f64::from(m.electrons_per_count);
        // Four standard errors of eight frames' read and shot noise, and the rounding.
        let sd = (f64::from(m.read_noise).powi(2) + electrons.max(0.0)).sqrt() / 8f64.sqrt();
        let tolerance = 4.0 * sd / f64::from(m.electrons_per_count) + 0.5;
        assert!(
            (f64::from(*v) - want).abs() < tolerance,
            "({col}, {row}): {v}, not {want}"
        );
        if hot > 0.0 {
            truly_hot.push([col, row]);
        }
    }
    let report = &result.reports[0];
    assert!(!truly_hot.is_empty());
    assert_eq!(report.hot, truly_hot, "the hot pixels, all and only");
    assert!(
        (report.median - f64::from(m.black_level)).abs() < 1.0,
        "{report:?}"
    );
    assert!(report.sigma > 0.3 && report.sigma < 2.0, "{report:?}");
    assert!(report.spread > report.sigma, "the hot pixels spread it");
    // Binned at 8 bits: a master of its own, matched by its frames.
    let binned = &result.darks[1];
    assert_eq!(
        (
            binned.mode,
            binned.mosaic.layout().width,
            binned.mosaic.layout().significant_bits
        ),
        (1, 48, 8)
    );
    let library = DarkLibrary::new(result.darks.clone());
    b.camera
        .configure(&CameraConfig {
            mode: 1,
            bit_depth: 8,
            ..live
        })
        .unwrap();
    let frame = b.camera.snap(SNAP).unwrap();
    let mosaic = Mosaic::from_frame(&frame).unwrap();
    assert_eq!(
        library.select(frame.meta(), mosaic.layout()).unwrap(),
        binned
    );
}

#[test]
fn the_default_darks_are_the_live_views_and_each_mode_at_its_deepest_bits_each_once() {
    let _cpu = shared();
    let b = bench("10x", 96, 64, 0.0);
    let capabilities = b.camera.capabilities();
    let deepest: Vec<(u32, u8)> = capabilities
        .modes
        .iter()
        .map(|m| (m.id, capabilities.deepest(m.id).unwrap()))
        .collect();
    assert_eq!(
        deepest,
        [(0, 12), (1, 12), (2, 12)],
        "the virtual camera's 12 or 8"
    );
    let made = |live: &CameraConfig| {
        b.camera.configure(live).unwrap();
        let request = DarkRequest {
            frames: Some(1),
            configurations: None,
        };
        let result = master_dark(&b.rig(), &request, &mut quiet).unwrap();
        assert_eq!(&b.camera.config(), live, "put back");
        result
            .darks
            .iter()
            .map(|d| (d.mode, d.mosaic.layout().significant_bits))
            .collect::<Vec<_>>()
    };
    // The live view binned at 8 bits, as the server's: its own, and then each mode's.
    let binned = CameraConfig {
        mode: 1,
        bit_depth: 8,
        ..b.camera.config()
    };
    assert_eq!(made(&binned), [(1, 8), (0, 12), (1, 12), (2, 12)]);
    // The live view the whole sensor at 12 bits: that one once.
    let whole = CameraConfig {
        mode: 0,
        bit_depth: 12,
        ..b.camera.config()
    };
    assert_eq!(made(&whole), [(0, 12), (1, 12), (2, 12)]);
    // The live view a region of the sensor: its own dark that region, each mode's the whole.
    let cut = CameraConfig {
        roi: Some(tetera_core::Rect::new(0, 0, 32, 32)),
        ..whole
    };
    assert_eq!(made(&cut), [(0, 12), (0, 12), (1, 12), (2, 12)]);
    let result = master_dark(
        &b.rig(),
        &DarkRequest {
            frames: Some(1),
            configurations: None,
        },
        &mut quiet,
    )
    .unwrap();
    let sizes: Vec<(u32, u32)> = result
        .darks
        .iter()
        .map(|d| (d.mosaic.layout().width, d.mosaic.layout().height))
        .collect();
    assert_eq!(sizes[0], (32, 32));
    assert_eq!(sizes[1], (96, 64), "{sizes:?}");
}

#[test]
fn a_master_flat_evens_the_blank_field_to_within_one_percent() {
    let _cpu = shared();
    let b = bench("10x", 192, 128, 0.0);
    b.camera.set_sample(None).unwrap();
    b.exposed(15.0);
    let rig = b.rig();
    let darks = DarkLibrary::new(
        master_dark(
            &rig,
            &DarkRequest {
                frames: Some(4),
                configurations: Some(vec![b.camera.config()]),
            },
            &mut quiet,
        )
        .unwrap()
        .darks,
    );
    let before = b.stage.reading().unwrap().position;
    let mut steps = Vec::new();
    let result = master_flat(
        &rig,
        &FlatRequest {
            frames: Some(8),
            defocus: None,
        },
        &darks,
        Second::Stage([SECOND_PLACE_UM, 0.0]),
        &mut |done, _| {
            steps.push(done);
            Ok(())
        },
    )
    .unwrap();
    within(&steps);
    let r = &result.report;
    let o = b.mount.fitted().unwrap();
    let d = 3.0 * depth_of_field(o.magnification, o.numerical_aperture, 2.4);
    assert!((r.defocus_um - d).abs() < 1e-9, "{r:?}");
    assert!(
        (r.z_um - (before.z.um() + d)).abs() < 1e-6,
        "above focus: {r:?}"
    );
    assert_eq!(FlatField::new(&result.master).unwrap(), result.flat);
    assert!(r.level > FLAT_LEVEL.0 && r.level < FLAT_LEVEL.1, "{r:?}");
    // Each place's brightest colour, at or above the mean of them all, and alike.
    assert!(
        r.levels
            .iter()
            .all(|l| *l >= r.level && *l < FLAT_LEVEL.1 && (l / r.levels[0] - 1.0).abs() < 0.01),
        "{r:?}"
    );
    assert!(
        !r.by_hand && r.moved < 0.01,
        "the stage's second place, a blank field: {r:?}"
    );
    assert!(r.uniformity.corrected.iter().all(|u| *u < 0.01), "{r:?}");
    assert!(r.uniformity.uncorrected.iter().any(|u| *u > 0.02), "{r:?}");
    assert!(r.defocus_um > 10.0, "three depths of field at 10×: {r:?}");
    assert_eq!(b.stage.reading().unwrap().position, before, "back in focus");
    assert_eq!(
        result.flat.layout(),
        &MosaicLayout {
            width: 192,
            height: 128,
            ..*result.flat.layout()
        }
    );
    // Too dark, and too bright: refused, and the focus back.
    for ms in [0.1, 40.0] {
        b.exposed(ms);
        let darks = DarkLibrary::new(
            master_dark(
                &rig,
                &DarkRequest {
                    frames: Some(1),
                    configurations: Some(vec![b.camera.config()]),
                },
                &mut quiet,
            )
            .unwrap()
            .darks,
        );
        let refused = master_flat(
            &rig,
            &FlatRequest::default(),
            &darks,
            Second::Stage([SECOND_PLACE_UM, 0.0]),
            &mut quiet,
        )
        .unwrap_err();
        assert!(
            refused.message().contains("full scale"),
            "{ms} ms: {refused}"
        );
        assert_eq!(b.stage.reading().unwrap().position, before);
    }
    // Without a dark for its frames, refused.
    b.exposed(15.0);
    assert!(
        master_flat(
            &rig,
            &FlatRequest::default(),
            &DarkLibrary::default(),
            Second::Stage([SECOND_PLACE_UM, 0.0]),
            &mut quiet
        )
        .is_err()
    );
    assert!(
        master_flat(
            &rig,
            &FlatRequest {
                defocus: Some(-1.0),
                ..FlatRequest::default()
            },
            &darks,
            Second::Stage([SECOND_PLACE_UM, 0.0]),
            &mut quiet
        )
        .is_err()
    );
}

#[test]
fn the_pixel_and_the_rotation_are_found_within_half_a_percent_and_a_tenth_of_a_degree() {
    let _cpu = alone();
    for angle in [0.6, -0.6] {
        let b = bench("10x", 512, 384, angle);
        let before = b.stage.reading().unwrap().position;
        let mut steps = Vec::new();
        let result = pixel_size(&b.rig(), &PixelSizeRequest::default(), &mut |done, _| {
            steps.push(done);
            Ok(())
        })
        .unwrap();
        within(&steps);
        let truth = 2.4 / (10.0 * SHORT);
        assert!((result.nominal_pixel_um - 0.24).abs() < 1e-12);
        assert!(
            (result.pixel_um / truth - 1.0).abs() < 0.005,
            "{angle}°: {result:?}"
        );
        assert!(
            (result.angle_deg - angle).abs() < 0.1,
            "{angle}°: {result:?}"
        );
        assert!(
            result.residual_px < 1.0 && result.anisotropy.abs() < 0.005,
            "{result:?}"
        );
        assert_eq!(result.moves.len(), 4);
        let d = result.distance_um;
        for (m, want) in result
            .moves
            .iter()
            .zip([[d, 0.0], [-d, 0.0], [0.0, d], [0.0, -d]])
        {
            assert!(
                (m.stage_um[0] - want[0]).abs() < 1e-6 && (m.stage_um[1] - want[1]).abs() < 1e-6,
                "{m:?}"
            );
        }
        assert!(result.moves.iter().all(|m| m.ratio > 3.0), "{result:?}");
        // A quarter of the field's shorter side.
        assert!((result.distance_um - 384.0 * 0.24 / 4.0).abs() < 1e-9);
        let [[a, b_], [c, d]] = result.camera_to_stage;
        assert!((a - d).abs() < 1e-12 && (b_ + c).abs() < 1e-12 && c.signum() == angle.signum());
        assert_eq!(
            b.stage.reading().unwrap().position,
            before,
            "back where it began"
        );
    }
    // Each place is reached from below, so a stage's backlash doesn't reach the pixel.
    let erring = StageErrors {
        backlash_um: 4.0,
        ..StageErrors::NONE
    };
    let b = bench_erring("10x", [512, 384], 0.6, model(), erring);
    let result = pixel_size(&b.rig(), &PixelSizeRequest::default(), &mut quiet).unwrap();
    let truth = 2.4 / (10.0 * SHORT);
    assert!((result.pixel_um / truth - 1.0).abs() < 0.005, "{result:?}");
    assert!((result.angle_deg - 0.6).abs() < 0.1, "{result:?}");
    // A blank field, its sensor without a fixed pattern: nothing to register.
    let blank = bench_with("10x", 256, 192, 0.0, SensorModel::default());
    blank.camera.set_sample(None).unwrap();
    let refused = pixel_size(&blank.rig(), &PixelSizeRequest::default(), &mut quiet).unwrap_err();
    assert!(refused.message().contains("texture"), "{refused}");
}

/// A bench at `objective`, its sensor `width` × `height`, mounted at `angle_deg`, the
/// simulator's checkerboard centred under it.
fn on_the_checkerboard(objective: &str, width: u32, height: u32, angle_deg: f64) -> Bench {
    let b = bench(objective, width, height, angle_deg);
    let centre = b.stage.reading().unwrap().position;
    b.camera
        .set_target(Some(Target::Checkerboard {
            centre: (centre.x.um() + 3.0, centre.y.um() - 4.0),
        }))
        .unwrap();
    b
}

#[test]
fn a_checkerboard_gives_the_pixel_within_a_fifth_of_a_percent_at_each_objective_and_angle() {
    let _cpu = alone();
    let side = f64::from(CHECKERBOARD_SIDE);
    // Each frame tall enough for a dozen of the board's diagonal periods across its green
    // image: √2 × 10 µm, 12 times, over the pixel.
    for (objective, magnification, size, angle) in [
        ("5x", 5.0, [512, 384], 45.0),
        ("10x", 10.0, [768, 576], -30.0),
        ("10x", 10.0, [768, 576], 0.6),
        ("20x", 20.0, [1536, 1152], 12.0),
        ("50x", 50.0, [3072, 2400], -0.6),
    ] {
        let b = on_the_checkerboard(objective, size[0], size[1], angle);
        let before = b.stage.reading().unwrap().position;
        let mut steps = Vec::new();
        let result = checkerboard(
            &b.rig(),
            &CheckerboardRequest { pitch_um: side },
            &mut |done, _| {
                steps.push(done);
                Ok(())
            },
        )
        .unwrap();
        within(&steps);
        let truth = 2.4 / (magnification * SHORT);
        assert!((result.nominal_pixel_um - 2.4 / magnification).abs() < 1e-12);
        assert!(
            (result.pixel_um / truth - 1.0).abs() < 0.002,
            "{objective} at {angle}°: {:+.4} %, {result:?}",
            100.0 * (result.pixel_um / truth - 1.0)
        );
        assert!((result.ratio * SHORT - 1.0).abs() < 0.002, "{result:?}");
        assert!((result.between_deg - 90.0).abs() < 0.1, "{result:?}");
        // The board is square to the stage, the sensor turned against it: a quarter turn
        // the same board.
        let off = (result.board_angle_deg + angle + 45.0).rem_euclid(90.0) - 45.0;
        assert!(off.abs() < 0.1, "{objective} at {angle}°: {result:?}");
        assert_eq!(result.pitch_um, side);
        assert_eq!(b.stage.reading().unwrap().position, before, "no moves");
    }
}

#[test]
fn a_checkerboard_out_of_focus_too_coarse_too_fine_or_missing_is_refused_saying_so() {
    let _cpu = alone();
    let refused = |b: &Bench, side: f64| {
        checkerboard(
            &b.rig(),
            &CheckerboardRequest { pitch_um: side },
            &mut quiet,
        )
        .unwrap_err()
        .message()
        .to_string()
    };
    // At 5×, a 192-pixel frame's 93 µm high: six and a half of the board's diagonal periods.
    let coarse = on_the_checkerboard("5x", 256, 192, 0.6);
    let why = refused(&coarse, 10.0);
    assert!(why.contains("too few squares: 6."), "{why}");
    // At 50×, its 9 µm: not one square.
    let one = on_the_checkerboard("50x", 256, 192, 0.6);
    let why = refused(&one, 10.0);
    assert!(why.contains("no grid stands out"), "{why}");
    // At 5×, 200 µm of defocus blurs the squares away: a frame where they are found in
    // focus.
    let blurred = on_the_checkerboard("5x", 512, 384, 0.6);
    checkerboard(
        &blurred.rig(),
        &CheckerboardRequest { pitch_um: 10.0 },
        &mut quiet,
    )
    .unwrap();
    let at = blurred.stage.reading().unwrap().position;
    blurred
        .stage
        .move_to(StagePos::new(at.x, at.y, Um(at.z.um() + 200.0)), None)
        .unwrap();
    blurred.stage.wait(Duration::from_secs(60)).unwrap();
    let why = refused(&blurred, 10.0);
    assert!(why.contains("no grid stands out"), "{why}");
    // The blank field.
    let blank = bench_with("10x", 256, 192, 0.0, SensorModel::default());
    blank.camera.set_sample(None).unwrap();
    let why = refused(&blank, 10.0);
    assert!(why.contains("no grid stands out"), "{why}");
    for side in [0.0, -1.0, f64::NAN] {
        let why = refused(&blank, side);
        assert!(why.contains("more than 0"), "{why}");
    }
}

/// A made-up grid's diagonal: of `period` pixels at `angle_deg`, standing `strength` out.
fn diagonal(period: f64, angle_deg: f64, strength: f64) -> tetera_imaging::grid::Diagonal {
    let (s, c) = angle_deg.to_radians().sin_cos();
    tetera_imaging::grid::Diagonal {
        frequency: [c / period, s / period],
        period,
        angle_deg,
        strength,
    }
}

#[test]
fn a_grid_must_stand_out_fit_the_field_be_square_and_at_right_angles() {
    let grid = |a: (f64, f64, f64), b: (f64, f64, f64)| Grid {
        diagonals: [diagonal(a.0, a.1, a.2), diagonal(b.0, b.1, b.2)],
        contrast: 0.3,
    };
    // 300 pixels high: 8 periods of 37.5 at the most.
    let judged = |g: Grid| judge(&g, 300.0).map_err(|e| e.message().to_string());
    assert_eq!(judged(grid((20.0, 30.0, 1e4), (20.0, 120.0, 1e4))), Ok(()));
    // Each edge, just in and just out.
    let even = |contrast: f64| Grid {
        contrast,
        ..grid((20.0, 30.0, 1e4), (20.0, 120.0, 1e4))
    };
    assert_eq!(judged(even(1e-3)), Ok(()));
    let e = judged(even(0.99e-3)).unwrap_err();
    assert!(
        e.starts_with("the field is even, 0.099 % over its shading"),
        "{e}"
    );
    assert_eq!(
        judged(grid((20.0, 30.0, 100.0), (20.0, 120.0, 1e4))),
        Ok(())
    );
    let e = judged(grid((20.0, 30.0, 1e4), (20.0, 120.0, 99.9))).unwrap_err();
    assert!(
        e.starts_with("no grid stands out: a diagonal 100 times"),
        "{e}"
    );
    assert_eq!(judged(grid((4.0, 30.0, 1e4), (4.0, 120.0, 1e4))), Ok(()));
    let e = judged(grid((20.0, 30.0, 1e4), (3.99, 120.0, 1e4))).unwrap_err();
    assert!(
        e.starts_with("the squares too small for the pixel: a diagonal every 4.0"),
        "{e}"
    );
    assert_eq!(judged(grid((37.5, 30.0, 1e4), (37.5, 120.0, 1e4))), Ok(()));
    let e = judged(grid((37.6, 30.0, 1e4), (37.6, 120.0, 1e4))).unwrap_err();
    assert!(e.starts_with("too few squares: 8.0 of"), "{e}");
    let e = judged(grid((20.0, 30.0, 1e4), (37.6, 120.0, 1e4))).unwrap_err();
    assert!(e.starts_with("too few squares"), "the second's too: {e}");
    assert_eq!(judged(grid((20.0, 30.0, 1e4), (20.19, 120.0, 1e4))), Ok(()));
    let e = judged(grid((20.0, 30.0, 1e4), (20.21, 120.0, 1e4))).unwrap_err();
    assert!(
        e.starts_with("the grid's diagonals 1.05 % apart in period"),
        "{e}"
    );
    let e = judged(grid((20.21, 30.0, 1e4), (20.0, 120.0, 1e4))).unwrap_err();
    assert!(e.contains("1.05 % apart"), "either way round: {e}");
    assert_eq!(judged(grid((20.0, 30.0, 1e4), (20.0, 120.5, 1e4))), Ok(()));
    assert_eq!(judged(grid((20.0, 30.0, 1e4), (20.0, 119.5, 1e4))), Ok(()));
    let e = judged(grid((20.0, 30.0, 1e4), (20.0, 120.51, 1e4))).unwrap_err();
    assert!(e.starts_with("the grid's diagonals 89.49° apart"), "{e}");
    let e = judged(grid((20.0, 30.0, 1e4), (20.0, 119.49, 1e4))).unwrap_err();
    assert!(e.starts_with("the grid's diagonals 89.49° apart"), "{e}");
}

/// The chart's layout and references as the simulator draws it.
fn chart() -> Chart {
    Chart {
        columns: CHART_COLUMNS,
        rows: CHART_ROWS,
        pitch_um: PATCH_PITCH,
        references: CHART.iter().map(|p| p.map(f64::from)).collect(),
    }
}

#[test]
fn the_colour_matrix_brings_the_chart_within_two_delta_e00() {
    let _cpu = shared();
    // At 5×, a 256-pixel frame is 123 µm across: a patch's middle 100 µm in it.
    let b = bench("5x", 256, 256, 0.6);
    b.camera.set_sample(None).unwrap();
    b.exposed(15.0);
    let rig = b.rig();
    let darks = DarkLibrary::new(
        master_dark(
            &rig,
            &DarkRequest {
                frames: Some(4),
                configurations: Some(vec![b.camera.config()]),
            },
            &mut quiet,
        )
        .unwrap()
        .darks,
    );
    let flat = master_flat(
        &rig,
        &FlatRequest {
            frames: Some(4),
            defocus: None,
        },
        &darks,
        Second::Stage([SECOND_PLACE_UM, 0.0]),
        &mut quiet,
    )
    .unwrap()
    .flat;
    let centre = b.stage.reading().unwrap().position;
    b.camera
        .set_target(Some(Target::ColourChart {
            centre: (centre.x.um(), centre.y.um()),
        }))
        .unwrap();
    let request = ColourRequest {
        chart: chart(),
        measured_um: None,
    };
    let mut steps = Vec::new();
    let result = colour(&rig, &request, &darks, Some(&flat), &mut |done, _| {
        steps.push(done);
        Ok(())
    })
    .unwrap();
    within(&steps);
    assert!(result.ccm_error.mean <= 2.0, "{:?}", result.ccm_error);
    assert!(
        result
            .patches
            .iter()
            .all(|p| p.colour.iter().all(|v| *v > 0.0)),
        "each colour's light: {:?}",
        result.patches
    );
    let white = &result.patches[18];
    for k in 0..3 {
        assert!(
            (white.normalised[k] - white.reference[k]).abs() < 1e-9,
            "{white:?}"
        );
    }
    assert_eq!((result.patches[7].column, result.patches[7].row), (1, 1));
    assert_eq!((result.patches[23].column, result.patches[23].row), (5, 3));
    assert!(
        result.white_balance_error.mean > 2.0 * result.ccm_error.mean,
        "the crosstalk greys it: {:?} against {:?}",
        result.white_balance_error,
        result.ccm_error
    );
    assert!(
        result.root_polynomial_error.mean <= 2.0,
        "{:?}",
        result.root_polynomial_error
    );
    assert_eq!(result.white_balance[1], 1.0);
    assert_eq!(result.patches.len(), 24);
    // The brightest grey's green is its reference, 0.90.
    assert!((result.patches[18].normalised[1] - result.patches[18].reference[1]).abs() < 1e-12);
    assert_eq!(
        b.stage.reading().unwrap().position,
        centre,
        "back where it began"
    );
    // A chart with no grey, or of the wrong count, refused before anything moves.
    let greyless = Chart {
        references: vec![[0.5, 0.2, 0.1]; 24],
        ..chart()
    };
    let short = Chart {
        references: vec![[0.5; 3]; 23],
        ..chart()
    };
    for bad in [greyless, short] {
        let request = ColourRequest {
            chart: bad,
            measured_um: None,
        };
        assert!(colour(&rig, &request, &darks, Some(&flat), &mut quiet).is_err());
    }
    for (measured, why) in [
        (500.0, "within the field"),
        (184.0, "within the field"),
        (0.0, "more than 0"),
        (f64::INFINITY, "more than 0"),
        (f64::NAN, "more than 0"),
    ] {
        let request = ColourRequest {
            chart: chart(),
            measured_um: Some(measured),
        };
        let refused = colour(&rig, &request, &darks, Some(&flat), &mut quiet).unwrap_err();
        assert!(refused.message().contains(why), "{measured} µm: {refused}");
    }
    assert_eq!(b.stage.reading().unwrap().position, centre);
}

#[test]
fn each_routine_needs_an_objective_and_a_cancelled_one_leaves_the_instrument_as_it_was() {
    let _cpu = shared();
    let b = bench("10x", 96, 64, 0.0);
    b.mount.fit(None).unwrap();
    let rig = b.rig();
    let darks = DarkLibrary::default();
    assert!(
        master_flat(
            &rig,
            &FlatRequest::default(),
            &darks,
            Second::Stage([SECOND_PLACE_UM, 0.0]),
            &mut quiet
        )
        .is_err()
    );
    assert!(pixel_size(&rig, &PixelSizeRequest::default(), &mut quiet).is_err());
    let request = ColourRequest {
        chart: chart(),
        measured_um: None,
    };
    assert!(colour(&rig, &request, &darks, None, &mut quiet).is_err());
    // A dark cancelled at its third frame: the light back on.
    let lit = b.light.state(CHANNEL).unwrap();
    let mut n = 0;
    let cancelled = master_dark(
        &rig,
        &DarkRequest {
            frames: Some(4),
            configurations: None,
        },
        &mut |_, _| {
            n += 1;
            if n == 3 {
                Err(Error::cancelled("asked"))
            } else {
                Ok(())
            }
        },
    );
    assert!(cancelled.is_err());
    assert_eq!(b.light.state(CHANNEL).unwrap(), lit);
    // Moves cancelled: the stage back.
    b.mount.fit(Some("10x")).unwrap();
    let rig = b.rig();
    let before = b.stage.reading().unwrap().position;
    let mut n = 0;
    let cancelled = pixel_size(
        &rig,
        &PixelSizeRequest {
            distance_um: Some(5.0),
        },
        &mut |_, _| {
            n += 1;
            if n == 2 {
                Err(Error::cancelled("asked"))
            } else {
                Ok(())
            }
        },
    );
    assert!(cancelled.is_err());
    assert_eq!(b.stage.reading().unwrap().position, before);
    for distance in [0.0, f64::INFINITY] {
        let refused = pixel_size(
            &rig,
            &PixelSizeRequest {
                distance_um: Some(distance),
            },
            &mut quiet,
        )
        .unwrap_err();
        assert!(
            refused.message().contains("more than 0"),
            "{distance}: {refused}"
        );
    }
}

/// A 12-bit RGGB mosaic of `width` × `height`, each site `value(x, y)`.
fn mosaic_of(width: u32, height: u32, value: impl Fn(u32, u32) -> u16) -> Mosaic {
    let layout = MosaicLayout {
        width,
        height,
        pattern: tetera_core::frame::format::BayerPattern::Rggb,
        significant_bits: 12,
    };
    Mosaic::new(
        layout,
        (0..width * height)
            .map(|k| value(k % width, k / width))
            .collect(),
    )
    .unwrap()
}

#[test]
fn a_quantile_is_by_its_place_among_the_values_sorted() {
    for (q, want) in [(0.0, 1.0), (0.25, 2.0), (0.5, 3.0), (0.75, 4.0), (1.0, 5.0)] {
        assert_eq!(quantile(&mut [5.0, 1.0, 4.0, 2.0, 3.0], q), want, "{q}");
    }
}

#[test]
fn a_masters_report_is_its_level_spread_quartiles_and_hot_pixels() {
    // 32 sites: nine 99s, thirteen 100s, eight 101s, then 114 and 200. Its quartiles 99 and
    // 101, σ 2 / 1.349; 10 σ above the median is 114.8: 200 is hot, 114 not.
    let mut values = vec![99u16; 9];
    values.extend([100; 13]);
    values.extend([101; 8]);
    values.extend([114, 200]);
    let m = mosaic_of(8, 4, |x, y| values[(y * 8 + x) as usize]);
    let config = CameraConfig {
        mode: 0,
        bit_depth: 12,
        binning: Default::default(),
        roi: None,
        exposure: Duration::from_millis(5),
        gain: 1.0,
        trigger: tetera_hal::camera::Trigger::FreeRun,
    };
    let r = dark_report(&config, 4, &m);
    let n = 32.0;
    let mean = values.iter().map(|v| f64::from(*v)).sum::<f64>() / n;
    let spread = (values
        .iter()
        .map(|v| (f64::from(*v) - mean).powi(2))
        .sum::<f64>()
        / n)
        .sqrt();
    assert!(
        (r.mean - mean).abs() < 1e-12 && (r.spread - spread).abs() < 1e-12,
        "{r:?}"
    );
    assert_eq!(r.median, 100.0);
    assert!((r.sigma - 2.0 / 1.349).abs() < 1e-12, "{r:?}");
    assert_eq!(r.hot, vec![[7, 3]]);
    assert_eq!((r.frames, r.config.clone()), (4, config.clone()));
    // Every site 100 but a 102 and a 103: σ 0, so a count's rounding, 1/√12: 103 is hot.
    let flat = mosaic_of(8, 4, |x, y| match (x, y) {
        (2, 1) => 102,
        (5, 2) => 103,
        _ => 100,
    });
    assert_eq!(dark_report(&config, 4, &flat).hot, vec![[5, 2]]);
}

#[test]
fn a_frame_is_corrected_less_its_dark_and_by_its_flat_of_the_same_layout() {
    let frame = mosaic_of(8, 8, |x, y| 1_000 + (x + 8 * y) as u16);
    let dark = MasterDark {
        exposure: Duration::from_millis(5),
        gain: 1.0,
        mode: 0,
        binning: Default::default(),
        mosaic: mosaic_of(8, 8, |_, _| 100),
    };
    let less = corrected(&frame, &dark, None).unwrap();
    assert_eq!(less[9], 909.0);
    // A flat brighter at its first site: that site's gain under 1.
    let flat = FlatField::new(&mosaic_of(8, 8, |x, y| {
        if (x, y) == (0, 0) { 2_000 } else { 1_000 }
    }))
    .unwrap();
    let even = corrected(&frame, &dark, Some(&flat)).unwrap();
    for (k, v) in even.iter().enumerate() {
        let want = less[k] * f64::from(flat.gains()[k]) / f64::from(GAIN_ONE);
        assert!((v - want).abs() < 1e-9, "{k}");
    }
    assert!(even[0] < less[0] * 0.6);
    let other = FlatField::new(&mosaic_of(8, 6, |_, _| 1_000)).unwrap();
    let refused = corrected(&frame, &dark, Some(&other)).unwrap_err();
    assert!(refused.message().contains("flat"), "{refused}");
    let small = MasterDark {
        mosaic: mosaic_of(8, 6, |_, _| 100),
        ..dark
    };
    assert!(
        corrected(&frame, &small, None)
            .unwrap_err()
            .message()
            .contains("dark")
    );
}

#[test]
fn a_patch_is_each_colours_mean_over_its_middle_square() {
    // 8 × 8, the middle 4 × 4 square red 10, green 20, blue 30; 0 around it.
    let m = mosaic_of(8, 8, |x, y| {
        if (2..6).contains(&x) && (2..6).contains(&y) {
            match (x % 2, y % 2) {
                (0, 0) => 10,
                (1, 1) => 30,
                _ => 20,
            }
        } else {
            0
        }
    });
    let values: Vec<f64> = m.sites().iter().map(|v| f64::from(*v)).collect();
    assert_eq!(central(&values, m.layout(), 2), [10.0, 20.0, 30.0]);
    assert_eq!(central(&values, m.layout(), 1), [10.0, 20.0, 30.0]);
    let whole = colour_means(&values, m.layout(), (0, 8), (0, 8));
    assert_eq!(whole, [2.5, 5.0, 7.5]);
}

#[test]
fn a_flats_first_frame_less_its_dark_is_lit_from_two_fifths_to_four_fifths_and_barely_saturated() {
    let dark = MasterDark {
        exposure: Duration::from_millis(15),
        gain: 1.0,
        mode: 0,
        binning: Default::default(),
        mosaic: mosaic_of(100, 100, |_, _| 100),
    };
    let at = |v: u16| mosaic_of(100, 100, move |_, _| v);
    // 1,638 counts above the dark are two fifths of 4,095, and 3,276 four fifths.
    assert!(level_check(&at(1_738), &dark).is_ok());
    assert!(level_check(&at(3_376), &dark).is_ok());
    let low = level_check(&at(1_737), &dark).unwrap_err();
    assert!(low.message().contains("raise the exposure"), "{low}");
    let high = level_check(&at(3_377), &dark).unwrap_err();
    assert!(high.message().contains("lower the exposure"), "{high}");
    // A tenth of a percent of the sites saturated, 10 of 10,000, allowed; 11 not; a site
    // at 99.5 % of full scale, 4,075, is saturated, and 4,074 isn't.
    let saturated = |n: u32, v: u16| {
        mosaic_of(
            100,
            100,
            move |x, y| if y == 0 && x < n { v } else { 2_500 },
        )
    };
    assert!(level_check(&saturated(10, 4_095), &dark).is_ok());
    let refused = level_check(&saturated(11, 4_075), &dark).unwrap_err();
    assert!(refused.message().contains("saturated"), "{refused}");
    assert!(level_check(&saturated(11, 4_074), &dark).is_ok());
    // Its brightest colour judged, as the MIChrome 20's lamp gives green four times red: the
    // RGGB mosaic's greens at 3,377 over 1,000 elsewhere, a mean of 52 %, too bright for
    // green; and at 1,738, red and blue at 300, a mean of 25 %, enough.
    let greens = |g: u16, other: u16| {
        mosaic_of(
            100,
            100,
            move |x, y| if (x + y) % 2 == 1 { g } else { other },
        )
    };
    let high = level_check(&greens(3_377, 1_000), &dark).unwrap_err();
    assert!(
        high.message()
            .contains("brightest colour, green, at 80.0 % of full scale")
            && high.message().contains("lower the exposure"),
        "{high}"
    );
    assert!(level_check(&greens(1_738, 300), &dark).is_ok());
    let blue = mosaic_of(
        100,
        100,
        |x, y| if x % 2 == 1 && y % 2 == 1 { 1_000 } else { 200 },
    );
    let low = level_check(&blue, &dark).unwrap_err();
    assert!(low.message().contains("colour, blue, at 22.0 %"), "{low}");
}

#[test]
fn a_darks_frame_may_be_a_hundredth_of_full_scale_above_its_black_level() {
    let meta = FrameMeta {
        black_level: 100,
        ..FrameMeta::default()
    };
    // 40.95 counts of 4,095 are a hundredth.
    assert!(dark_check(&mosaic_of(8, 8, |_, _| 140), &meta).is_ok());
    let lit = dark_check(&mosaic_of(8, 8, |_, _| 141), &meta).unwrap_err();
    assert!(lit.message().contains("cap the lens"), "{lit}");
    // At its black level, or below it, as its noise may be.
    assert_eq!(
        dark_check(&mosaic_of(8, 8, |_, _| 100), &meta).unwrap(),
        0.0
    );
    assert!(dark_check(&mosaic_of(8, 8, |_, _| 90), &meta).unwrap() < 0.0);
    // A hundredth exactly, above a black level of 0: 4,095 counts over 100 sites.
    let at = |fives: u32| mosaic_of(10, 10, move |x, y| if y * 10 + x < fives { 40 } else { 41 });
    let zero = FrameMeta::default();
    assert_eq!(dark_check(&at(5), &zero).unwrap(), 0.01);
    assert!(dark_check(&at(4), &zero).is_err());
}

/// A flat's place of `width` × `height` sites, each `value(x, y)` above its dark, at 15 ms
/// in mode 0 at 12 bits.
fn place_of(width: u32, height: u32, value: impl Fn(u32, u32) -> f64) -> FlatPlace {
    FlatPlace {
        less: (0..width * height)
            .map(|k| value(k % width, k / width))
            .collect(),
        layout: *mosaic_of(width, height, |_, _| 0).layout(),
        config: CameraConfig {
            mode: 0,
            bit_depth: 12,
            binning: Default::default(),
            roi: None,
            exposure: Duration::from_millis(15),
            gain: 1.0,
            trigger: tetera_hal::camera::Trigger::FreeRun,
        },
        frames: 4,
        level: 0.5,
        defocus_um: 0.0,
        z_um: 0.0,
    }
}

/// Whether site `(x, y)` is in the square of `size` sites from `(at, at)`.
fn spot(x: u32, y: u32, at: u32, size: u32) -> bool {
    (at..at + size).contains(&x) && (at..at + size).contains(&y)
}

/// A vignetted blank field, brighter in the middle of 64 × 64, half as bright in its corners.
fn field(x: u32, y: u32) -> f64 {
    4_000.0 - (f64::from(x) - 32.0).powi(2) - (f64::from(y) - 32.0).powi(2)
}

#[test]
fn two_places_leave_out_the_dust_that_moved_with_the_slide_and_keep_the_optics() {
    // The optics' dust at (4, 4), darkening by a fifth at both places; the slide's at
    // (20, 20) at the first and at (40, 40) at the second, by three tenths.
    let at = |slide: u32| {
        place_of(64, 64, move |x, y| {
            let optics = if spot(x, y, 4, 2) { 0.8 } else { 1.0 };
            let dust = if spot(x, y, slide, 4) { 0.7 } else { 1.0 };
            field(x, y) * optics * dust
        })
    };
    let (first, second) = (at(20), at(40));
    let (out, moved) = combine(&first, &second).unwrap();
    // Each dust's 2 × 2 sites of each colour darken the 4 × 4 neighbourhoods that hold all
    // four by 3 tenths of 4 in 25, 4.8 %; those that hold two, 2.4 %, are let be.
    assert!((moved - 2.0 * 64.0 / 4_096.0).abs() < 1e-12, "{moved}");
    let site = |x: u32, y: u32| out[(y * 64 + x) as usize] / field(x, y);
    for (x, y) in [(21, 21), (41, 41), (30, 30), (60, 2)] {
        assert!(
            (site(x, y) - 1.0).abs() < 0.01,
            "({x}, {y}): {}",
            site(x, y)
        );
    }
    assert!((site(4, 4) - 0.8).abs() < 0.01, "the optics' dust kept");
    // The same place twice: nothing moved, the mean of the two.
    let (same, none) = combine(&first, &first).unwrap();
    assert_eq!(none, 0.0);
    assert!(
        same.iter()
            .zip(&first.less)
            .all(|(s, f)| (s - f).abs() < 1e-9)
    );
    // An odd width, each colour at its own level: the same place twice, given back.
    let odd = place_of(35, 21, |x, y| {
        let colour = match (x % 2, y % 2) {
            (0, 0) => 300.0,
            (1, 1) => 100.0,
            _ => 200.0,
        };
        colour + f64::from(x + y)
    });
    let (back, none) = combine(&odd, &odd).unwrap();
    assert_eq!(none, 0.0);
    assert!(
        back.iter()
            .zip(&odd.less)
            .all(|(b, o)| (b - o).abs() < 1e-9)
    );
}

#[test]
fn two_places_are_refused_when_the_light_or_the_camera_changed_or_too_much_moved() {
    let first = place_of(64, 64, field);
    let brighter = place_of(64, 64, |x, y| field(x, y) * 1.06);
    let refused = combine(&first, &brighter).unwrap_err();
    assert!(
        refused
            .message()
            .contains("the light changed by +6.0 % in red"),
        "{refused}"
    );
    assert!(combine(&first, &place_of(64, 64, |x, y| field(x, y) * 1.04)).is_ok());
    // Dust over more than a twentieth of the field, 18 × 18 sites of 4,096 at each place.
    let dirty = |at: u32| {
        place_of(64, 64, move |x, y| {
            field(x, y) * if spot(x, y, at, 18) { 0.6 } else { 1.0 }
        })
    };
    let refused = combine(&dirty(2), &dirty(40)).unwrap_err();
    assert!(
        refused.message().contains("moved with the slide"),
        "{refused}"
    );
    let mut other = place_of(64, 64, field);
    other.config.gain = 2.0;
    let refused = combine(&first, &other).unwrap_err();
    assert!(refused.message().contains("set otherwise"), "{refused}");
    // No blue: the RGGB mosaic's odd rows' odd columns dark.
    let no_blue = place_of(64, 64, |x, y| {
        if x % 2 == 1 && y % 2 == 1 {
            0.0
        } else {
            field(x, y)
        }
    });
    let refused = combine(&no_blue, &no_blue).unwrap_err();
    assert!(refused.message().contains("no blue"), "{refused}");
    // Blue at one place and not the other, either way round.
    for (a, b) in [(&no_blue, &first), (&first, &no_blue)] {
        let refused = combine(a, b).unwrap_err();
        assert!(refused.message().contains("no blue"), "{refused}");
    }
}

#[test]
fn two_places_may_differ_in_light_by_a_twentieth_and_move_over_a_twentieth_of_the_field() {
    // 105 counts against 100: a twentieth exactly, allowed; a count more, not.
    let flat = |v: f64| place_of(36, 20, move |_, _| v);
    assert!(combine(&flat(100.0), &flat(105.0)).is_ok());
    assert!(combine(&flat(100.0), &flat(95.0)).is_ok());
    let refused = combine(&flat(100.0), &flat(105.01)).unwrap_err();
    assert!(refused.message().contains("light changed"), "{refused}");
    // Dust on the top left 2 × 2 sites at the first place moves the neighbourhoods of 3 × 3
    // sites of each colour, 36 of 720, a twentieth exactly: allowed. In 34 × 20, refused.
    let dusty = |w: u32| place_of(w, 20, |x, y| if x < 2 && y < 2 { 0.0 } else { 100.0 });
    let (_, moved) = combine(&dusty(36), &flat(100.0)).unwrap();
    assert_eq!(moved, 0.05);
    // The same at the bottom right corner, each colour's last column and row.
    let far = place_of(36, 20, |x, y| if x >= 34 && y >= 18 { 0.0 } else { 100.0 });
    let (_, moved) = combine(&far, &flat(100.0)).unwrap();
    assert_eq!(moved, 0.05);
    let clean = place_of(34, 20, |_, _| 100.0);
    let refused = combine(&dusty(34), &clean).unwrap_err();
    assert!(
        refused.message().contains("5.3 % of the field moved"),
        "{refused}"
    );
}

#[test]
fn a_flats_two_places_noise_is_not_taken_for_dust() {
    // Each site a few percent off at random at each place, as a dim colour's are on the
    // MIChrome 20 after 16 frames (P5.04a): by site, a sixth of them differ by more than 3 %;
    // by neighbourhood, none.
    let noisy = |seed: u64| {
        place_of(64, 64, move |x, y| {
            let mut z = seed ^ (u64::from(y) << 32 | u64::from(x));
            z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^= z >> 31;
            let off = (z >> 11) as f64 / (1u64 << 53) as f64 * 0.05 - 0.025;
            field(x, y) * (1.0 + off)
        })
    };
    let (first, second) = (noisy(1), noisy(2));
    let by_site = first
        .less
        .iter()
        .zip(&second.less)
        .filter(|(a, b)| (*a / *b - 1.0).abs() > MOVED)
        .count() as f64
        / 4_096.0;
    assert!(by_site > 0.1, "{by_site}");
    let (out, moved) = combine(&first, &second).unwrap();
    assert_eq!(moved, 0.0);
    // Their mean, not the brighter of the two.
    assert!(
        out.iter()
            .zip(first.less.iter().zip(&second.less))
            .all(|(o, (a, b))| (o / ((a + b) / 2.0) - 1.0).abs() < 1e-3)
    );
}

#[test]
fn a_dark_with_a_light_set_by_hand_left_on_is_refused_and_kept_once_it_is_off() {
    let _cpu = shared();
    let b = bench("10x", 96, 64, 0.0);
    b.camera.set_sample(None).unwrap();
    b.exposed(15.0);
    // A light set by hand: the dark's "off" is only told to it, and the lamp stays on.
    let by_hand = ManualIllumination::new(b.light.capabilities());
    let rig = CalibrationRig {
        light: &by_hand,
        ..b.rig()
    };
    let request = DarkRequest {
        frames: Some(2),
        configurations: Some(vec![b.camera.config()]),
    };
    let refused = master_dark(&rig, &request, &mut quiet).unwrap_err();
    assert!(
        refused
            .message()
            .contains("switch the light off, or cap the lens"),
        "{refused}"
    );
    // Switched off by hand, as the wizard asks: kept, and what it found said.
    let on = b.light.state(CHANNEL).unwrap();
    b.light
        .set(CHANNEL, LightState { on: false, ..on })
        .unwrap();
    let kept = master_dark(&rig, &request, &mut quiet).unwrap();
    let r = &kept.reports[0];
    assert_eq!(r.black, 100.0, "the simulator's black level: {r:?}");
    assert!(r.level < DARK_LIMIT, "{r:?}");
    assert_eq!(r.offset, r.median - r.black);
    assert!(r.offset.abs() < 10.0, "its fixed offset of 3 counts: {r:?}");
}

#[test]
fn a_flats_second_place_may_be_the_persons_the_first_kept_until_then() {
    let _cpu = shared();
    let b = bench("10x", 96, 64, 0.0);
    b.camera.set_sample(None).unwrap();
    b.exposed(15.0);
    let rig = b.rig();
    let darks = DarkLibrary::new(
        master_dark(
            &rig,
            &DarkRequest {
                frames: Some(2),
                configurations: Some(vec![b.camera.config()]),
            },
            &mut quiet,
        )
        .unwrap()
        .darks,
    );
    let request = FlatRequest {
        frames: Some(4),
        defocus: None,
    };
    let here = b.stage.reading().unwrap().position;
    let first = flat_place(&rig, &request, &darks, &mut quiet).unwrap();
    assert!(
        first.level > FLAT_LEVEL.0 && first.level < FLAT_LEVEL.1,
        "{first:?}"
    );
    assert_eq!(b.stage.reading().unwrap().position, here, "back in focus");
    // The person moves the slide: here, by the stage, as they would by hand.
    let there = StagePos::new(Um(here.x.um() + 500.0), here.y, here.z);
    rig.go(there).unwrap();
    let result = master_flat(
        &rig,
        &request,
        &darks,
        Second::Moved(Box::new(first.clone())),
        &mut quiet,
    )
    .unwrap();
    let r = &result.report;
    assert!(r.by_hand, "{r:?}");
    assert_eq!(r.levels[0], first.level);
    assert!(r.moved < 0.01, "a blank field: {r:?}");
    assert!(r.uniformity.corrected.iter().all(|u| *u < 0.01), "{r:?}");
    assert_eq!(
        b.stage.reading().unwrap().position,
        there,
        "left where it was"
    );
    // The camera set otherwise since the first, its dark still matching: refused.
    b.exposed(14.9);
    let refused = master_flat(
        &rig,
        &request,
        &darks,
        Second::Moved(Box::new(first)),
        &mut quiet,
    )
    .unwrap_err();
    assert!(refused.message().contains("set otherwise"), "{refused}");
}

#[test]
fn a_frames_unevenness_is_its_worst_cell_against_its_mean() {
    // 64 × 64, every site 1,000 but cell (1, 1)'s, 1,100: the frame's mean 1,025.
    let m = mosaic_of(
        64,
        64,
        |x, y| if x >= 32 && y >= 32 { 1_100 } else { 1_000 },
    );
    let values: Vec<f64> = m.sites().iter().map(|v| f64::from(*v)).collect();
    let worst = unevenness(&values, m.layout());
    for w in worst {
        assert!((w - (1_100.0 / 1_025.0 - 1.0)).abs() < 1e-12, "{worst:?}");
    }
}

#[test]
fn a_charts_white_is_its_brightest_grey_and_its_layout_is_checked() {
    let row = |references: Vec<[f64; 3]>| Chart {
        columns: references.len(),
        rows: 1,
        pitch_um: 100.0,
        references,
    };
    let white = row(vec![[0.5; 3], [0.9, 0.9, 0.5], [0.8; 3], [0.3, 0.2, 0.1]]);
    assert_eq!(
        white.white().unwrap(),
        2,
        "a grey, not merely the brightest"
    );
    assert_eq!(row(vec![[0.9, 0.5, 0.9], [0.4; 3]]).white().unwrap(), 1);
    let black = row(vec![[0.0; 3], [0.5, 0.2, 0.1]]).white().unwrap_err();
    assert!(black.message().contains("grey"), "{black}");
    for pitch in [0.0, -1.0, f64::NAN, f64::INFINITY] {
        let bad = Chart {
            pitch_um: pitch,
            ..row(vec![[0.5; 3]])
        };
        assert!(
            bad.white().unwrap_err().message().contains("apart"),
            "{pitch}"
        );
    }
    let short = Chart {
        rows: 2,
        ..row(vec![[0.5; 3]])
    };
    assert!(short.white().unwrap_err().message().contains("one a patch"));
    assert!(
        row(vec![])
            .white()
            .unwrap_err()
            .message()
            .contains("one a patch")
    );
}

#[test]
fn a_charts_error_is_its_patches_mean_and_largest() {
    let e = ColourError::of(&[1.0, 2.0, 6.0]);
    assert_eq!((e.mean, e.max), (3.0, 6.0));
}
