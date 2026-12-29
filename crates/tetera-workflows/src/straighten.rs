//! Captures straightened (P5.06d, ADR-0047): the frames as the camera gave them in one dataset,
//! and in another the same frames, each row moved back from where the microscope's vibration
//! put it, or left with the reason in its metadata. A frame taken alone, or a scan's tile, is
//! told by the few after it in the camera's stream, which aren't kept; a burst's frames by one
//! another.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;
use tetera_acquire::FrameBus;
use tetera_core::frame::meta::{FrameMeta, Ripple, Straightening, WhyLeft};
use tetera_core::{Error, Frame, Result};
use tetera_imaging::Mosaic;
use tetera_imaging::straighten::{Straightener, rows_moved_back};
use tetera_store::{DatasetInfo, DatasetSpec, DatasetWriter, FrameLog, Samples, Store};

/// How long the next frame of the stream may take to come.
const NEXT: Duration = Duration::from_secs(30);

/// The frames after a tile that a scan's plan allows for, the vibration known: one or two.
pub(crate) const FRAMES_A_TILE: f64 = 2.0;

/// A frame's ripple, or why it can't be told.
pub(crate) type Told = std::result::Result<Ripple, WhyLeft>;

/// A dataset made, and what straightening did, if it was asked.
pub(crate) type Made = (DatasetInfo, Option<Straightened>);

/// What straightening a capture or a scan did.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Straightened {
    /// The dataset of the frames as the camera gave them.
    pub raw: DatasetInfo,
    /// The frames whose rows were moved back.
    pub moved: u64,
    /// The frames left as they came, their metadata saying why.
    pub left: u64,
}

impl Straightened {
    /// It in a job's log.
    pub fn said(&self) -> String {
        format!(
            "; {} straightened, {} left as they came, the raw in dataset {}",
            self.moved, self.left, self.raw.id
        )
    }
}

/// A dataset's frames written as they come; or, straightened, the raw's and the straightened's.
pub(crate) enum Writer {
    /// As they come.
    Plain(Box<DatasetWriter>),
    /// Both.
    Pair(Box<Pair>),
}

impl Writer {
    /// A new dataset in `project` as `spec` says, or a pair of them.
    pub(crate) fn create(
        store: &Store,
        project: &str,
        spec: DatasetSpec,
        straighten: bool,
    ) -> Result<Self> {
        Ok(if straighten {
            Self::Pair(Box::new(Pair::create(store, project, spec)?))
        } else {
            Self::Plain(Box::new(store.create_dataset(project, spec)?))
        })
    }

    /// Writes `frame`, the next, its metadata `meta`; `told`, its mosaic and its ripple, if it
    /// is to be straightened.
    pub(crate) fn append(
        &mut self,
        frame: &Frame,
        meta: FrameMeta,
        told: Option<(Mosaic, Told)>,
    ) -> Result<()> {
        match (self, told) {
            (Self::Plain(writer), _) => writer.append_as(frame, meta),
            (Self::Pair(pair), Some((mosaic, told))) => pair.append(&mosaic, meta, told),
            (Self::Pair(_), None) => Err(Error::internal("a frame to straighten, not told")),
        }
    }

    /// Finishes it: the dataset, and what straightening did.
    pub(crate) fn finish(self) -> Result<Made> {
        match self {
            Self::Plain(writer) => Ok((writer.finish()?, None)),
            Self::Pair(pair) => pair.finish().map(|(info, s)| (info, Some(s))),
        }
    }
}

/// The raw's dataset and the straightened's, written together.
pub(crate) struct Pair {
    raw: DatasetWriter,
    straightened: DatasetWriter,
    moved: u64,
    left: u64,
}

impl Pair {
    /// The straightened dataset as `spec` says, and its raw, named so, both in `project`.
    fn create(store: &Store, project: &str, spec: DatasetSpec) -> Result<Self> {
        let raw = store.create_dataset(
            project,
            DatasetSpec {
                name: format!("{} (raw)", spec.name),
                ..spec.clone()
            },
        )?;
        let mut straightened = store.create_dataset(project, spec)?;
        straightened.straightened_from(raw.id());
        Ok(Self {
            raw,
            straightened,
            moved: 0,
            left: 0,
        })
    }

    /// Writes `mosaic`, the next frame, to the raw; and to the straightened its rows moved back
    /// by its ripple, or as they are.
    fn append(&mut self, mosaic: &Mosaic, meta: FrameMeta, told: Told) -> Result<()> {
        let samples = |m: &Mosaic| match m.layout().significant_bits {
            // A byte each, unless the frame's format keeps its 8 bits in words.
            8 if self.raw.bytes_per_sample() == 1 => {
                Samples::U8(m.sites().iter().map(|&v| v as u8).collect())
            }
            _ => Samples::U16(m.sites().to_vec()),
        };
        let (straight, done) = match told {
            Ok(ripple) => {
                let line_time = Straightener::line_time(&meta)?;
                let moved = rows_moved_back(mosaic, &ripple, line_time)?;
                (samples(&moved), Straightening::Moved(ripple))
            }
            Err(why) => (samples(mosaic), Straightening::Left { why }),
        };
        let raw = samples(mosaic);
        match done {
            Straightening::Moved(_) => self.moved += 1,
            Straightening::Left { .. } => self.left += 1,
        }
        self.raw.append_samples(raw, meta.clone())?;
        self.straightened.append_samples(
            straight,
            FrameMeta {
                straightened: Some(done),
                ..meta
            },
        )
    }

