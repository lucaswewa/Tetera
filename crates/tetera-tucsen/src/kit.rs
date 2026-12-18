//! The kit: Tucsen's SDK loaded from the owner's Linux kit, behind the [`Sdk`] trait
//! (P5.03a, ADR-0046). Every `unsafe` call of the crate's driver is here.
//!
//! - **Loaded once a process,** from one folder, and never unloaded (see [`crate::sdk`]).
//! - **Initialised once a process,** however many users share it, and closed when the last
//!   goes: [`Kit::shared`] gives every caller the same kit while one lives.
//! - **One camera at a time:** the instrument has one, and a second open is refused.
//! - **A camera is a number** to its users, a [`Handle`]; the SDK's pointer stays here, and a
//!   number that isn't an open camera is refused before the SDK sees it.

use crate::sdk::{
    CONFIG, CapabilityRange, Code, Format, FrameInfo, GRABBER, Handle, LIBRARY, MICHROME_20,
    MIN_VERSION, PropertyRange, Roi, Sdk, UsbAddress, VENDOR, at_least, check_config, version,
};
use libloading::os::unix::{Library, RTLD_GLOBAL, RTLD_NOW};
use std::collections::BTreeMap;
use std::ffi::{CString, c_char, c_void};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, TryLockError, Weak};
use std::time::Duration;
use tetera_core::{Error, Result};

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

