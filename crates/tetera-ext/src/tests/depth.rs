//! The workflow `depth.map` (P3.06a), from `ext-depth`'s library, on a pretend z-stack of a
//! sloping section beside glass: each plane shows the section's detail as sharp as it is near
//! that plane, and noise everywhere.

use super::libraries::{library, workspace};
use crate::gpu::Lent;
use crate::loader::{Loaded, load_library};
use crate::workflows::{Answer, GRACE, Instrument, Run};
use crate::{Data, Manifest};
use serde_json::{Value as Json, json};
use std::sync::atomic::{AtomicBool, Ordering};
use tetera_core::{ErrorKind, Result};
use tetera_ext_sdk::instrument::{DatasetAbout, Geometry, Place, Position, Read, Request};
use tetera_store::artifact::kinds::SampleType;
use tetera_store::{ArtifactWriter, Contents, MadeArtifact, Maker, NewArtifact, Pixels};

/// A frame's width and height, pixels.
const SIZE: [usize; 2] = [120, 80];

/// Where the glass begins, pixels across: the section is to its left.
const GLASS: usize = 90;

/// A pixel at the sample, µm.
const PIXEL: f64 = 0.5;

/// The lowest plane, and the step from one to the next, µm.
const LOWEST: f64 = 100.0;
const STEP: f64 = 2.0;

/// The noise, a Gaussian's σ, in 8-bit levels.
const NOISE: f64 = 2.0;

/// The extension, loaded from its library, lent `gpu`.
fn loaded(gpu: Lent) -> Loaded {
    let path = workspace().join("extensions/rust/ext-depth/manifest.toml");
    let manifest = Manifest::parse(&std::fs::read_to_string(path).unwrap()).unwrap();
    load_library(&library("ext-depth"), &manifest, gpu, None).unwrap()
}

/// A random number generator: SplitMix64 (Steele, Lea and Flood, 2014).
struct Random(u64);

impl Random {
    fn uniform(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 11) as f64 / (1u64 << 53) as f64
    }

    /// A standard normal draw, by Box–Muller.
    fn normal(&mut self) -> f64 {
        let (u, v) = (1.0 - self.uniform(), self.uniform());
        (-2.0 * u.ln()).sqrt() * (std::f64::consts::TAU * v).cos()
    }
}

/// The section's height at `x` pixels across, µm: from 104 at the left to 110 at the glass.
fn surface(x: usize) -> f64 {
    104.0 + 6.0 * x as f64 / GLASS as f64
}

/// How much of its detail the section shows `defocus` µm from it: a Gaussian of 1.5 µm.
fn sharpness(defocus: f64) -> f64 {
    (-defocus * defocus / (2.0 * 1.5 * 1.5)).exp()
}

/// A pretend z-stack: its frames, each with its place and name, and what the workflow keeps.
struct Stack<'a> {
    about: DatasetAbout,
    frames: Vec<Vec<u8>>,
    kept: Vec<MadeArtifact>,
    lent: u64,
    /// How many times each frame was read, and the progress told, in the last run.
    reads: Vec<usize>,
    told: Vec<f64>,
    /// The run is cancelled once it says it is this far.
    cancel_at: Option<f64>,
    cancel: &'a AtomicBool,
    /// The GPU its server lends (P3.06b).
    gpu: Lent,
}

