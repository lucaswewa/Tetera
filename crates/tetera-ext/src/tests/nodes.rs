//! Extension nodes in the pipeline: registered beside the stock nodes, run in recipes, and
//! refused, whole, when they can't be pipeline nodes.

use super::libraries::{library, workspace};
use super::{Scratch, python, python_or_skip};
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

/// A package of crate `name`'s library as extension `id`, providing `nodes`, naming
/// `permissions`.
pub(super) fn package(name: &str, id: &str, nodes: &str, permissions: &str) -> Vec<u8> {
    let library_path = format!("lib/lib{}.so", name.replace('-', "_"));
    let manifest = std::fs::read_to_string(
        workspace().join("extensions/samples/rust/ext-hello/manifest.toml"),
    )
    .unwrap()
    .replace("org.tetera.samples.hello", id)
    .replace("lib/libext_hello.so", &library_path)
    .replace("[\"hello.greet\"]", nodes)
    .replace(
        "kind = \"rust\"",
        &format!("kind = \"rust\"\npermissions = {permissions}"),
    );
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
    start_lent(scratch, packages, "[]", Err("none lent".into()))
}

/// The same, each package naming `permissions`, the start lent `gpu`.
pub(super) fn start_lent(
    scratch: &Scratch,
    packages: &[(&str, &str, &str)],
    permissions: &str,
    gpu: crate::Lent,
) -> (Extensions, Registry, usize) {
    let root = scratch.0.join("extensions");
    let extensions = Extensions::open(&root).unwrap();
    for (name, id, nodes) in packages {
        let bytes = package(name, id, nodes, permissions);
        extensions.install(Cursor::new(bytes)).unwrap();
    }
    drop(extensions);
    let mut extensions = Extensions::open(&root).unwrap();
    extensions.lend_gpu(gpu);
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
    let catalogue = serde_json::to_value(registry.catalogue()).unwrap();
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
fn a_recipes_run_has_the_artifacts_its_extensions_node_made() {
    let scratch = Scratch::new();
    let node = "[\"fixture.makes\"]\nworkflows = [\"fixture.keeps\"]";
    let (_extensions, registry, n) = start(
        &scratch,
        &[("ext-fixture-artifacts", "org.example.artifacts", node)],
    );
    assert_eq!(n, 1);
    let recipe = r##"{
        "name": "made",
        "inputs": { "image": { "kind": "image", "channels": 1, "sample": "u8" } },
        "nodes": [{ "id": "makes", "node": "fixture.makes", "inputs": { "image": "image" },
                    "params": { "make": [{ "artifact": { "name": "a", "contents": {
                        "kind": "report", "markdown": "# A" } } }] } }],
        "outputs": { "image": "makes.image" }
    }"##;
    let mut plan = Plan::new(&Recipe::from_json(recipe).unwrap(), &registry).unwrap();
    let compute = Compute::cpu_only().unwrap();
    let context = Context { compute: &compute };
    let image = Value::U8(Image::new(2, 1, 1, vec![1, 2]).unwrap());
    let inputs = BTreeMap::from([("image".to_owned(), image)]);
    plan.run(&context, inputs).unwrap();
    let made = plan.take_artifacts();
    assert_eq!(made.len(), 1);
    assert_eq!(made[0].maker.id, "fixture.makes");
    assert_eq!(made[0].new.name, "a");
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
            panels: Vec::new(),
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
        edited("on.gpu", |m| {
            m["backends"] = serde_json::json!({ "cpu": false, "cuda": true });
        }),
        edited("on.nothing", |m| m["backends"]["cpu"] = false.into()),
        edited("is.fusable", |m| m["fusable"] = true.into()),
        edited("is.encoded", |m| {
            m["inputs"][0]["type"] = serde_json::json!({ "kind": "encoded", "format": "jpeg" });
        }),
    ]);
    assert_eq!((n, left), (0, 0));
    assert_eq!(whys.len(), 6, "{whys:?}");
    for (why, says) in whys.iter().zip([
        "node `bare.node`'s descriptor isn't the pipeline's: missing field `version`",
        "node `bad.port`: input `Image` isn't a lower-case word",
        "node `on.gpu` runs on the GPU alone, which needs the `gpu` permission, and \
         org.example.on-gpu's manifest doesn't name it",
        "node `on.nothing` runs neither on the CPU nor on the GPU",
        "node `is.fusable` says it is fusable: fusion is the stock nodes'",
        "node `is.encoded`'s port `image` carries an encoded image, which ABI 1 doesn't",
    ]) {
        assert!(why.starts_with(says), "`{why}` isn't `{says}`");
    }
}

