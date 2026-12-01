//! ABI 1's layouts, pinned; its text; the description; and the glue's calls and panics.

use crate::abi::{self, Ctx, ExtensionTable, HostTable, Kind, Status, Str, Value};
use crate::{__glue, Description, Extension, Item, Level};
use std::mem::{align_of, offset_of, size_of};
use std::sync::atomic::{AtomicBool, Ordering};

#[test]
fn abi_1s_layouts_are_pinned() {
    assert_eq!(abi::ABI, 1);
    assert_eq!(abi::SYMBOL, b"tetera_extension\0");
    assert_eq!((size_of::<Status>(), align_of::<Status>()), (4, 4));
    assert_eq!((size_of::<Kind>(), align_of::<Kind>()), (4, 4));
    assert_eq!((size_of::<Str>(), align_of::<Str>()), (16, 8));
    assert_eq!((offset_of!(Str, ptr), offset_of!(Str, len)), (0, 8));
    assert_eq!((size_of::<Value>(), align_of::<Value>()), (72, 8));
    assert_eq!(
        [
            offset_of!(Value, kind),
            offset_of!(Value, channels),
            offset_of!(Value, width),
            offset_of!(Value, height),
            offset_of!(Value, stride),
            offset_of!(Value, bayer),
            offset_of!(Value, bits),
            offset_of!(Value, data),
            offset_of!(Value, len),
            offset_of!(Value, scalar),
            offset_of!(Value, text),
        ],
        [0, 4, 8, 12, 16, 24, 28, 32, 40, 48, 56]
    );
    assert_eq!((size_of::<HostTable>(), align_of::<HostTable>()), (40, 8));
    assert_eq!(
        [
            offset_of!(HostTable, abi),
            offset_of!(HostTable, reserved),
            offset_of!(HostTable, describe),
            offset_of!(HostTable, output),
            offset_of!(HostTable, fail),
            offset_of!(HostTable, log),
        ],
        [0, 4, 8, 16, 24, 32]
    );
    assert_eq!(
        (size_of::<ExtensionTable>(), align_of::<ExtensionTable>()),
        (40, 8)
    );
    assert_eq!(
        [
            offset_of!(ExtensionTable, abi),
            offset_of!(ExtensionTable, reserved),
            offset_of!(ExtensionTable, describe),
            offset_of!(ExtensionTable, prepare),
            offset_of!(ExtensionTable, run),
            offset_of!(ExtensionTable, release),
        ],
        [0, 4, 8, 16, 24, 32]
    );
    // The numbers each side agrees on.
    assert_eq!(
        [Status::OK.0, Status::FAILED.0, Status::PANICKED.0],
        [0, 1, 2]
    );
    assert_eq!(
        [
            Kind::NONE.0,
            Kind::RAW.0,
            Kind::U8.0,
            Kind::U16.0,
            Kind::F32.0,
            Kind::SCALAR.0,
            Kind::TABLE.0
        ],
        [0, 1, 2, 3, 4, 5, 6]
    );
    assert_eq!(
        [
            abi::bayer::RGGB,
            abi::bayer::BGGR,
            abi::bayer::GRBG,
            abi::bayer::GBRG
        ],
        [0, 1, 2, 3]
    );
    assert_eq!(
        [
            abi::level::ERROR,
            abi::level::WARN,
            abi::level::INFO,
            abi::level::DEBUG
        ],
        [1, 2, 3, 4]
    );
    let none = Value::NONE;
    assert_eq!(none.kind, Kind::NONE);
    assert!(none.data.is_null() && none.text.ptr.is_null());
    assert_eq!(
        (
            none.channels,
            none.width,
            none.height,
            none.stride,
            none.len
        ),
        (0, 0, 0, 0, 0)
    );
    assert_eq!(
        (none.bayer, none.bits, none.scalar, none.text.len),
        (0, 0, 0.0, 0)
    );
}

