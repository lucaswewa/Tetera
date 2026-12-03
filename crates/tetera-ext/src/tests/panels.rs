//! Panels (P2.07b): one that is sound, and each thing that isn't; in a package, and at a start.

use super::installed::outcome;
use super::libraries::workspace;
use super::raw::{self, Raw};
use super::{Scratch, good, library, refused, with};
use crate::panels::{
    MAX_PANEL, MAX_PARTS, MAX_PICTURE, MAX_SUMMARY, MAX_TITLE, Tab, Target, path, picture_type,
};
use crate::{Extensions, Guard, Manifest, Outcome, Package, Panel};
use serde_json::{Value, json};
use std::io::Cursor;

const ID: &str = "example.panel";

/// The sound manifest, with a workflow and a panel too.
fn manifest() -> String {
    with(
        "nodes = [\"example.invert\"]",
        "nodes = [\"example.invert\"]\nworkflows = [\"example.sweep\"]\npanels = [\"example.panel\"]",
    )
}

/// A sound panel, every field given.
fn sound() -> Value {
    json!({
        "id": ID,
        "title": "Invert",
        "summary": "Inverts the frame in view.",
        "tab": "gallery",
        "icon": "panels/invert.png",
        "form": {
            "type": "object",
            "title": "How",
            "description": "How to invert.",
            "properties": {
                "maximum": { "type": "integer", "title": "Maximum", "minimum": 1,
                             "maximum": 4095, "default": 255 },
                "gain": { "type": "number", "default": 1.5 },
                "how": { "type": "string", "enum": ["all", "some"], "default": "all" },
                "note": { "type": "string", "maxLength": 5, "default": "äöüßé" },
                "fast": { "type": "boolean", "description": "Faster.", "default": false },
            },
            "required": ["maximum"],
            "additionalProperties": false,
        },
        "actions": [
            { "id": "invert", "label": "Invert", "summary": "It.", "node": "example.invert" },
            { "id": "sweep_2", "label": "Sweep", "workflow": "example.sweep" },
        ],
        "results": [
            { "title": "All tables", "kind": "table" },
            { "title": "The map", "kind": "image", "artifact": "map" },
        ],
    })
}

fn read(panel: &Value) -> Result<Panel, String> {
    let manifest = Manifest::parse(&manifest()).unwrap();
    Panel::read(ID, panel.to_string().as_bytes(), &manifest)
}

/// The sound panel with what `change` does to it.
fn changed(change: impl FnOnce(&mut Value)) -> Value {
    let mut panel = sound();
    change(&mut panel);
    panel
}

#[test]
fn a_sound_panel_is_read_as_it_is() {
    let panel = read(&sound()).unwrap();
    assert_eq!(panel.tab, Tab::Gallery);
    let targets: Vec<_> = panel.actions.iter().map(|a| a.target().unwrap()).collect();
    assert_eq!(
        targets,
        [
            Target::Node("example.invert"),
            Target::Workflow("example.sweep")
        ]
    );
    assert_eq!(
        serde_json::to_value(&panel).unwrap()["form"],
        sound()["form"]
    );
    // What may be left out.
    let least = json!({
        "id": ID, "title": "t", "tab": "live",
        "actions": [{ "id": "a", "label": "A", "node": "example.invert" }],
    });
    let panel = read(&least).unwrap();
    assert_eq!(panel.form, json!({ "type": "object", "properties": {} }));
    assert!(panel.results.is_empty() && panel.icon.is_none() && panel.summary.is_empty());
    // A number that can only be one.
    let gain = json!({ "type": "number", "minimum": 2, "maximum": 2, "default": 2 });
    read(&changed(|p| p["form"]["properties"]["gain"] = gain)).unwrap();
    // As long as may be.
    let long = changed(|p| {
        p["title"] = json!("é".repeat(MAX_TITLE));
        p["summary"] = json!("é".repeat(MAX_SUMMARY));
        p["results"] = json!(vec![json!({ "title": "t", "kind": "report" }); MAX_PARTS]);
        let action = |n| json!({ "id": format!("a{n}"), "label": "A", "node": "example.invert" });
        p["actions"] = (0..MAX_PARTS).map(action).collect();
        let field = |n| (format!("f{n}"), json!({ "type": "boolean" }));
        let fields: serde_json::Map<_, _> = (0..MAX_PARTS).map(field).collect();
        p["form"] = json!({ "type": "object", "properties": fields });
    });
    read(&long).unwrap();
}