#[test]
fn a_node_on_the_gpu_runs_there_with_the_permission_and_on_the_cpu_without_it() {
    let both = |m: &mut serde_json::Map<String, serde_json::Value>| {
        m["backends"] = serde_json::json!({ "cpu": true, "cuda": true });
    };
    let alone = |m: &mut serde_json::Map<String, serde_json::Value>| {
        m["backends"] = serde_json::json!({ "cpu": false, "cuda": true });
    };
    let with = |id: &str, permitted: bool, edit: fn(&mut serde_json::Map<_, _>)| {
        let mut i = item(id);
        edit(&mut i.more);
        let mut loaded = fake(&format!("org.example.{}", id.replace('.', "-")), vec![i]);
        loaded.gpu = std::sync::Arc::new(crate::gpu::Access::new(
            &loaded.id,
            permitted,
            Err("none lent".into()),
        ));
        loaded
    };
    let (mut registry, n, whys, _) = register(vec![
        with("both.allowed", true, both),
        with("both.not", false, both),
        with("alone.allowed", true, alone),
    ]);
    assert_eq!((n, whys.len()), (3, 0), "{whys:?}");
    let backends = |id: &str| registry.find(id, None).unwrap().descriptor().backends;
    assert!(backends("both.allowed").cuda && backends("both.allowed").cpu);
    assert!(
        !backends("both.not").cuda,
        "without the permission, the CPU alone"
    );
    assert!(backends("alone.allowed").cuda && !backends("alone.allowed").cpu);
    // Without a GPU, the node on the GPU alone is unavailable, its extension named.
    registry.without_gpu("asked for the CPU");
    let catalogue = serde_json::to_value(registry.catalogue()).unwrap();
    let entry = catalogue
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == "alone.allowed")
        .unwrap();
    assert_eq!(
        entry["unavailable"],
        "it runs on the GPU alone, and there is none: asked for the CPU"
    );
    assert_eq!(entry["extension"]["id"], "org.example.alone-allowed");
}

