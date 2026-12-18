//! The probe's measures, on what any camera gives: the intervals between frames, and the
//! sites of a raw frame's mosaic. Kept apart from the SDK, so they are tested on made-up data.
//!
//! - **Intervals:** the camera gives no timestamps, and the SDK's frame index stays 0, so a
//!   dropped frame is found by its interval: a gap is an interval over [`GAP`] times the median,
//!   and stands for the frames that would have fitted in it.
//! - **Broken frames:** on Windows, in mode 1 at 8 bits, some frames came with their green
//!   sites missing (OScope's `hardware.md`). A frame is broken when its green sites' mean is
//!   under [`BROKEN`] of its red and blue sites' mean.
//! - **The field:** where a checkerboard's edges cross a frame's middle row and column, as
//!   fractions of its width and height, so a mode that crops as well as bins is known: its
//!   edges sit elsewhere than mode 0's.
//! - **A stream's tally** (P5.03b′): what a driver's stream gave, its frames and what it said,
//!   [`Tally`]: the camera's rate by its frames' numbers, and its drops by their reasons.

use tetera_core::FrameMeta;
use tetera_hal::camera::{CameraEvent, DropReason};

/// An interval over this many medians is a gap.
pub const GAP: f64 = 1.5;
/// A frame whose green sites' mean is under this share of its red and blue sites' is broken.
pub const BROKEN: f64 = 0.25;
/// Red and blue sites' mean under this share of the samples' range says too little light to
/// tell a broken frame from a dark one.
const DARK: f64 = 0.02;

/// The intervals between frames, summarised.
#[derive(Debug, Clone, PartialEq)]
pub struct Intervals {
    /// The frames that came.
    pub frames: usize,
    /// From the first frame to the last, in seconds.
    pub seconds: f64,
    /// Frames a second over that time.
    pub rate: f64,
    /// The intervals' median, in milliseconds.
    pub median_ms: f64,
    /// Their 99th percentile, nearest rank.
    pub p99_ms: f64,
    /// The longest.
    pub max_ms: f64,
    /// Intervals over [`GAP`] medians.
    pub gaps: usize,
    /// The frames those gaps stand for: each gap's interval in medians, rounded, less one.
    pub missed: usize,
}

/// The intervals between frames that came at `arrivals`, in seconds from any start, in order;
/// `None` for fewer than two.
pub fn intervals(arrivals: &[f64]) -> Option<Intervals> {
    if arrivals.len() < 2 {
        return None;
    }
    let mut each: Vec<f64> = arrivals.windows(2).map(|w| w[1] - w[0]).collect();
    each.sort_by(f64::total_cmp);
    let seconds = arrivals[arrivals.len() - 1] - arrivals[0];
    let median = median(&each);
    let gaps: Vec<f64> = each.iter().copied().filter(|&i| i > GAP * median).collect();
    let missed = gaps
        .iter()
        .map(|&gap| ((gap / median).round() as usize).saturating_sub(1).max(1))
        .sum();
    Some(Intervals {
        frames: arrivals.len(),
        seconds,
        rate: if seconds > 0.0 {
            (arrivals.len() - 1) as f64 / seconds
        } else {
            0.0
        },
        median_ms: median * 1e3,
        p99_ms: percentile(&each, 99.0) * 1e3,
        max_ms: each[each.len() - 1] * 1e3,
        gaps: gaps.len(),
        missed,
    })
}

/// The median of sorted `values`.
fn median(values: &[f64]) -> f64 {
    let n = values.len();
    if n % 2 == 1 {
        values[n / 2]
    } else {
        (values[n / 2 - 1] + values[n / 2]) / 2.0
    }
}

/// The `p`th percentile of sorted `values`, by nearest rank.
fn percentile(sorted: &[f64], p: f64) -> f64 {
    let rank = (p / 100.0 * sorted.len() as f64).ceil() as usize;
    sorted[rank.clamp(1, sorted.len()) - 1]
}

/// A raw frame's mosaic: which sites of each 2 × 2 cell are which colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mosaic {
    /// Red at the top left, blue at the bottom right: the MIChrome 20's, as the SDK gives it.
    Rggb,
    /// Blue at the top left, red at the bottom right.
    Bggr,
}

