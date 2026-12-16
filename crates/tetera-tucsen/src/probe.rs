//! The probe (P5.01b): a camera's frames in one mode, for a time, each copied out of the
//! SDK's buffer as a driver would, and measured: their rate, the gaps between them, and those
//! that came broken; and the field each mode sees. Through the [`Sdk`] trait (P5.03a), so it
//! runs on a recorded session as on the camera.

use crate::measure::{self, Intervals, Mosaic, Sites};
use crate::sdk::{Format, FrameInfo, Handle, Sdk, capability, info, property};
use std::fmt;
use std::path::PathBuf;
use std::time::{Duration, Instant};
use tetera_core::{Error, ErrorKind, Result};

/// The modes the MIChrome 20's SDK offers, by `TUIDC_RESOLUTION`.
pub const MODES: [i32; 3] = [0, 1, 2];
/// How long a probe waits for a frame before counting a timeout.
const WAIT_MS: i32 = 1_000;
/// A run by frames gives up after this many waits in a row without one: the camera has stopped
/// sending, and a run by frames has no time to end at.
pub const GIVE_UP: usize = 5;
/// Where the field's rows and columns are profiled, as fractions of the frame's height and
/// width: three, so a board of large squares still crosses a few.
pub const LINES: [f64; 3] = [0.25, 0.5, 0.75];
/// Every how many rows of cells the broken-frame check reads: enough to see a frame's green
/// gone, and little enough that the check keeps up with the camera.
const STRIDE: usize = 4;

/// What a probe runs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// The mode, by `TUIDC_RESOLUTION`.
    pub mode: i32,
    /// Bits a sample: 8 or 16.
    pub bits: u8,
    /// Raw or RGB.
    pub format: Format,
    /// For how long.
    pub duration: Duration,
    /// The exposure, in milliseconds, auto exposure off.
    pub exposure_ms: f64,
    /// As many frames as this, if given, however long they take; for a session, which holds
    /// so many.
    pub frames: Option<usize>,
}

impl Default for Settings {
    /// Mode 2, 8 bits, raw, for 5 s at 1 ms: the smoke run, and the exposure OScope measured
    /// its rates at.
    fn default() -> Self {
        Settings {
            mode: 2,
            bits: 8,
            format: Format::Raw,
            duration: Duration::from_secs(5),
            exposure_ms: 1.0,
            frames: None,
        }
    }
}

/// What a probe measured.
#[derive(Debug, Clone, PartialEq)]
pub struct Report {
    /// What it ran.
    pub settings: Settings,
    /// The frames' size, in pixels.
    pub size: (u16, u16),
    /// The bytes it copied out.
    pub bytes: u64,
    /// The intervals between frames, when two came.
    pub intervals: Option<Intervals>,
    /// Frames whose green sites were missing, of raw ones.
    pub broken: usize,
    /// Waits that timed out.
    pub timeouts: usize,
    /// The longest the probe took over a frame, copying and checking it, in milliseconds.
    pub work_ms: f64,
    /// The first raw frame's sites.
    pub sites: Option<Sites>,
    /// The least share of green to red and blue in any raw frame: near 1 when every frame's
    /// whole, under [`measure::BROKEN`] when one lost its green.
    pub lowest_green: Option<f64>,
}

impl Report {
    /// Megabytes a second copied out, over the frames' time.
    pub fn megabytes_per_second(&self) -> f64 {
        match &self.intervals {
            Some(i) if i.seconds > 0.0 => self.bytes as f64 / 1e6 / i.seconds,
            _ => 0.0,
        }
    }
}

impl fmt::Display for Report {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let s = &self.settings;
        let format = match s.format {
            Format::Raw => "raw",
            Format::Rgb888 => "rgb",
        };
        let length = match s.frames {
            Some(n) => format!("{n} frames"),
            None => format!("{:.0} s", s.duration.as_secs_f64()),
        };
        write!(
            f,
            "mode {} ({} × {}), {} bits {format}, {length} at {} ms: ",
            s.mode, self.size.0, self.size.1, s.bits, s.exposure_ms
        )?;
        match &self.intervals {
            None => write!(f, "fewer than two frames")?,
            Some(i) => write!(
                f,
                "{} frames, {:.2} fps, {:.1} MB/s; intervals median {:.2} ms, 99th {:.2} ms, \
                 most {:.2} ms; {} gaps ({} frames missed)",
                i.frames,
                i.rate,
                self.megabytes_per_second(),
                i.median_ms,
                i.p99_ms,
                i.max_ms,
                i.gaps,
                i.missed
            )?,
        }
        write!(
            f,
            "; {} broken; {} timeouts; work at most {:.1} ms a frame",
            self.broken, self.timeouts, self.work_ms
        )?;
        if let Some(sites) = self.sites {
            write!(
                f,
                "; sites R {:.0} G {:.0} B {:.0}",
                sites.red, sites.green, sites.blue
            )?;
        }
        if let Some(lowest) = self.lowest_green {
            write!(f, "; lowest green share {lowest:.2}")?;
        }
        Ok(())
    }
}

