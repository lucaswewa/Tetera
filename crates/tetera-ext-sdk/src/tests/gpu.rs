//! The GPU's safe wrappers, against a host that keeps its buffers in memory: what each asks
//! of the host, the launch's checks, a buffer freeing itself, and the in-memory host's
//! refusal.

use crate::abi::{self, Ctx, HostTable, Status, Str, Value};
use crate::gpu::{Arg, Gpu, Launch};
use crate::{
    Data, Host, Input, Node, NodeDescriptor, Outputs, Port, PortType, Step, run_in_memory,
};
use std::collections::BTreeMap;

/// Host functions that refuse, for tables whose tests use no GPU.
pub(super) const REFUSING: HostTable = HostTable {
    abi: abi::ABI,
    reserved: 0,
    describe: refuse_describe,
    output: refuse_output,
    fail: refuse_fail,
    log: refuse_log,
    gpu_alloc: refuse_alloc,
    gpu_free: refuse_free,
    gpu_upload: refuse_upload,
    gpu_download: refuse_download,
    gpu_module: refuse_module,
    gpu_kernel: refuse_kernel,
    gpu_launch: refuse_launch,
    instrument: refuse_instrument,
    result: refuse_result,
    artifact: refuse_artifact,
};

unsafe extern "C" fn refuse_instrument(_: Ctx, _: Str, _: *mut Str, _: *mut Value) -> Status {
    Status::FAILED
}

unsafe extern "C" fn refuse_artifact(_: Ctx, _: Str, _: *const Value, _: *mut Str) -> Status {
    Status::FAILED
}

unsafe extern "C" fn refuse_result(_: Ctx, _: Str) -> Status {
    Status::FAILED
}

unsafe extern "C" fn refuse_describe(_: Ctx, _: Str) -> Status {
    Status::FAILED
}

unsafe extern "C" fn refuse_output(_: Ctx, _: usize, _: *const Value, _: *mut Value) -> Status {
    Status::FAILED
}

unsafe extern "C" fn refuse_fail(_: Ctx, _: Str) {}

unsafe extern "C" fn refuse_log(_: Ctx, _: u32, _: Str) {}

unsafe extern "C" fn refuse_alloc(_: Ctx, _: usize, _: *mut u64) -> Status {
    Status::FAILED
}

unsafe extern "C" fn refuse_free(_: Ctx, _: u64) -> Status {
    Status::FAILED
}

unsafe extern "C" fn refuse_upload(_: Ctx, _: u64, _: usize, _: *const u8, _: usize) -> Status {
    Status::FAILED
}

unsafe extern "C" fn refuse_download(_: Ctx, _: u64, _: usize, _: *mut u8, _: usize) -> Status {
    Status::FAILED
}

unsafe extern "C" fn refuse_module(_: Ctx, _: *const u8, _: usize, _: *mut u64) -> Status {
    Status::FAILED
}

unsafe extern "C" fn refuse_kernel(_: Ctx, _: u64, _: Str, _: *mut u64, _: *mut usize) -> Status {
    Status::FAILED
}

unsafe extern "C" fn refuse_launch(
    _: Ctx,
    _: u64,
    _: *const abi::Launch,
    _: *const abi::Arg,
    _: usize,
) -> Status {
    Status::FAILED
}

/// A GPU kept in memory: buffers by address, what was freed, the modules, and each launch.
#[derive(Default)]
struct Fake {
    buffers: BTreeMap<u64, Vec<u8>>,
    next: u64,
    freed: Vec<u64>,
    modules: Vec<Vec<u8>>,
    launched: Vec<(u64, abi::Launch, Vec<Vec<u8>>)>,
}

/// The fake `ctx` is.
///
/// # Safety
///
/// `ctx` must be a `Fake` the test keeps alive and lends to no one else.
unsafe fn fake<'a>(ctx: Ctx) -> &'a mut Fake {
    // SAFETY: as the caller promises.
    unsafe { &mut *ctx.cast::<Fake>() }
}

