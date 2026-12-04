//! `ext-colour` (P3.01), Tetera's first extension of its own, loaded as any other: its nodes
//! against the host's own colour science, which they don't share, and on the GPU against
//! themselves on the CPU.

use super::Scratch;
use super::nodes::start_lent;
use std::collections::BTreeMap;
use tetera_compute::Compute;
use tetera_imaging::Image;
use tetera_imaging::colorimetry::{delta_e00, srgb_lab};
use tetera_pipeline::{Context, Plan, Recipe, Registry, Value};

const NODES: &str = r#"["colour.lab", "colour.delta_e", "colour.delta_e_to"]"#;

/// `ext-colour` installed and loaded, with `permissions`, the start lent `gpu`.
fn loaded(scratch: &Scratch, permissions: &str, gpu: crate::Lent) -> Registry {
    let packages = [("ext-colour", "org.tetera.colour", NODES)];
    let (_, registry, n) = start_lent(scratch, &packages, permissions, gpu);
    assert_eq!(n, 3, "its three nodes");
    registry
}

/// A recipe of one node, `node` with `params`, from `inputs`, each a port type, to its image.
fn alone(node: &str, params: &str, inputs: &[(&str, &str)]) -> Recipe {
    let types: Vec<String> = inputs
        .iter()
        .map(|(n, t)| format!("\"{n}\": {t}"))
        .collect();
    let wired: Vec<String> = inputs
        .iter()
        .map(|(n, _)| format!("\"{n}\": \"{n}\""))
        .collect();
    let json = format!(
        r#"{{"name": "alone", "inputs": {{{}}},
        "nodes": [{{"id": "it", "node": "{node}", "params": {params}, "inputs": {{{}}}}}],
        "outputs": {{"image": "it.image"}}}}"#,
        types.join(", "),
        wired.join(", ")
    );
    Recipe::from_json(&json).unwrap()
}

/// `recipe` run on `compute` with `inputs`: its image's samples, and the plan's copies.
fn run(
    registry: &Registry,
    compute: &Compute,
    recipe: &Recipe,
    inputs: &[(&str, Value)],
) -> (Vec<f32>, tetera_pipeline::Copies) {
    let mut plan = Plan::new(recipe, registry).unwrap();
    let inputs = inputs
        .iter()
        .map(|(n, v)| ((*n).to_owned(), v.clone()))
        .collect::<BTreeMap<_, _>>();
    let out = plan.run(&Context { compute }, inputs).unwrap();
    let Some(Value::F32(image)) = out.get("image") else {
        panic!("not floats: {out:?}");
    };
    (image.data().to_vec(), plan.copies())
}

/// Numbers that look random, the same each run: `n` of them from `low` up to `high`.
fn numbers(n: usize, low: f64, high: f64) -> Vec<f64> {
    let mut state = 0x2545_f491_4f6c_dd1d_u64;
    (0..n)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            low + (high - low) * (state >> 11) as f64 / (1_u64 << 53) as f64
        })
        .collect()
}

