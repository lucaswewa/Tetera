//! `ext-hello`, the smallest Rust extension of Tetera (P2.02a, ADR-0026): it only describes
//! itself, a node it will run in P2.02b. Its crate needs no unsafe code: the SDK's `export!`
//! makes its library's symbol and table.

use tetera_ext_sdk::{Description, Extension};

/// The extension.
struct Hello;

impl Extension for Hello {
    fn describe(&self) -> Description {
        Description::nodes(["hello.greet"])
    }
}

tetera_ext_sdk::export!(Hello);