impl<'a> Stack<'a> {
    /// `tiles` stacks of `planes` planes from [`LOWEST`], [`STEP`] apart, one after another,
    /// each tile 100 µm to the right of the last; named for its tile if there is more than one.
    fn new(tiles: usize, planes: usize, seed: u64, cancel: &'a AtomicBool) -> Self {
        let mut random = Random(seed);
        // The section's detail: each pixel its own level, about mid grey.
        let detail: Vec<f64> = (0..SIZE[0] * SIZE[1])
            .map(|_| 80.0 * (random.uniform() - 0.5))
            .collect();
        let (mut each, mut frames) = (Vec::new(), Vec::new());
        for tile in 0..tiles {
            for k in 0..planes {
                let z = LOWEST + STEP * k as f64;
                let mut samples = Vec::with_capacity(SIZE[0] * SIZE[1] * 3);
                for y in 0..SIZE[1] {
                    for x in 0..SIZE[0] {
                        let shown = if x < GLASS {
                            detail[y * SIZE[0] + x] * sharpness(z - surface(x))
                        } else {
                            0.0
                        };
                        let level = 128.0 + shown + NOISE * random.normal();
                        let v = level.round().clamp(0.0, 255.0) as u8;
                        samples.extend_from_slice(&[v, v.saturating_sub(20), v / 2 + 100]);
                    }
                }
                frames.push(samples);
                let name = (tiles > 1).then(|| format!("r1c{} z{}", tile + 1, k + 1));
                each.push(Place {
                    position: Some(Position {
                        x: 100.0 * tile as f64,
                        y: 50.0,
                        z,
                    }),
                    time_ms: frames.len() as f64,
                    name,
                });
            }
        }
        let plan = (tiles > 1).then(|| json!({ "kind": "tiled_stack", "planes": planes }));
        let about = DatasetAbout {
            id: "ds-stack".into(),
            name: "stack".into(),
            frames: frames.len() as u64,
            width: SIZE[0] as u32,
            height: SIZE[1] as u32,
            bayer: Some("RGGB".into()),
            bits: 12,
            pixel_size_um: PIXEL,
            objective: None,
            each,
            geometry: Geometry {
                pixel_size_um: PIXEL,
                width: SIZE[0] as u32,
                height: SIZE[1] as u32,
                angle_deg: 0.0,
                camera_to_stage: [[PIXEL, 0.0], [0.0, PIXEL]],
                calibration: Some(1),
            },
            plan,
        };
        Self {
            about,
            reads: vec![0; frames.len()],
            frames,
            kept: Vec::new(),
            lent: 0,
            told: Vec::new(),
            cancel_at: None,
            cancel,
            gpu: Err("a test's server lends none".into()),
        }
    }

    /// Runs the workflow on it with `params` besides the dataset's.
    fn map(&mut self, params: Json) -> Result<Json> {
        self.reads = vec![0; self.frames.len()];
        self.told.clear();
        self.kept.clear();
        let mut params = params;
        params["dataset"] = self.about.id.clone().into();
        let cancel = self.cancel;
        let loaded = loaded(self.gpu.clone());
        let run = Run {
            instrument: self,
            cancelled: &|| cancel.load(Ordering::Relaxed),
            overdue: &|| {},
            grace: GRACE,
        };
        loaded.run_workflow("depth.map", &params, run)
    }

    /// The artifact kept as `name`: its contents and its one part.
    fn kept(&self, name: &str) -> (&Contents, &Pixels) {
        let made = self.kept.iter().find(|m| m.new.name == name).unwrap();
        assert_eq!(made.parts.len(), 1, "{name}");
        (&made.new.contents, &made.parts[0])
    }

    /// The artifact kept as `name`, 32-bit floats in one channel: them.
    fn floats(&self, name: &str) -> &[f32] {
        let (contents, pixels) = self.kept(name);
        assert_eq!(
            contents,
            &Contents::Image {
                width: SIZE[0] as u32,
                height: SIZE[1] as u32,
                channels: 1,
                sample: SampleType::F32,
                pixel_size_um: Some(PIXEL),
            }
        );
        let Pixels::F32(values) = pixels else {
            panic!("{name} isn't in floats");
        };
        values
    }
}

