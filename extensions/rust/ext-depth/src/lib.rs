//! `ext-depth`, Tetera's depth from focus (P3.06a): from a z-stack, each pixel's depth, where it
//! is sharpest (Nayar and Nakagawa, 1994); how sure that is; and the stack's picture all in
//! focus, by the workflow `depth.map`.
//!
//! 1. **The focus measure,** [`focus`]: each plane's brightness, its Rec. 709 luma, and at
//!    each pixel the sum-modified-Laplacian over a window, `(2r + 1)²` pixels about it, its
//!    second differences a spacing apart: by default `λ / NA` at the sample, the detail that
//!    defocus changes most, and the window's radius twice that.
//! 2. **The depth,** [`depth`]: the plane where a pixel's measure peaks, refined between planes
//!    by the Gaussian through the peak and its two neighbours, within half a plane, and turned
//!    into µm along the planes' own z.
//! 3. **The confidence:** how far the peak rises above the curve's floor, the least of the
//!    pixel's measures, as a fraction of the peak, from 0 to 1. A pixel whose confidence is
//!    below the least asked, 0.2 by default, or whose peak is at the stack's first or last
//!    plane, is marked: its depth is not a number.
//! 4. **All in focus:** each pixel blended from the two planes either side of its depth, by
//!    how near each is; a marked pixel from its peak's plane.
//!
//! The workflow reads the stack once, a plane at a time, keeping 27 bytes a pixel: its peak,
//! and its colours there and either side, which are all the picture needs. It runs on the GPU
//! when it can, its kernels the CPU's code's twins, [`gpu`], and else on the CPU (P3.06b):
//! [`passes`].

pub mod depth;
pub mod focus;
pub mod gpu;
pub mod passes;
pub mod workflow;

pub use workflow::{DepthMap, Device, Params, Stack, stack};

tetera_ext_sdk::export!(workflows: [DepthMap]);

#[cfg(test)]
mod tests;