/// `TUCAM_VALUE_TEXT`.
#[repr(C)]
struct ValueText {
    id: i32,
    value: f64,
    text: *mut c_char,
    text_size: i32,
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

/// How often a capture being stopped is aborted again, while a wait holds on.
const ABORT_AGAIN: Duration = Duration::from_millis(10);

const _: () = assert!(std::mem::size_of::<RawFrame>() == 56);
const _: () = assert!(std::mem::offset_of!(RawFrame, buffer) == 48);
const _: () = assert!(std::mem::size_of::<ValueText>() == 32);
const _: () = assert!(std::mem::size_of::<Roi>() == 20);

type InitFn = unsafe extern "C" fn(*mut Init, i32) -> u32;
type UninitFn = unsafe extern "C" fn() -> u32;
type OpenFn = unsafe extern "C" fn(*mut Open) -> u32;
type HandleFn = unsafe extern "C" fn(*mut c_void) -> u32;
type InfoFn = unsafe extern "C" fn(*mut c_void, *mut ValueInfo) -> u32;
type CapaAttrFn = unsafe extern "C" fn(*mut c_void, *mut CapabilityRange) -> u32;
type CapaGetFn = unsafe extern "C" fn(*mut c_void, i32, *mut i32) -> u32;
type CapaSetFn = unsafe extern "C" fn(*mut c_void, i32, i32) -> u32;
type CapaTextFn = unsafe extern "C" fn(*mut c_void, *mut ValueText) -> u32;
type PropAttrFn = unsafe extern "C" fn(*mut c_void, *mut PropertyRange) -> u32;
type PropGetFn = unsafe extern "C" fn(*mut c_void, i32, *mut f64, i32) -> u32;
type PropSetFn = unsafe extern "C" fn(*mut c_void, i32, f64, i32) -> u32;
type RoiGetFn = unsafe extern "C" fn(*mut c_void, *mut Roi) -> u32;
type RoiSetFn = unsafe extern "C" fn(*mut c_void, Roi) -> u32;
type FrameFn = unsafe extern "C" fn(*mut c_void, *mut RawFrame) -> u32;
type StartFn = unsafe extern "C" fn(*mut c_void, u32) -> u32;
type WaitFn = unsafe extern "C" fn(*mut c_void, *mut RawFrame, i32) -> u32;

/// The SDK's calls the driver makes, from its loaded library.
struct Calls {
    init: InitFn,
    uninit: UninitFn,
    open: OpenFn,
    close: HandleFn,
    info: InfoFn,
    capa_attr: CapaAttrFn,
    capa_get: CapaGetFn,
    capa_set: CapaSetFn,
    capa_text: CapaTextFn,
    prop_attr: PropAttrFn,
    prop_get: PropGetFn,
    prop_set: PropSetFn,
    roi_get: RoiGetFn,
    roi_set: RoiSetFn,
    buf_alloc: FrameFn,
    buf_release: HandleFn,
    wait: WaitFn,
    start: StartFn,
    stop: HandleFn,
    abort: HandleFn,
}

/// The kit's two libraries, loaded, and their calls: once a process, never unloaded.
struct Loaded {
    dir: PathBuf,
    calls: Calls,
    // Kept, though never read: the SDK's own threads run in them.
    _libraries: [Library; 2],
}

/// The kit loaded in this process, once one has been.
static LOADED: Mutex<Option<&'static Loaded>> = Mutex::new(None);

/// One function from `library`, by its mangled `name`.
///
/// # Safety
///
/// `T` must be the function's type as the SDK's header declares it.
unsafe fn call<T: Copy>(library: &Library, name: &str) -> Result<T> {
    // SAFETY: the caller gives the function's type; the symbol lives as long as the library,
    // which is never unloaded.
    unsafe { library.get::<T>(name.as_bytes()) }
        .map(|symbol| *symbol)
        .map_err(|e| Error::not_found(format!("the SDK's library has no `{name}`: {e}")))
}

/// The kit's libraries from `dir`, loaded now or before; refused if this process loaded them
/// from another folder.
fn loaded(dir: &Path) -> Result<&'static Loaded> {
    let mut slot = lock(&LOADED);
    if let Some(loaded) = *slot {
        if loaded.dir != dir {
            return Err(Error::busy(format!(
                "this process loaded Tucsen's SDK from `{}` already, so it can't load it from \
                 `{}` too: the SDK stays loaded until the process ends",
                loaded.dir.display(),
                dir.display()
            )));
        }
        return Ok(loaded);
    }
    let load = |name: &str, flags| {
        let path = dir.join(name);
        // SAFETY: loading a library runs its initialisers. These are Tucsen's own, from the
        // owner's kit, made to be loaded by programs that call the SDK; nothing else in this
        // process calls into them while they load.
        unsafe { Library::open(Some(&path), flags) }
            .map_err(|e| Error::not_found(format!("`{}` doesn't load: {e}", path.display())))
    };
    let grabber = load(GRABBER, RTLD_NOW | RTLD_GLOBAL)?;
    let library = load(LIBRARY, RTLD_NOW)?;
    // SAFETY: each type is the function's as `TUCamApi.h` declares it: `TUCAMRET` is a 32-bit
    // enum, `HDTUCAM` a pointer, `BOOL` and `INT32` `i32`, `UINT32` `u32`, `DOUBLE` `f64`, and
    // each struct is `#[repr(C)]` with the header's fields in its order, `TUCAM_ROI_ATTR`
    // passed by value as the header has it. Default arguments are C++'s, so every one is
    // passed here.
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
            capa_text: call(
                &library,
                "_Z23TUCAM_Capa_GetValueTextP9_tagTUCAMP20_tagTUCAM_VALUE_TEXT",
            )?,
            prop_attr: call(
                &library,
                "_Z18TUCAM_Prop_GetAttrP9_tagTUCAMP19_tagTUCAM_PROP_ATTR",
            )?,
            prop_get: call(&library, "_Z19TUCAM_Prop_GetValueP9_tagTUCAMiPdi")?,
            prop_set: call(&library, "_Z19TUCAM_Prop_SetValueP9_tagTUCAMidi")?,
            roi_get: call(
                &library,
                "_Z16TUCAM_Cap_GetROIP9_tagTUCAMP18_tagTUCAM_ROI_ATTR",
            )?,
            roi_set: call(
                &library,
                "_Z16TUCAM_Cap_SetROIP9_tagTUCAM18_tagTUCAM_ROI_ATTR",
            )?,
            buf_alloc: call(&library, "_Z15TUCAM_Buf_AllocP9_tagTUCAMP15_tagTUCAM_FRAME")?,
            buf_release: call(&library, "_Z17TUCAM_Buf_ReleaseP9_tagTUCAM")?,
            wait: call(
                &library,
                "_Z22TUCAM_Buf_WaitForFrameP9_tagTUCAMP15_tagTUCAM_FRAMEi",
            )?,
            start: call(&library, "_Z15TUCAM_Cap_StartP9_tagTUCAMj")?,
            stop: call(&library, "_Z14TUCAM_Cap_StopP9_tagTUCAM")?,
            abort: call(&library, "_Z19TUCAM_Buf_AbortWaitP9_tagTUCAM")?,
        }
    };
    let loaded: &'static Loaded = Box::leak(Box::new(Loaded {
        dir: dir.to_path_buf(),
        calls,
        _libraries: [library, grabber],
    }));
    *slot = Some(loaded);
    Ok(loaded)
}

