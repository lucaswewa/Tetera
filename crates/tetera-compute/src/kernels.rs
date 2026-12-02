//! Loading kernels (ADR-0010): each `.cu` file in `kernels/` is one module, embedded at build
//! time as a fat binary when `nvcc` compiled it, and always as CUDA C source, which NVRTC
//! compiles at run time when there is no fat binary. A backend loads each module once, on
//! first use.
//!
//! A module may also be loaded from an image given at run time, an extension's (P2.03b): a
//! fat binary, a cubin or PTX text. Its kernels are found by name, each with its parameters'
//! sizes, so that a launch's arguments can be counted against them.

use crate::cuda::{CudaBackend, library_loads};
use cudarc::driver::sys;
use cudarc::driver::{CudaFunction, CudaModule};
use cudarc::nvrtc::Ptx;
use std::fmt;
use std::sync::Arc;
use tetera_core::{Error, Result};

mod generated {
    include!(concat!(env!("OUT_DIR"), "/kernels.rs"));
}

/// One kernel file, as the build embedded it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KernelSource {
    /// The file's name, without `.cu`.
    pub name: &'static str,
    /// Its CUDA C source, which NVRTC compiles without the host's headers: a kernel includes
    /// none, and defines itself what it would take from one, such as math.h's `INFINITY`.
    pub source: &'static str,
    /// Its fat binary, when `nvcc` compiled it at build time: machine code for each major
    /// architecture, and PTX for newer ones.
    pub fatbin: Option<&'static [u8]>,
}

/// `kernels/scale.cu`: scale and offset 16-bit samples to floats.
pub const SCALE: KernelSource = KernelSource {
    name: "scale",
    source: generated::SCALE_SOURCE,
    fatbin: generated::SCALE_FATBIN,
};

/// `kernels/bayer.cu`: the Bayer split, the superpixel and binning.
pub const BAYER: KernelSource = KernelSource {
    name: "bayer",
    source: generated::BAYER_SOURCE,
    fatbin: generated::BAYER_FATBIN,
};

/// `kernels/resize.cu`: resizing by weight tables.
pub const RESIZE: KernelSource = KernelSource {
    name: "resize",
    source: generated::RESIZE_SOURCE,
    fatbin: generated::RESIZE_FATBIN,
};

/// `kernels/display.cu`: the display transform, by lookup tables.
pub const DISPLAY: KernelSource = KernelSource {
    name: "display",
    source: generated::DISPLAY_SOURCE,
    fatbin: generated::DISPLAY_FATBIN,
};

/// `kernels/deconvolve.cu`: Richardson–Lucy's element-wise steps.
pub const DECONVOLVE: KernelSource = KernelSource {
    name: "deconvolve",
    source: generated::DECONVOLVE_SOURCE,
    fatbin: generated::DECONVOLVE_FATBIN,
};

/// `kernels/denoise.cu`: temporal averaging and the bilateral filter.
pub const DENOISE: KernelSource = KernelSource {
    name: "denoise",
    source: generated::DENOISE_SOURCE,
    fatbin: generated::DENOISE_FATBIN,
};

/// `kernels/fused.cu`: the fused ISP, one pass from a raw frame to a preview.
pub const FUSED: KernelSource = KernelSource {
    name: "fused",
    source: generated::FUSED_SOURCE,
    fatbin: generated::FUSED_FATBIN,
};

/// `kernels/isp.cu`: dark subtraction, the flat field, and colour.
pub const ISP: KernelSource = KernelSource {
    name: "isp",
    source: generated::ISP_SOURCE,
    fatbin: generated::ISP_FATBIN,
};

/// `kernels/field.cu`: the field the sensor sees, resampled, blurred and lit (P1.12a).
pub const FIELD: KernelSource = KernelSource {
    name: "field",
    source: generated::FIELD_SOURCE,
    fatbin: generated::FIELD_FATBIN,
};

/// `kernels/he.cu`: the H&E sample, its cells and its pixels (P1.11b).
pub const HE: KernelSource = KernelSource {
    name: "he",
    source: generated::HE_SOURCE,
    fatbin: generated::HE_FATBIN,
};

/// `kernels/sensor.cu`: the sensor's raw frame from the field (P1.12b).
pub const SENSOR: KernelSource = KernelSource {
    name: "sensor",
    source: generated::SENSOR_SOURCE,
    fatbin: generated::SENSOR_FATBIN,
};

