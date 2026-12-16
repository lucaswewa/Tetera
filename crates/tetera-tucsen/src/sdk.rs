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

use libloading::os::unix::{Library, RTLD_GLOBAL, RTLD_NOW};
use std::ffi::{CString, OsString, c_char, c_void};
use std::mem::ManuallyDrop;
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
    /// `TUCAMRET_NOT_SUPPORT`: not with this camera, or not in its present settings.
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

/// `TUCAM_INIT`.
#[repr(C)]
struct Init {
    cameras: u32,
    host_index: i32,
    config_path: *const c_char,
}

/// `TUCAM_OPEN`.
#[repr(C)]
struct Open {
    index: u32,
    handle: *mut c_void,
}

/// `TUCAM_VALUE_INFO`.
#[repr(C)]
struct ValueInfo {
    id: i32,
    value: i32,
    text: *mut c_char,
    text_size: i32,
}

/// `TUCAM_CAPA_ATTR`: a capability's range.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CapabilityRange {
    id: i32,
    /// The least value.
    pub min: i32,
    /// The most.
    pub max: i32,
    /// The camera's default.
    pub default: i32,
    /// The step between values.
    pub step: i32,
}

/// `TUCAM_PROP_ATTR`: a property's range.
#[repr(C)]
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PropertyRange {
    id: i32,
    channel: i32,
    /// The least value.
    pub min: f64,
    /// The most.
    pub max: f64,
    /// The camera's default.
    pub default: f64,
    /// The step between values.
    pub step: f64,
}

/// `TUCAM_FRAME`: the SDK's description of a frame and its buffer.
#[repr(C)]
#[derive(Debug)]
struct RawFrame {
    signature: [c_char; 8],
    header: u16,
    offset: u16,
    width: u16,
    height: u16,
    width_step: u32,
    depth: u8,
    format: u8,
    channels: u8,
    element_bytes: u8,
    format_wanted: u8,
    index: u32,
    image_size: u32,
    reserved_frames: u32,
    histogram_size: u32,
    buffer: *mut u8,
}

const _: () = assert!(std::mem::size_of::<RawFrame>() == 56);
const _: () = assert!(std::mem::offset_of!(RawFrame, buffer) == 48);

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

/// The `TUCAM_IDCAPA` ids used here.
pub mod capability {
    /// `TUIDC_RESOLUTION`: the mode, 0 to 2 on the MIChrome 20.
    pub const RESOLUTION: i32 = 0x00;
    /// `TUIDC_BITOFDEPTH`: 8 or 16.
    pub const BIT_DEPTH: i32 = 0x02;
    /// `TUIDC_ATEXPOSURE`: automatic exposure, 0 off.
    pub const AUTO_EXPOSURE: i32 = 0x03;
    /// `TUIDC_ATWBALANCE`: automatic white balance, 0 off, 1 once, 2 always.
    pub const AUTO_WHITE_BALANCE: i32 = 0x06;
}

/// The `TUCAM_IDPROP` ids used here.
pub mod property {
    /// `TUIDP_GLOBALGAIN`.
    pub const GAIN: i32 = 0x00;
    /// `TUIDP_EXPOSURETM`, in milliseconds.
    pub const EXPOSURE_MS: i32 = 0x01;
}

/// The frame formats a capture may ask for (`TUFRM_FORMATS`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    /// `TUFRM_FMT_RAW`: the sensor's mosaic, one sample a pixel, as the SDK processed it.
    Raw = 0x10,
    /// `TUFRM_FMT_RGB888`: three bytes a pixel, demosaicked by the SDK.
    Rgb888 = 0x12,
}

