//! Why a package is refused, and by which guard (ADR-0025).

use std::fmt;

/// The guard that refused a package.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Guard {
    /// Not a zip that can be read, or one with data before it.
    Zip,
    /// More entries than the limit.
    Entries,
    /// More bytes unpacked than the limit, by what the entries say.
    Size,
    /// An entry's name that leaves the package's folder: `..`, or an absolute path.
    Traversal,
    /// An entry's name that isn't a plain relative path: not UTF-8, empty, an empty or `.`
    /// part, a backslash, a control character.
    Name,
    /// Two entries named the same, or differing only in case; or a file where another entry
    /// needs a folder.
    Duplicate,
    /// A symbolic link, or anything else that is neither a file nor a folder.
    Link,
    /// An encrypted entry.
    Encrypted,
    /// An entry compressed other than stored or deflated (Q57).
    Method,
    /// An entry that unpacks to more than it says.
    Overrun,
    /// An entry that fails its checksum, doesn't inflate, or unpacks to less than it says.
    Checksum,
    /// No manifest, or one that isn't sound.
    Manifest,
    /// A manifest whose extension API range excludes this Tetera's.
    Api,
    /// A path the manifest needs that isn't in the package.
    Missing,
    /// A panel that isn't sound (P2.07b).
    Panel,
    /// A Rust library that isn't built for this platform: Linux on x86-64 (ADR-0003).
    Platform,
    /// The package couldn't be read.
    Io,
}

/// A package refused: by which guard, and why, in words for its author.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    /// The guard that refused it.
    pub guard: Guard,
    /// Why.
    pub reason: String,
}

impl Refusal {
    /// A refusal by `guard`, for `reason`.
    pub fn new(guard: Guard, reason: impl Into<String>) -> Self {
        Self {
            guard,
            reason: reason.into(),
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.reason)
    }
}

impl std::error::Error for Refusal {}

impl From<Refusal> for tetera_core::Error {
    fn from(refusal: Refusal) -> Self {
        tetera_core::Error::invalid_argument(format!("the package is refused: {refusal}"))
    }
}