/// `kernels/target.cu`: calibration targets, lit (P1.18a).
pub const TARGET: KernelSource = KernelSource {
    name: "target",
    source: generated::TARGET_SOURCE,
    fatbin: generated::TARGET_FATBIN,
};

/// `kernels/demosaic.cu`: bilinear and Malvar-He-Cutler demosaicking.
pub const DEMOSAIC: KernelSource = KernelSource {
    name: "demosaic",
    source: generated::DEMOSAIC_SOURCE,
    fatbin: generated::DEMOSAIC_FATBIN,
};

/// Where a loaded module's code came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// `nvcc`'s fat binary, made when the crate was built, or given at run time.
    FatBinary,
    /// NVRTC's PTX, compiled when the module was loaded.
    Nvrtc,
    /// A cubin, given at run time: machine code for one architecture.
    Cubin,
    /// PTX text, given at run time, which the driver compiles for the device.
    Ptx,
}

impl fmt::Display for Origin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::FatBinary => "nvcc's fat binary",
            Self::Nvrtc => "NVRTC's PTX",
            Self::Cubin => "a cubin",
            Self::Ptx => "PTX text",
        })
    }
}

/// A fat binary's first four bytes, little-endian.
const FATBIN_MAGIC: [u8; 4] = 0xBA55_ED50_u32.to_le_bytes();

/// An ELF file's first four bytes: a cubin is one.
const ELF_MAGIC: [u8; 4] = *b"\x7fELF";

/// The most parameters a kernel is read as having: CUDA allows 32,764 bytes of them, so as
/// many of a byte each.
const MAX_PARAMS: usize = 32_764;

/// The little-endian integer of `N` bytes at `at` in `bytes`, if it is in them.
fn read_le<const N: usize>(bytes: &[u8], at: usize) -> Option<u64> {
    let field: [u8; N] = bytes.get(at..at.checked_add(N)?)?.try_into().ok()?;
    Some(field.iter().rev().fold(0, |n, &b| n << 8 | u64::from(b)))
}

/// Whether `image`, a fat binary or a 64-bit cubin, holds all the bytes its header says it
/// has: the driver reads an image by its header alone, so a short one would be read past its
/// end.
fn whole(image: &[u8]) -> bool {
    let len = image.len() as u64;
    if image.starts_with(&FATBIN_MAGIC) {
        // The header: its magic, a version (2 bytes), its own size (2), the body's size (8).
        let (Some(header), Some(body)) = (read_le::<2>(image, 6), read_le::<8>(image, 8)) else {
            return false;
        };
        return header.checked_add(body).is_some_and(|end| end <= len);
    }
    // ELF64, its class at 4 being 2: its section headers' table at the offset at 0x28, of the
    // size at 0x3A times the count at 0x3C; its program headers' at 0x20, 0x36 and 0x38.
    let table = |offset, size, count| -> Option<u64> {
        read_le::<8>(image, offset)?
            .checked_add(read_le::<2>(image, size)?.checked_mul(read_le::<2>(image, count)?)?)
    };
    image.get(4) == Some(&2)
        && [table(0x28, 0x3A, 0x3C), table(0x20, 0x36, 0x38)]
            .iter()
            .all(|end| end.is_some_and(|end| end <= len))
}

/// A loaded module.
pub struct Module {
    module: Arc<CudaModule>,
    origin: Origin,
}

impl fmt::Debug for Module {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Module")
            .field("origin", &self.origin)
            .finish_non_exhaustive()
    }
}

impl Module {
    /// Loads `kernel` on `gpu`'s context: its fat binary, or its source through NVRTC.
    pub fn load(gpu: &CudaBackend, kernel: &KernelSource) -> Result<Self> {
        let (code, origin) = match kernel.fatbin {
            Some(bytes) => (Ptx::from_binary(bytes.to_vec()), Origin::FatBinary),
            None => {
                library_loads(&["libnvrtc.so.13", "libnvrtc.so"]).map_err(|why| {
                    Error::hardware(format!(
                        "the {} kernels have no fat binary, and NVRTC {why}",
                        kernel.name
                    ))
                })?;
                let ptx = cudarc::nvrtc::compile_ptx(kernel.source).map_err(|e| {
                    Error::internal(format!(
                        "NVRTC couldn't compile the {} kernels: {e:?}",
                        kernel.name
                    ))
                })?;
                (ptx, Origin::Nvrtc)
            }
        };
        let module = gpu.context().load_module(code).map_err(|e| {
            Error::hardware(format!(
                "CUDA wouldn't load the {} kernels: {e:?}",
                kernel.name
            ))
        })?;
        Ok(Self { module, origin })
    }