/// What the probe's command line asks.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Options {
    /// The run's settings.
    pub settings: Settings,
    /// Each mode at 8 bits and at 16, not one run.
    pub table: bool,
    /// The checkerboard's edges in each mode, not a run.
    pub field: bool,
    /// The smoke run: on the camera with `TETERA_TUCSEN=1`, else the crate's session.
    pub smoke: bool,
    /// Where to record the run's session.
    pub record: Option<PathBuf>,
    /// The session to play back, instead of the camera.
    pub replay: Option<PathBuf>,
}

impl Options {
    /// The options in `args`, or what is wrong with them.
    pub fn parse(args: &[String]) -> Result<Options> {
        let mut options = Options::default();
        let mut args = args.iter();
        while let Some(flag) = args.next() {
            let mut value = || {
                args.next().map(String::as_str).ok_or_else(|| {
                    Error::invalid_argument(format!("`{flag}` wants a value after it"))
                })
            };
            let number = |text: &str| -> Result<f64> {
                text.parse().map_err(|_| {
                    Error::invalid_argument(format!("`{flag}` wants a number, not `{text}`"))
                })
            };
            let s = &mut options.settings;
            match flag.as_str() {
                "--mode" => s.mode = number(value()?)? as i32,
                "--bits" => s.bits = number(value()?)? as u8,
                "--rgb" => s.format = Format::Rgb888,
                "--seconds" => s.duration = Duration::from_secs_f64(number(value()?)?.max(0.0)),
                "--exposure" => s.exposure_ms = number(value()?)?,
                "--frames" => s.frames = Some(number(value()?)? as usize),
                "--table" => options.table = true,
                "--field" => options.field = true,
                "--smoke" => options.smoke = true,
                "--record" => options.record = Some(PathBuf::from(value()?)),
                "--replay" => options.replay = Some(PathBuf::from(value()?)),
                other => {
                    return Err(Error::invalid_argument(format!(
                        "the probe has no option `{other}`"
                    )));
                }
            }
        }
        if options.record.is_some() && options.replay.is_some() {
            return Err(Error::invalid_argument(
                "`--record` and `--replay` together: a session is recorded on the camera",
            ));
        }
        if options.record.is_some() && options.settings.frames.is_none() && !options.field {
            return Err(Error::invalid_argument(
                "`--record` wants `--frames N`: a session holds so many frames, so its replay \
                 waits for as many",
            ));
        }
        Ok(options)
    }

    /// `args` without `--record` and its path: the options a session keeps, to run again.
    pub fn recorded(args: &[String]) -> Vec<String> {
        let mut kept = Vec::new();
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            if arg == "--record" {
                args.next();
            } else {
                kept.push(arg.clone());
            }
        }
        kept
    }
}

