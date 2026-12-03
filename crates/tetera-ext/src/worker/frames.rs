//! Frames in shared memory: an input put there for a worker to read, an output's memory made
//! for a worker to write, and the output taken out when it is done. The memory is kept, and
//! used again for the next frame (P2.05).

use super::message::{Frame, Sample, Tile, Value};
use tetera_ext_sdk::owned::{Data, MAX_OUTPUTS};
use tetera_shm::Segment;

/// The most segments kept for later calls.
const KEPT: usize = 8;

/// Segments that no call is using, kept for the next.
#[derive(Debug, Default)]
pub struct Pool {
    free: Vec<Segment>,
    made: u64,
}

impl Pool {
    /// A segment of `bytes` at least: the smallest kept that is large enough, or a new one in
    /// place of a smaller one.
    pub fn take(&mut self, bytes: usize) -> Result<Segment, String> {
        let smallest = |least: usize| {
            let large = self.free.iter().enumerate();
            large
                .filter(|(_, s)| s.bytes() >= least)
                .min_by_key(|(_, s)| s.bytes())
                .map(|(i, _)| i)
        };
        if let Some(i) = smallest(bytes) {
            return Ok(self.free.swap_remove(i));
        }
        if let Some(i) = smallest(0) {
            self.free.swap_remove(i);
        }
        self.made += 1;
        Segment::create(bytes).map_err(|e| e.message().to_owned())
    }

    /// Keeps `segment` for a later call, unless enough are kept.
    pub fn give(&mut self, segment: Segment) {
        if self.free.len() < KEPT {
            self.free.push(segment);
        }
    }

    /// Where those kept are.
    #[cfg(test)]
    pub(crate) fn paths(&self) -> Vec<std::path::PathBuf> {
        let path = |s: &Segment| std::path::Path::new("/dev/shm").join(s.name());
        self.free.iter().map(path).collect()
    }

    /// How many it has made.
    pub fn made(&self) -> u64 {
        self.made
    }
}

/// An input as it is sent. Its memory goes when this drops, so it is kept until the answer.
#[derive(Debug)]
pub struct Sent {
    /// What the message says of it.
    pub value: Value,
    /// Its samples, if it is a frame.
    pub segment: Option<Segment>,
}

impl Sent {
    /// `data`, its samples copied into shared memory.
    pub fn new(data: &Data, pool: &mut Pool) -> Result<Self, String> {
        // Its samples must be as many as its sizes say.
        data.lend(&mut Vec::new())?;
        let image = |width: u32, height: u32, channels: u32, sample| Frame::Image {
            width,
            height,
            channels,
            sample,
        };
        let (frame, segment) = match data {
            Data::Scalar(value) => {
                return Ok(Self::number(Value::Scalar { value: *value }));
            }
            Data::Table(values) => {
                let values = values.clone();
                return Ok(Self::number(Value::Table { values }));
            }
            Data::Raw {
                width,
                height,
                bayer,
                bits,
                sites,
            } => {
                let tile = Tile::of(*bayer).ok_or("its tile isn't one of the four")?;
                let frame = Frame::Raw {
                    width: *width,
                    height: *height,
                    tile,
                    bits: *bits,
                };
                (frame, filled(sites, pool)?)
            }
            Data::U8 {
                width,
                height,
                channels,
                samples,
            } => (
                image(*width, *height, *channels, Sample::U8),
                filled(samples, pool)?,
            ),
            Data::U16 {
                width,
                height,
                channels,
                samples,
            } => (
                image(*width, *height, *channels, Sample::U16),
                filled(samples, pool)?,
            ),
            Data::F32 {
                width,
                height,
                channels,
                samples,
            } => (
                image(*width, *height, *channels, Sample::F32),
                filled(samples, pool)?,
            ),
        };
        Ok(Self {
            value: Value::Frame {
                segment: segment.name().to_owned(),
                frame,
            },
            segment: Some(segment),
        })
    }

    fn number(value: Value) -> Self {
        Self {
            value,
            segment: None,
        }
    }
}

/// Shared memory holding `samples`.
fn filled<T: tetera_shm::Sample>(samples: &[T], pool: &mut Pool) -> Result<Segment, String> {
    let mut segment = pool.take(size_of_val(samples))?;
    segment
        .write(0, samples)
        .map_err(|e| e.message().to_owned())?;
    Ok(segment)
}

/// The memory made for a run's outputs, by index.
#[derive(Debug, Default)]
pub struct Outputs(Vec<Option<(Frame, Segment)>>);

impl Outputs {
    /// Memory for output `index`, to hold `frame`: its name. Each output gets its memory once.
    pub fn make(&mut self, index: usize, frame: Frame, pool: &mut Pool) -> Result<String, String> {
        if index >= MAX_OUTPUTS {
            return Err(format!("a run makes at most {MAX_OUTPUTS} outputs"));
        }
        if self.0.get(index).is_some_and(Option::is_some) {
            return Err(format!("output {index} has its memory already"));
        }
        let bytes = frame.bytes().map_err(|e| format!("output {index}: {e}"))?;
        let segment = pool.take(bytes)?;
        let name = segment.name().to_owned();
        if self.0.len() <= index {
            self.0.resize_with(index + 1, || None);
        }
        self.0[index] = Some((frame, segment));
        Ok(name)
    }

    /// Gives its memory back.
    pub fn give(self, pool: &mut Pool) {
        for (_, segment) in self.0.into_iter().flatten() {
            pool.give(segment);
        }
    }

    /// The outputs a run's answer gives, `values` in order, their samples copied out of the
    /// memory made for them.
    pub fn take(&self, values: Vec<Value>) -> Result<Vec<Data>, String> {
        if values.len() > MAX_OUTPUTS {
            return Err(format!("a run makes at most {MAX_OUTPUTS} outputs"));
        }
        if self.0.len() > values.len() {
            return Err(format!(
                "it asked for output {}'s memory, and gave {} outputs",
                self.0.len() - 1,
                values.len()
            ));
        }
        values
            .into_iter()
            .enumerate()
            .map(|(i, value)| {
                let made = self.0.get(i).and_then(Option::as_ref);
                taken(made, value).map_err(|why| format!("output {i}: {why}"))
            })
            .collect()
    }
}

/// `value`, a frame's samples copied out of the memory `made` for it.
fn taken(made: Option<&(Frame, Segment)>, value: Value) -> Result<Data, String> {
    match (value, made) {
        (Value::Scalar { value }, None) => Ok(Data::Scalar(value)),
        (Value::Table { values }, None) => Ok(Data::Table(values)),
        (Value::Frame { segment, frame }, Some((asked, memory)))
            if segment == memory.name() && frame == *asked =>
        {
            copied(asked, memory)
        }
        (Value::Frame { .. }, Some(_)) => Err("it isn't the frame its memory was made for".into()),
        (Value::Frame { .. }, None) => Err("a frame in memory it never asked for".into()),
        (_, Some(_)) => Err("it asked for a frame's memory, and gave none".into()),
    }
}

/// The frame in `segment`.
fn copied(frame: &Frame, segment: &Segment) -> Result<Data, String> {
    let mut data = Data::made(&frame.spec())?;
    match &mut data {
        Data::Raw { sites: samples, .. } | Data::U16 { samples, .. } => segment.read(0, samples),
        Data::U8 { samples, .. } => segment.read(0, samples),
        Data::F32 { samples, .. } => segment.read(0, samples),
        Data::Scalar(_) | Data::Table(_) => Ok(()),
    }
    .map_err(|e| e.message().to_owned())?;
    Ok(data)
}
