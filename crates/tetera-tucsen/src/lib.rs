//! Tetera's driver for Tucsen's cameras, the MIChrome 20 first (M5).
//!
//! - **The SDK is the owner's,** Tucsen's Linux kit, outside the repository (ADR-0002): found
//!   at the folder `TETERA_TUCSEN_SDK` names, and loaded at run time, [`sdk`].
//! - **The probe** (P5.01b, M1's deferred spike) measures what the camera gives through
//!   USB/IP and the SDK: its rate, the gaps between its frames, and the frames that come
//!   broken, [`probe`], from the measures in [`measure`].
//!
//! - **The camera in WSL** (P5.01c): found by its USB ids, and whether its node opens, [`device`];
//!   the SDK's place and version, [`sdk::locate`] and [`sdk::version`], for `cargo xtask doctor`.
//! - **The SDK behind a trait** (P5.03a, ADR-0046): [`sdk::Sdk`], the calls the driver makes;
//!   the loaded kit behind it, once a process and one camera at a time, [`kit`]; and sessions,
//!   recorded on the camera and played back without it, [`session`].
//!
//! - **The camera opened** (P5.03a′): by Tetera's own driver, [`driver::Tucsen`], each
//!   setting the camera offers set as Tetera says and read back, nothing left to what the SDK
//!   remembers, [`settings`].
//! - **What the camera can do** (P5.03a″), read at open: its modes by their sizes, the
//!   exposure's and gain's ranges in each mode at each depth, and each mode's rate from its rows'
//!   time, as `tetera-hal`'s capabilities, [`capabilities`].
//! - **The camera configured** (P5.03a‴): its mode, depth, ROI, exposure and gain checked
//!   before the SDK is called, set in order and read back, and set back when one doesn't hold,
//!   [`configure`].
//! - **Frames** (P5.03b): the driver is `tetera-hal`'s `Camera`; a stream's thread waits for
//!   each frame, lays it out as the HAL says, numbers and times it, and a stop aborts the SDK's
//!   wait, which keeps no timeout, [`stream`].
//! - **Frames checked** (P5.03b′): gaps told from late frames by the frames' pace, a camera gone
//!   silent ended by a watchdog, and broken frames dropped, each said with its reason; and what
//!   a stream gave, [`measure::Tally`].
//! - **The camera unplugged, as the SDK sees it** (P5.03c): the SDK says nothing when the camera
//!   goes, so where it is plugged in is watched, [`Sdk::device`](sdk::Sdk::device), a signal a
//!   session records when it changes; it opens again once the SDK restarts,
//!   [`Sdk::restart`](sdk::Sdk::restart); [`unplug`], the steps of it, and
//!   [`device::detach`], `usbipd detach`.
//! - **Reconnecting** (P5.03c′): each camera's watch, a thread of its own, says it gone,
//!   unplugged or silent, and back, the SDK restarted and the camera opened, set and configured
//!   as it was, and streaming again into the same sink; refused while it is gone,
//!   [`driver::watch`].

pub mod capabilities;
pub mod configure;
pub mod device;
pub mod driver;
pub mod kit;
pub mod measure;
pub mod probe;
pub mod sdk;
pub mod session;
pub mod settings;
pub mod stream;
pub mod unplug;

#[cfg(test)]
mod testing;

/// Whether tests and smoke runs that need the camera should run: `TETERA_TUCSEN=1`.
pub fn tests_enabled() -> bool {
    enabled(std::env::var("TETERA_TUCSEN").ok().as_deref())
}

/// Whether a switch's `value` turns it on: 1, true, yes or on.
fn enabled(value: Option<&str>) -> bool {
    value.is_some_and(|v| {
        ["1", "true", "yes", "on"]
            .iter()
            .any(|on| v.trim().eq_ignore_ascii_case(on))
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_switch_is_on_only_when_said_so() {
        for on in ["1", "true", "YES", " on "] {
            assert!(super::enabled(Some(on)), "{on}");
        }
        for off in [None, Some(""), Some("0"), Some("no"), Some("off")] {
            assert!(!super::enabled(off), "{off:?}");
        }
    }
}
