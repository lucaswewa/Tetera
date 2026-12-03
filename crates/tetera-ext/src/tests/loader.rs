//! The loader and the host's table: a sample loaded, and each failure on a library of its own.

use super::libraries::library;
use super::{Scratch, raw};
use crate::host::{Call, HOST};
use crate::loader::load_library;
use crate::{Extensions, Manifest, Outcome, Writer};
use std::io::Cursor;
use tetera_ext_sdk::abi::{self, Status, Str, Value};

const HELLO: &str = include_str!("../../../../extensions/samples/rust/ext-hello/manifest.toml");

/// `ext-hello`'s manifest, `from` replaced by `to`.
fn manifest(from: &str, to: &str) -> Manifest {
    assert!(HELLO.contains(from), "`{from}` isn't in the manifest");
    Manifest::parse(&HELLO.replace(from, to)).unwrap()
}

fn hello() -> Manifest {
    Manifest::parse(HELLO).unwrap()
}

fn refused(name: &str, manifest: &Manifest, panic_in: Option<&'static str>) -> String {
    match load_library(&library(name), manifest, Err("none".into()), panic_in) {
        Ok(loaded) => panic!("{name} was loaded: {loaded:?}"),
        Err(why) => why,
    }
}

#[test]
fn ext_hello_loads_and_describes_itself() {
    let path = library("ext-hello");
    let loaded = load_library(&path, &hello(), Err("none".into()), None).unwrap();
    assert_eq!(loaded.id, "org.tetera.samples.hello");
    assert_eq!(loaded.version, "0.1.0");
    assert_eq!(loaded.path, path);
    let ids: Vec<&str> = loaded
        .description
        .nodes
        .iter()
        .map(|i| i.id.as_str())
        .collect();
    assert_eq!(ids, ["hello.greet"]);
    assert!(loaded.description.workflows.is_empty() && loaded.description.panels.is_empty());
    assert_eq!(loaded.table().abi, abi::ABI);
    // Loaded again: the same library, already in the process, described again.
    let again = load_library(&path, &hello(), Err("none".into()), None).unwrap();
    assert_eq!(again.description, loaded.description);
}

#[test]
fn a_library_built_for_another_abi_is_refused_before_anything_else_is_read() {
    assert_eq!(
        refused("ext-fixture-abi2", &hello(), None),
        "its library is built for ABI 2, and this Tetera loads ABI 1"
    );
}

#[test]
fn a_library_without_the_symbol_is_refused() {
    assert_eq!(
        refused("ext-fixture-bare", &hello(), None),
        "its library has no `tetera_extension`"
    );
}

#[test]
fn a_file_that_isnt_a_library_is_refused() {
    let scratch = Scratch::new();
    let path = scratch.0.join("libnothing.so");
    std::fs::write(&path, raw::elf(3, 62)).unwrap();
    let why = load_library(&path, &hello(), Err("none".into()), None).unwrap_err();
    assert!(why.starts_with("its library can't be loaded: "), "{why}");
    let why = load_library(
        &scratch.0.join("missing.so"),
        &hello(),
        Err("none".into()),
        None,
    )
    .unwrap_err();
    assert!(why.starts_with("its library can't be loaded: "), "{why}");
}

#[test]
fn its_description_must_name_exactly_what_its_manifest_provides() {
    assert_eq!(
        refused(
            "ext-hello",
            &manifest("nodes = [\"hello.greet\"]", "nodes = [\"hello.other\"]"),
            None
        ),
        r#"it describes nodes ["hello.greet"], and its manifest provides ["hello.other"]"#
    );
    assert_eq!(
        refused(
            "ext-hello",
            &manifest(
                "nodes = [\"hello.greet\"]",
                "nodes = [\"hello.greet\", \"hello.wave\"]"
            ),
            None
        ),
        r#"it describes nodes ["hello.greet"], and its manifest provides ["hello.greet", "hello.wave"]"#
    );
    assert_eq!(
        refused(
            "ext-hello",
            &manifest(
                "nodes = [\"hello.greet\"]",
                "nodes = [\"hello.greet\"]\nworkflows = [\"hello.tour\"]"
            ),
            None
        ),
        r#"it describes workflows [], and its manifest provides ["hello.tour"]"#
    );
}

#[test]
fn a_panic_in_the_extensions_describe_is_its_failure_and_the_host_goes_on() {
    assert_eq!(
        refused("ext-fixture-panics", &hello(), None),
        "its `describe` panicked: it panicked: a fixture's describe panics"
    );
    // The process goes on, and loads the next.
    assert!(load_library(&library("ext-hello"), &hello(), Err("none".into()), None).is_ok());
}

#[test]
fn a_panic_in_the_hosts_describe_is_caught_and_the_load_fails() {
    assert_eq!(
        refused("ext-hello", &hello(), Some("describe")),
        "its `describe` failed: the host's `describe` panicked: a test's panic in the host's `describe`"
    );
    assert!(load_library(&library("ext-hello"), &hello(), Err("none".into()), None).is_ok());
}

/// Calls `f` with a call to `org.example.x` as the context, the host's function `panic_in`
/// panicking: its status, and the call.
fn hosted(
    panic_in: Option<&'static str>,
    f: impl FnOnce(abi::Ctx) -> Status,
) -> (Status, Call<'static>) {
    let mut call = Call::to("org.example.x");
    call.panic_in = panic_in;
    let status = f(call.ctx());
    (status, call)
}

