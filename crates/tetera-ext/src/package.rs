//! A `.tetx` package read and checked (ADR-0025).
//!
//! A package is a zip with `manifest.toml` at its root. Reading it writes nothing: every guard
//! runs on the zip's central directory first, then every entry is unpacked, through a limit,
//! to nowhere, so that a package is refused before installing it writes a byte (P2.01b).
//!
//! The guards, in order:
//!
//! - **the zip:** one that can be read, beginning at its first byte;
//! - **the directory:** at most [`Limits::entries`] entries and [`Limits::bytes`] unpacked;
//!   names relative, `/`-separated and UTF-8, without `..`, `.`, empty parts, backslashes or
//!   control characters, none the same as another, nor differing only in case, and no file
//!   where another entry needs a folder; files and folders only, no links; nothing encrypted;
//!   stored or deflated only (Q57);
//! - **the manifest:** sound, and its extension API this Tetera's ([`Manifest::parse`]);
//!   every path it needs in the package;
//! - **the data:** each entry unpacked to exactly the bytes it says, and its checksum right;
//! - **the platform:** a Rust package's library an ELF shared object for x86-64 (ADR-0003).

use crate::manifest::{Code, Manifest};
use crate::panels::{self, Panel};
use crate::refusal::{Guard, Refusal};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::Path;
use tetera_core::Error;
use tetera_core::digest::{self, Sha256};
use zip::CompressionMethod;
use zip::ZipArchive;
use zip::read::{ArchiveOffset, Config};

/// The manifest's name, at the package's root.
pub const MANIFEST: &str = "manifest.toml";

/// The largest manifest.
pub const MAX_MANIFEST: u64 = 1 << 20;

/// What a package may hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Its entries, files and folders.
    pub entries: usize,
    /// Its bytes, unpacked.
    pub bytes: u64,
}

impl Default for Limits {
    /// 10,000 entries and 4 GiB.
    fn default() -> Self {
        Self {
            entries: 10_000,
            bytes: 4 << 30,
        }
    }
}

/// An entry of a package, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Its relative path, `/`-separated, without a trailing `/`.
    pub name: String,
    /// Its bytes, unpacked.
    pub size: u64,
    /// Whether it is a folder.
    pub folder: bool,
}

/// A package, read and checked: its manifest, its entries and its SHA-256.
#[derive(Debug, Clone)]
pub struct Package {
    manifest: Manifest,
    entries: Vec<Entry>,
    sha256: [u8; 32],
}

impl Package {
    /// Reads and checks a package, within the default [`Limits`].
    pub fn read<R: Read + Seek>(source: R) -> Result<Self, Refusal> {
        Self::read_with(source, Limits::default())
    }

    /// Reads and checks a package within `limits`.
    pub fn read_with<R: Read + Seek>(mut source: R, limits: Limits) -> Result<Self, Refusal> {
        let sha256 = hash(&mut source)?;
        let mut zip = ZipArchive::with_config(config(), source)
            .map_err(|e| Refusal::new(Guard::Zip, format!("the package isn't a zip: {e}")))?;
        let entries = directory(&zip, limits)?;
        let manifest = manifest(&mut zip, &entries)?;
        for path in manifest.code.paths() {
            if !entries.iter().any(|e| e.name == path && !e.folder) {
                return Err(Refusal::new(
                    Guard::Missing,
                    format!("the manifest needs `{path}`, which isn't in the package"),
                ));
            }
        }
        for id in &manifest.provides.panels {
            panel(&mut zip, &entries, &manifest, id)?;
        }
        let library = match &manifest.code {
            Code::Rust { library } => Some(library.as_str()),
            Code::Python { .. } => None,
        };
        let mut head = Head::default();
        for (index, entry) in entries.iter().enumerate() {
            if Some(entry.name.as_str()) == library {
                unpack(&mut zip, index, entry, &mut head)?;
            } else {
                unpack(&mut zip, index, entry, &mut io::sink())?;
            }
        }
        if let Some(library) = library {
            platform(library, &head.0)?;
        }
        Ok(Self {
            manifest,
            entries,
            sha256,
        })
    }

    /// Its manifest.
    pub fn manifest(&self) -> &Manifest {
        &self.manifest
    }

    /// Its entries, in the zip's order.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Its bytes, unpacked.
    pub fn unpacked(&self) -> u64 {
        self.entries.iter().map(|e| e.size).sum()
    }

    /// The SHA-256 of the package's bytes: the same package is the same, wherever it comes
    /// from.
    pub fn sha256(&self) -> [u8; 32] {
        self.sha256
    }