/// sRGB's curve undone, as IEC 61966-2-1 gives it: the host has only the other way.
fn decode(v: f64) -> f64 {
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

const RGB8: &str = r#"{"kind": "image", "channels": 3, "sample": "u8"}"#;
const RGB16: &str = r#"{"kind": "image", "channels": 3, "sample": "u16"}"#;
const RGBF: &str = r#"{"kind": "image", "channels": 3, "sample": "f32"}"#;

#[test]
fn ext_colours_nodes_agree_with_the_hosts_own_colour_science() {
    let scratch = Scratch::new();
    let registry = loaded(&scratch, "[]", Err("none lent".into()));
    let cpu = Compute::cpu_only().unwrap();
    let close = |got: &[f32], want: &[f64], what: &str| {
        for (i, (g, w)) in got.iter().zip(want).enumerate() {
            assert!((f64::from(*g) - w).abs() < 1e-4, "{what} {i}: {g}, not {w}");
        }
        assert_eq!(got.len(), want.len(), "{what}");
    };

    // Every 8-bit level of grey, and colours, sRGB-encoded.
    let mut samples: Vec<u8> = (0..=255).flat_map(|v| [v, v, v]).collect();
    samples.extend(numbers(3 * 256, 0.0, 255.0).iter().map(|v| *v as u8));
    let n = samples.len() as u32 / 3;
    let image = Value::U8(Image::new(n, 1, 3, samples.clone()).unwrap());
    let recipe = alone("colour.lab", "{}", &[("image", RGB8)]);
    let (got, _) = run(&registry, &cpu, &recipe, &[("image", image)]);
    let want: Vec<f64> = samples
        .chunks(3)
        .flat_map(|p| srgb_lab([0, 1, 2].map(|k| decode(f64::from(p[k]) / 255.0))))
        .collect();
    close(&got, &want, "8 bits");

    // 12 bits in 16, linear; and floats, linear.
    let twelve: Vec<u16> = numbers(3 * 100, 0.0, 4_095.0)
        .iter()
        .map(|v| *v as u16)
        .collect();
    let image = Value::U16(Image::new(10, 10, 3, twelve.clone()).unwrap());
    let params = r#"{"encoding": "linear", "white": 4095}"#;
    let (got, _) = run(
        &registry,
        &cpu,
        &alone("colour.lab", params, &[("image", RGB16)]),
        &[("image", image)],
    );
    let want: Vec<f64> = twelve
        .chunks(3)
        .flat_map(|p| srgb_lab([0, 1, 2].map(|k| f64::from(p[k]) / 4_095.0)))
        .collect();
    close(&got, &want, "16 bits");
    let light: Vec<f32> = numbers(3 * 64, 0.0, 1.0)
        .iter()
        .map(|v| *v as f32)
        .collect();
    let image = Value::F32(Image::new(8, 8, 3, light.clone()).unwrap());
    let params = r#"{"encoding": "linear"}"#;
    let (got, _) = run(
        &registry,
        &cpu,
        &alone("colour.lab", params, &[("image", RGBF)]),
        &[("image", image)],
    );
    let want: Vec<f64> = light
        .chunks(3)
        .flat_map(|p| srgb_lab([0, 1, 2].map(|k| f64::from(p[k]))))
        .collect();
    close(&got, &want, "floats");

    // CIEDE2000 between pairs of colours, against the host's.
    let lab = |seed: usize| -> Vec<f32> {
        let l = numbers(1_000 + seed, 0.0, 100.0);
        let ab = numbers(2_000 + seed, -90.0, 90.0);
        (0..500)
            .flat_map(|i| [l[seed + i], ab[seed + 2 * i], ab[seed + 2 * i + 1]])
            .map(|v| v as f32)
            .collect()
    };
    let (first, second) = (lab(0), lab(7));
    let picture = |s: &Vec<f32>| Value::F32(Image::new(500, 1, 3, s.clone()).unwrap());
    let recipe = alone("colour.delta_e", "{}", &[("image", RGBF), ("other", RGBF)]);
    let inputs = [("image", picture(&first)), ("other", picture(&second))];
    let (got, _) = run(&registry, &cpu, &recipe, &inputs);
    let as_f64 = |s: &[f32]| [0, 1, 2].map(|k| f64::from(s[k]));
    let want: Vec<f64> = first
        .chunks(3)
        .zip(second.chunks(3))
        .map(|(p, q)| delta_e00(as_f64(p), as_f64(q)))
        .collect();
    close(&got, &want, "CIEDE2000");
}

#[test]
#[cfg(feature = "cuda")]
fn on_the_gpu_ext_colour_matches_itself_on_the_cpu_with_one_copy_each_way() {
    use crate::HostGpu;
    use tetera_compute::budget::VramBudgets;
    let backend = tetera_compute::cuda_or_skip!();
    let scratch = Scratch::new();
    let budget = VramBudgets::new(1 << 30)
        .reserve("extensions", 64 << 20)
        .unwrap();
    let gpu = HostGpu::new(backend, budget);
    let registry = loaded(&scratch, r#"["gpu"]"#, Ok(gpu.clone()));
    for node in ["colour.lab", "colour.delta_e", "colour.delta_e_to"] {
        let backends = registry.find(node, None).unwrap().descriptor().backends;
        assert!(backends.cpu && backends.cuda, "{node}: {backends:?}");
    }
    let on_gpu = Compute::from_probe(&tetera_compute::SystemProbe).unwrap();
    let cpu = Compute::cpu_only().unwrap();
    let twin = |recipe: &Recipe, inputs: &[(&str, Value)], tolerance: f32, what: &str| {
        let (want, _) = run(&registry, &cpu, recipe, inputs);
        let (got, copies) = run(&registry, &on_gpu, recipe, inputs);
        assert_eq!(got.len(), want.len(), "{what}");
        for (i, (g, w)) in got.iter().zip(&want).enumerate() {
            assert!(
                (g - w).abs() <= tolerance,
                "{what} {i}: {g} on the GPU, {w} on the CPU"
            );
        }
        assert_eq!(
            (copies.uploads, copies.downloads),
            (inputs.len() as u32, 1),
            "{what}: {copies:?}"
        );
    };

    // Odd sizes, past a block's edge, in each sample type.
    let (w, h) = (37, 11);
    let n = (3 * w * h) as usize;
    let u8s: Vec<u8> = numbers(n, 0.0, 255.0).iter().map(|v| *v as u8).collect();
    let u16s: Vec<u16> = numbers(n, 0.0, 4_095.0).iter().map(|v| *v as u16).collect();
    let fs: Vec<f32> = numbers(n, 0.0, 1.0).iter().map(|v| *v as f32).collect();
    let cases = [
        (Value::U8(Image::new(w, h, 3, u8s).unwrap()), RGB8, "{}"),
        (
            Value::U16(Image::new(w, h, 3, u16s).unwrap()),
            RGB16,
            r#"{"encoding": "linear", "white": 4095}"#,
        ),
        (
            Value::F32(Image::new(w, h, 3, fs).unwrap()),
            RGBF,
            r#"{"encoding": "linear"}"#,
        ),
    ];
    for (image, ty, params) in cases {
        let recipe = alone("colour.lab", params, &[("image", ty)]);
        twin(&recipe, &[("image", image)], 1e-3, ty);
    }

    // Differences, both formulas, to a picture and to one colour. The two pictures' colours
    // are unrelated: where two hues are exactly 180° apart, CIEDE2000 jumps, and 32-bit and
    // 64-bit floats may land on its two sides.
    let lab = |from: usize| -> Vec<f32> {
        let l = numbers(2 * n, 0.0, 100.0);
        let ab = numbers(2 * n, -90.0, 90.0);
        (from..from + n)
            .map(|i| if i % 3 == 0 { l[i] } else { ab[i] })
            .map(|v| v as f32)
            .collect()
    };
    let picture = |s: Vec<f32>| Value::F32(Image::new(w, h, 3, s).unwrap());
    let (first, second) = (picture(lab(0)), picture(lab(n)));
    for formula in ["cie76", "ciede2000"] {
        let params = format!(r#"{{"formula": "{formula}"}}"#);
        let recipe = alone(
            "colour.delta_e",
            &params,
            &[("image", RGBF), ("other", RGBF)],
        );
        let inputs = [("image", first.clone()), ("other", second.clone())];
        twin(&recipe, &inputs, 1e-3, formula);
        let params = format!(r#"{{"formula": "{formula}", "colour": [60, 20, -30]}}"#);
        let recipe = alone("colour.delta_e_to", &params, &[("image", RGBF)]);
        twin(&recipe, &[("image", first.clone())], 1e-3, formula);
    }
    assert_eq!(gpu.budget().used(), 0, "every buffer given back");
}
