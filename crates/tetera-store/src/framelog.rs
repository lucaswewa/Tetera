//! The scratch frame log (ADR-0021): raw frames appended in order to preallocated segment
//! files, as fast as the camera makes them, each with a line in an index; read back in order,
//! for ingest.
//!
//! A log is a folder: `log.json`, its frames' format and size; `segment-NNNNN.bin`, each
//! `segment_frames` frames, their rows packed; and `index.jsonl`, a line for each frame, its
//! segment, its place in it, and its metadata.
//!
//! **Samples of 8 significant bits in 16-bit words are kept a byte each** (P5.06a), and widened
//! again as they are read: the camera's 8-bit frames, which the HAL lays out in 16-bit words,
//! go to the disk at the sensor's rate, not twice it. A frame with a sample past its 8 bits is
//! refused, not cut. The index is written after the frame, so a
//! line names only a frame that is there; a crash can leave a torn last line, which is passed
//! over.
//!
//! **Each frame is synced as it is written, on a thread of its own** (P5.06a), the requests
//! that came while it synced taken together, each segment's once. So the disk takes the log
//! as it comes: left to the kernel, it is written in bursts of gigabytes, and on this PC a
//! burst through WSL's disk file held up the camera's USB/IP stream for a frame or two, and
//! the sync of a whole segment at its close took up to 4 s. The writer, holding the camera
//! behind it, never waits for a sync. [`FrameLogWriter::finish`] waits for every one, and says
//! the first that failed.

use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{BufWriter, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, mpsc};
use std::thread::JoinHandle;
use tetera_core::frame::meta::FrameMeta;
use tetera_core::{Error, Frame, PixelFormat, Result, UtcTime};

/// The log's header.
pub const HEADER: &str = "log.json";
/// The log's index.
pub const INDEX: &str = "index.jsonl";

fn io(path: &Path, e: std::io::Error) -> Error {
    Error::internal(format!("{}: {e}", path.display()))
}

/// Whether a log of `format` keeps its samples a byte each: 8 significant bits in 16-bit words.
fn narrowed(format: PixelFormat) -> bool {
    format.bytes_per_sample() == 2 && format.significant_bits().is_some_and(|b| b <= 8)
}

fn segment_path(dir: &Path, n: u32) -> PathBuf {
    dir.join(format!("segment-{n:05}.bin"))
}

/// What a log holds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogHeader {
    /// Its frames' format.
    pub format: PixelFormat,
    /// Their width.
    pub width: u32,
    /// Their height.
    pub height: u32,
    /// A frame's bytes, its rows packed, as kept.
    pub frame_bytes: u64,
    /// Whether its samples, of 8 significant bits in 16-bit words, are kept a byte each, and
    /// widened as they are read (P5.06a). Absent in a log written before, which kept the words.
    #[serde(default)]
    pub narrowed: bool,
    /// The frames in each segment.
    pub segment_frames: u64,
    /// When it began.
    pub created: UtcTime,
}

impl LogHeader {
    /// `frame`'s rows into `out`, packed as the log keeps them: a byte a sample where it is
    /// narrowed. The recorder copies each frame out of the camera's buffer so.
    pub fn pack(&self, frame: &Frame, out: &mut Vec<u8>) -> Result<()> {
        self.check(frame)?;
        let layout = frame.layout();
        let row = layout.row_bytes();
        out.clear();
        let rows = frame
            .data()
            .chunks(layout.stride)
            .take(layout.height as usize);
        if !self.narrowed {
            for r in rows {
                out.extend_from_slice(&r[..row]);
            }
            return Ok(());
        }
        // The low byte of each little-endian word; any high byte set, the frame refused.
        let mut high = 0;
        for r in rows {
            out.extend(r[..row].as_chunks::<2>().0.iter().map(|&[low, h]| {
                high |= h;
                low
            }));
        }
        if high != 0 {
            return Err(Error::invalid_argument(format!(
                "a frame of {:?} with a sample past its 8 bits: a log keeps them a byte each",
                layout.format
            )));
        }
        Ok(())
    }

