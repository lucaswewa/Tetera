//! Tucsen's TUCam SDK, loaded at run time from the owner's Linux kit (ADR-0002: no file of
//! the kit is in the repository).
//!
//! - **Where:** the folder `TETERA_TUCSEN_SDK` names, holding `libTUCam.so.1` and the
//!   CameraLink grabber's `libphxapi-x86_64.so` it needs, which is loaded first and global,
//!   since the kit's library has no path to find it by.
//! - **Its configuration:** `/etc/tucam/tuusb.conf`, at that fixed path, which the kit's
//!   `install.sh` writes. The SDK only finds a camera its `<VPD>` list names, and the kit's list
//!   lacks the MIChrome 20, `5453 EC0B`: [`check_config`] says so before anything is loaded.
//! - **Its names are C++'s,** mangled (Itanium): the kit's library exports
//!   `_Z14TUCAM_Api_InitP14_tagTUCAM_INITi`, not `TUCAM_Api_Init`. Each is declared here by hand
//!   from Tucsen's header, `TUCamApi.h`, and its API guide.
//! - **It stays loaded** until the process ends: it runs its own threads, and a C++ library
//!   unloaded under them, or its statics destroyed twice, takes the process with it.
//! - **Its calls are behind a trait,** [`Sdk`] (P5.03a, ADR-0046): the loaded kit,
//!   [`Kit`](crate::kit::Kit), or a recorded session played back,
//!   [`Replay`](crate::session::Replay), so the driver runs without the camera.

use serde::{Deserialize, Serialize};
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use tetera_core::{Error, ErrorKind, Result};

/// The variable naming the kit's folder of libraries.
pub const SDK_VAR: &str = "TETERA_TUCSEN_SDK";
/// The SDK's library, by its SONAME.
pub const LIBRARY: &str = "libTUCam.so.1";
/// The CameraLink grabber's library, which the SDK's needs loaded first.
pub const GRABBER: &str = "libphxapi-x86_64.so";
/// The SDK's configuration, at the path its library reads.
pub const CONFIG: &str = "/etc/tucam/tuusb.conf";
/// Tucsen's USB vendor id.
pub const VENDOR: u16 = 0x5453;
/// The MIChrome 20's USB product id.
pub const MICHROME_20: u16 = 0xec0b;

/// The kit's folder, from the value of `TETERA_TUCSEN_SDK`, or what to do.
pub fn sdk_dir(value: Option<OsString>) -> Result<PathBuf> {
    let Some(value) = value.filter(|v| !v.is_empty()) else {
        return Err(Error::not_found(format!(
            "`{SDK_VAR}` isn't set: set it to the folder of Tucsen's Linux kit that holds \
             `{LIBRARY}` and `{GRABBER}`, such as `~/sdk/tucam/ubuntu18.04_20240628/sdk`"
        )));
    };
    let dir = PathBuf::from(value);
    for name in [LIBRARY, GRABBER] {
        if !dir.join(name).is_file() {
            return Err(Error::not_found(format!(
                "`{}` has no `{name}`: set `{SDK_VAR}` to the folder of Tucsen's Linux kit \
                 that holds `{LIBRARY}` and `{GRABBER}`, its `sdk` folder",
                dir.display()
            )));
        }
    }
    Ok(dir)
}

/// Where kits are unpacked when `TETERA_TUCSEN_SDK` doesn't say, under the user's home.
pub const KITS: &str = "sdk/tucam";

/// The kit's folder of libraries: the one `TETERA_TUCSEN_SDK` names, its value given as `var`;
/// or, unset, the last by name of `<home>/sdk/tucam/*/sdk` that holds both libraries; or what
/// to do.
pub fn locate(var: Option<OsString>, home: Option<&Path>) -> Result<PathBuf> {
    if let Some(value) = var.filter(|v| !v.is_empty()) {
        return sdk_dir(Some(value));
    }
    let kits = home.map(|home| home.join(KITS));
    let mut found: Vec<PathBuf> = kits
        .as_deref()
        .and_then(|kits| std::fs::read_dir(kits).ok())
        .into_iter()
        .flatten()
        .filter_map(|kit| Some(kit.ok()?.path().join("sdk")))
        .filter(|dir| {
            [LIBRARY, GRABBER]
                .iter()
                .all(|name| dir.join(name).is_file())
        })
        .collect();
    found.sort();
    found.pop().ok_or_else(|| {
        Error::not_found(format!(
            "`{SDK_VAR}` isn't set, and no kit is under `~/{KITS}`: unpack Tucsen's Linux kit \
             there, so that `~/{KITS}/<kit>/sdk` holds `{LIBRARY}` and `{GRABBER}`, or set \
             `{SDK_VAR}` to its `sdk` folder"
        ))
    })
}

