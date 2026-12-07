//! Compiles `kernels/depth.cu` to a fat binary with `nvcc`, as `tetera-compute` compiles its
//! own (ADR-0010), and writes `kernels.rs` into `OUT_DIR`: the fat binary's bytes, or `None`
//! without `nvcc`, when `depth.map` runs on the CPU alone. The extension links no CUDA: the
//! host loads the bytes through its table (ADR-0027). The kernels are compiled without fused
//! multiply-adds, so that their arithmetic is the CPU's, rounding and all.

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Machine code for every major architecture the toolkit supports, and PTX for newer GPUs.
const ARCH: &str = "all-major";

fn main() {
    println!("cargo:rerun-if-changed=kernels/depth.cu");
    println!("cargo:rerun-if-env-changed=NVCC");
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    let fatbin = out.join("depth.fatbin");
    let made = nvcc().is_some_and(|nvcc| compile(&nvcc, Path::new("kernels/depth.cu"), &fatbin));
    let generated = if made {
        format!(
            "/// `kernels/depth.cu`'s fat binary.\npub const DEPTH: Option<&[u8]> = Some(include_bytes!({:?}));\n",
            fatbin.display().to_string()
        )
    } else {
        "/// No fat binary: `nvcc` wasn't found.\npub const DEPTH: Option<&[u8]> = None;\n"
            .to_owned()
    };
    std::fs::write(out.join("kernels.rs"), generated).expect("OUT_DIR is writable");
}

/// `nvcc`: the one `NVCC` names, or on the path, or in CUDA's usual place. `NVCC=none` leaves
/// `depth.map` on the CPU.
fn nvcc() -> Option<PathBuf> {
    let candidates = match env::var_os("NVCC") {
        Some(named) => vec![PathBuf::from(named)],
        None => vec![
            PathBuf::from("nvcc"),
            PathBuf::from("/usr/local/cuda/bin/nvcc"),
        ],
    };
    candidates.into_iter().find(|nvcc| {
        Command::new(nvcc)
            .arg("--version")
            .output()
            .is_ok_and(|o| o.status.success())
    })
}

/// Compiles `source` to `fatbin`. A kernel `nvcc` refuses fails the build, with its errors.
fn compile(nvcc: &Path, source: &Path, fatbin: &Path) -> bool {
    let output = Command::new(nvcc)
        .args([
            "--fatbin",
            &format!("-arch={ARCH}"),
            "-O3",
            "-fmad=false",
            "-o",
        ])
        .arg(fatbin)
        .arg(source)
        .output()
        .expect("nvcc runs");
    if !output.status.success() {
        panic!(
            "nvcc couldn't compile {}:\n{}{}",
            source.display(),
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        );
    }
    true
}
