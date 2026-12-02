//! Extension nodes in the pipeline: registered beside the stock nodes, run in recipes, and
//! refused, whole, when they can't be pipeline nodes.

use super::Scratch;
use super::libraries::{library, workspace};
use crate::loader::Loaded;
use crate::nodes::{from_data, to_data};
use crate::{Extensions, Outcome, Writer};
use std::collections::BTreeMap;
use std::io::Cursor;
use tetera_compute::Compute;
use tetera_compute::imaging::MosaicLayout;
use tetera_core::frame::format::BayerPattern;
use tetera_ext_sdk::{Data, Description, Item, abi};
use tetera_imaging::{Image, Mosaic};
use tetera_pipeline::node::Origin;
use tetera_pipeline::{Context, Plan, Recipe, Registry, Value};

const ECHO_NODES: &str = r#"["echo.copy", "echo.count", "echo.twice", "echo.wrong", "echo.gap", "echo.fail", "echo.panic"]"#;

/// A package of crate `name`'s library as extension `id`, providing `nodes`.
fn package(name: &str, id: &str, nodes: &str) -> Vec<u8> {
    let library_path = format!("lib/lib{}.so", name.replace('-', "_"));
    let manifest = std::fs::read_to_string(
        workspace().join("extensions/samples/rust/ext-hello/manifest.toml"),
    )
    .unwrap()
    .replace("org.tetera.samples.hello", id)
    .replace("lib/libext_hello.so", &library_path)
    .replace("[\"hello.greet\"]", nodes);
    let mut writer = Writer::new();
    writer
        .file("manifest.toml", manifest.as_bytes())
        .unwrap()
        .file(&library_path, &std::fs::read(library(name)).unwrap())
        .unwrap();
    writer.finish().unwrap()
}

/// A start with `packages` installed: the extensions loaded, and the registry with theirs.
fn start(scratch: &Scratch, packages: &[(&str, &str, &str)]) -> (Extensions, Registry, usize) {
    let root = scratch.0.join("extensions");
    let extensions = Extensions::open(&root).unwrap();
    for (name, id, nodes) in packages {
        extensions
            .install(Cursor::new(package(name, id, nodes)))
            .unwrap();
    }
    drop(extensions);
    let mut extensions = Extensions::open(&root).unwrap();
    extensions.load();
    let mut registry = Registry::stock();
    let n = extensions.register_nodes(&mut registry);
    (extensions, registry, n)
}

fn run(
    registry: &Registry,
    recipe: &str,
    input: Value,
) -> tetera_core::Result<BTreeMap<String, Value>> {
    let mut plan = Plan::new(&Recipe::from_json(recipe).unwrap(), registry)?;
    let compute = Compute::cpu_only().unwrap();
    let context = Context { compute: &compute };
    plan.run(&context, BTreeMap::from([("image".to_owned(), input)]))
}

const INVERT: &str = r#"{
    "name": "inverted",
    "inputs": {"image": {"kind": "image", "channels": 1, "sample": "u16"}},
    "nodes": [{"id": "invert", "node": "samples.invert", "params": {"maximum": 4095}, "inputs": {"image": "image"}}],
    "outputs": {"image": "invert.image"}
}"#;

#[test]
fn an_extensions_nodes_register_beside_the_stock_nodes_and_say_whose_they_are() {
    let scratch = Scratch::new();
    let (extensions, registry, n) = start(
        &scratch,
        &[(
            "ext-invert",
            "org.tetera.samples.invert",
            r#"["samples.invert"]"#,
        )],
    );
    assert_eq!(n, 1);
    assert_eq!(extensions.loaded().len(), 1);
    let node = registry.find("samples.invert", None).unwrap();
    assert_eq!(
        node.descriptor().extension,
        Some(Origin {
            id: "org.tetera.samples.invert".into(),
            version: "0.1.0".into()
        })
    );
    let catalogue = registry.catalogue();
    let entries = catalogue.as_array().unwrap();
    let invert = entries
        .iter()
        .find(|d| d["id"] == "samples.invert")
        .unwrap();
    assert_eq!(
        invert["extension"],
        serde_json::json!({ "id": "org.tetera.samples.invert", "version": "0.1.0" })
    );
    assert_eq!(
        invert["backends"],
        serde_json::json!({ "cpu": true, "cuda": false })
    );
    assert!(invert["parameters"]["properties"]["maximum"].is_object());
    let crop = entries.iter().find(|d| d["id"] == "tetera.crop").unwrap();
    assert!(
        crop.get("extension").is_none(),
        "a stock node is no extension's"
    );
}

