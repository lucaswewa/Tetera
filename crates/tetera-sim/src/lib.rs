//! Tetera's simulated world, L2 (plan §8): what stands in for the instrument when there is no
//! hardware, on a clock that tests can control (ADR-0014).
//!
//! From P1.10a:
//! - [`clock`]: [`SimClock`], real time at 1×, faster at N×, or stepped by hand, which
//!   simulated devices wait on;
//! - [`motion`]: a stage's moves as trapezoidal [`Profile`]s within each axis's limits, and
//!   feed holds.
//!
//! From P1.10b:
//! - [`stage`]: the [`VirtualStage`], a grblHAL-like stage on the simulated clock, with its
//!   states, soft limits, homing, reports and their track, and faults on demand.
//!
//! From P1.11a:
//! - [`noise`]: integer hashing, improved noise, cellular noise and fBm;
//! - [`he`]: the [`HeSample`], a procedural section of H&E-stained tissue, and colour by
//!   absorbance;
//! - [`render`](mod@render): a region of it rendered at any pixel size and depth, the CPU twin.
//!
//! From P1.11b:
//! - [`tiles`]: tiles keyed by level of detail, place and depth, and their LRU cache within a
//!   budget;
//! - `gpu`, with the `cuda` feature: the sample rendered on the GPU, the twin of `render`,
//!   and its tiles there in half precision, within a VRAM budget.
//!
//! From P1.12a:
//! - [`optics`]: the field the sensor sees, its field of view, depth groups, blur,
//!   vignetting and light, on the CPU; on the GPU from the tiles, with `cuda`;
//! - [`light`]: [`VirtualIllumination`], the simulated light.
//!
//! From P1.18a:
//! - [`targets`]: calibration targets, a stage micrometer and a colour chart, on the CPU; on
//!   the GPU with `cuda`. The sensor's fixed pattern and crosstalk are [`sensor`]'s.
//!
//! From P3.05a:
//! - [`surface`]: the section's lower face, tilted and bowed;
//! - [`levels`]: the heights a frame's field is drawn at, and each pixel's blend of the two
//!   nearest its own, so that its blur comes from its own distance to focus.

pub mod camera;
pub mod clock;
#[cfg(feature = "cuda")]
pub mod gpu;
pub mod he;
pub mod levels;
pub mod light;
pub mod motion;
pub mod noise;
pub mod optics;
pub mod render;
pub mod sensor;
pub mod stage;
pub mod surface;
pub mod targets;
pub mod tiles;
pub mod vibration;

pub use camera::{Backend, Scene, SdkProcessing, VirtualCamera, VirtualCameraConfig};
pub use clock::{Rate, SimClock};
pub use he::{HeSample, Nucleus, Piece, Pieces, RedCell, SectionConfig, Stains};
pub use light::VirtualIllumination;
pub use motion::{AxisLimits, Profile};
pub use optics::{Field, FieldOfView, Light, Motion, Optics};
pub use render::{Depth, Region, Rendered, render};
pub use sensor::{Exposure, FixedPattern, SensorModel};
pub use stage::{
    GrblState, Report, StageErrors, VirtualAxis, VirtualStage, VirtualStageConfig,
    VirtualStageFault,
};
pub use surface::Surface;
pub use targets::Target;
pub use tiles::{CacheStats, TileCache, TileDepth, TileKey};
pub use vibration::Vibration;