/// How many users hold the SDK initialised: it is initialised when the first comes and closed
/// when the last goes, so a user that comes while the last is still going keeps it open,
/// rather than racing its close.
#[derive(Debug, Default)]
pub struct Inits {
    users: usize,
}

impl Inits {
    /// One more user, initialising the SDK with `init` if it is the first; on `init`'s
    /// failure, none.
    pub fn acquire(&mut self, init: impl FnOnce() -> Result<()>) -> Result<()> {
        if self.users == 0 {
            init()?;
        }
        self.users += 1;
        Ok(())
    }

    /// One user fewer, closing the SDK with `uninit` if it was the last.
    pub fn release(&mut self, uninit: impl FnOnce()) {
        self.users = self.users.saturating_sub(1);
        if self.users == 0 {
            uninit();
        }
    }

    /// How many hold it.
    pub fn users(&self) -> usize {
        self.users
    }
}

/// The process's SDK: its users, what it found, and the kit while one lives.
struct Process {
    inits: Inits,
    cameras: u32,
    // The path given to `TUCAM_Api_Init`, which the SDK may keep: it lives while the SDK is
    // initialised.
    config: Option<CString>,
    kit: Weak<Kit>,
}

static PROCESS: Mutex<Process> = Mutex::new(Process {
    inits: Inits { users: 0 },
    cameras: 0,
    config: None,
    kit: Weak::new(),
});

/// Whether the SDK is initialised in this process: while a kit lives, or a kit going is closing
/// it.
pub fn initialised() -> bool {
    lock(&PROCESS).inits.users() > 0
}

/// A lock that a panic elsewhere doesn't make useless: what it guards stays consistent.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The cameras open through a kit, by their numbers: one at a time.
#[derive(Debug)]
pub struct Opened<T> {
    next: u64,
    cameras: BTreeMap<Handle, T>,
}

impl<T> Default for Opened<T> {
    fn default() -> Self {
        Opened {
            next: 0,
            cameras: BTreeMap::new(),
        }
    }
}

impl<T> Opened<T> {
    /// Admits a camera opened as `camera`, numbering it; refused while another is open, as
    /// the instrument has one camera.
    pub fn admit(&mut self, found: u32, camera: impl FnOnce() -> Result<T>) -> Result<Handle> {
        if let Some(open) = self.cameras.keys().next() {
            return Err(Error::busy(format!(
                "camera {} is open already, of the {found} the SDK found: Tetera drives one \
                 camera",
                open.0
            )));
        }
        let camera = camera()?;
        self.next += 1;
        let handle = Handle(self.next);
        self.cameras.insert(handle, camera);
        Ok(handle)
    }

    /// The camera open, if one is.
    pub fn any(&self) -> Option<Handle> {
        self.cameras.keys().next().copied()
    }