/// The fake's kernel `add`'s handle. It takes an address, a count and a float.
const ADD: u64 = 7;

static FAKE: HostTable = HostTable {
    gpu_alloc: fake_alloc,
    gpu_free: fake_free,
    gpu_upload: fake_upload,
    gpu_download: fake_download,
    gpu_module: fake_module,
    gpu_kernel: fake_kernel,
    gpu_launch: fake_launch,
    ..REFUSING
};

unsafe extern "C" fn fake_alloc(ctx: Ctx, len: usize, address: *mut u64) -> Status {
    // SAFETY: each test lends its `Fake`; the wrapper lends the address to write.
    let fake = unsafe { fake(ctx) };
    if len > 1024 {
        return Status::FAILED;
    }
    fake.next += 1;
    let at = fake.next << 12;
    fake.buffers.insert(at, vec![0; len]);
    // SAFETY: as above.
    unsafe { address.write(at) };
    Status::OK
}

unsafe extern "C" fn fake_free(ctx: Ctx, address: u64) -> Status {
    // SAFETY: as for `fake_alloc`.
    let fake = unsafe { fake(ctx) };
    fake.freed.push(address);
    match fake.buffers.remove(&address) {
        Some(_) => Status::OK,
        None => Status::FAILED,
    }
}

unsafe extern "C" fn fake_upload(
    ctx: Ctx,
    address: u64,
    offset: usize,
    src: *const u8,
    len: usize,
) -> Status {
    // SAFETY: as for `fake_alloc`; the wrapper lends `len` bytes at `src`.
    let (fake, src) = unsafe { (fake(ctx), std::slice::from_raw_parts(src, len)) };
    match fake
        .buffers
        .get_mut(&address)
        .and_then(|b| b.get_mut(offset..offset + len))
    {
        Some(bytes) => {
            bytes.copy_from_slice(src);
            Status::OK
        }
        None => Status::FAILED,
    }
}

unsafe extern "C" fn fake_download(
    ctx: Ctx,
    address: u64,
    offset: usize,
    dst: *mut u8,
    len: usize,
) -> Status {
    // SAFETY: as for `fake_upload`, the bytes lent to write.
    let (fake, dst) = unsafe { (fake(ctx), std::slice::from_raw_parts_mut(dst, len)) };
    match fake
        .buffers
        .get(&address)
        .and_then(|b| b.get(offset..offset + len))
    {
        Some(bytes) => {
            dst.copy_from_slice(bytes);
            Status::OK
        }
        None => Status::FAILED,
    }
}

unsafe extern "C" fn fake_module(
    ctx: Ctx,
    image: *const u8,
    len: usize,
    module: *mut u64,
) -> Status {
    // SAFETY: as for `fake_upload`; the module's handle to write.
    unsafe {
        let fake = fake(ctx);
        fake.modules
            .push(std::slice::from_raw_parts(image, len).to_vec());
        module.write(fake.modules.len() as u64);
    }
    Status::OK
}

unsafe extern "C" fn fake_kernel(
    _: Ctx,
    module: u64,
    name: Str,
    kernel: *mut u64,
    params: *mut usize,
) -> Status {
    // SAFETY: the wrapper lends the name, and the places to write.
    unsafe {
        if module != 1 || name.as_str() != Some("add") {
            return Status::FAILED;
        }
        kernel.write(ADD);
        params.write(3);
    }
    Status::OK
}

