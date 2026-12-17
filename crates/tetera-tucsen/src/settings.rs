//! The settings Tetera sets when it opens the camera (P5.03a′, Q97), so nothing is left to
//! what the SDK remembers. The SDK keeps a camera's last settings in its configuration folder,
//! and puts them back at the next open: the mode, the flips, the gains, gamma, sharpness. A
//! camera another program used comes back as it left it.
//!
//! Each setting the camera offers is read; set if it isn't what Tetera wants; and read back.
//! One that doesn't hold refuses the open, by its name. One the camera doesn't offer is passed
//! over, and said. Tetera wants its processing off and linear, and every other setting at the
//! camera's own default, as its range gives it.

use crate::sdk::{Handle, Roi, Sdk, capability as c, property as p};
use serde::Serialize;
use std::fmt;
use tetera_core::{Error, ErrorKind, Result};

/// A setting, as the SDK knows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Knob {
    /// A capability, by its id: a whole number.
    Capability(i32),
    /// A property, by its id and its channel: a real number.
    Property(i32, i32),
    /// The ROI: whether it is on, 1 or 0.
    Roi,
}

/// What Tetera wants a setting to be.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Want {
    /// This value.
    Value(f64),
    /// The camera's own default, as its range gives it: a setting Tetera has no use for, but
    /// doesn't leave to what the SDK remembers.
    Default,
    /// The most its range takes: the levels' white end, 255 at 8 bits and 65,535 at 16.
    Most,
}

/// A setting Tetera sets at open.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Setting {
    /// Its name, for people.
    pub name: &'static str,
    /// What it is to the SDK.
    pub knob: Knob,
    /// What Tetera wants it to be.
    pub want: Want,
}

const fn capability(name: &'static str, id: i32, want: Want) -> Setting {
    Setting {
        name,
        knob: Knob::Capability(id),
        want,
    }
}

const fn property(name: &'static str, id: i32, channel: i32, want: Want) -> Setting {
    Setting {
        name,
        knob: Knob::Property(id, channel),
        want,
    }
}

const OFF: Want = Want::Value(0.0);
const DEFAULT: Want = Want::Default;

/// Every setting Tetera sets at open, in order. The mode and the depth come first: they bound
/// the exposure, whose range and default are the mode's. The ROI comes last, as the mode's.
pub const AT_OPEN: &[Setting] = &[
    capability("the mode", c::RESOLUTION, Want::Value(0.0)),
    capability("the bit depth", c::BIT_DEPTH, Want::Value(16.0)),
    capability("automatic exposure", c::AUTO_EXPOSURE, OFF),
    capability("automatic white balance", c::AUTO_WHITE_BALANCE, OFF),
    capability("automatic levels", c::AUTO_LEVELS, OFF),
    capability("the horizontal flip", c::FLIP_HORIZONTAL, OFF),
    capability("the vertical flip", c::FLIP_VERTICAL, OFF),
    capability("the turn right", c::ROTATE_RIGHT, OFF),
    capability("the turn left", c::ROTATE_LEFT, OFF),
    capability("the negative", c::NEGATIVE, OFF),
    capability("enhancement", c::ENHANCE, OFF),
    capability("defect correction", c::DEFECT_CORRECTION, OFF),
    capability("denoising", c::DENOISE, OFF),
    capability("flat-field correction", c::FLAT_FIELD, OFF),
    capability("vertical correction", c::VERTICAL_CORRECTION, OFF),
    capability("monochrome", c::MONOCHROME, OFF),
    capability("black balance", c::BLACK_BALANCE, OFF),
    capability("HDR", c::HDR, OFF),
    capability("the mains' flicker", c::POWER_FREQUENCY, OFF),
    capability("binning, summed", c::BINNING_SUM, Want::Value(1.0)),
    capability("binning, averaged", c::BINNING_AVERAGE, Want::Value(1.0)),
    capability("the pixel clock", c::PIXEL_CLOCK, DEFAULT),
    capability("image processing", c::IMAGE_PROCESSING, DEFAULT),
    capability("the black level's offset", c::BLACK_LEVEL_OFFSET, DEFAULT),
    capability("the histogram", c::HISTOGRAM, DEFAULT),
    capability("the colour channels", c::CHANNELS, DEFAULT),
    capability("automatic exposure's mode", c::AUTO_EXPOSURE_MODE, DEFAULT),
    capability("automatic exposure's type", c::AUTO_EXPOSURE_TYPE, DEFAULT),
    capability("cameras at once", c::CAMERAS_AT_ONCE, DEFAULT),
    capability("the light", c::LED, DEFAULT),
    capability("the trigger's output", c::TRIGGER_OUT, DEFAULT),
    property("gamma", p::GAMMA, 0, Want::Value(128.0)),
    property("contrast", p::CONTRAST, 0, Want::Value(32.0)),
    property("sharpness", p::SHARPNESS, 0, OFF),
    property("noise level", p::NOISE_LEVEL, 0, OFF),
    property("defect level", p::DEFECT_LEVEL, 0, OFF),
    property("the levels' black", p::LEFT_LEVELS, 0, OFF),
    property("the levels' white", p::RIGHT_LEVELS, 0, Want::Most),
    property("the channels' gain", p::CHANNEL_GAIN, 0, DEFAULT),
    property("red's gain", p::CHANNEL_GAIN, 1, Want::Value(256.0)),
    property("green's gain", p::CHANNEL_GAIN, 2, Want::Value(256.0)),
    property("blue's gain", p::CHANNEL_GAIN, 3, Want::Value(256.0)),
    property("the gain", p::GAIN, 0, DEFAULT),
    property("the exposure", p::EXPOSURE_MS, 0, DEFAULT),
    property("the black level", p::BLACK_LEVEL, 0, DEFAULT),
    property("brightness", p::BRIGHTNESS, 0, DEFAULT),
    property("saturation", p::SATURATION, 0, DEFAULT),
    property("hue", p::HUE, 0, DEFAULT),
    property("colour temperature", p::COLOUR_TEMPERATURE, 0, DEFAULT),
    property("light", p::LIGHT, 0, DEFAULT),
    property("the mains' frequency", p::POWER_FREQUENCY, 0, DEFAULT),
    property("automatic exposure's longest", p::EXPOSURE_MAX, 0, DEFAULT),
    property("automatic exposure's highest gain", p::GAIN_MAX, 0, DEFAULT),
    property(
        "automatic levels' share ignored",
        p::AUTO_LEVELS_IGNORED,
        0,
        DEFAULT,
    ),
    Setting {
        name: "the ROI",
        knob: Knob::Roi,
        want: OFF,
    },
];