#[test]
fn text_is_borrowed_and_read_only_if_it_is_utf8() {
    let text = "Größe";
    let lent = Str::of(text);
    assert_eq!(lent.len, text.len());
    // SAFETY: `text` outlives the read.
    assert_eq!(unsafe { lent.as_str() }, Some("Größe"));
    let empty = Str {
        ptr: std::ptr::null(),
        len: 0,
    };
    // SAFETY: nothing is read for an empty text.
    assert_eq!(unsafe { empty.as_str() }, Some(""));
    let null = Str {
        ptr: std::ptr::null(),
        len: 3,
    };
    // SAFETY: a null pointer is refused before anything is read.
    assert_eq!(unsafe { null.as_str() }, None);
    let latin1 = [b'c', b'a', b'f', 0xe9];
    let bad = Str {
        ptr: latin1.as_ptr(),
        len: latin1.len(),
    };
    // SAFETY: `latin1` outlives the read.
    assert_eq!(unsafe { bad.as_str() }, None);
}

#[test]
fn a_description_says_its_ids_and_keeps_what_more_it_says() {
    let d = Description::nodes(["hello.greet", "hello.wave"]);
    assert_eq!(
        serde_json::to_value(&d).unwrap(),
        serde_json::json!({
            "nodes": [{ "id": "hello.greet" }, { "id": "hello.wave" }],
            "workflows": [],
            "panels": [],
        })
    );
    let read: Description = serde_json::from_str(
        r#"{"nodes": [{"id": "a.b", "inputs": ["image"]}], "panels": [{"id": "a.p"}]}"#,
    )
    .unwrap();
    assert_eq!(read.nodes[0].id, "a.b");
    assert_eq!(read.nodes[0].more["inputs"], serde_json::json!(["image"]));
    assert!(read.workflows.is_empty());
    assert_eq!(read.panels, [Item::new("a.p")]);
    assert!(serde_json::from_str::<Description>(r#"{"nodes": [], "filters": []}"#).is_err());
}

/// What the test host was told during one call.
#[derive(Default)]
struct Told {
    described: Option<String>,
    failed: Vec<String>,
    logged: Vec<(u32, String)>,
}

unsafe extern "C" fn told_describe(ctx: Ctx, json: Str) -> Status {
    // SAFETY: the tests lend a `Told` as the context, and the text for the call.
    let (told, json) = unsafe { (&mut *ctx.cast::<Told>(), json.as_str()) };
    told.described = json.map(str::to_owned);
    Status::OK
}

unsafe extern "C" fn told_output(_: Ctx, _: usize, _: *const Value, _: *mut Value) -> Status {
    Status::FAILED
}

unsafe extern "C" fn told_fail(ctx: Ctx, why: Str) {
    // SAFETY: as for `told_describe`.
    let (told, why) = unsafe { (&mut *ctx.cast::<Told>(), why.as_str()) };
    told.failed.push(why.unwrap_or("?").to_owned());
}

unsafe extern "C" fn told_log(ctx: Ctx, level: u32, message: Str) {
    // SAFETY: as for `told_describe`.
    let (told, message) = unsafe { (&mut *ctx.cast::<Told>(), message.as_str()) };
    told.logged.push((level, message.unwrap_or("?").to_owned()));
}

static HOST: HostTable = HostTable {
    abi: abi::ABI,
    reserved: 0,
    describe: told_describe,
    output: told_output,
    fail: told_fail,
    log: told_log,
};

/// Panics in `describe` while set.
static PANIC: AtomicBool = AtomicBool::new(false);

struct Hello;

impl Extension for Hello {
    fn describe(&self) -> Description {
        assert!(!PANIC.load(Ordering::SeqCst), "the test asked for a panic");
        Description::nodes(["hello.greet"])
    }
}

fn hello() -> Box<dyn Extension> {
    Box::new(Hello)
}

fn refused() -> Box<dyn Extension> {
    panic!("the extension couldn't be made")
}

/// Calls `f` with a fresh `Told` as the context: what it was told.
fn told(f: impl FnOnce(Ctx) -> Status) -> (Status, Told) {
    let mut told = Told::default();
    let status = f((&raw mut told).cast());
    (status, told)
}

/// The table's `describe`, lent `host`: what it returned, and what the host was told.
fn describe(table: &ExtensionTable, host: *const HostTable) -> (Status, Told) {
    told(|ctx| {
        // SAFETY: `host` is the test's static table, or null; the context a `Told` that
        // outlives the call.
        unsafe { (table.describe)(host, ctx) }
    })
}

/// The table's `prepare` of `node`, with no parameters: the step it set, too.
fn prepare(table: &ExtensionTable, node: &str) -> (Status, Told, *mut std::ffi::c_void) {
    let mut step = std::ptr::null_mut();
    let (status, said) = told(|ctx| {
        // SAFETY: as for `describe`; the texts and the step's place outlive the call.
        unsafe { (table.prepare)(&HOST, ctx, Str::of(node), Str::of("{}"), &raw mut step) }
    });
    (status, said, step)
}

/// The table's `run`, on no step and no inputs.
fn run(table: &ExtensionTable) -> (Status, Told) {
    told(|ctx| {
        // SAFETY: as for `describe`; no input is read.
        unsafe { (table.run)(&HOST, ctx, std::ptr::null_mut(), std::ptr::null(), 0) }
    })
}

#[test]
fn the_glue_makes_the_extension_once_and_guards_each_call() {
    // One extension a library, made the first time the table is asked for: in one test, in
    // order. Making it panics, and no table is given.
    assert!(__glue::table(refused).is_null());
    let table = __glue::table(hello);
    assert!(!table.is_null());
    // SAFETY: the table is the glue's static one.
    let table = unsafe { &*table };
    assert_eq!((table.abi, table.reserved), (abi::ABI, 0));
    assert_eq!(
        __glue::table(refused),
        std::ptr::from_ref(table),
        "made once"
    );

    let (status, said) = describe(table, &HOST);
    assert_eq!(status, Status::OK);
    assert_eq!(
        said.described.as_deref(),
        Some(r#"{"nodes":[{"id":"hello.greet"}],"workflows":[],"panels":[]}"#)
    );

    PANIC.store(true, Ordering::SeqCst);
    let (status, said) = describe(table, &HOST);
    PANIC.store(false, Ordering::SeqCst);
    assert_eq!(status, Status::PANICKED);
    assert!(said.described.is_none());
    assert_eq!(said.failed.len(), 1);
    assert!(
        said.failed[0].starts_with("it panicked: the test asked for a panic"),
        "{:?}",
        said.failed
    );

    // Steps come in P2.02b: until then, each refused with why.
    let (status, said, step) = prepare(table, "hello.greet");
    assert_eq!(status, Status::FAILED);
    assert_eq!(
        said.failed,
        ["`hello.greet`: this SDK's extensions run no steps until P2.02b"]
    );
    assert!(step.is_null());
    let (status, said) = run(table);
    assert_eq!(status, Status::FAILED);
    assert_eq!(
        said.failed,
        ["this SDK's extensions run no steps until P2.02b"]
    );
    // SAFETY: releasing nothing does nothing.
    unsafe { (table.release)(std::ptr::null_mut()) };

    // No host's table: refused, nothing called.
    let (status, said) = describe(table, std::ptr::null());
    assert_eq!(status, Status::FAILED);
    assert!(said.failed.is_empty() && said.described.is_none());

    // A table of another ABI, for the host's tests.
    assert_eq!(__glue::table_of(2).abi, 2);
}

#[test]
fn the_host_logs_at_each_level_and_takes_a_failure() {
    let mut said = Told::default();
    let host = crate::Host {
        table: &HOST,
        ctx: (&raw mut said).cast(),
    };
    for (level, n) in [
        (Level::Error, 1),
        (Level::Warn, 2),
        (Level::Info, 3),
        (Level::Debug, 4),
    ] {
        host.log(level, &format!("at {n}"));
    }
    host.fail("why");
    assert_eq!(
        said.logged,
        [
            (1, "at 1".to_owned()),
            (2, "at 2".to_owned()),
            (3, "at 3".to_owned()),
            (4, "at 4".to_owned())
        ]
    );
    assert_eq!(said.failed, ["why"]);
}

#[test]
fn a_panics_message_is_read_whatever_it_holds() {
    let caught = |f: fn()| __glue::message(std::panic::catch_unwind(f).unwrap_err().as_ref());
    assert_eq!(caught(|| panic!("a literal")), "a literal");
    assert_eq!(caught(|| panic!("formatted {}", 2)), "formatted 2");
    assert_eq!(
        caught(|| std::panic::panic_any(7_u8)),
        "a panic without a message"
    );
}
