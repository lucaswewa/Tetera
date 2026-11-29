//! Provenance: the recipe as it ran, the canonical form, and the key, which changes with
//! everything a result depends on and with nothing else.

use super::*;
use serde_json::json;

fn denoise() -> Recipe {
    Recipe::from_json(include_str!("../../recipes/denoise.json")).unwrap()
}

fn inputs() -> Value {
    json!({ "dataset": "0190a1b2-0000-7000-8000-000000000001", "calibration": null })
}

fn ran() -> Recipe {
    as_run(&denoise(), &Registry::stock()).unwrap()
}

#[test]
fn as_run_gives_every_node_its_version() {
    let registry = Registry::stock();
    let mut recipe = denoise();
    assert!(recipe.nodes.iter().all(|n| n.version.is_none()));
    recipe.nodes[1].version = Some(1);
    let ran = as_run(&recipe, &registry).unwrap();
    for node in &ran.nodes {
        let latest = registry
            .find(&node.node, None)
            .unwrap()
            .descriptor()
            .version;
        assert_eq!(node.version, Some(latest), "node `{}`", node.id);
    }
    // Nothing else changes.
    let mut back = ran.clone();
    back.nodes.iter_mut().for_each(|n| n.version = None);
    let mut plain = denoise();
    plain.nodes.iter_mut().for_each(|n| n.version = None);
    assert_eq!(back, plain);
}

#[test]
fn as_run_refuses_a_node_or_a_version_the_registry_hasnt() {
    let registry = Registry::stock();
    let mut recipe = denoise();
    recipe.nodes[0].node = "tetera.nothing".into();
    let e = as_run(&recipe, &registry).unwrap_err();
    assert!(e.to_string().contains("node `smooth`"), "{e}");
    assert!(e.to_string().contains("tetera.nothing"), "{e}");
    let mut recipe = denoise();
    recipe.nodes[0].version = Some(99);
    let e = as_run(&recipe, &registry).unwrap_err();
    assert!(e.to_string().contains("no version 99"), "{e}");
}