/// The camera, as lines: its ids and bus, the SDK's version, its modes and their sizes, its
/// exposures, the region it reads out and each colour's gain. What the SDK doesn't answer
/// says so.
pub fn describe(sdk: &dyn Sdk, camera: Handle) -> Result<Vec<String>> {
    let (bus, _) = sdk.info(camera, info::BUS)?;
    let (vendor, _) = sdk.info(camera, info::VENDOR)?;
    let (product, _) = sdk.info(camera, info::PRODUCT)?;
    let (api, api_text) = sdk.info(camera, info::VERSION_API)?;
    let modes = sdk.capability_range(camera, capability::RESOLUTION)?;
    let exposure = sdk.property_range(camera, property::EXPOSURE_MS, 0)?;
    let named: Vec<String> = (modes.min..=modes.max)
        .map(|mode| {
            let text = sdk.capability_text(camera, capability::RESOLUTION, mode);
            format!(
                "{mode} {}",
                text.unwrap_or_else(|e| format!("({})", e.message()))
            )
        })
        .collect();
    let roi = match sdk.roi(camera) {
        Ok(r) => format!(
            "{} × {} at ({}, {}){}",
            r.width,
            r.height,
            r.x,
            r.y,
            if r.enabled == 0 { ", off" } else { "" }
        ),
        Err(e) => format!("({})", e.message()),
    };
    let gains: Vec<String> = [(1, "R"), (2, "G"), (3, "B")]
        .iter()
        .map(
            |&(channel, name)| match sdk.property(camera, property::CHANNEL_GAIN, channel) {
                Ok(gain) => format!("{name} {gain:.0}"),
                Err(e) => format!("{name} ({})", e.message()),
            },
        )
        .collect();
    // The kit of 2024 names no version here: its library carries it, `sdk::version`.
    let api = match (api, api_text.as_str()) {
        (0, "") => String::new(),
        (number, text) => format!("; the SDK's version {number} `{text}`"),
    };
    Ok(vec![
        format!(
            "The camera: {vendor:04x}:{product:04x} on a bus of {bus:#x}{api}; exposure {:.4} \
             to {:.0} ms.",
            exposure.min, exposure.max
        ),
        format!("Its modes: {}.", named.join("; ")),
        format!(
            "Its region: {roi}; its colours' gains: {}.",
            gains.join(", ")
        ),
    ])
}

/// Sets the camera for `settings`: its mode, depth and exposure, auto exposure off.
fn set(sdk: &dyn Sdk, camera: Handle, settings: &Settings) -> Result<()> {
    sdk.set_capability(camera, capability::RESOLUTION, settings.mode)?;
    sdk.set_capability(camera, capability::BIT_DEPTH, i32::from(settings.bits))?;
    sdk.set_capability(camera, capability::AUTO_EXPOSURE, 0)?;
    sdk.set_property(camera, property::EXPOSURE_MS, 0, settings.exposure_ms)
}

/// Runs `body` on a capture of `camera` in `format`, and stops it whatever `body` returns.
fn capturing<T>(
    sdk: &dyn Sdk,
    camera: Handle,
    format: Format,
    body: impl FnOnce() -> Result<T>,
) -> Result<T> {
    sdk.start(camera, format)?;
    let result = body();
    let stopped = sdk.stop(camera);
    let value = result?;
    stopped?;
    Ok(value)
}

/// Runs a probe on an open camera.
pub fn run(sdk: &dyn Sdk, camera: Handle, settings: &Settings) -> Result<Report> {
    set(sdk, camera, settings)?;
    let full = if settings.bits > 8 { 65_535.0 } else { 255.0 };
    let mut copy: Vec<u8> = Vec::new();
    let mut arrivals = Vec::new();
    let mut report = Report {
        settings: *settings,
        size: (0, 0),
        bytes: 0,
        intervals: None,
        broken: 0,
        timeouts: 0,
        work_ms: 0.0,
        sites: None,
        lowest_green: None,
    };
    let start = Instant::now();
    let more = |frames: usize| match settings.frames {
        Some(wanted) => frames < wanted,
        None => start.elapsed() < settings.duration,
    };
    let mut missed = 0;
    capturing(sdk, camera, settings.format, || {
        while more(arrivals.len()) {
            let mut info: Option<FrameInfo> = None;
            let waited = sdk.wait(camera, WAIT_MS, &mut |frame, data| {
                info = Some(frame);
                copy.clear();
                copy.extend_from_slice(data);
            });
            match waited {
                Ok(()) => missed = 0,
                Err(e) if e.kind() == ErrorKind::Timeout => {
                    report.timeouts += 1;
                    missed += 1;
                    if settings.frames.is_some() && missed >= GIVE_UP {
                        return Err(Error::timeout(format!(
                            "no frame came in {GIVE_UP} waits of {WAIT_MS} ms in a row, after {} \
                             frames: the camera has stopped sending",
                            arrivals.len()
                        )));
                    }
                    continue;
                }
                Err(e) => return Err(e),
            }
            let Some(frame) = info else {
                return Err(Error::hardware("the SDK's wait succeeded without a frame"));
            };
            let came = Instant::now();
            arrivals.push(came.duration_since(start).as_secs_f64());
            report.size = (frame.width, frame.height);
            report.bytes += copy.len() as u64;
            if settings.format == Format::Raw {
                let (w, h) = (usize::from(frame.width), usize::from(frame.height));
                let bytes = usize::from(frame.element_bytes.max(1));
                if copy.len() < w * h * bytes {
                    return Err(Error::hardware(format!(
                        "a frame of {w} × {h} at {bytes} bytes came with {} bytes",
                        copy.len()
                    )));
                }
                let sites = measure::sites(&copy, w, h, bytes, Mosaic::Rggb, STRIDE);
                report.sites.get_or_insert(sites);
                report.broken += usize::from(measure::broken(sites, full));
                if let Some(share) = measure::green_share(sites, full) {
                    let lowest = report.lowest_green.get_or_insert(share);
                    *lowest = lowest.min(share);
                }
            }
            report.work_ms = report.work_ms.max(came.elapsed().as_secs_f64() * 1e3);
        }
        Ok(())
    })?;
    report.intervals = measure::intervals(&arrivals);
    Ok(report)
}

