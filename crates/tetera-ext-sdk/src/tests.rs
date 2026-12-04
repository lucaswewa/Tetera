//! ABI 1's layouts, pinned; its text; the description; and the glue's calls and panics.

use crate::abi::{self, Arg, Ctx, ExtensionTable, HostTable, Kind, Launch, Status, Str, Value};
use crate::{__glue, Description, Extension, Host, Input, Item, Level, Outputs, Step};
use std::mem::{align_of, offset_of, size_of};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

mod artifact;
mod device;
mod gpu;
mod workflow;

/// Where the test host's frames and images on the GPU are said to be.
const DEVICE_ADDRESS: u64 = 0x7f00_0000_0000;

/// ABI 1 is frozen (Q56): a table whose function has another argument, or the same ones in
/// another order, doesn't compile here. It isn't this test that changes then: that is ABI 2.
#[test]
fn abi_1s_functions_are_pinned() {
    use std::ffi::c_void;
    type Host = *const HostTable;
    type Text = unsafe extern "C" fn(Ctx, Str) -> Status;
    type Copy<P> = unsafe extern "C" fn(Ctx, u64, usize, P, usize) -> Status;
    type Workflow = unsafe extern "C" fn(Host, Ctx, Str, Str) -> Status;
    let host = |t: &HostTable| {
        let _: Text = t.describe;
        let _: unsafe extern "C" fn(Ctx, usize, *const Value, *mut Value) -> Status = t.output;
        let _: unsafe extern "C" fn(Ctx, Str) = t.fail;
        let _: unsafe extern "C" fn(Ctx, u32, Str) = t.log;
        let _: unsafe extern "C" fn(Ctx, usize, *mut u64) -> Status = t.gpu_alloc;
        let _: unsafe extern "C" fn(Ctx, u64) -> Status = t.gpu_free;
        let _: Copy<*const u8> = t.gpu_upload;
        let _: Copy<*mut u8> = t.gpu_download;
        let _: unsafe extern "C" fn(Ctx, *const u8, usize, *mut u64) -> Status = t.gpu_module;
        let _: unsafe extern "C" fn(Ctx, u64, Str, *mut u64, *mut usize) -> Status = t.gpu_kernel;
        let _: unsafe extern "C" fn(Ctx, u64, *const Launch, *const Arg, usize) -> Status =
            t.gpu_launch;
        let _: unsafe extern "C" fn(Ctx, Str, *mut Str, *mut Value) -> Status = t.instrument;
        let _: Text = t.result;
        let _: unsafe extern "C" fn(Ctx, Str, *const Value, *mut Str) -> Status = t.artifact;
        (t.abi, t.reserved)
    };
    let extension = |t: &ExtensionTable| {
        let _: unsafe extern "C" fn(Host, Ctx) -> Status = t.describe;
        let _: unsafe extern "C" fn(Host, Ctx, Str, Str, *mut *mut c_void) -> Status = t.prepare;
        let _: unsafe extern "C" fn(Host, Ctx, *mut c_void, *const Value, usize) -> Status = t.run;
        let _: unsafe extern "C" fn(*mut c_void) = t.release;
        let _: Workflow = t.check;
        let _: Workflow = t.work;
        (t.abi, t.reserved)
    };
    let _: fn(&HostTable) -> (u32, u32) = host;
    let _: fn(&ExtensionTable) -> (u32, u32) = extension;
    let _: fn(abi::Entry) -> unsafe extern "C" fn() -> *const ExtensionTable = |e| e;
}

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
    // Grown in place by P2.03b, the GPU's, by P2.06a, a workflow's, and by P2.07a′, an
    // artifact's: each after the last.
    assert_eq!((size_of::<HostTable>(), align_of::<HostTable>()), (120, 8));
    assert_eq!(
        [
            offset_of!(HostTable, abi),
            offset_of!(HostTable, reserved),
            offset_of!(HostTable, describe),
            offset_of!(HostTable, output),
            offset_of!(HostTable, fail),
            offset_of!(HostTable, log),
            offset_of!(HostTable, gpu_alloc),
            offset_of!(HostTable, gpu_free),
            offset_of!(HostTable, gpu_upload),
            offset_of!(HostTable, gpu_download),
            offset_of!(HostTable, gpu_module),
            offset_of!(HostTable, gpu_kernel),
            offset_of!(HostTable, gpu_launch),
            offset_of!(HostTable, instrument),
            offset_of!(HostTable, result),
            offset_of!(HostTable, artifact),
        ],
        [
            0, 4, 8, 16, 24, 32, 40, 48, 56, 64, 72, 80, 88, 96, 104, 112
        ]
    );
    assert_eq!((size_of::<Launch>(), align_of::<Launch>()), (32, 4));
    assert_eq!(
        [
            offset_of!(Launch, grid),
            offset_of!(Launch, block),
            offset_of!(Launch, shared),
            offset_of!(Launch, reserved),
        ],
        [0, 12, 24, 28]
    );
    assert_eq!((size_of::<Arg>(), align_of::<Arg>()), (16, 8));
    assert_eq!((offset_of!(Arg, value), offset_of!(Arg, size)), (0, 8));
    assert_eq!(
        (size_of::<ExtensionTable>(), align_of::<ExtensionTable>()),
        (56, 8)
    );
    assert_eq!(
        [
            offset_of!(ExtensionTable, abi),
            offset_of!(ExtensionTable, reserved),
            offset_of!(ExtensionTable, describe),
            offset_of!(ExtensionTable, prepare),
            offset_of!(ExtensionTable, run),
            offset_of!(ExtensionTable, release),
            offset_of!(ExtensionTable, check),
            offset_of!(ExtensionTable, work),
        ],
        [0, 4, 8, 16, 24, 32, 40, 48]
    );
    // The numbers each side agrees on.
    assert_eq!(
        [
            Status::OK.0,
            Status::FAILED.0,
            Status::PANICKED.0,
            Status::CANCELLED.0
        ],
        [0, 1, 2, 3]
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

/// What the test host was told during one call, and the outputs it made.
#[derive(Default)]
struct Told {
    described: Option<String>,
    failed: Vec<String>,
    logged: Vec<(u32, String)>,
    /// Each output made: its index, its spec, and its buffer, the host's.
    outputs: Vec<(usize, Value, Vec<u64>)>,
    /// Refuse every output.
    refuse: bool,
    /// Make each output a pixel wider than asked.
    wider: bool,
    /// Each table output's JSON, as the step gave it.
    tables: Vec<String>,
}

unsafe extern "C" fn told_describe(ctx: Ctx, json: Str) -> Status {
    // SAFETY: the tests lend a `Told` as the context, and the text for the call.
    let (told, json) = unsafe { (&mut *ctx.cast::<Told>(), json.as_str()) };
    told.described = json.map(str::to_owned);
    Status::OK
}

unsafe extern "C" fn told_output(
    ctx: Ctx,
    index: usize,
    spec: *const Value,
    out: *mut Value,
) -> Status {
    // SAFETY: the tests lend a `Told` as the context; the glue lends the spec and the value
    // to fill for the call.
    let (told, spec) = unsafe { (&mut *ctx.cast::<Told>(), *spec) };
    if told.refuse {
        told.failed.push(format!("output {index}: refused"));
        return Status::FAILED;
    }
    if spec.kind == Kind::TABLE {
        // SAFETY: the glue lends the table's JSON for the call.
        let json = unsafe { spec.text.as_str() };
        told.tables.push(json.unwrap_or("not UTF-8").to_owned());
    }
    let size = match spec.kind.on_host() {
        Kind::U8 => 1,
        Kind::U16 | Kind::RAW => 2,
        Kind::F32 => 4,
        _ => 0,
    };
    let width = spec.width + u32::from(told.wider);
    let stride = width as usize * spec.channels as usize * size;
    let len = stride * spec.height as usize;
    let mut buffer = vec![0_u64; len.div_ceil(8)];
    let made = Value {
        width,
        stride,
        len,
        data: if len == 0 {
            std::ptr::null_mut()
        } else if spec.kind.on_device() {
            // A device address, which nothing on the host reads.
            (DEVICE_ADDRESS + (index as u64) * 0x10_0000) as *mut u8
        } else {
            buffer.as_mut_ptr().cast()
        },
        ..spec
    };
    // SAFETY: the glue lends the value to fill for the call.
    unsafe { out.write(made) };
    told.outputs.push((index, made, buffer));
    Status::OK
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
    ..gpu::REFUSING
};

/// A host of ABI 2: the glue must read nothing of it but its version.
static HOST_ABI_2: HostTable = HostTable {
    abi: 2,
    reserved: 0,
    describe: told_describe,
    output: told_output,
    fail: told_fail,
    log: told_log,
    ..gpu::REFUSING
};

/// Panics in `describe` while set.
static PANIC: AtomicBool = AtomicBool::new(false);

struct Hello;

/// Steps dropped.
static RELEASED: AtomicUsize = AtomicUsize::new(0);

impl Extension for Hello {
    fn describe(&self) -> Description {
        assert!(!PANIC.load(Ordering::SeqCst), "the test asked for a panic");
        Description::nodes(["hello.count", "hello.panic", "hello.copy"])
    }

    fn prepare(&self, node: &str, params: &str) -> Result<Box<dyn Step>, String> {
        match node {
            "hello.count" | "hello.panic" | "hello.copy" => Ok(Box::new(Counting {
                node: node.to_owned(),
                params: params.to_owned(),
            })),
            _ => Err(format!("no node `{node}` here")),
        }
    }
}

/// A test step: counts its inputs, panics, or copies its first image.
struct Counting {
    node: String,
    params: String,
}

impl Step for Counting {
    fn run(
        &mut self,
        host: &Host<'_>,
        inputs: &[Input<'_>],
        outputs: &mut Outputs<'_>,
    ) -> Result<(), String> {
        host.log(Level::Info, &self.params);
        match self.node.as_str() {
            "hello.count" => outputs.scalar(0, inputs.len() as f64),
            "hello.panic" => panic!("a test's step panics"),
            _ => {
                let Some(Input::U8(image)) = inputs.first() else {
                    return Err("no image to copy".into());
                };
                let mut out = outputs.u8(0, image.width(), image.height(), image.channels())?;
                for y in 0..image.height() {
                    out.row_mut(y).copy_from_slice(image.row(y));
                }
                Ok(())
            }
        }
    }
}

impl Drop for Counting {
    fn drop(&mut self) {
        RELEASED.fetch_add(1, Ordering::SeqCst);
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

/// The table's `prepare` of `node`, its parameters `{"p": 1}`: the step it set, too.
fn prepare(table: &ExtensionTable, node: &str) -> (Status, Told, *mut std::ffi::c_void) {
    let mut step = std::ptr::null_mut();
    let (status, said) = told(|ctx| {
        // SAFETY: as for `describe`; the texts and the step's place outlive the call.
        unsafe {
            (table.prepare)(
                &HOST,
                ctx,
                Str::of(node),
                Str::of(r#"{"p": 1}"#),
                &raw mut step,
            )
        }
    });
    (status, said, step)
}

/// The table's `run` of `step`, on `inputs`, the test host as `told` sets it.
fn run(
    table: &ExtensionTable,
    step: *mut std::ffi::c_void,
    inputs: &[Value],
    mut said: Told,
) -> (Status, Told) {
    // SAFETY: as for `describe`; the inputs, and the samples they point at, outlive the call.
    let status = unsafe {
        (table.run)(
            &HOST,
            (&raw mut said).cast(),
            step,
            inputs.as_ptr(),
            inputs.len(),
        )
    };
    (status, said)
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
        Some(
            r#"{"nodes":[{"id":"hello.count"},{"id":"hello.panic"},{"id":"hello.copy"}],"workflows":[],"panels":[]}"#
        )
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

    // A node it runs, prepared, run and released; the parameters given as they came.
    let (status, said, step) = prepare(table, "hello.count");
    assert_eq!(status, Status::OK, "{:?}", said.failed);
    assert!(!step.is_null());
    let image = [1_u8, 2, 3, 4, 5, 6];
    let inputs = [
        Value {
            kind: Kind::U8,
            channels: 1,
            width: 3,
            height: 2,
            stride: 3,
            data: image.as_ptr().cast_mut(),
            len: 6,
            ..Value::NONE
        },
        Value {
            kind: Kind::SCALAR,
            scalar: 2.5,
            ..Value::NONE
        },
    ];
    let (status, said) = run(table, step, &inputs, Told::default());
    assert_eq!(status, Status::OK, "{:?}", said.failed);
    assert_eq!(said.logged, [(abi::level::INFO, r#"{"p": 1}"#.to_owned())]);
    assert_eq!(said.outputs.len(), 1);
    let (index, made, _) = &said.outputs[0];
    assert_eq!((*index, made.kind, made.scalar), (0, Kind::SCALAR, 2.0));
    // An input that isn't ABI 1's: refused before the step sees it.
    let bad = [Value {
        kind: Kind(99),
        ..Value::NONE
    }];
    let (status, said) = run(table, step, &bad, Told::default());
    assert_eq!(status, Status::FAILED);
    assert_eq!(
        said.failed,
        ["input 0: its kind is 99, which ABI 1 doesn't have"]
    );
    let released = RELEASED.load(Ordering::SeqCst);
    // SAFETY: the step is the one `prepare` made, released once.
    unsafe { (table.release)(step) };
    assert_eq!(RELEASED.load(Ordering::SeqCst), released + 1);
    // SAFETY: releasing nothing does nothing.
    unsafe { (table.release)(std::ptr::null_mut()) };
    assert_eq!(RELEASED.load(Ordering::SeqCst), released + 1);

    // An image copied into an output the host made; the host refusing it; the host making it
    // other than asked.
    let (_, _, step) = prepare(table, "hello.copy");
    let (status, said) = run(table, step, &inputs[..1], Told::default());
    assert_eq!(status, Status::OK, "{:?}", said.failed);
    let (_, made, buffer) = &said.outputs[0];
    assert_eq!((made.width, made.height, made.stride), (3, 2, 3));
    // SAFETY: the buffer holds the output's `len` bytes.
    let copied = unsafe { std::slice::from_raw_parts(buffer.as_ptr().cast::<u8>(), made.len) };
    assert_eq!(copied, image);
    let refusing = Told {
        refuse: true,
        ..Told::default()
    };
    let (status, said) = run(table, step, &inputs[..1], refusing);
    assert_eq!(status, Status::FAILED);
    assert_eq!(
        said.failed,
        ["output 0: refused", "the host refused output 0"]
    );
    let wider = Told {
        wider: true,
        ..Told::default()
    };
    let (status, said) = run(table, step, &inputs[..1], wider);
    assert_eq!(status, Status::FAILED);
    assert_eq!(said.failed, ["the host made output 0 other than asked"]);
    let (status, said) = run(table, step, &[], Told::default());
    assert_eq!(
        (status, said.failed.as_slice()),
        (Status::FAILED, &["no image to copy".to_owned()][..])
    );
    // SAFETY: as above.
    unsafe { (table.release)(step) };

    // A step that panics: the run's failure, the step still released once.
    let (_, _, step) = prepare(table, "hello.panic");
    let (status, said) = run(table, step, &[], Told::default());
    assert_eq!(status, Status::PANICKED);
    assert!(
        said.failed[0].starts_with("it panicked: a test's step panics"),
        "{:?}",
        said.failed
    );
    // SAFETY: as above.
    unsafe { (table.release)(step) };

    // A node it doesn't run; no step; inputs missing.
    let (status, said, step) = prepare(table, "hello.wave");
    assert_eq!(status, Status::FAILED);
    assert_eq!(said.failed, ["no node `hello.wave` here"]);
    assert!(step.is_null());
    let (status, said) = run(table, std::ptr::null_mut(), &[], Told::default());
    assert_eq!(status, Status::FAILED);
    assert_eq!(
        said.failed,
        ["the call to `run` isn't ABI 1's: no step, or no inputs"]
    );

    // No host's table: refused, nothing called.
    let (status, said) = describe(table, std::ptr::null());
    assert_eq!(status, Status::FAILED);
    assert!(said.failed.is_empty() && said.described.is_none());
    // A host of another ABI: refused, nothing of its table but its version read.
    let (status, said) = describe(table, &HOST_ABI_2);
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

/// An image input of `T` at `data`: `width × height × channels`, rows `stride` bytes apart.
fn image_value<T>(
    kind: Kind,
    data: &[T],
    width: u32,
    height: u32,
    channels: u32,
    stride: usize,
) -> Value {
    Value {
        kind,
        channels,
        width,
        height,
        stride,
        data: data.as_ptr().cast_mut().cast(),
        len: std::mem::size_of_val(data),
        ..Value::NONE
    }
}

/// `value`, read: its view lives as long as the test's samples, not the value.
fn read<'a>(value: &Value) -> Result<Input<'a>, String> {
    // SAFETY: each test's value points at samples, and text, that outlive the read.
    unsafe { Input::read(value) }
}

#[test]
fn each_kind_of_input_is_read_through_its_view() {
    // Rows padded: 3 pixels in a stride of 4.
    let bytes = [1_u8, 2, 3, 0, 4, 5, 6, 0];
    let Ok(Input::U8(image)) = read(&image_value(Kind::U8, &bytes, 3, 2, 1, 4)) else {
        panic!("not a u8 image");
    };
    assert_eq!((image.width(), image.height(), image.channels()), (3, 2, 1));
    assert_eq!(
        image.rows().collect::<Vec<_>>(),
        [&[1, 2, 3][..], &[4, 5, 6]]
    );
    let wide = [7_u16; 2 * 3 * 2];
    let Ok(Input::U16(image)) = read(&image_value(Kind::U16, &wide, 2, 2, 3, 12)) else {
        panic!("not a u16 image");
    };
    assert_eq!(image.channels(), 3);
    assert_eq!(image.row(1), [7; 6]);
    let floats = [0.5_f32; 4 * 2];
    let Ok(Input::F32(image)) = read(&image_value(Kind::F32, &floats, 2, 1, 4, 32)) else {
        panic!("not an f32 image");
    };
    assert_eq!(image.row(0), [0.5; 8]);
    let sites = [10_u16, 20, 30, 40];
    let raw = Value {
        bayer: abi::bayer::GBRG,
        bits: 12,
        ..image_value(Kind::RAW, &sites, 2, 2, 1, 4)
    };
    let Ok(Input::Raw(read_raw)) = read(&raw) else {
        panic!("not a mosaic");
    };
    assert_eq!((read_raw.bayer, read_raw.bits), (abi::bayer::GBRG, 12));
    assert_eq!(read_raw.sites.row(1), [30, 40]);
    let scalar = Value {
        kind: Kind::SCALAR,
        scalar: -1.5,
        ..Value::NONE
    };
    assert!(matches!(read(&scalar), Ok(Input::Scalar(v)) if v == -1.5));
    let json = r#"{"mean": 2.0, "max": 7}"#;
    let table = Value {
        kind: Kind::TABLE,
        text: Str::of(json),
        ..Value::NONE
    };
    let Ok(Input::Table(read_table)) = read(&table) else {
        panic!("not a table");
    };
    assert_eq!(read_table["max"], 7.0);
}

#[test]
fn an_input_that_isnt_abi_1s_is_refused_with_why() {
    let bytes = [0_u8; 16];
    let words = [0_u16; 8];
    let u8s = |width, height, channels, stride| {
        image_value(Kind::U8, &bytes, width, height, channels, stride)
    };
    let latin1 = [0xe9_u8];
    let cases = [
        (u8s(0, 2, 1, 4), "it is 0 × 2"),
        (u8s(2, 2, 2, 4), "it has 2 channels"),
        (
            u8s(4, 2, 1, 3),
            "its stride, 3 bytes, isn't whole samples of a row of 4",
        ),
        (u8s(4, 5, 1, 4), "it holds 16 bytes, fewer than its 20"),
        (
            image_value(Kind::U16, &words, 2, 2, 1, 5),
            "its stride, 5 bytes, isn't whole samples of a row of 4",
        ),
        (
            Value {
                data: std::ptr::null_mut(),
                ..u8s(2, 2, 1, 2)
            },
            "its samples aren't where an image of its type can be",
        ),
        (
            Value {
                // One byte on: not where a u16 can be.
                data: words.as_ptr().cast::<u8>().wrapping_add(1).cast_mut(),
                len: 8,
                ..image_value(Kind::U16, &words, 2, 2, 1, 4)
            },
            "its samples aren't where an image of its type can be",
        ),
        (
            Value {
                bayer: 4,
                bits: 12,
                ..image_value(Kind::RAW, &words, 2, 2, 1, 4)
            },
            "its tile is 4, which ABI 1 has no tile for",
        ),
        (
            Value {
                bits: 17,
                ..image_value(Kind::RAW, &words, 2, 2, 1, 4)
            },
            "its sites have 17 significant bits",
        ),
        (
            Value {
                bits: 12,
                ..image_value(Kind::RAW, &words, 2, 2, 3, 12)
            },
            "it has 3 channels",
        ),
        (
            Value {
                kind: Kind::TABLE,
                text: Str {
                    ptr: latin1.as_ptr(),
                    len: 1,
                },
                ..Value::NONE
            },
            "its table isn't UTF-8",
        ),
        (
            Value {
                kind: Kind::TABLE,
                text: Str::of(r#"{"mean": "high"}"#),
                ..Value::NONE
            },
            "its table isn't named numbers",
        ),
    ];
    for (value, why) in cases {
        match read(&value) {
            Ok(input) => panic!("{why}: read as {input:?}"),
            Err(said) => assert!(said.starts_with(why), "`{said}` isn't `{why}`"),
        }
    }
}

#[test]
fn each_kind_of_output_is_asked_of_the_host_and_written() {
    let mut said = Told::default();
    {
        // SAFETY: the test's host table is static, and `said` outlives the outputs.
        let mut outputs = unsafe { Outputs::new(&HOST, (&raw mut said).cast()) };
        let mut words = outputs.u16(0, 2, 2, 3).unwrap();
        assert_eq!((words.width(), words.height(), words.channels()), (2, 2, 3));
        words.row_mut(1).fill(9);
        outputs.f32(1, 1, 1, 4).unwrap().row_mut(0).fill(0.25);
        let mut raw = outputs.raw(2, 2, 2, abi::bayer::BGGR, 10).unwrap();
        assert_eq!((raw.bayer, raw.bits), (abi::bayer::BGGR, 10));
        raw.sites.row_mut(0).copy_from_slice(&[1, 2]);
        outputs.scalar(3, 4.0).unwrap();
        let table = std::collections::BTreeMap::from([("n".to_owned(), 3.0)]);
        outputs.table(4, &table).unwrap();
        assert_eq!(
            outputs.raw(5, 2, 2, abi::bayer::RGGB, 0).unwrap_err(),
            "output 5: its sites have 0 significant bits"
        );
    }
    let kinds: Vec<(usize, Kind)> = said.outputs.iter().map(|(i, v, _)| (*i, v.kind)).collect();
    assert_eq!(
        kinds,
        [
            (0, Kind::U16),
            (1, Kind::F32),
            (2, Kind::RAW),
            (3, Kind::SCALAR),
            (4, Kind::TABLE)
        ]
    );
    let samples = |n: usize| -> Vec<u16> {
        let (_, made, buffer) = &said.outputs[n];
        // SAFETY: the buffer holds the output's `len` bytes.
        unsafe { std::slice::from_raw_parts(buffer.as_ptr().cast::<u16>(), made.len / 2) }.to_vec()
    };
    assert_eq!(samples(0), [0, 0, 0, 0, 0, 0, 9, 9, 9, 9, 9, 9]);
    assert_eq!(samples(2), [1, 2, 0, 0]);
    let (_, raw, _) = &said.outputs[2];
    assert_eq!((raw.bayer, raw.bits), (abi::bayer::BGGR, 10));
    assert_eq!(said.outputs[3].1.scalar, 4.0);
    assert_eq!(said.tables, [r#"{"n":3.0}"#]);
}

/// A test node: doubles its one image's samples, or makes its outputs as `mode` says.
struct Doubling;

#[derive(serde::Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
struct DoublingParams {
    /// What to do: `double`, `twice`, `gap`, `panic` or `log`.
    mode: String,
}

impl crate::Node for Doubling {
    type Params = DoublingParams;

    fn descriptor(&self) -> crate::NodeDescriptor {
        crate::NodeDescriptor::new("test.double", "Doubles an image.")
            .input(crate::Port::new(
                "image",
                crate::PortType::Image {
                    channels: Some(1),
                    sample: Some(crate::Sample::U8),
                },
                "An image.",
            ))
            .output(
                crate::Port::new("image", crate::PortType::ANY_IMAGE, "Doubled.").follows("image"),
            )
            .output(crate::Port::new(
                "count",
                crate::PortType::Scalar,
                "Its samples.",
            ))
            .stateful()
    }

    fn prepare(&self, params: DoublingParams) -> Result<Box<dyn Step>, String> {
        Ok(Box::new(DoublingStep(params.mode)))
    }
}

struct DoublingStep(String);

impl Step for DoublingStep {
    fn run(
        &mut self,
        host: &Host<'_>,
        inputs: &[Input<'_>],
        outputs: &mut Outputs<'_>,
    ) -> Result<(), String> {
        match self.0.as_str() {
            "twice" => {
                outputs.scalar(0, 1.0)?;
                outputs.scalar(0, 2.0)
            }
            "gap" => outputs.scalar(1, 1.0),
            "panic" => panic!("a test node panics"),
            "log" => {
                host.log(Level::Warn, "a warning");
                Ok(())
            }
            _ => {
                let Some(Input::U8(image)) = inputs.first() else {
                    return Err("no image".into());
                };
                let mut out = outputs.u8(0, image.width(), image.height(), 1)?;
                for y in 0..image.height() {
                    for (o, i) in out.row_mut(y).iter_mut().zip(image.row(y)) {
                        *o = i.saturating_mul(2);
                    }
                }
                outputs.scalar(1, f64::from(image.width() * image.height()))
            }
        }
    }
}

fn mode(mode: &str) -> DoublingParams {
    DoublingParams { mode: mode.into() }
}

#[test]
fn a_nodes_item_is_the_pipelines_descriptor_with_its_schema_and_backends() {
    let nodes = crate::Nodes::new().with(Doubling);
    let d = nodes.describe();
    assert_eq!(d.nodes.len(), 1);
    let item = serde_json::to_value(&d.nodes[0]).unwrap();
    assert_eq!(item["id"], "test.double");
    assert_eq!(item["version"], 1);
    assert_eq!(item["summary"], "Doubles an image.");
    assert_eq!(
        item["inputs"],
        serde_json::json!([{
            "name": "image",
            "type": { "kind": "image", "channels": 1, "sample": "u8" },
            "summary": "An image.",
        }])
    );
    assert_eq!(
        item["outputs"],
        serde_json::json!([
            { "name": "image", "type": { "kind": "image" }, "follows": "image", "summary": "Doubled." },
            { "name": "count", "type": { "kind": "scalar" }, "summary": "Its samples." },
        ])
    );
    assert_eq!(item["stateful"], true);
    assert_eq!(item["fusable"], false);
    assert_eq!(
        item["backends"],
        serde_json::json!({ "cpu": true, "cuda": false })
    );
    assert_eq!(item["parameters"]["properties"]["mode"]["type"], "string");
    assert_eq!(item["parameters"]["required"], serde_json::json!(["mode"]));
    for (ty, json) in [
        (crate::PortType::Raw, serde_json::json!({ "kind": "raw" })),
        (
            crate::PortType::Table,
            serde_json::json!({ "kind": "table" }),
        ),
        (
            crate::PortType::Image {
                channels: None,
                sample: Some(crate::Sample::F32),
            },
            serde_json::json!({ "kind": "image", "sample": "f32" }),
        ),
        (
            crate::PortType::Image {
                channels: Some(3),
                sample: Some(crate::Sample::U16),
            },
            serde_json::json!({ "kind": "image", "channels": 3, "sample": "u16" }),
        ),
    ] {
        assert_eq!(serde_json::to_value(ty).unwrap(), json);
    }
}

#[test]
fn nodes_prepare_by_id_their_parameters_read_through_serde() {
    let nodes = crate::Nodes::default().with(Doubling);
    assert!(
        nodes
            .prepare("test.double", r#"{"mode": "double"}"#)
            .is_ok()
    );
    let why = nodes
        .prepare("test.double", r#"{"mood": "double"}"#)
        .err()
        .unwrap();
    assert!(
        why.starts_with("its parameters don't parse: unknown field `mood`"),
        "{why}"
    );
    let why = nodes.prepare("test.double", "{}").err().unwrap();
    assert!(
        why.starts_with("its parameters don't parse: missing field `mode`"),
        "{why}"
    );
    let why = nodes.prepare("test.triple", "{}").err().unwrap();
    assert_eq!(why, "this extension has no node `test.triple`");
}

#[test]
fn a_node_runs_in_memory_as_tetera_would_run_it() {
    let image = crate::Data::U8 {
        width: 3,
        height: 1,
        channels: 1,
        samples: vec![1, 2, 200],
    };
    assert_eq!(
        crate::run_in_memory(&Doubling, mode("double"), std::slice::from_ref(&image)).unwrap(),
        [
            crate::Data::U8 {
                width: 3,
                height: 1,
                channels: 1,
                samples: vec![2, 4, 255],
            },
            crate::Data::Scalar(3.0),
        ]
    );
    let run = |m: &str| crate::run_in_memory(&Doubling, mode(m), &[]).unwrap_err();
    assert_eq!(run("double"), "`test.double` failed: no image");
    assert_eq!(
        run("twice"),
        "`test.double` failed: output 0: made twice; the host refused output 0"
    );
    assert_eq!(
        run("gap"),
        "`test.double` made no output 0, though it made 2 outputs"
    );
    assert_eq!(
        run("panic"),
        "`test.double` panicked: it panicked: a test node panics"
    );
    let mut step = crate::prepare_in_memory(&Doubling, mode("log")).unwrap();
    assert!(step.run(&[]).unwrap().is_empty());
    assert!(step.run(&[]).unwrap().is_empty());
    assert_eq!(
        step.logged(),
        [
            (abi::level::WARN, "a warning".to_owned()),
            (abi::level::WARN, "a warning".to_owned())
        ]
    );
    let bad = crate::Data::U8 {
        width: 2,
        height: 2,
        channels: 1,
        samples: vec![0; 3],
    };
    assert_eq!(
        crate::run_in_memory(&Doubling, mode("double"), &[bad]).unwrap_err(),
        "`test.double`: input 0: it holds 3 samples, not the 4 its sizes say"
    );
}

#[test]
fn data_is_lent_with_each_field_its_kind_says() {
    use crate::Data;
    let mut texts = Vec::new();
    let u8s = Data::U8 {
        width: 3,
        height: 2,
        channels: 3,
        samples: vec![1; 18],
    };
    let lent = u8s.lend(&mut texts).unwrap();
    assert_eq!(
        (
            lent.kind,
            lent.width,
            lent.height,
            lent.channels,
            lent.stride,
            lent.len
        ),
        (Kind::U8, 3, 2, 3, 9, 18)
    );
    let Data::U8 { samples, .. } = &u8s else {
        unreachable!()
    };
    assert_eq!(lent.data.cast_const(), samples.as_ptr());
    let u16s = Data::U16 {
        width: 2,
        height: 3,
        channels: 1,
        samples: vec![2; 6],
    };
    let lent = u16s.lend(&mut texts).unwrap();
    assert_eq!((lent.kind, lent.stride, lent.len), (Kind::U16, 4, 12));
    let floats = Data::F32 {
        width: 1,
        height: 2,
        channels: 4,
        samples: vec![0.5; 8],
    };
    let lent = floats.lend(&mut texts).unwrap();
    assert_eq!((lent.kind, lent.stride, lent.len), (Kind::F32, 16, 32));
    let raw = Data::Raw {
        width: 3,
        height: 2,
        bayer: abi::bayer::GBRG,
        bits: 12,
        sites: vec![7; 6],
    };
    let lent = raw.lend(&mut texts).unwrap();
    assert_eq!(
        (
            lent.kind,
            lent.channels,
            lent.stride,
            lent.len,
            lent.bayer,
            lent.bits
        ),
        (Kind::RAW, 1, 6, 12, abi::bayer::GBRG, 12)
    );
    let lent = Data::Scalar(-0.5).lend(&mut texts).unwrap();
    assert_eq!((lent.kind, lent.scalar), (Kind::SCALAR, -0.5));
    assert!(lent.data.is_null());
    let table = Data::Table(std::collections::BTreeMap::from([("n".to_owned(), 2.0)]));
    let lent = table.lend(&mut texts).unwrap();
    assert_eq!(lent.kind, Kind::TABLE);
    // SAFETY: the text is `texts`' last, alive for the read.
    assert_eq!(unsafe { lent.text.as_str() }, Some(r#"{"n":2.0}"#));
}

#[test]
fn an_outputs_data_is_made_as_its_spec_says_or_refused_with_why() {
    use crate::Data;
    let spec = |kind, width, height, channels| Value {
        kind,
        width,
        height,
        channels,
        ..Value::NONE
    };
    assert_eq!(
        Data::made(&spec(Kind::U16, 2, 1, 3)).unwrap(),
        Data::U16 {
            width: 2,
            height: 1,
            channels: 3,
            samples: vec![0; 6]
        }
    );
    let raw = Value {
        bayer: abi::bayer::RGGB,
        bits: 10,
        ..spec(Kind::RAW, 2, 2, 1)
    };
    assert_eq!(
        Data::made(&raw).unwrap(),
        Data::Raw {
            width: 2,
            height: 2,
            bayer: 0,
            bits: 10,
            sites: vec![0; 4]
        }
    );
    for (bad, why) in [
        (spec(Kind::U8, 0, 2, 1), "it is 0 × 2"),
        (spec(Kind::U8, 2, 0, 1), "it is 2 × 0"),
        (spec(Kind::F32, 2, 2, 2), "it has 2 channels"),
        (
            spec(Kind::RAW, 2, 2, 1),
            "its sites have 0 significant bits",
        ),
    ] {
        assert_eq!(Data::made(&bad).unwrap_err(), why);
    }
    let mut made = Data::made(&spec(Kind::U8, 1, 1, 1)).unwrap();
    assert!(!made.samples_mut().is_null());
    assert!(Data::Scalar(1.0).samples_mut().is_null());
}