    /// The camera numbered `handle`, or a refusal naming it.
    pub fn get(&self, handle: Handle) -> Result<&T> {
        self.cameras
            .get(&handle)
            .ok_or_else(|| Error::invalid_argument(format!("no camera {} is open", handle.0)))
    }

    /// Forgets the camera numbered `handle`, giving it back.
    pub fn remove(&mut self, handle: Handle) -> Result<T> {
        self.cameras
            .remove(&handle)
            .ok_or_else(|| Error::invalid_argument(format!("no camera {} is open", handle.0)))
    }

    /// Every camera open, forgotten.
    pub fn drain(&mut self) -> Vec<(Handle, T)> {
        std::mem::take(&mut self.cameras).into_iter().collect()
    }
}

/// A camera open in the SDK: its pointer, and its capture's frame while one runs.
struct Camera {
    pointer: Pointer,
    frame: Mutex<Option<Box<Slot>>>,
    /// Whether its capture runs: held while it starts, and stops, so an abort never comes
    /// between. Taken after `frame`, never before.
    running: Mutex<bool>,
}

/// The SDK's pointer for a camera.
#[derive(Clone, Copy)]
struct Pointer(*mut c_void);

// SAFETY: the SDK's handle is an address the SDK gave, used only in its calls, which Tucsen's
// samples make from more than one thread: the Linux kit's sample waits for frames on a thread
// of its own (`waittingthread.h`) while its window sets properties.
unsafe impl Send for Pointer {}
// SAFETY: as above; sharing the address only lets threads make the SDK's calls with it.
unsafe impl Sync for Pointer {}

/// A capture's `TUCAM_FRAME`, at one address while the capture runs, as the SDK writes into
/// it on each wait.
struct Slot(RawFrame);

// SAFETY: the frame's buffer is the SDK's, valid on any thread until the capture is
// released, and the slot is only ever reached through its camera's mutex.
unsafe impl Send for Slot {}

/// Tucsen's SDK, loaded and initialised: shared by everything in the process that uses it.
pub struct Kit {
    loaded: &'static Loaded,
    /// How many cameras the SDK found when it started, or last restarted.
    cameras: AtomicU32,
    open: Mutex<Opened<Arc<Camera>>>,
}

impl Kit {
    /// The process's kit: the one alive, or one loaded from the kit's folder `dir` and
    /// initialised, the SDK's files going in `config_dir`. Refused if the kit is older than
    /// [`MIN_VERSION`], or its version can't be read; then if `/etc/tucam/tuusb.conf` doesn't
    /// list the camera; and if this process loaded another kit.
    pub fn shared(dir: &Path, config_dir: &Path) -> Result<Arc<Kit>> {
        let found = version(dir).ok_or_else(|| {
            Error::not_found(format!(
                "`{}` has no version Tetera can read in `{LIBRARY}`: Tetera needs Tucsen's \
                 Linux kit, {MIN_VERSION} or later",
                dir.display()
            ))
        })?;
        if at_least(&found, MIN_VERSION) != Some(true) {
            return Err(Error::not_found(format!(
                "the kit in `{}` is {found}, older than {MIN_VERSION}, the oldest Tetera \
                 drives: unpack Tucsen's newer Linux kit",
                dir.display()
            )));
        }
        check_config(Path::new(CONFIG), VENDOR, MICHROME_20)?;
        let loaded = loaded(dir)?;
        let mut process = lock(&PROCESS);
        if let Some(kit) = process.kit.upgrade() {
            return Ok(kit);
        }
        let mut cameras = process.cameras;
        let mut config = process.config.take();
        let result = process.inits.acquire(|| {
            let mut path = config_dir.as_os_str().to_owned();
            path.push("/");
            let path = CString::new(path.into_encoded_bytes())
                .map_err(|_| Error::invalid_argument("the SDK's folder has a NUL in its path"))?;
            let mut init = Init {
                cameras: 0,
                host_index: 0,
                config_path: path.as_ptr(),
            };
            // SAFETY: `init` points at a `TUCAM_INIT` whose path is a NUL-ended string, kept
            // in `Process::config` for as long as the SDK is initialised; the SDK writes the
            // cameras' count into it.
            Code(unsafe { (loaded.calls.init)(&mut init, 1_000) }).check("TUCAM_Api_Init")?;
            cameras = init.cameras;
            config = Some(path);
            Ok(())
        });
        process.config = config;
        result?;
        process.cameras = cameras;
        let kit = Arc::new(Kit {
            loaded,
            cameras: AtomicU32::new(cameras),
            open: Mutex::new(Opened::default()),
        });
        process.kit = Arc::downgrade(&kit);
        Ok(kit)
    }

