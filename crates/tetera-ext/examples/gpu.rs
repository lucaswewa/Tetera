//! The GPU through the host's table (P2.03b, ADR-0027): `ext-fixture-gpu`, an extension that
//! links no CUDA, installed with the `gpu` permission in a scratch data root and loaded at a
//! start, lent the host's GPU under a budget of 1 MiB. Its own kernel, PTX written by hand,
//! adds 0.5 to each sample of an image on the GPU, and the result is read back; a buffer past
//! the budget is refused; and the same library, installed without the permission, is refused
//! its GPU call.
//!
//! Run it with `cargo run --release -p tetera-ext --features cuda --example gpu`. Without the
//! feature, or without a GPU, it shows the refusals alone. `-- --smoke` runs it the same, as
//! it is brief. The library is built by cargo the first time, into `target/extensions/`.

use std::io::Cursor;
use std::path::Path;
use tetera_core::{Error, Result};
use tetera_ext::{Data, Extensions, Lent, Writer};

#[allow(
    dead_code,
    reason = "the example takes what it needs of the tests' library builder"
)]
#[path = "../src/tests/libraries.rs"]
mod libraries;

/// The extensions' budget, bytes.
const BUDGET: u64 = 1 << 20;

/// The fixture's package, as extension `id`, naming `permissions`.
fn package(id: &str, permissions: &str) -> Result<Vec<u8>> {
    let failed = |e: std::io::Error| Error::internal(e.to_string());
    let library = "lib/libext_fixture_gpu.so";
    let manifest = format!(
        r#"id = "{id}"
name = "GPU fixture"
publisher = "Tetera"
version = "0.1.0"
license = "MIT"
description = "Runs its own kernel on the host's GPU."
extension-api = "^1"
kind = "rust"
permissions = {permissions}

[provides]
nodes = ["gpu.add", "gpu.misuse"]

[rust]
library = "{library}"
"#
    );
    let bytes = std::fs::read(libraries::library("ext-fixture-gpu")).map_err(failed)?;
    let mut writer = Writer::new();
    writer
        .file("manifest.toml", manifest.as_bytes())?
        .file(library, &bytes)?;
    writer.finish()
}

/// The host's GPU, the extensions' budget 1 MiB: or why none.
#[cfg(feature = "cuda")]
fn host_gpu() -> Lent {
    let backend = tetera_compute::CudaBackend::new(0).map_err(|e| e.message().to_owned())?;
    let budgets = tetera_compute::budget::VramBudgets::new(BUDGET);
    let budget = budgets
        .reserve("extensions", BUDGET)
        .map_err(|e| e.message().to_owned())?;
    println!("the GPU: {}", backend.info().name);
    Ok(tetera_ext::HostGpu::new(backend, budget))
}

/// No GPU, in a build without CUDA.
#[cfg(not(feature = "cuda"))]
fn host_gpu() -> Lent {
    Err("this build has no `cuda` feature".into())
}

fn main() -> Result<()> {
    let _smoke = std::env::args().any(|a| a == "--smoke");
    let data = std::env::temp_dir().join(format!("tetera-gpu-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&data);
    let result = run(&data.join("extensions"));
    let _ = std::fs::remove_dir_all(&data);
    result
}

fn run(root: &Path) -> Result<()> {
    let extensions = Extensions::open(root)?;
    for (id, permissions) in [
        ("org.example.gpu", r#"["gpu"]"#),
        ("org.example.nogpu", "[]"),
    ] {
        let done = extensions.install(Cursor::new(package(id, permissions)?))?;
        println!(
            "installed {} {}, permissions {permissions}",
            done.id, done.version
        );
    }
    drop(extensions);

    let gpu = host_gpu();
    let lent = gpu.is_ok();
    if let Err(why) = &gpu {
        println!("no GPU lent: {why}");
    }
    let mut extensions = Extensions::open(root)?;
    extensions.lend_gpu(gpu);
    extensions.load();
    let loaded = |id: &str| {
        extensions
            .loaded()
            .iter()
            .find(|l| l.id == id)
            .ok_or_else(|| Error::internal(format!("{id} didn't load")))
    };
    let image = Data::F32 {
        width: 4,
        height: 2,
        channels: 1,
        samples: (0..8).map(|i| i as f32).collect(),
    };

    // Its own kernel, on its own buffers, through the host's table.
    let with = loaded("org.example.gpu")?;
    let mut add = with
        .prepare("gpu.add", r#"{"value": 0.5}"#)
        .map_err(Error::internal)?;
    match (add.run(std::slice::from_ref(&image)), lent) {
        (Ok(out), true) => {
            let Some(Data::F32 { samples, .. }) = out.first() else {
                return Err(Error::internal("gpu.add made no float image"));
            };
            println!("\n`gpu.add` of 0.5 on the GPU, [0, 1, …, 7]: {samples:?}");
            if samples.iter().zip(0..).any(|(s, i)| *s != i as f32 + 0.5) {
                return Err(Error::internal("gpu.add added other than 0.5"));
            }
        }
        (Err(why), false) => println!("\n`gpu.add`, refused: {why}"),
        (Ok(_), false) => return Err(Error::internal("gpu.add ran with no GPU lent")),
        (Err(why), true) => return Err(Error::internal(why)),
    }

    // A buffer past the budget.
    let past = format!(r#"{{"what": "big", "bytes": {}}}"#, 2 * BUDGET);
    let mut big = with.prepare("gpu.misuse", &past).map_err(Error::internal)?;
    match big.run(std::slice::from_ref(&image)) {
        Ok(_) => return Err(Error::internal("a buffer past the budget was given")),
        Err(why) => println!("a buffer of 2 MiB, refused: {why}"),
    }

    // The same library, without the permission.
    let without = loaded("org.example.nogpu")?;
    let mut add = without
        .prepare("gpu.add", r#"{"value": 0.5}"#)
        .map_err(Error::internal)?;
    match add.run(&[image]) {
        Ok(_) => return Err(Error::internal("an extension without `gpu` used the GPU")),
        Err(why) if why.contains("needs the `gpu` permission") => {
            println!("without the permission, refused: {why}");
        }
        Err(why) => {
            return Err(Error::internal(format!(
                "refused, but not for the permission: {why}"
            )));
        }
    }
    Ok(())
}
