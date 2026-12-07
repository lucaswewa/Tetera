//! The host's GPU, lent to extensions: the fixture's own kernel run through the SDK, and each
//! misuse refused, as an error; the permission and the GPU checked first; and the host's
//! functions called directly, as an extension in C would.

use super::Scratch;
use super::libraries::{library, workspace};
use crate::gpu::{Access, Lent};
use crate::host::{Call, HOST};
use crate::loader::{Loaded, load_library};
use crate::{Data, Extensions, Manifest, Writer};
use std::io::Cursor;
use std::sync::Arc;
use tetera_ext_sdk::abi::{Launch, Status, Str};

/// The fixture's manifest's text, as extension `org.example.gpu`, naming `permissions`.
fn manifest_text(permissions: &str) -> String {
    std::fs::read_to_string(workspace().join("extensions/samples/rust/ext-hello/manifest.toml"))
        .unwrap()
        .replace("org.tetera.samples.hello", "org.example.gpu")
        .replace("[\"hello.greet\"]", "[\"gpu.add\", \"gpu.misuse\"]")
        .replace("lib/libext_hello.so", "lib/libext_fixture_gpu.so")
        .replace(
            "kind = \"rust\"",
            &format!("kind = \"rust\"\npermissions = {permissions}"),
        )
}

/// The fixture's manifest, as extension `org.example.gpu`, naming `permissions`.
fn manifest(permissions: &str) -> Manifest {
    Manifest::parse(&manifest_text(permissions)).unwrap()
}

/// The fixture, loaded with `permissions`, lent `gpu`.
fn fixture(permissions: &str, gpu: Lent) -> Loaded {
    load_library(
        &library("ext-fixture-gpu"),
        &manifest(permissions),
        gpu,
        None,
    )
    .unwrap()
}

/// A float image of `width` × `height`, one channel.
fn floats(width: u32, height: u32) -> Data {
    Data::F32 {
        width,
        height,
        channels: 1,
        samples: (0..width * height).map(|i| i as f32).collect(),
    }
}

/// Runs `node` of `loaded` once, with `params`, on a 4 × 2 float image.
fn run(loaded: &Loaded, node: &str, params: &str) -> Result<Vec<Data>, String> {
    loaded.prepare(node, params)?.run(&[floats(4, 2)])
}

