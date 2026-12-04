//! Batches on the CPU, and on the GPU with `TETERA_CUDA=1`: results beside their dataset with
//! complete provenance; tiled the same as whole; reused for the same recipe and inputs, and
//! run again for a changed one; a cancel leaving nothing; and what a batch can't run refused.

use super::*;
use crate::tests::Scratch;
use serde_json::json;
use std::time::Duration;
use tetera_core::ErrorKind;
use tetera_core::frame::format::Binning;
use tetera_core::frame::meta::FrameMeta;
use tetera_imaging::MasterDark;
use tetera_store::calibration::Measurement;

const W: u32 = 64;
const H: u32 = 48;
const FRAMES: u64 = 3;
const EXPOSURE: Duration = Duration::from_millis(20);

fn bayer() -> PixelFormat {
    PixelFormat::bayer16(BayerPattern::Rggb, 12).unwrap()
}

/// A store and the calibration sets in a data root of the test's own.
struct Bench {
    _scratch: Scratch,
    store: Store,
    calibrations: Calibrations,
    registry: Registry,
    compute: Compute,
}

impl Bench {
    fn new() -> Self {
        Self::with(Compute::cpu_only().unwrap())
    }

    fn with(compute: Compute) -> Self {
        let scratch = Scratch::new();
        let root = scratch.0.join("data");
        let store = Store::open(&root).unwrap();
        store.create_project("p").unwrap();
        let calibrations = Calibrations::open(&root, &root.join("tetera.db")).unwrap();
        Self {
            _scratch: scratch,
            store,
            calibrations,
            registry: Registry::stock(),
            compute,
        }
    }

    fn rig(&self) -> BatchRig<'_> {
        BatchRig {
            store: &self.store,
            calibrations: Some(&self.calibrations),
            registry: &self.registry,
            compute: &self.compute,
        }
    }

    /// 10×'s calibration: a master dark at the frames' exposure, then the colour; its version.
    fn calibrate(&self) -> u32 {
        let dark = MasterDark {
            exposure: EXPOSURE,
            gain: 1.0,
            mode: 0,
            binning: Binning::default(),
            mosaic: Mosaic::new(
                layout(W, H, BayerPattern::Rggb, 12),
                (0..W * H).map(|i| 100 + (i % 7) as u16).collect(),
            )
            .unwrap(),
        };
        self.calibrations
            .record("10x", Measurement::Darks(vec![(dark, json!({}))]))
            .unwrap();
        self.calibrations
            .record(
                "10x",
                Measurement::Colour {
                    white_balance: [1.8, 1.0, 1.4],
                    ccm: [[1.5, -0.3, -0.2], [-0.2, 1.4, -0.2], [-0.1, -0.4, 1.5]],
                    error: 1.2,
                    report: json!({}),
                },
            )
            .unwrap()
            .version
    }

    /// 10×'s calibration with a flat too, the vignetting's gains of a lens: its version.
    fn calibrate_with_flat(&self) -> u32 {
        self.calibrate();
        let flat = Mosaic::new(
            layout(W, H, BayerPattern::Rggb, 12),
            (0..W * H)
                .map(|i| {
                    let (x, y) = (f64::from(i % W) - 32.0, f64::from(i / W) - 24.0);
                    (2_000.0 - (x * x + y * y) * 0.4) as u16
                })
                .collect(),
        )
        .unwrap();
        self.calibrations
            .record("10x", Measurement::Flat(flat, json!({})))
            .unwrap()
            .version
    }

    /// A raw dataset of `FRAMES` frames, a gradient with grain and an edge, naming 10×'s
    /// `version` of calibration if any: its id.
    fn raw(&self, version: Option<u32>) -> String {
        self.dataset(bayer(), version, None)
    }

    /// A raw dataset naming `objective`'s `version` of calibration.
    fn raw_of(&self, objective: &str, version: u32) -> String {
        self.dataset_of(bayer(), Some((objective, version)), None)
    }

    fn dataset(&self, format: PixelFormat, version: Option<u32>, z: Option<f64>) -> String {
        self.dataset_of(format, version.map(|v| ("10x", v)), z)
    }

    fn dataset_of(
        &self,
        format: PixelFormat,
        named: Option<(&str, u32)>,
        z: Option<f64>,
    ) -> String {
        let calibration = named.map(|(o, v)| json!({ "objective": o, "version": v }));
        self.dataset_naming(format, calibration, z)
    }

    /// A dataset whose instrument names `calibration`, as it is given.
    fn dataset_naming(
        &self,
        format: PixelFormat,
        calibration: Option<serde_json::Value>,
        z: Option<f64>,
    ) -> String {
        let spec = DatasetSpec {
            name: "a scan".into(),
            kind: "scan".into(),
            format,
            width: W,
            height: H,
            frames: FRAMES,
            pixel_size_um: 0.5,
            interval_s: 0.0,
            z_step_um: z,
            // As a scan's: the instrument as it was, then the camera and the scan.
            instrument: json!({
                "instrument": { "objective": "10x", "calibration": calibration },
                "scan": {},
            }),
        };
        let channels = format.samples_per_pixel();
        let mut w = self.store.create_dataset("p", spec).unwrap();
        let mut seed = 12_345u32;
        for t in 0..FRAMES {
            let samples: Vec<u16> = (0..(W * H) as usize * channels)
                .map(|i| {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    let (x, y) = ((i / channels) as u32 % W, (i / channels) as u32 / W);
                    let edge = if x > W / 2 { 1_500 } else { 0 };
                    (300 + x * 20 + y * 10 + edge + t as u32 * 50 + (seed >> 24)) as u16
                })
                .collect();
            let samples = if format.bytes_per_sample() == 1 {
                Samples::U8(samples.into_iter().map(|v| (v / 16) as u8).collect())
            } else {
                Samples::U16(samples)
            };
            let meta = FrameMeta {
                seq: 10 + t,
                exposure: EXPOSURE,
                gain: 1.0,
                ..FrameMeta::default()
            };
            w.append_samples(samples, meta).unwrap();
        }
        w.finish().unwrap().id
    }
}