type InitFn = unsafe extern "C" fn(*mut Init, i32) -> u32;
type UninitFn = unsafe extern "C" fn() -> u32;
type OpenFn = unsafe extern "C" fn(*mut Open) -> u32;
type HandleFn = unsafe extern "C" fn(*mut c_void) -> u32;
type InfoFn = unsafe extern "C" fn(*mut c_void, *mut ValueInfo) -> u32;
type CapaAttrFn = unsafe extern "C" fn(*mut c_void, *mut CapabilityRange) -> u32;
type CapaGetFn = unsafe extern "C" fn(*mut c_void, i32, *mut i32) -> u32;
type CapaSetFn = unsafe extern "C" fn(*mut c_void, i32, i32) -> u32;
type PropAttrFn = unsafe extern "C" fn(*mut c_void, *mut PropertyRange) -> u32;
type PropGetFn = unsafe extern "C" fn(*mut c_void, i32, *mut f64, i32) -> u32;
type PropSetFn = unsafe extern "C" fn(*mut c_void, i32, f64, i32) -> u32;
type FrameFn = unsafe extern "C" fn(*mut c_void, *mut RawFrame) -> u32;
type StartFn = unsafe extern "C" fn(*mut c_void, u32) -> u32;
type WaitFn = unsafe extern "C" fn(*mut c_void, *mut RawFrame, i32) -> u32;

/// The SDK's calls a probe needs, from its loaded library.
struct Calls {
    init: InitFn,
    uninit: UninitFn,
    open: OpenFn,
    close: HandleFn,
    info: InfoFn,
    capa_attr: CapaAttrFn,
    capa_get: CapaGetFn,
    capa_set: CapaSetFn,
    prop_attr: PropAttrFn,
    prop_get: PropGetFn,
    prop_set: PropSetFn,
    buf_alloc: FrameFn,
    buf_release: HandleFn,
    wait: WaitFn,
    start: StartFn,
    stop: HandleFn,
}

/// The SDK, loaded, and initialised once: the cameras it found are opened from it.
pub struct Sdk {
    calls: Calls,
    cameras: u32,
    // Kept, though never read: the SDK's own threads hold it (ADR-0002's kit, never unloaded).
    _libraries: ManuallyDrop<[Library; 2]>,
    _config_dir: CString,
}

/// One function from `library`, by its mangled `name`.
///
/// # Safety
///
/// `T` must be the function's type as the SDK's header declares it.
unsafe fn call<T: Copy>(library: &Library, name: &str) -> Result<T> {
    // SAFETY: the caller promises `T` is the symbol's type. The pointer is used only while
    // the library is loaded, which is for the rest of the process.
    let symbol = unsafe { library.get::<T>(name) }.map_err(|e| {
        Error::not_found(format!(
            "the SDK has no `{name}` ({e}): it isn't the kit this was written against, Tucsen's \
             Linux kit of 2024-06-28"
        ))
    })?;
    Ok(*symbol)
}