/// [`locate`] with this process's `TETERA_TUCSEN_SDK` and home.
pub fn locate_from_env() -> Result<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    locate(std::env::var_os(SDK_VAR), home.as_deref())
}

/// The SDK's version, as its library carries it: the first string of four numbers between
/// dots, `2.0.7.0` in the kit of 2024-06-28. The SDK itself reports none on Linux.
pub fn version(dir: &Path) -> Option<String> {
    let bytes = std::fs::read(dir.join(LIBRARY)).ok()?;
    bytes
        .split(|&b| b == 0)
        .filter_map(|run| std::str::from_utf8(run).ok())
        .find(|text| {
            let parts: Vec<&str> = text.split('.').collect();
            parts.len() == 4
                && parts.iter().all(|part| {
                    !part.is_empty() && part.len() <= 4 && part.bytes().all(|b| b.is_ascii_digit())
                })
        })
        .map(str::to_string)
}

/// Whether the SDK's configuration at `path` lists the camera `vendor:product`, or what to do.
pub fn check_config(path: &Path, vendor: u16, product: u16) -> Result<()> {
    let text = std::fs::read_to_string(path).map_err(|e| {
        Error::not_found(format!(
            "the SDK's configuration `{}` can't be read ({e}): run the kit's `install.sh` \
             with sudo, from its `sdk` folder, which writes it",
            path.display()
        ))
    })?;
    if listed(&text).any(|ids| ids == (vendor, product)) {
        return Ok(());
    }
    Err(Error::not_found(format!(
        "the SDK's configuration `{}` doesn't list the camera `{vendor:04X} {product:04X}`, so \
         the SDK won't see it: add the line `{vendor:04X}  {product:04X}          MIchrome 20` \
         to its `<VPD>` list, with sudo",
        path.display()
    )))
}

/// The cameras a configuration's `<VPD>` list names, by their vendor and product ids.
fn listed(text: &str) -> impl Iterator<Item = (u16, u16)> + '_ {
    text.lines()
        .map(str::trim)
        .skip_while(|line| !line.eq_ignore_ascii_case("<VPD>"))
        .skip(1)
        .take_while(|line| !line.eq_ignore_ascii_case("</VPD>"))
        .filter_map(|line| {
            let mut ids = line.split_whitespace();
            let vendor = u16::from_str_radix(ids.next()?, 16).ok()?;
            let product = u16::from_str_radix(ids.next()?, 16).ok()?;
            Some((vendor, product))
        })
}

/// What the SDK returned, as `TUCAMRET`: success is any value with the top bit clear.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Code(pub u32);

impl Code {
    /// `TUCAMRET_SUCCESS`.
    pub const SUCCESS: Code = Code(0x0000_0001);
    /// `TUCAMRET_TIMEOUT`: no frame came in the time given.
    pub const TIMEOUT: Code = Code(0x8000_0208);
    /// `TUCAMRET_NOT_SUPPORT`: not with this camera, or not in its present settings. A
    /// capability or property the camera doesn't offer is `NotFound`, so a driver can tell it
    /// from a value refused.
    pub const NOT_SUPPORT: Code = Code(0x8000_0312);

    /// Whether it says the call succeeded.
    pub fn ok(self) -> bool {
        self.0 & 0x8000_0000 == 0
    }

    /// Its name in Tucsen's header, for the codes a probe meets.
    pub fn name(self) -> &'static str {
        NAMES
            .iter()
            .find(|(code, _)| *code == self.0)
            .map_or("unnamed", |(_, name)| name)
    }

    fn kind(self) -> ErrorKind {
        match self.0 {
            0x8000_0105 => ErrorKind::NotFound,
            0x8000_0202 | 0x8000_0204 => ErrorKind::Busy,
            0x8000_0208 => ErrorKind::Timeout,
            0x8000_0207 => ErrorKind::Cancelled,
            // Not offered: an id this kit doesn't know, or this camera doesn't have.
            0x8000_0304 | 0x8000_0305 | 0x8000_0312 => ErrorKind::NotFound,
            0x8000_0301..=0x8000_0313 => ErrorKind::InvalidArgument,
            _ => ErrorKind::Hardware,
        }
    }

    /// `Ok` when it succeeded, or an error saying what failed and how.
    pub fn check(self, what: &str) -> Result<()> {
        if self.ok() {
            return Ok(());
        }
        Err(Error::new(
            self.kind(),
            format!(
                "the SDK's {what} returned {:#010x}, {}",
                self.0,
                self.name()
            ),
        ))
    }
}