#[test]
#[cfg(feature = "cuda")]
fn a_value_on_the_gpu_is_lent_by_its_address_and_pitch_and_made_there_packed() {
    use abi::Kind;
    use tetera_imaging::{DeviceImage, DeviceMosaic};
    use tetera_pipeline::port::OnDevice;
    let gpu = tetera_compute::cuda_or_skip!();
    let layout = MosaicLayout {
        width: 6,
        height: 4,
        pattern: BayerPattern::Grbg,
        significant_bits: 12,
    };
    let mosaic = Mosaic::new(layout, (0..24).collect()).unwrap();
    let on_gpu = DeviceMosaic::upload(&gpu, &mosaic).unwrap();
    let address = gpu.address(on_gpu.buffer());
    let value = Value::DeviceRaw(OnDevice::new(on_gpu));
    let lent = crate::device::lend(&gpu, &value).unwrap();
    assert_eq!(
        (lent.kind, lent.width, lent.height, lent.channels),
        (Kind::DEVICE_RAW, 6, 4, 1)
    );
    assert_eq!((lent.stride, lent.len, lent.data as u64), (12, 48, address));
    assert_eq!((lent.bayer, lent.bits), (abi::bayer::GRBG, 12));
    let image = DeviceImage::<f32>::zeros(&gpu, 5, 2, 3).unwrap();
    let lent = crate::device::lend(&gpu, &Value::DeviceF32(OnDevice::new(image))).unwrap();
    assert_eq!(
        (lent.kind, lent.channels, lent.stride, lent.len),
        (Kind::DEVICE_F32, 3, 60, 120)
    );
    assert!(
        crate::device::lend(&gpu, &Value::Scalar(1.0)).is_none(),
        "on the host"
    );

    // Made as a spec asks: zeroed and packed, the pipeline's own value.
    let spec = abi::Value {
        kind: Kind::DEVICE_RAW,
        channels: 1,
        width: 6,
        height: 4,
        bayer: abi::bayer::GRBG,
        bits: 12,
        ..abi::Value::NONE
    };
    let (made, lent) = crate::device::make(&gpu, &spec).unwrap();
    let Value::DeviceRaw(m) = &made else {
        panic!("{made:?}");
    };
    assert_eq!(*m.layout(), layout);
    assert_eq!(m.download(&gpu).unwrap().sites(), [0; 24]);
    assert_eq!((lent.stride, lent.len, lent.bits), (12, 48, 12));
    let u16s = abi::Value {
        kind: Kind::DEVICE_U16,
        channels: 3,
        width: 5,
        height: 2,
        ..abi::Value::NONE
    };
    let (made, lent) = crate::device::make(&gpu, &u16s).unwrap();
    assert!(matches!(made, Value::DeviceU16(_)), "{made:?}");
    assert_eq!((lent.stride, lent.len), (30, 60));
    // Refused as an output on the host is.
    let refused = |spec: abi::Value| crate::device::make(&gpu, &spec).unwrap_err();
    assert_eq!(
        refused(abi::Value { bits: 0, ..spec }),
        "its sites have 0 significant bits"
    );
    assert_eq!(
        refused(abi::Value {
            channels: 2,
            ..u16s
        }),
        "it has 2 channels"
    );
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

/// Three nodes: a resize on the GPU, `node`, and a resize on the GPU.
#[cfg(feature = "cuda")]
fn between(node: &str, params: &str) -> String {
    format!(
        r#"{{
        "name": "between",
        "inputs": {{"image": {{"kind": "image", "channels": 1, "sample": "u16"}}}},
        "nodes": [
            {{"id": "before", "node": "tetera.resize", "params": {{"width": 32, "height": 16}}, "inputs": {{"image": "image"}}}},
            {{"id": "it", "node": "{node}", "params": {params}, "inputs": {{"image": "before.image"}}}},
            {{"id": "after", "node": "tetera.resize", "params": {{"width": 16, "height": 8}}, "inputs": {{"image": "it.image"}}}}
        ],
        "outputs": {{"image": "after.image"}}
    }}"#
    )
}

/// `recipe` run with `input` on the CPU and on the GPU: both outputs, and the GPU's copies.
#[cfg(feature = "cuda")]
fn twin(
    registry: &Registry,
    recipe: &str,
    input: &Value,
) -> (
    BTreeMap<String, Value>,
    BTreeMap<String, Value>,
    tetera_pipeline::Copies,
) {
    let inputs = || BTreeMap::from([("image".to_owned(), input.clone())]);
    let gpu = Compute::from_probe(&tetera_compute::SystemProbe).unwrap();
    let cpu = Compute::cpu_only().unwrap();
    let recipe = Recipe::from_json(recipe).unwrap();
    let mut on_cpu = Plan::new(&recipe, registry).unwrap();
    let expected = on_cpu.run(&Context { compute: &cpu }, inputs()).unwrap();
    let mut plan = Plan::new(&recipe, registry).unwrap();
    let got = plan.run(&Context { compute: &gpu }, inputs()).unwrap();
    (expected, got, plan.copies())
}