impl Sdk {
    /// Loads the SDK from the kit's folder `dir` and initialises it, its own files going in
    /// `config_dir`; [`check_config`] first, so a camera it can't see is said why.
    pub fn load(dir: &Path, config_dir: &Path) -> Result<Sdk> {
        check_config(Path::new(CONFIG), VENDOR, MICHROME_20)?;
        let load = |name: &str, flags| {
            let path = dir.join(name);
            // SAFETY: loading a library runs its initialisers. These are Tucsen's own, from
            // the owner's kit, made to be loaded by programs that call the SDK; nothing else
            // in this process calls into them while they load.
            unsafe { Library::open(Some(&path), flags) }
                .map_err(|e| Error::not_found(format!("`{}` doesn't load: {e}", path.display())))
        };
        let grabber = load(GRABBER, RTLD_NOW | RTLD_GLOBAL)?;
        let library = load(LIBRARY, RTLD_NOW)?;
        // SAFETY: each type is the function's as `TUCamApi.h` declares it: `TUCAMRET` is a
        // 32-bit enum, `HDTUCAM` a pointer, `INT32` `i32`, `UINT32` `u32`, `DOUBLE` `f64`, and
        // each struct is `#[repr(C)]` with the header's fields in its order. Default arguments
        // are C++'s, so every one is passed here.
        let calls = unsafe {
            Calls {
                init: call(&library, "_Z14TUCAM_Api_InitP14_tagTUCAM_INITi")?,
                uninit: call(&library, "_Z16TUCAM_Api_Uninitv")?,
                open: call(&library, "_Z14TUCAM_Dev_OpenP14_tagTUCAM_OPEN")?,
                close: call(&library, "_Z15TUCAM_Dev_CloseP9_tagTUCAM")?,
                info: call(
                    &library,
                    "_Z17TUCAM_Dev_GetInfoP9_tagTUCAMP20_tagTUCAM_VALUE_INFO",
                )?,
                capa_attr: call(
                    &library,
                    "_Z18TUCAM_Capa_GetAttrP9_tagTUCAMP19_tagTUCAM_CAPA_ATTR",
                )?,
                capa_get: call(&library, "_Z19TUCAM_Capa_GetValueP9_tagTUCAMiPi")?,
                capa_set: call(&library, "_Z19TUCAM_Capa_SetValueP9_tagTUCAMii")?,
                prop_attr: call(
                    &library,
                    "_Z18TUCAM_Prop_GetAttrP9_tagTUCAMP19_tagTUCAM_PROP_ATTR",
                )?,
                prop_get: call(&library, "_Z19TUCAM_Prop_GetValueP9_tagTUCAMiPdi")?,
                prop_set: call(&library, "_Z19TUCAM_Prop_SetValueP9_tagTUCAMidi")?,
                buf_alloc: call(&library, "_Z15TUCAM_Buf_AllocP9_tagTUCAMP15_tagTUCAM_FRAME")?,
                buf_release: call(&library, "_Z17TUCAM_Buf_ReleaseP9_tagTUCAM")?,
                wait: call(
                    &library,
                    "_Z22TUCAM_Buf_WaitForFrameP9_tagTUCAMP15_tagTUCAM_FRAMEi",
                )?,
                start: call(&library, "_Z15TUCAM_Cap_StartP9_tagTUCAMj")?,
                stop: call(&library, "_Z14TUCAM_Cap_StopP9_tagTUCAM")?,
            }
        };
        let mut config = config_dir.as_os_str().to_owned();
        config.push("/");
        let config_dir = CString::new(config.into_encoded_bytes())
            .map_err(|_| Error::invalid_argument("the SDK's folder has a NUL in its path"))?;
        let mut init = Init {
            cameras: 0,
            host_index: 0,
            config_path: config_dir.as_ptr(),
        };
        // SAFETY: `init` points at a `TUCAM_INIT` whose path is a NUL-ended string that lives
        // as long as the SDK, in `_config_dir`; the SDK writes the cameras' count into it.
        let code = Code(unsafe { (calls.init)(&mut init, 1_000) });
        code.check("TUCAM_Api_Init")?;
        Ok(Sdk {
            calls,
            cameras: init.cameras,
            _libraries: ManuallyDrop::new([library, grabber]),
            _config_dir: config_dir,
        })
    }

    /// How many cameras the SDK found.
    pub fn cameras(&self) -> u32 {
        self.cameras
    }

    /// Opens the camera at `index`, or says there is none.
    pub fn open(&self, index: u32) -> Result<Device<'_>> {
        if index >= self.cameras {
            return Err(Error::not_found(format!(
                "the SDK found {} cameras, so there is no camera {index}: is it attached to \
                 WSL (`usbipd attach --wsl --busid 1-17`), and listed in `{CONFIG}`?",
                self.cameras
            )));
        }
        let mut open = Open {
            index,
            handle: std::ptr::null_mut(),
        };
        // SAFETY: `open` points at a `TUCAM_OPEN`; the SDK writes the camera's handle into it.
        Code(unsafe { (self.calls.open)(&mut open) }).check("TUCAM_Dev_Open")?;
        if open.handle.is_null() {
            return Err(Error::hardware(
                "the SDK opened the camera but gave no handle",
            ));
        }
        Ok(Device {
            sdk: self,
            handle: open.handle,
        })
    }
}

impl Drop for Sdk {
    fn drop(&mut self) {
        // SAFETY: no camera is open, as each `Device` borrows the SDK and closes itself first.
        let _ = unsafe { (self.calls.uninit)() };
    }
}