/// The `TUCAMRET` codes a probe meets, by their names in Tucsen's header.
const NAMES: &[(u32, &str)] = &[
    (0x0000_0001, "SUCCESS"),
    (0x8000_0000, "FAILURE"),
    (0x8000_0101, "NO_MEMORY"),
    (0x8000_0102, "NO_RESOURCE"),
    (0x8000_0105, "NO_CAMERA"),
    (0x8000_0110, "FAILOPEN_CAMERA"),
    (0x8000_0201, "INIT"),
    (0x8000_0202, "BUSY"),
    (0x8000_0203, "NOT_INIT"),
    (0x8000_0204, "EXCLUDED"),
    (0x8000_0206, "NOT_READY"),
    (0x8000_0207, "ABORT"),
    (0x8000_0208, "TIMEOUT"),
    (0x8000_0209, "LOSTFRAME"),
    (0x8000_020A, "MISSFRAME"),
    (0x8000_020B, "USB_STATUS_ERROR"),
    (0x8000_020C, "FRAME_BUFFER_FULL"),
    (0x8000_0302, "INVALID_HANDLE"),
    (0x8000_0304, "INVALID_IDPROP"),
    (0x8000_0305, "INVALID_IDCAPA"),
    (0x8000_0307, "INVALID_PARAM"),
    (0x8000_0309, "INVALID_VALUE"),
    (0x8000_0311, "OUT_OF_RANGE"),
    (0x8000_0312, "NOT_SUPPORT"),
    (0x8000_0313, "NOT_WRITABLE"),
];

/// The oldest kit Tetera drives: P5.01b's, of 2024-06-28.
pub const MIN_VERSION: &str = "2.0.7.0";

/// Whether the version `found`, four numbers between dots, is `wanted` or later; `None` when
/// either isn't one.
pub fn at_least(found: &str, wanted: &str) -> Option<bool> {
    let parse = |v: &str| -> Option<Vec<u32>> {
        let parts: Option<Vec<u32>> = v.split('.').map(|p| p.parse().ok()).collect();
        parts.filter(|p| p.len() == 4)
    };
    Some(parse(found)? >= parse(wanted)?)
}

/// `TUCAM_CAPA_ATTR`: a capability's range.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityRange {
    pub(crate) id: i32,
    /// The least value.
    pub min: i32,
    /// The most.
    pub max: i32,
    /// The camera's default.
    pub default: i32,
    /// The step between values.
    pub step: i32,
}

/// `TUCAM_PROP_ATTR`: a property's range, on one channel.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct PropertyRange {
    pub(crate) id: i32,
    pub(crate) channel: i32,
    /// The least value.
    pub min: f64,
    /// The most.
    pub max: f64,
    /// The camera's default.
    pub default: f64,
    /// The step between values.
    pub step: f64,
}

impl CapabilityRange {
    /// The capability it is the range of.
    pub fn id(&self) -> i32 {
        self.id
    }
}

impl PropertyRange {
    /// The property it is the range of.
    pub fn id(&self) -> i32 {
        self.id
    }

    /// The channel it is the range on: 0 for all.
    pub fn channel(&self) -> i32 {
        self.channel
    }
}

/// `TUCAM_ROI_ATTR`: the region of the sensor read out.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Roi {
    /// Whether it applies: `BOOL`, 0 or 1.
    pub enabled: i32,
    /// Its left edge, in pixels.
    pub x: i32,
    /// Its top edge.
    pub y: i32,
    /// Its width.
    pub width: i32,
    /// Its height.
    pub height: i32,
}

/// A camera opened through an [`Sdk`]: a number standing for it, never the SDK's own pointer,
/// so a session records nothing of the process it was recorded in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Handle(pub u64);

/// Where a camera is plugged in: its USB device's bus and address, which a camera plugged in
/// again, or attached to WSL again, has anew.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct UsbAddress {
    /// Its bus's number.
    pub bus: u32,
    /// Its address on the bus.
    pub address: u32,
}