/// Dark, demosaic, the bilateral filter and colour: tileable, its reach 1 + 3.
fn denoise_and_colour() -> Recipe {
    Recipe::from_json(
        &json!({
            "name": "denoise and colour",
            "inputs": { "raw": { "kind": "raw" }, "dark": { "kind": "raw" } },
            "nodes": [
                { "id": "less_dark", "node": "tetera.dark", "inputs": { "raw": "raw", "dark": "dark" } },
                { "id": "rgb", "node": "tetera.demosaic", "params": { "method": "bilinear" },
                  "inputs": { "raw": "less_dark.raw" } },
                { "id": "smooth", "node": "tetera.bilateral",
                  "params": { "sigma_spatial": 1.5, "sigma_range": 160 },
                  "inputs": { "image": "rgb.image" } },
                { "id": "colour", "node": "tetera.colour",
                  "params": { "levels": [
                      { "black": 0, "white": 4095 }, { "black": 0, "white": 4095 },
                      { "black": 0, "white": 4095 } ] },
                  "inputs": { "image": "smooth.image" } }
            ],
            "outputs": { "shown": "colour.image", "smooth": "smooth.image" }
        })
        .to_string(),
    )
    .unwrap()
}

/// Demosaicked and coloured: it takes no master.
fn colour_only() -> Recipe {
    Recipe::from_json(
        &json!({
            "name": "colour only",
            "inputs": { "raw": { "kind": "raw" } },
            "nodes": [
                { "id": "rgb", "node": "tetera.demosaic", "inputs": { "raw": "raw" } },
                { "id": "colour", "node": "tetera.colour",
                  "params": { "levels": [
                      { "black": 0, "white": 4095 }, { "black": 0, "white": 4095 },
                      { "black": 0, "white": 4095 } ] },
                  "inputs": { "image": "rgb.image" } }
            ],
            "outputs": { "shown": "colour.image" }
        })
        .to_string(),
    )
    .unwrap()
}

/// The dark taken away, the flat evened, demosaicked: flat-fielding needs the whole image.
fn even() -> Recipe {
    Recipe::from_json(
        &json!({
            "name": "even",
            "inputs": { "raw": { "kind": "raw" }, "dark": { "kind": "raw" }, "flat": { "kind": "raw" } },
            "nodes": [
                { "id": "less_dark", "node": "tetera.dark", "inputs": { "raw": "raw", "dark": "dark" } },
                { "id": "even", "node": "tetera.flat", "inputs": { "raw": "less_dark.raw", "flat": "flat" } },
                { "id": "rgb", "node": "tetera.demosaic", "inputs": { "raw": "even.raw" } }
            ],
            "outputs": { "rgb": "rgb.image" }
        })
        .to_string(),
    )
    .unwrap()
}

/// The same, measuring what it shows: statistics need the whole image.
fn measured() -> Recipe {
    let mut r = denoise_and_colour();
    r.nodes.push(
        serde_json::from_value(json!({
            "id": "stats", "node": "tetera.statistics", "inputs": { "image": "colour.image" }
        }))
        .unwrap(),
    );
    r.outputs.insert("stats".into(), "stats.table".into());
    r
}

fn request(dataset: &str, recipe: Recipe, tile: Option<[u32; 2]>) -> BatchRequest {
    BatchRequest {
        dataset: dataset.into(),
        recipe,
        frames: None,
        tile,
        colour: ColourFrom::Calibration,
    }
}

fn quiet() -> impl FnMut(f64, &str) -> Result<()> {
    |_, _| Ok(())
}

/// Each result's frames, by output.
fn read_all(store: &Store, result: &BatchResult) -> BTreeMap<String, Vec<Samples>> {
    result
        .results
        .iter()
        .map(|r| {
            let reader = store.read(&r.dataset.id).unwrap();
            let frames = (0..reader.frames())
                .map(|t| reader.read(t).unwrap())
                .collect();
            (r.output.clone(), frames)
        })
        .collect()
}

