//! The manifest: every field, the unknown one, and the extension API's range.

use super::{MANIFEST, with};
use crate::{Code, EXTENSION_API, Guard, Kind, Manifest, Permission, Refusal};
use semver::Version;

fn refused(text: &str) -> Refusal {
    match Manifest::parse(text) {
        Ok(manifest) => panic!("a manifest was taken: {manifest:?}"),
        Err(refusal) => refusal,
    }
}

fn refused_by(text: &str, guard: Guard, words: &str) {
    let refusal = refused(text);
    assert_eq!(refusal.guard, guard, "{refusal}");
    assert!(
        refusal.reason.contains(words),
        "`{refusal}` doesn't say `{words}`"
    );
}

#[test]
fn every_field_of_a_manifest_is_read() {
    let manifest = Manifest::parse(MANIFEST).unwrap();
    assert_eq!(manifest.id, "org.example.invert");
    assert_eq!(manifest.name, "Invert");
    assert_eq!(manifest.publisher, "Example");
    assert_eq!(manifest.version, Version::new(1, 2, 3));
    assert_eq!(manifest.license, "MIT OR Apache-2.0");
    assert_eq!(manifest.description, "Inverts an image's samples.");
    assert_eq!(manifest.extension_api.to_string(), "^1");
    assert_eq!(manifest.provides.nodes, ["example.invert"]);
    assert!(manifest.provides.workflows.is_empty() && manifest.provides.panels.is_empty());
    assert_eq!(
        manifest.permissions.into_iter().collect::<Vec<_>>(),
        [Permission::Gpu]
    );
    assert_eq!(
        manifest.code,
        Code::Rust {
            library: "lib/libinvert.so".into()
        }
    );
    assert_eq!(manifest.code.kind(), Kind::Rust);
    assert_eq!(manifest.code.paths(), ["lib/libinvert.so"]);
}

#[test]
fn a_python_manifest_names_its_module_and_needs_its_environment() {
    let text = with(
        "kind = \"rust\"\npermissions = [\"gpu\"]",
        "kind = \"python\"\npermissions = [\"instrument\", \"gpu\"]",
    )
    .replace(
        "[rust]\nlibrary = \"lib/libinvert.so\"",
        "[python]\nrequires-python = \">=3.12\"\nentry = \"invert.node\"",
    )
    .replace(
        "nodes = [\"example.invert\"]",
        "nodes = [\"example.invert\"]\nworkflows = [\"example.sweep\"]\npanels = [\"example.panel\"]",
    );
    let manifest = Manifest::parse(&text).unwrap();
    assert_eq!(
        manifest.code,
        Code::Python {
            requires_python: ">=3.12".into(),
            entry: "invert.node".into()
        }
    );
    assert_eq!(manifest.code.kind(), Kind::Python);
    assert_eq!(manifest.code.paths(), ["pyproject.toml", "uv.lock"]);
    assert_eq!(
        manifest.provides.names().collect::<Vec<_>>(),
        ["example.invert", "example.sweep", "example.panel"]
    );
    assert_eq!(
        manifest.permissions.into_iter().collect::<Vec<_>>(),
        [Permission::Gpu, Permission::Instrument]
    );
}

#[test]
fn an_unknown_field_is_refused_by_its_name_wherever_it_is() {
    refused_by(
        &with("kind = ", "homepage = \"https://example.org\"\nkind = "),
        Guard::Manifest,
        "homepage",
    );
    refused_by(
        &with("nodes = ", "filters = [\"x.y\"]\nnodes = "),
        Guard::Manifest,
        "filters",
    );
    refused_by(
        &with("library = ", "abi = 2\nlibrary = "),
        Guard::Manifest,
        "abi",
    );
}

