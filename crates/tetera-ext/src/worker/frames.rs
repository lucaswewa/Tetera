//! Frames in shared memory: an input put there for a worker to read, an output's memory made
//! for a worker to write, and the output taken out when it is done.

use super::message::{Frame, Sample, Tile, Value};
use tetera_ext_sdk::owned::{Data, MAX_OUTPUTS};
use tetera_shm::Segment;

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
    pub fn new(data: &Data) -> Result<Self, String> {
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
                (frame, filled(sites)?)
            }
            Data::U8 {
                width,
                height,
                channels,
                samples,
            } => (
                image(*width, *height, *channels, Sample::U8),
                filled(samples)?,
            ),
            Data::U16 {
                width,
                height,
                channels,
                samples,
            } => (
                image(*width, *height, *channels, Sample::U16),
                filled(samples)?,
            ),
            Data::F32 {
                width,
                height,
                channels,
                samples,
            } => (
                image(*width, *height, *channels, Sample::F32),
                filled(samples)?,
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

/// New shared memory holding `samples`.
fn filled<T: tetera_shm::Sample>(samples: &[T]) -> Result<Segment, String> {
    let why = |e: tetera_core::Error| e.message().to_owned();
    let mut segment = Segment::create(size_of_val(samples)).map_err(why)?;
    segment.write(0, samples).map_err(why)?;
    Ok(segment)
}

/// The memory made for a run's outputs, by index.
#[derive(Debug, Default)]
pub struct Outputs(Vec<Option<(Frame, Segment)>>);

impl Outputs {
    /// Memory for output `index`, to hold `frame`: its name. Each output gets its memory once.
    pub fn make(&mut self, index: usize, frame: Frame) -> Result<String, String> {
        if index >= MAX_OUTPUTS {
            return Err(format!("a run makes at most {MAX_OUTPUTS} outputs"));
        }
        if self.0.get(index).is_some_and(Option::is_some) {
            return Err(format!("output {index} has its memory already"));
        }
        let bytes = frame.bytes().map_err(|e| format!("output {index}: {e}"))?;
        let segment = Segment::create(bytes).map_err(|e| e.message().to_owned())?;
        let name = segment.name().to_owned();
        if self.0.len() <= index {
            self.0.resize_with(index + 1, || None);
        }
        self.0[index] = Some((frame, segment));
        Ok(name)
    }

    /// The outputs a run's answer gives, `values` in order, their samples copied out of the
    /// memory made for them.
    pub fn take(self, values: Vec<Value>) -> Result<Vec<Data>, String> {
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
        let mut made = self.0;
        made.resize_with(values.len(), || None);
        made.into_iter()
            .zip(values)
            .enumerate()
            .map(|(i, (made, value))| {
                taken(made, value).map_err(|why| format!("output {i}: {why}"))
            })
            .collect()
    }
}

/// `value`, a frame's samples copied out of the memory `made` for it.
fn taken(made: Option<(Frame, Segment)>, value: Value) -> Result<Data, String> {
    match (value, made) {
        (Value::Scalar { value }, None) => Ok(Data::Scalar(value)),
        (Value::Table { values }, None) => Ok(Data::Table(values)),
        (Value::Frame { segment, frame }, Some((asked, memory)))
            if segment == memory.name() && frame == asked =>
        {
            copied(&asked, &memory)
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