#[test]
fn a_panel_that_isnt_sound_is_refused_with_why() {
    let action = |a: Value| changed(|p| p["actions"][0] = a);
    let field = |f: Value| changed(|p| p["form"]["properties"]["gain"] = f);
    let icon = |path: &str| changed(|p| p["icon"] = json!(path));
    let many = |part: Value| json!(vec![part; MAX_PARTS + 1]);
    let fields: serde_json::Map<_, _> = (0..=MAX_PARTS)
        .map(|n| (format!("f{n}"), json!({ "type": "boolean" })))
        .collect();
    let cases = [
        // The panel.
        (
            changed(|p| p["id"] = json!("example.other")),
            "it is `example.other`",
        ),
        (
            changed(|p| p["title"] = json!(" ")),
            "its title has 1 to 64 characters",
        ),
        (
            changed(|p| p["title"] = json!("é".repeat(65))),
            "its title has 1 to 64",
        ),
        (
            changed(|p| p["summary"] = json!("a".repeat(501))),
            "a summary of more than 500",
        ),
        (
            changed(|p| p["tab"] = json!("settings")),
            "unknown variant `settings`",
        ),
        (
            changed(|p| p["script"] = json!("alert()")),
            "unknown field `script`",
        ),
        (
            changed(|p| {
                p.as_object_mut().unwrap().remove("actions");
            }),
            "missing field `actions`",
        ),
        // Its picture.
        (
            icon("panels/invert.svg"),
            "isn't a PNG, JPEG or WebP file in `panels/`",
        ),
        (
            icon("invert.png"),
            "isn't a PNG, JPEG or WebP file in `panels/`",
        ),
        (icon("panels/../invert.png"), "climbs out"),
        // Its buttons.
        (
            changed(|p| p["actions"] = json!([])),
            "it has 0 actions, not 1 to 32",
        ),
        (
            changed(|p| p["actions"] = many(p["actions"][0].clone())),
            "it has 33 actions",
        ),
        (
            changed(|p| p["actions"][1]["id"] = json!("invert")),
            "action `invert`: there are two",
        ),
        (
            action(json!({ "id": "A", "label": "A", "node": "example.invert" })),
            "its id isn't a word",
        ),
        (
            action(json!({ "id": "", "label": "A", "node": "example.invert" })),
            "its id isn't a word",
        ),
        (
            action(json!({ "id": "a", "label": "", "node": "example.invert" })),
            "its label has 1 to 64",
        ),
        (
            action(json!({ "id": "a", "label": "A", "summary": "a".repeat(501),
                        "node": "example.invert" })),
            "action `a`: a summary of more than",
        ),
        (
            action(json!({ "id": "a", "label": "A" })),
            "must name one node or one workflow",
        ),
        (
            action(json!({ "id": "a", "label": "A", "node": "example.invert",
                        "workflow": "example.sweep" })),
            "must name one node or one workflow",
        ),
        (
            action(json!({ "id": "a", "label": "A", "node": "tetera.crop" })),
            "action `a`: its node `tetera.crop` isn't this extension's",
        ),
        // A workflow isn't a node, nor a node a workflow.
        (
            action(json!({ "id": "a", "label": "A", "node": "example.sweep" })),
            "its node `example.sweep` isn't this extension's",
        ),
        (
            action(json!({ "id": "a", "label": "A", "workflow": "example.invert" })),
            "its workflow `example.invert` isn't this extension's",
        ),
        // Its results.
        (
            changed(|p| p["results"][0]["kind"] = json!("chart")),
            "unknown variant `chart`",
        ),
        (
            changed(|p| p["results"][0]["title"] = json!("")),
            "a result's title has 1 to 64",
        ),
        (
            changed(|p| p["results"][1]["artifact"] = json!("")),
            "a result's artifact has 1 to 64",
        ),
        (
            changed(|p| p["results"] = many(p["results"][0].clone())),
            "more than 32 results",
        ),
        // Its form.
        (
            changed(|p| p["form"]["type"] = json!("array")),
            "its form: unknown variant `array`",
        ),
        (
            changed(|p| p["form"]["properties"] = json!(fields)),
            "more than 32 fields",
        ),
        (
            changed(|p| p["form"]["required"] = json!(["none"])),
            "requires `none`, which isn't a field",
        ),
        (
            changed(|p| p["form"]["properties"]["Gain"] = json!({ "type": "number" })),
            "field `Gain`: its name isn't a word",
        ),
        (
            field(json!({ "type": "object" })),
            "field `gain`: unknown variant `object`",
        ),
        (
            field(json!({ "type": "string", "pattern": ".*" })),
            "unknown field `pattern`",
        ),
        (
            field(json!({ "type": "number", "minimum": 2, "maximum": 1 })),
            "its minimum, 2, is above its maximum, 1",
        ),
        (
            field(json!({ "type": "boolean", "minimum": 2 })),
            "only a number or an integer",
        ),
        (
            field(json!({ "type": "string", "maximum": 2 })),
            "only a number or an integer",
        ),
        (
            field(json!({ "type": "number", "maxLength": 2 })),
            "only a string has",
        ),
        (
            field(json!({ "type": "integer", "enum": ["a"] })),
            "only a string has",
        ),
        (
            field(json!({ "type": "string", "enum": [] })),
            "its `enum` has no choice",
        ),
        (
            field(json!({ "type": "number", "default": "1" })),
            "its default is \"1\", not a number",
        ),
        (
            field(json!({ "type": "integer", "default": 1.5 })),
            "its default is 1.5, not an integer",
        ),
        (
            field(json!({ "type": "boolean", "default": 1 })),
            "its default is 1, not true or false",
        ),
        (
            field(json!({ "type": "string", "default": 1 })),
            "its default is 1, not text",
        ),
    ];
    for (panel, said) in cases {
        let why = read(&panel).unwrap_err();
        assert!(why.contains(said), "{why}, for {said}");
    }
}

