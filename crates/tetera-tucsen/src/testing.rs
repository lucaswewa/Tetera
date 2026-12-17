//! What the crate's tests share.

use crate::sdk::{
    CapabilityRange, Format, FrameInfo, Handle, PropertyRange, Roi, Sdk, capability as c,
    property as p,
};
use crate::settings::Knob;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use tetera_core::{Error, Result};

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
/// and its left edge and width rounded down to even and cut to the frame. It has no frames.
pub struct Made {
    state: Mutex<State>,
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
        {
            let mut state = made.state();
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
        made
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap()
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

impl Sdk for Made {
    fn cameras(&self) -> u32 {
        self.cameras
    }

    fn open(&self, index: u32) -> Result<Handle> {
        if index >= self.cameras {
            return Err(Error::not_found(format!("no camera {index}")));
        }
        let mut state = self.state();
        if state.open {
            return Err(Error::busy("open already"));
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

    fn start(&self, _: Handle, _: Format) -> Result<()> {
        Err(Error::internal("the made-up camera has no frames"))
    }

    fn wait(&self, _: Handle, _: i32, _: &mut dyn FnMut(FrameInfo, &[u8])) -> Result<()> {
        Err(Error::internal("the made-up camera has no frames"))
    }

    fn stop(&self, _: Handle) -> Result<()> {
        Err(Error::internal("the made-up camera has no frames"))
    }
}