#[test]
fn a_batch_keeps_its_results_beside_the_dataset_with_complete_provenance() {
    let b = Bench::new();
    let version = b.calibrate();
    let src = b.raw(Some(version));
    let mut steps = Vec::new();
    let r = batch(
        &b.rig(),
        &request(&src, measured(), Some([16, 16])),
        &mut |done, message| {
            steps.push((done, message.to_string()));
            Ok(())
        },
    )
    .unwrap();
    assert!(!r.reused);
    assert_eq!(r.frames, FRAMES);
    let done: Vec<f64> = steps.iter().map(|s| s.0).collect();
    assert_eq!(done, [0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0]);
    assert_eq!(steps[1].1, "frame 2 of 3");
    // Two results, by output: the colour shown, 8-bit, and the smoothed, 16-bit, linear.
    let outputs: Vec<(&str, PixelFormat)> = r
        .results
        .iter()
        .map(|o| {
            (
                o.output.as_str(),
                b.store.read(&o.dataset.id).unwrap().metadata().spec.format,
            )
        })
        .collect();
    assert_eq!(
        outputs,
        [("shown", PixelFormat::Rgb8), ("smooth", PixelFormat::Rgb16)]
    );
    let listed: BTreeSet<String> = b
        .store
        .results(&src)
        .unwrap()
        .into_iter()
        .map(|d| d.id)
        .collect();
    let made: BTreeSet<String> = r.results.iter().map(|o| o.dataset.id.clone()).collect();
    assert_eq!(listed, made);
    assert_eq!(
        b.store.datasets("p").unwrap().len(),
        1,
        "the project lists its source alone"
    );
    let source = b.store.read(&src).unwrap();
    for o in &r.results {
        let reader = b.store.read(&o.dataset.id).unwrap();
        let m = reader.metadata();
        assert_eq!(o.dataset.kind, KIND);
        assert_eq!(o.dataset.source.as_deref(), Some(src.as_str()));
        assert_eq!(
            (m.spec.width, m.spec.height, reader.frames()),
            (W, H, FRAMES)
        );
        assert_eq!(m.spec.pixel_size_um, 0.5);
        assert_eq!(m.spec.instrument, source.metadata().spec.instrument);
        assert_eq!(
            m.frames,
            source.metadata().frames,
            "each frame's metadata, the source's"
        );
        let derived = m.derived.as_ref().unwrap();
        assert_eq!(
            (derived.source.as_str(), derived.key.as_str()),
            (src.as_str(), r.provenance.key.as_str())
        );
        assert_eq!(derived.output, o.output);
        assert_eq!(
            derived.provenance,
            serde_json::to_value(&r.provenance).unwrap()
        );
        // Each frame's statistics, in its metadata.
        assert_eq!(m.values.len(), FRAMES as usize);
        assert_eq!(m.values[2]["stats"]["pixels"], json!(f64::from(W * H)));
        assert!(
            m.values[2]["stats"]["mean.0"].as_f64().unwrap() > 0.0,
            "{:?}",
            m.values[2]
        );
    }
    // The provenance: each node's version; the calibration's colour filled in; the dataset,
    // its calibration and how each input was given; where it ran. Statistics need the whole
    // image, so it ran whole, though tiles were asked for.
    let p = &r.provenance;
    assert!(p.recipe.nodes.iter().all(|n| n.version.is_some()));
    assert_eq!(p.nodes.len(), 5);
    let colour = p.recipe.nodes.iter().find(|n| n.id == "colour").unwrap();
    assert_eq!(colour.params["white_balance"], json!([1.8, 1.0, 1.4]));
    assert_eq!(colour.params["matrix"][2], json!([-0.1, -0.4, 1.5]));
    assert_eq!(
        p.inputs,
        json!({
            "dataset": src,
            "calibration": { "objective": "10x", "version": version },
            "given": { "raw": "frames", "dark": "calibration.dark" },
        })
    );
    assert_eq!((p.backend.as_str(), p.tiles), ("cpu", None));
    assert_eq!(p.tetera, tetera_core::VERSION);
    assert_eq!(p.key, provenance::key(&p.recipe, &p.inputs));
}

#[test]
fn the_provenance_is_enough_to_make_the_result_again() {
    let b = Bench::new();
    let src = b.raw(Some(b.calibrate()));
    let r = batch(
        &b.rig(),
        &request(&src, denoise_and_colour(), None),
        &mut quiet(),
    )
    .unwrap();
    let got = read_all(&b.store, &r);
    // From the provenance alone: its recipe, its dataset's frames, its calibration's dark.
    let p = &r.provenance;
    let mut plan = Plan::new(&p.recipe, &b.registry).unwrap();
    let set = b
        .calibrations
        .set(
            p.inputs["calibration"]["objective"].as_str().unwrap(),
            p.inputs["calibration"]["version"].as_u64().unwrap() as u32,
        )
        .unwrap();
    let masters = b.calibrations.masters(&set).unwrap();
    let reader = b.store.read(p.inputs["dataset"].as_str().unwrap()).unwrap();
    let spec = reader.metadata().spec.clone();
    let context = Context {
        compute: &b.compute,
    };
    for t in 0..FRAMES {
        let meta = &reader.metadata().frames[t as usize];
        let dark = masters
            .darks
            .select(meta, &layout(W, H, BayerPattern::Rggb, 12))
            .unwrap();
        let inputs = BTreeMap::from([
            (
                "raw".to_string(),
                frame_value(reader.read(t).unwrap(), &spec).unwrap(),
            ),
            ("dark".to_string(), Value::Raw(dark.mosaic.clone())),
        ]);
        let outputs = plan.run(&context, inputs).unwrap();
        for (name, value) in outputs {
            let (_, samples) = samples_of(value, &name).unwrap();
            assert_eq!(samples, got[&name][t as usize], "output {name}, frame {t}");
        }
    }
}