    fn camera(&self, handle: Handle) -> Result<Arc<Camera>> {
        lock(&self.open).get(handle).cloned()
    }

    /// Stops a camera's capture, if one runs, and releases its buffer.
    fn stop_camera(&self, camera: &Camera) {
        // A wait in progress holds the frame's lock until a frame comes, or it is aborted.
        let mut slot = loop {
            match camera.frame.try_lock() {
                Ok(slot) => break slot,
                Err(TryLockError::Poisoned(p)) => break p.into_inner(),
                Err(TryLockError::WouldBlock) => {
                    self.abort_camera(camera);
                    std::thread::sleep(ABORT_AGAIN);
                }
            }
        };
        let mut running = lock(&camera.running);
        if slot.take().is_some() {
            // SAFETY: the camera is open and its capture running; holding its frame's lock,
            // no wait is in progress, and holding `running`, no abort. Stopping, then
            // releasing, is the header's order.
            unsafe {
                let _ = (self.loaded.calls.stop)(camera.pointer.0);
                let _ = (self.loaded.calls.buf_release)(camera.pointer.0);
            }
        }
        *running = false;
    }

    /// Interrupts a wait in progress on the camera, if its capture runs.
    fn abort_camera(&self, camera: &Camera) {
        let running = lock(&camera.running);
        if *running {
            // SAFETY: the camera is open and its capture running, and holding `running`, it
            // isn't starting or stopping: the header's `TUCAM_Buf_AbortWait` is for a wait in
            // progress on another thread, as Tucsen's sample calls it, and does nothing
            // without one.
            let _ = unsafe { (self.loaded.calls.abort)(camera.pointer.0) };
        }
    }
}

impl Drop for Kit {
    fn drop(&mut self) {
        let open = lock(&self.open).drain();
        for (_, camera) in open {
            self.stop_camera(&camera);
            // SAFETY: the camera is open, and its capture stopped; nothing else holds it, as
            // the kit is going.
            let _ = unsafe { (self.loaded.calls.close)(camera.pointer.0) };
        }
        let mut process = lock(&PROCESS);
        let Process { inits, config, .. } = &mut *process;
        let uninit = self.loaded.calls.uninit;
        inits.release(|| {
            // SAFETY: no kit uses the SDK now: this was the last user, and its cameras are
            // closed. A kit made since, while this one was going, counts as a user, so the
            // SDK isn't closed under it.
            let _ = unsafe { uninit() };
            // The path the SDK was given lives as long as it is initialised.
            *config = None;
        });
    }
}

impl Sdk for Kit {
    fn cameras(&self) -> u32 {
        self.cameras.load(Ordering::SeqCst)
    }