    /// Loads a module from `image`, given at run time (P2.03b): a fat binary, a cubin, or PTX
    /// text, which the driver compiles for the device. An image that is none of these, or is
    /// shorter than its header says, is refused before the driver reads it.
    pub fn from_image(gpu: &CudaBackend, image: &[u8]) -> Result<Self> {
        let (code, origin) = if image.starts_with(&FATBIN_MAGIC) || image.starts_with(&ELF_MAGIC) {
            if !whole(image) {
                return Err(Error::invalid_argument(format!(
                    "a module's image of {} bytes, shorter than its header says",
                    image.len()
                )));
            }
            let origin = if image.starts_with(&FATBIN_MAGIC) {
                Origin::FatBinary
            } else {
                Origin::Cubin
            };
            (Ptx::from_binary(image.to_vec()), origin)
        } else {
            // PTX text, perhaps ended as a C string is.
            let text = std::str::from_utf8(image)
                .ok()
                .map(|t| t.trim_end_matches('\0'))
                .filter(|t| !t.is_empty() && !t.contains('\0'))
                .ok_or_else(|| {
                    Error::invalid_argument(
                        "a module's image that is neither a fat binary, a cubin nor PTX text",
                    )
                })?;
            (Ptx::from_src(text), Origin::Ptx)
        };
        let module = gpu.context().load_module(code).map_err(|e| {
            Error::invalid_argument(format!("CUDA wouldn't load the module, {origin}: {e:?}"))
        })?;
        Ok(Self { module, origin })
    }

    /// Where its code came from.
    pub fn origin(&self) -> Origin {
        self.origin
    }

    /// The kernel called `name` in it, with its parameters' sizes (P2.03b).
    pub fn kernel(&self, name: &str) -> Result<Kernel> {
        let function = self.function(name)?;
        let mut params = Vec::new();
        while params.len() < MAX_PARAMS {
            let (mut offset, mut size) = (0, 0);
            // SAFETY: the function is its module's, held here, and its context is current, as
            // finding it made it; the offset and the size are written, nothing else.
            let found = unsafe {
                sys::cuFuncGetParamInfo(
                    function.cu_function(),
                    params.len(),
                    &mut offset,
                    &mut size,
                )
            };
            match found {
                sys::CUresult::CUDA_SUCCESS => params.push(size),
                // Past its last parameter.
                sys::CUresult::CUDA_ERROR_INVALID_VALUE => break,
                other => {
                    return Err(Error::hardware(format!(
                        "kernel `{name}`'s parameters can't be read: {other:?}"
                    )));
                }
            }
        }
        Ok(Kernel {
            name: name.to_owned(),
            function,
            params,
        })
    }

    /// The kernel called `name` in it.
    pub fn function(&self, name: &str) -> Result<CudaFunction> {
        self.module
            .load_function(name)
            .map_err(|e| Error::internal(format!("no kernel `{name}` in the module: {e:?}")))
    }
}

/// A kernel, found by name in a module, with its parameters' sizes, in bytes (P2.03b).
#[derive(Debug, Clone)]
pub struct Kernel {
    name: String,
    function: CudaFunction,
    params: Vec<usize>,
}

impl Kernel {
    /// Its name.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Its parameters' sizes, in bytes, in order.
    pub fn params(&self) -> &[usize] {
        &self.params
    }

