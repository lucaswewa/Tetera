//! `cargo xtask`: Tetera's workspace tasks. See the library's documentation.
//!
//! Run as `cargo-clean-first`, it is instead the cargo wrapper of `cargo xtask mutants`.

use std::process::ExitCode;

fn main() -> ExitCode {
    let mut args = std::env::args();
    let program = args.next().unwrap_or_default();
    let args: Vec<String> = args.collect();
    if xtask::mutants::is_wrapper(&program) {
        // Returns only if it couldn't become cargo.
        eprintln!("{}", xtask::mutants::wrap(&args));
        return ExitCode::from(101);
    }
    match xtask::cli::run(&args) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(message) => {
            eprintln!("xtask: {message}");
            ExitCode::from(2)
        }
    }
}