/// The mean of each colour's sites, on a raw frame's mosaic.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sites {
    /// The red sites'.
    pub red: f64,
    /// Both green sites', together.
    pub green: f64,
    /// The blue sites'.
    pub blue: f64,
}

/// The mean of each colour's sites in a raw frame of `width` × `height` samples of `bytes`
/// each (1, or 2 little-endian), from every `stride`th row of cells.
pub fn sites(
    data: &[u8],
    width: usize,
    height: usize,
    bytes: usize,
    mosaic: Mosaic,
    stride: usize,
) -> Sites {
    let sample = |i: usize| -> f64 {
        if bytes == 2 {
            f64::from(u16::from_le_bytes([data[2 * i], data[2 * i + 1]]))
        } else {
            f64::from(data[i])
        }
    };
    let mut sums = [0.0; 4];
    let mut cells = 0usize;
    for y in (0..height / 2 * 2).step_by(2 * stride.max(1)) {
        for x in (0..width / 2 * 2).step_by(2) {
            let top = y * width + x;
            let bottom = top + width;
            sums[0] += sample(top);
            sums[1] += sample(top + 1);
            sums[2] += sample(bottom);
            sums[3] += sample(bottom + 1);
            cells += 1;
        }
    }
    let mean = |k: usize| {
        if cells == 0 {
            0.0
        } else {
            sums[k] / cells as f64
        }
    };
    let (red, blue) = match mosaic {
        Mosaic::Rggb => (mean(0), mean(3)),
        Mosaic::Bggr => (mean(3), mean(0)),
    };
    Sites {
        red,
        green: (mean(1) + mean(2)) / 2.0,
        blue,
    }
}

/// Its green sites' mean as a share of its red and blue sites', when they have light enough
/// to tell, among samples up to `full`.
pub fn green_share(sites: Sites, full: f64) -> Option<f64> {
    let others = (sites.red + sites.blue) / 2.0;
    (others > DARK * full).then(|| sites.green / others)
}

/// Whether a frame with these sites, of samples up to `full`, came with its green missing.
pub fn broken(sites: Sites, full: f64) -> bool {
    green_share(sites, full).is_some_and(|share| share < BROKEN)
}

/// Crossings closer than this share of a profile are one edge, chattering about the level with
/// the noise.
pub const MERGE: f64 = 0.01;

/// Where a profile crosses halfway between its darkest and brightest tenths, as fractions of
/// its length, each found between two samples by straight lines; crossings within [`MERGE`] of
/// the one before are one edge, at their mean.
pub fn crossings(profile: &[f64]) -> Vec<f64> {
    if profile.len() < 2 {
        return Vec::new();
    }
    let mut sorted = profile.to_vec();
    sorted.sort_by(f64::total_cmp);
    let level = (percentile(&sorted, 10.0) + percentile(&sorted, 90.0)) / 2.0;
    let last = (profile.len() - 1) as f64;
    let mut edges: Vec<Vec<f64>> = Vec::new();
    for (i, w) in profile.windows(2).enumerate() {
        if (w[0] < level) == (w[1] < level) {
            continue;
        }
        let at = (i as f64 + (level - w[0]) / (w[1] - w[0])) / last;
        match edges.last_mut() {
            Some(edge) if at - edge[edge.len() - 1] < MERGE => edge.push(at),
            _ => edges.push(vec![at]),
        }
    }
    edges
        .iter()
        .map(|edge| edge.iter().sum::<f64>() / edge.len() as f64)
        .collect()
}

/// How far a frame's edges sit from a reference's, line by line: for each edge, the distance
/// to the nearest of the reference's on the same line, and the median of those, as a fraction
/// of the frame; `None` when no line has edges in both.
pub fn shift(lines: &[Vec<f64>], reference: &[Vec<f64>]) -> Option<f64> {
    let mut distances: Vec<f64> = lines
        .iter()
        .zip(reference)
        .flat_map(|(edges, theirs)| {
            edges.iter().filter_map(|&at| {
                theirs
                    .iter()
                    .map(|&t| (at - t).abs())
                    .min_by(f64::total_cmp)
            })
        })
        .collect();
    if distances.is_empty() {
        return None;
    }
    distances.sort_by(f64::total_cmp);
    Some(median(&distances))
}