    /// Whether `frame` is of the log's format and size.
    pub fn check(&self, frame: &Frame) -> Result<()> {
        let layout = frame.layout();
        if (layout.format, layout.width, layout.height) != (self.format, self.width, self.height) {
            return Err(Error::invalid_argument(format!(
                "a {} × {} {:?} frame in a log of {} × {} {:?}",
                layout.width, layout.height, layout.format, self.width, self.height, self.format
            )));
        }
        Ok(())
    }
}

/// A frame's line in the index.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LogEntry {
    /// Its segment.
    pub segment: u32,
    /// Where it begins in the segment, bytes.
    pub offset: u64,
    /// Its metadata.
    pub meta: FrameMeta,
}

/// How a closed segment's file is synced: its data, to the disk.
type Syncing = Arc<dyn Fn(&File) -> std::io::Result<()> + Send + Sync>;

/// A segment's file, shared by the writer and the syncs.
type Segment = (PathBuf, Arc<File>);

/// The segments' syncs, on a thread of their own, in order.
struct Syncs {
    send: Option<mpsc::Sender<Segment>>,
    thread: Option<JoinHandle<Result<()>>>,
}

impl Syncs {
    fn start(sync: Syncing) -> Result<Self> {
        let (send, receive) = mpsc::channel::<Segment>();
        let thread = std::thread::Builder::new()
            .name("frame-log-sync".into())
            .spawn(move || {
                let mut first = Ok(());
                while let Ok(next) = receive.recv() {
                    // Those asked for while the last synced, each segment's once.
                    let mut due = vec![next];
                    for more in receive.try_iter() {
                        if due.last().is_none_or(|(path, _)| *path != more.0) {
                            due.push(more);
                        }
                    }
                    for (path, file) in due {
                        if let Err(e) = sync(&file)
                            && first.is_ok()
                        {
                            first = Err(io(&path, e));
                        }
                    }
                }
                first
            })
            .map_err(|e| Error::internal(format!("a frame log's syncing thread: {e}")))?;
        Ok(Self {
            send: Some(send),
            thread: Some(thread),
        })
    }

    /// `file`, at `path`, to be synced.
    fn sync(&self, path: PathBuf, file: Arc<File>) -> Result<()> {
        self.send
            .as_ref()
            .and_then(|send| send.send((path, file)).ok())
            .ok_or_else(|| Error::internal("a frame log's syncing thread has ended"))
    }

    /// Every sync asked for, done: the first that failed.
    fn finish(&mut self) -> Result<()> {
        drop(self.send.take());
        match self.thread.take() {
            Some(thread) => thread
                .join()
                .map_err(|_| Error::internal("a frame log's syncing thread panicked"))?,
            None => Ok(()),
        }
    }
}

/// A log being written.
pub struct FrameLogWriter {
    dir: PathBuf,
    header: LogHeader,
    segment: Option<(u32, Arc<File>)>,
    in_segment: u64,
    index: BufWriter<File>,
    written: u64,
    packed: Vec<u8>,
    syncs: Syncs,
}

impl std::fmt::Debug for FrameLogWriter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FrameLogWriter")
            .field("dir", &self.dir)
            .field("written", &self.written)
            .finish_non_exhaustive()
    }
}

impl FrameLogWriter {
    /// A new log in `dir`, which must not exist, of `format` frames of `width` × `height`,
    /// `segment_frames` to a segment.
    pub fn create(
        dir: &Path,
        format: PixelFormat,
        width: u32,
        height: u32,
        segment_frames: u64,
    ) -> Result<Self> {
        Self::create_syncing(
            dir,
            format,
            width,
            height,
            segment_frames,
            Arc::new(File::sync_data),
        )
    }