#[test]
fn the_canonical_form_sorts_members_at_every_depth_without_space() {
    let a: Value = serde_json::from_str(r#"{ "b": [3, {"z": 1, "a": 2}], "a": "x\n" }"#).unwrap();
    assert_eq!(canonical(&a), r#"{"a":"x\n","b":[3,{"a":2,"z":1}]}"#);
    // Members sort by their names' bytes: capitals first, a prefix before what extends it.
    let b = json!({ "ab": 1, "a": 2, "B": 3, "é": 4 });
    assert_eq!(canonical(&b), r#"{"B":3,"a":2,"ab":1,"é":4}"#);
    assert_eq!(canonical(&json!(null)), "null");
    assert_eq!(canonical(&json!([true, false])), "[true,false]");
}

#[test]
fn each_number_has_one_spelling() {
    let spelled = |text: &str| canonical(&serde_json::from_str::<Value>(text).unwrap());
    assert_eq!(spelled("2"), "2");
    assert_eq!(spelled("2.0"), "2");
    assert_eq!(spelled("2e0"), "2");
    assert_eq!(spelled("-0.0"), "0");
    assert_eq!(spelled("-3.0"), "-3");
    assert_eq!(spelled("1.5"), "1.5");
    assert_eq!(spelled("1.50"), "1.5");
    assert_eq!(spelled("0.1"), "0.1");
    assert_eq!(spelled("18446744073709551615"), "18446744073709551615");
    assert_eq!(spelled("-9007199254740991"), "-9007199254740991");
    // Integers past 2⁵³, which a float would round, as they are, below zero and past i64.
    assert_eq!(spelled("-9007199254740993"), "-9007199254740993");
    assert_eq!(spelled("18446744073709550000"), "18446744073709550000");
    // A whole float past 2⁵³ as the integer it is, the same as the integer written so.
    assert_eq!(spelled("9007199254740992.0"), spelled("9007199254740992"));
    assert_eq!(spelled("1e19"), "10000000000000000000");
    assert_eq!(spelled("-1e18"), "-1000000000000000000");
    // Past u64's range, or i64's, a float stays a float.
    assert_eq!(spelled("1e300"), "1e+300");
    assert_eq!(spelled("-1e19"), "-1e+19");
}

#[test]
fn the_key_is_sha256_of_the_canonical_recipe_and_inputs() {
    let recipe = ran();
    let k = key(&recipe, &inputs());
    assert_eq!(k.len(), 64);
    assert!(
        k.chars()
            .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
    );
    let unnamed = Recipe {
        name: String::new(),
        summary: String::new(),
        ..recipe.clone()
    };
    let mut sorted = unnamed;
    sorted.nodes.sort_by(|a, b| a.id.cmp(&b.id));
    let text = canonical(&json!({ "recipe": sorted, "inputs": inputs() }));
    assert_eq!(k, hex(&sha256(text.as_bytes())));
}

#[test]
fn the_key_is_the_same_however_the_json_is_laid_out() {
    let recipe = ran();
    let text = recipe.to_json();
    // The same recipe, its members reordered, with space, and a whole parameter written as a
    // float: the bilateral filter's spatial sigma, 1.5, stays; its range, 160, becomes 160.0.
    let mut value: Value = serde_json::from_str(&text).unwrap();
    value["nodes"][0]["params"]["sigma_range"] = json!(160.0);
    let reordered: serde_json::Map<String, Value> = value
        .as_object()
        .unwrap()
        .iter()
        .rev()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let respaced = serde_json::to_string_pretty(&Value::Object(reordered)).unwrap();
    let again = Recipe::from_json(&respaced).unwrap();
    assert_eq!(key(&again, &inputs()), key(&recipe, &inputs()));
    // Its nodes listed in another order.
    let mut reversed = recipe.clone();
    reversed.nodes.reverse();
    assert_ne!(reversed.nodes, recipe.nodes);
    assert_eq!(key(&reversed, &inputs()), key(&recipe, &inputs()));
}

#[test]
fn the_key_changes_with_a_parameter() {
    // Broken on purpose: a key that left out a node's parameters failed this.
    let recipe = ran();
    let mut changed = recipe.clone();
    changed.nodes[0].params["sigma_range"] = json!(161);
    assert_ne!(key(&changed, &inputs()), key(&recipe, &inputs()));
    let mut changed = recipe.clone();
    changed.nodes[1].params["levels"][0]["white"] = json!(4094);
    assert_ne!(key(&changed, &inputs()), key(&recipe, &inputs()));
}

#[test]
fn the_key_changes_with_a_version_a_reference_an_output_or_an_input() {
    let recipe = ran();
    let base = key(&recipe, &inputs());
    let mut changed = recipe.clone();
    changed.nodes[0].version = Some(changed.nodes[0].version.unwrap() + 1);
    assert_ne!(key(&changed, &inputs()), base);
    let mut changed = recipe.clone();
    changed.nodes[1]
        .inputs
        .insert("image".into(), "image".into());
    assert_ne!(key(&changed, &inputs()), base);
    let mut changed = recipe.clone();
    changed.outputs.remove("show");
    assert_ne!(key(&changed, &inputs()), base);
    let other = json!({ "dataset": "0190a1b2-0000-7000-8000-000000000002", "calibration": null });
    assert_ne!(key(&recipe, &other), base);
    let calibrated = json!({
        "dataset": "0190a1b2-0000-7000-8000-000000000001",
        "calibration": { "objective": "10x", "version": 3 }
    });
    assert_ne!(key(&recipe, &calibrated), base);
}

#[test]
fn the_key_ignores_the_recipes_name_and_summary_and_where_it_ran() {
    let recipe = ran();
    let mut renamed = recipe.clone();
    renamed.name = "smoothed".into();
    renamed.summary = "Another summary.".into();
    assert_eq!(key(&renamed, &inputs()), key(&recipe, &inputs()));
    let on_cpu = Provenance::new(recipe.clone(), inputs(), "cpu", None);
    let on_gpu = Provenance::new(recipe.clone(), inputs(), "cuda", Some([1024, 1024]));
    assert_eq!(on_cpu.key, on_gpu.key);
    assert_eq!(on_cpu.key, key(&recipe, &inputs()));
}

#[test]
fn a_provenance_names_each_node_and_where_it_ran() {
    let recipe = ran();
    let p = Provenance::new(recipe.clone(), inputs(), "cuda", Some([512, 256]));
    assert_eq!(p.recipe, recipe);
    assert_eq!(
        p.nodes,
        recipe
            .nodes
            .iter()
            .map(|n| NodeRan {
                id: n.id.clone(),
                node: n.node.clone(),
                version: n.version.unwrap(),
            })
            .collect::<Vec<_>>()
    );
    assert_eq!(p.inputs, inputs());
    assert_eq!(p.tetera, tetera_core::VERSION);
    assert_eq!((p.backend.as_str(), p.tiles), ("cuda", Some([512, 256])));
    let back: Provenance = serde_json::from_value(serde_json::to_value(&p).unwrap()).unwrap();
    assert_eq!(back, p);
}
