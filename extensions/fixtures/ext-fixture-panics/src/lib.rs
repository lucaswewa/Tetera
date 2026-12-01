//! A fixture for the loader's tests (P2.02a): an extension whose description panics. The
//! SDK's glue catches the panic, and the host refuses the extension, with its message.

use tetera_ext_sdk::{Description, Extension};

/// The extension.
struct Panics;

impl Extension for Panics {
    fn describe(&self) -> Description {
        panic!("a fixture's describe panics")
    }
}

tetera_ext_sdk::export!(Panics);