#[test]
fn a_recipe_runs_an_extensions_node_beside_the_stock_ones() {
    let scratch = Scratch::new();
    let (_, registry, _) = start(
        &scratch,
        &[(
            "ext-invert",
            "org.tetera.samples.invert",
            r#"["samples.invert"]"#,
        )],
    );
    let frame = Value::U16(Image::new(2, 2, 1, vec![0, 95, 4_000, 4_095]).unwrap());
    let out = run(&registry, INVERT, frame).unwrap();
    assert_eq!(
        out["image"],
        Value::U16(Image::new(2, 2, 1, vec![4_095, 4_000, 95, 0]).unwrap())
    );
    // With a stock node after it: the extension's output feeds Tetera's.
    let chained = r#"{
        "name": "chained",
        "inputs": {"image": {"kind": "image", "channels": 1, "sample": "u16"}},
        "nodes": [
            {"id": "invert", "node": "samples.invert", "params": {"maximum": 4095}, "inputs": {"image": "image"}},
            {"id": "crop", "node": "tetera.crop", "params": {"x": 1, "y": 0, "width": 1, "height": 2}, "inputs": {"image": "invert.image"}}
        ],
        "outputs": {"image": "crop.image"}
    }"#;
    let frame = Value::U16(Image::new(2, 2, 1, vec![0, 95, 4_000, 4_095]).unwrap());
    let out = run(&registry, chained, frame).unwrap();
    assert_eq!(
        out["image"],
        Value::U16(Image::new(1, 2, 1, vec![4_000, 0]).unwrap())
    );
    // A misspelt parameter: refused when the recipe is planned... or prepared.
    let misspelt = INVERT.replace("\"maximum\"", "\"maximm\"");
    let why = run(&registry, &misspelt, Value::Scalar(0.0)).unwrap_err();
    assert!(why.message().contains("unknown field `maximm`"), "{why}");
}

#[test]
fn a_recipe_naming_a_node_no_extension_gives_is_refused_naming_it() {
    let registry = Registry::stock();
    let problems = Plan::check(&Recipe::from_json(INVERT).unwrap(), &registry).unwrap_err();
    let said: Vec<String> = problems.iter().map(|p| format!("{p:?}")).collect();
    assert!(
        said.iter().any(|p| p.contains("samples.invert")),
        "{said:?}"
    );
}

#[test]
fn a_step_that_fails_or_panics_fails_its_run_not_the_server() {
    let scratch = Scratch::new();
    let (_, registry, n) = start(
        &scratch,
        &[("ext-fixture-echo", "org.example.echo", ECHO_NODES)],
    );
    assert_eq!(n, 7);
    let recipe = |node: &str| {
        format!(
            r#"{{"name": "echo", "inputs": {{"image": {{"kind": "image", "channels": 1, "sample": "u8"}}}},
            "nodes": [{{"id": "echo", "node": "{node}", "inputs": {{"image": "image"}}}}],
            "outputs": {{"image": "echo.image"}}}}"#
        )
    };
    let frame = || Value::U8(Image::new(1, 1, 1, vec![9]).unwrap());
    let why = run(&registry, &recipe("echo.fail"), frame()).unwrap_err();
    assert!(
        why.message()
            .contains("extension org.example.echo: `echo.fail` failed: a fixture's step fails"),
        "{why}"
    );
    let why = run(&registry, &recipe("echo.panic"), frame()).unwrap_err();
    assert!(why.message().contains("`echo.panic` panicked"), "{why}");
    // The same registry goes on.
    let out = run(&registry, &recipe("echo.copy"), frame()).unwrap();
    assert_eq!(out["image"], frame());
}

/// A table that is never called: the clash and descriptor tests don't run a step.
static NEVER: abi::ExtensionTable = tetera_ext_sdk::__glue::table_of(abi::ABI);

