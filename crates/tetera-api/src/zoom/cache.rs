//! What deep zoom keeps (P3.03a′, ADR-0032): decoded blocks in memory, and tiles on the scratch
//! disk, each within a limit in bytes, those used least lately dropped first.
//!
//! - **Blocks** are a level's 512 pixels square, the store's chunks, decoded; and those made by
//!   averaging, for the levels a pyramid lacks. A tile of 256 is cut from one.
//! - **Tiles** are kept as their JPEG files, by their pyramid, look, level and place. A file is
//!   written whole, then named, so a tile is never read half written. The folder is emptied when
//!   the server starts, as what an earlier one kept isn't known.
//! - **An artifact deleted** has its tiles and blocks left until they are dropped, but never
//!   served: the route finds the pyramid before it looks for them.

use std::collections::{BTreeMap, HashMap};
use std::hash::Hash;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tetera_core::{Error, Result};
use tetera_store::Region;

/// The memory the decoded blocks may take by default: 256 MiB.
pub const MEMORY: u64 = 256 << 20;

/// The scratch disk the tiles may take by default: 2 GiB.
pub const DISK: u64 = 2 << 30;

/// The scratch disk the frames developed may take by default: 2 GiB, some 25 of 20 megapixels.
pub const FRAMES: u64 = 2 << 30;

/// The tiles' folder in the scratch root.
pub const FOLDER: &str = "zoom";

/// What deep zoom may keep, bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ZoomLimits {
    /// The decoded blocks', in memory.
    pub memory: u64,
    /// The tiles', on the scratch disk.
    pub disk: u64,
    /// The frames' developed (P4.08b), on the scratch disk.
    pub frames: u64,
}

impl Default for ZoomLimits {
    /// [`MEMORY`], [`DISK`] and [`FRAMES`].
    fn default() -> Self {
        Self {
            memory: MEMORY,
            disk: DISK,
            frames: FRAMES,
        }
    }
}

/// Values by key, within a limit of bytes, those used least lately dropped first.
#[derive(Debug)]
pub struct Lru<K, V> {
    limit: u64,
    used: u64,
    clock: u64,
    entries: HashMap<K, Entry<V>>,
    /// Each key, by when it was last used.
    order: BTreeMap<u64, K>,
}

#[derive(Debug)]
struct Entry<V> {
    value: V,
    bytes: u64,
    used_at: u64,
}

impl<K: Hash + Eq + Clone, V: Clone> Lru<K, V> {
    /// One that keeps up to `limit` bytes.
    pub fn new(limit: u64) -> Self {
        Self {
            limit,
            used: 0,
            clock: 0,
            entries: HashMap::new(),
            order: BTreeMap::new(),
        }
    }

    /// The bytes it keeps.
    pub fn used(&self) -> u64 {
        self.used
    }

    /// The values it keeps.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether it keeps none.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// `key`'s value, if it is kept: now the one used most lately.
    pub fn get(&mut self, key: &K) -> Option<V> {
        let entry = self.entries.get_mut(key)?;
        self.order.remove(&entry.used_at);
        self.clock += 1;
        entry.used_at = self.clock;
        self.order.insert(self.clock, key.clone());
        Some(entry.value.clone())
    }

    /// Keeps `value`, of `bytes`, for `key`: what it no longer keeps, `key`'s value before, then
    /// those used least lately until it is within its limit. A value larger than the limit isn't
    /// kept, and comes back too.
    pub fn put(&mut self, key: K, value: V, bytes: u64) -> Vec<V> {
        let mut dropped: Vec<V> = self.remove(&key).into_iter().collect();
        if bytes > self.limit {
            dropped.push(value);
            return dropped;
        }
        while self.used + bytes > self.limit {
            let Some((_, oldest)) = self.order.pop_first() else {
                break;
            };
            if let Some(entry) = self.entries.remove(&oldest) {
                self.used -= entry.bytes;
                dropped.push(entry.value);
            }
        }
        self.clock += 1;
        self.order.insert(self.clock, key.clone());
        let used_at = self.clock;
        self.entries.insert(
            key,
            Entry {
                value,
                bytes,
                used_at,
            },
        );
        self.used += bytes;
        dropped
    }