impl Instrument for Stack<'_> {
    fn ask(&mut self, request: Request) -> Result<Answer> {
        match request {
            Request::DatasetInfo { dataset } => {
                assert_eq!(dataset, self.about.id);
                Answer::of(&self.about)
            }
            Request::ReadFrame { index, recipe, .. } => {
                assert_eq!(recipe.as_deref(), Some("raw-to-colour"));
                self.lent += 1;
                self.reads[index as usize] += 1;
                let read = Read {
                    frame: self.lent,
                    position: self.about.each[index as usize].position,
                    numbers: Default::default(),
                };
                Ok(Answer {
                    frame: Some(Data::U8 {
                        width: SIZE[0] as u32,
                        height: SIZE[1] as u32,
                        channels: 3,
                        samples: self.frames[index as usize].clone(),
                    }),
                    ..Answer::of(&read)?
                })
            }
            Request::Progress { done, .. } => {
                self.told.push(done);
                if self.cancel_at.is_some_and(|at| done >= at) {
                    self.cancel.store(true, Ordering::Relaxed);
                }
                Answer::of(&())
            }
            Request::Release { .. } => Answer::of(&()),
            other => panic!("not asked of a compute workflow: {other:?}"),
        }
    }

    fn keep(&mut self, made: MadeArtifact, dataset: Option<String>) -> Result<()> {
        assert_eq!(dataset.as_deref(), Some(self.about.id.as_str()));
        self.kept.push(made);
        Ok(())
    }

    fn begin(&mut self, _: NewArtifact, _: Maker, _: Option<String>) -> Result<ArtifactWriter> {
        panic!("depth.map writes no pyramid")
    }
}

/// The variance of `rgb`'s green over the section, away from its edges and the glass.
fn variance(rgb: &[u8]) -> f64 {
    let values: Vec<f64> = (6..SIZE[1] - 6)
        .flat_map(|y| (6..GLASS - 6).map(move |x| f64::from(rgb[(y * SIZE[0] + x) * 3 + 1])))
        .collect();
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / values.len() as f64
}

#[test]
fn a_stack_s_depth_follows_the_section_and_the_glass_is_marked() {
    let never = AtomicBool::new(false);
    let mut stack = Stack::new(1, 9, 3, &never);
    // Its window small for its noise, so that a curve over glass may still rise to a third:
    // its least confidence above that.
    let asked = json!({ "window_radius": 4, "min_confidence": 0.5 });
    let got = stack.map(asked).unwrap();
    // Each frame read twice: once for the peaks, once for the picture.
    assert_eq!(stack.reads, [2; 9]);
    let told = stack.told.clone();
    assert_eq!(told.len(), 18);
    assert!(told.windows(2).all(|w| w[0] < w[1]), "{told:?}");
    assert!(
        (told[0] - 0.5 / 9.0).abs() < 1e-12
            && (told[8] - 0.5).abs() < 1e-12
            && (told[9] - 0.5 - 0.5 / 9.0).abs() < 1e-12
            && (told[17] - 1.0).abs() < 1e-12,
        "{told:?}"
    );
    assert_eq!(got["planes"], 9);
    assert_eq!(got["frames"], json!([0, 1, 2, 3, 4, 5, 6, 7, 8]));
    assert_eq!(got["z_um"][8], LOWEST + 8.0 * STEP);
    // The dataset doesn't say its objective: second differences a pixel apart.
    assert_eq!(
        [
            &got["spacing"],
            &got["window_radius"],
            &got["min_confidence"]
        ],
        [&json!(1), &json!(4), &json!(0.5)]
    );
    assert_eq!(got["tile"], Json::Null);
    let names: Vec<&str> = stack.kept.iter().map(|m| m.new.name.as_str()).collect();
    assert_eq!(names, ["depth", "confidence", "all in focus"]);
    let ids: Vec<&str> = stack.kept.iter().map(|m| m.id.as_str()).collect();
    assert_eq!(
        ids,
        [&got["depth"], &got["confidence"], &got["all_in_focus"]].map(|v| v.as_str().unwrap())
    );
    // Over the section, away from the glass and the frame's edge by more than the window:
    // within a tenth of the step of its height, and sure. At the frame's edge the window is
    // cut to the side of it that the slope takes up, as much as its half's rise, 0.27 µm.
    let depth = stack.floats("depth");
    let confidence = stack.floats("confidence");
    let (mut inside, mut edge, mut least) = ((0.0f64, 0, 0), 0.0f64, 1.0f32);
    for y in 0..SIZE[1] {
        for x in 0..GLASS - 6 {
            let p = y * SIZE[0] + x;
            let off = (f64::from(depth[p]) - surface(x)).abs();
            if x < 6 {
                edge = edge.max(off);
            } else if off > inside.0 {
                inside = (off, x, y);
            }
            least = least.min(confidence[p]);
        }
    }
    assert!(inside.0 < 0.1 * STEP, "a depth {inside:?} µm off");
    assert!(edge < 0.3, "a depth at the edge {edge} µm off");
    assert!(least > 0.8, "a confidence of {least} over the section");
    // Over the glass, there is only noise: each pixel marked, its confidence low. At the
    // frame's edge its window is cut, its noise less averaged, and it may be kept.
    let mut most = 0.0f32;
    for y in 6..SIZE[1] - 6 {
        for x in GLASS + 6..SIZE[0] - 6 {
            let p = y * SIZE[0] + x;
            assert!(depth[p].is_nan(), "({x}, {y}): {}", depth[p]);
            most = most.max(confidence[p]);
        }
    }
    assert!(most < 0.5, "a confidence of {most} over the glass");
    let marked = got["marked"].as_u64().unwrap() as usize;
    let glass = (SIZE[0] - GLASS) * SIZE[1];
    assert!(
        marked >= (SIZE[0] - GLASS - 6) * SIZE[1] && marked <= glass + 6 * SIZE[1],
        "{got}"
    );
    assert_eq!(marked, depth.iter().filter(|d| d.is_nan()).count());
    let at_edge = got["at_edge"].as_u64().unwrap();
    assert_eq!(got["unsure"].as_u64().unwrap() + at_edge, marked as u64);
    let median = got["depth_um"]["median"].as_f64().unwrap();
    assert!((median - 107.0).abs() < 0.3, "{got}");
    // All in focus: sharper over the section than any plane.
    let (contents, pixels) = stack.kept("all in focus");
    assert!(matches!(
        contents,
        Contents::Image {
            channels: 3,
            sample: SampleType::U8,
            ..
        }
    ));
    let Pixels::U8(focused) = pixels else {
        panic!("not 8-bit")
    };
    let sharp = variance(focused);
    for (k, frame) in stack.frames.iter().enumerate() {
        let plane = variance(frame);
        assert!(sharp > 1.3 * plane, "plane {k}: {plane} against {sharp}");
    }
}

