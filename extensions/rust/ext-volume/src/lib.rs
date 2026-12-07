//! `ext-volume`, Tetera's 3D volumes (P3.07b): a z-stack made into a volume by the workflow
//! `volume.make`, its voxel the stack's pixel across and its step deep.
//!
//! - **In colour:** each plane through a recipe, `raw-to-colour` by default, in 8-bit sRGB.
//! - **Or as absorbance** ([`absorbance`]): the optical density, −log₁₀ of the light let
//!   through, the mean of red's, green's and blue's, so that stained tissue is brightest and
//!   the glass is dark.
//! - **A crop,** to a box in µm: x and y from the frame's left and top edges, z from the
//!   lowest plane.
//!
//! The volume is written a plane at a time, each as it is read, so it may be larger than
//! memory (ADR-0033). Its levels, and the routes that serve it, are the store's and the
//! server's.

pub mod absorbance;
pub mod workflow;

pub use workflow::{Crop, Cut, MakeVolume, Params, Values, cut, step};

tetera_ext_sdk::export!(workflows: [MakeVolume]);

#[cfg(test)]
mod tests;
