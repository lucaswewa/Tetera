//! What the camera can do, read from it, as the HAL says it (P5.03a″, ADR-0046): its modes, by
//! the SDK's texts of their sizes; its depths; the exposure's and the gain's ranges in each mode
//! at each depth; each mode's rate at each depth from its row's time, the exposure's step, as the
//! SDK gives no rate; and the HAL's one span of each range, the part every mode at every depth
//! takes.

use crate::sdk::{Handle, PropertyRange, Sdk, capability as c, property as p};
use tetera_core::frame::format::BayerPattern;
use tetera_core::{Error, Result};
use tetera_hal::camera::{CameraCapabilities, CameraMode, Span, Trigger};

/// One of the MIChrome 20's modes, by its size, and its rates with the camera read out in full.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Known {
    /// Its width, in pixels.
    pub width: u32,
    /// Its height.
    pub height: u32,
    /// The sensor's sites it bins each way.
    pub binning: u32,
    /// Its fastest rate in 8 bits, whole frame and shortest exposure, frames a second, with the
    /// camera read out in full: Windows', as OScope measured it.
    pub fps_8: f64,
    /// The same in 16.
    pub fps_16: f64,
}

/// The MIChrome 20's modes: the whole sensor, then binned 2 × 2 and 3 × 3. Their rates read out
/// in full are Windows'; the camera's own at an open are [`rate`]'s, from its rows' time, as the
/// SDK slows the readout when the camera reports a slower USB link (`docs/hardware.md`).
pub const MICHROME_20: [Known; 3] = [
    Known {
        width: 5472,
        height: 3648,
        binning: 1,
        fps_8: 14.49,
        fps_16: 7.24,
    },
    Known {
        width: 2736,
        height: 1824,
        binning: 2,
        fps_8: 53.14,
        fps_16: 26.57,
    },
    Known {
        width: 1824,
        height: 1216,
        binning: 3,
        fps_8: 67.26,
        fps_16: 33.87,
    },
];

/// A site of the MIChrome 20's sensor, the Sony IMX183's, in µm.
pub const SITE_UM: f64 = 2.4;

/// A frame's time in rows' times, in every mode at every depth: the sensor's 3,648 rows and
/// about 95 more. Windows' six rates over the rows' times the camera gave read out in full, on
/// 2026-12-16, come to 3,741 to 3,744 rows, and mode 2 at 8 bits to 3,773.
pub const ROWS_A_FRAME: f64 = 3743.0;

/// A mode's fastest rate at a depth, frames a second, from its exposure's range there: its step
/// is a row's time, in ms. The readout's: a USB link may carry a little less. None if the step
/// isn't a time.
pub fn rate(exposure_ms: &PropertyRange) -> Option<f64> {
    let row = exposure_ms.step;
    (row.is_finite() && row > 0.0).then(|| 1e3 / (ROWS_A_FRAME * row))
}

/// A row's time, from the exposure's range there: its step, in ms. None if the step isn't a
/// time.
pub fn row(exposure_ms: &PropertyRange) -> Option<std::time::Duration> {
    let row = exposure_ms.step;
    (row.is_finite() && row > 0.0)
        .then(|| std::time::Duration::try_from_secs_f64(row / 1e3).ok())
        .flatten()
}

/// A mode's ranges at a depth.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ranges {
    /// The mode.
    pub mode: u32,
    /// The depth, in bits.
    pub bits: u8,
    /// The exposure's, in ms; its step is a row's time.
    pub exposure_ms: PropertyRange,
    /// The gain's.
    pub gain: PropertyRange,
}

/// What the camera can do: the HAL's capabilities, and each mode's own ranges at each depth,
/// against which a configuration is checked.
#[derive(Debug, Clone, PartialEq)]
pub struct Capabilities {
    /// As the HAL says them.
    pub hal: CameraCapabilities,
    /// Each mode's ranges at each depth.
    pub ranges: Vec<Ranges>,
}

impl Capabilities {
    /// `mode`'s ranges at `bits`.
    pub fn ranges(&self, mode: u32, bits: u8) -> Option<&Ranges> {
        self.ranges
            .iter()
            .find(|r| r.mode == mode && r.bits == bits)
    }
}

