//! The camera as WSL sees it once attached (P5.01c, ADR-0045): a USB device found by its ids
//! in `/sys`, and its node in `/dev`, which Tucsen's SDK opens through its own libusb.
//!
//! Both trees are parameters, so tests make up their own.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};

/// Where Linux lists USB devices.
pub const SYS: &str = "/sys/bus/usb/devices";
/// Where their nodes are.
pub const DEV: &str = "/dev/bus/usb";

/// A USB device, as `/sys` describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsbDevice {
    /// Its name in `/sys`, its port's path: `2-1`.
    pub name: String,
    /// Its bus's number.
    pub bus: u32,
    /// Its address on the bus.
    pub address: u32,
    /// Its speed, in Mb/s: 5000 for USB 3's SuperSpeed, 480 for USB 2.
    pub speed_mbps: Option<u32>,
    /// What it calls itself.
    pub product: Option<String>,
    /// Its node: `<dev>/<bus>/<address>`, each of three digits.
    pub node: PathBuf,
}

/// The devices under `sys` with the ids `vendor:product`, in their names' order, their nodes
/// under `dev`.
pub fn find(sys: &Path, dev: &Path, vendor: u16, product: u16) -> Vec<UsbDevice> {
    let Ok(entries) = std::fs::read_dir(sys) else {
        return Vec::new();
    };
    let mut found: Vec<UsbDevice> = entries
        .filter_map(|entry| {
            let dir = entry.ok()?.path();
            let read = |file: &str| {
                std::fs::read_to_string(dir.join(file))
                    .ok()
                    .map(|text| text.trim().to_string())
            };
            let id = |file: &str| u16::from_str_radix(&read(file)?, 16).ok();
            if id("idVendor")? != vendor || id("idProduct")? != product {
                return None;
            }
            let bus: u32 = read("busnum")?.parse().ok()?;
            let address: u32 = read("devnum")?.parse().ok()?;
            Some(UsbDevice {
                name: dir.file_name()?.to_string_lossy().into_owned(),
                bus,
                address,
                speed_mbps: read("speed")
                    .and_then(|s| s.parse::<f64>().ok())
                    .map(|s| s as u32),
                product: read("product").filter(|p| !p.is_empty()),
                node: dev.join(format!("{bus:03}")).join(format!("{address:03}")),
            })
        })
        .collect();
    found.sort_by(|a, b| a.name.cmp(&b.name));
    found
}

/// Where the MIChrome 20 is plugged in, by `sys`, if it is: the first found (P5.03c).
pub fn plugged(sys: &Path) -> Option<crate::sdk::UsbAddress> {
    find(
        sys,
        Path::new(DEV),
        crate::sdk::VENDOR,
        crate::sdk::MICHROME_20,
    )
    .first()
    .map(|d| crate::sdk::UsbAddress {
        bus: d.bus,
        address: d.address,
    })
}

/// `usbipd-win`'s program, as WSL reaches it.
pub const USBIPD: &str = "/mnt/c/Program Files/usbipd-win/usbipd.exe";

/// Detaches the MIChrome 20 from WSL through `usbipd-win`, which WSL sees as its unplugging:
/// the task that attaches it attaches it again a few seconds later (P5.01c). For tests and
/// trials of the camera's going; no administrator is needed.
pub fn detach() -> tetera_core::Result<()> {
    let id = format!("{:04x}:{:04x}", crate::sdk::VENDOR, crate::sdk::MICHROME_20);
    let out = std::process::Command::new(USBIPD)
        .args(["detach", "--hardware-id", &id])
        .output()
        .map_err(|e| tetera_core::Error::not_found(format!("`{USBIPD}` doesn't run: {e}")))?;
    if out.status.success() {
        return Ok(());
    }
    Err(tetera_core::Error::hardware(format!(
        "`usbipd detach --hardware-id {id}` failed: {}",
        String::from_utf8_lossy(&out.stderr).trim()
    )))
}

/// Whether this process may use a device's node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Access {
    /// It opens for reading and writing, as the SDK opens it.
    Open,
    /// It is there, but not this user's to open.
    Denied,
    /// It isn't there.
    Missing,
    /// It didn't open, for this reason.
    Failed(String),
}

/// Whether `node` opens for reading and writing.
pub fn access(node: &Path) -> Access {
    match std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(node)
    {
        Ok(_) => Access::Open,
        Err(e) if e.kind() == ErrorKind::PermissionDenied => Access::Denied,
        Err(e) if e.kind() == ErrorKind::NotFound => Access::Missing,
        Err(e) => Access::Failed(e.to_string()),
    }
}

#[cfg(test)]
mod tests;