    /// The same, in lower-case hex.
    pub fn sha256_hex(&self) -> String {
        digest::hex(&self.sha256)
    }

    /// Unpacks the package into the folder `into`, which mustn't exist yet: `source` is read
    /// again, and must hold the same bytes, by their SHA-256. Each entry is written as it was
    /// checked, through the same limit. A failure leaves `into` part-written, for the caller
    /// to remove.
    pub fn unpack<R: Read + Seek>(&self, source: R, into: &Path) -> tetera_core::Result<()> {
        self.unpack_with(source, into, &mut |_| Ok(()))
    }

    /// The same, `before` told of each entry first, and able to stop the unpacking: for the
    /// tests' faults.
    pub(crate) fn unpack_with<R: Read + Seek>(
        &self,
        mut source: R,
        into: &Path,
        before: &mut dyn FnMut(&Entry) -> tetera_core::Result<()>,
    ) -> tetera_core::Result<()> {
        if hash(&mut source)? != self.sha256 {
            return Err(Error::invalid_argument(
                "the package changed after it was read",
            ));
        }
        let mut zip = ZipArchive::with_config(config(), source)
            .map_err(|e| Refusal::new(Guard::Zip, format!("the package isn't a zip: {e}")))?;
        let failed = |path: &Path, e: io::Error| {
            Error::internal(format!("{} can't be written: {e}", path.display()))
        };
        std::fs::create_dir(into).map_err(|e| failed(into, e))?;
        for (index, entry) in self.entries.iter().enumerate() {
            before(entry)?;
            let path = into.join(&entry.name);
            if entry.folder {
                std::fs::create_dir_all(&path).map_err(|e| failed(&path, e))?;
                continue;
            }
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).map_err(|e| failed(parent, e))?;
            }
            let mut file = File::create_new(&path).map_err(|e| failed(&path, e))?;
            unpack(&mut zip, index, entry, &mut file)?;
            file.sync_all().map_err(|e| failed(&path, e))?;
        }
        Ok(())
    }
}

/// How a package is opened: from its first byte, nothing before it.
fn config() -> Config {
    Config {
        archive_offset: ArchiveOffset::Known(0),
    }
}

/// Checks an entry's name: relative, `/`-separated, in plain parts.
pub(crate) fn check_name(name: &str) -> Result<(), Refusal> {
    let refuse = |guard, why: &str| Err(Refusal::new(guard, format!("`{name}` {why}")));
    if name.is_empty() {
        return Err(Refusal::new(Guard::Name, "an entry has an empty name"));
    }
    if name.starts_with('/') {
        return refuse(Guard::Traversal, "is an absolute path");
    }
    if name.contains('\\') {
        return refuse(Guard::Name, "has a backslash: names are `/`-separated");
    }
    if name.chars().any(char::is_control) {
        return Err(Refusal::new(
            Guard::Name,
            format!("{name:?} has a control character"),
        ));
    }
    for part in name.split('/') {
        match part {
            ".." => return refuse(Guard::Traversal, "climbs out of the package with `..`"),
            "." => return refuse(Guard::Name, "has a `.` part"),
            "" => return refuse(Guard::Name, "has an empty part"),
            _ => {}
        }
    }
    Ok(())
}

/// The SHA-256 of everything `source` holds, read from its start, which it is left at.
fn hash<R: Read + Seek>(source: &mut R) -> Result<[u8; 32], Refusal> {
    let io = |e: io::Error| Refusal::new(Guard::Io, format!("the package can't be read: {e}"));
    source.seek(SeekFrom::Start(0)).map_err(io)?;
    let mut sha = Sha256::new();
    let mut buffer = vec![0; 1 << 16];
    loop {
        let n = source.read(&mut buffer).map_err(io)?;
        if n == 0 {
            break;
        }
        sha.update(&buffer[..n]);
    }
    source.seek(SeekFrom::Start(0)).map_err(io)?;
    Ok(sha.finish())
}

/// What a Unix mode says an entry is.
const S_IFMT: u32 = 0o170_000;
const S_IFREG: u32 = 0o100_000;
const S_IFDIR: u32 = 0o040_000;

