//! Artifacts across the boundary (P2.07a′, ADR-0030): begun, given their pixels, finished or
//! dropped by a node's run or a workflow's.
//!
//! - **Each is checked twice,** by the store's own checks: what it holds when it is begun, and
//!   that every part was given when it is finished.
//! - **It stays in memory** until it is finished, and only then is it kept. What is left open at
//!   the end of a run is dropped.
//! - **But a pyramid written by regions** (P3.02d), a workflow's only, is begun in the store at
//!   once, and each region is written as it comes, so a run holds no more than a region. So is
//!   a workflow's volume, each plane as it comes (P3.07a).
//! - **A workflow's may name the dataset it is kept with** (API 1.1). A node's may not: it is
//!   kept with its frames'.

use std::collections::BTreeMap;
use tetera_core::{Error, Result};
use tetera_ext_sdk::Input;
use tetera_ext_sdk::artifact::{MAX_ARTIFACTS, Request};
use tetera_store::artifact::Pixels;
use tetera_store::artifact::kinds::SampleType;
use tetera_store::{ArtifactWriter, Contents, MadeArtifact, Maker, NewArtifact};

/// The most bytes of pixels that a run holds at once.
const MAX_BYTES: usize = 2 << 30;

/// An artifact begun.
#[derive(Debug)]
struct Open {
    new: NewArtifact,
    parts: Vec<Option<Pixels>>,
    /// The dataset it is to be kept with, if it names one.
    dataset: Option<String>,
}

/// A run's artifacts.
#[derive(Debug)]
pub(crate) struct Making {
    maker: Maker,
    open: BTreeMap<String, Open>,
    /// Pyramids written by regions, and a workflow's volumes, in the store as they come.
    writing: BTreeMap<String, ArtifactWriter>,
    /// A node's, until its run ends.
    finished: Vec<MadeArtifact>,
    /// What their pixels take, and the most that they may.
    bytes: usize,
    pub(crate) most_bytes: usize,
    /// Whether they are a workflow's, which may name their dataset.
    pub(crate) workflow: bool,
}

/// What a call did.
#[derive(Debug, PartialEq)]
pub(crate) enum Did {
    /// Something to artifact `id`.
    To(String),
    /// Finished one, and the dataset it names, if it does.
    Finished(Box<MadeArtifact>, Option<String>),
    /// Is to begin a pyramid written by regions, or a workflow's volume, with the dataset it
    /// names, if it does: the store's writer is to be [held](Making::hold).
    Begins(Box<NewArtifact>, Option<String>),
}

fn bytes(pixels: &Pixels) -> usize {
    match pixels {
        Pixels::U8(s) => s.len(),
        Pixels::U16(s) => s.len() * 2,
        Pixels::F32(s) => s.len() * 4,
    }
}

fn held(made: &MadeArtifact) -> usize {
    made.parts.iter().map(bytes).sum()
}

/// A part's pixels, as the extension lent them.
pub(crate) fn pixels(input: &Input<'_>) -> Result<Pixels> {
    Ok(match input {
        Input::U8(i) => Pixels::U8(i.rows().flatten().copied().collect()),
        Input::U16(i) => Pixels::U16(i.rows().flatten().copied().collect()),
        Input::F32(i) => Pixels::F32(i.rows().flatten().copied().collect()),
        _ => return Err(Error::invalid_argument("a part that isn't an image")),
    })
}

impl Making {
    /// Those of a run of `maker`.
    pub(crate) fn new(maker: Maker) -> Self {
        Self {
            maker,
            open: BTreeMap::new(),
            writing: BTreeMap::new(),
            finished: Vec::new(),
            bytes: 0,
            most_bytes: MAX_BYTES,
            workflow: false,
        }
    }

    /// What makes them.
    pub(crate) fn maker(&self) -> &Maker {
        &self.maker
    }

    /// Holds `writer`, a pyramid written by regions or a volume, just begun: its id.
    pub(crate) fn hold(&mut self, writer: ArtifactWriter) -> String {
        let id = writer.id().to_owned();
        self.writing.insert(id.clone(), writer);
        id
    }

