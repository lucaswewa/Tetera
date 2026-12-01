//! A `.tetx` written (ADR-0025): for the tests, the examples and `cargo xtask ext pack`
//! (P2.08a).

use crate::package::check_name;
use std::io::{Cursor, Write};
use tetera_core::{Error, Result};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, DateTime, ZipWriter};

/// Writes a package in memory: each file deflated, in the order given, dated 1980-01-01, so
/// that the same files make the same package, byte for byte, and the same SHA-256.
pub struct Writer {
    zip: ZipWriter<Cursor<Vec<u8>>>,
}

impl Default for Writer {
    fn default() -> Self {
        Self::new()
    }
}

impl Writer {
    /// An empty package.
    pub fn new() -> Self {
        Self {
            zip: ZipWriter::new(Cursor::new(Vec::new())),
        }
    }

    /// Adds a file, its name checked as the reader checks it.
    pub fn file(&mut self, name: &str, bytes: &[u8]) -> Result<&mut Self> {
        check_name(name).map_err(|r| Error::invalid_argument(r.reason))?;
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .last_modified_time(DateTime::default())
            .unix_permissions(0o644);
        let failed = |e: &dyn std::fmt::Display| Error::internal(format!("writing `{name}`: {e}"));
        self.zip.start_file(name, options).map_err(|e| failed(&e))?;
        self.zip.write_all(bytes).map_err(|e| failed(&e))?;
        Ok(self)
    }

    /// The package's bytes.
    pub fn finish(self) -> Result<Vec<u8>> {
        let cursor = self
            .zip
            .finish()
            .map_err(|e| Error::internal(format!("finishing the package: {e}")))?;
        Ok(cursor.into_inner())
    }
}