#[test]
#[cfg(feature = "cuda")]
fn between_gpu_nodes_a_node_on_the_cpu_gets_its_values_on_the_host_each_copy_counted() {
    let _gpu = tetera_compute::cuda_or_skip!();
    let scratch = Scratch::new();
    let (_, registry, _) = start(
        &scratch,
        &[("ext-fixture-echo", "org.example.echo", ECHO_NODES)],
    );
    let samples: Vec<u16> = (0..64 * 32).map(|i| (i % 4_096) as u16).collect();
    let input = Value::U16(Image::new(64, 32, 1, samples).unwrap());
    let (expected, got, copies) = twin(&registry, &between("echo.copy", "{}"), &input);
    assert_eq!(got, expected, "the same on the GPU as on the CPU");
    // Up for the first resize, down for the extension's node, up for the second, down out.
    assert_eq!((copies.uploads, copies.downloads), (2, 2), "{copies:?}");
}

#[test]
#[cfg(feature = "cuda")]
fn on_the_gpu_ext_invert_equals_itself_on_the_cpu_with_no_copy_to_the_host() {
    use crate::HostGpu;
    use tetera_compute::budget::VramBudgets;
    let backend = tetera_compute::cuda_or_skip!();
    let scratch = Scratch::new();
    let budget = VramBudgets::new(1 << 30)
        .reserve("extensions", 64 << 20)
        .unwrap();
    let gpu = HostGpu::new(backend, budget);
    let (_, registry, n) = start_lent(
        &scratch,
        &[(
            "ext-invert",
            "org.tetera.samples.invert",
            r#"["samples.invert"]"#,
        )],
        r#"["gpu"]"#,
        Ok(gpu.clone()),
    );
    assert_eq!(n, 1);
    let invert = registry.find("samples.invert", None).unwrap();
    let backends = invert.descriptor().backends;
    assert!(backends.cpu && backends.cuda, "{backends:?}");

    // Between two GPU nodes: up for the first resize, down out, and nothing else.
    let samples: Vec<u16> = (0..64 * 32).map(|i| (i % 4_096) as u16).collect();
    let input = Value::U16(Image::new(64, 32, 1, samples).unwrap());
    let recipe = between("samples.invert", r#"{"maximum": 4095}"#);
    let (expected, got, copies) = twin(&registry, &recipe, &input);
    assert_eq!(got, expected, "the same on the GPU as on the CPU");
    assert_eq!((copies.uploads, copies.downloads), (1, 1), "{copies:?}");

    // Each sample type, its own sizes and channels, exactly, odd sizes past a block's edge.
    let (w, h) = (37, 11);
    let n = |c: usize| w as usize * h as usize * c;
    let cases = [
        (
            Value::U8(Image::new(w, h, 3, (0..n(3)).map(|i| (i % 256) as u8).collect()).unwrap()),
            r#"{"kind": "image", "channels": 3, "sample": "u8"}"#,
            r#"{"maximum": 200}"#,
        ),
        (
            Value::U16(Image::new(w, h, 1, (0..n(1)).map(|i| (i * 37) as u16).collect()).unwrap()),
            r#"{"kind": "image", "channels": 1, "sample": "u16"}"#,
            "{}",
        ),
        (
            Value::F32(
                Image::new(w, h, 4, (0..n(4)).map(|i| i as f32 / 7.0 - 3.0).collect()).unwrap(),
            ),
            r#"{"kind": "image", "channels": 4, "sample": "f32"}"#,
            r#"{"maximum": 2.5}"#,
        ),
    ];
    for (input, ty, params) in cases {
        let recipe = format!(
            r#"{{"name": "alone", "inputs": {{"image": {ty}}},
            "nodes": [{{"id": "it", "node": "samples.invert", "params": {params}, "inputs": {{"image": "image"}}}}],
            "outputs": {{"image": "it.image"}}}}"#
        );
        let (expected, got, copies) = twin(&registry, &recipe, &input);
        assert_eq!(got, expected, "{ty}");
        assert_eq!(
            (copies.uploads, copies.downloads),
            (1, 1),
            "{ty}: {copies:?}"
        );
    }
    assert_eq!(
        gpu.budget().used(),
        0,
        "its outputs are the pipeline's, not its budget's"
    );
}