    /// Does a node's `request`: the artifact's id. One finished is kept until the run ends.
    pub(crate) fn ask_node(
        &mut self,
        request: serde_json::Result<Request>,
        pixels: Option<Pixels>,
    ) -> Result<String> {
        match self.ask(request, pixels)? {
            Did::To(id) => Ok(id),
            Did::Finished(made, _) => {
                let id = made.id.clone();
                self.push(*made);
                Ok(id)
            }
            Did::Begins(..) => Err(Error::internal("a node began an artifact in the store")),
        }
    }

    /// What was finished, taken, the first first.
    pub(crate) fn take(&mut self) -> Vec<MadeArtifact> {
        let finished = std::mem::take(&mut self.finished);
        self.bytes -= finished.iter().map(held).sum::<usize>();
        finished
    }

    /// Keeps `made` until it is taken: a node's.
    pub(crate) fn push(&mut self, made: MadeArtifact) {
        self.bytes += held(&made);
        self.finished.push(made);
    }

    /// Part `part` of artifact `id`, if there is room for it: its samples' type, how many it
    /// takes, and their bytes.
    pub(crate) fn room(&mut self, id: &str, part: u32) -> Result<(SampleType, usize, usize)> {
        let ([w, h], channels, sample) = match self.writing.get(id) {
            Some(writer) => writer.part(part)?,
            None => find(&mut self.open, id)?.new.contents.part(part)?,
        };
        let count = w as usize * h as usize * usize::from(channels);
        let bytes = count * sample.bytes() as usize;
        self.fits(bytes)?;
        Ok((sample, count, bytes))
    }

    /// A region `size` wide and high at `at` of artifact `id`, a pyramid written by regions, if
    /// there is room for it: its samples' type, how many it takes, and their bytes (P3.02d′).
    pub(crate) fn region_room(
        &mut self,
        id: &str,
        at: [u32; 2],
        size: [u32; 2],
    ) -> Result<(SampleType, usize, usize)> {
        let (sample, count) = self.writer(id)?.takes(at, size)?;
        // At most 64 MiB.
        let count = count as usize;
        let bytes = count * sample.bytes() as usize;
        self.fits(bytes)?;
        Ok((sample, count, bytes))
    }

    /// The writer of artifact `id`, a pyramid written by regions or a workflow's volume.
    fn writer(&mut self, id: &str) -> Result<&mut ArtifactWriter> {
        if !self.writing.contains_key(id) {
            find(&mut self.open, id)?;
            return Err(Error::invalid_argument(format!(
                "artifact {id:?} is given a part at a time, not by regions"
            )));
        }
        self.writing.get_mut(id).ok_or_else(|| none(id))
    }

    /// Whether `more` bytes of pixels fit.
    fn fits(&self, more: usize) -> Result<()> {
        let most = self.most_bytes;
        if self.bytes + more > most {
            return Err(Error::busy(format!(
                "more than {most} bytes of pixels at once"
            )));
        }
        Ok(())
    }

