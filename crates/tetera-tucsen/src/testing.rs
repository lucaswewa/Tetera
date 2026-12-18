//! What the crate's tests share.

use crate::capabilities::ROWS_A_FRAME;
use crate::sdk::{
    CapabilityRange, Format, FrameInfo, Handle, PropertyRange, Roi, Sdk, UsbAddress,
    capability as c, property as p,
};
use crate::settings::Knob;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;
use tetera_core::{Error, ErrorKind, ManualClock, Result, UtcTime};

/// A folder of the test's own, removed when it drops.
pub struct Scratch(pub PathBuf);

impl Scratch {
    pub fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir =
            std::env::temp_dir().join(format!("tetera-tucsen-test-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    pub fn file(&self, name: &str, text: &str) -> PathBuf {
        let path = self.0.join(name);
        std::fs::write(&path, text).unwrap();
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A made-up MIChrome 20, as P5.03a′'s survey read the real one: the capabilities and
/// properties it offers, their ranges and defaults, the exposure's by mode and depth, and
/// values that change as they are set. As P5.03a‴'s survey read it: the exposure rounded to
/// the nearest row's time, and kept in ms, so rounded, when the mode or depth changes; the gain
/// cut to its step; the ROI turned off by a change of mode, read as the whole frame when off,
/// and its left edge and width rounded down to even and cut to the frame. Its frames (P5.03b)
/// are checkerboards of the region read out, lent [`PACE`] apart, each a frame's time on its
/// clock after the last; its waits hold when a test says, until the kit's abort.
pub struct Made {
    state: Mutex<State>,
    /// Its frames.
    pub frames: Frames,
    /// How many cameras it finds.
    pub cameras: u32,
    /// A setting that takes no value: set, it reads as before.
    pub stuck: Option<Knob>,
    /// A setting the SDK refuses to set, as the real one refuses flat-field correction.
    pub refused: Option<Knob>,
    /// A setting whose range can't be read, other than as not offered.
    pub broken: Option<Knob>,
    /// Added to one property as it is read, as the SDK rounds to its step.
    pub skew: Option<(Knob, f64)>,
    /// A mode named otherwise than by its size.
    pub named: Option<(i32, &'static str)>,
    /// The readout slowed, as the SDK slows it for a slower USB link: every row's time, and so
    /// the exposure's whole range, this many times the full readout's.
    pub slowed: Option<f64>,
}

#[derive(Default)]
struct State {
    capabilities: BTreeMap<i32, (CapabilityRange, i32)>,
    properties: BTreeMap<(i32, i32), (PropertyRange, f64)>,
    roi: Roi,
    open: bool,
    /// Each setting set, with its value.
    sets: Vec<(Knob, f64)>,
    /// A setting stuck since a test said, as [`Made::stuck`] from the start.
    stuck: Option<Knob>,
    closes: u32,
    /// Unplugged, its device gone.
    unplugged: bool,
    /// Unplugged since the SDK last restarted: it doesn't open.
    stale: bool,
    /// How many times it was plugged in again.
    plugs: u32,
    /// The cameras the SDK found when it last restarted, if it has.
    found: Option<u32>,
    restarts: u32,
    /// Restarts refused from now, as by an SDK that doesn't initialise again.
    refused_restarts: u32,
    /// Another model plugged in in its place.
    another: bool,
}

/// The made-up camera's frames: a capture's, each on its clock.
pub struct Frames {
    capture: Mutex<Capture>,
    changed: Condvar,
    /// The clock its frames come on, moved on by a frame's time as each comes.
    pub clock: Arc<ManualClock>,
}

#[derive(Default)]
struct Capture {
    running: bool,
    channels: u8,
    /// A wait in progress, which an abort ends.
    waiting: bool,
    aborted: bool,
    /// Aborts asked for, a wait in progress or not.
    aborts: usize,
    /// Waits hold, as for an exposure that doesn't end, until released or aborted.
    held: bool,
    /// Waits hold until aborted, the camera unplugged under its capture.
    dead: bool,
    lent: u64,
    /// The call refused from now on, as by a camera gone.
    fails: Option<&'static str>,
    /// Frames lent otherwise than configured.
    wrong: Option<Wrong>,
    /// The next wait times out, as the kit's would if it kept its timeout.
    time_out: bool,
    /// Frames the camera misses before the next it lends, its clock moved on by them.
    skip: u32,
    /// What its frames show, from now on, if not the checkerboard.
    shows: Option<Shows>,
    patterns: Vec<(FrameInfo, [Arc<Vec<u8>>; 2])>,
}

/// How the made-up camera's frames can come otherwise than configured, each in one way alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wrong {
    /// Half as wide, its samples as many as configured.
    Width,
    /// Half as high, its samples as many as configured.
    Height,
    /// Of 2 bytes a sample at 8 bits, its samples as configured.
    Bytes,
    /// Of 3 channels, its samples as configured.
    Channels,
    /// Its sizes as configured, a row of samples short.
    Short,
}

/// What the made-up camera's frames can show, other than the checkerboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shows {
    /// The checkerboard, its green sites missing, as the MIChrome 20's can be in mode 1 at
    /// 8 bits.
    Broken,
    /// Near black, its green sites at 0 and the rest at 1% of the full scale: too dark to tell
    /// a broken frame by.
    Dark,
    /// The checkerboard, its green sites missing but in its first row of cells.
    PartlyBroken,
}

/// The host's time between the made-up camera's frames, so its stream doesn't spin.
pub const PACE: Duration = Duration::from_millis(1);

/// A raw RGGB frame of `info`'s sizes, its samples `data`'s, made to show `what`.
fn showing(info: &FrameInfo, data: &[u8], what: Shows) -> Vec<u8> {
    let (width, bytes) = (usize::from(info.width), usize::from(info.element_bytes));
    let full: u32 = if bytes == 2 { 65_535 } else { 255 };
    let mut out = data.to_vec();
    for (i, sample) in out.chunks_exact_mut(bytes).enumerate() {
        let (x, y) = (i % width, i / width);
        let green = (x + y) % 2 == 1;
        let value = match (what, green) {
            (Shows::PartlyBroken, true) if y < 2 => continue,
            (_, true) => 0,
            (Shows::Broken | Shows::PartlyBroken, false) => continue,
            (Shows::Dark, false) => full / 100,
        };
        if bytes == 2 {
            sample.copy_from_slice(&(value as u16).to_le_bytes());
        } else {
            sample[0] = value as u8;
        }
    }
    out
}

/// The exposure's range, in each mode at 8 bits and then 16: its least, its most and its
/// default, in ms; its step is its least.
const EXPOSURES: [[(f64, f64, f64); 3]; 2] = [
    [
        (0.018444444649503566, 19340.106903076172, 15.308888718485832),
        (0.005027777833674918, 5271.926731109619, 4.173055509105325),
        (0.003944444488297449, 4135.986717224121, 3.2738888524472713),
    ],
    [
        (0.03688888929900713, 38680.213806152344, 30.617777436971664),
        (0.010055555667349836, 10543.853462219238, 8.34611101821065),
        (0.007888888976594899, 8271.973434448242, 6.547777704894543),
    ],
];

/// Each mode's size.
pub const MADE_SIZES: [(i32, i32); 3] = [(5472, 3648), (2736, 1824), (1824, 1216)];

impl Made {
    /// As the real one opens from a new configuration folder: each setting at its default.
    pub fn michrome() -> Self {
        let capability = |id, min, max, default, step| {
            let range = CapabilityRange {
                id,
                min,
                max,
                default,
                step,
            };
            (id, (range, default))
        };
        let capabilities = [
            capability(c::RESOLUTION, 0, 2, 0, 1),
            capability(c::PIXEL_CLOCK, 0, 0, 0, 1),
            capability(c::BIT_DEPTH, 8, 16, 8, 8),
            capability(c::AUTO_EXPOSURE, 0, 1, 1, 1),
            capability(c::FLIP_HORIZONTAL, 0, 1, 0, 1),
            capability(c::FLIP_VERTICAL, 0, 1, 0, 1),
            capability(c::AUTO_WHITE_BALANCE, 0, 2, 2, 0),
            capability(c::AUTO_LEVELS, 0, 3, 0, 1),
            capability(c::HISTOGRAM, 0, 1, 0, 1),
            capability(c::CHANNELS, 0, 3, 0, 1),
            capability(c::FLAT_FIELD, 0, 3, 0, 1),
            capability(c::VERTICAL_CORRECTION, 0, 1, 0, 1),
            capability(c::MONOCHROME, 0, 1, 0, 1),
            capability(c::BLACK_BALANCE, 0, 1, 0, 0),
            capability(c::CAMERAS_AT_ONCE, 1, 4, 1, 1),
            capability(c::POWER_FREQUENCY, 0, 1, 0, 1),
            capability(c::ROTATE_RIGHT, 0, 1, 0, 1),
            capability(c::ROTATE_LEFT, 0, 1, 0, 1),
            capability(c::NEGATIVE, 0, 1, 0, 1),
            capability(c::HDR, 0, 1, 0, 1),
            capability(c::LED, 0, 1, 1, 1),
            capability(c::BLACK_LEVEL_OFFSET, 0, 3, 0, 1),
            capability(c::AUTO_EXPOSURE_MODE, 0, 3, 0, 1),
            capability(c::BINNING_SUM, 1, 4, 1, 1),
            capability(c::TRIGGER_OUT, 0, 1, 0, 1),
            capability(c::AUTO_EXPOSURE_TYPE, 0, 2, 0, 1),
        ];
        let property = |id, channel, min, max, default, step| {
            let range = PropertyRange {
                id,
                channel,
                min,
                max,
                default,
                step,
            };
            ((id, channel), (range, default))
        };
        let properties = [
            property(p::GAIN, 0, 0.0, 240.0, 30.0, 1.0),
            property(p::BRIGHTNESS, 0, 10.0, 245.0, 128.0, 1.0),
            property(p::SHARPNESS, 0, 0.0, 160.0, 25.0, 1.0),
            property(p::GAMMA, 0, 64.0, 255.0, 210.0, 1.0),
            property(p::CONTRAST, 0, 0.0, 63.0, 33.0, 1.0),
            property(p::LEFT_LEVELS, 0, 0.0, 254.0, 0.0, 1.0),
            property(p::RIGHT_LEVELS, 0, 1.0, 255.0, 255.0, 1.0),
            // At 16 bits, the levels' range is 16 bits' (`levels`).
            property(p::CHANNEL_GAIN, 0, 0.0, 1366.0, 256.0, 1.0),
            property(p::CHANNEL_GAIN, 1, 0.0, 1366.0, 516.0, 1.0),
            property(p::CHANNEL_GAIN, 2, 0.0, 1366.0, 256.0, 1.0),
            property(p::CHANNEL_GAIN, 3, 0.0, 1366.0, 465.0, 1.0),
            property(p::SATURATION, 0, 0.0, 255.0, 64.0, 1.0),
            property(p::COLOUR_TEMPERATURE, 0, 0.0, 130.0, 45.0, 1.0),
            property(p::DEFECT_LEVEL, 0, 0.0, 3.0, 0.0, 1.0),
            property(p::POWER_FREQUENCY, 0, 50.0, 60.0, 50.0, 10.0),
            property(p::HUE, 0, 0.0, 360.0, 180.0, 1.0),
            property(p::LIGHT, 0, 0.0, 255.0, 64.0, 1.0),
            property(p::EXPOSURE_MAX, 0, 1.0, 500.0, 350.0, 1.0),
            property(p::GAIN_MAX, 0, 1.0, 240.0, 240.0, 1.0),
            property(p::AUTO_LEVELS_IGNORED, 0, 0.0, 4990.0, 10.0, 10.0),
        ];
        let made = Made {
            frames: Frames {
                capture: Mutex::new(Capture::default()),
                changed: Condvar::new(),
                clock: Arc::new(ManualClock::new(UtcTime::from_unix_nanos(0))),
            },
            state: Mutex::new(State {
                capabilities: capabilities.into_iter().collect(),
                properties: properties.into_iter().collect(),
                roi: Roi {
                    enabled: 0,
                    x: 0,
                    y: 0,
                    width: 5472,
                    height: 3648,
                },
                ..State::default()
            }),
            cameras: 1,
            stuck: None,
            refused: Some(Knob::Capability(c::FLAT_FIELD)),
            broken: None,
            skew: None,
            named: None,
            slowed: None,
        };
        let exposure = made.exposure_range(0, 8).2;
        made.state()
            .properties
            .insert((p::EXPOSURE_MS, 0), (PropertyRange::default(), exposure));
        made
    }

    /// As another program might leave it, and the SDK put it back: in mode 2, mirrored, at
    /// gamma 200, red's gain 700, sharpness 60, gain 100, and a region read out.
    pub fn left() -> Self {
        let made = Made::michrome();
        leave(&mut made.state());
        made
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }

    fn capture(&self) -> MutexGuard<'_, Capture> {
        self.frames.capture.lock().unwrap()
    }

    /// Its waits hold from now, as for an exposure that doesn't end, until [`Made::release`]
    /// or an abort.
    pub fn hold(&self) {
        self.capture().held = true;
    }

    /// Unplugged, as by `usbipd detach` (P5.03c): its frames stop, its waits holding until
    /// aborted, and it has no device; its old handle's calls answer as the kit's do, and it
    /// opens again only once plugged in and the SDK restarted, which finds it no sooner.
    pub fn unplug(&self) {
        let mut state = self.state();
        state.unplugged = true;
        state.stale = true;
        drop(state);
        self.capture().dead = true;
        self.frames.changed.notify_all();
    }

    /// Plugged in again, at another address, set as another program might leave it
    /// ([`Made::left`]).
    pub fn plug(&self) {
        let mut state = self.state();
        state.unplugged = false;
        state.plugs += 1;
        leave(&mut state);
    }

    /// Plugged in again, as [`Made::plug`], another model in its place.
    pub fn plug_another(&self) {
        self.plug();
        self.state().another = true;
    }

    /// The next `restarts` restarts refused, as by an SDK that doesn't initialise again.
    pub fn refuse_restarts(&self, restarts: u32) {
        self.state().refused_restarts = restarts;
    }

    /// How many times the SDK restarted.
    pub fn restarts(&self) -> u32 {
        self.state().restarts
    }

    /// How many frames it has lent.
    pub fn lent(&self) -> u64 {
        self.capture().lent
    }

    /// Its waits lend frames again.
    pub fn release(&self) {
        self.capture().held = false;
        self.frames.changed.notify_all();
    }

    /// `call`, `start`, `wait` or `stop`, refused from now on, as by a camera gone.
    pub fn fail(&self, call: &'static str) {
        self.capture().fails = Some(call);
        self.frames.changed.notify_all();
    }

    /// Its frames lent otherwise than configured, `how`, from now on.
    pub fn go_wrong(&self, how: Wrong) {
        self.capture().wrong = Some(how);
    }

    /// Its next wait timed out, as the kit's would if it kept its timeout.
    pub fn time_out(&self) {
        self.capture().time_out = true;
    }

    /// `frames` missed before its next frame, its clock moved on by their time.
    pub fn skip(&self, frames: u32) {
        self.capture().skip = frames;
    }

    /// Its frames showing `what` from now on, or the checkerboard again for `None`.
    pub fn show(&self, what: Option<Shows>) {
        self.capture().shows = what;
    }

    /// The aborts asked for, a wait in progress or not.
    pub fn aborts(&self) -> usize {
        self.capture().aborts
    }

    /// Whether a wait is in progress.
    pub fn waiting(&self) -> bool {
        self.capture().waiting
    }

    /// Whether its capture runs.
    pub fn capturing(&self) -> bool {
        self.capture().running
    }

    /// The next frame's sizes, as set now.
    fn frame_info(&self, channels: u8) -> FrameInfo {
        let state = self.state();
        let bits = state.capabilities[&c::BIT_DEPTH].1;
        let bytes: u8 = if bits > 8 { 2 } else { 1 };
        let (width, height) = (state.roi.width as u16, state.roi.height as u16);
        let element_bytes = if channels == 1 { bytes } else { 1 };
        FrameInfo {
            width,
            height,
            depth: if element_bytes == 2 { 2 } else { 0 },
            channels,
            element_bytes,
            index: 0,
            size: u32::from(width)
                * u32::from(height)
                * u32::from(channels)
                * u32::from(element_bytes),
        }
    }

    /// A checkerboard of `info`'s sizes, drawn once for each.
    fn pattern(&self, info: FrameInfo, odd: bool) -> Arc<Vec<u8>> {
        let mut capture = self.capture();
        if let Some((_, drawn)) = capture.patterns.iter().find(|(i, _)| *i == info) {
            return drawn[usize::from(odd)].clone();
        }
        let drawn = [false, true].map(|odd| Arc::new(crate::session::pattern(&info, odd)));
        let chosen = drawn[usize::from(odd)].clone();
        capture.patterns.push((info, drawn));
        chosen
    }

    /// A frame's time as set now: its readout's, or its exposure's if longer.
    pub fn frame_time(&self) -> Duration {
        let (mode, bits, exposure) = {
            let state = self.state();
            (
                state.capabilities[&c::RESOLUTION].1,
                state.capabilities[&c::BIT_DEPTH].1,
                state.properties[&(p::EXPOSURE_MS, 0)].1,
            )
        };
        let row = self.exposure_range(mode, bits).0;
        Duration::from_secs_f64((ROWS_A_FRAME * row).max(exposure) / 1e3)
    }

    /// The exposure's range in `mode` at `bits`: least, most and default.
    fn exposure_range(&self, mode: i32, bits: i32) -> (f64, f64, f64) {
        let (least, most, default) = EXPOSURES[usize::from(bits > 8)][mode as usize];
        let slowed = self.slowed.unwrap_or(1.0);
        (least * slowed, most * slowed, default * slowed)
    }

    /// The levels' ranges at `bits`, their values put to those ranges' defaults, as the real
    /// camera's are when its depth changes.
    fn levels(&self, bits: i32) {
        let most = if bits > 8 { 65535.0 } else { 255.0 };
        let mut state = self.state();
        for (id, min, max, default) in [
            (p::LEFT_LEVELS, 0.0, most - 1.0, 0.0),
            (p::RIGHT_LEVELS, 1.0, most, most),
        ] {
            let entry = state.properties.get_mut(&(id, 0)).unwrap();
            entry.0 = PropertyRange {
                min,
                max,
                default,
                ..entry.0
            };
            entry.1 = default;
        }
    }

    /// The exposure kept in ms as the mode or depth changes, rounded to the new row's time
    /// and held within the new range.
    fn exposure_kept(&self, camera: Handle) -> Result<()> {
        let mode = self.state().capabilities[&c::RESOLUTION].1;
        if MADE_SIZES.get(mode as usize).is_none() {
            return Ok(());
        }
        let range = self.property_range(camera, p::EXPOSURE_MS, 0)?;
        let knob = Knob::Property(p::EXPOSURE_MS, 0);
        let Some(was) = self.value(knob) else {
            return Ok(());
        };
        let kept = to_row(was, range.step).clamp(range.min, range.max);
        self.put(knob, kept);
        Ok(())
    }

    /// The ROI now, as a test reads it without the trait.
    pub fn roi_now(&self) -> Roi {
        self.state().roi
    }

    /// Each setting set, in order, with its value.
    pub fn sets(&self) -> Vec<(Knob, f64)> {
        self.state().sets.clone()
    }

    /// How many times it was closed.
    pub fn closes(&self) -> u32 {
        self.state().closes
    }

    /// A setting's value now, as a test reads it without the trait; `None` if not offered.
    pub fn value(&self, knob: Knob) -> Option<f64> {
        let state = self.state();
        match knob {
            Knob::Capability(id) => state.capabilities.get(&id).map(|(_, v)| f64::from(*v)),
            Knob::Property(id, channel) => state.properties.get(&(id, channel)).map(|(_, v)| *v),
            Knob::Roi => Some(f64::from(state.roi.enabled)),
        }
    }

    /// Sets a setting's value without the trait, as another program would.
    pub fn put(&self, knob: Knob, value: f64) {
        let mut state = self.state();
        match knob {
            Knob::Capability(id) => state.capabilities.get_mut(&id).unwrap().1 = value as i32,
            Knob::Property(id, channel) => {
                state.properties.get_mut(&(id, channel)).unwrap().1 = value
            }
            Knob::Roi => state.roi.enabled = value as i32,
        }
    }

    /// Sets a capability's range without the trait: its least, its most and its step.
    pub fn put_capability_range(&self, id: i32, min: i32, max: i32, step: i32) {
        let mut state = self.state();
        let range = &mut state.capabilities.get_mut(&id).unwrap().0;
        (range.min, range.max, range.step) = (min, max, step);
    }

    fn check(&self, camera: Handle) -> Result<()> {
        if self.state().open && camera == Handle(7) {
            Ok(())
        } else {
            Err(Error::invalid_argument(format!("no camera {}", camera.0)))
        }
    }

    fn knob(&self, knob: Knob) -> Result<()> {
        if self.broken == Some(knob) {
            return Err(Error::hardware(format!("{knob:?}'s range broke")));
        }
        Ok(())
    }

    fn setting(&self, knob: Knob, value: f64) -> Result<()> {
        if self.refused == Some(knob) {
            return Err(Error::hardware("the SDK returned 0x80000102, NO_RESOURCE"));
        }
        self.state().sets.push((knob, value));
        if !self.is_stuck(knob) {
            self.put(knob, value);
        }
        Ok(())
    }

    /// Sticks a setting from now on: set, it reads as before.
    pub fn stick(&self, knob: Knob) {
        self.state().stuck = Some(knob);
    }

    fn is_stuck(&self, knob: Knob) -> bool {
        self.stuck == Some(knob) || self.state().stuck == Some(knob)
    }
}

/// `ms` to the nearest row's time; kept as it is if a whole number of rows already, as the
/// real camera's default, 830 rows, reads 829.99998.
fn to_row(ms: f64, row: f64) -> f64 {
    let rows = ms / row;
    if (rows - rows.round()).abs() < 1e-3 {
        ms
    } else {
        rows.round() * row
    }
}

fn not_offered(what: &str) -> Error {
    Error::not_found(format!("{what}: NOT_SUPPORT"))
}

/// The camera as another program might leave it, and the SDK put it back: in mode 2, mirrored,
/// at gamma 200, red's gain 700, sharpness 60, gain 100, and a region read out.
fn leave(state: &mut State) {
    state.capabilities.get_mut(&c::RESOLUTION).unwrap().1 = 2;
    state.capabilities.get_mut(&c::FLIP_HORIZONTAL).unwrap().1 = 1;
    for (key, value) in [
        ((p::GAMMA, 0), 200.0),
        ((p::CHANNEL_GAIN, 1), 700.0),
        ((p::SHARPNESS, 0), 60.0),
        ((p::GAIN, 0), 100.0),
    ] {
        state.properties.get_mut(&key).unwrap().1 = value;
    }
    state.roi = Roi {
        enabled: 1,
        x: 0,
        y: 0,
        width: 912,
        height: 608,
    };
}

impl Sdk for Made {
    fn cameras(&self) -> u32 {
        self.state().found.unwrap_or(self.cameras)
    }