/// A setting as the open found and left it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Read {
    /// The setting.
    pub setting: Setting,
    /// What it read before, and after; `None` if the camera doesn't offer it.
    pub values: Option<(f64, f64)>,
}

impl Read {
    /// Whether the open had to change it.
    pub fn changed(&self) -> bool {
        matches!(self.values, Some((was, now)) if was != now)
    }
}

impl fmt::Display for Read {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = self.setting.name;
        match self.values {
            None => write!(f, "{name}: not offered"),
            Some((was, now)) if was != now => write!(f, "{name}: {now}, was {was}"),
            Some((_, now)) => write!(f, "{name}: {now}"),
        }
    }
}

/// Sets each of [`AT_OPEN`] on `camera`, as this module says: each read, set if it isn't what
/// Tetera wants, and read back. Returns each as found and left; refuses with the first that
/// doesn't hold, by its name.
pub fn apply(sdk: &dyn Sdk, camera: Handle) -> Result<Vec<Read>> {
    AT_OPEN.iter().map(|s| set(sdk, camera, *s)).collect()
}

/// One setting, as [`apply`] says.
pub fn set(sdk: &dyn Sdk, camera: Handle, setting: Setting) -> Result<Read> {
    // The camera's mode, the camera's gamma: a name's own "the" dropped.
    let name = setting.name.strip_prefix("the ").unwrap_or(setting.name);
    let Range {
        default,
        most,
        within,
    } = match range(sdk, camera, setting.knob) {
        Ok(range) => range,
        Err(e) if e.kind() == ErrorKind::NotFound => {
            return Ok(Read {
                setting,
                values: None,
            });
        }
        Err(e) => return Err(e.context(format!("reading the range of the camera's {name}"))),
    };
    let want = match setting.want {
        Want::Value(v) => v,
        Want::Default => default,
        Want::Most => most,
    };
    let holds = |v: f64| (v - want).abs() <= within;
    let was = read(sdk, camera, setting.knob)
        .map_err(|e| e.context(format!("reading the camera's {name}")))?;
    if !holds(was) {
        write(sdk, camera, setting.knob, want)
            .map_err(|e| e.context(format!("setting the camera's {name} to {want}")))?;
    }
    let now = read(sdk, camera, setting.knob)
        .map_err(|e| e.context(format!("reading back the camera's {name}")))?;
    if !holds(now) {
        return Err(Error::hardware(format!(
            "the camera's {name} reads {now} where Tetera set {want}: Tetera won't use the \
             camera set otherwise"
        )));
    }
    Ok(Read {
        setting,
        values: Some((was, now)),
    })
}

/// What [`set`] needs of a setting's range.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Range {
    /// The camera's default.
    default: f64,
    /// The most it takes.
    most: f64,
    /// How far a value read may be from the one set and still be it: half a property's step,
    /// as the SDK rounds to its step; a capability's, exactly.
    within: f64,
}

fn range(sdk: &dyn Sdk, camera: Handle, knob: Knob) -> Result<Range> {
    Ok(match knob {
        Knob::Capability(id) => {
            let range = sdk.capability_range(camera, id)?;
            Range {
                default: f64::from(range.default),
                most: f64::from(range.max),
                within: 0.0,
            }
        }
        Knob::Property(id, channel) => {
            let range = sdk.property_range(camera, id, channel)?;
            Range {
                default: range.default,
                most: range.max,
                within: range.step.abs() / 2.0,
            }
        }
        Knob::Roi => Range {
            default: 0.0,
            most: 1.0,
            within: 0.0,
        },
    })
}

fn read(sdk: &dyn Sdk, camera: Handle, knob: Knob) -> Result<f64> {
    Ok(match knob {
        Knob::Capability(id) => f64::from(sdk.capability(camera, id)?),
        Knob::Property(id, channel) => sdk.property(camera, id, channel)?,
        Knob::Roi => f64::from(sdk.roi(camera)?.enabled),
    })
}

fn write(sdk: &dyn Sdk, camera: Handle, knob: Knob, value: f64) -> Result<()> {
    match knob {
        Knob::Capability(id) => sdk.set_capability(camera, id, value.round() as i32),
        Knob::Property(id, channel) => sdk.set_property(camera, id, channel, value),
        Knob::Roi => {
            let roi = sdk.roi(camera)?;
            sdk.set_roi(
                camera,
                Roi {
                    enabled: value.round() as i32,
                    ..roi
                },
            )
        }
    }
}

#[cfg(test)]
mod tests;