#[test]
fn a_tiled_stack_s_tile_is_mapped_alone() {
    let never = AtomicBool::new(false);
    let mut stack = Stack::new(2, 5, 4, &never);
    let why = stack.map(json!({})).unwrap_err();
    assert!(
        why.message()
            .contains("is a tiled z-stack: name one of its tiles, such as \"r1c1\""),
        "{why}"
    );
    assert_eq!(stack.reads, [0; 10], "refused before reading a frame");
    let got = stack
        .map(json!({ "tile": "r1c2", "spacing": 2, "window_radius": 3 }))
        .unwrap();
    assert_eq!(stack.reads, [0, 0, 0, 0, 0, 2, 2, 2, 2, 2]);
    assert_eq!(got["frames"], json!([5, 6, 7, 8, 9]));
    assert_eq!(
        [&got["tile"], &got["spacing"], &got["window_radius"]],
        [&json!("r1c2"), &json!(2), &json!(3)]
    );
    let names: Vec<&str> = stack.kept.iter().map(|m| m.new.name.as_str()).collect();
    assert_eq!(
        names,
        ["r1c2, depth", "r1c2, confidence", "r1c2, all in focus"]
    );
    // Without its objective, the second differences a pixel apart, and the window twice that.
    let got = stack.map(json!({ "tile": "r1c1" })).unwrap();
    assert_eq!(stack.reads, [2, 2, 2, 2, 2, 0, 0, 0, 0, 0]);
    assert_eq!(
        [
            &got["spacing"],
            &got["window_radius"],
            &got["min_confidence"]
        ],
        [&json!(1), &json!(2), &json!(0.2)]
    );
    // A spacing asked for, and the window twice it.
    let got = stack.map(json!({ "tile": "r1c1", "spacing": 3 })).unwrap();
    assert_eq!(
        [&got["spacing"], &got["window_radius"]],
        [&json!(3), &json!(6)]
    );
}