    /// Finishes both, the raw first: the straightened's names it.
    fn finish(self) -> Result<(DatasetInfo, Straightened)> {
        let raw = self.raw.finish()?;
        let info = self.straightened.finish()?;
        Ok((
            info,
            Straightened {
                raw,
                moved: self.moved,
                left: self.left,
            },
        ))
    }
}

/// Tells the ripple of frames taken one at a time from a stream, each by those after it.
pub(crate) struct Alone<'a> {
    bus: &'a Arc<FrameBus>,
    straightener: Straightener,
}

impl<'a> Alone<'a> {
    /// Of frames from `bus`, the camera streaming into it.
    pub(crate) fn new(bus: &'a Arc<FrameBus>) -> Self {
        Self {
            bus,
            straightener: Straightener::new(),
        }
    }

    /// `frame`'s mosaic, and its ripple by the frames that come after it now, the stage still
    /// until then. `step` is called before each: an error from it stops it.
    pub(crate) fn tell(
        &mut self,
        frame: &Frame,
        step: &mut dyn FnMut() -> Result<()>,
    ) -> Result<(Mosaic, Told)> {
        // Before the frame is worked on, so that the next isn't missed meanwhile. One that is
        // passed over, the machine busy, is counted by its place in the stream.
        let stream = self.bus.latest();
        let mosaic = Mosaic::from_frame(frame)?;
        let told = self.straightener.tell(&mosaic, frame.meta(), || {
            step()?;
            let next = stream.recv(NEXT).ok_or_else(|| {
                Error::timeout(format!("no frame to straighten another by within {NEXT:?}"))
            })?;
            Ok(Some((next.meta().seq, Mosaic::from_frame(&next)?)))
        })?;
        Ok((mosaic, told.map(|t| t.ripple)))
    }
}

/// `log`'s first `n` frames, or all it holds if fewer, into two datasets in `project`, named and
/// described by `spec`: as they are, and straightened, by one another. `step(done, of)` is
/// called before each and once all are written: an error from it stops it, and neither is kept.
pub(crate) fn ingest(
    store: &Store,
    project: &str,
    log: &FrameLog,
    n: u64,
    spec: DatasetSpec,
    mut step: impl FnMut(u64, u64) -> Result<()>,
) -> Result<(DatasetInfo, Straightened)> {
    let header = log.header();
    let of = n.min(log.len() as u64);
    let read = |i: u64| -> Result<(FrameMeta, Mosaic)> {
        let (meta, packed) = log.read(i as usize)?;
        let mosaic = Mosaic::from_packed(header.format, header.width, header.height, &packed)?;
        Ok((meta, mosaic))
    };
    let mut pair = Pair::create(
        store,
        project,
        DatasetSpec {
            format: header.format,
            width: header.width,
            height: header.height,
            frames: of,
            ..spec
        },
    )?;
    let mut straightener = Straightener::new();
    let mut i = 0;
    // Each run's first frame told by those after it, then those by it, until one is unlike it
    // and begins the next.
    while i < of {
        step(i, of)?;
        let (meta, mosaic) = read(i)?;
        let mut next = i;
        let told = straightener.tell(&mosaic, &meta, || {
            next += 1;
            if next >= of {
                return Ok(None);
            }
            let (meta, mosaic) = read(next)?;
            Ok(Some((meta.seq, mosaic)))
        })?;
        i += 1;
        let first = match told {
            Ok(first) => first,
            Err(why) => {
                pair.append(&mosaic, meta, Err(why))?;
                // The burst ended before this frame could be told: so for those after it.
                while why == WhyLeft::Short && i < of {
                    step(i, of)?;
                    let (meta, mosaic) = read(i)?;
                    pair.append(&mosaic, meta, Err(why))?;
                    i += 1;
                }
                continue;
            }
        };
        pair.append(&mosaic, meta, Ok(first.ripple))?;
        while i < of {
            let (meta, mosaic) = read(i)?;
            let Ok(ripple) = first.run.ripple_of(&mosaic, &first.own) else {
                break;
            };
            step(i, of)?;
            pair.append(&mosaic, meta, Ok(ripple))?;
            i += 1;
        }
    }
    step(of, of)?;
    pair.finish()
}

#[cfg(test)]
mod tests;