/// An open camera. Its calls take `&mut self`, so one thread at a time makes them.
pub struct Device<'sdk> {
    sdk: &'sdk Sdk,
    handle: *mut c_void,
}

impl<'sdk> Device<'sdk> {
    /// An `info` id's number and text.
    pub fn info(&mut self, id: i32) -> Result<(i32, String)> {
        let mut text = [0 as c_char; 128];
        let mut value = ValueInfo {
            id,
            value: 0,
            text: text.as_mut_ptr(),
            text_size: text.len() as i32,
        };
        // SAFETY: the handle is open; `value` points at a `TUCAM_VALUE_INFO` whose text is a
        // buffer of the size it says, which the SDK writes a NUL-ended string into, or not.
        Code(unsafe { (self.sdk.calls.info)(self.handle, &mut value) })
            .check(&format!("TUCAM_Dev_GetInfo of {id:#x}"))?;
        let bytes: Vec<u8> = text
            .iter()
            .take_while(|&&c| c != 0)
            .map(|&c| c as u8)
            .collect();
        Ok((value.value, String::from_utf8_lossy(&bytes).into_owned()))
    }

    /// A capability's range.
    pub fn capability_range(&mut self, id: i32) -> Result<CapabilityRange> {
        let mut range = CapabilityRange {
            id,
            ..Default::default()
        };
        // SAFETY: the handle is open; `range` points at a `TUCAM_CAPA_ATTR` with its id set.
        Code(unsafe { (self.sdk.calls.capa_attr)(self.handle, &mut range) })
            .check(&format!("TUCAM_Capa_GetAttr of {id:#x}"))?;
        Ok(range)
    }

    /// A capability's value.
    pub fn capability(&mut self, id: i32) -> Result<i32> {
        let mut value = 0;
        // SAFETY: the handle is open; the SDK writes one `INT32` through the pointer.
        Code(unsafe { (self.sdk.calls.capa_get)(self.handle, id, &mut value) })
            .check(&format!("TUCAM_Capa_GetValue of {id:#x}"))?;
        Ok(value)
    }

    /// Sets a capability.
    pub fn set_capability(&mut self, id: i32, value: i32) -> Result<()> {
        // SAFETY: the handle is open; the call takes only values.
        Code(unsafe { (self.sdk.calls.capa_set)(self.handle, id, value) })
            .check(&format!("TUCAM_Capa_SetValue of {id:#x} to {value}"))
    }

    /// A property's range, on its first channel.
    pub fn property_range(&mut self, id: i32) -> Result<PropertyRange> {
        let mut range = PropertyRange {
            id,
            ..Default::default()
        };
        // SAFETY: the handle is open; `range` points at a `TUCAM_PROP_ATTR` with its id set.
        Code(unsafe { (self.sdk.calls.prop_attr)(self.handle, &mut range) })
            .check(&format!("TUCAM_Prop_GetAttr of {id:#x}"))?;
        Ok(range)
    }

    /// A property's value, on its first channel.
    pub fn property(&mut self, id: i32) -> Result<f64> {
        let mut value = 0.0;
        // SAFETY: the handle is open; the SDK writes one `DOUBLE` through the pointer.
        Code(unsafe { (self.sdk.calls.prop_get)(self.handle, id, &mut value, 0) })
            .check(&format!("TUCAM_Prop_GetValue of {id:#x}"))?;
        Ok(value)
    }

    /// Sets a property, on its first channel.
    pub fn set_property(&mut self, id: i32, value: f64) -> Result<()> {
        // SAFETY: the handle is open; the call takes only values.
        Code(unsafe { (self.sdk.calls.prop_set)(self.handle, id, value, 0) })
            .check(&format!("TUCAM_Prop_SetValue of {id:#x} to {value}"))
    }