unsafe extern "C" fn fake_launch(
    ctx: Ctx,
    kernel: u64,
    launch: *const abi::Launch,
    args: *const abi::Arg,
    count: usize,
) -> Status {
    // SAFETY: as for `fake_alloc`; the wrapper lends the launch and `count` arguments, each
    // `size` bytes at `value`.
    let (fake, launch, args) = unsafe {
        let args = std::slice::from_raw_parts(args, count)
            .iter()
            .map(|a| std::slice::from_raw_parts(a.value.cast::<u8>(), a.size).to_vec())
            .collect::<Vec<_>>();
        (fake(ctx), *launch, args)
    };
    let address = u64::from_ne_bytes(args[0].clone().try_into().unwrap());
    let n = u32::from_ne_bytes(args[1].clone().try_into().unwrap()) as usize;
    let value = f32::from_ne_bytes(args[2].clone().try_into().unwrap());
    let Some(buffer) = fake.buffers.get_mut(&address) else {
        return Status::FAILED;
    };
    for sample in buffer.chunks_mut(4).take(n) {
        let added = f32::from_ne_bytes((&*sample).try_into().unwrap()) + value;
        sample.copy_from_slice(&added.to_ne_bytes());
    }
    fake.launched.push((kernel, launch, args));
    Status::OK
}

#[test]
fn a_kernel_runs_on_a_buffer_that_frees_itself() {
    let mut fake = Fake::default();
    let gpu = Gpu::new(&FAKE, (&raw mut fake).cast());
    let module = gpu.module(b"PTX").unwrap();
    let kernel = gpu.kernel(module, "add").unwrap();
    assert_eq!(kernel.params(), 3);
    let mut out = [0.0_f32; 3];
    let address = {
        let samples = gpu.upload(&[1.0_f32, 2.0, 3.0]).unwrap();
        assert_eq!((samples.len(), samples.is_empty()), (12, false));
        let none = gpu.alloc(0).unwrap();
        assert_eq!(
            (none.len(), none.is_empty()),
            (0, true),
            "as a host may give"
        );
        drop(none);
        let (n, value) = (3_u32, 0.5_f32);
        let args = [Arg::buffer(&samples), Arg::value(&n), Arg::value(&value)];
        gpu.launch(kernel, Launch::linear(n, 256), &args).unwrap();
        samples.download(0, &mut out).unwrap();
        let mut last = [0.0_f32];
        samples.download(8, &mut last).unwrap();
        assert_eq!(last, [3.5], "from byte 8");
        samples.address()
    };
    assert_eq!(out, [1.5, 2.5, 3.5]);
    assert_eq!(fake.freed[1..], [address], "freed as it dropped, once");
    assert!(fake.buffers.is_empty());
    assert_eq!(fake.modules, [b"PTX".to_vec()]);
    let (handle, launch, args) = &fake.launched[0];
    assert_eq!(*handle, 7);
    assert_eq!(
        (launch.grid, launch.block, launch.shared),
        ([1, 1, 1], [256, 1, 1], 0)
    );
    assert_eq!(
        args[0],
        address.to_ne_bytes(),
        "the buffer's address, as the kernel takes it"
    );
}

#[test]
fn a_workflows_run_reaches_the_hosts_gpu_as_a_node_does() {
    let mut fake = Fake::default();
    // SAFETY: the table is static, and the fake outlives the instrument, on this thread.
    let instrument = unsafe { crate::Instrument::new(&FAKE, (&raw mut fake).cast()) };
    let gpu = instrument.gpu();
    let mut buffer = gpu.upload(&[1.0_f32, 2.0]).unwrap();
    buffer.upload(4, &[3.0_f32]).unwrap();
    let mut back = [0.0_f32; 2];
    buffer.download(0, &mut back).unwrap();
    assert_eq!(back, [1.0, 3.0]);
    drop(buffer);
    assert_eq!(
        fake.freed.len(),
        1,
        "freed through the host when it dropped"
    );
    assert!(fake.buffers.is_empty());
}

