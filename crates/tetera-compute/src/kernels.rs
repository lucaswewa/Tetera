//! Loading kernels (ADR-0010): each `.cu` file in `kernels/` is one module, embedded at build
//! time as a fat binary when `nvcc` compiled it, and always as CUDA C source, which NVRTC
//! compiles at run time when there is no fat binary. A backend loads each module once, on
//! first use.

use crate::cuda::{CudaBackend, library_loads};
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
    /// `nvcc`'s fat binary, made when the crate was built.
    FatBinary,
    /// NVRTC's PTX, compiled when the module was loaded.
    Nvrtc,
}

impl fmt::Display for Origin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::FatBinary => "nvcc's fat binary",
            Self::Nvrtc => "NVRTC's PTX",
        })
    }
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

    /// Where its code came from.
    pub fn origin(&self) -> Origin {
        self.origin
    }

    /// The kernel called `name` in it.
    pub fn function(&self, name: &str) -> Result<CudaFunction> {
        self.module
            .load_function(name)
            .map_err(|e| Error::internal(format!("no kernel `{name}` in the module: {e:?}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first four bytes of a fat binary, little-endian.
    const FATBIN_MAGIC: u32 = 0xBA55_ED50;

    #[test]
    fn the_kernels_are_embedded_with_their_source() {
        assert_eq!(SCALE.name, "scale");
        assert!(
            SCALE
                .source
                .contains("__global__ void scale_offset_u16_f32")
        );
        if let Some(fatbin) = SCALE.fatbin {
            assert_eq!(fatbin[..4], FATBIN_MAGIC.to_le_bytes(), "a fat binary");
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
}