#[test]
fn the_hosts_functions_take_what_they_should_and_refuse_the_rest() {
    let json = "{\"nodes\": []}";
    // SAFETY: the context is a `Call` that outlives the call, and each text outlives its call;
    // so for each call below.
    let (status, call) = hosted(None, |ctx| unsafe {
        assert_eq!((HOST.describe)(ctx, Str::of(json)), Status::OK);
        (HOST.describe)(ctx, Str::of(json))
    });
    assert_eq!(status, Status::FAILED);
    assert_eq!(call.described.as_deref(), Some(json));
    assert_eq!(call.failures, ["it gave its description twice"]);
    // The id the host's log records carry.
    assert_eq!(call.id, "org.example.x");

    let latin1 = [0xe9_u8];
    let bad = Str {
        ptr: latin1.as_ptr(),
        len: 1,
    };
    // SAFETY: as above.
    let (status, call) = hosted(None, |ctx| unsafe { (HOST.describe)(ctx, bad) });
    assert_eq!(status, Status::FAILED);
    assert_eq!(call.failures, ["its description isn't UTF-8"]);

    // SAFETY: as above; no value is read or written.
    let (status, call) = hosted(None, |ctx| unsafe {
        let mut out = Value::NONE;
        (HOST.output)(ctx, 0, &Value::NONE, &raw mut out)
    });
    assert_eq!(status, Status::FAILED);
    assert_eq!(call.failures, ["output 0: asked for outside a step's run"]);

    // SAFETY: as above.
    let (_, call) = hosted(None, |ctx| unsafe {
        (HOST.fail)(ctx, Str::of("the first reason"));
        (HOST.fail)(ctx, bad);
        for level in [
            abi::level::ERROR,
            abi::level::WARN,
            abi::level::INFO,
            abi::level::DEBUG,
            9,
        ] {
            (HOST.log)(ctx, level, Str::of("a record"));
        }
        (HOST.log)(ctx, abi::level::INFO, bad);
        Status::OK
    });
    assert_eq!(
        call.failures,
        ["the first reason", "a reason that isn't UTF-8"]
    );
    assert_eq!(call.why(), "the first reason; a reason that isn't UTF-8");
    assert_eq!(Call::to("x").why(), "it said nothing of why");

    // No context: refused, nothing touched.
    // SAFETY: a null context is refused before anything is read.
    let status = unsafe { (HOST.describe)(std::ptr::null_mut(), Str::of(json)) };
    assert_eq!(status, Status::FAILED);
}

#[test]
fn a_panic_in_any_of_the_hosts_functions_is_caught_as_the_calls_failure() {
    for function in ["describe", "output", "fail", "log"] {
        // SAFETY: as in the test above.
        let (_, call) = hosted(Some(function), |ctx| unsafe {
            match function {
                "describe" => (HOST.describe)(ctx, Str::of("{}")),
                "output" => {
                    let mut out = Value::NONE;
                    (HOST.output)(ctx, 0, &Value::NONE, &raw mut out)
                }
                "fail" => {
                    (HOST.fail)(ctx, Str::of("why"));
                    Status::OK
                }
                _ => {
                    (HOST.log)(ctx, abi::level::INFO, Str::of("a record"));
                    Status::OK
                }
            }
        });
        assert_eq!(
            call.failures,
            [format!(
                "the host's `{function}` panicked: a test's panic in the host's `{function}`"
            )],
            "{function}"
        );
    }
}

/// A package of crate `name`'s library as extension `id`, providing `nodes`.
fn package(name: &str, id: &str, nodes: &str) -> Vec<u8> {
    let library = format!("lib/lib{}.so", name.replace('-', "_"));
    let manifest = HELLO
        .replace("org.tetera.samples.hello", id)
        .replace("lib/libext_hello.so", &library)
        .replace("[\"hello.greet\"]", nodes);
    let mut writer = Writer::new();
    writer
        .file("manifest.toml", manifest.as_bytes())
        .unwrap()
        .file(
            &library,
            &std::fs::read(super::libraries::library(name)).unwrap(),
        )
        .unwrap();
    writer.finish().unwrap()
}

#[test]
fn a_start_loads_each_rust_extension_its_plan_loads_and_fails_the_rest_with_why() {
    let scratch = Scratch::new();
    let root = scratch.0.join("extensions");
    let extensions = Extensions::open(&root).unwrap();
    for (name, id) in [
        ("ext-hello", "org.tetera.samples.hello"),
        ("ext-fixture-abi2", "org.example.abi"),
        ("ext-fixture-panics", "org.example.panics"),
        ("ext-hello", "org.example.disabled"),
    ] {
        let bytes = package(name, id, "[\"hello.greet\"]");
        extensions.install(Cursor::new(bytes)).unwrap();
    }
    extensions.disable("org.example.disabled").unwrap();
    drop(extensions);

    let mut extensions = Extensions::open(&root).unwrap();
    assert!(extensions.loaded().is_empty());
    let loaded = extensions.load();
    let ids: Vec<&str> = loaded.iter().map(|l| l.id.as_str()).collect();
    assert_eq!(ids, ["org.tetera.samples.hello"]);
    let outcome = |id: &str| extensions.plan().get(id).unwrap().outcome.clone();
    assert_eq!(outcome("org.tetera.samples.hello"), Outcome::Load);
    assert_eq!(outcome("org.example.disabled"), Outcome::Disabled);
    assert_eq!(
        outcome("org.example.abi"),
        Outcome::Failed("its library is built for ABI 2, and this Tetera loads ABI 1".into())
    );
    assert_eq!(
        outcome("org.example.panics"),
        Outcome::Failed("its `describe` panicked: it panicked: a fixture's describe panics".into())
    );
    assert_eq!(extensions.loaded().len(), 1);
}
