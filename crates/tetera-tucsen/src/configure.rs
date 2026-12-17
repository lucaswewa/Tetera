//! The camera configured as `tetera-hal` says (P5.03a‴, ADR-0046): checked before the SDK is
//! called, then set, the mode before what it bounds, and each setting read back.
//!
//! - **Checked** against the HAL's capabilities, whose span of the exposure and of the gain is
//!   the part every mode at every depth takes, so a configuration within it is within its
//!   mode's own ranges too; and the gain against its step in the mode's own range, as the SDK
//!   truncates a gain between steps. A configuration refused here calls nothing.
//! - **Set in order:** the mode, whose change turns the ROI off; the depth, whose change puts
//!   the levels back to the whole range, read again; the ROI; the exposure, which the SDK
//!   rounds to the nearest row's time; the gain. Each is read, set if it isn't as asked, and
//!   read back: one that doesn't hold refuses the configuration, by its name.

use crate::capabilities::Capabilities;
use crate::sdk::{Handle, Roi, Sdk, capability as c, property as p};
use crate::settings::{self, AT_OPEN, Knob, Read, Setting, Want};
use std::time::Duration;
use tetera_core::frame::format::Binning;
use tetera_core::{Error, Rect, Result};
use tetera_hal::camera::{CameraConfig, Trigger};

/// The mode.
pub const MODE: Knob = Knob::Capability(c::RESOLUTION);
/// The bit depth.
pub const BIT_DEPTH: Knob = Knob::Capability(c::BIT_DEPTH);
/// The exposure, in ms.
pub const EXPOSURE: Knob = Knob::Property(p::EXPOSURE_MS, 0);
/// The gain.
pub const GAIN: Knob = Knob::Property(p::GAIN, 0);
/// The levels, which the SDK puts back to the whole range when the depth changes.
const LEVELS: [Knob; 2] = [
    Knob::Property(p::LEFT_LEVELS, 0),
    Knob::Property(p::RIGHT_LEVELS, 0),
];

/// What a configuration set: each setting as it was found and left, and the ROI read back.
#[derive(Debug, Clone, PartialEq)]
pub struct Configured {
    /// The mode, the depth, the levels when the depth changed, the exposure and the gain.
    pub settings: Vec<Read>,
    /// The ROI, as it reads back.
    pub roi: Roi,
}

/// Whether the camera takes `config`, or the first thing wrong with it, before the SDK is
/// called: the HAL's check, then the gain's step in the mode's own range.
pub fn check(capabilities: &Capabilities, config: &CameraConfig) -> Result<()> {
    capabilities.hal.check(config)?;
    let ranges = capabilities
        .ranges(config.mode, config.bit_depth)
        .ok_or_else(|| {
            Error::invalid_argument(format!(
                "the camera has no ranges for mode {} at {} bits",
                config.mode, config.bit_depth
            ))
        })?;
    let gain = ranges.gain;
    if gain.step.is_finite() && gain.step > 0.0 {
        let steps = (config.gain - gain.min) / gain.step;
        if (steps - steps.round()).abs() > 1e-9 {
            return Err(Error::invalid_argument(format!(
                "the camera's gain comes in steps of {} from {}, not {}, which it would cut \
                 to a step",
                gain.step, gain.min, config.gain
            )));
        }
    }
    Ok(())
}

/// Sets `config` on `camera`, as this module says; [`check`] it first. Refuses with the first
/// setting that doesn't hold, by its name, the camera left part set: the driver sets it back.
pub fn apply(sdk: &dyn Sdk, camera: Handle, config: &CameraConfig) -> Result<Configured> {
    let set = |name, knob, value| {
        settings::set(
            sdk,
            camera,
            Setting {
                name,
                knob,
                want: Want::Value(value),
            },
        )
    };
    let mut done = vec![set("the mode", MODE, f64::from(config.mode))?];
    let depth = set("the bit depth", BIT_DEPTH, f64::from(config.bit_depth))?;
    let changed = depth.changed();
    done.push(depth);
    if changed {
        for level in AT_OPEN.iter().filter(|s| LEVELS.contains(&s.knob)) {
            done.push(settings::set(sdk, camera, *level)?);
        }
    }
    let roi = roi(sdk, camera, config.roi)?;
    done.push(set(
        "the exposure",
        EXPOSURE,
        config.exposure.as_secs_f64() * 1e3,
    )?);
    done.push(set("the gain", GAIN, config.gain)?);
    Ok(Configured {
        settings: done,
        roi,
    })
}