/// The central directory's guards: no data is read.
fn directory<R: Read + Seek>(zip: &ZipArchive<R>, limits: Limits) -> Result<Vec<Entry>, Refusal> {
    if zip.has_duplicate_names() {
        return Err(Refusal::new(
            Guard::Duplicate,
            "two entries have the same name",
        ));
    }
    if zip.len() > limits.entries {
        return Err(Refusal::new(
            Guard::Entries,
            format!(
                "the package has {} entries, more than {}",
                zip.len(),
                limits.entries
            ),
        ));
    }
    let mut entries = Vec::with_capacity(zip.len());
    let mut folded = BTreeMap::new();
    let mut total = 0_u64;
    for index in 0..zip.len() {
        let data = zip
            .by_index_data(index)
            .map_err(|e| Refusal::new(Guard::Zip, format!("entry {index} can't be read: {e}")))?;
        let Ok(raw) = std::str::from_utf8(data.name_raw()) else {
            return Err(Refusal::new(
                Guard::Name,
                format!("entry {index}'s name isn't UTF-8"),
            ));
        };
        let (name, folder) = match raw.strip_suffix('/') {
            Some(name) => (name, true),
            None => (raw, false),
        };
        check_name(name)?;
        let refuse = |guard, why: String| Err(Refusal::new(guard, format!("`{name}` {why}")));
        if data.encrypted() {
            return refuse(Guard::Encrypted, "is encrypted".into());
        }
        match data.compression() {
            CompressionMethod::Stored | CompressionMethod::Deflated => {}
            other => {
                return refuse(
                    Guard::Method,
                    format!("is compressed by {other}: only stored and deflated are read"),
                );
            }
        }
        match data.unix_mode().map(|mode| mode & S_IFMT) {
            None | Some(0 | S_IFREG | S_IFDIR) => {}
            Some(_) if data.is_symlink() => {
                return refuse(Guard::Link, "is a symbolic link".into());
            }
            Some(kind) => {
                return refuse(
                    Guard::Link,
                    format!("is neither a file nor a folder (mode {kind:o})"),
                );
            }
        }
        total = total.saturating_add(data.size());
        if total > limits.bytes {
            return Err(Refusal::new(
                Guard::Size,
                format!(
                    "the package unpacks to more than {} bytes, by what its entries say",
                    limits.bytes
                ),
            ));
        }
        if let Some(other) = folded.insert(name.to_lowercase(), name.to_owned()) {
            return refuse(
                Guard::Duplicate,
                format!("and `{other}` are the same name, or differ only in case"),
            );
        }
        entries.push(Entry {
            name: name.to_owned(),
            size: data.size(),
            folder,
        });
    }
    let files: BTreeSet<String> = entries
        .iter()
        .filter(|e| !e.folder)
        .map(|e| e.name.to_lowercase())
        .collect();
    for entry in &entries {
        let lower = entry.name.to_lowercase();
        for (at, _) in lower.match_indices('/') {
            if files.contains(&lower[..at]) {
                return Err(Refusal::new(
                    Guard::Duplicate,
                    format!(
                        "`{}` needs `{}` to be a folder, and it is a file",
                        entry.name,
                        &entry.name[..at]
                    ),
                ));
            }
        }
    }
    Ok(entries)
}

/// The file named `name` among the entries: where it is.
fn file(entries: &[Entry], name: &str) -> Option<usize> {
    entries.iter().position(|e| e.name == name && !e.folder)
}

/// Panel `id`, unpacked through its limit and checked, and its picture there.
fn panel<R: Read + Seek>(
    zip: &mut ZipArchive<R>,
    entries: &[Entry],
    manifest: &Manifest,
    id: &str,
) -> Result<(), Refusal> {
    let refuse = |guard, why: String| Refusal::new(guard, format!("panel `{id}`: {why}"));
    let missing = |name: &str| refuse(Guard::Missing, format!("`{name}` isn't in the package"));
    let path = panels::path(id);
    let index = file(entries, &path).ok_or_else(|| missing(&path))?;
    let limited = |index: usize, most: u64| match &entries[index] {
        entry if entry.size > most => {
            let why = format!("`{}` is {} bytes, more than {most}", entry.name, entry.size);
            Err(refuse(Guard::Panel, why))
        }
        entry => Ok(entry),
    };
    let mut bytes = Vec::new();
    unpack(zip, index, limited(index, panels::MAX_PANEL)?, &mut bytes)?;
    let panel = Panel::read(id, &bytes, manifest).map_err(|why| refuse(Guard::Panel, why))?;
    if let Some(icon) = &panel.icon {
        let index = file(entries, icon).ok_or_else(|| missing(icon))?;
        limited(index, panels::MAX_PICTURE)?;
    }
    Ok(())
}