    fn restart(&self) -> Result<u32> {
        let mut state = self.state();
        if state.open {
            return Err(Error::busy(
                "camera 7 is open: the SDK restarts only with none open",
            ));
        }
        if state.refused_restarts > 0 {
            state.refused_restarts -= 1;
            state.found = Some(0);
            return Err(Error::hardware(
                "the SDK's TUCAM_Api_Init returned 0x80000000, FAILURE",
            ));
        }
        let found = if state.unplugged { 0 } else { self.cameras };
        state.found = Some(found);
        state.stale = state.unplugged;
        state.restarts += 1;
        let plugged = !state.unplugged;
        drop(state);
        if plugged {
            self.capture().dead = false;
        }
        Ok(found)
    }

    fn device(&self) -> Option<UsbAddress> {
        let state = self.state();
        (!state.unplugged).then_some(UsbAddress {
            bus: 2,
            address: 3 + state.plugs,
        })
    }

    fn open(&self, index: u32) -> Result<Handle> {
        if index >= self.cameras() {
            return Err(Error::not_found(format!("no camera {index}")));
        }
        let mut state = self.state();
        if state.open {
            return Err(Error::busy("open already"));
        }
        if state.stale {
            return Err(Error::hardware(
                "the SDK's TUCAM_Dev_Open returned 0x80000110, FAILOPEN_CAMERA",
            ));
        }
        state.open = true;
        Ok(Handle(7))
    }