/// Reads them from the camera, named `model`. Each mode at each depth is set to read its
/// ranges, and the camera's mode and depth are put back as they were found, even when a read
/// fails.
pub fn read(sdk: &dyn Sdk, camera: Handle, model: &str) -> Result<Capabilities> {
    let modes = modes(sdk, camera)?;
    let depths = depths(sdk, camera)?;
    let ranges = ranges(sdk, camera, &modes, &depths)?;
    let exposure_ms = span(&ranges, |r| r.exposure_ms, "exposure")?;
    let gain = span(&ranges, |r| r.gain, "gain")?;
    // The HAL's two rates: at its least depth, and at its most, the slowest.
    let (Some(&least), Some(&most)) = (depths.first(), depths.last()) else {
        return Err(Error::hardware("the camera offers no depth"));
    };
    let rate_at = |mode: u32, bits: u8| {
        ranges
            .iter()
            .find(|r| r.mode == mode && r.bits == bits)
            .and_then(|r| rate(&r.exposure_ms))
            .ok_or_else(|| {
                Error::hardware(format!(
                    "the camera gives its mode {mode}'s exposure at {bits} bits no step, a \
                     row's time, so its rate isn't known"
                ))
            })
    };
    let modes = modes
        .iter()
        .map(|&(id, known)| {
            Ok(CameraMode {
                id,
                name: if known.binning == 1 {
                    "full".to_string()
                } else {
                    format!("binned {0} × {0}", known.binning)
                },
                width: known.width,
                height: known.height,
                bit_depths: depths.clone(),
                max_fps: rate_at(id, least)?,
                max_fps_16: rate_at(id, most)?,
                pixel_um: Some(SITE_UM * f64::from(known.binning)),
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let hal = CameraCapabilities {
        model: model.to_string(),
        pattern: BayerPattern::Rggb,
        modes,
        // The SDK's binning sums on the CPU, and changes the range (Q101): the modes bin.
        binnings: Vec::new(),
        // The mosaic's: an ROI that starts or ends between its 2 × 2 cells breaks it.
        roi_step: Some((2, 2)),
        exposure_ms,
        gain,
        triggers: vec![Trigger::FreeRun],
    };
    Ok(Capabilities { hal, ranges })
}

/// The camera's modes, by their sizes, each one Tetera knows.
fn modes(sdk: &dyn Sdk, camera: Handle) -> Result<Vec<(u32, Known)>> {
    let range = sdk.capability_range(camera, c::RESOLUTION)?;
    (range.min..=range.max)
        .map(|mode| {
            let text = sdk.capability_text(camera, c::RESOLUTION, mode)?;
            let (width, height) = size(&text).ok_or_else(|| {
                Error::hardware(format!(
                    "the camera names its mode {mode} `{text}`, not a size, as 5472x3648"
                ))
            })?;
            let known = MICHROME_20
                .iter()
                .find(|k| (k.width, k.height) == (width, height))
                .ok_or_else(|| {
                    Error::hardware(format!(
                        "the camera's mode {mode} is {width} × {height}: Tetera knows the \
                         MIChrome 20's modes only, 5472 × 3648, 2736 × 1824 and 1824 × 1216"
                    ))
                })?;
            Ok((mode as u32, *known))
        })
        .collect()
}

/// A mode's size from its text, `5472x3648`.
pub fn size(text: &str) -> Option<(u32, u32)> {
    let (width, height) = text.split_once('x')?;
    let whole = |s: &str| {
        s.bytes()
            .all(|b| b.is_ascii_digit())
            .then(|| s.parse::<u32>().ok())
            .flatten()
            .filter(|&n| n > 0)
    };
    Some((whole(width)?, whole(height)?))
}

/// The depths the camera reads out at, from its range: 8 to 16 in steps of 8.
fn depths(sdk: &dyn Sdk, camera: Handle) -> Result<Vec<u8>> {
    let range = sdk.capability_range(camera, c::BIT_DEPTH)?;
    let step = usize::try_from(range.step)
        .ok()
        .filter(|&s| s > 0)
        .unwrap_or(1);
    (range.min..=range.max)
        .step_by(step)
        .map(|bits| {
            u8::try_from(bits)
                .ok()
                .filter(|b| (8..=16).contains(b))
                .ok_or_else(|| {
                    Error::hardware(format!("the camera offers {bits} bits, which Tetera can't"))
                })
        })
        .collect()
}

/// The ranges in each mode at each depth; the mode and depth put back as they were found.
fn ranges(
    sdk: &dyn Sdk,
    camera: Handle,
    modes: &[(u32, Known)],
    depths: &[u8],
) -> Result<Vec<Ranges>> {
    let was = (
        sdk.capability(camera, c::RESOLUTION)?,
        sdk.capability(camera, c::BIT_DEPTH)?,
    );
    let read = || -> Result<Vec<Ranges>> {
        let mut all = Vec::new();
        for &bits in depths {
            sdk.set_capability(camera, c::BIT_DEPTH, i32::from(bits))?;
            for &(mode, _) in modes {
                sdk.set_capability(camera, c::RESOLUTION, mode as i32)?;
                all.push(Ranges {
                    mode,
                    bits,
                    exposure_ms: sdk.property_range(camera, p::EXPOSURE_MS, 0)?,
                    gain: sdk.property_range(camera, p::GAIN, 0)?,
                });
            }
        }
        Ok(all)
    };
    let all = read().map_err(|e| e.context("reading the camera's ranges in each mode"));
    let back = sdk
        .set_capability(camera, c::BIT_DEPTH, was.1)
        .and_then(|()| sdk.set_capability(camera, c::RESOLUTION, was.0))
        .map_err(|e| e.context("putting back the camera's mode and depth"));
    let all = all?;
    back?;
    Ok(all)
}

/// The part of each range every mode at every depth takes.
fn span(ranges: &[Ranges], of: fn(&Ranges) -> PropertyRange, what: &str) -> Result<Span> {
    let span = ranges.iter().map(of).fold(
        Span {
            min: f64::NEG_INFINITY,
            max: f64::INFINITY,
        },
        |span, r| Span {
            min: span.min.max(r.min),
            max: span.max.min(r.max),
        },
    );
    if ranges.is_empty() || span.min > span.max {
        return Err(Error::hardware(format!(
            "the camera has no {what} every mode takes"
        )));
    }
    Ok(span)
}

#[cfg(test)]
mod tests;