#[test]
fn the_extension_api_range_is_checked_against_this_one() {
    assert_eq!(EXTENSION_API, Version::new(1, 1, 0));
    for range in ["^1", "1", ">=1.0.0, <2", "~1.1", "^1.1"] {
        let text = with("\"^1\"", &format!("\"{range}\""));
        assert!(Manifest::parse(&text).is_ok(), "{range}");
    }
    refused_by(
        &with("\"^1\"", "\">=1.2\""),
        Guard::Api,
        "needs the extension API >=1.2, and this Tetera offers 1.1.0",
    );
    // An extension that reads datasets asks for 1.1: a Tetera of 1.0 refuses it, and says why.
    let text = with("\"^1\"", "\"^1.1\"");
    let refusal = Manifest::parse_for(&text, &Version::new(1, 0, 0)).unwrap_err();
    assert_eq!(refusal.guard, Guard::Api, "{refusal}");
    assert!(
        refusal
            .reason
            .contains("needs the extension API ^1.1, and this Tetera offers 1.0.0"),
        "{refusal}"
    );
    let text = with("\"^1\"", "\"^1.4\"");
    assert_eq!(Manifest::parse(&text).unwrap_err().guard, Guard::Api);
    assert!(Manifest::parse_for(&text, &Version::new(1, 6, 0)).is_ok());
}

#[test]
fn a_newer_manifest_is_refused_by_its_range_not_by_its_new_fields() {
    let text = with("\"^1\"", "\"^2\"").replace("kind = ", "sandbox = true\nkind = ");
    refused_by(
        &text,
        Guard::Api,
        "needs the extension API ^2, and this Tetera offers 1.1.0",
    );
    // Under the API it was written for, its new field is the one refused, by name.
    let refusal = Manifest::parse_for(&text, &Version::new(2, 0, 0)).unwrap_err();
    assert_eq!(refusal.guard, Guard::Manifest, "{refusal}");
    assert!(refusal.reason.contains("sandbox"), "{refusal}");
}

#[test]
fn the_range_must_be_given_as_a_range() {
    refused_by(
        &with("extension-api = \"^1\"\n", ""),
        Guard::Manifest,
        "names no `extension-api`",
    );
    refused_by(&with("\"^1\"", "1"), Guard::Manifest, "as other than text");
    refused_by(
        &with("\"^1\"", "\"one\""),
        Guard::Manifest,
        "`one`, not a range",
    );
    refused_by("id = \"x\n", Guard::Manifest, "isn't TOML");
}

#[test]
fn an_id_is_reverse_dns_in_lower_case() {
    for id in ["com.example.x", "org.a-b.c1", "io.x9"] {
        let text = with("org.example.invert", id);
        assert_eq!(Manifest::parse(&text).unwrap().id, id);
    }
    let long = format!("org.{}", "x".repeat(97));
    for id in [
        "Org.example.invert",
        "invert",
        "org..invert",
        "org.-x",
        "org.x-",
        "org.ex_ample",
        "org.example.",
        long.as_str(),
    ] {
        let refusal = refused(&with("\"org.example.invert\"", &format!("\"{id}\"")));
        assert_eq!(refusal.guard, Guard::Manifest, "{id}");
        assert!(refusal.reason.contains("id"), "{id}: {refusal}");
    }
    let refusal = refused(&with("\"org.example.invert\"", &format!("\"{long}\"")));
    assert!(
        refusal.reason.contains("101 characters, more than 100"),
        "{refusal}"
    );
    let longest = format!("org.{}.{}", "x".repeat(63), "y".repeat(32));
    assert_eq!(longest.len(), 100);
    let text = with("org.example.invert", &longest);
    assert_eq!(Manifest::parse(&text).unwrap().id, longest);
}

#[test]
fn a_version_is_semver_and_the_words_for_people_are_given() {
    refused_by(
        &with("\"1.2.3\"", "\"1.2\""),
        Guard::Manifest,
        "`1.2`, not semver",
    );
    for field in ["name", "publisher", "license", "description"] {
        let line = MANIFEST
            .lines()
            .find(|l| l.starts_with(&format!("{field} =")))
            .unwrap();
        refused_by(
            &with(line, &format!("{field} = \"  \"")),
            Guard::Manifest,
            &format!("gives `{field}` empty"),
        );
    }
    refused_by(&with("name = \"Invert\"\n", ""), Guard::Manifest, "name");
}