/// A frame as the SDK describes it: `TUCAM_FRAME`'s numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FrameInfo {
    /// Its width, in pixels.
    pub width: u16,
    /// Its height.
    pub height: u16,
    /// The SDK's code for its depth, `ucDepth`: not bits, but 0 at 8 bits and 2 at 16 on the
    /// MIChrome 20. [`FrameInfo::element_bytes`] says how wide a sample is.
    pub depth: u8,
    /// Its channels: 1 for raw, 3 for RGB.
    pub channels: u8,
    /// Its bytes a sample.
    pub element_bytes: u8,
    /// The SDK's index for it, which stays 0 on this camera.
    pub index: u32,
    /// Its bytes of samples.
    pub size: u32,
}

/// The `TUCAM_IDINFO` ids read here.
pub mod info {
    /// `TUIDI_BUS`: the USB bus's speed, `0x310` for USB 3.1.
    pub const BUS: i32 = 0x01;
    /// `TUIDI_VENDOR`.
    pub const VENDOR: i32 = 0x02;
    /// `TUIDI_PRODUCT`.
    pub const PRODUCT: i32 = 0x03;
    /// `TUIDI_VERSION_API`.
    pub const VERSION_API: i32 = 0x04;
    /// `TUIDI_VERSION_FRMW`.
    pub const VERSION_FIRMWARE: i32 = 0x05;
    /// `TUIDI_CAMERA_MODEL`.
    pub const MODEL: i32 = 0x09;
}

/// The `TUCAM_IDCAPA` ids used here, by their names in Tucsen's header.
pub mod capability {
    /// `TUIDC_RESOLUTION`: the mode, 0 to 2 on the MIChrome 20.
    pub const RESOLUTION: i32 = 0x00;
    /// `TUIDC_PIXELCLOCK`: one value on the MIChrome 20.
    pub const PIXEL_CLOCK: i32 = 0x01;
    /// `TUIDC_BITOFDEPTH`: 8 or 16.
    pub const BIT_DEPTH: i32 = 0x02;
    /// `TUIDC_ATEXPOSURE`: automatic exposure, 0 off.
    pub const AUTO_EXPOSURE: i32 = 0x03;
    /// `TUIDC_HORIZONTAL`: the image mirrored left to right, 0 off.
    pub const FLIP_HORIZONTAL: i32 = 0x04;
    /// `TUIDC_VERTICAL`: the image flipped top to bottom, 0 off.
    pub const FLIP_VERTICAL: i32 = 0x05;
    /// `TUIDC_ATWBALANCE`: automatic white balance, 0 off, 1 once, 2 always.
    pub const AUTO_WHITE_BALANCE: i32 = 0x06;
    /// `TUIDC_ATLEVELS`: automatic levels, 0 off.
    pub const AUTO_LEVELS: i32 = 0x08;
    /// `TUIDC_HISTC`: the histogram's statistics.
    pub const HISTOGRAM: i32 = 0x0A;
    /// `TUIDC_CHANNELS`: the channels of a colour frame.
    pub const CHANNELS: i32 = 0x0B;
    /// `TUIDC_ENHANCE`: image enhancement, 0 off.
    pub const ENHANCE: i32 = 0x0C;
    /// `TUIDC_DFTCORRECTION`: defect correction, 0 off.
    pub const DEFECT_CORRECTION: i32 = 0x0D;
    /// `TUIDC_ENABLEDENOISE`: denoising, 0 off.
    pub const DENOISE: i32 = 0x0E;
    /// `TUIDC_FLTCORRECTION`: flat-field correction, 0 off. Without a flat taken, the
    /// MIChrome 20 refuses to be set even to 0 (`NO_RESOURCE`), and reads 0.
    pub const FLAT_FIELD: i32 = 0x0F;
    /// `TUIDC_VERCORRECTION`: vertical correction, 0 off.
    pub const VERTICAL_CORRECTION: i32 = 0x13;
    /// `TUIDC_MONOCHROME`: a colour camera's frames made grey, 0 off.
    pub const MONOCHROME: i32 = 0x14;
    /// `TUIDC_BLACKBALANCE`: black balance, 0 off.
    pub const BLACK_BALANCE: i32 = 0x15;
    /// `TUIDC_CAM_MULTIPLE`: how many cameras work at once.
    pub const CAMERAS_AT_ONCE: i32 = 0x17;
    /// `TUIDC_ENABLEPOWEEFREQUENCY`: the mains' flicker allowed for, 0 off.
    pub const POWER_FREQUENCY: i32 = 0x18;
    /// `TUIDC_ROTATE_R90`: turned a quarter right, 0 off.
    pub const ROTATE_RIGHT: i32 = 0x19;
    /// `TUIDC_ROTATE_L90`: turned a quarter left, 0 off.
    pub const ROTATE_LEFT: i32 = 0x1A;
    /// `TUIDC_NEGATIVE`: a negative, 0 off.
    pub const NEGATIVE: i32 = 0x1B;
    /// `TUIDC_HDR`: high dynamic range, 0 off.
    pub const HDR: i32 = 0x1C;
    /// `TUIDC_ENABLEIMGPRO`: the SDK's image processing.
    pub const IMAGE_PROCESSING: i32 = 0x1D;
    /// `TUIDC_ENABLELED`: the camera's light.
    pub const LED: i32 = 0x1E;
    /// `TUIDC_ENABLEBLACKLEVEL`: the black level's offset.
    pub const BLACK_LEVEL_OFFSET: i32 = 0x20;
    /// `TUIDC_ATEXPOSURE_MODE`: how automatic exposure works.
    pub const AUTO_EXPOSURE_MODE: i32 = 0x24;
    /// `TUIDC_BINNING_SUM`: the SDK's binning, summed; 1 none.
    pub const BINNING_SUM: i32 = 0x25;
    /// `TUIDC_BINNING_AVG`: the SDK's binning, averaged; 1 none.
    pub const BINNING_AVERAGE: i32 = 0x26;
    /// `TUIDC_ENABLETRIOUT`: the trigger's output.
    pub const TRIGGER_OUT: i32 = 0x35;
    /// `TUIDC_ATEXPOSURE_TYPE`: what automatic exposure moves, the exposure or the gain.
    pub const AUTO_EXPOSURE_TYPE: i32 = 0x48;
}

