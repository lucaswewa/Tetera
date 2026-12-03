//! Tetera's shared memory (ADR-0028): a [`Segment`] holds a frame's samples where both the
//! server and a Python worker map them, so a frame crosses between the two without being sent.
//!
//! - **The host makes and owns every segment,** named `tetera-<pid>-<n>`. Its memory is taken
//!   when it is made, so a machine without enough says so then, not when a page is touched.
//! - **A worker maps it by its name,** as the Python SDK's `tetera_ext.shm` does: an input
//!   read-only, an output to write.
//! - **Its name goes when the host drops it.** A worker that still maps it keeps its memory
//!   until it lets go, and none can map it again.
//! - **Only copies go in and out here,** never a reference: another process maps the same
//!   bytes, so Rust can't promise that they keep still. The protocol keeps the two sides from
//!   using a segment at the same time (P2.04b).

use rustix::fs::{FallocateFlags, Mode, fallocate};
use rustix::io::Errno;
use rustix::mm::{MapFlags, ProtFlags, mmap, munmap};
use rustix::shm;
use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicU64, Ordering};
use tetera_core::{Error, Result};

/// The number in the next segment's name.
static NEXT: AtomicU64 = AtomicU64::new(0);

mod sealed {
    pub trait Sealed {}
}

/// A sample a segment holds: a number that any bytes of its size are.
pub trait Sample: Copy + sealed::Sealed {}

macro_rules! samples {
    ($($t:ty),+) => {$(
        impl sealed::Sealed for $t {}
        impl Sample for $t {}
    )+};
}

samples!(u8, u16, f32);

/// Shared memory the host made, mapped here to read and write. It goes when it drops.
#[derive(Debug)]
pub struct Segment {
    name: String,
    at: NonNull<u8>,
    len: usize,
}

// SAFETY: the mapping is the whole process's, not a thread's; it is written only through
// `&mut`, and unmapped once, when the segment drops.
unsafe impl Send for Segment {}

// SAFETY: as above; through `&` it is only read.
unsafe impl Sync for Segment {}

impl Segment {
    /// A new segment of `len` bytes, all zero.
    pub fn create(len: usize) -> Result<Self> {
        if len == 0 {
            return Err(Error::invalid_argument("a segment of no bytes"));
        }
        let failed =
            |e: Errno| Error::internal(format!("a segment of {len} bytes can't be made: {e}"));
        let flags = shm::OFlags::CREATE | shm::OFlags::EXCL | shm::OFlags::RDWR;
        let (name, fd) = loop {
            let n = NEXT.fetch_add(1, Ordering::Relaxed);
            let name = format!("tetera-{}-{n}", std::process::id());
            match shm::open(path(&name), flags, Mode::RUSR | Mode::WUSR) {
                Ok(fd) => break (name, fd),
                // Left by a dead process of this number: the next name.
                Err(Errno::EXIST) => {}
                Err(e) => return Err(failed(e)),
            }
        };
        let mapped = fallocate(&fd, FallocateFlags::empty(), 0, len as u64).and_then(|()| {
            // SAFETY: a new mapping, where the system puts it, of a segment just made `len`
            // bytes long; nothing else in this process has it.
            unsafe {
                mmap(
                    std::ptr::null_mut(),
                    len,
                    ProtFlags::READ | ProtFlags::WRITE,
                    MapFlags::SHARED,
                    &fd,
                    0,
                )
            }
        });
        match mapped {
            Ok(at) => Ok(Self {
                name,
                at: NonNull::new(at.cast::<u8>()).expect("the system maps nothing at null"),
                len,
            }),
            Err(e) => {
                unlink(&name);
                Err(failed(e))
            }
        }
    }

    /// Its name, for a worker to map it by.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// How many bytes it holds.
    pub fn bytes(&self) -> usize {
        self.len
    }

    /// Copies `samples` in, from byte `offset`.
    pub fn write<T: Sample>(&mut self, offset: usize, samples: &[T]) -> Result<()> {
        let at = self.within(offset, samples.len(), size_of::<T>())?;
        // SAFETY: `within` found the bytes inside the mapping; a byte copy needs no alignment;
        // and the samples are this process's own memory, never the mapping's.
        unsafe {
            std::ptr::copy_nonoverlapping(samples.as_ptr().cast::<u8>(), at, size_of_val(samples));
        }
        Ok(())
    }

    /// Copies samples out into `samples`, from byte `offset`.
    pub fn read<T: Sample>(&self, offset: usize, samples: &mut [T]) -> Result<()> {
        let at = self.within(offset, samples.len(), size_of::<T>())?;
        // SAFETY: as for `write`; and any bytes are a `T`.
        unsafe {
            std::ptr::copy_nonoverlapping(
                at.cast_const(),
                samples.as_mut_ptr().cast::<u8>(),
                size_of_val(samples),
            );
        }
        Ok(())
    }

    /// Where `count` samples of `size` bytes from byte `offset` are, if inside it.
    fn within(&self, offset: usize, count: usize, size: usize) -> Result<*mut u8> {
        let inside = count
            .checked_mul(size)
            .and_then(|bytes| bytes.checked_add(offset))
            .is_some_and(|end| end <= self.len);
        if !inside {
            return Err(Error::invalid_argument(format!(
                "{count} samples of {size} bytes from byte {offset} are past a segment of {} bytes",
                self.len
            )));
        }
        // SAFETY: `offset` is inside the mapping, or at its end.
        Ok(unsafe { self.at.as_ptr().add(offset) })
    }
}

impl Drop for Segment {
    fn drop(&mut self) {
        // SAFETY: the mapping is this segment's, made in `create`, and unmapped here, once.
        if let Err(e) = unsafe { munmap(self.at.as_ptr().cast::<c_void>(), self.len) } {
            tracing::warn!("shared memory {}: not unmapped: {e}", self.name);
        }
        unlink(&self.name);
    }
}

/// Clears the segments that processes left when they were killed: how many. One whose process
/// still runs is left alone.
pub fn clear_dead() -> usize {
    let Ok(entries) = std::fs::read_dir("/dev/shm") else {
        return 0;
    };
    entries
        .flatten()
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|name| left_by(name).is_some_and(|pid| !running(pid)))
        .filter(|name| shm::unlink(path(name)).is_ok())
        .count()
}

/// The number of the process that made the segment `name`, if it is a segment's name.
fn left_by(name: &str) -> Option<u32> {
    let (pid, n) = name.strip_prefix("tetera-")?.split_once('-')?;
    let number = |text: &str| text.bytes().all(|b| b.is_ascii_digit());
    if !number(pid) || !number(n) || n.is_empty() {
        return None;
    }
    pid.parse().ok()
}

/// Whether process `pid` runs.
fn running(pid: u32) -> bool {
    std::path::Path::new(&format!("/proc/{pid}")).exists()
}

/// The path shared memory called `name` is opened by.
fn path(name: &str) -> String {
    format!("/{name}")
}

/// Takes the name away: no process can map it again.
fn unlink(name: &str) {
    if let Err(e) = shm::unlink(path(name)) {
        tracing::warn!("shared memory {name}: its name isn't gone: {e}");
    }
}

#[cfg(test)]
mod tests;
