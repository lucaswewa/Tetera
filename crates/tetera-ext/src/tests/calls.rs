//! Calls across the boundary: each kind of value both ways, a step's state, its outputs
//! checked, its failures and panics, and its release, once.

use super::libraries::{library, workspace};
use crate::calls::{Data, MAX_OUTPUTS};
use crate::host::Made;
use crate::loader::{Loaded, load_library};
use crate::{Manifest, Step};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use tetera_ext_sdk::abi::{self, Ctx, ExtensionTable, HostTable, Kind, Status, Str, Value};

/// The echo fixture, loaded under a manifest providing its nodes.
fn echo() -> Loaded {
    let manifest = std::fs::read_to_string(
        workspace().join("extensions/samples/rust/ext-hello/manifest.toml"),
    )
    .unwrap()
    .replace("org.tetera.samples.hello", "org.example.echo")
    .replace(
        "nodes = [\"hello.greet\"]",
        "nodes = [\"echo.copy\", \"echo.count\", \"echo.twice\", \"echo.wrong\", \"echo.gap\", \"echo.fail\", \"echo.panic\"]",
    );
    load_library(
        &library("ext-fixture-echo"),
        &Manifest::parse(&manifest).unwrap(),
        Err("none".into()),
        None,
    )
    .unwrap()
}

fn hello() -> Loaded {
    let manifest = std::fs::read_to_string(
        workspace().join("extensions/samples/rust/ext-hello/manifest.toml"),
    )
    .unwrap();
    load_library(
        &library("ext-hello"),
        &Manifest::parse(&manifest).unwrap(),
        Err("none".into()),
        None,
    )
    .unwrap()
}

fn one_of_each() -> Vec<Data> {
    vec![
        Data::Raw {
            width: 3,
            height: 2,
            bayer: abi::bayer::GRBG,
            bits: 12,
            sites: vec![1, 2, 3, 4, 5, 4095],
        },
        Data::U8 {
            width: 2,
            height: 2,
            channels: 3,
            samples: (0..12).collect(),
        },
        Data::U16 {
            width: 1,
            height: 3,
            channels: 1,
            samples: vec![0, 30_000, 65_535],
        },
        Data::F32 {
            width: 1,
            height: 1,
            channels: 4,
            samples: vec![-1.5, 0.0, 0.25, f32::MAX],
        },
        Data::Raw {
            width: 1,
            height: 1,
            bayer: abi::bayer::GBRG,
            bits: 16,
            sites: vec![65_535],
        },
        Data::Scalar(-2.75),
        Data::Table(BTreeMap::from([
            ("mean".to_owned(), 2.0),
            ("max".to_owned(), 7.5),
        ])),
    ]
}

#[test]
fn each_kind_of_value_crosses_both_ways_exactly() {
    let echo = echo();
    let mut step = echo.prepare("echo.copy", "{}").unwrap();
    assert_eq!(step.node(), "echo.copy");
    let inputs = one_of_each();
    assert_eq!(step.run(&inputs).unwrap(), inputs);
    // No inputs, no outputs.
    assert!(step.run(&[]).unwrap().is_empty());
}

#[test]
fn a_step_keeps_its_state_between_runs_and_each_step_its_own() {
    let echo = echo();
    let mut first = echo.prepare("echo.count", "{}").unwrap();
    let mut second = echo.prepare("echo.count", "{}").unwrap();
    for n in 1..=3 {
        assert_eq!(first.run(&[]).unwrap(), [Data::Scalar(f64::from(n))]);
    }
    assert_eq!(second.run(&[]).unwrap(), [Data::Scalar(1.0)]);
}