    /// Does `request`, a part's with its pixels.
    pub(crate) fn ask(
        &mut self,
        request: serde_json::Result<Request>,
        pixels: Option<Pixels>,
    ) -> Result<Did> {
        let request =
            request.map_err(|e| Error::invalid_argument(format!("a call there isn't: {e}")))?;
        match request {
            Request::Begin { mut artifact } => {
                if self.open.len() + self.writing.len() + self.finished.len() >= MAX_ARTIFACTS {
                    return Err(Error::busy(format!(
                        "{MAX_ARTIFACTS} artifacts are made already"
                    )));
                }
                // The store's own type doesn't hold the dataset: it is told it apart.
                let dataset =
                    self.dataset(artifact.as_object_mut().and_then(|a| a.remove("dataset")))?;
                let new: NewArtifact = serde_json::from_value(artifact)
                    .map_err(|e| Error::invalid_argument(format!("an artifact: {e}")))?;
                new.check()?;
                if new.contents.by_regions().is_some() {
                    if !self.workflow {
                        return Err(Error::invalid_argument(
                            "a node's artifacts are kept once its run ends: a pyramid written by regions is a workflow's",
                        ));
                    }
                    return Ok(Did::Begins(Box::new(new), dataset));
                }
                // A workflow's volume is written plane by plane; a node's is kept once its run
                // ends, as before.
                if self.workflow && matches!(new.contents, Contents::Volume { .. }) {
                    return Ok(Did::Begins(Box::new(new), dataset));
                }
                let id = uuid::Uuid::now_v7().to_string();
                let parts = vec![None; new.contents.parts() as usize];
                self.open.insert(
                    id.clone(),
                    Open {
                        new,
                        parts,
                        dataset,
                    },
                );
                Ok(Did::To(id))
            }
            Request::Part { id, part } if self.writing.contains_key(&id) => {
                let pixels =
                    pixels.ok_or_else(|| Error::invalid_argument("a part without its pixels"))?;
                // Held only while it is written.
                self.fits(bytes(&pixels))?;
                self.writer(&id)?.pixels(part, pixels)?;
                Ok(Did::To(id))
            }
            Request::Part { id, part } => {
                let pixels =
                    pixels.ok_or_else(|| Error::invalid_argument("a part without its pixels"))?;
                let fits = self.fits(bytes(&pixels));
                let open = find(&mut self.open, &id)?;
                open.new.contents.check_part(part, &pixels)?;
                let place = &mut open.parts[part as usize];
                if place.is_some() {
                    return Err(Error::invalid_argument(format!(
                        "part {part} was given already"
                    )));
                }
                fits?;
                self.bytes += bytes(&pixels);
                *place = Some(pixels);
                Ok(Did::To(id))
            }
            Request::Region { id, at, size } => {
                self.writer(&id)?;
                let pixels =
                    pixels.ok_or_else(|| Error::invalid_argument("a region without its pixels"))?;
                // Held only while it is written.
                self.fits(bytes(&pixels))?;
                self.writer(&id)?.region(at, size, pixels)?;
                Ok(Did::To(id))
            }
            Request::Finish { id } if self.writing.contains_key(&id) => {
                let writer = self.writing.remove(&id).ok_or_else(|| none(&id))?;
                writer.finish()?;
                Ok(Did::To(id))
            }
            Request::Finish { id } => {
                let open = find(&mut self.open, &id)?;
                let missing = open.parts.iter().filter(|p| p.is_none()).count();
                if missing > 0 {
                    return Err(Error::invalid_argument(format!(
                        "artifact {:?} lacks {missing} of its {} parts",
                        open.new.name,
                        open.parts.len()
                    )));
                }
                let open = self.drop_one(&id)?;
                let made = MadeArtifact {
                    id,
                    new: open.new,
                    parts: open.parts.into_iter().flatten().collect(),
                    maker: self.maker.clone(),
                };
                Ok(Did::Finished(Box::new(made), open.dataset))
            }
            Request::Drop { id } => {
                // A writer dropped leaves nothing in the store.
                if self.writing.remove(&id).is_none() {
                    self.drop_one(&id)?;
                }
                Ok(Did::To(id))
            }
        }
    }

    /// The dataset that an artifact names, `named`: a workflow's alone may, by its ID.
    fn dataset(&self, named: Option<serde_json::Value>) -> Result<Option<String>> {
        match named {
            None | Some(serde_json::Value::Null) => Ok(None),
            Some(_) if !self.workflow => Err(Error::invalid_argument(
                "a node's artifact is kept with its frames: it can't name a dataset",
            )),
            Some(serde_json::Value::String(id)) if !id.is_empty() => Ok(Some(id)),
            Some(other) => Err(Error::invalid_argument(format!(
                "an artifact's dataset is an ID, not {other}"
            ))),
        }
    }

    fn drop_one(&mut self, id: &str) -> Result<Open> {
        let open = self.open.remove(id).ok_or_else(|| none(id))?;
        self.bytes -= open.parts.iter().flatten().map(bytes).sum::<usize>();
        Ok(open)
    }
}

fn find<'a>(open: &'a mut BTreeMap<String, Open>, id: &str) -> Result<&'a mut Open> {
    open.get_mut(id).ok_or_else(|| none(id))
}

fn none(id: &str) -> Error {
    Error::not_found(format!("there is no artifact {id:?}"))
}