#[test]
fn without_the_permission_each_gpu_call_is_refused() {
    let loaded = fixture("[\"instrument\"]", Err("never asked".into()));
    let err = run(&loaded, "gpu.add", r#"{"value": 1}"#).unwrap_err();
    assert!(
        err.contains(
            "gpu_module: the GPU needs the `gpu` permission, which org.example.gpu's manifest \
             doesn't name"
        ),
        "{err}"
    );
    let err = run(&loaded, "gpu.misuse", r#"{"what": "big", "bytes": 16}"#).unwrap_err();
    assert!(
        err.contains("gpu_alloc: the GPU needs the `gpu` permission"),
        "{err}"
    );
}

#[test]
fn without_a_gpu_each_gpu_call_is_refused_saying_why() {
    let loaded = fixture(
        "[\"gpu\"]",
        Err("no CUDA driver: libcuda.so.1 doesn't load".into()),
    );
    let err = run(&loaded, "gpu.add", r#"{"value": 1}"#).unwrap_err();
    assert!(
        err.contains(
            "gpu_module: the server lends no GPU: no CUDA driver: libcuda.so.1 doesn't load"
        ),
        "{err}"
    );
    assert!(
        err.ends_with("`gpu_module` refused, saying why in the call's failure"),
        "the SDK's error after the host's: {err}"
    );
}

#[test]
fn a_start_lends_what_its_server_lends_to_the_extensions_it_loads() {
    let scratch = Scratch::new();
    let root = scratch.0.join("extensions");
    let mut writer = Writer::new();
    writer
        .file("manifest.toml", manifest_text("[\"gpu\"]").as_bytes())
        .unwrap()
        .file(
            "lib/libext_fixture_gpu.so",
            &std::fs::read(library("ext-fixture-gpu")).unwrap(),
        )
        .unwrap();
    let extensions = Extensions::open(&root).unwrap();
    extensions
        .install(Cursor::new(writer.finish().unwrap()))
        .unwrap();
    drop(extensions);

    let mut extensions = Extensions::open(&root).unwrap();
    extensions.lend_gpu(Err("a test's server lends none".into()));
    let loaded = extensions.load();
    assert_eq!(loaded.len(), 1, "{:?}", extensions.plan());
    let err = run(&loaded[0], "gpu.add", r#"{"value": 1}"#).unwrap_err();
    assert!(
        err.contains("gpu_module: the server lends no GPU: a test's server lends none"),
        "what the start was lent, not its default: {err}"
    );
}

/// A call whose GPU is `access`.
fn call(access: Option<Access>) -> Call<'static> {
    let mut call = Call::to("org.example.c");
    call.gpu = access.map(Arc::new);
    call
}

#[test]
fn outside_a_nodes_prepare_and_run_or_a_workflows_run_the_gpu_isnt_lent() {
    let mut call = call(None);
    let mut address = 0;
    // SAFETY: the host's own table, with a call it keeps for the call.
    let status = unsafe { (HOST.gpu_alloc)(call.ctx(), 16, &raw mut address) };
    assert_eq!(status, Status::FAILED);
    assert_eq!(
        call.why(),
        "gpu_alloc: the GPU is lent to a node's `prepare` and `run`, and a workflow's run, alone"
    );
}

#[test]
fn each_gpu_function_refuses_without_the_permission_or_a_gpu() {
    for (permitted, why) in [
        (
            false,
            "the GPU needs the `gpu` permission, which org.example.c's manifest doesn't name",
        ),
        (true, "the server lends no GPU: none here"),
    ] {
        let mut call = call(Some(Access::new(
            "org.example.c",
            permitted,
            Err("none here".into()),
        )));
        let ctx = call.ctx();
        let (mut handle, mut params, mut byte) = (0_u64, 0_usize, 0_u8);
        let launch = Launch {
            grid: [1; 3],
            block: [1; 3],
            shared: 0,
            reserved: 0,
        };
        let name = Str {
            ptr: b"add".as_ptr(),
            len: 3,
        };
        // SAFETY: the host's own table, with a call it keeps for the calls, and each place
        // and each byte lent for its call.
        let statuses = unsafe {
            [
                (HOST.gpu_alloc)(ctx, 16, &raw mut handle),
                (HOST.gpu_free)(ctx, 1),
                (HOST.gpu_upload)(ctx, 1, 0, &raw const byte, 1),
                (HOST.gpu_download)(ctx, 1, 0, &raw mut byte, 1),
                (HOST.gpu_module)(ctx, &raw const byte, 1, &raw mut handle),
                (HOST.gpu_kernel)(ctx, 1, name, &raw mut handle, &raw mut params),
                (HOST.gpu_launch)(ctx, 1, &raw const launch, std::ptr::null(), 0),
            ]
        };
        assert_eq!(statuses, [Status::FAILED; 7]);
        let functions = [
            "gpu_alloc",
            "gpu_free",
            "gpu_upload",
            "gpu_download",
            "gpu_module",
            "gpu_kernel",
            "gpu_launch",
        ];
        assert_eq!(call.failures, functions.map(|f| format!("{f}: {why}")));
        assert_eq!((handle, params), (0, 0), "nothing written");
    }
}

#[test]
fn a_panic_in_a_gpu_function_is_the_calls_failure() {
    let mut call = call(Some(Access::new("org.example.c", true, Err("none".into()))));
    call.panic_in = Some("gpu_free");
    // SAFETY: as above.
    let status = unsafe { (HOST.gpu_free)(call.ctx(), 1) };
    assert_eq!(status, Status::FAILED);
    assert!(
        call.why().starts_with("the host's `gpu_free` panicked"),
        "{}",
        call.why()
    );
}

#[cfg(feature = "cuda")]
mod on_the_gpu {
    use super::*;
    use crate::HostGpu;
    use crate::gpu::{MAX_KERNELS, MAX_MODULES};
    use tetera_compute::budget::VramBudgets;
    use tetera_ext_sdk::abi::Arg;

    /// The fixture's kernel.
    const PTX: &str = include_str!("../../../../extensions/fixtures/ext-fixture-gpu/src/add.ptx");

    /// The host's GPU, the extensions' budget `limit` bytes; or the test skipped.
    macro_rules! gpu_or_skip {
        ($limit:expr) => {{
            let backend = tetera_compute::cuda_or_skip!();
            let budgets = VramBudgets::new(1 << 30);
            HostGpu::new(backend, budgets.reserve("extensions", $limit).unwrap())
        }};
    }

    /// One MiB.
    const MIB: u64 = 1 << 20;

    #[test]
    fn the_fixtures_kernel_runs_and_its_result_is_read_back() {
        let gpu = gpu_or_skip!(MIB);
        let loaded = fixture("[\"gpu\"]", Ok(gpu.clone()));
        let mut step = loaded.prepare("gpu.add", r#"{"value": 0.5}"#).unwrap();
        for _ in 0..2 {
            // Its kernel found on the first run, its handle kept for the second.
            let out = step.run(&[floats(3, 2)]).unwrap();
            let [
                Data::F32 {
                    width,
                    height,
                    channels,
                    samples,
                },
            ] = &out[..]
            else {
                panic!("one float image out: {out:?}");
            };
            assert_eq!((*width, *height, *channels), (3, 2, 1));
            assert_eq!(samples, &[0.5, 1.5, 2.5, 3.5, 4.5, 5.5]);
        }
        let big = (0..100_000).map(|i| (i % 1000) as f32).collect::<Vec<_>>();
        let image = Data::F32 {
            width: 1000,
            height: 100,
            channels: 1,
            samples: big.clone(),
        };
        let out = step.run(&[image]).unwrap();
        let Data::F32 { samples, .. } = &out[0] else {
            panic!()
        };
        assert!(
            samples.iter().zip(&big).all(|(o, i)| *o == i + 0.5),
            "every block's"
        );
        assert_eq!(gpu.budget().used(), 0, "each buffer freed as its run ended");
    }

    #[test]
    fn without_the_permission_a_lent_gpu_is_refused_still() {
        let gpu = gpu_or_skip!(MIB);
        let loaded = fixture("[]", Ok(gpu.clone()));
        let err = run(&loaded, "gpu.add", r#"{"value": 1}"#).unwrap_err();
        assert!(
            err.contains("gpu_module: the GPU needs the `gpu` permission"),
            "{err}"
        );
        let err = run(&loaded, "gpu.misuse", r#"{"what": "leak", "bytes": 16}"#).unwrap_err();
        assert!(
            err.contains("gpu_alloc: the GPU needs the `gpu` permission"),
            "{err}"
        );
        assert_eq!(gpu.budget().used(), 0);
    }

    #[test]
    fn a_step_runs_from_another_thread() {
        let gpu = gpu_or_skip!(MIB);
        let loaded = fixture("[\"gpu\"]", Ok(gpu));
        let mut step = loaded.prepare("gpu.add", r#"{"value": 2}"#).unwrap();
        step.run(&[floats(2, 1)]).unwrap();
        let out = std::thread::spawn(move || step.run(&[floats(2, 1)]))
            .join()
            .unwrap()
            .unwrap();
        let Data::F32 { samples, .. } = &out[0] else {
            panic!()
        };
        assert_eq!(
            samples,
            &[2.0, 3.0],
            "the context made current on the new thread"
        );
    }

    #[test]
    fn a_buffer_past_the_budget_is_refused() {
        let gpu = gpu_or_skip!(MIB);
        let loaded = fixture("[\"gpu\"]", Ok(gpu.clone()));
        let within = format!(r#"{{"what": "big", "bytes": {MIB}}}"#);
        run(&loaded, "gpu.misuse", &within).unwrap();
        let past = format!(r#"{{"what": "big", "bytes": {}}}"#, MIB + 1);
        let err = run(&loaded, "gpu.misuse", &past).unwrap_err();
        assert!(
            err.contains("gpu_alloc: extensions's VRAM budget of 1 MiB has 1 MiB left"),
            "{err}"
        );
        assert_eq!(gpu.budget().used(), 0);
    }

    #[test]
    fn a_buffer_left_is_freed_at_the_calls_end() {
        let gpu = gpu_or_skip!(MIB);
        let loaded = fixture("[\"gpu\"]", Ok(gpu.clone()));
        run(&loaded, "gpu.misuse", r#"{"what": "leak", "bytes": 4096}"#).unwrap();
        assert_eq!(
            gpu.budget().used(),
            0,
            "never freed by the extension, freed by the host"
        );
    }

    #[test]
    fn a_module_that_wont_load_and_a_kernel_not_in_it_are_refused() {
        let gpu = gpu_or_skip!(MIB);
        let loaded = fixture("[\"gpu\"]", Ok(gpu));
        let err = run(&loaded, "gpu.misuse", r#"{"what": "bad_module"}"#).unwrap_err();
        assert!(
            err.contains("gpu_module: a module's image of 22 bytes, shorter than its header says"),
            "{err}"
        );
        let err = run(&loaded, "gpu.misuse", r#"{"what": "no_kernel"}"#).unwrap_err();
        assert!(
            err.contains("gpu_kernel: no kernel `sub_f32` in the module"),
            "{err}"
        );
    }

    #[test]
    fn a_launch_with_the_wrong_arguments_is_refused() {
        let gpu = gpu_or_skip!(MIB);
        let loaded = fixture("[\"gpu\"]", Ok(gpu));
        let err = run(&loaded, "gpu.misuse", r#"{"what": "wrong_count"}"#).unwrap_err();
        assert!(
            err.contains("the kernel takes 3 arguments, and was given 2"),
            "the SDK's: {err}"
        );
        let err = run(&loaded, "gpu.misuse", r#"{"what": "wrong_size"}"#).unwrap_err();
        assert!(
            err.contains(
                "gpu_launch: kernel `add_f32`'s argument 1 is 8 bytes, and its parameter 4"
            ),
            "the host's: {err}"
        );
    }

    /// A call to extension `org.example.c`, lent `gpu`.
    fn lent(gpu: &HostGpu) -> Call<'static> {
        call(Some(Access::new("org.example.c", true, Ok(gpu.clone()))))
    }

    #[test]
    fn the_hosts_functions_check_what_an_extension_in_c_gives_them() {
        let gpu = gpu_or_skip!(MIB);
        let mut call = lent(&gpu);
        let ctx = call.ctx();
        let (mut address, mut module, mut kernel, mut params) = (0_u64, 0_u64, 0_u64, 0_usize);
        let last = |status: Status| -> String {
            // SAFETY: the call outlives the test, and is read between the host's calls alone.
            let call = unsafe { &mut *ctx.cast::<Call>() };
            assert_eq!(status, Status::FAILED, "{:?}", call.failures);
            call.failures.pop().unwrap()
        };
        let null = std::ptr::null_mut();
        // SAFETY: the host's own table, each pointer valid or null as the case says.
        unsafe {
            assert_eq!(
                last((HOST.gpu_alloc)(ctx, 0, &raw mut address)),
                "gpu_alloc: a buffer of no bytes"
            );
            assert_eq!(
                last((HOST.gpu_alloc)(ctx, 16, null)),
                "gpu_alloc: no place for its answer"
            );
            assert_eq!(
                gpu.budget().used(),
                16,
                "the buffer kept until the call ends"
            );
            assert_eq!((HOST.gpu_alloc)(ctx, 16, &raw mut address), Status::OK);
            assert_eq!(
                last((HOST.gpu_free)(ctx, 0x1234)),
                "gpu_free: no buffer at 0x1234 of this call's"
            );
            let bytes = [1_u8, 2, 3, 4];
            assert_eq!(
                last((HOST.gpu_upload)(ctx, address, 14, bytes.as_ptr(), 4)),
                "gpu_upload: 4 bytes from 14 are past a buffer of 16"
            );
            assert_eq!(
                last((HOST.gpu_upload)(ctx, address, 0, std::ptr::null(), 4)),
                "gpu_upload: 4 bytes at null"
            );
            assert_eq!(
                last((HOST.gpu_upload)(ctx, 0x1234, 0, bytes.as_ptr(), 4)),
                "gpu_upload: no buffer at 0x1234 of this call's"
            );
            assert_eq!(
                (HOST.gpu_upload)(ctx, address, 12, bytes.as_ptr(), 4),
                Status::OK
            );
            assert_eq!(
                (HOST.gpu_upload)(ctx, address, 0, std::ptr::null(), 0),
                Status::OK,
                "nothing, from nowhere"
            );
            let mut back = [0_u8; 4];
            assert_eq!(
                last((HOST.gpu_download)(ctx, address, 0, null.cast(), 4)),
                "gpu_download: 4 bytes at null"
            );
            assert_eq!(
                last((HOST.gpu_download)(ctx, address, 13, back.as_mut_ptr(), 4)),
                "gpu_download: 4 bytes from 13 are past a buffer of 16"
            );
            assert_eq!(
                last((HOST.gpu_download)(ctx, 0x1234, 0, back.as_mut_ptr(), 4)),
                "gpu_download: no buffer at 0x1234 of this call's"
            );
            assert_eq!(
                last((HOST.gpu_download)(ctx, 0x1234, 0, null.cast(), 0)),
                "gpu_download: no buffer at 0x1234 of this call's"
            );
            assert_eq!(
                (HOST.gpu_download)(ctx, address, 12, back.as_mut_ptr(), 4),
                Status::OK
            );
            assert_eq!(back, bytes, "read back from byte 12");

            assert_eq!(
                last((HOST.gpu_module)(ctx, PTX.as_ptr(), PTX.len(), null.cast())),
                "gpu_module: no place for its answer"
            );
            assert_eq!(
                last((HOST.gpu_module)(ctx, std::ptr::null(), 8, &raw mut module)),
                "gpu_module: 8 bytes at null"
            );
            assert_eq!(
                (HOST.gpu_module)(ctx, PTX.as_ptr(), PTX.len(), &raw mut module),
                Status::OK
            );
            let first = module;
            assert_eq!(
                (HOST.gpu_module)(ctx, PTX.as_ptr(), PTX.len(), &raw mut module),
                Status::OK
            );
            assert_eq!(module, first, "the same bytes, the same module");

            let name = Str::of("add_f32");
            assert_eq!(
                last((HOST.gpu_kernel)(
                    ctx,
                    module,
                    name,
                    null.cast(),
                    &raw mut params
                )),
                "gpu_kernel: no place for its answer"
            );
            assert_eq!(
                last((HOST.gpu_kernel)(
                    ctx,
                    module,
                    name,
                    &raw mut kernel,
                    null.cast()
                )),
                "gpu_kernel: no place for its answer"
            );
            for wrong in [0, 2, u64::MAX] {
                assert_eq!(
                    last((HOST.gpu_kernel)(
                        ctx,
                        wrong,
                        name,
                        &raw mut kernel,
                        &raw mut params
                    )),
                    format!("gpu_kernel: no module {wrong} of this extension's")
                );
            }
            let latin1 = [0xE9_u8];
            let bad = Str {
                ptr: latin1.as_ptr(),
                len: 1,
            };
            assert_eq!(
                last((HOST.gpu_kernel)(
                    ctx,
                    module,
                    bad,
                    &raw mut kernel,
                    &raw mut params
                )),
                "gpu_kernel: a kernel's name that isn't UTF-8"
            );
            assert_eq!(
                (HOST.gpu_kernel)(ctx, module, name, &raw mut kernel, &raw mut params),
                Status::OK
            );
            assert_eq!(params, 3);
            let found = kernel;
            assert_eq!(
                (HOST.gpu_kernel)(ctx, module, name, &raw mut kernel, &raw mut params),
                Status::OK
            );
            assert_eq!(kernel, found, "the same name, the same kernel");

            let n = 4_u32;
            let value = 1.5_f32;
            let args = [
                Arg {
                    value: (&raw const address).cast(),
                    size: 8,
                },
                Arg {
                    value: (&raw const n).cast(),
                    size: 4,
                },
                Arg {
                    value: (&raw const value).cast(),
                    size: 4,
                },
            ];
            let launch = Launch {
                grid: [1, 1, 1],
                block: [32, 1, 1],
                shared: 0,
                reserved: 0,
            };
            let reserved = Launch {
                reserved: 1,
                ..launch
            };
            assert_eq!(
                last((HOST.gpu_launch)(
                    ctx,
                    kernel,
                    &raw const reserved,
                    args.as_ptr(),
                    3
                )),
                "gpu_launch: a launch's reserved field isn't zero"
            );
            assert_eq!(
                last((HOST.gpu_launch)(
                    ctx,
                    kernel,
                    std::ptr::null(),
                    args.as_ptr(),
                    3
                )),
                "gpu_launch: no launch"
            );
            assert_eq!(
                last((HOST.gpu_launch)(
                    ctx,
                    kernel,
                    &raw const launch,
                    std::ptr::null(),
                    3
                )),
                "gpu_launch: 3 arguments at null"
            );
            let nowhere = [
                Arg {
                    value: std::ptr::null(),
                    size: 8,
                },
                args[1],
                args[2],
            ];
            assert_eq!(
                last((HOST.gpu_launch)(
                    ctx,
                    kernel,
                    &raw const launch,
                    nowhere.as_ptr(),
                    3
                )),
                "gpu_launch: argument 0: 8 bytes at null"
            );
            assert_eq!(
                last((HOST.gpu_launch)(
                    ctx,
                    kernel,
                    &raw const launch,
                    args.as_ptr(),
                    2
                )),
                "gpu_launch: kernel `add_f32` takes 3 arguments, and was given 2"
            );
            assert_eq!(
                last((HOST.gpu_launch)(
                    ctx,
                    kernel,
                    &raw const launch,
                    std::ptr::null(),
                    0
                )),
                "gpu_launch: kernel `add_f32` takes 3 arguments, and was given 0"
            );
            for wrong in [0, 2, u64::MAX] {
                assert_eq!(
                    last((HOST.gpu_launch)(
                        ctx,
                        wrong,
                        &raw const launch,
                        args.as_ptr(),
                        3
                    )),
                    format!("gpu_launch: no kernel {wrong} of this extension's")
                );
            }
            let empty = Launch {
                grid: [0, 1, 1],
                ..launch
            };
            assert!(
                last((HOST.gpu_launch)(
                    ctx,
                    kernel,
                    &raw const empty,
                    args.as_ptr(),
                    3
                ))
                .starts_with("gpu_launch: CUDA refused the launch of `add_f32`")
            );
            assert_eq!(
                (HOST.gpu_launch)(ctx, kernel, &raw const launch, args.as_ptr(), 3),
                Status::OK
            );
            let mut floats = [0_f32; 4];
            assert_eq!(
                (HOST.gpu_download)(ctx, address, 0, floats.as_mut_ptr().cast(), 16),
                Status::OK
            );
            assert_eq!(floats[..3], [1.5; 3], "the zeroed bytes plus 1.5");
            assert_eq!(
                floats[3].to_ne_bytes(),
                (f32::from_ne_bytes(bytes) + 1.5).to_ne_bytes()
            );

            assert_eq!((HOST.gpu_free)(ctx, address), Status::OK);
            assert_eq!(
                last((HOST.gpu_free)(ctx, address)),
                format!("gpu_free: no buffer at {address:#x} of this call's"),
                "freed once"
            );
        }
        assert_eq!(
            gpu.budget().used(),
            16,
            "the buffer whose address was lost, until the call ends"
        );
        drop(call);
        assert_eq!(gpu.budget().used(), 0);
    }

    #[test]
    fn an_extension_loads_so_many_modules_and_kernels() {
        let gpu = gpu_or_skip!(MIB);
        let mut call = lent(&gpu);
        let ctx = call.ctx();
        let (mut module, mut kernel, mut params) = (0_u64, 0_u64, 0_usize);
        let header = ".version 7.5\n.target sm_75\n.address_size 64\n";
        // SAFETY: the host's own table, each pointer valid.
        let load = |image: &str, module: &mut u64| unsafe {
            (HOST.gpu_module)(ctx, image.as_ptr(), image.len(), module)
        };
        for i in 0..MAX_MODULES {
            let image = format!("{header}// module {i}\n.visible .entry k() {{ ret; }}\n");
            assert_eq!(load(&image, &mut module), Status::OK, "module {i}");
            assert_eq!(module, i as u64 + 1);
        }
        let image = format!("{header}// one more\n.visible .entry k() {{ ret; }}\n");
        assert_eq!(load(&image, &mut module), Status::FAILED);
        assert_eq!(
            call.failures.pop().unwrap(),
            format!("gpu_module: an extension loads at most {MAX_MODULES} modules")
        );

        let mut call = lent(&gpu);
        let ctx = call.ctx();
        let many: String = (0..=MAX_KERNELS)
            .map(|i| format!(".visible .entry k{i}() {{ ret; }}\n"))
            .collect();
        assert_eq!(
            load_in(ctx, &format!("{header}{many}"), &mut module),
            Status::OK
        );
        for i in 0..MAX_KERNELS {
            let name = format!("k{i}");
            // SAFETY: as above.
            let status = unsafe {
                (HOST.gpu_kernel)(
                    ctx,
                    module,
                    Str::of(&name),
                    &raw mut kernel,
                    &raw mut params,
                )
            };
            assert_eq!(
                (status, kernel, params),
                (Status::OK, i as u64 + 1, 0),
                "kernel {i}"
            );
        }
        let name = format!("k{MAX_KERNELS}");
        // SAFETY: as above.
        let status = unsafe {
            (HOST.gpu_kernel)(
                ctx,
                module,
                Str::of(&name),
                &raw mut kernel,
                &raw mut params,
            )
        };
        assert_eq!(status, Status::FAILED);
        assert_eq!(
            call.failures.pop().unwrap(),
            format!("gpu_kernel: an extension finds at most {MAX_KERNELS} kernels")
        );
    }

    /// Loads `image` as a module on the call `ctx` is.
    fn load_in(ctx: tetera_ext_sdk::abi::Ctx, image: &str, module: &mut u64) -> Status {
        // SAFETY: the host's own table; the image and the handle lent for the call.
        unsafe { (HOST.gpu_module)(ctx, image.as_ptr(), image.len(), module) }
    }
}