/// An extension of no library, giving `items`.
fn fake(id: &str, items: Vec<Item>) -> Loaded {
    let mut loaded = Loaded::fake(
        &NEVER,
        Description {
            nodes: items,
            ..Description::default()
        },
    );
    loaded.id = id.into();
    loaded
}

fn item(id: &str) -> Item {
    Item::node(
        tetera_ext_sdk::NodeDescriptor::new(id, "A node.")
            .input(tetera_ext_sdk::Port::new(
                "image",
                tetera_ext_sdk::PortType::ANY_IMAGE,
                "In.",
            ))
            .output(
                tetera_ext_sdk::Port::new("image", tetera_ext_sdk::PortType::ANY_IMAGE, "Out.")
                    .follows("image"),
            ),
        serde_json::json!({ "type": "object" }),
    )
}

/// Registers `fakes` on a fresh start: the registry, and why each refused one was.
fn register(fakes: Vec<Loaded>) -> (Registry, usize, Vec<String>, usize) {
    let scratch = Scratch::new();
    let mut extensions = Extensions::open(&scratch.0.join("extensions")).unwrap();
    for loaded in fakes {
        extensions.plan.extensions.push(crate::Planned {
            id: loaded.id.clone(),
            state: None,
            manifest: None,
            outcome: Outcome::Load,
        });
        extensions.loaded.push(loaded);
    }
    let mut registry = Registry::stock();
    let n = extensions.register_nodes(&mut registry);
    let whys = extensions
        .plan()
        .extensions
        .iter()
        .filter_map(|p| match &p.outcome {
            Outcome::Failed(why) => Some(why.clone()),
            _ => None,
        })
        .collect();
    (registry, n, whys, extensions.loaded().len())
}

#[test]
fn an_extension_clashing_with_a_node_registered_is_refused_whole() {
    let (registry, n, whys, left) = register(vec![
        fake(
            "org.example.one",
            vec![item("one.node"), item("tetera.crop")],
        ),
        fake("org.example.two", vec![item("two.node")]),
        fake("org.example.three", vec![item("two.node")]),
    ]);
    assert_eq!((n, left), (1, 1));
    assert_eq!(
        whys,
        [
            "node `tetera.crop` is registered already, by Tetera or another extension",
            "node `two.node` is registered already, by Tetera or another extension",
        ]
    );
    // Refused whole: none of the first's nodes is registered.
    assert!(registry.find("one.node", None).is_err());
    assert!(registry.find("two.node", None).is_ok());
}

#[test]
fn a_node_the_pipeline_cant_take_refuses_its_extension() {
    let edited = |id: &str, edit: fn(&mut serde_json::Map<String, serde_json::Value>)| {
        let mut i = item(id);
        edit(&mut i.more);
        fake(&format!("org.example.{}", id.replace('.', "-")), vec![i])
    };
    let (_, n, whys, left) = register(vec![
        fake("org.example.bare", vec![Item::new("bare.node")]),
        edited("bad.port", |m| m["inputs"][0]["name"] = "Image".into()),
        edited("on.gpu", |m| m["backends"]["cuda"] = true.into()),
        edited("is.fusable", |m| m["fusable"] = true.into()),
        edited("is.encoded", |m| {
            m["inputs"][0]["type"] = serde_json::json!({ "kind": "encoded", "format": "jpeg" });
        }),
    ]);
    assert_eq!((n, left), (0, 0));
    assert_eq!(whys.len(), 5, "{whys:?}");
    for (why, says) in whys.iter().zip([
        "node `bare.node`'s descriptor isn't the pipeline's: missing field `version`",
        "node `bad.port`: input `Image` isn't a lower-case word",
        "node `on.gpu` runs on the GPU: an extension's node runs on the CPU until P2.03c",
        "node `is.fusable` says it is fusable: fusion is the stock nodes'",
        "node `is.encoded`'s port `image` carries an encoded image, which ABI 1 doesn't",
    ]) {
        assert!(why.starts_with(says), "`{why}` isn't `{says}`");
    }
}