/// A frame's brightness at a pixel, for its [`profiles`]: an RGB frame's three samples, summed.
pub fn rgb(data: &[u8], width: usize) -> impl Fn(usize, usize) -> f64 + '_ {
    move |x, y| {
        let i = 3 * (y * width + x);
        f64::from(data[i]) + f64::from(data[i + 1]) + f64::from(data[i + 2])
    }
}

/// A raw frame's brightness at a pixel: its mosaic's 2 × 2 cell, summed, so each colour counts
/// once whichever site the pixel is; samples of `bytes`, 1 or 2 little-endian.
pub fn raw(data: &[u8], width: usize, bytes: usize) -> impl Fn(usize, usize) -> f64 + '_ {
    let sample = move |x: usize, y: usize| {
        let i = y * width + x;
        if bytes == 2 {
            f64::from(u16::from_le_bytes([data[2 * i], data[2 * i + 1]]))
        } else {
            f64::from(data[i])
        }
    };
    move |x, y| {
        let (x, y) = (x & !1, y & !1);
        sample(x, y) + sample(x + 1, y) + sample(x, y + 1) + sample(x + 1, y + 1)
    }
}

/// A frame's row and column at `at` of its height and width, each averaged over a band of
/// `band` lines, from its brightness at each pixel: the profiles whose [`crossings`] place a
/// checkerboard's edges. `width` and `height` are even for a raw frame's.
pub fn profiles(
    value: impl Fn(usize, usize) -> f64,
    width: usize,
    height: usize,
    at: f64,
    band: usize,
) -> (Vec<f64>, Vec<f64>) {
    let line = |size: usize| {
        let middle = (size.saturating_sub(1) as f64 * at).round() as usize;
        middle.saturating_sub(band / 2)..(middle + band / 2 + 1).min(size)
    };
    let (rows, columns) = (line(height), line(width));
    let across = (0..width)
        .map(|x| rows.clone().map(|y| value(x, y)).sum::<f64>() / rows.len() as f64)
        .collect();
    let down = (0..height)
        .map(|y| columns.clone().map(|x| value(x, y)).sum::<f64>() / columns.len() as f64)
        .collect();
    (across, down)
}

/// What a stream gave: its frames, by their numbers and times, and what it said meanwhile.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Tally {
    /// The frames delivered.
    pub frames: u64,
    /// The first and last delivered: each one's number, and its exposure's end in seconds.
    first: Option<(u64, f64)>,
    last: Option<(u64, f64)>,
    /// When each delivered frame's exposure ended, in seconds.
    pub ends: Vec<f64>,
    /// Gaps said, and the frames they missed.
    pub gaps: u64,
    /// Frames the camera missed.
    pub missed: u64,
    /// Frames dropped broken.
    pub broken: u64,
    /// Frames dropped for want of a free buffer.
    pub no_buffer: u64,
    /// Frames dropped as not configured.
    pub malformed: u64,
    /// The errors it said.
    pub errors: Vec<String>,
}

impl Tally {
    /// A frame delivered.
    pub fn frame(&mut self, meta: &FrameMeta) {
        let end = meta.exposure_end.as_duration().as_secs_f64();
        self.frames += 1;
        self.first.get_or_insert((meta.seq, end));
        self.last = Some((meta.seq, end));
        self.ends.push(end);
    }

    /// Something it said.
    pub fn event(&mut self, event: &CameraEvent) {
        match *event {
            CameraEvent::Dropped { count, reason } => match reason {
                DropReason::Missed => {
                    self.gaps += 1;
                    self.missed += count;
                }
                DropReason::Broken => self.broken += count,
                DropReason::NoBuffer => self.no_buffer += count,
                DropReason::Malformed => self.malformed += count,
            },
            CameraEvent::Error { ref message, .. } => self.errors.push(message.clone()),
            _ => {}
        }
    }

    /// The camera's rate, frames a second: the frames it made, by their numbers, delivered or
    /// not, from the first delivered to the last, over the time between their exposures' ends.
    pub fn rate(&self) -> Option<f64> {
        let ((first, from), (last, to)) = (self.first?, self.last?);
        (last > first && to > from).then(|| (last - first) as f64 / (to - from))
    }

    /// From the first delivered frame's exposure's end to the last's, in seconds.
    pub fn seconds(&self) -> f64 {
        match (self.first, self.last) {
            (Some((_, from)), Some((_, to))) => to - from,
            _ => 0.0,
        }
    }
}

#[cfg(test)]
mod tests;
