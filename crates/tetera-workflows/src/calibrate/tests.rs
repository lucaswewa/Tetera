//! Calibration's routines on the virtual instrument, on the CPU, against the simulator's
//! truths: the dark's hot pixels, the flat's evenness, the pixel's size and the camera's
//! rotation, and the chart's colours; each leaving the instrument as it found it; and the
//! refusals.

use super::*;
use crate::tests::{alone, shared};
use std::path::Path;
use tetera_core::frame::meta::LightState;
use tetera_hal::objective::{ManualObjectiveMount, ObjectiveCatalogue, ObjectiveMount};
use tetera_sim::camera::{Backend, Scene, VirtualCamera, VirtualCameraConfig};
use tetera_sim::light::CHANNEL;
use tetera_sim::noise::Seed;
use tetera_sim::optics::Sensor;
use tetera_sim::sensor::{FixedPattern, SensorModel, fixed_at};
use tetera_sim::targets::{CHART, CHART_COLUMNS, CHART_ROWS, PATCH_PITCH};
use tetera_sim::{
    HeSample, Rate, SectionConfig, SimClock, Target, VirtualIllumination, VirtualStage,
    VirtualStageConfig,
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
    let clock = Arc::new(SimClock::new(Rate::Faster(10.0)).unwrap());
    let stage = Arc::new(
        VirtualStage::new(
            clock,
            VirtualStageConfig {
                start: StagePos::new(Um(2_000.0), Um(2_000.0), Um(1_000.0)),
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
            model: model(),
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
fn a_master_flat_evens_the_blank_field_to_within_one_percent() {
    let _cpu = shared();
    let b = bench("10x", 192, 128, 0.0);
    b.camera.set_sample(None).unwrap();
    b.exposed(8.0);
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
    let result = master_flat(
        &rig,
        &FlatRequest {
            frames: Some(8),
            defocus: None,
        },
        &darks,
        &mut quiet,
    )
    .unwrap();
    let r = &result.report;
    assert!(r.level > FLAT_LEVEL.0 && r.level < FLAT_LEVEL.1, "{r:?}");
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
        let refused = master_flat(&rig, &FlatRequest::default(), &darks, &mut quiet).unwrap_err();
        assert!(
            refused.message().contains("full scale"),
            "{ms} ms: {refused}"
        );
        assert_eq!(b.stage.reading().unwrap().position, before);
    }
    // Without a dark for its frames, refused.
    b.exposed(8.0);
    assert!(
        master_flat(
            &rig,
            &FlatRequest::default(),
            &DarkLibrary::default(),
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
        let result = pixel_size(&b.rig(), &PixelSizeRequest::default(), &mut quiet).unwrap();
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
    b.exposed(8.0);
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
    let result = colour(&rig, &request, &darks, Some(&flat), &mut quiet).unwrap();
    assert!(result.ccm_error.mean <= 2.0, "{:?}", result.ccm_error);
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
    let wide = ColourRequest {
        chart: chart(),
        measured_um: Some(500.0),
    };
    assert!(
        colour(&rig, &wide, &darks, Some(&flat), &mut quiet).is_err(),
        "beyond the field"
    );
    assert_eq!(b.stage.reading().unwrap().position, centre);
}

#[test]
fn each_routine_needs_an_objective_and_a_cancelled_one_leaves_the_instrument_as_it_was() {
    let _cpu = shared();
    let b = bench("10x", 96, 64, 0.0);
    b.mount.fit(None).unwrap();
    let rig = b.rig();
    let darks = DarkLibrary::default();
    assert!(master_flat(&rig, &FlatRequest::default(), &darks, &mut quiet).is_err());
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
    assert!(
        pixel_size(
            &rig,
            &PixelSizeRequest {
                distance_um: Some(0.0)
            },
            &mut quiet
        )
        .is_err()
    );
}
