//! A worker's artifacts (P2.07a″, ADR-0030): asked for in messages, a part's pixels in memory
//! that the host made for it.
//!
//! The host makes the memory, as large as the part is, once the artifact is begun. The worker
//! fills it, and says that the part is there. The host then copies it out, so what the worker
//! does with the memory afterwards changes nothing.

use super::Pool;
use crate::artifacts::{Did, Making};
use tetera_core::{Error, Result};
use tetera_ext_sdk::artifact::Request;
use tetera_shm::Segment;
use tetera_store::artifact::kinds::SampleType;
use tetera_store::{MadeArtifact, Maker, Pixels};

/// Memory made for a part.
#[derive(Debug)]
struct Memory {
    id: String,
    part: u32,
    sample: SampleType,
    count: usize,
    segment: Segment,
}

/// The artifacts of one run on a worker. What isn't finished goes when this drops.
#[derive(Debug)]
pub(crate) struct Drafts {
    pub(crate) making: Making,
    /// The last part's, which isn't given yet.
    memory: Option<Memory>,
}

impl Drafts {
    pub(crate) fn new(maker: Maker) -> Self {
        Self {
            making: Making::new(maker),
            memory: None,
        }
    }

    /// Makes memory for part `part` of artifact `id`: its name.
    pub(crate) fn make(&mut self, id: String, part: u32, pool: &mut Pool) -> Result<String> {
        let (sample, count, bytes) = self.making.room(&id, part)?;
        if let Some(last) = self.memory.take() {
            pool.give(last.segment);
        }
        let segment = pool.take(bytes).map_err(Error::internal)?;
        let name = segment.name().to_owned();
        self.memory = Some(Memory {
            id,
            part,
            sample,
            count,
            segment,
        });
        Ok(name)
    }

    /// The pixels that `request` gives, if it gives a part: copied out of its memory.
    pub(crate) fn pixels(
        &mut self,
        request: &serde_json::Result<Request>,
        pool: &mut Pool,
    ) -> Result<Option<Pixels>> {
        let Ok(Request::Part { id, part }) = request else {
            return Ok(None);
        };
        let asked = |m: &mut Memory| m.id == *id && m.part == *part;
        let Some(memory) = self.memory.take_if(asked) else {
            return Err(Error::invalid_argument(format!(
                "part {part}, without memory that was made for it"
            )));
        };
        let n = memory.count;
        let pixels = match memory.sample {
            SampleType::U8 => read(&memory.segment, vec![0; n]).map(Pixels::U8),
            SampleType::U16 => read(&memory.segment, vec![0; n]).map(Pixels::U16),
            SampleType::F32 => read(&memory.segment, vec![0.0; n]).map(Pixels::F32),
        };
        pool.give(memory.segment);
        pixels.map(Some)
    }

    /// Does a node's `request`: the artifact's id. One finished is kept until the run ends.
    pub(crate) fn ask(&mut self, request: serde_json::Value, pool: &mut Pool) -> Result<String> {
        let request = serde_json::from_value(request);
        let pixels = self.pixels(&request, pool)?;
        match self.making.ask(request, pixels)? {
            Did::To(id) => Ok(id),
            Did::Finished(made, _) => {
                let id = made.id.clone();
                self.making.push(*made);
                Ok(id)
            }
        }
    }

    /// What was finished, the memory given back.
    pub(crate) fn end(mut self, pool: &mut Pool) -> Vec<MadeArtifact> {
        if let Some(last) = self.memory.take() {
            pool.give(last.segment);
        }
        self.making.take()
    }
}

fn read<T: tetera_shm::Sample>(segment: &Segment, mut samples: Vec<T>) -> Result<Vec<T>> {
    segment.read(0, &mut samples)?;
    Ok(samples)
}