#[test]
fn a_tiled_batch_gives_what_an_untiled_one_does() {
    let b = Bench::new();
    let src = b.raw(Some(b.calibrate()));
    let whole = batch(
        &b.rig(),
        &request(&src, denoise_and_colour(), None),
        &mut quiet(),
    )
    .unwrap();
    let expected = read_all(&b.store, &whole);
    for tile in [[16, 16], [20, 14], [64, 48], [200, 200], [2, 2]] {
        for o in &whole.results {
            let _ = b.store.delete(&o.dataset.id);
        }
        for o in b.store.results(&src).unwrap() {
            b.store.delete(&o.id).unwrap();
        }
        let tiled = batch(
            &b.rig(),
            &request(&src, denoise_and_colour(), Some(tile)),
            &mut quiet(),
        )
        .unwrap();
        assert!(!tiled.reused);
        assert_eq!(tiled.provenance.tiles, Some(tile));
        assert_eq!(
            tiled.provenance.key, whole.provenance.key,
            "tiles aren't in the key"
        );
        assert_eq!(read_all(&b.store, &tiled), expected, "tiles of {tile:?}");
    }
}

#[test]
fn the_same_recipe_and_inputs_reuse_the_results_and_a_changed_parameter_runs_again() {
    let b = Bench::new();
    let src = b.raw(Some(b.calibrate()));
    let first = batch(
        &b.rig(),
        &request(&src, denoise_and_colour(), None),
        &mut quiet(),
    )
    .unwrap();
    let ids = |r: &BatchResult| -> Vec<String> {
        r.results.iter().map(|o| o.dataset.id.clone()).collect()
    };
    // Again, renamed, laid out otherwise, and asked for in tiles: the same results.
    let mut renamed = denoise_and_colour();
    renamed.name = "the same, renamed".into();
    renamed.nodes.reverse();
    let mut ran = 0;
    let again = batch(
        &b.rig(),
        &request(&src, renamed, Some([16, 16])),
        &mut |_, _| {
            ran += 1;
            Ok(())
        },
    )
    .unwrap();
    assert!(again.reused);
    assert_eq!(ran, 0, "nothing ran");
    assert_eq!(again.frames, FRAMES, "the dataset's frames");
    assert!(
        again.seconds > 0.0 && again.seconds < first.seconds,
        "{}",
        again.seconds
    );
    assert_eq!(ids(&again), ids(&first));
    assert_eq!(
        again.provenance, first.provenance,
        "the run's that made them"
    );
    assert_eq!(b.store.results(&src).unwrap().len(), 2);
    // A changed parameter: run again, beside the first.
    let mut changed = denoise_and_colour();
    changed.nodes[2].params["sigma_range"] = json!(120);
    let third = batch(&b.rig(), &request(&src, changed, None), &mut quiet()).unwrap();
    assert!(!third.reused);
    assert_ne!(third.provenance.key, first.provenance.key);
    assert_ne!(
        read_all(&b.store, &third)["smooth"],
        read_all(&b.store, &first)["smooth"]
    );
    assert_eq!(b.store.results(&src).unwrap().len(), 4);
    // The recipe's own colour, not the calibration's: another run, another key.
    let own = BatchRequest {
        colour: ColourFrom::Recipe,
        ..request(&src, denoise_and_colour(), None)
    };
    let fourth = batch(&b.rig(), &own, &mut quiet()).unwrap();
    assert!(!fourth.reused);
    let colour = fourth
        .provenance
        .recipe
        .nodes
        .iter()
        .find(|n| n.id == "colour")
        .unwrap();
    assert!(
        colour.params.get("white_balance").is_none(),
        "{:?}",
        colour.params
    );
}