/// The `TUCAM_IDPROP` ids used here, by their names in Tucsen's header.
pub mod property {
    /// `TUIDP_GLOBALGAIN`.
    pub const GAIN: i32 = 0x00;
    /// `TUIDP_EXPOSURETM`, in milliseconds: its range and step by mode and depth.
    pub const EXPOSURE_MS: i32 = 0x01;
    /// `TUIDP_BRIGHTNESS`: automatic exposure's target.
    pub const BRIGHTNESS: i32 = 0x02;
    /// `TUIDP_BLACKLEVEL`.
    pub const BLACK_LEVEL: i32 = 0x03;
    /// `TUIDP_SHARPNESS`: 0 none.
    pub const SHARPNESS: i32 = 0x05;
    /// `TUIDP_NOISELEVEL`: denoising's strength, 0 none.
    pub const NOISE_LEVEL: i32 = 0x06;
    /// `TUIDP_GAMMA`: 128 linear (OScope's documents).
    pub const GAMMA: i32 = 0x08;
    /// `TUIDP_CONTRAST`: 32 linear (OScope's documents).
    pub const CONTRAST: i32 = 0x09;
    /// `TUIDP_LFTLEVELS`: the levels' black end, 0 none.
    pub const LEFT_LEVELS: i32 = 0x0A;
    /// `TUIDP_RGTLEVELS`: the levels' white end, 255 none.
    pub const RIGHT_LEVELS: i32 = 0x0B;
    /// `TUIDP_CHNLGAIN`: a channel's gain, 256 neutral; on channel 1, 2 or 3 for red, green
    /// or blue.
    pub const CHANNEL_GAIN: i32 = 0x0C;
    /// `TUIDP_SATURATION`: a colour frame's.
    pub const SATURATION: i32 = 0x0D;
    /// `TUIDP_CLRTEMPERATURE`: a colour frame's.
    pub const COLOUR_TEMPERATURE: i32 = 0x0E;
    /// `TUIDP_DPCLEVEL`: the defect points' correction, 0 none.
    pub const DEFECT_LEVEL: i32 = 0x10;
    /// `TUIDP_POWEEFREQUENCY`: the mains', 50 or 60 Hz.
    pub const POWER_FREQUENCY: i32 = 0x13;
    /// `TUIDP_HUE`: a colour frame's.
    pub const HUE: i32 = 0x14;
    /// `TUIDP_LIGHT`.
    pub const LIGHT: i32 = 0x15;
    /// `TUIDP_EXPOSUREMAX`: automatic exposure's longest.
    pub const EXPOSURE_MAX: i32 = 0x25;
    /// `TUIDP_GAINMAX`: automatic exposure's highest gain.
    pub const GAIN_MAX: i32 = 0x27;
    /// `TUIDP_ATLEVEL_PERCENTAGE`: automatic levels' share ignored.
    pub const AUTO_LEVELS_IGNORED: i32 = 0x2A;
}

