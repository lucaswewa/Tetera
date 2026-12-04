//! How a frame's pixels lie on the stage (P3.02b), for a workflow: what `state()` and
//! `dataset_info` give.
//!
//! - **From the calibration,** when it measured the camera against the stage: its angle, and its
//!   matrix scaled to the frames' pixels, which may be binned.
//! - **Else nominal:** the pixel size from the objective's magnification, and the camera taken as
//!   square to the stage.
//! - **A dataset records the geometry in use** when it is made, with the instrument. An older one
//!   takes it from the calibration version it names, or else it is nominal.

use tetera_ext_sdk::instrument::Geometry;
use tetera_store::DatasetSpec;
use tetera_store::calibration::{CalibrationSet, GeometryPart};

/// The geometry of frames of `width` × `height` pixels, each `pixel_um` at the sample, measured
/// by calibration `version` if it says so.
pub(crate) fn geometry(
    pixel_um: f64,
    width: u32,
    height: u32,
    measured: Option<(&GeometryPart, u32)>,
) -> Geometry {
    let (angle_deg, camera_to_stage, calibration) = match measured {
        Some((part, version)) => {
            let scale = pixel_um / part.pixel_um;
            let matrix = part.camera_to_stage.map(|row| row.map(|v| v * scale));
            (part.angle_deg, matrix, Some(version))
        }
        None => (0.0, [[pixel_um, 0.0], [0.0, pixel_um]], None),
    };
    Geometry {
        pixel_size_um: pixel_um,
        width,
        height,
        angle_deg,
        camera_to_stage,
        calibration,
    }
}

/// `set`'s measurement of the camera against the stage, if it has one, with its version.
pub(crate) fn measured(set: Option<&CalibrationSet>) -> Option<(&GeometryPart, u32)> {
    set.and_then(|s| s.geometry.as_ref().map(|g| (g, s.version)))
}

/// The geometry of the frames of a dataset of `spec`: as it recorded it, or from `set`, the
/// calibration set it names, or else nominal.
pub(crate) fn of_dataset(spec: &DatasetSpec, set: Option<&CalibrationSet>) -> Geometry {
    let instrument = &spec.instrument["instrument"];
    let recorded = serde_json::from_value::<GeometryPart>(instrument["geometry"].clone()).ok();
    let version = instrument["calibration"]["version"]
        .as_u64()
        .map(|v| v as u32);
    let measured = match (&recorded, version) {
        (Some(part), Some(version)) => Some((part, version)),
        _ => measured(set),
    };
    geometry(spec.pixel_size_um, spec.width, spec.height, measured)
}