#[test]
fn a_flat_from_the_calibration_evens_each_frame_in_whole_frames() {
    let b = Bench::new();
    let src = b.raw(Some(b.calibrate_with_flat()));
    let r = batch(
        &b.rig(),
        &request(&src, even(), Some([16, 16])),
        &mut quiet(),
    )
    .unwrap();
    let p = &r.provenance;
    assert_eq!(p.tiles, None, "flat-fielding needs the whole image");
    assert_eq!(
        p.inputs["given"],
        json!({ "raw": "frames", "dark": "calibration.dark", "flat": "calibration.flat" })
    );
    // The same as the plan run by hand with the set's dark and flat.
    let version = p.inputs["calibration"]["version"].as_u64().unwrap() as u32;
    let masters = b
        .calibrations
        .masters(&b.calibrations.set("10x", version).unwrap())
        .unwrap();
    let mut plan = Plan::new(&p.recipe, &b.registry).unwrap();
    let reader = b.store.read(&src).unwrap();
    let spec = reader.metadata().spec.clone();
    let context = Context {
        compute: &b.compute,
    };
    let got = read_all(&b.store, &r);
    for t in 0..FRAMES {
        let meta = &reader.metadata().frames[t as usize];
        let dark = masters
            .darks
            .select(meta, &layout(W, H, BayerPattern::Rggb, 12))
            .unwrap();
        let inputs = BTreeMap::from([
            (
                "raw".to_string(),
                frame_value(reader.read(t).unwrap(), &spec).unwrap(),
            ),
            ("dark".to_string(), Value::Raw(dark.mosaic.clone())),
            (
                "flat".to_string(),
                Value::Raw(masters.flat.clone().unwrap()),
            ),
        ]);
        let out = plan.run(&context, inputs).unwrap().remove("rgb").unwrap();
        let (_, samples) = samples_of(out, "rgb").unwrap();
        assert_eq!(samples, got["rgb"][t as usize], "frame {t}");
    }
}

#[test]
fn a_recipe_that_takes_no_master_reads_none() {
    let b = Bench::new();
    let version = b.calibrate();
    let src = b.raw(Some(version));
    // The masters' files gone: a recipe that takes none still runs, with the set's colour.
    std::fs::remove_dir_all(b._scratch.0.join("data").join("calibration")).unwrap();
    let r = batch(&b.rig(), &request(&src, colour_only(), None), &mut quiet()).unwrap();
    let colour = r
        .provenance
        .recipe
        .nodes
        .iter()
        .find(|n| n.id == "colour")
        .unwrap();
    assert_eq!(colour.params["white_balance"], json!([1.8, 1.0, 1.4]));
    assert_eq!(r.provenance.inputs["calibration"]["version"], version);
    // And without the sets at all, the recipe's own colour.
    let rig = BatchRig {
        calibrations: None,
        ..b.rig()
    };
    let other = b.raw(Some(version));
    let r = batch(&rig, &request(&other, colour_only(), None), &mut quiet()).unwrap();
    assert_eq!(r.provenance.inputs["calibration"], serde_json::Value::Null);
    let colour = r
        .provenance
        .recipe
        .nodes
        .iter()
        .find(|n| n.id == "colour")
        .unwrap();
    assert!(
        colour.params.get("white_balance").is_none(),
        "{:?}",
        colour.params
    );
}

#[test]
fn a_partial_set_of_results_is_made_again() {
    let b = Bench::new();
    let src = b.raw(Some(b.calibrate()));
    let first = batch(
        &b.rig(),
        &request(&src, denoise_and_colour(), None),
        &mut quiet(),
    )
    .unwrap();
    b.store.delete(&first.results[1].dataset.id).unwrap();
    let again = batch(
        &b.rig(),
        &request(&src, denoise_and_colour(), None),
        &mut quiet(),
    )
    .unwrap();
    assert!(!again.reused);
    assert_eq!(again.results.len(), 2);
    let left = b.store.results(&src).unwrap();
    assert_eq!(left.len(), 2, "the leftover removed: {left:?}");
    assert_eq!(
        b.store
            .dataset(&first.results[0].dataset.id)
            .unwrap_err()
            .kind(),
        ErrorKind::NotFound
    );
}

#[test]
fn a_cancelled_batch_leaves_no_result() {
    let b = Bench::new();
    let src = b.raw(Some(b.calibrate()));
    let results_dir = b
        ._scratch
        .0
        .join("data")
        .join(b.store.dataset(&src).unwrap().path)
        .join("results");
    for at in [0.5, 1.0] {
        let e = batch(
            &b.rig(),
            &request(&src, measured(), None),
            &mut |done, _| {
                if done >= at {
                    Err(Error::cancelled("cancelled"))
                } else {
                    Ok(())
                }
            },
        )
        .unwrap_err();
        assert_eq!(e.kind(), ErrorKind::Cancelled, "at {at}");
        assert!(b.store.results(&src).unwrap().is_empty(), "at {at}");
        let left = std::fs::read_dir(&results_dir)
            .map(|d| d.count())
            .unwrap_or(0);
        assert_eq!(left, 0, "no folder left at {at}");
    }
    // And then it runs whole.
    assert!(
        !batch(&b.rig(), &request(&src, measured(), None), &mut quiet())
            .unwrap()
            .reused
    );
}