    fn close(&self, camera: Handle) -> Result<()> {
        self.check(camera)?;
        let mut state = self.state();
        state.open = false;
        state.closes += 1;
        Ok(())
    }

    fn info(&self, camera: Handle, id: i32) -> Result<(i32, String)> {
        self.check(camera)?;
        Ok(match id {
            crate::sdk::info::VENDOR => (i32::from(crate::sdk::VENDOR), String::new()),
            crate::sdk::info::PRODUCT if self.state().another => (0xec0c, String::new()),
            crate::sdk::info::PRODUCT => (i32::from(crate::sdk::MICHROME_20), String::new()),
            _ => (0, String::new()),
        })
    }

    fn capability_range(&self, camera: Handle, id: i32) -> Result<CapabilityRange> {
        self.check(camera)?;
        self.knob(Knob::Capability(id))?;
        let state = self.state();
        let (range, _) = state
            .capabilities
            .get(&id)
            .ok_or_else(|| not_offered(&format!("capability {id}")))?;
        Ok(*range)
    }

    fn capability(&self, camera: Handle, id: i32) -> Result<i32> {
        self.check(camera)?;
        let state = self.state();
        let (_, value) = state
            .capabilities
            .get(&id)
            .ok_or_else(|| not_offered(&format!("capability {id}")))?;
        Ok(*value)
    }