/// The frame formats a capture may ask for (`TUFRM_FORMATS`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Format {
    /// `TUFRM_FMT_RAW`: the sensor's mosaic, one sample a pixel, as the SDK processed it.
    Raw = 0x10,
    /// `TUFRM_FMT_RGB888`: three bytes a pixel, demosaicked by the SDK.
    Rgb888 = 0x12,
}

/// Tucsen's SDK, as Tetera's driver calls it: each call by the camera's [`Handle`], answered
/// as the SDK answers. The loaded kit, [`Kit`](crate::kit::Kit), and a recorded session,
/// [`Replay`](crate::session::Replay), are the two; [`Recorder`](crate::session::Recorder)
/// records one's calls as it passes them on.
pub trait Sdk: Send + Sync {
    /// How many cameras it found when it started, or last restarted.
    fn cameras(&self) -> u32;

    /// Uninitialises the SDK and initialises it again, so it finds its cameras anew, and
    /// returns how many: a camera unplugged and plugged in again opens only after this
    /// (P5.03c). Refused while a camera is open.
    fn restart(&self) -> Result<u32>;

    /// Where the camera is plugged in, if it is: the kit's from `/sys`. Its old handle's calls
    /// answer as if it were there once it has gone, so this is how its going is told (P5.03c).
    /// A signal, polled, not a call: a session records it only when it changes.
    fn device(&self) -> Option<UsbAddress>;

    /// Opens the camera at `index`.
    fn open(&self, index: u32) -> Result<Handle>;

    /// Closes a camera, stopping its capture first if one runs.
    fn close(&self, camera: Handle) -> Result<()>;

    /// An `info` id's number and text (`TUCAM_Dev_GetInfo`).
    fn info(&self, camera: Handle, id: i32) -> Result<(i32, String)>;

    /// A capability's range (`TUCAM_Capa_GetAttr`).
    fn capability_range(&self, camera: Handle, id: i32) -> Result<CapabilityRange>;

    /// A capability's value.
    fn capability(&self, camera: Handle, id: i32) -> Result<i32>;

    /// Sets a capability.
    fn set_capability(&self, camera: Handle, id: i32, value: i32) -> Result<()>;

    /// The text the SDK gives a capability's value, such as a mode's size
    /// (`TUCAM_Capa_GetValueText`).
    fn capability_text(&self, camera: Handle, id: i32, value: i32) -> Result<String>;

    /// A property's range on `channel`, 0 for all, or 1 to 3 for red, green and blue where a
    /// property has them (`TUCAM_Prop_GetAttr`).
    fn property_range(&self, camera: Handle, id: i32, channel: i32) -> Result<PropertyRange>;

    /// A property's value on `channel`.
    fn property(&self, camera: Handle, id: i32, channel: i32) -> Result<f64>;

    /// Sets a property on `channel`.
    fn set_property(&self, camera: Handle, id: i32, channel: i32, value: f64) -> Result<()>;

    /// The region read out (`TUCAM_Cap_GetROI`).
    fn roi(&self, camera: Handle) -> Result<Roi>;

    /// Sets the region read out, before a capture starts (`TUCAM_Cap_SetROI`).
    fn set_roi(&self, camera: Handle, roi: Roi) -> Result<()>;

    /// Starts a free-running capture of frames in `format`, a frame at a time.
    fn start(&self, camera: Handle, format: Format) -> Result<()>;

    /// Waits up to `timeout_ms` for the next frame, and lends it to `frame` while it is in the
    /// SDK's buffer; a timeout is an error of [`ErrorKind::Timeout`].
    fn wait(
        &self,
        camera: Handle,
        timeout_ms: i32,
        frame: &mut dyn FnMut(FrameInfo, &[u8]),
    ) -> Result<()>;

    /// Stops a capture, and releases its buffer.
    fn stop(&self, camera: Handle) -> Result<()>;

    /// Interrupts a [`wait`](Sdk::wait) in progress on another thread, which returns an error
    /// of [`ErrorKind::Cancelled`]; with no wait in progress, or no capture, it does nothing.
    /// The kit's waits don't keep their timeout, so a capture whose frames stop coming is
    /// stopped this way. A signal, not a call a session records.
    fn abort(&self, camera: Handle);
}

#[cfg(test)]
mod tests;