/// The ROI set as `asked`, off for the whole sensor when `None`, and read back.
fn roi(sdk: &dyn Sdk, camera: Handle, asked: Option<Rect>) -> Result<Roi> {
    let was = sdk
        .roi(camera)
        .map_err(|e| e.context("reading the camera's ROI"))?;
    let want = match asked {
        Some(r) => {
            let at = |v: u32| {
                i32::try_from(v).map_err(|_| {
                    Error::invalid_argument(format!("the ROI {r:?} is past the SDK's numbers"))
                })
            };
            Roi {
                enabled: 1,
                x: at(r.x)?,
                y: at(r.y)?,
                width: at(r.width)?,
                height: at(r.height)?,
            }
        }
        None => Roi { enabled: 0, ..was },
    };
    let holds = |roi: &Roi| match asked {
        Some(_) => *roi == want,
        None => roi.enabled == 0,
    };
    let said = match asked {
        Some(_) => text(&want),
        None => "off".to_string(),
    };
    if !holds(&was) {
        sdk.set_roi(camera, want)
            .map_err(|e| e.context(format!("setting the camera's ROI to {said}")))?;
    }
    let now = sdk
        .roi(camera)
        .map_err(|e| e.context("reading back the camera's ROI"))?;
    if !holds(&now) {
        return Err(Error::hardware(format!(
            "the camera's ROI reads {} where Tetera set {said}: Tetera won't use the camera \
             set otherwise",
            text(&now)
        )));
    }
    Ok(now)
}

/// An ROI, as people read it.
pub fn text(roi: &Roi) -> String {
    if roi.enabled == 0 {
        format!("off, the whole {} × {}", roi.width, roi.height)
    } else {
        format!("{} × {} at ({}, {})", roi.width, roi.height, roi.x, roi.y)
    }
}

/// The configuration the open left the camera in, from its settings as the open read them
/// back: its mode, depth, exposure and gain, the ROI off, unbinned and free-running.
pub fn at_open(settings: &[Read]) -> Result<CameraConfig> {
    let found = |knob: Knob, what: &str| {
        settings
            .iter()
            .find(|r| r.setting.knob == knob)
            .and_then(|r| r.values)
            .map(|(_, now)| now)
            .ok_or_else(|| {
                Error::hardware(format!("the open didn't read back the camera's {what}"))
            })
    };
    let whole = |v: f64, what: &str| {
        (v.fract() == 0.0 && v >= 0.0 && v <= f64::from(u32::MAX))
            .then_some(v as u32)
            .ok_or_else(|| Error::hardware(format!("the camera's {what} reads {v}")))
    };
    let bits = whole(found(BIT_DEPTH, "bit depth")?, "bit depth")?;
    let exposure_ms = found(EXPOSURE, "exposure")?;
    Ok(CameraConfig {
        mode: whole(found(MODE, "mode")?, "mode")?,
        bit_depth: u8::try_from(bits)
            .map_err(|_| Error::hardware(format!("the camera's bit depth reads {bits}")))?,
        binning: Binning::NONE,
        roi: None,
        exposure: Duration::try_from_secs_f64(exposure_ms / 1e3).map_err(|_| {
            Error::hardware(format!("the camera's exposure reads {exposure_ms} ms"))
        })?,
        gain: found(GAIN, "gain")?,
        trigger: Trigger::FreeRun,
    })
}

#[cfg(test)]
mod tests;