    /// The `cudarc` function, for a launch.
    pub(crate) fn function(&self) -> &CudaFunction {
        &self.function
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kernels_are_embedded_with_their_source() {
        assert_eq!(SCALE.name, "scale");
        assert!(
            SCALE
                .source
                .contains("__global__ void scale_offset_u16_f32")
        );
        if let Some(fatbin) = SCALE.fatbin {
            assert_eq!(fatbin[..4], FATBIN_MAGIC, "a fat binary");
        }
        assert_eq!(Origin::FatBinary.to_string(), "nvcc's fat binary");
        assert_eq!(Origin::Nvrtc.to_string(), "NVRTC's PTX");
    }

    #[test]
    fn a_module_loads_and_names_its_kernels() {
        let gpu = crate::cuda_or_skip!();
        let module = Module::load(&gpu, &SCALE).unwrap();
        let expected = if SCALE.fatbin.is_some() {
            Origin::FatBinary
        } else {
            Origin::Nvrtc
        };
        assert_eq!(module.origin(), expected);
        assert!(module.function("scale_offset_u16_f32").is_ok());
        let err = module.function("no_such_kernel").unwrap_err();
        assert!(
            err.to_string().contains("no kernel `no_such_kernel`"),
            "{err}"
        );
        assert!(format!("{module:?}").contains("origin"));
    }

    #[test]
    fn without_a_fat_binary_the_source_is_compiled_with_nvrtc() {
        let gpu = crate::cuda_or_skip!();
        let from_source = KernelSource {
            fatbin: None,
            ..SCALE
        };
        let module = Module::load(&gpu, &from_source).unwrap();
        assert_eq!(module.origin(), Origin::Nvrtc);
        assert!(module.function("scale_offset_u16_f32").is_ok());
    }

    /// Every kernel file, as the build embedded it.
    const ALL: [KernelSource; 13] = [
        SCALE, BAYER, RESIZE, DISPLAY, DECONVOLVE, DENOISE, FUSED, ISP, FIELD, HE, SENSOR, TARGET,
        DEMOSAIC,
    ];

    /// The kernels `source` defines, by name: each `__global__ void name(`.
    fn entry_points(source: &str) -> Vec<&str> {
        source
            .split("__global__ void ")
            .skip(1)
            .filter_map(|rest| rest.split('(').next())
            .map(str::trim)
            .collect()
    }

    #[test]
    fn every_kernel_file_is_listed_with_its_kernels() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("kernels");
        let mut files: Vec<String> = std::fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "cu"))
            .map(|path| path.file_stem().unwrap().to_string_lossy().into_owned())
            .collect();
        files.sort();
        let mut listed: Vec<&str> = ALL.iter().map(|kernel| kernel.name).collect();
        listed.sort_unstable();
        assert_eq!(listed, files, "each kernels/*.cu is in ALL, once");
        for kernel in ALL {
            assert!(!entry_points(kernel.source).is_empty(), "{}", kernel.name);
        }
        assert_eq!(
            entry_points("extern \"C\" __global__ void a(int n) {}\n__global__ void b (float* x)"),
            ["a", "b"]
        );
    }

    /// NVRTC compiles without the host's headers, so a kernel that leans on one (math.h's
    /// `INFINITY`, say) builds under `nvcc` but not here: each is compiled from its source, and
    /// each of its kernels found by name.
    #[test]
    fn without_fat_binaries_every_kernel_compiles_with_nvrtc() {
        let gpu = crate::cuda_or_skip!();
        let mut failures = Vec::new();
        for kernel in ALL {
            let from_source = KernelSource {
                fatbin: None,
                ..kernel
            };
            let module = match Module::load(&gpu, &from_source) {
                Ok(module) => module,
                Err(e) => {
                    failures.push(format!("{}: {e}", kernel.name));
                    continue;
                }
            };
            assert_eq!(module.origin(), Origin::Nvrtc, "{}", kernel.name);
            for name in entry_points(kernel.source) {
                if let Err(e) = module.function(name) {
                    failures.push(format!("{}: {e}", kernel.name));
                }
            }
        }
        assert!(failures.is_empty(), "{}", failures.join("\n"));
    }

    #[test]
    fn a_kernel_that_doesnt_compile_or_load_is_an_error() {
        let gpu = crate::cuda_or_skip!();
        let broken = KernelSource {
            name: "broken",
            source: "this isn't CUDA",
            fatbin: None,
        };
        let err = Module::load(&gpu, &broken).unwrap_err();
        assert!(
            err.to_string()
                .contains("couldn't compile the broken kernels"),
            "{err}"
        );
        let garbled = KernelSource {
            name: "garbled",
            source: "",
            // Not a module; NUL-terminated, since the driver reads anything else as PTX text.
            fatbin: Some(b"not a module\0"),
        };
        let err = Module::load(&gpu, &garbled).unwrap_err();
        assert_eq!(err.kind(), tetera_core::ErrorKind::Hardware);
        assert!(
            err.to_string()
                .contains("CUDA wouldn't load the garbled kernels"),
            "{err}"
        );
    }

    /// A 64-bit ELF header of `len` bytes in all, its section and program headers' tables
    /// at the offsets given, each of 2 entries of 64 bytes.
    fn elf(len: usize, sections: u64, programs: u64) -> Vec<u8> {
        let mut image = vec![0; len];
        image[..4].copy_from_slice(&ELF_MAGIC);
        image[4] = 2;
        image[0x20..0x28].copy_from_slice(&programs.to_le_bytes());
        image[0x28..0x30].copy_from_slice(&sections.to_le_bytes());
        for at in [0x36, 0x3A] {
            image[at..at + 2].copy_from_slice(&64_u16.to_le_bytes());
            image[at + 2..at + 4].copy_from_slice(&2_u16.to_le_bytes());
        }
        image
    }

    #[test]
    fn an_image_must_hold_what_its_header_says() {
        let mut fatbin = FATBIN_MAGIC.to_vec();
        fatbin.extend([1, 0, 16, 0]);
        fatbin.extend(8_u64.to_le_bytes());
        fatbin.extend([0; 8]);
        assert!(whole(&fatbin), "a header of 16 and a body of 8");
        assert!(!whole(&fatbin[..23]), "a byte short");
        assert!(!whole(&fatbin[..12]), "its header cut");
        fatbin[8..16].copy_from_slice(&u64::MAX.to_le_bytes());
        assert!(!whole(&fatbin), "a body past any end");
        if let Some(built) = SCALE.fatbin {
            assert!(whole(built));
            assert!(!whole(&built[..built.len() - 1]));
        }

        assert!(whole(&elf(512, 64, 256)), "both tables end at 192 and 384");
        assert!(whole(&elf(384, 256, 64)), "the sections' at its end");
        assert!(!whole(&elf(383, 256, 64)), "the sections' past its end");
        assert!(!whole(&elf(383, 64, 256)), "the programs' past its end");
        assert!(!whole(&elf(512, u64::MAX, 64)), "an offset past any end");
        let mut elf32 = elf(512, 64, 256);
        elf32[4] = 1;
        assert!(!whole(&elf32), "a 32-bit ELF file isn't a cubin");
        assert!(!whole(&elf(512, 64, 256)[..0x3D]), "its header cut");
        assert!(!whole(b"not a module"));
        assert_eq!(Origin::Cubin.to_string(), "a cubin");
        assert_eq!(Origin::Ptx.to_string(), "PTX text");
    }

    #[test]
    fn a_module_loads_from_an_image_given_at_run_time() {
        let gpu = crate::cuda_or_skip!();
        let ptx = cudarc::nvrtc::compile_ptx(SCALE.source).unwrap().to_src();
        let module = Module::from_image(&gpu, ptx.as_bytes()).unwrap();
        assert_eq!(module.origin(), Origin::Ptx);
        let kernel = module.kernel("scale_offset_u16_f32").unwrap();
        assert_eq!(kernel.name(), "scale_offset_u16_f32");
        assert_eq!(
            kernel.params(),
            [8, 8, 4, 4, 4],
            "two pointers, two floats and a count"
        );
        let ended = format!("{ptx}\0");
        let module = Module::from_image(&gpu, ended.as_bytes()).unwrap();
        assert_eq!(module.origin(), Origin::Ptx, "PTX ended as a C string is");
        if let Some(fatbin) = SCALE.fatbin {
            let module = Module::from_image(&gpu, fatbin).unwrap();
            assert_eq!(module.origin(), Origin::FatBinary);
            assert!(module.kernel("scale_offset_u16_f32").is_ok());
        }
        let err = module.kernel("no_such_kernel").unwrap_err();
        assert!(
            err.to_string().contains("no kernel `no_such_kernel`"),
            "{err}"
        );
    }

    #[test]
    fn an_image_that_wont_load_is_refused() {
        let gpu = crate::cuda_or_skip!();
        let refused = |image: &[u8], why: &str| {
            let err = Module::from_image(&gpu, image).unwrap_err();
            assert_eq!(err.kind(), tetera_core::ErrorKind::InvalidArgument, "{err}");
            assert!(err.to_string().contains(why), "{why}: {err}");
        };
        let neither = "neither a fat binary, a cubin nor PTX text";
        refused(&[0xFF, 0xFE, 0x00], neither);
        refused(b"", neither);
        refused(b"\0\0", neither);
        refused(b".version 8.0\0.target sm_75", neither);
        refused(
            b".version 8.0\n.target sm_75\n this isn't PTX",
            "CUDA wouldn't load the module, PTX text",
        );
        refused(&elf(383, 256, 64), "shorter than its header says");
        if let Some(fatbin) = SCALE.fatbin {
            refused(&fatbin[..fatbin.len() / 2], "shorter than its header says");
        }
    }
}