    /// Refused also while another kit, going, still holds the SDK: it restarts only for its
    /// one user. If it doesn't initialise again, it finds no camera until restarted.
    fn restart(&self) -> Result<u32> {
        let open = lock(&self.open);
        if let Some(camera) = open.any() {
            return Err(Error::busy(format!(
                "camera {} is open: the SDK restarts only with none open",
                camera.0
            )));
        }
        let mut process = lock(&PROCESS);
        if process.inits.users() != 1 {
            return Err(Error::busy(
                "another kit, going, still holds the SDK: it restarts only for one",
            ));
        }
        let path = process
            .config
            .as_ref()
            .ok_or_else(|| {
                Error::internal("the SDK is initialised, but its folder's path wasn't kept")
            })?
            .as_ptr();
        self.cameras.store(0, Ordering::SeqCst);
        let mut init = Init {
            cameras: 0,
            host_index: 0,
            config_path: path,
        };
        // SAFETY: no camera is open through this kit, its only user, and holding `open` none
        // opens, and holding `PROCESS` no kit comes or goes: nothing calls the SDK while it is
        // closed and initialised again. `init` points at a `TUCAM_INIT` whose path is the
        // NUL-ended string kept in `Process::config`, which lives while the SDK is initialised.
        let found = unsafe {
            let _ = (self.loaded.calls.uninit)();
            Code((self.loaded.calls.init)(&mut init, 1_000)).check("TUCAM_Api_Init")
        };
        found.map_err(|e| {
            e.context("restarting the SDK, which finds no camera until it restarts")
        })?;
        self.cameras.store(init.cameras, Ordering::SeqCst);
        process.cameras = init.cameras;
        Ok(init.cameras)
    }

    fn device(&self) -> Option<UsbAddress> {
        crate::device::plugged(Path::new(crate::device::SYS))
    }

    fn open(&self, index: u32) -> Result<Handle> {
        let cameras = self.cameras();
        if index >= cameras {
            return Err(Error::not_found(format!(
                "the SDK found {cameras} cameras, so there is no camera {index}: is it attached \
                 to WSL (`cargo xtask doctor` says), and listed in `{CONFIG}`?",
            )));
        }
        lock(&self.open).admit(cameras, || {
            let mut open = Open {
                index,
                handle: std::ptr::null_mut(),
            };
            // SAFETY: `open` points at a `TUCAM_OPEN`; the SDK writes the camera's handle in.
            Code(unsafe { (self.loaded.calls.open)(&mut open) }).check("TUCAM_Dev_Open")?;
            if open.handle.is_null() {
                return Err(Error::hardware(
                    "the SDK opened the camera but gave no handle",
                ));
            }
            Ok(Arc::new(Camera {
                pointer: Pointer(open.handle),
                frame: Mutex::new(None),
                running: Mutex::new(false),
            }))
        })
    }

    fn close(&self, camera: Handle) -> Result<()> {
        let camera = lock(&self.open).remove(camera)?;
        self.stop_camera(&camera);
        // SAFETY: the camera was open, and is now forgotten, its capture stopped.
        Code(unsafe { (self.loaded.calls.close)(camera.pointer.0) }).check("TUCAM_Dev_Close")
    }

    fn info(&self, camera: Handle, id: i32) -> Result<(i32, String)> {
        let camera = self.camera(camera)?;
        let mut text = [0 as c_char; 128];
        let mut value = ValueInfo {
            id,
            value: 0,
            text: text.as_mut_ptr(),
            text_size: text.len() as i32,
        };
        // SAFETY: the camera is open; `value` points at a `TUCAM_VALUE_INFO` whose text is a
        // buffer of the size it says, which the SDK writes a NUL-ended string into, or not.
        Code(unsafe { (self.loaded.calls.info)(camera.pointer.0, &mut value) })
            .check(&format!("TUCAM_Dev_GetInfo of {id:#x}"))?;
        Ok((value.value, text_of(&text)))
    }

    fn capability_range(&self, camera: Handle, id: i32) -> Result<CapabilityRange> {
        let camera = self.camera(camera)?;
        let mut range = CapabilityRange {
            id,
            ..Default::default()
        };
        // SAFETY: the camera is open; `range` points at a `TUCAM_CAPA_ATTR` with its id set.
        Code(unsafe { (self.loaded.calls.capa_attr)(camera.pointer.0, &mut range) })
            .check(&format!("TUCAM_Capa_GetAttr of {id:#x}"))?;
        Ok(range)
    }