/// The manifest, unpacked through its limit and read.
fn manifest<R: Read + Seek>(
    zip: &mut ZipArchive<R>,
    entries: &[Entry],
) -> Result<Manifest, Refusal> {
    let Some(index) = file(entries, MANIFEST) else {
        return Err(Refusal::new(
            Guard::Manifest,
            format!("the package has no `{MANIFEST}` at its root"),
        ));
    };
    let entry = &entries[index];
    if entry.size > MAX_MANIFEST {
        return Err(Refusal::new(
            Guard::Manifest,
            format!(
                "the manifest is {} bytes, more than {MAX_MANIFEST}",
                entry.size
            ),
        ));
    }
    let mut text = Vec::new();
    unpack(zip, index, entry, &mut text)?;
    let text = String::from_utf8(text)
        .map_err(|_| Refusal::new(Guard::Manifest, "the manifest isn't UTF-8"))?;
    Manifest::parse(&text)
}

/// Unpacks an entry into `out`, to exactly the bytes it says, its checksum checked.
fn unpack<R: Read + Seek, W: Write>(
    zip: &mut ZipArchive<R>,
    index: usize,
    entry: &Entry,
    out: &mut W,
) -> Result<(), Refusal> {
    let file = zip.by_index(index).map_err(|e| corrupt(entry, &e))?;
    copy_exactly(file, entry, out)
}

/// What `zip` says when an entry gives a byte past its declared size: it stops it there.
const ZIP_OVERRUN: &str = "larger than its declared uncompressed size";

fn corrupt(entry: &Entry, e: &dyn std::fmt::Display) -> Refusal {
    Refusal::new(
        Guard::Checksum,
        format!(
            "`{}` fails its checksum or doesn't inflate: {e}",
            entry.name
        ),
    )
}

fn overrun(entry: &Entry) -> Refusal {
    Refusal::new(
        Guard::Overrun,
        format!(
            "`{}` unpacks to more than the {} bytes it says",
            entry.name, entry.size
        ),
    )
}

/// Copies what `reader` unpacks into `out`, refusing it unless it is exactly the bytes the
/// entry says. `zip` stops an overrun itself, at its first byte past the size, and the limit
/// here holds whatever the reader.
pub(crate) fn copy_exactly<R: Read, W: Write>(
    reader: R,
    entry: &Entry,
    out: &mut W,
) -> Result<(), Refusal> {
    // One byte past what it says, to see it overrun.
    let n = io::copy(&mut reader.take(entry.size.saturating_add(1)), out).map_err(|e| {
        if e.to_string().contains(ZIP_OVERRUN) {
            overrun(entry)
        } else {
            corrupt(entry, &e)
        }
    })?;
    if n > entry.size {
        return Err(overrun(entry));
    }
    if n < entry.size {
        return Err(Refusal::new(
            Guard::Checksum,
            format!(
                "`{}` unpacks to {n} bytes, not the {} it says",
                entry.name, entry.size
            ),
        ));
    }
    Ok(())
}

/// The first bytes written to it, enough for an ELF header; the rest let through.
#[derive(Default)]
struct Head(Vec<u8>);

/// An ELF header's size, for 64-bit files.
const ELF_HEADER: usize = 64;

impl Write for Head {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let room = ELF_HEADER.saturating_sub(self.0.len());
        self.0.extend_from_slice(&bytes[..room.min(bytes.len())]);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A Rust library for this platform: an ELF shared object, 64-bit, little-endian, for x86-64
/// (ADR-0003), from its header (the System V ABI's `e_ident`, `e_type` and `e_machine`).
fn platform(library: &str, head: &[u8]) -> Result<(), Refusal> {
    let refuse = |why: String| {
        Err(Refusal::new(
            Guard::Platform,
            format!("the library `{library}` {why}: Tetera runs on Linux on x86-64"),
        ))
    };
    if head.len() < ELF_HEADER || head[..4] != *b"\x7fELF" {
        return refuse("isn't an ELF file".into());
    }
    if head[4] != 2 {
        return refuse("isn't 64-bit".into());
    }
    if head[5] != 1 {
        return refuse("isn't little-endian".into());
    }
    let e_type = u16::from_le_bytes([head[16], head[17]]);
    if e_type != 3 {
        return refuse(format!("isn't a shared object (its type is {e_type})"));
    }
    let machine = u16::from_le_bytes([head[18], head[19]]);
    if machine != 62 {
        let name = match machine {
            3 => "x86".to_owned(),
            40 => "Arm".to_owned(),
            183 => "AArch64".to_owned(),
            243 => "RISC-V".to_owned(),
            other => format!("machine {other}"),
        };
        return refuse(format!("is built for {name}"));
    }
    Ok(())
}