#[test]
fn a_forms_values_are_checked_one_by_one() {
    let panel = read(&sound()).unwrap();
    let check = |values: Value| panel.check_values(values.as_object().unwrap());
    check(json!({ "maximum": 1 })).unwrap();
    check(json!({ "maximum": 4095, "gain": -3, "how": "some", "note": "12345", "fast": true }))
        .unwrap();
    for (values, said) in [
        (json!({}), "`maximum` is missing"),
        (
            json!({ "maximum": 1, "other": 1 }),
            "the form has no `other`",
        ),
        (json!({ "maximum": 0 }), "`maximum` is 0, below 1"),
        (json!({ "maximum": 4096 }), "`maximum` is 4096, above 4095"),
        (
            json!({ "maximum": 1.5 }),
            "`maximum` is 1.5, not an integer",
        ),
        (json!({ "maximum": -1 }), "`maximum` is -1, below 1"),
        (
            json!({ "maximum": 1, "gain": null }),
            "`gain` is null, not a number",
        ),
        (
            json!({ "maximum": 1, "how": "none" }),
            "`how` is \"none\", not one of",
        ),
        (
            json!({ "maximum": 1, "note": "123456" }),
            "`note` is longer than 5 characters",
        ),
        (
            json!({ "maximum": 1, "fast": "yes" }),
            "`fast` is \"yes\", not true or false",
        ),
    ] {
        assert!(
            check(values.clone()).unwrap_err().contains(said),
            "{values}"
        );
    }
}

#[test]
fn a_picture_is_one_that_holds_no_code() {
    assert_eq!(picture_type("panels/a.png"), Some("image/png"));
    assert_eq!(picture_type("panels/a.b.jpg"), Some("image/jpeg"));
    assert_eq!(picture_type("panels/a.jpeg"), Some("image/jpeg"));
    assert_eq!(picture_type("panels/a.webp"), Some("image/webp"));
    for other in ["panels/a.svg", "panels/a.html", "panels/a", "panels/a.PNG"] {
        assert_eq!(picture_type(other), None, "{other}");
    }
}

/// A package with a panel: its file, and its picture's size, if they are there.
fn package(panel: Option<&[u8]>, picture: Option<usize>) -> Vec<u8> {
    let mut entries = vec![
        Raw::stored("manifest.toml", manifest().as_bytes()),
        Raw::deflated("lib/libinvert.so", &library()),
    ];
    entries.extend(panel.map(|p| Raw::stored(&path(ID), p)));
    entries.extend(picture.map(|n| Raw::stored("panels/invert.png", &vec![0; n])));
    raw::zip(&entries)
}