    /// Forgets `key`: its value, if it was kept.
    pub fn remove(&mut self, key: &K) -> Option<V> {
        let entry = self.entries.remove(key)?;
        self.order.remove(&entry.used_at);
        self.used -= entry.bytes;
        Some(entry.value)
    }
}

pub(super) fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Makes `dir`, with nothing in it.
pub(super) fn emptied(dir: &Path) -> Result<()> {
    let failed = |e: std::io::Error| Error::internal(format!("{}: {e}", dir.display()));
    match std::fs::remove_dir_all(dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(failed(e)),
        _ => {}
    }
    std::fs::create_dir_all(dir).map_err(failed)
}

/// A block's key: its pyramid's ID, Deep Zoom's level, and its column and row of blocks.
pub type BlockKey = (String, u32, [u32; 2]);

/// Decoded blocks, kept in memory.
#[derive(Debug)]
pub struct Blocks(Mutex<Lru<BlockKey, Arc<Region>>>);

impl Blocks {
    /// Up to `limit` bytes of them.
    pub fn new(limit: u64) -> Self {
        Self(Mutex::new(Lru::new(limit)))
    }

    /// Block `key`, if it is kept.
    pub fn get(&self, key: &BlockKey) -> Option<Arc<Region>> {
        locked(&self.0).get(key)
    }

    /// Keeps `block` as block `key`, if it fits.
    pub fn put(&self, key: BlockKey, block: Arc<Region>) {
        let bytes = u64::from(block.size[0])
            * u64::from(block.size[1])
            * u64::from(block.channels)
            * block.planes.sample().bytes();
        locked(&self.0).put(key, block, bytes);
    }

    /// The bytes they take.
    pub fn used(&self) -> u64 {
        locked(&self.0).used()
    }
}

/// A tile's key: its pyramid's ID, its look's, Deep Zoom's level, and its column and row.
pub type TileKey = (String, [u64; 3], u32, [u32; 2]);

/// Tiles, kept as their JPEG files in a folder of the scratch disk.
#[derive(Debug)]
pub struct Tiles {
    dir: PathBuf,
    next: AtomicU64,
    kept: Mutex<Lru<TileKey, PathBuf>>,
}

impl Tiles {
    /// Up to `limit` bytes of them in `dir`, emptied: what an earlier server kept isn't known.
    pub fn open(dir: &Path, limit: u64) -> Result<Self> {
        emptied(dir)?;
        Ok(Self {
            dir: dir.to_path_buf(),
            next: AtomicU64::new(0),
            kept: Mutex::new(Lru::new(limit)),
        })
    }

    /// Tile `key`'s JPEG, if it is kept, read from its file.
    pub fn get(&self, key: &TileKey) -> Option<Vec<u8>> {
        let path = locked(&self.kept).get(key)?;
        match std::fs::read(&path) {
            Ok(jpeg) => Some(jpeg),
            // Dropped since, or taken away by hand: it is made again.
            Err(_) => {
                locked(&self.kept).remove(key);
                None
            }
        }
    }

    /// Keeps `jpeg` as tile `key`'s, if it fits: its file written whole, then named. The files
    /// of the tiles it drops to stay within its limit are removed.
    pub fn put(&self, key: TileKey, jpeg: &[u8]) -> Result<()> {
        let n = self.next.fetch_add(1, Ordering::Relaxed);
        let path = self.dir.join(format!("{n}.jpg"));
        let part = self.dir.join(format!("{n}.part"));
        let failed = |e: std::io::Error| Error::internal(format!("{}: {e}", path.display()));
        std::fs::write(&part, jpeg).map_err(failed)?;
        std::fs::rename(&part, &path).map_err(failed)?;
        let dropped = locked(&self.kept).put(key, path, jpeg.len() as u64);
        for file in dropped {
            let _ = std::fs::remove_file(file);
        }
        Ok(())
    }

    /// The bytes they take.
    pub fn used(&self) -> u64 {
        locked(&self.kept).used()
    }
}

#[cfg(test)]
mod tests;
