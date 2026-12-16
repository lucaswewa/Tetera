//! The probe (P5.01b): a camera's frames in one mode, for a time, each copied out of the
//! SDK's buffer as a driver would, and measured: their rate, the gaps between them, and those
//! that came broken; and the field each mode sees.

use crate::measure::{self, Intervals, Mosaic, Sites};
use crate::sdk::{Device, Format, capability, property};
use std::fmt;
use std::time::{Duration, Instant};
use tetera_core::{Error, ErrorKind, Result};

/// The modes the MIChrome 20's SDK offers, by `TUIDC_RESOLUTION`.
pub const MODES: [i32; 3] = [0, 1, 2];
/// How long a probe waits for a frame before counting a timeout.
const WAIT_MS: i32 = 1_000;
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
        write!(
            f,
            "mode {} ({} × {}), {} bits {format}, {:.0} s at {} ms: ",
            s.mode,
            self.size.0,
            self.size.1,
            s.bits,
            s.duration.as_secs_f64(),
            s.exposure_ms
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

/// Sets the camera for `settings`: its mode, depth and exposure, auto exposure off.
fn set(device: &mut Device<'_>, settings: &Settings) -> Result<()> {
    device.set_capability(capability::RESOLUTION, settings.mode)?;
    device.set_capability(capability::BIT_DEPTH, i32::from(settings.bits))?;
    device.set_capability(capability::AUTO_EXPOSURE, 0)?;
    device.set_property(property::EXPOSURE_MS, settings.exposure_ms)
}

/// Runs a probe on an open camera.
pub fn run(device: &mut Device<'_>, settings: &Settings) -> Result<Report> {
    set(device, settings)?;
    let full = if settings.bits > 8 { 65_535.0 } else { 255.0 };
    let mut capture = device.start(settings.format)?;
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
    while start.elapsed() < settings.duration {
        let frame = match capture.wait(WAIT_MS) {
            Ok(frame) => frame,
            Err(e) if e.kind() == ErrorKind::Timeout => {
                report.timeouts += 1;
                continue;
            }
            Err(e) => return Err(e),
        };
        let came = Instant::now();
        arrivals.push(came.duration_since(start).as_secs_f64());
        copy.clear();
        copy.extend_from_slice(frame.data);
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
    drop(capture);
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
pub fn field(device: &mut Device<'_>, exposure_ms: f64) -> Result<Vec<Field>> {
    let mut fields = Vec::new();
    for mode in MODES {
        let settings = Settings {
            mode,
            bits: 16,
            format: Format::Raw,
            exposure_ms,
            ..Settings::default()
        };
        set(device, &settings)?;
        let mut capture = device.start(Format::Raw)?;
        // The first frames after a change of mode may be the old mode's, or half-set.
        for _ in 0..5 {
            capture.wait(WAIT_MS * 3)?;
        }
        let frame = capture.wait(WAIT_MS * 3)?;
        let (w, h) = (usize::from(frame.width), usize::from(frame.height));
        let bytes = usize::from(frame.element_bytes.max(1));
        if frame.data.len() < w * h * bytes || w % 2 == 1 || h % 2 == 1 {
            return Err(Error::hardware(format!(
                "a raw frame of {w} × {h} at {bytes} bytes came with {} bytes",
                frame.data.len()
            )));
        }
        let mut field = Field {
            mode,
            size: (frame.width, frame.height),
            across: Vec::new(),
            down: Vec::new(),
        };
        for at in LINES {
            let value = measure::raw(frame.data, w, bytes);
            let (across, down) = measure::profiles(value, w, h, at, 16);
            field.across.push(measure::crossings(&across));
            field.down.push(measure::crossings(&down));
        }
        fields.push(field);
    }
    Ok(fields)
}