#[test]
fn what_it_provides_is_dotted_given_once_and_something() {
    refused_by(
        &with("nodes = [\"example.invert\"]", "nodes = []"),
        Guard::Manifest,
        "provides nothing",
    );
    refused_by(
        &with("[provides]\nnodes = [\"example.invert\"]\n", ""),
        Guard::Manifest,
        "provides nothing",
    );
    for name in ["example.invert_2", "x2.y_z.w9"] {
        let text = with("\"example.invert\"", &format!("\"{name}\""));
        assert_eq!(Manifest::parse(&text).unwrap().provides.nodes, [name]);
    }
    for name in [
        "Example.invert",
        "invert",
        "example..invert",
        "example.in-vert",
    ] {
        refused_by(
            &with("\"example.invert\"", &format!("\"{name}\"")),
            Guard::Manifest,
            &format!("provides `{name}`: a name is lower-case words joined by dots"),
        );
    }
    refused_by(
        &with(
            "\"example.invert\"]",
            "\"example.invert\", \"example.invert\"]",
        ),
        Guard::Manifest,
        "provides `example.invert` twice",
    );
    refused_by(
        &with(
            "nodes = [\"example.invert\"]",
            "nodes = [\"example.invert\"]\npanels = [\"example.invert\"]",
        ),
        Guard::Manifest,
        "twice",
    );
}

#[test]
fn permissions_are_known_and_each_named_once() {
    let text = with("permissions = [\"gpu\"]\n", "");
    assert!(Manifest::parse(&text).unwrap().permissions.is_empty());
    refused_by(
        &with("[\"gpu\"]", "[\"gpu\", \"gpu\"]"),
        Guard::Manifest,
        "names the permission `gpu` twice",
    );
    refused_by(
        &with("[\"gpu\"]", "[\"network\"]"),
        Guard::Manifest,
        "network",
    );
}

#[test]
fn its_kind_has_its_own_table_and_no_other() {
    let python = "[python]\nrequires-python = \">=3.12\"\nentry = \"invert\"\n";
    refused_by(
        &with("[rust]\nlibrary = \"lib/libinvert.so\"\n", python),
        Guard::Manifest,
        "is of kind `rust`, so it needs a `[rust]` table and no other",
    );
    refused_by(
        &format!("{MANIFEST}{python}"),
        Guard::Manifest,
        "needs a `[rust]` table and no other",
    );
    refused_by(
        &with("kind = \"rust\"", "kind = \"python\""),
        Guard::Manifest,
        "is of kind `python`, so it needs a `[python]` table",
    );
    refused_by(&with("\"rust\"", "\"go\""), Guard::Manifest, "go");
}

#[test]
fn a_library_is_a_so_inside_the_package() {
    refused_by(
        &with("lib/libinvert.so", "lib/invert.dll"),
        Guard::Manifest,
        "`lib/invert.dll`, which isn't a `.so`",
    );
    refused_by(
        &with("lib/libinvert.so", "../libinvert.so"),
        Guard::Traversal,
        "`../libinvert.so` climbs out",
    );
    refused_by(
        &with("lib/libinvert.so", "/usr/lib/libinvert.so"),
        Guard::Traversal,
        "is an absolute path",
    );
}

#[test]
fn a_python_entry_is_a_module_and_its_versions_are_given() {
    let python = |requires: &str, entry: &str| {
        with("kind = \"rust\"", "kind = \"python\"").replace(
            "[rust]\nlibrary = \"lib/libinvert.so\"",
            &format!("[python]\nrequires-python = \"{requires}\"\nentry = \"{entry}\""),
        )
    };
    for entry in ["invert", "_x.y2", "a.b.c"] {
        assert!(Manifest::parse(&python(">=3.12", entry)).is_ok(), "{entry}");
    }
    for entry in ["1x", "a..b", "a-b", "", "a."] {
        refused_by(
            &python(">=3.12", entry),
            Guard::Manifest,
            "which isn't a module's dotted name",
        );
    }
    refused_by(
        &python(" ", "invert"),
        Guard::Manifest,
        "gives `requires-python` empty",
    );
}