#[test]
fn a_batch_needs_no_calibration_when_its_recipe_takes_none() {
    let b = Bench::new();
    // Grey frames in a z-stack, smoothed: their result a z-stack too, grey, 16-bit.
    let src = b.dataset(PixelFormat::Mono16, None, Some(0.8));
    let recipe = Recipe::from_json(
        &json!({
            "name": "smooth",
            "inputs": { "image": { "kind": "image", "channels": 1, "sample": "u16" } },
            "nodes": [ { "id": "smooth", "node": "tetera.bilateral",
                         "params": { "sigma_spatial": 1.0, "sigma_range": 200 },
                         "inputs": { "image": "image" } } ],
            "outputs": { "smooth": "smooth.image" }
        })
        .to_string(),
    )
    .unwrap();
    let rig = BatchRig {
        calibrations: None,
        ..b.rig()
    };
    let whole = batch(&rig, &request(&src, recipe.clone(), None), &mut quiet()).unwrap();
    let m = b
        .store
        .read(&whole.results[0].dataset.id)
        .unwrap()
        .metadata()
        .clone();
    assert_eq!(
        (m.spec.format, m.spec.z_step_um),
        (PixelFormat::Mono16, Some(0.8))
    );
    assert_eq!(
        whole.provenance.inputs["calibration"],
        serde_json::Value::Null
    );
    assert_eq!(
        whole.provenance.inputs["given"],
        json!({ "image": "frames" })
    );
    b.store.delete(&whole.results[0].dataset.id).unwrap();
    let tiled = batch(&rig, &request(&src, recipe, Some([16, 16])), &mut quiet()).unwrap();
    assert_eq!(read_all(&b.store, &tiled), read_all_of(&b.store, &tiled));
}

/// [`read_all`] again, through the store's listing, for a check that the result read back is
/// the one listed.
fn read_all_of(store: &Store, result: &BatchResult) -> BTreeMap<String, Vec<Samples>> {
    let listed = store
        .results(&result.results[0].dataset.source.clone().unwrap())
        .unwrap();
    assert_eq!(listed.len(), result.results.len());
    read_all(store, result)
}

#[test]
fn what_a_batch_cant_run_is_refused() {
    let b = Bench::new();
    let version = b.calibrate();
    let src = b.raw(Some(version));
    let uncalibrated = b.raw(None);
    let refused = |rig: &BatchRig<'_>, request: BatchRequest, says: &str| {
        let e = batch(rig, &request, &mut quiet()).unwrap_err();
        assert!(e.to_string().contains(says), "{e}\nnot: {says}");
        e
    };
    let rig = b.rig();
    let e = refused(
        &rig,
        request("nothing", denoise_and_colour(), None),
        "no dataset",
    );
    assert_eq!(e.kind(), ErrorKind::NotFound);
    // A result as the source.
    let made = batch(
        &rig,
        &request(&src, denoise_and_colour(), None),
        &mut quiet(),
    )
    .unwrap();
    refused(
        &rig,
        request(&made.results[0].dataset.id, denoise_and_colour(), None),
        "is a result",
    );
    // An input a batch can't give; two without saying which takes the frames; one that isn't.
    let mut other = denoise_and_colour();
    other.inputs.insert("psf".into(), PortType::Raw);
    refused(
        &rig,
        request(&src, other.clone(), None),
        "say which takes the frames",
    );
    refused(
        &rig,
        BatchRequest {
            frames: Some("raw".into()),
            ..request(&src, other, None)
        },
        "input `psf`, which a batch can't give",
    );
    refused(
        &rig,
        BatchRequest {
            frames: Some("frame".into()),
            ..request(&src, denoise_and_colour(), None)
        },
        "no input `frame`",
    );
    // Frames of another type than the dataset's.
    let grey = Recipe::from_json(
        &json!({
            "name": "grey", "inputs": { "image": { "kind": "image", "channels": 1, "sample": "u16" } },
            "nodes": [ { "id": "s", "node": "tetera.bilateral",
                         "params": { "sigma_spatial": 1.0, "sigma_range": 100 }, "inputs": { "image": "image" } } ],
            "outputs": { "s": "s.image" }
        })
        .to_string(),
    )
    .unwrap();
    refused(
        &rig,
        request(&src, grey, None),
        "the dataset's frames are a raw frame",
    );
    // Outputs no result holds: JPEG; and only a table.
    let mut jpeg = denoise_and_colour();
    jpeg.nodes.push(serde_json::from_value(json!({
        "id": "jpeg", "node": "tetera.jpeg", "params": { "quality": 80 }, "inputs": { "image": "colour.image" }
    })).unwrap());
    jpeg.outputs.insert("jpeg".into(), "jpeg.jpeg".into());
    refused(&rig, request(&src, jpeg, None), "output `jpeg`");
    let mut table = measured();
    table.outputs.retain(|k, _| k == "stats");
    refused(&rig, request(&src, table, None), "gives no image or frame");
    // Masters a dataset hasn't: none named; and the sets not given.
    refused(
        &rig,
        request(&uncalibrated, denoise_and_colour(), None),
        "calibration has none",
    );
    let without = BatchRig {
        calibrations: None,
        ..rig
    };
    refused(
        &without,
        request(&src, denoise_and_colour(), None),
        "needs the calibration sets",
    );
    // Without the sets, a dataset that names no calibration, or only half of one, has none.
    let halves = [
        None,
        Some(json!({ "objective": "10x" })),
        Some(json!({ "version": 1 })),
    ];
    for calibration in halves {
        let named = b.dataset_naming(bayer(), calibration.clone(), None);
        let request = request(&named, denoise_and_colour(), None);
        let why = check(&without, &request).unwrap_err();
        assert!(
            why.message().contains("calibration has none"),
            "{calibration:?}: {why}"
        );
    }
    // Tiles of nothing, whether the recipe could take tiles or not.
    refused(
        &rig,
        request(&src, denoise_and_colour(), Some([0, 16])),
        "tiles of 0 × 16",
    );
    refused(
        &rig,
        request(&src, measured(), Some([16, 0])),
        "tiles of 16 × 0",
    );
    // A flat the calibration hasn't: none named; a set without one. Darks a set hasn't.
    let mut flat_only = even();
    flat_only.inputs.remove("dark");
    flat_only.nodes.remove(0);
    flat_only.nodes[0].inputs.insert("raw".into(), "raw".into());
    refused(
        &rig,
        request(&uncalibrated, flat_only, None),
        "takes `flat`",
    );
    refused(&rig, request(&src, even(), None), "takes `flat`");
    b.calibrations
        .record(
            "5x",
            Measurement::Colour {
                white_balance: [1.0; 3],
                ccm: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
                error: 0.0,
                report: json!({}),
            },
        )
        .unwrap();
    let no_darks = b.raw_of("5x", 1);
    refused(
        &rig,
        request(&no_darks, denoise_and_colour(), None),
        "takes `dark`",
    );
    // An output of floats: Richardson–Lucy's.
    let grey = b.dataset(PixelFormat::Mono16, None, None);
    let floats = Recipe::from_json(
        &json!({
            "name": "deconvolved", "inputs": { "image": { "kind": "image", "channels": 1, "sample": "u16" } },
            "nodes": [ { "id": "rl", "node": "tetera.richardson_lucy",
                         "params": { "na": 0.25, "wavelength_um": 0.55, "pixel_um": 0.5, "iterations": 2 },
                         "inputs": { "image": "image" } } ],
            "outputs": { "rl": "rl.image" }
        })
        .to_string(),
    )
    .unwrap();
    refused(
        &rig,
        request(&grey, floats, None),
        "grey or RGB images of 8 or 16 bits",
    );
    assert!(b.store.results(&grey).unwrap().is_empty());
    assert!(b.store.results(&no_darks).unwrap().is_empty());
    // None of them left a result but the one made.
    assert_eq!(b.store.results(&src).unwrap().len(), 2);
    assert!(b.store.results(&uncalibrated).unwrap().is_empty());
}