#[test]
fn a_cancel_while_blending_keeps_nothing() {
    let cancel = AtomicBool::new(false);
    let mut stack = Stack::new(1, 7, 5, &cancel);
    stack.cancel_at = Some(0.6);
    let why = stack.map(json!({})).unwrap_err();
    assert_eq!(why.kind(), ErrorKind::Cancelled, "{why}");
    assert!(stack.kept.is_empty());
    assert!(stack.reads.iter().sum::<usize>() < 14, "{:?}", stack.reads);
}

#[test]
fn a_stack_that_moves_across_or_isn_t_in_colour_is_refused() {
    let never = AtomicBool::new(false);
    let mut stack = Stack::new(1, 5, 6, &never);
    if let Some(p) = stack.about.each[3].position.as_mut() {
        p.x += 2.0;
    }
    let why = stack.map(json!({})).unwrap_err();
    assert!(
        why.message().contains("frame 3 is at (2.0, 50.0) µm"),
        "{why}"
    );
    assert_eq!(stack.reads, [0; 5]);
    let mut stack = Stack::new(1, 5, 6, &never);
    stack.about.height = 60;
    let why = stack.map(json!({})).unwrap_err();
    assert!(
        why.message()
            .contains("is 120 × 80 in 3 channels: 120 × 60 in colour was expected"),
        "{why}"
    );
    let why = stack.map(json!({ "window_radius": 0 })).unwrap_err();
    assert!(
        why.message().contains("a window's radius of 0 pixels"),
        "{why}"
    );
}

#[test]
fn without_a_gpu_it_runs_on_the_cpu_unless_the_gpu_is_asked_for() {
    let never = AtomicBool::new(false);
    let mut stack = Stack::new(1, 5, 7, &never);
    let got = stack.map(json!({})).unwrap();
    assert_eq!(got["device"], "cpu");
    // The host says why it refused in the call's failure, which a run that goes on drops.
    let why = got["cpu_because"].as_str().unwrap();
    assert!(
        why.starts_with("its kernels weren't loaded on a GPU the server lends: ")
            || why.contains("it was built without its kernels"),
        "{got}"
    );
    let seconds = &got["seconds"];
    let [all, reading, computing, keeping] =
        ["all", "reading", "computing", "keeping"].map(|k| seconds[k].as_f64().unwrap());
    assert!(
        reading > 0.0 && computing > 0.0 && keeping >= 0.0,
        "{seconds}"
    );
    assert!(
        (reading + computing + keeping - all).abs() < 1e-6,
        "{seconds}"
    );
    let got = stack.map(json!({ "device": "cpu" })).unwrap();
    assert_eq!(
        [&got["device"], &got["cpu_because"]],
        [&json!("cpu"), &Json::Null]
    );
    let why = stack.map(json!({ "device": "gpu" })).unwrap_err();
    assert!(
        why.message()
            .contains("gpu_module: the server lends no GPU: a test's server lends none")
            || why.message().contains("it was built without its kernels"),
        "{why}"
    );
    assert!(why.message().contains("on the GPU: "), "{why}");
    assert_eq!(stack.reads, [0; 5], "refused before reading a frame");
    let why = stack.map(json!({ "device": "tpu" })).unwrap_err();
    assert!(why.message().contains("unknown variant `tpu`"), "{why}");
}

#[cfg(feature = "cuda")]
mod on_the_gpu {
    use super::*;
    use crate::HostGpu;
    use tetera_compute::budget::VramBudgets;

    /// The host's GPU, the extensions' budget `limit` bytes; or the test skipped.
    macro_rules! gpu_or_skip {
        ($limit:expr) => {{
            let backend = tetera_compute::cuda_or_skip!();
            let budgets = VramBudgets::new(1 << 30);
            HostGpu::new(backend, budgets.reserve("extensions", $limit).unwrap())
        }};
    }