    fn capability(&self, camera: Handle, id: i32) -> Result<i32> {
        let camera = self.camera(camera)?;
        let mut value = 0;
        // SAFETY: the camera is open; the SDK writes one `INT32` through the pointer.
        Code(unsafe { (self.loaded.calls.capa_get)(camera.pointer.0, id, &mut value) })
            .check(&format!("TUCAM_Capa_GetValue of {id:#x}"))?;
        Ok(value)
    }

    fn set_capability(&self, camera: Handle, id: i32, value: i32) -> Result<()> {
        let camera = self.camera(camera)?;
        // SAFETY: the camera is open; the call takes only values.
        Code(unsafe { (self.loaded.calls.capa_set)(camera.pointer.0, id, value) })
            .check(&format!("TUCAM_Capa_SetValue of {id:#x} to {value}"))
    }

    fn capability_text(&self, camera: Handle, id: i32, value: i32) -> Result<String> {
        let camera = self.camera(camera)?;
        let mut text = [0 as c_char; 128];
        let mut value_text = ValueText {
            id,
            value: f64::from(value),
            text: text.as_mut_ptr(),
            text_size: text.len() as i32,
        };
        // SAFETY: the camera is open; `value_text` points at a `TUCAM_VALUE_TEXT` whose text
        // is a buffer of the size it says, which the SDK writes a NUL-ended string into.
        Code(unsafe { (self.loaded.calls.capa_text)(camera.pointer.0, &mut value_text) })
            .check(&format!("TUCAM_Capa_GetValueText of {id:#x} at {value}"))?;
        Ok(text_of(&text))
    }

    fn property_range(&self, camera: Handle, id: i32, channel: i32) -> Result<PropertyRange> {
        let camera = self.camera(camera)?;
        let mut range = PropertyRange {
            id,
            channel,
            ..Default::default()
        };
        // SAFETY: the camera is open; `range` points at a `TUCAM_PROP_ATTR` with its id and
        // channel set.
        Code(unsafe { (self.loaded.calls.prop_attr)(camera.pointer.0, &mut range) })
            .check(&format!("TUCAM_Prop_GetAttr of {id:#x}"))?;
        Ok(range)
    }

    fn property(&self, camera: Handle, id: i32, channel: i32) -> Result<f64> {
        let camera = self.camera(camera)?;
        let mut value = 0.0;
        // SAFETY: the camera is open; the SDK writes one `DOUBLE` through the pointer.
        Code(unsafe { (self.loaded.calls.prop_get)(camera.pointer.0, id, &mut value, channel) })
            .check(&format!(
                "TUCAM_Prop_GetValue of {id:#x} on channel {channel}"
            ))?;
        Ok(value)
    }

    fn set_property(&self, camera: Handle, id: i32, channel: i32, value: f64) -> Result<()> {
        let camera = self.camera(camera)?;
        // SAFETY: the camera is open; the call takes only values.
        Code(unsafe { (self.loaded.calls.prop_set)(camera.pointer.0, id, value, channel) }).check(
            &format!("TUCAM_Prop_SetValue of {id:#x} on channel {channel} to {value}"),
        )
    }

    fn roi(&self, camera: Handle) -> Result<Roi> {
        let camera = self.camera(camera)?;
        let mut roi = Roi::default();
        // SAFETY: the camera is open; the SDK fills the `TUCAM_ROI_ATTR` the pointer points at.
        Code(unsafe { (self.loaded.calls.roi_get)(camera.pointer.0, &mut roi) })
            .check("TUCAM_Cap_GetROI")?;
        Ok(roi)
    }

    fn set_roi(&self, camera: Handle, roi: Roi) -> Result<()> {
        let camera = self.camera(camera)?;
        // SAFETY: the camera is open; the call takes its `TUCAM_ROI_ATTR` by value.
        Code(unsafe { (self.loaded.calls.roi_set)(camera.pointer.0, roi) })
            .check("TUCAM_Cap_SetROI")
    }