#[test]
fn a_batchs_vram_is_a_tiles_or_a_frames() {
    // 21 bytes a pixel, and half again: a whole frame within the compute jobs' 1 GiB.
    let registry = Registry::stock();
    let recipe = Recipe::from_json(include_str!(
        "../../../tetera-pipeline/recipes/denoise-and-colour.json"
    ))
    .unwrap();
    let plan = Plan::new(&recipe, &registry).unwrap();
    let whole = vram(&plan, 5_472, 3_648, None);
    assert_eq!(whole, 5_472 * 3_648 * 21 * 3 / 2);
    assert!(whole < 1 << 30);
    // A tile of 1,024 and its halo of 6, the reach of 5 rounded up to even.
    assert_eq!(
        vram(&plan, 5_472, 3_648, Some([1_024, 1_024])),
        1_036 * 1_036 * 21 * 3 / 2
    );
    assert_eq!(
        vram(&plan, 500, 400, Some([1_024, 1_024])),
        500 * 400 * 21 * 3 / 2
    );
    // A recipe that can't run in tiles asks for a whole frame.
    let measuring = Plan::new(&measured(), &registry).unwrap();
    assert_eq!(
        vram(&measuring, 5_472, 3_648, Some([1_024, 1_024])),
        vram(&measuring, 5_472, 3_648, None)
    );
}

#[test]
#[cfg(feature = "cuda")]
fn a_batch_on_the_gpu_in_tiles_gives_what_the_cpu_does_whole() {
    if !tetera_compute::select::cuda_tests_enabled() {
        eprintln!("skipped: set TETERA_CUDA=1 to run CUDA tests");
        return;
    }
    let gpu = Bench::with(Compute::detect().unwrap());
    assert!(gpu.compute.cuda().is_some(), "TETERA_CUDA=1 and no GPU");
    let cpu = Bench::new();
    let mut got = Vec::new();
    for (b, tile) in [(&gpu, Some([16, 16])), (&cpu, None)] {
        let src = b.raw(Some(b.calibrate()));
        let r = batch(
            &b.rig(),
            &request(&src, denoise_and_colour(), tile),
            &mut quiet(),
        )
        .unwrap();
        got.push((r.provenance.backend.clone(), read_all(&b.store, &r)));
    }
    assert_eq!(got[0].0, "cuda");
    assert_eq!(
        got[0].1, got[1].1,
        "the GPU's tiles against the CPU's whole frames"
    );
}