/// Where a mode's frame shows the checkerboard's edges.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    /// The mode.
    pub mode: i32,
    /// Its frames' size.
    pub size: (u16, u16),
    /// Where edges cross each row at [`LINES`], as fractions of the width.
    pub across: Vec<Vec<f64>>,
    /// Where edges cross each column at [`LINES`], as fractions of the height.
    pub down: Vec<Vec<f64>>,
}

impl Field {
    /// How far its edges sit from `reference`'s, across and down together: under
    /// [`SAME_FIELD`], the same field.
    pub fn shift(&self, reference: &Field) -> Option<f64> {
        let lines: Vec<Vec<f64>> = self.across.iter().chain(&self.down).cloned().collect();
        let theirs: Vec<Vec<f64>> = reference
            .across
            .iter()
            .chain(&reference.down)
            .cloned()
            .collect();
        measure::shift(&lines, &theirs)
    }
}

/// Edges within this share of the frame of mode 0's, at their median, are mode 0's field: a
/// crop of a twentieth moves an edge a fifth of the frame from its centre by 1%.
pub const SAME_FIELD: f64 = 0.005;

/// The checkerboard's edges in each mode, from one raw 16-bit frame of each at
/// `exposure_ms`, auto exposure off: 16 bits, as mode 1 at 8 bits may lose its green, and
/// raw, its cells summed, so each colour counts. The camera is left in the last mode.
pub fn field(sdk: &dyn Sdk, camera: Handle, exposure_ms: f64) -> Result<Vec<Field>> {
    let mut fields = Vec::new();
    for mode in MODES {
        let settings = Settings {
            mode,
            bits: 16,
            format: Format::Raw,
            exposure_ms,
            ..Settings::default()
        };
        set(sdk, camera, &settings)?;
        let mut data = Vec::new();
        let mut info = None;
        capturing(sdk, camera, Format::Raw, || {
            // The first frames after a change of mode may be the old mode's, or half-set.
            for _ in 0..5 {
                sdk.wait(camera, WAIT_MS * 3, &mut |_, _| {})?;
            }
            sdk.wait(camera, WAIT_MS * 3, &mut |frame, samples| {
                info = Some(frame);
                data.extend_from_slice(samples);
            })
        })?;
        let Some(frame) = info else {
            return Err(Error::hardware("the SDK's wait succeeded without a frame"));
        };
        let (w, h) = (usize::from(frame.width), usize::from(frame.height));
        let bytes = usize::from(frame.element_bytes.max(1));
        if data.len() < w * h * bytes || w % 2 == 1 || h % 2 == 1 {
            return Err(Error::hardware(format!(
                "a raw frame of {w} × {h} at {bytes} bytes came with {} bytes",
                data.len()
            )));
        }
        let mut field = Field {
            mode,
            size: (frame.width, frame.height),
            across: Vec::new(),
            down: Vec::new(),
        };
        for at in LINES {
            let value = measure::raw(&data, w, bytes);
            let (across, down) = measure::profiles(value, w, h, at, 16);
            field.across.push(measure::crossings(&across));
            field.down.push(measure::crossings(&down));
        }
        fields.push(field);
    }
    Ok(fields)
}

#[cfg(test)]
mod tests;