    fn set_capability(&self, camera: Handle, id: i32, value: i32) -> Result<()> {
        self.check(camera)?;
        let range = self.capability_range(camera, id)?;
        if value < range.min || value > range.max {
            return Err(Error::invalid_argument(format!(
                "capability {id}: {value} is out of range"
            )));
        }
        self.setting(Knob::Capability(id), f64::from(value))?;
        if !self.is_stuck(Knob::Capability(id)) {
            match id {
                c::BIT_DEPTH => {
                    self.levels(value);
                    self.exposure_kept(camera)?;
                }
                c::RESOLUTION => {
                    let mut state = self.state();
                    let (width, height) = MADE_SIZES
                        .get(value as usize)
                        .copied()
                        .unwrap_or((state.roi.width, state.roi.height));
                    state.roi = Roi {
                        enabled: 0,
                        x: 0,
                        y: 0,
                        width,
                        height,
                    };
                    drop(state);
                    self.exposure_kept(camera)?;
                }
                // As the real camera's: automatic exposure turned off leaves the gain at 0
                // and the exposure at its least.
                c::AUTO_EXPOSURE if value == 0 => {
                    let least = self.property_range(camera, p::EXPOSURE_MS, 0)?.min;
                    self.put(Knob::Property(p::GAIN, 0), 0.0);
                    self.put(Knob::Property(p::EXPOSURE_MS, 0), least);
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn capability_text(&self, camera: Handle, id: i32, value: i32) -> Result<String> {
        self.check(camera)?;
        match (id, MADE_SIZES.get(value as usize)) {
            (c::RESOLUTION, Some(_)) if self.named.is_some_and(|(mode, _)| mode == value) => {
                Ok(self.named.unwrap().1.to_string())
            }
            (c::RESOLUTION, Some((w, h))) => Ok(format!("{w}x{h}")),
            _ => Err(not_offered(&format!("capability {id}'s text"))),
        }
    }

    fn property_range(&self, camera: Handle, id: i32, channel: i32) -> Result<PropertyRange> {
        self.check(camera)?;
        self.knob(Knob::Property(id, channel))?;
        if id == p::EXPOSURE_MS && channel == 0 {
            let state = self.state();
            let mode = state.capabilities[&c::RESOLUTION].1;
            let bits = state.capabilities[&c::BIT_DEPTH].1;
            drop(state);
            let (min, max, default) = self.exposure_range(mode, bits);
            return Ok(PropertyRange {
                id,
                channel,
                min,
                max,
                default,
                step: min,
            });
        }
        let state = self.state();
        let (range, _) = state
            .properties
            .get(&(id, channel))
            .ok_or_else(|| not_offered(&format!("property {id}")))?;
        Ok(*range)
    }

    fn property(&self, camera: Handle, id: i32, channel: i32) -> Result<f64> {
        self.check(camera)?;
        let state = self.state();
        let (_, value) = state
            .properties
            .get(&(id, channel))
            .ok_or_else(|| not_offered(&format!("property {id}")))?;
        let skew = match self.skew {
            Some((knob, by)) if knob == Knob::Property(id, channel) => by,
            _ => 0.0,
        };
        Ok(value + skew)
    }

    fn set_property(&self, camera: Handle, id: i32, channel: i32, value: f64) -> Result<()> {
        self.check(camera)?;
        let range = self.property_range(camera, id, channel)?;
        if value < range.min || value > range.max {
            return Err(Error::invalid_argument(format!(
                "property {id}: {value} is out of range"
            )));
        }
        let value = match (id, channel) {
            // To the nearest row's time; the gain cut to its step.
            (p::EXPOSURE_MS, 0) => to_row(value, range.step),
            (p::GAIN, 0) => range.min + ((value - range.min) / range.step).floor() * range.step,
            _ => value,
        };
        self.setting(Knob::Property(id, channel), value)
    }

    fn roi(&self, camera: Handle) -> Result<Roi> {
        self.check(camera)?;
        Ok(self.state().roi)
    }

    fn set_roi(&self, camera: Handle, roi: Roi) -> Result<()> {
        self.check(camera)?;
        self.setting(Knob::Roi, f64::from(roi.enabled))?;
        if !self.is_stuck(Knob::Roi) {
            let mut state = self.state();
            let mode = state.capabilities[&c::RESOLUTION].1 as usize;
            let (width, height) = MADE_SIZES.get(mode).copied().unwrap_or((5472, 3648));
            state.roi = if roi.enabled == 0 {
                Roi {
                    enabled: 0,
                    x: 0,
                    y: 0,
                    width,
                    height,
                }
            } else {
                let x = roi.x & !1;
                Roi {
                    x,
                    width: (roi.width & !1).min(width - x),
                    height: roi.height.min(height - roi.y),
                    ..roi
                }
            };
        }
        Ok(())
    }

    fn start(&self, camera: Handle, format: Format) -> Result<()> {
        self.check(camera)?;
        let mut capture = self.capture();
        if capture.fails == Some("start") {
            return Err(Error::hardware("the made-up camera's capture won't start"));
        }
        if capture.running {
            return Err(Error::busy("the camera's capture is running already"));
        }
        capture.running = true;
        capture.aborted = false;
        capture.channels = if format == Format::Raw { 1 } else { 3 };
        Ok(())
    }

    fn wait(&self, camera: Handle, _: i32, frame: &mut dyn FnMut(FrameInfo, &[u8])) -> Result<()> {
        self.check(camera)?;
        let time = self.frame_time();
        let mut capture = self.capture();
        if !capture.running {
            return Err(Error::invalid_argument(
                "the camera's capture isn't running",
            ));
        }
        capture.waiting = true;
        while (capture.held || capture.dead) && !capture.aborted && capture.fails != Some("wait") {
            capture = self.frames.changed.wait(capture).unwrap();
        }
        capture.waiting = false;
        if std::mem::take(&mut capture.aborted) {
            return Err(Error::new(
                ErrorKind::Cancelled,
                "the SDK's TUCAM_Buf_WaitForFrame returned 0x80000207, ABORT",
            ));
        }
        if capture.fails == Some("wait") {
            return Err(Error::hardware("the made-up camera has gone"));
        }
        if std::mem::take(&mut capture.time_out) {
            return Err(Error::new(
                ErrorKind::Timeout,
                "the SDK's TUCAM_Buf_WaitForFrame returned 0x80000208, TIMEOUT",
            ));
        }
        capture.lent += 1;
        let (odd, channels, wrong, shows) = (
            capture.lent.is_multiple_of(2),
            capture.channels,
            capture.wrong,
            capture.shows,
        );
        let missed = std::mem::take(&mut capture.skip);
        drop(capture);
        let mut info = self.frame_info(channels);
        let mut data = self.pattern(info, odd);
        if let Some(shows) = shows {
            data = Arc::new(showing(&info, &data, shows));
        }
        let mut lent: &[u8] = &data;
        match wrong {
            Some(Wrong::Width) => info.width /= 2,
            Some(Wrong::Height) => info.height /= 2,
            Some(Wrong::Bytes) => info.element_bytes += 1,
            Some(Wrong::Channels) => info.channels = 3,
            Some(Wrong::Short) => {
                let row = usize::from(info.width) * usize::from(info.element_bytes);
                lent = &data[..data.len() - row];
            }
            None => {}
        }
        std::thread::sleep(PACE);
        self.frames.clock.advance(time * (missed + 1));
        frame(info, lent);
        Ok(())
    }

    fn stop(&self, camera: Handle) -> Result<()> {
        self.check(camera)?;
        let mut capture = self.capture();
        if capture.fails == Some("stop") {
            return Err(Error::hardware("the made-up camera's capture won't stop"));
        }
        capture.running = false;
        Ok(())
    }

    fn abort(&self, _: Handle) {
        let mut capture = self.capture();
        capture.aborts += 1;
        // As the kit's: only a wait in progress is aborted.
        if capture.running && capture.waiting {
            capture.aborted = true;
            self.frames.changed.notify_all();
        }
    }
}
