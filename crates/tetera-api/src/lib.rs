//! Tetera's HTTP interface, L5 (plan §6.2, [ADR-0017]): the instrument as teta-wot Things,
//! with their Thing Descriptions, the OpenAPI document, observation over WebSocket and
//! server-sent events, and the interactive docs at `/docs`. It is the only crate that
//! depends on `teta-wot` ([ADR-0004]).
//!
//! - [`instrument`]: the virtual instrument, assembled from configuration.
//! - [`system`]: the `system` Thing, what Tetera runs on.
//! - [`simulation`]: the `simulation` Thing, the sample and imperfections on demand.
//! - [`camera`], [`stage`], [`objective`] and [`illumination`]: the device Things.
//! - [`kept`]: a device Thing's state kept across a restart: the objective, the light, the
//!   camera's settings.
//! - [`preview`]: the `preview` Thing, the live preview's stream (ADR-0019).
//! - [`media`]: Tetera's own routes: the preview as MJPEG, the `live-view` page, and a
//!   dataset's thumbnail.
//! - [`jobs`]: the `jobs` Thing (ADR-0020), and the job service's options.
//! - [`capture`]: the `capture` Thing: a frame, a series or a burst into a dataset, as a job.
//! - [`datasets`]: the `datasets` Thing: projects, datasets, their metadata, and delete
//!   (ADR-0021).
//! - [`autofocus`]: the `autofocus` Thing: autofocus as a job, the focus curve its result.
//! - [`scan`]: the `scan` Thing: a scan's plan, and the scan as a job, paused and resumed.
//! - [`extensions`]: the `extensions` Thing, and the route a package is uploaded to
//!   (ADR-0025).
//! - [`workflows`]: the `workflows` Thing: the extensions' workflows, run as jobs (ADR-0029).
//! - [`workspace`]: the `workspace` Thing: the user's annotations, and measurements (ADR-0044).
//! - [`zoom`]: deep zoom: a pyramid's DZI file and its tiles (ADR-0032).
//! - [`volume`]: a volume's slices and bricks, as VTK.js draws them (ADR-0033).
//! - [`web`]: the built app, served at `/` (ADR-0036).
//! - [`uploads`]: files uploaded, staged for an import (ADR-0043).
//! - [`error`]: Tetera's errors as teta-wot's.
//! - [`server`]: the Things served, and shut down gracefully.
//!
//! [ADR-0004]: https://github.com/lucaswewa/Tetera/blob/main/docs/adr/0004-teta-wot-v0-2-0-extended-upstream-first.md
//! [ADR-0017]: https://github.com/lucaswewa/Tetera/blob/main/docs/adr/0017-control-plane-and-media-plane.md

pub mod about;
pub mod autofocus;
pub mod calibration;
pub mod camera;
pub mod capture;
pub mod datasets;
pub mod error;
pub mod extensions;
mod forward;
pub mod ground_truth;
pub mod host;
pub mod illumination;
pub mod instrument;
pub mod jobs;
pub mod kept;
pub mod logs;
pub mod media;
pub mod objective;
pub mod pipeline;
pub mod power;
pub mod preview;
pub mod reports;
pub mod scan;
pub mod server;
pub mod settings;
pub mod simulation;
pub mod stage;
pub mod status;
pub mod system;
pub mod uploads;
pub mod volume;
pub mod web;
pub mod workflows;
pub mod workspace;
pub mod zoom;

pub use instrument::{
    CameraDriver, Devices, Instrument, ObjectivesConfig, Sample, SensorSize, SimulatorConfig,
    StageDriver,
};
pub use jobs::JobsOptions;
pub use power::PowerOptions;
pub use server::{
    EXTENSIONS_VRAM_MIB, Options, Roots, Service, build, build_from, build_with, shutdown_signal,
};
pub use tetera_ext::worker::PythonOptions;

#[cfg(test)]
mod tests;