    /// The same, each closed segment synced by `sync`.
    pub(crate) fn create_syncing(
        dir: &Path,
        format: PixelFormat,
        width: u32,
        height: u32,
        segment_frames: u64,
        sync: Syncing,
    ) -> Result<Self> {
        if segment_frames == 0 || width == 0 || height == 0 || format.planes() != 1 {
            return Err(Error::invalid_argument(format!(
                "a frame log of {width} × {height} {format:?}, {segment_frames} frames a segment"
            )));
        }
        if dir.exists() {
            return Err(Error::invalid_argument(format!(
                "{} exists: a frame log makes its own folder",
                dir.display()
            )));
        }
        std::fs::create_dir_all(dir).map_err(|e| io(dir, e))?;
        let header = LogHeader {
            format,
            width,
            height,
            frame_bytes: u64::from(width)
                * u64::from(height)
                * if narrowed(format) {
                    1
                } else {
                    format.bytes_per_sample() as u64
                },
            narrowed: narrowed(format),
            segment_frames,
            created: UtcTime::now(),
        };
        let path = dir.join(HEADER);
        let json = serde_json::to_vec_pretty(&header)
            .map_err(|e| Error::internal(format!("a frame log's header: {e}")))?;
        std::fs::write(&path, json).map_err(|e| io(&path, e))?;
        let path = dir.join(INDEX);
        let index = BufWriter::new(File::create(&path).map_err(|e| io(&path, e))?);
        Ok(Self {
            dir: dir.to_path_buf(),
            header,
            segment: None,
            in_segment: 0,
            index,
            written: 0,
            packed: Vec::new(),
            syncs: Syncs::start(sync)?,
        })
    }

    /// What it holds.
    pub fn header(&self) -> &LogHeader {
        &self.header
    }

    /// The frames written.
    pub fn written(&self) -> u64 {
        self.written
    }

    /// Its folder.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Appends `frame`, the next.
    pub fn append(&mut self, frame: &Frame) -> Result<()> {
        let row = frame.layout().row_bytes();
        if frame.layout().stride == row && !self.header.narrowed {
            self.header.check(frame)?;
            let bytes = &frame.data()[..self.header.frame_bytes as usize];
            return self.write(frame.meta(), bytes);
        }
        let mut packed = std::mem::take(&mut self.packed);
        let written = self
            .header
            .pack(frame, &mut packed)
            .and_then(|()| self.write(frame.meta(), &packed));
        self.packed = packed;
        written
    }

    /// Appends the next frame from its metadata and its rows, `packed` as
    /// [`LogHeader::pack`] packs them.
    pub fn append_packed(&mut self, meta: &FrameMeta, packed: &[u8]) -> Result<()> {
        if packed.len() as u64 != self.header.frame_bytes {
            return Err(Error::invalid_argument(format!(
                "a frame of {} bytes in a log of {} bytes a frame",
                packed.len(),
                self.header.frame_bytes
            )));
        }
        self.write(meta, packed)
    }

    fn write(&mut self, meta: &FrameMeta, bytes: &[u8]) -> Result<()> {
        if self.segment.is_none() || self.in_segment == self.header.segment_frames {
            self.next_segment()?;
        }
        let (n, file) = self.segment.as_ref().expect("opened above");
        let path = segment_path(&self.dir, *n);
        (&**file).write_all(bytes).map_err(|e| io(&path, e))?;
        self.syncs.sync(path, file.clone())?;
        let entry = LogEntry {
            segment: *n,
            offset: self.in_segment * self.header.frame_bytes,
            meta: meta.clone(),
        };
        let line = serde_json::to_string(&entry)
            .map_err(|e| Error::internal(format!("a frame log's index: {e}")))?;
        writeln!(self.index, "{line}").map_err(|e| io(&self.dir.join(INDEX), e))?;
        self.in_segment += 1;
        self.written += 1;
        Ok(())
    }