#[test]
fn ext_hello_counts_what_it_is_given_and_reads_its_parameters() {
    let hello = hello();
    let mut step = hello
        .prepare("hello.greet", r#"{"greeting": "hi"}"#)
        .unwrap();
    let outputs = step.run(&one_of_each()).unwrap();
    assert_eq!(
        outputs,
        [Data::Table(BTreeMap::from([
            ("inputs".to_owned(), 7.0),
            ("images".to_owned(), 5.0),
            ("samples".to_owned(), 6.0 + 12.0 + 3.0 + 4.0 + 1.0),
            ("sum".to_owned(), -2.75),
        ]))]
    );
    let why = hello.prepare("hello.greet", "not json").unwrap_err();
    assert!(
        why.starts_with("`hello.greet` can't be prepared: its parameters aren't JSON"),
        "{why}"
    );
    assert_eq!(
        hello.prepare("hello.wave", "{}").unwrap_err(),
        "org.tetera.samples.hello gives no node `hello.wave`"
    );
}

#[test]
fn an_output_made_twice_of_the_wrong_size_or_left_out_is_the_steps_error() {
    let echo = echo();
    let run = |node: &str| echo.prepare(node, "{}").unwrap().run(&[]).unwrap_err();
    assert_eq!(
        run("echo.twice"),
        "`echo.twice` failed: output 0: made twice; the host refused output 0"
    );
    assert_eq!(
        run("echo.wrong"),
        "`echo.wrong` failed: output 0: it has 2 channels; the host refused output 0"
    );
    assert_eq!(
        run("echo.gap"),
        "`echo.gap` made no output 0, though it made 2 outputs"
    );
}

#[test]
fn a_steps_failure_and_its_panic_are_the_calls_and_the_host_goes_on() {
    let echo = echo();
    assert_eq!(
        echo.prepare("echo.fail", "{}")
            .unwrap()
            .run(&[])
            .unwrap_err(),
        "`echo.fail` failed: a fixture's step fails"
    );
    let mut panicking = echo.prepare("echo.panic", "{}").unwrap();
    assert_eq!(
        panicking.run(&[]).unwrap_err(),
        "`echo.panic` panicked: it panicked: a fixture's step panics"
    );
    // The same step again, and another: the extension goes on.
    assert!(panicking.run(&[]).is_err());
    let mut copy = echo.prepare("echo.copy", "{}").unwrap();
    assert_eq!(copy.run(&[Data::Scalar(1.0)]).unwrap(), [Data::Scalar(1.0)]);
}

#[test]
fn a_panic_in_the_hosts_output_is_caught_as_the_runs_failure() {
    let echo = echo();
    let mut step = echo.prepare("echo.copy", "{}").unwrap();
    step.panic_in = Some("output");
    assert_eq!(
        step.run(&[Data::Scalar(1.0)]).unwrap_err(),
        "`echo.copy` failed: the host's `output` panicked: a test's panic in the host's `output`; the host refused output 0"
    );
    step.panic_in = None;
    assert!(step.run(&[Data::Scalar(1.0)]).is_ok());
}

#[test]
fn an_input_whose_samples_dont_fit_its_sizes_is_refused_before_the_call() {
    let echo = echo();
    let mut step = echo.prepare("echo.copy", "{}").unwrap();
    let cases = [
        (
            Data::U8 {
                width: 2,
                height: 2,
                channels: 1,
                samples: vec![0; 3],
            },
            "it holds 3 samples, not the 4 its sizes say",
        ),
        (
            Data::U16 {
                width: 2,
                height: 2,
                channels: 2,
                samples: vec![0; 8],
            },
            "it has 2 channels",
        ),
        (
            Data::F32 {
                width: 0,
                height: 2,
                channels: 1,
                samples: vec![],
            },
            "it is 0 × 2",
        ),
        (
            Data::Raw {
                width: 1,
                height: 1,
                bayer: 9,
                bits: 12,
                sites: vec![0],
            },
            "its tile is 9, which ABI 1 has no tile for",
        ),
    ];
    for (input, why) in cases {
        assert_eq!(
            step.run(&[Data::Scalar(0.0), input]).unwrap_err(),
            format!("`echo.copy`: input 1: {why}")
        );
    }
}

/// What the fake table counted.
static PREPARED: AtomicUsize = AtomicUsize::new(0);
static RELEASED: AtomicUsize = AtomicUsize::new(0);

/// A fake extension's handle: any address the host never reads.
const HANDLE: usize = 0x5ee0;

unsafe extern "C" fn fake_describe(_: *const HostTable, _: Ctx) -> Status {
    Status::OK
}

unsafe extern "C" fn fake_prepare(
    _: *const HostTable,
    _: Ctx,
    node: Str,
    _: Str,
    step: *mut *mut std::ffi::c_void,
) -> Status {
    PREPARED.fetch_add(1, Ordering::SeqCst);
    // SAFETY: the host lends the node's name for the call.
    match unsafe { node.as_str() } {
        // SAFETY: the host lends the step's place for the call.
        Some("fake.step") => unsafe { step.write(std::ptr::without_provenance_mut(HANDLE)) },
        Some("fake.odd") => return Status(7),
        Some("fake.both") => {
            // SAFETY: as above.
            unsafe { step.write(std::ptr::without_provenance_mut(HANDLE)) };
            return Status::FAILED;
        }
        _ => {}
    }
    Status::OK
}

unsafe extern "C" fn fake_run(
    _: *const HostTable,
    _: Ctx,
    _: *mut std::ffi::c_void,
    _: *const Value,
    _: usize,
) -> Status {
    Status(9)
}

unsafe extern "C" fn fake_release(step: *mut std::ffi::c_void) {
    assert_eq!(step.addr(), HANDLE);
    RELEASED.fetch_add(1, Ordering::SeqCst);
}

unsafe extern "C" fn fake_check(_: *const HostTable, _: Ctx, _: Str, _: Str) -> Status {
    Status(8)
}

/// Ends well with no result, but for `fake.odd`, which answers 6.
unsafe extern "C" fn fake_work(_: *const HostTable, _: Ctx, workflow: Str, _: Str) -> Status {
    // SAFETY: the host lends the workflow's name for the call.
    match unsafe { workflow.as_str() } {
        Some("fake.odd") => Status(6),
        _ => Status::OK,
    }
}

/// The fake's table, and nothing it describes.
pub(super) static FAKE: ExtensionTable = ExtensionTable {
    abi: abi::ABI,
    reserved: 0,
    describe: fake_describe,
    prepare: fake_prepare,
    run: fake_run,
    release: fake_release,
    check: fake_check,
    work: fake_work,
};

#[test]
fn a_step_is_released_once_when_it_drops_and_odd_answers_are_refused() {
    let fake = Loaded::fake(
        &FAKE,
        tetera_ext_sdk::Description::nodes(["fake.step", "fake.none", "fake.odd", "fake.both"]),
    );
    let released = RELEASED.load(Ordering::SeqCst);
    let mut step = fake.prepare("fake.step", "{}").unwrap();
    assert_eq!(
        step.run(&[]).unwrap_err(),
        "`fake.step`: its `run` answered 9, which ABI 1 has no status for"
    );
    assert_eq!(RELEASED.load(Ordering::SeqCst), released);
    drop(step);
    assert_eq!(RELEASED.load(Ordering::SeqCst), released + 1);
    assert_eq!(
        fake.prepare("fake.none", "{}").unwrap_err(),
        "`fake.none`: its `prepare` gave no step"
    );
    assert_eq!(
        fake.prepare("fake.odd", "{}").unwrap_err(),
        "`fake.odd`: its `prepare` answered 7, which ABI 1 has no status for"
    );
    // A step given with a failure: released at once, as the host keeps none.
    assert!(
        fake.prepare("fake.both", "{}")
            .unwrap_err()
            .starts_with("`fake.both` can't be prepared")
    );
    assert_eq!(RELEASED.load(Ordering::SeqCst), released + 2);
    assert!(PREPARED.load(Ordering::SeqCst) >= 4);
    // A step can move to another thread, and be run and dropped there.
    let step: Step = fake.prepare("fake.step", "{}").unwrap();
    std::thread::spawn(move || drop(step)).join().unwrap();
    assert_eq!(RELEASED.load(Ordering::SeqCst), released + 3);
}

/// Calls the host's `output` for a running call, `spec` its ask: its status, and the call.
fn output(index: usize, spec: &Value, running: bool) -> (Status, crate::host::Call<'static>) {
    let mut call = crate::host::Call::to("org.example.x");
    call.running = running;
    let mut made = Value::NONE;
    // SAFETY: the call, the spec and the value to fill outlive the call to `output`.
    let status = unsafe { (crate::host::HOST.output)(call.ctx(), index, spec, &raw mut made) };
    (status, call)
}

#[test]
fn an_output_on_the_gpu_is_made_only_for_a_step_the_host_runs_there() {
    let spec = Value {
        kind: Kind::DEVICE_U8,
        channels: 1,
        width: 2,
        height: 2,
        ..Value::NONE
    };
    let (status, call) = output(0, &spec, true);
    assert_eq!(status, Status::FAILED);
    assert_eq!(
        call.failures,
        ["output 0: on the GPU, made only for a step the host runs there"]
    );
    assert!(call.outputs.is_empty());
}

#[test]
fn the_hosts_output_refuses_what_abi_1_doesnt_ask() {
    let image = |width, height, channels| Value {
        kind: Kind::U8,
        width,
        height,
        channels,
        ..Value::NONE
    };
    for (index, spec, running, why) in [
        (
            0,
            image(2, 2, 1),
            false,
            "output 0: asked for outside a step's run",
        ),
        (
            MAX_OUTPUTS,
            image(2, 2, 1),
            true,
            "output 64: a run makes at most 64 outputs",
        ),
        (0, image(2, 2, 5), true, "output 0: it has 5 channels"),
        (
            0,
            image(65_536, 65_536, 4),
            true,
            "output 0: 65536 × 65536 × 4 is larger than 4294967296 bytes",
        ),
        (
            0,
            Value {
                kind: Kind(42),
                ..Value::NONE
            },
            true,
            "output 0: its kind is 42, which ABI 1 doesn't have",
        ),
        (
            0,
            Value {
                kind: Kind::TABLE,
                text: Str::of("[1, 2]"),
                ..Value::NONE
            },
            true,
            "output 0: its table isn't named numbers",
        ),
    ] {
        let (status, call) = output(index, &spec, running);
        assert_eq!(status, Status::FAILED, "{why}");
        assert_eq!(call.failures.len(), 1, "{why}");
        assert!(
            call.failures[0].starts_with(why),
            "`{}` isn't `{why}`",
            call.failures[0]
        );
    }
    // No spec, or nothing to fill.
    let mut call = crate::host::Call::to("x");
    call.running = true;
    // SAFETY: null is refused before anything is read or written.
    let status = unsafe {
        (crate::host::HOST.output)(call.ctx(), 0, std::ptr::null(), std::ptr::null_mut())
    };
    assert_eq!(status, Status::FAILED);
    assert_eq!(call.failures, ["output 0: no spec, or no value to fill"]);
    // An output made, its buffer the host's, its samples zero.
    let (status, call) = output(2, &image(3, 1, 3), true);
    assert_eq!(status, Status::OK);
    assert_eq!(call.outputs.len(), 3);
    assert_eq!(
        call.outputs[2],
        Some(Made::Host(Data::U8 {
            width: 3,
            height: 1,
            channels: 3,
            samples: vec![0; 9]
        }))
    );
}

/// `ext-invert`, loaded under its own manifest.
fn invert() -> Loaded {
    let manifest = std::fs::read_to_string(
        workspace().join("extensions/samples/rust/ext-invert/manifest.toml"),
    )
    .unwrap();
    load_library(
        &library("ext-invert"),
        &Manifest::parse(&manifest).unwrap(),
        Err("none".into()),
        None,
    )
    .unwrap()
}

#[test]
fn ext_invert_loads_its_descriptor_crosses_and_it_inverts_a_frame() {
    let invert = invert();
    let item = &invert.description.nodes[0];
    assert_eq!(item.id, "samples.invert");
    assert_eq!(item.more["inputs"][0]["type"]["kind"], "image");
    assert_eq!(item.more["outputs"][0]["follows"], "image");
    assert_eq!(item.more["backends"]["cpu"], true);
    assert!(item.more["parameters"]["properties"]["maximum"].is_object());
    let mut step = invert
        .prepare("samples.invert", r#"{"maximum": 4095}"#)
        .unwrap();
    let frame = Data::U16 {
        width: 2,
        height: 2,
        channels: 1,
        samples: vec![0, 95, 4_000, 4_095],
    };
    assert_eq!(
        step.run(&[frame]).unwrap(),
        [Data::U16 {
            width: 2,
            height: 2,
            channels: 1,
            samples: vec![4_095, 4_000, 95, 0],
        }]
    );
    let why = invert
        .prepare("samples.invert", r#"{"maximm": 1}"#)
        .unwrap_err();
    assert!(
        why.starts_with(
            "`samples.invert` can't be prepared: its parameters don't parse: unknown field `maximm`"
        ),
        "{why}"
    );
}
