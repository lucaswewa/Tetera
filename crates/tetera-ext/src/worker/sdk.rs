//! The Python SDK that this Tetera carries, so that a worker's side of the protocol is always
//! the server's own.

use std::path::Path;

macro_rules! file {
    ($name:literal) => {
        (
            $name,
            include_str!(concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../python/tetera-ext/src/tetera_ext/",
                $name
            )),
        )
    };
}

/// `tetera_ext`'s files: each one's name, and its text.
pub const FILES: &[(&str, &str)] = &[
    file!("__init__.py"),
    file!("artifacts.py"),
    file!("instrument.py"),
    file!("nodes.py"),
    file!("protocol.py"),
    file!("schema.py"),
    file!("shm.py"),
    file!("values.py"),
    file!("worker.py"),
    file!("workflows.py"),
];

/// Writes it into `folder`, as the package `tetera_ext`.
pub fn write(folder: &Path) -> std::io::Result<()> {
    let package = folder.join("tetera_ext");
    std::fs::create_dir_all(&package)?;
    for (name, text) in FILES {
        std::fs::write(package.join(name), text)?;
    }
    Ok(())
}