#[test]
fn a_launch_is_counted_and_its_grid_checked_before_the_host_is_asked() {
    let mut fake = Fake::default();
    let gpu = Gpu::new(&FAKE, (&raw mut fake).cast());
    let kernel = gpu.kernel(gpu.module(b"PTX").unwrap(), "add").unwrap();
    let samples = gpu.alloc(16).unwrap();
    let n = 4_u32;
    let err = gpu
        .launch(
            kernel,
            Launch::linear(4, 32),
            &[Arg::buffer(&samples), Arg::value(&n)],
        )
        .unwrap_err();
    assert_eq!(err, "the kernel takes 3 arguments, and was given 2");
    let args = [Arg::buffer(&samples), Arg::value(&n), Arg::value(&1.0_f32)];
    for launch in [
        Launch::linear(0, 32),
        Launch::linear(4, 0),
        Launch::new([1, 0, 1], [32, 1, 1]),
        Launch::new([1, 1, 1], [32, 1, 0]),
    ] {
        let err = gpu.launch(kernel, launch, &args).unwrap_err();
        assert!(err.ends_with("is empty"), "{launch:?}: {err}");
    }
    gpu.launch(kernel, Launch::linear(4, 32).shared(64), &args)
        .unwrap();
    drop(samples);
    assert_eq!(
        fake.launched.len(),
        1,
        "the host was asked for the last launch alone"
    );
    let (_, launch, _) = &fake.launched[0];
    assert_eq!((launch.shared, launch.reserved), (64, 0));
    assert_eq!(Launch::linear(513, 256).grid, [3, 1, 1]);
    assert_eq!(Launch::linear(512, 256).grid, [2, 1, 1]);
}

#[test]
fn a_refusal_is_an_error_naming_the_hosts_function() {
    let mut fake = Fake::default();
    let gpu = Gpu::new(&FAKE, (&raw mut fake).cast());
    let refused = |result: Result<(), String>, function: &str| {
        let err = result.unwrap_err();
        assert!(err.contains(&format!("`{function}` refused")), "{err}");
    };
    refused(gpu.alloc(2048).map(drop), "gpu_alloc");
    refused(
        gpu.kernel(gpu.module(b"PTX").unwrap(), "sub").map(drop),
        "gpu_kernel",
    );
    let mut samples = gpu.alloc(8).unwrap();
    refused(samples.upload(4, &[1_u32, 2]), "gpu_upload");
    refused(samples.download(4, &mut [0_u32; 2]), "gpu_download");
    samples.upload(4, &[9_u32]).unwrap();
    let mut back = [0_u8; 8];
    samples.download(0, &mut back).unwrap();
    assert_eq!(back[4..], 9_u32.to_ne_bytes(), "from byte 4");
    let gpu = Gpu::new(&REFUSING, std::ptr::null_mut());
    refused(gpu.module(b"PTX").map(drop), "gpu_module");
}

/// A node whose step asks for a GPU buffer.
struct OnTheGpu;

impl Node for OnTheGpu {
    type Params = ();

    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor::new("test.gpu", "Asks for a GPU buffer.")
            .input(Port::new("image", PortType::ANY_IMAGE, "An image."))
            .output(Port::new("image", PortType::ANY_IMAGE, "An image.").follows("image"))
    }

    fn prepare(&self, (): ()) -> Result<Box<dyn Step>, String> {
        Ok(Box::new(OnTheGpu))
    }
}

impl Step for OnTheGpu {
    fn run(&mut self, host: &Host<'_>, _: &[Input<'_>], _: &mut Outputs<'_>) -> Result<(), String> {
        host.gpu().alloc(16).map(drop)
    }
}

#[test]
fn in_memory_there_is_no_gpu() {
    let image = Data::U8 {
        width: 1,
        height: 1,
        channels: 1,
        samples: vec![7],
    };
    let err = run_in_memory(&OnTheGpu, (), &[image]).unwrap_err();
    assert!(
        err.starts_with("`test.gpu` failed: gpu_alloc: in memory, there is no GPU"),
        "{err}"
    );
    assert!(
        err.ends_with("`gpu_alloc` refused, saying why in the call's failure"),
        "{err}"
    );
}