/// A start with `ext-invert`, and a Python extension of two nodes, installed: `code` added to
/// the sample's. The Python one's worker, and the registry.
fn with_python(
    scratch: &Scratch,
    nodes: &str,
    code: &str,
) -> (
    Extensions,
    Registry,
    std::sync::Arc<crate::worker::Supervised>,
) {
    let sample = workspace().join("extensions/samples/python/ext-py-threshold");
    let mut writer = Writer::new();
    for name in ["manifest.toml", "pyproject.toml", "uv.lock", "threshold.py"] {
        let text = std::fs::read_to_string(sample.join(name)).unwrap();
        let text = match name {
            "manifest.toml" => text.replace(r#"["samples.threshold"]"#, nodes),
            "threshold.py" => text + code,
            _ => text,
        };
        writer.file(name, text.as_bytes()).unwrap();
    }
    let root = scratch.0.join("extensions");
    let extensions = Extensions::open(&root).unwrap();
    let invert = package(
        "ext-invert",
        "org.tetera.samples.invert",
        r#"["samples.invert"]"#,
        "[]",
    );
    for bytes in [invert, writer.finish().unwrap()] {
        extensions.install(Cursor::new(bytes)).unwrap();
    }
    drop(extensions);
    let mut extensions = Extensions::open(&root).unwrap();
    extensions.load();
    let mut registry = Registry::stock();
    extensions.register_nodes(&mut registry);
    let worker = extensions.python()[0].clone();
    (extensions, registry, worker)
}

const CRASHES: &str = r#"


@node("samples.crashes", "Ends its process when the first sample is 13.")
def crashes(image: Image(channels=1, sample="u8")) -> Image(like="image"):
    if image[0, 0] == 13:
        import os

        os._exit(1)
    return image + 0
"#;

const BOTH: &str = r#"["samples.threshold", "samples.crashes"]"#;

const MIXED: &str = r#"{
    "name": "mixed",
    "inputs": {"image": {"kind": "image", "channels": 1, "sample": "u8"}},
    "nodes": [
        {"id": "invert", "node": "samples.invert", "inputs": {"image": "image"}},
        {"id": "keep", "node": "samples.threshold", "params": {"level": 100}, "inputs": {"image": "invert.image"}},
        {"id": "back", "node": "samples.invert", "inputs": {"image": "keep.image"}}
    ],
    "outputs": {"image": "back.image", "kept": "keep.kept"}
}"#;

fn grey(samples: &[u8]) -> Value {
    Value::U8(Image::new(samples.len() as u32, 1, 1, samples.to_vec()).unwrap())
}

#[test]
fn a_recipe_runs_stock_rust_and_python_nodes_together() {
    python_or_skip!();
    let scratch = Scratch::new();
    let (_extensions, registry, worker) = with_python(&scratch, BOTH, CRASHES);
    let found = registry.find("samples.threshold", None).unwrap();
    let origin = found.descriptor().extension.clone().unwrap();
    assert_eq!(origin.id, "org.tetera.samples.threshold");
    assert_eq!(origin.version, "0.1.0");
    assert!(found.descriptor().backends.cpu && !found.descriptor().backends.cuda);

    let made = run(&registry, MIXED, grey(&[0, 100, 155, 255])).unwrap();
    // 255 − each, those above 100 kept, and 255 − each again.
    assert_eq!(made["image"], grey(&[0, 100, 255, 255]));
    assert_eq!(made["kept"], Value::Scalar(2.0));
    let cost = worker.state().cost.unwrap();
    assert!(cost.whole >= cost.work);
}