#[test]
fn a_package_needs_its_panels_and_their_pictures() {
    let text = sound().to_string();
    let most = MAX_PICTURE as usize;
    Package::read(Cursor::new(package(Some(text.as_bytes()), Some(most)))).unwrap();
    // As large as may be, and a byte more.
    let spaces = MAX_PANEL as usize - text.len();
    let padded = format!("{text}{}", " ".repeat(spaces));
    Package::read(Cursor::new(package(Some(padded.as_bytes()), Some(1)))).unwrap();
    let wrong = changed(|p| p["actions"][0]["node"] = json!("tetera.crop")).to_string();
    for (bytes, guard, said) in [
        (
            package(None, Some(1)),
            Guard::Missing,
            "panel `example.panel`: `panels/example.panel.json` isn't in the package",
        ),
        (
            package(Some(text.as_bytes()), None),
            Guard::Missing,
            "panel `example.panel`: `panels/invert.png` isn't in the package",
        ),
        (
            package(Some(text.as_bytes()), Some(most + 1)),
            Guard::Panel,
            "`panels/invert.png` is 1048577 bytes, more than 1048576",
        ),
        (
            package(Some(format!("{padded} ").as_bytes()), Some(1)),
            Guard::Panel,
            "`panels/example.panel.json` is 65537 bytes, more than 65536",
        ),
        (
            package(Some(wrong.as_bytes()), Some(1)),
            Guard::Panel,
            "panel `example.panel`: action `invert`: its node `tetera.crop` isn't",
        ),
        (package(Some(b"{"), Some(1)), Guard::Panel, "EOF"),
    ] {
        let refusal = refused(bytes);
        assert_eq!(refusal.guard, guard, "{refusal}");
        assert!(refusal.reason.contains(said), "{refusal}, for {said}");
    }
}

#[test]
fn a_start_has_its_panels_and_fails_one_that_isnt_sound_any_more() {
    let scratch = Scratch::new();
    let root = scratch.0.join("extensions");
    let extensions = Extensions::open(&root).unwrap();
    let bytes = package(Some(sound().to_string().as_bytes()), Some(3));
    extensions.install(Cursor::new(bytes)).unwrap();
    assert_eq!(extensions.panels().count(), 0, "not before the next start");
    let extensions = Extensions::open(&root).unwrap();
    let panels: Vec<_> = extensions.panels().collect();
    let [(manifest, panel)] = panels[..] else {
        panic!("not one: {panels:?}")
    };
    let id = "org.example.invert";
    assert_eq!((&*manifest.id, panel), (id, &read(&sound()).unwrap()));
    // Its picture is there, and no other file of it.
    let picture = extensions.picture(id, "panels/invert.png").unwrap();
    assert_eq!(std::fs::read(&picture).unwrap().len(), 3);
    for (id, path) in [
        (id, "panels/example.panel.json"),
        (id, "manifest.toml"),
        (id, "panels/../panels/invert.png"),
        ("org.example.other", "panels/invert.png"),
    ] {
        let why = extensions.picture(id, path).unwrap_err();
        assert!(why.message().contains("has a picture"), "{why}");
    }
    // Disabled, it has none.
    extensions.disable(id).unwrap();
    let disabled = Extensions::open(&root).unwrap();
    assert_eq!(disabled.panels().count(), 0);
    disabled.picture(id, "panels/invert.png").unwrap_err();
    extensions.enable(id).unwrap();
    // Changed on disk, it fails, and says why.
    let file = root.join(id).join("1.2.3").join(path(ID));
    std::fs::write(&file, changed(|p| p["tab"] = json!("settings")).to_string()).unwrap();
    let extensions = Extensions::open(&root).unwrap();
    assert_eq!(extensions.panels().count(), 0);
    let Some((_, Outcome::Failed(why))) = outcome(extensions.plan()) else {
        panic!("it doesn't fail")
    };
    assert!(
        why.contains("panel `example.panel`: unknown variant `settings`"),
        "{why}"
    );
    std::fs::remove_file(&file).unwrap();
    let Some((_, Outcome::Failed(why))) = outcome(Extensions::open(&root).unwrap().plan()) else {
        panic!("it doesn't fail")
    };
    assert!(why.contains("panel `example.panel`"), "{why}");
}

#[test]
fn a_package_without_panels_has_none() {
    let scratch = Scratch::new();
    let root = scratch.0.join("extensions");
    Extensions::open(&root)
        .unwrap()
        .install(Cursor::new(good()))
        .unwrap();
    assert_eq!(Extensions::open(&root).unwrap().panels().count(), 0);
}

#[test]
fn the_samples_panels_are_sound() {
    let samples = workspace().join("extensions/samples");
    let mut found = 0;
    for language in ["rust", "python"] {
        for sample in std::fs::read_dir(samples.join(language)).unwrap() {
            let folder = sample.unwrap().path();
            let Ok(text) = std::fs::read_to_string(folder.join("manifest.toml")) else {
                continue;
            };
            let manifest = Manifest::parse(&text).unwrap();
            for id in &manifest.provides.panels {
                let bytes = std::fs::read(folder.join(path(id))).unwrap();
                let panel = Panel::read(id, &bytes, &manifest).unwrap();
                assert!(panel.icon.is_none_or(|icon| folder.join(icon).is_file()));
                found += 1;
            }
        }
    }
    assert!(found >= 1);
}