    /// The artifact kept as `name`, in 8-bit colour: its samples.
    fn colour<'s>(stack: &'s Stack<'_>, name: &str) -> &'s [u8] {
        let Pixels::U8(samples) = stack.kept(name).1 else {
            panic!("{name} isn't 8-bit");
        };
        samples
    }

    #[test]
    fn on_the_gpu_its_maps_are_the_cpus_twins() {
        let gpu = gpu_or_skip!(64 << 20);
        let never = AtomicBool::new(false);
        let mut stack = Stack::new(1, 9, 3, &never);
        stack.gpu = Ok(gpu.clone());
        for asked in [
            json!({ "window_radius": 4, "min_confidence": 0.5 }),
            json!({}),
            json!({ "spacing": 3, "min_confidence": 0 }),
        ] {
            let mut on = |device: &str| {
                let mut params = asked.clone();
                params["device"] = device.into();
                let got = stack.map(params).unwrap();
                assert_eq!(got["device"], device);
                let kept = ["depth", "confidence"].map(|n| stack.floats(n).to_vec());
                (got, kept, colour(&stack, "all in focus").to_vec())
            };
            let (cpu, [depth, sure], picture) = on("cpu");
            let (gpu_got, [gpu_depth, gpu_sure], gpu_picture) = on("gpu");
            assert_eq!(gpu_got["cpu_because"], Json::Null);
            for key in ["marked", "at_edge", "unsure", "spacing", "window_radius"] {
                assert_eq!(gpu_got[key], cpu[key], "{key}");
            }
            // Within a hundredth of a step, the spec's; the same marked.
            let mut most = 0.0f32;
            for (c, g) in depth.iter().zip(&gpu_depth) {
                assert_eq!(c.is_nan(), g.is_nan(), "{c} and {g}");
                if !c.is_nan() {
                    most = most.max((c - g).abs());
                }
            }
            assert!(f64::from(most) <= 0.01 * STEP, "{most} µm apart: {asked}");
            assert_eq!(sure, gpu_sure, "the confidence, bit for bit: {asked}");
            let off = picture.iter().zip(&gpu_picture);
            let most = off.map(|(c, g)| c.abs_diff(*g)).max().unwrap();
            assert!(most <= 1, "the picture {most} levels apart: {asked}");
        }
        assert_eq!(
            gpu.budget().used(),
            0,
            "every buffer freed as its run ended"
        );
    }

    #[test]
    fn a_stack_too_big_for_the_budget_runs_on_the_cpu_unless_the_gpu_is_asked_for() {
        // 120 × 80 pixels at 33 bytes each are 309 KiB: past a budget of 256.
        let gpu = gpu_or_skip!(256 << 10);
        let never = AtomicBool::new(false);
        let mut stack = Stack::new(1, 5, 8, &never);
        stack.gpu = Ok(gpu.clone());
        let got = stack.map(json!({})).unwrap();
        assert_eq!(got["device"], "cpu");
        let why = got["cpu_because"].as_str().unwrap();
        assert!(
            why.starts_with("its buffers, 0.3 MiB for 120 × 80 pixels, weren't granted: "),
            "{why}"
        );
        let why = stack.map(json!({ "device": "gpu" })).unwrap_err();
        assert!(why.message().contains("gpu_alloc: "), "{why}");
        assert!(why.message().contains("on the GPU: its buffers"), "{why}");
        assert_eq!(stack.reads, [0; 5], "refused before reading a frame");
        assert_eq!(gpu.budget().used(), 0);
    }

    #[test]
    fn a_cancel_on_the_gpu_frees_its_buffers() {
        let gpu = gpu_or_skip!(64 << 20);
        let cancel = AtomicBool::new(false);
        let mut stack = Stack::new(1, 7, 5, &cancel);
        stack.gpu = Ok(gpu.clone());
        stack.cancel_at = Some(0.6);
        let why = stack.map(json!({ "device": "gpu" })).unwrap_err();
        assert_eq!(why.kind(), ErrorKind::Cancelled, "{why}");
        assert!(stack.kept.is_empty());
        assert_eq!(gpu.budget().used(), 0, "freed at the cancel");
    }
}