#[test]
fn each_kind_of_value_converts_both_ways() {
    let layout = MosaicLayout {
        width: 2,
        height: 1,
        pattern: BayerPattern::Gbrg,
        significant_bits: 12,
    };
    for pattern in [
        BayerPattern::Rggb,
        BayerPattern::Bggr,
        BayerPattern::Grbg,
        BayerPattern::Gbrg,
    ] {
        let raw =
            Value::Raw(Mosaic::new(MosaicLayout { pattern, ..layout }, vec![1, 4_095]).unwrap());
        assert_eq!(from_data(to_data(&raw).unwrap()).unwrap(), raw);
    }
    for value in [
        Value::U8(Image::new(2, 1, 3, vec![1, 2, 3, 4, 5, 6]).unwrap()),
        Value::U16(Image::new(1, 2, 1, vec![0, 65_535]).unwrap()),
        Value::F32(Image::new(1, 1, 4, vec![0.5, -1.0, 2.0, 0.0]).unwrap()),
        Value::Scalar(3.5),
        Value::Table(BTreeMap::from([("n".to_owned(), 1.0)])),
    ] {
        assert_eq!(from_data(to_data(&value).unwrap()).unwrap(), value);
    }
    let raw = to_data(&Value::Raw(Mosaic::new(layout, vec![1, 2]).unwrap())).unwrap();
    assert!(matches!(
        raw,
        Data::Raw {
            bayer: abi::bayer::GBRG,
            bits: 12,
            ..
        }
    ));
    let encoded = Value::Encoded(tetera_pipeline::Encoding::Jpeg, vec![0xff, 0xd8]);
    assert!(
        to_data(&encoded)
            .unwrap_err()
            .contains("which an extension's node doesn't take")
    );
    let bad = Data::Raw {
        width: 1,
        height: 1,
        bayer: 9,
        bits: 12,
        sites: vec![0],
    };
    assert!(
        from_data(bad)
            .unwrap_err()
            .message()
            .contains("a mosaic's tile 9")
    );
    let wide = Data::U8 {
        width: 1,
        height: 1,
        channels: 300,
        samples: vec![0; 300],
    };
    assert!(
        from_data(wide)
            .unwrap_err()
            .message()
            .contains("an image of 300 channels")
    );
}

#[test]
#[cfg(feature = "cuda")]
fn between_gpu_nodes_an_extensions_node_gets_its_values_on_the_host_each_copy_counted() {
    let _gpu = tetera_compute::cuda_or_skip!();
    let scratch = Scratch::new();
    let (_, registry, _) = start(
        &scratch,
        &[(
            "ext-invert",
            "org.tetera.samples.invert",
            r#"["samples.invert"]"#,
        )],
    );
    let recipe = r#"{
        "name": "between",
        "inputs": {"image": {"kind": "image", "channels": 1, "sample": "u16"}},
        "nodes": [
            {"id": "before", "node": "tetera.resize", "params": {"width": 32, "height": 16}, "inputs": {"image": "image"}},
            {"id": "invert", "node": "samples.invert", "params": {"maximum": 4095}, "inputs": {"image": "before.image"}},
            {"id": "after", "node": "tetera.resize", "params": {"width": 16, "height": 8}, "inputs": {"image": "invert.image"}}
        ],
        "outputs": {"image": "after.image"}
    }"#;
    let samples: Vec<u16> = (0..64 * 32).map(|i| (i % 4_096) as u16).collect();
    let input = || {
        BTreeMap::from([(
            "image".to_owned(),
            Value::U16(Image::new(64, 32, 1, samples.clone()).unwrap()),
        )])
    };
    let gpu = Compute::from_probe(&tetera_compute::SystemProbe).unwrap();
    let cpu = Compute::cpu_only().unwrap();
    let mut on_cpu = Plan::new(&Recipe::from_json(recipe).unwrap(), &registry).unwrap();
    let expected = on_cpu.run(&Context { compute: &cpu }, input()).unwrap();
    let mut plan = Plan::new(&Recipe::from_json(recipe).unwrap(), &registry).unwrap();
    let got = plan.run(&Context { compute: &gpu }, input()).unwrap();
    assert_eq!(got, expected, "the same on the GPU as on the CPU");
    let copies = plan.copies();
    // Up for the first resize, down for the extension's node, up for the second, down out.
    assert_eq!((copies.uploads, copies.downloads), (2, 2), "{copies:?}");
}