    /// Starts a free-running capture of frames in `format`, a frame at a time.
    ///
    /// The SDK's buffer is asked for one frame, as Tucsen's samples do: it queues two of its
    /// own whatever is asked ("Can get 2 frames"), and asked for 8 it crashed (P5.01b).
    pub fn start(&mut self, format: Format) -> Result<Capture<'_, 'sdk>> {
        // SAFETY: an all-zero `TUCAM_FRAME` is a valid one: numbers, and a null buffer.
        let mut frame: Box<RawFrame> = Box::new(unsafe { std::mem::zeroed() });
        frame.format_wanted = format as u8;
        frame.reserved_frames = 1;
        // SAFETY: the handle is open; `frame` asks for a format and a number of frames, and
        // the SDK allocates its buffer and fills in the rest. It stays at one address, boxed,
        // until `Capture` releases the buffer.
        Code(unsafe { (self.sdk.calls.buf_alloc)(self.handle, &mut *frame) })
            .check("TUCAM_Buf_Alloc")?;
        // SAFETY: the handle is open and its buffer allocated; 0 is `TUCCM_SEQUENCE`.
        let started = Code(unsafe { (self.sdk.calls.start)(self.handle, 0) });
        if let Err(e) = started.check("TUCAM_Cap_Start") {
            // SAFETY: the buffer was allocated above, and nothing waits on it.
            let _ = unsafe { (self.sdk.calls.buf_release)(self.handle) };
            return Err(e);
        }
        Ok(Capture {
            device: self,
            frame,
        })
    }
}

impl Drop for Device<'_> {
    fn drop(&mut self) {
        // SAFETY: the handle is open, and no capture holds it: a `Capture` borrows the device
        // and stops itself first.
        let _ = unsafe { (self.sdk.calls.close)(self.handle) };
    }
}

/// A capture running: frames are waited for one at a time, and it stops when dropped.
pub struct Capture<'d, 'sdk> {
    device: &'d mut Device<'sdk>,
    frame: Box<RawFrame>,
}

/// A frame in the SDK's buffer, until the next is waited for.
#[derive(Debug)]
pub struct Frame<'c> {
    /// Its width, in pixels.
    pub width: u16,
    /// Its height.
    pub height: u16,
    /// Its bits a sample, as the SDK says: 8 or 16.
    pub depth: u8,
    /// Its channels: 1 for raw, 3 for RGB.
    pub channels: u8,
    /// Its bytes a sample.
    pub element_bytes: u8,
    /// The SDK's index for it, which stays 0 on this camera.
    pub index: u32,
    /// Its samples, row after row.
    pub data: &'c [u8],
}

impl Capture<'_, '_> {
    /// The next frame, or a timeout after `timeout_ms`.
    pub fn wait(&mut self, timeout_ms: i32) -> Result<Frame<'_>> {
        let device = &mut *self.device;
        // SAFETY: the capture is running and its buffer allocated; the SDK fills `frame`,
        // pointing its buffer at the frame's header and samples, which stay put until the next
        // wait or the release, both of which need `&mut self`.
        Code(unsafe { (device.sdk.calls.wait)(device.handle, &mut *self.frame, timeout_ms) })
            .check("TUCAM_Buf_WaitForFrame")?;
        let f = &*self.frame;
        if f.buffer.is_null() {
            return Err(Error::hardware("the SDK gave a frame with no buffer"));
        }
        // SAFETY: the SDK's buffer holds the frame's header, of `header` bytes, then its
        // `image_size` bytes of samples; it lives until the release, and the borrow of `self`
        // keeps the next wait from overwriting it while the slice is held.
        let data = unsafe {
            std::slice::from_raw_parts(f.buffer.add(usize::from(f.header)), f.image_size as usize)
        };
        Ok(Frame {
            width: f.width,
            height: f.height,
            depth: f.depth,
            channels: f.channels,
            element_bytes: f.element_bytes,
            index: f.index,
            data,
        })
    }
}

impl Drop for Capture<'_, '_> {
    fn drop(&mut self) {
        let device = &mut *self.device;
        // SAFETY: the capture is running and no wait is in progress, as waits take
        // `&mut self`; stopping it, then releasing its buffer, is the header's order.
        unsafe {
            let _ = (device.sdk.calls.stop)(device.handle);
            let _ = (device.sdk.calls.buf_release)(device.handle);
        }
    }
}

#[cfg(test)]
mod tests;
