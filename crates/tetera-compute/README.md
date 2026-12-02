# tetera-compute

Tetera's compute backends, L1 ([ADR-0009](../../docs/adr/0009-compute-backends-the-cpu-reference-and-cuda.md)): the CPU, with rayon, which is the reference and the fallback, and CUDA, through `cudarc` with its libraries loaded at run time. It may use unsafe code, each block with its `SAFETY:` comment.

- **`Compute::detect`** chooses CUDA when the build has the `cuda` feature, the driver loads and a device is there. Otherwise, or with `TETERA_FORCE_CPU=1`, it chooses the CPU, and says why.
- **`CudaBackend`** holds device buffers (upload, zeros, download) and streams. Copies return once they are done, even from pinned memory. Its `PinnedAllocator` puts a frame pool in page-locked memory. A device buffer let go on any thread makes its context current first (P1.18c): `cudarc` frees without, and keeps the error to fail the context's next call.
- **`features::check_all`** tries what CUDA offers on this machine: pinned memory, cuFFT, NVRTC, nvJPEG, IPC memory handles.
- **Kernels** ([ADR-0010](../../docs/adr/0010-building-and-loading-cuda-kernels-under-wsl2.md)) are CUDA C files in `kernels/`. With the `cuda` feature, `build.rs` compiles each to a fat binary when it finds `nvcc` (`NVCC` names it; `NVCC=none` skips it): machine code for every major GPU architecture from compute capability 7.5, and PTX for newer ones. It embeds both the fat binary and the source. Without `nvcc`, NVRTC compiles the source when the module first loads. `CudaBackend::module` loads each module once. `Module::from_image` loads one from bytes given at run time, an extension's (P2.03b): a fat binary or a cubin, refused if shorter than its header says, or PTX text. `Module::kernel` finds a kernel with its parameters' sizes, and `CudaBackend::launch`, unsafe, launches it on bytes, counted and sized first; `copy_in` and `copy_out` copy bytes from an offset.
- **`ops`** holds each operation twice: a CPU twin, and a CUDA kernel. The first is `scale_offset`, 16-bit samples to floats, fused on both sides so the two agree bit for bit.
- **`twin::compare`** compares a kernel's result with its twin's within a `Tolerance`, and says where they differ most. `cuda_or_skip!()` gives a test the GPU when `TETERA_CUDA=1` is set.
- **`VramBudgets`** shares out the GPU's memory: each user reserves a budget, and takes grants from it; a request beyond either is refused as `Busy`.
- **`imaging`** holds the imaging kernels (`bayer.cu`, `demosaic.cu`, `resize.cu`, `display.cu`) and their launches: the Bayer split, the superpixel, binning, bilinear and Malvar-He-Cutler demosaicking, resizing by weight tables, and the display transform by lookup tables. Their CPU twins, and the images they work on, are in [`tetera-imaging`](../tetera-imaging/README.md): every kernel lives here, since launching one is unsafe.
- **`isp`** holds the ISP's corrections (`isp.cu`): dark subtraction, the flat field, and colour, a fixed-point matrix then a table per channel.
- **`fused`** launches the fused ISP kernel (`fused.cu`, [ADR-0011](../../docs/adr/0011-fused-kernels.md)): crop or bin, dark, flat, demosaic, resize and colour in one pass, matching the unfused chain exactly. The demosaic's device code is shared with `demosaic.cu` through `demosaic.cuh`, which `build.rs` inlines for NVRTC.
- **`denoise`** holds temporal averaging's window on the device and the bilateral filter's tables and launch (`denoise.cu`).
- **`field`** launches the field's kernels (`field.cu`, P1.12a): a depth group's tiles resampled into the sensor's grid, each pixel averaging its row's path when the stage moves, blurred along rows and columns in shared memory and summed, then lit, in `FieldPlanes` kept from frame to frame. The map from the sensor's pixels to the grid's (`GridMap`) is worked out on the host in double precision, so each thread takes a few double multiply-adds and no division: double precision runs at 1/64 of single on this GPU. The model is in `tetera-sim`'s `optics`.
- **`sensor`** launches the sensor's kernel (`sensor.cu`, P1.12b): each pixel's count from the field, with the noise drawn from the same hashes as the CPU twin in `tetera-sim`'s `sensor`, in the same order of operations. The hashes are shared with `he.cu` through `noise.cuh`. From P1.18a, its fixed pattern and colour crosstalk too.
- **`field::field_target`** launches `target.cu` (P1.18a): a flat calibration target, a micrometer or the colour chart, lit into the field's planes, the twin of `tetera-sim`'s `targets`.
- **`he`** launches the H&E sample's kernels (`he.cu`, P1.11b): each grid cell's nucleus and red cell, then each pixel's stains in half precision. The model, and its CPU twin, are in [`tetera-sim`](../tetera-sim/README.md). **`half`** converts to and from IEEE half precision, rounding to nearest, ties to even, as the GPU does.
- **`deconvolve`** holds the `Padding` both backends share for FFTs, and, with the feature, Richardson–Lucy's GPU parts: cuFFT plans over a volume (`DeviceFft`), and each element-wise step as a launch of its own (`deconvolve.cu`): padding, cropping, the product with the PSF's transform, the ratio, the update and total variation. They round each operation on its own, as Rust does, so each matches its CPU twin in `tetera-imaging` bit for bit; only the FFTs differ.

The `cuda` feature needs no toolkit to build. To run on the GPU, it needs the Windows NVIDIA driver, and for NVRTC, cuFFT and nvJPEG the CUDA toolkit 13.3 in WSL ([docs/setup/toolchain.md](../../docs/setup/toolchain.md)).

## How to try it

```bash
cargo run -p tetera-compute --example compute_info --features cuda
cargo run -p tetera-compute --example compute_info
TETERA_FORCE_CPU=1 cargo run -p tetera-compute --example compute_info --features cuda
```

- **With the feature,** on this PC: CUDA on the RTX 3070 Ti Laptop GPU (compute capability 8.6, 8.0 GiB), a driver that runs CUDA up to 13.5, and five features that work.
- **Without the feature,** or forced: the CPU, with the reason, and nothing tried.

```bash
cargo run --release -p tetera-compute --example twin_scale --features cuda
NVCC=none cargo run --release -p tetera-compute --example twin_scale --features cuda
cargo run --release -p tetera-compute --example twin_scale
```

`twin_scale` scales and offsets a full frame, 5,472 × 3,648, on the CPU and, with the feature, in the kernel, and compares the two. On this PC: about 6 ms on 16 CPU threads, 0.35 ms in the kernel, and the twins identical, from `nvcc`'s fat binary or NVRTC's PTX.

`-- --smoke` adds `smoke: ok` to either example. The CUDA tests run with `TETERA_CUDA=1 cargo test -p tetera-compute --features cuda`.