    /// The SDK's buffer is asked for one frame, as Tucsen's samples do: it queues two of its
    /// own whatever is asked ("Can get 2 frames"); asked for two, each wait returned a pair,
    /// halving every rate, and asked for eight, it crashed (P5.01b).
    fn start(&self, camera: Handle, format: Format) -> Result<()> {
        let camera = self.camera(camera)?;
        let mut slot = lock(&camera.frame);
        if slot.is_some() {
            return Err(Error::busy("the camera's capture is running already"));
        }
        // SAFETY: an all-zero `TUCAM_FRAME` is a valid one: numbers, and a null buffer.
        let mut frame: Box<Slot> = Box::new(Slot(unsafe { std::mem::zeroed() }));
        frame.0.format_wanted = format as u8;
        frame.0.reserved_frames = 1;
        // SAFETY: the camera is open; `frame` asks for a format and a number of frames, and
        // the SDK allocates its buffer and fills in the rest. Boxed, it stays at one address
        // until the capture is released.
        Code(unsafe { (self.loaded.calls.buf_alloc)(camera.pointer.0, &mut frame.0) })
            .check("TUCAM_Buf_Alloc")?;
        // SAFETY: the camera is open and its buffer allocated; 0 is `TUCCM_SEQUENCE`.
        let started = Code(unsafe { (self.loaded.calls.start)(camera.pointer.0, 0) });
        if let Err(e) = started.check("TUCAM_Cap_Start") {
            // SAFETY: the buffer was allocated above, and nothing waits on it.
            let _ = unsafe { (self.loaded.calls.buf_release)(camera.pointer.0) };
            return Err(e);
        }
        *slot = Some(frame);
        *lock(&camera.running) = true;
        Ok(())
    }

    fn wait(
        &self,
        camera: Handle,
        timeout_ms: i32,
        frame: &mut dyn FnMut(FrameInfo, &[u8]),
    ) -> Result<()> {
        let camera = self.camera(camera)?;
        let mut slot = lock(&camera.frame);
        let Some(raw) = slot.as_mut() else {
            return Err(Error::invalid_argument(
                "the camera's capture isn't running",
            ));
        };
        // SAFETY: the capture is running and its buffer allocated; the SDK fills the frame,
        // pointing its buffer at the frame's header and samples, which stay put until the next
        // wait or the release, both of which need the lock held here.
        Code(unsafe { (self.loaded.calls.wait)(camera.pointer.0, &mut raw.0, timeout_ms) })
            .check("TUCAM_Buf_WaitForFrame")?;
        let f = &raw.0;
        if f.buffer.is_null() {
            return Err(Error::hardware("the SDK gave a frame with no buffer"));
        }
        // SAFETY: the SDK's buffer holds the frame's header, of `header` bytes, then its
        // `image_size` bytes of samples; it lives until the release, and the lock held keeps
        // the next wait from overwriting it while the slice is lent.
        let data = unsafe {
            std::slice::from_raw_parts(f.buffer.add(usize::from(f.header)), f.image_size as usize)
        };
        frame(
            FrameInfo {
                width: f.width,
                height: f.height,
                depth: f.depth,
                channels: f.channels,
                element_bytes: f.element_bytes,
                index: f.index,
                size: f.image_size,
            },
            data,
        );
        Ok(())
    }

    fn stop(&self, camera: Handle) -> Result<()> {
        let camera = self.camera(camera)?;
        self.stop_camera(&camera);
        Ok(())
    }

    fn abort(&self, camera: Handle) {
        if let Ok(camera) = self.camera(camera) {
            self.abort_camera(&camera);
        }
    }
}

/// The text of a NUL-ended buffer the SDK wrote, or all of it if it wrote no NUL.
fn text_of(buffer: &[c_char]) -> String {
    let bytes: Vec<u8> = buffer
        .iter()
        .take_while(|&&c| c != 0)
        .map(|&c| c as u8)
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

#[cfg(test)]
mod tests;