    /// Closes the segment in use, cut to the frames in it, and opens the next, preallocated.
    fn next_segment(&mut self) -> Result<()> {
        let n = match self.segment.take() {
            Some((n, file)) => {
                self.close(n, file)?;
                n + 1
            }
            None => 0,
        };
        let path = segment_path(&self.dir, n);
        let file = File::create(&path).map_err(|e| io(&path, e))?;
        file.set_len(self.header.segment_frames * self.header.frame_bytes)
            .map_err(|e| io(&path, e))?;
        self.segment = Some((n, Arc::new(file)));
        self.in_segment = 0;
        Ok(())
    }

    /// Segment `n`'s `file` cut to its frames, and its sync asked for.
    fn close(&self, n: u32, file: Arc<File>) -> Result<()> {
        let path = segment_path(&self.dir, n);
        file.set_len(self.in_segment * self.header.frame_bytes)
            .map_err(|e| io(&path, e))?;
        self.syncs.sync(path, file)
    }

    /// Finishes it: the last segment cut to its frames, and everything on disk, each segment's
    /// sync waited for. The frames written.
    pub fn finish(mut self) -> Result<u64> {
        if let Some((n, file)) = self.segment.take() {
            self.close(n, file)?;
        }
        self.syncs.finish()?;
        let path = self.dir.join(INDEX);
        self.index.flush().map_err(|e| io(&path, e))?;
        self.index.get_ref().sync_data().map_err(|e| io(&path, e))?;
        Ok(self.written)
    }
}

/// A log, read back.
#[derive(Debug)]
pub struct FrameLog {
    dir: PathBuf,
    header: LogHeader,
    entries: Vec<LogEntry>,
}

impl FrameLog {
    /// The log in `dir`. A torn last line of its index, left by a crash, is passed over.
    pub fn open(dir: &Path) -> Result<Self> {
        let path = dir.join(HEADER);
        let header: LogHeader =
            serde_json::from_slice(&std::fs::read(&path).map_err(|e| io(&path, e))?)
                .map_err(|e| Error::internal(format!("{}: {e}", path.display())))?;
        let path = dir.join(INDEX);
        let text = std::fs::read_to_string(&path).map_err(|e| io(&path, e))?;
        let lines: Vec<&str> = text.lines().collect();
        let mut entries = Vec::with_capacity(lines.len());
        for (k, line) in lines.iter().enumerate() {
            match serde_json::from_str::<LogEntry>(line) {
                Ok(entry) => entries.push(entry),
                Err(_) if k + 1 == lines.len() && !text.ends_with('\n') => {}
                Err(e) => {
                    return Err(Error::internal(format!(
                        "{}, line {}: {e}",
                        path.display(),
                        k + 1
                    )));
                }
            }
        }
        Ok(Self {
            dir: dir.to_path_buf(),
            header,
            entries,
        })
    }

    /// What it holds.
    pub fn header(&self) -> &LogHeader {
        &self.header
    }

    /// Its frames' entries, in order.
    pub fn entries(&self) -> &[LogEntry] {
        &self.entries
    }

    /// Its frames.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Whether it holds none.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Frame `i`'s metadata, and its rows, packed.
    pub fn read(&self, i: usize) -> Result<(FrameMeta, Vec<u8>)> {
        let entry = self.entries.get(i).ok_or_else(|| {
            Error::invalid_argument(format!("frame {i} of a log of {}", self.len()))
        })?;
        let path = segment_path(&self.dir, entry.segment);
        let mut file = File::open(&path).map_err(|e| io(&path, e))?;
        file.seek(SeekFrom::Start(entry.offset))
            .map_err(|e| io(&path, e))?;
        let mut bytes = vec![0; self.header.frame_bytes as usize];
        file.read_exact(&mut bytes).map_err(|e| io(&path, e))?;
        if self.header.narrowed {
            bytes = bytes.iter().flat_map(|&b| [b, 0]).collect();
        }
        Ok((entry.meta.clone(), bytes))
    }

    /// Deletes it.
    pub fn remove(self) -> Result<()> {
        std::fs::remove_dir_all(&self.dir).map_err(|e| io(&self.dir, e))
    }
}