#[test]
fn a_recipes_bad_parameters_are_refused_when_it_is_made() {
    python_or_skip!();
    let scratch = Scratch::new();
    let (_extensions, registry, _) = with_python(&scratch, BOTH, CRASHES);
    for (params, why) in [
        (r#"{"level": 999}"#, "`level` is between 0 and 255, not 999"),
        (r#"{"depth": 1}"#, "there is no parameter `depth`"),
    ] {
        let recipe = MIXED.replace(r#"{"level": 100}"#, params);
        let error = Plan::new(&Recipe::from_json(&recipe).unwrap(), &registry).unwrap_err();
        assert!(error.message().contains(why), "{error}");
        assert!(
            error.message().contains("org.tetera.samples.threshold"),
            "{error}"
        );
    }
}

#[test]
fn a_live_recipe_uses_its_memory_again_for_each_frame() {
    python_or_skip!();
    let scratch = Scratch::new();
    let (_extensions, registry, worker) = with_python(&scratch, BOTH, CRASHES);
    let mut plan = Plan::new(&Recipe::from_json(MIXED).unwrap(), &registry).unwrap();
    let compute = Compute::cpu_only().unwrap();
    let context = Context { compute: &compute };
    for n in 0..50 {
        let frame = BTreeMap::from([("image".to_owned(), grey(&[n, 200]))]);
        let made = plan.run(&context, frame).unwrap();
        assert_eq!(
            made["image"],
            grey(&[n, 255]),
            "its own frame, and no other's"
        );
    }
    assert_eq!(
        worker.segments_made(),
        2,
        "one in, and one out, for fifty frames"
    );
    // Larger frames: grown once.
    for _ in 0..10 {
        let frame = BTreeMap::from([("image".to_owned(), grey(&[9; 5000]))]);
        plan.run(&context, frame).unwrap();
    }
    assert_eq!(worker.segments_made(), 4);
}

#[test]
fn a_worker_that_dies_under_a_live_recipe_costs_one_frame() {
    python_or_skip!();
    let scratch = Scratch::new();
    let (_extensions, registry, worker) = with_python(&scratch, BOTH, CRASHES);
    let recipe = r#"{
        "name": "crashes",
        "inputs": {"image": {"kind": "image", "channels": 1, "sample": "u8"}},
        "nodes": [{"id": "it", "node": "samples.crashes", "inputs": {"image": "image"}}],
        "outputs": {"image": "it.image"}
    }"#;
    let mut plan = Plan::new(&Recipe::from_json(recipe).unwrap(), &registry).unwrap();
    let compute = Compute::cpu_only().unwrap();
    let context = Context { compute: &compute };
    let mut run = |n: u8| plan.run(&context, BTreeMap::from([("image".to_owned(), grey(&[n]))]));
    for n in [1, 13, 2, 13, 3] {
        let made = run(n);
        if n == 13 {
            let error = made.unwrap_err();
            let why = "extension org.tetera.samples.threshold: its worker failed during";
            assert!(error.message().starts_with(why), "{error}");
        } else {
            assert_eq!(made.unwrap()["image"], grey(&[n]));
        }
    }
    assert_eq!(worker.state().failures, 2);
}

#[test]
fn a_python_extension_that_clashes_is_refused_whole() {
    python_or_skip!();
    let scratch = Scratch::new();
    let code = CRASHES.replace("samples.crashes", "tetera.crop");
    let nodes = r#"["samples.threshold", "tetera.crop"]"#;
    let sample = workspace().join("extensions/samples/python/ext-py-threshold");
    let mut writer = Writer::new();
    for name in ["manifest.toml", "pyproject.toml", "uv.lock", "threshold.py"] {
        let text = std::fs::read_to_string(sample.join(name)).unwrap();
        let text = match name {
            "manifest.toml" => text.replace(r#"["samples.threshold"]"#, nodes),
            "threshold.py" => text + &code,
            _ => text,
        };
        writer.file(name, text.as_bytes()).unwrap();
    }
    let root = scratch.0.join("extensions");
    let extensions = Extensions::open(&root).unwrap();
    extensions
        .install(Cursor::new(writer.finish().unwrap()))
        .unwrap();
    drop(extensions);
    let mut extensions = Extensions::open(&root).unwrap();
    extensions.load();
    let mut registry = Registry::stock();
    assert_eq!(extensions.register_nodes(&mut registry), 0);
    assert!(extensions.python().is_empty());
    assert!(registry.find("samples.threshold", None).is_err());
    let outcome = &extensions
        .plan()
        .get("org.tetera.samples.threshold")
        .unwrap()
        .outcome;
    let why = "node `tetera.crop` is registered already, by Tetera or another extension";
    assert_eq!(*outcome, Outcome::Failed(why.into()));
}