#[test]
fn a_check_says_what_a_batch_would_do_and_runs_nothing() {
    let b = Bench::new();
    let src = b.raw(Some(b.calibrate()));
    let asked = request(&src, denoise_and_colour(), Some([16, 16]));
    let c = check(&b.rig(), &asked).unwrap();
    assert_eq!(c.frames, FRAMES);
    let plan = Plan::new(&c.provenance.recipe, &b.registry).unwrap();
    assert_eq!(c.vram, vram(&plan, W, H, Some([16, 16])));
    assert!(b.store.results(&src).unwrap().is_empty(), "nothing made");
    // The batch's provenance is the check's.
    let r = batch(&b.rig(), &asked, &mut quiet()).unwrap();
    assert_eq!(r.provenance, c.provenance);
    // And what the batch refuses, the check refuses.
    let e = check(&b.rig(), &request(&src, denoise_and_colour(), Some([0, 4]))).unwrap_err();
    assert!(e.to_string().contains("tiles of 0 × 4"), "{e}");
    let e = check(
        &b.rig(),
        &request(&r.results[0].dataset.id, denoise_and_colour(), None),
    )
    .unwrap_err();
    assert!(e.to_string().contains("is a result"), "{e}");
}

/// Colour from a raw frame, through the artifacts' fixture: each frame makes a table and the
/// mask it is about. `fails_at` is the run that fails.
fn made_by_an_extension(fails_at: Option<u64>) -> Recipe {
    let table = json!({ "artifact": { "name": "cells", "contents": {
        "kind": "table", "columns": [{ "name": "n", "type": "integer" }], "rows": [[1]],
    }}});
    let mask = json!({ "parts": [[0, "u8", 6]], "artifact": { "name": "mask", "frame": 90,
        "contents": { "kind": "image", "width": 3, "height": 2, "channels": 1, "sample": "u8" },
    }});
    let params = json!({ "make": [table, mask], "fails_at": fails_at });
    Recipe::from_json(
        &json!({
            "name": "made",
            "inputs": { "raw": { "kind": "raw" } },
            "nodes": [
                { "id": "rgb", "node": "tetera.demosaic", "inputs": { "raw": "raw" } },
                { "id": "makes", "node": "fixture.makes", "params": params,
                  "inputs": { "image": "rgb.image" } }
            ],
            "outputs": { "plain": "rgb.image", "through": "makes.image" }
        })
        .to_string(),
    )
    .unwrap()
}

/// A bench with the artifacts' fixture's node, and what keeps it loaded.
fn with_extension() -> (Bench, tetera_ext::Extensions) {
    let mut b = Bench::new();
    let provides = "nodes = [\"fixture.makes\"]\nworkflows = [\"fixture.keeps\"]";
    let mut extensions = crate::instrument::tests::fixture(&b._scratch.0, "artifacts", provides);
    assert_eq!(extensions.register_nodes(&mut b.registry), 1);
    (b, extensions)
}

#[test]
fn a_batchs_artifacts_are_kept_with_its_first_result_each_with_its_frame() {
    let (b, _extensions) = with_extension();
    let src = b.raw(None);
    let recipe = made_by_an_extension(None);
    // Asked for in tiles: an extension's node needs the whole frame, and makes its own once.
    let r = batch(
        &b.rig(),
        &request(&src, recipe.clone(), Some([16, 16])),
        &mut quiet(),
    )
    .unwrap();
    assert_eq!(r.provenance.tiles, None);
    let outputs: Vec<&str> = r.results.iter().map(|o| o.output.as_str()).collect();
    assert_eq!(outputs, ["plain", "through"]);
    let first = &r.results[0].dataset.id;
    let kept = b.store.artifacts(first).unwrap();
    assert_eq!(b.store.artifacts(&r.results[1].dataset.id).unwrap(), []);
    assert_eq!(b.store.artifacts(&src).unwrap(), []);
    let said: Vec<(&str, Option<u64>)> = kept.iter().map(|a| (a.name.as_str(), a.frame)).collect();
    let mut want = Vec::new();
    for t in 0..FRAMES {
        want.extend([("cells", Some(t)), ("mask", Some(t))]);
    }
    assert_eq!(said, want);
    for a in &kept {
        assert_eq!(a.key.as_deref(), Some(r.provenance.key.as_str()));
        assert_eq!(a.maker.extension.as_deref(), Some("org.example.artifacts"));
        assert_eq!(a.maker.id, "fixture.makes");
        assert_eq!(a.maker.parameters, recipe.nodes[1].params);
    }
    // Its samples are there to read.
    let folder = b._scratch.0.join("data").join(&r.results[0].dataset.path);
    assert!(
        folder
            .join("artifacts")
            .join(&kept[1].id)
            .join("image.ome.zarr")
            .is_dir()
    );
    // Again: reused, with the same artifacts.
    let again = batch(&b.rig(), &request(&src, recipe, None), &mut quiet()).unwrap();
    assert!(again.reused);
    assert_eq!(b.store.artifacts(first).unwrap(), kept);
}

#[test]
fn a_batch_that_fails_leaves_no_artifact() {
    let (b, _extensions) = with_extension();
    let src = b.raw(None);
    let why = batch(
        &b.rig(),
        &request(&src, made_by_an_extension(Some(1)), None),
        &mut quiet(),
    )
    .unwrap_err();
    assert!(why.to_string().contains("it is meant to fail"), "{why}");
    assert_eq!(b.store.results(&src).unwrap(), []);
    let results = b
        ._scratch
        .0
        .join("data")
        .join(b.store.dataset(&src).unwrap().path);
    let left = std::fs::read_dir(results.join("results")).map_or(0, Iterator::count);
    assert_eq!(left, 0);
}
