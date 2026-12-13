//! Frames developed for deep zoom, kept on the scratch disk (P4.08b, ADR-0042).
//!
//! - **A frame is developed when it is first asked for,** and kept with its levels, each half the
//!   one before, as planes in one file, from which a block is read.
//! - **Within a limit of bytes,** the frames used least lately dropped first. The file of one
//!   dropped goes once nothing is reading it.
//! - **One at a time,** as a frame takes half a second and, of 20 megapixels, 160 MB. A browser
//!   asks for a dozen of a frame's tiles at once: the first develops it, and the others wait for
//!   it. One that is given up while it waits, as a viewer does that has gone on to another frame,
//!   asks for nothing.

use super::cache::{Lru, locked};
use super::source::Source;
use std::fs::File;
use std::os::unix::fs::FileExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use tetera_core::{Error, Result};
use tetera_store::artifact::kinds::{SampleType, halving};
use tetera_store::{Pixels, Region};

/// The frames' folder in the scratch root.
pub const FOLDER: &str = "frames-developed";

/// A frame: its dataset's ID, and its index.
pub type FrameKey = (String, u64);

/// One developed, to read by regions. Its file goes with it.
#[derive(Debug)]
pub struct Developed {
    id: String,
    levels: Vec<[u32; 2]>,
    /// Where each level starts in the file.
    starts: Vec<u64>,
    channels: u8,
    sample: SampleType,
    path: PathBuf,
    file: File,
}

impl Drop for Developed {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

impl Developed {
    /// Writes `image` and its levels to a file at `path`, for `id`.
    fn write(id: String, path: PathBuf, image: Region) -> Result<Self> {
        let failed = |e: std::io::Error| Error::internal(format!("{}: {e}", path.display()));
        let file = File::options()
            .read(true)
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(failed)?;
        let levels = halving(image.size);
        // From here its file goes if a write fails.
        let mut kept = Self {
            id,
            starts: Vec::with_capacity(levels.len()),
            channels: image.channels,
            sample: image.planes.sample(),
            path,
            file,
            levels,
        };
        let mut at = 0;
        let mut level = image;
        for i in 0..kept.levels.len() {
            if i > 0 {
                level = level.halved();
            }
            let bytes = bytes_of(&level.planes)?;
            kept.file
                .write_all_at(&bytes, at)
                .map_err(|e| Error::internal(format!("{}: {e}", kept.path.display())))?;
            kept.starts.push(at);
            at += bytes.len() as u64;
        }
        Ok(kept)
    }

    /// The bytes its file takes.
    fn bytes(&self) -> u64 {
        let pixels: u64 = self
            .levels
            .iter()
            .map(|&[w, h]| u64::from(w) * u64::from(h))
            .sum();
        pixels * u64::from(self.channels) * self.sample.bytes()
    }
}

/// Samples as a file has them: of 16 bits, the low byte first.
fn bytes_of(pixels: &Pixels) -> Result<Vec<u8>> {
    match pixels {
        Pixels::U8(s) => Ok(s.clone()),
        Pixels::U16(s) => Ok(s.iter().flat_map(|v| v.to_le_bytes()).collect()),
        Pixels::F32(_) => Err(Error::internal("a frame of floats, which no dataset keeps")),
    }
}

impl Source for Developed {
    fn id(&self) -> &str {
        &self.id
    }

    fn levels(&self) -> &[[u32; 2]] {
        &self.levels
    }

    fn channels(&self) -> u8 {
        self.channels
    }

    fn sample(&self) -> SampleType {
        self.sample
    }

    fn read(&self, level: usize, at: [u32; 2], size: [u32; 2]) -> Result<Region> {
        let each = self.sample.bytes();
        let [w, h] = self.levels[level].map(u64::from);
        let row = size[0] as usize * each as usize;
        let mut bytes = vec![0; row * size[1] as usize * usize::from(self.channels)];
        let places = (0..u64::from(self.channels))
            .flat_map(|c| (0..u64::from(size[1])).map(move |y| (c, y)));
        for (to, (c, y)) in bytes.chunks_exact_mut(row).zip(places) {
            let pixel = (c * h + u64::from(at[1]) + y) * w + u64::from(at[0]);
            self.file
                .read_exact_at(to, self.starts[level] + pixel * each)
                .map_err(|e| Error::internal(format!("{}: {e}", self.path.display())))?;
        }
        let planes = match self.sample {
            SampleType::U16 => {
                let (pairs, _) = bytes.as_chunks();
                Pixels::U16(pairs.iter().map(|b| u16::from_le_bytes(*b)).collect())
            }
            _ => Pixels::U8(bytes),
        };
        Ok(Region {
            size,
            channels: self.channels,
            planes,
        })
    }
}

/// The frames developed.
#[derive(Debug)]
pub struct Frames {
    dir: PathBuf,
    next: AtomicU64,
    kept: Mutex<Lru<FrameKey, Arc<Developed>>>,
    /// Held by the one being developed.
    turn: Arc<tokio::sync::Mutex<()>>,
}

impl Frames {
    /// Up to `limit` bytes of them in `dir`, emptied: what an earlier server kept isn't known.
    pub fn open(dir: &Path, limit: u64) -> Result<Self> {
        super::cache::emptied(dir)?;
        Ok(Self {
            dir: dir.to_path_buf(),
            next: AtomicU64::new(0),
            kept: Mutex::new(Lru::new(limit)),
            turn: Arc::default(),
        })
    }

    /// Frame `key`, if it is kept.
    fn kept(&self, key: &FrameKey) -> Option<Arc<Developed>> {
        locked(&self.kept).get(key)
    }

    /// Keeps `image` as frame `key`, dropping those used least lately to stay within the limit.
    /// One that is larger than the limit is given all the same, and goes once it has been read.
    fn keep(&self, key: FrameKey, image: Region) -> Result<Arc<Developed>> {
        let n = self.next.fetch_add(1, Ordering::Relaxed);
        let id = format!("{}, frame {}", key.0, key.1);
        let path = self.dir.join(format!("{n}.planes"));
        let made = Arc::new(Developed::write(id, path, image)?);
        let dropped = locked(&self.kept).put(key, made.clone(), made.bytes());
        // Their files go here, past the lock.
        drop(dropped);
        Ok(made)
    }

    /// Frame `key`, developed by `develop` unless it is kept: whether it was.
    pub async fn get(
        self: &Arc<Self>,
        key: FrameKey,
        develop: impl FnOnce() -> Result<Region> + Send + 'static,
    ) -> Result<(Arc<Developed>, bool)> {
        if let Some(kept) = self.kept(&key) {
            return Ok((kept, true));
        }
        // A request given up stops waiting here: its answer, this future, is dropped.
        let turn = self.turn.clone().lock_owned().await;
        if let Some(kept) = self.kept(&key) {
            return Ok((kept, true));
        }
        let frames = self.clone();
        let made = tokio::task::spawn_blocking(move || {
            let _turn = turn;
            frames.keep(key, develop()?)
        });
        let made = made.await.map_err(|e| Error::internal(e.to_string()))??;
        Ok((made, false))
    }

    /// The bytes they take.
    pub fn used(&self) -> u64 {
        locked(&self.kept).used()
    }
}

#[cfg(test)]
mod tests;
