//! What the server and a worker say to each other, as JSON.
//!
//! Every message has an ID. A question's ID is picked by the side that asks; its answer,
//! [`Body::Done`], [`Body::Error`] or [`Body::Cancelled`], has the same one. Each side counts its own questions, so
//! the two sides' IDs don't have to differ.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use tetera_ext_sdk::abi::{self, Kind};
use tetera_ext_sdk::owned::samples_of;

/// The protocol's version. Both sides must have the same one.
pub const PROTOCOL: u32 = 1;

/// A message.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Message {
    /// The question's ID.
    pub id: u64,
    /// What it says.
    #[serde(flatten)]
    pub body: Body,
}

/// What a message says.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Body {
    /// The worker has started: its first message.
    Hello {
        /// The protocol it speaks.
        protocol: u32,
        /// Its SDK's version.
        sdk: String,
        /// Its Python's version.
        python: String,
    },
    /// The server asks whether the worker is well.
    Ping,
    /// The server asks what nodes and workflows the worker has.
    Describe,
    /// The server asks the worker to run a node once.
    Run {
        /// The node's ID.
        node: String,
        /// Its parameters.
        params: serde_json::Value,
        /// Its inputs, in order.
        inputs: Vec<Value>,
    },
    /// The server asks whether a node takes some parameters, without running it.
    Check {
        /// The node's ID.
        node: String,
        /// Its parameters.
        params: serde_json::Value,
    },
    /// The worker, during a run, asks for memory to write an output's frame to.
    Output {
        /// Which output.
        index: usize,
        /// The frame it will hold.
        frame: Frame,
    },
    /// The server asks the worker to run a workflow.
    Work {
        /// The workflow's ID.
        workflow: String,
        /// Its parameters.
        params: serde_json::Value,
    },
    /// The server asks whether a workflow takes some parameters, without running it.
    CheckWorkflow {
        /// The workflow's ID.
        workflow: String,
        /// Its parameters.
        params: serde_json::Value,
    },
    /// The worker, during a workflow, makes one of the instrument's calls.
    Instrument {
        /// The call, as the SDK's `Request` is sent.
        request: serde_json::Value,
    },
    /// The worker, during a run, asks something about an artifact (P2.07a″).
    Artifact {
        /// What, as the SDK's `artifact::Request` is sent.
        request: serde_json::Value,
    },
    /// The worker, during a run, asks for memory to write an artifact's part to, or a region of a
    /// pyramid written by regions (P3.02d′).
    Memory {
        /// The artifact's ID.
        artifact: String,
        /// Which part, or which region.
        #[serde(flatten)]
        of: MemoryFor,
    },
    /// The answer.
    Done {
        /// What was asked for; null if nothing was.
        #[serde(default)]
        value: serde_json::Value,
    },
    /// Why there is no answer.
    Error {
        /// Why, in a phrase.
        message: String,
        /// Where in the worker's code, for its log.
        #[serde(default)]
        trace: String,
    },
    /// There is no answer, as the run was cancelled.
    Cancelled,
}

impl Body {
    /// Its name, as it is sent.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Hello { .. } => "hello",
            Self::Ping => "ping",
            Self::Describe => "describe",
            Self::Run { .. } => "run",
            Self::Check { .. } => "check",
            Self::Output { .. } => "output",
            Self::Work { .. } => "work",
            Self::CheckWorkflow { .. } => "check_workflow",
            Self::Instrument { .. } => "instrument",
            Self::Artifact { .. } => "artifact",
            Self::Memory { .. } => "memory",
            Self::Done { .. } => "done",
            Self::Error { .. } => "error",
            Self::Cancelled => "cancelled",
        }
    }
}

/// What an artifact's memory is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum MemoryFor {
    /// A part.
    Part {
        /// Which.
        part: u32,
    },
    /// A region.
    Region {
        /// Its top left, on the pyramid's largest level.
        at: [u32; 2],
        /// Its width and height.
        size: [u32; 2],
    },
}

/// A step's input or output.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Value {
    /// A frame, its samples in shared memory.
    Frame {
        /// The memory's name.
        segment: String,
        /// Its shape and format.
        frame: Frame,
    },
    /// One number.
    Scalar {
        /// The number.
        #[serde(with = "number")]
        value: f64,
    },
    /// Named numbers.
    Table {
        /// The numbers.
        #[serde(with = "numbers")]
        values: BTreeMap<String, f64>,
    },
}

/// The type of an image's samples.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Sample {
    /// 8 bits.
    U8,
    /// 16 bits.
    U16,
    /// 32-bit floats.
    F32,
}

/// A raw frame's first 2 × 2 tile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tile {
    /// Red, green; green, blue.
    Rggb,
    /// Blue, green; green, red.
    Bggr,
    /// Green, red; blue, green.
    Grbg,
    /// Green, blue; red, green.
    Gbrg,
}

impl Tile {
    /// Each with ABI 1's number for it.
    const ALL: [(Tile, u32); 4] = [
        (Tile::Rggb, abi::bayer::RGGB),
        (Tile::Bggr, abi::bayer::BGGR),
        (Tile::Grbg, abi::bayer::GRBG),
        (Tile::Gbrg, abi::bayer::GBRG),
    ];

    /// The tile ABI 1 numbers `number`.
    pub(crate) fn of(number: u32) -> Option<Self> {
        Self::ALL.iter().find(|(_, n)| *n == number).map(|t| t.0)
    }

    /// ABI 1's number for it.
    pub(crate) fn number(self) -> u32 {
        Self::ALL[self as usize].1
    }
}

/// A frame's shape and format. Its rows follow one another with no gap.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "format", rename_all = "snake_case")]
pub enum Frame {
    /// A raw frame: one 16-bit number a site.
    Raw {
        /// Sites in a row.
        width: u32,
        /// Rows.
        height: u32,
        /// Its first tile.
        tile: Tile,
        /// How many of the 16 bits count.
        bits: u32,
    },
    /// An image.
    Image {
        /// Pixels in a row.
        width: u32,
        /// Rows.
        height: u32,
        /// Samples a pixel: 1, 3 or 4.
        channels: u32,
        /// Their type.
        sample: Sample,
    },
}

impl Frame {
    /// The same, as ABI 1 asks for an output of it.
    pub(crate) fn spec(&self) -> abi::Value {
        match *self {
            Self::Raw {
                width,
                height,
                tile,
                bits,
            } => abi::Value {
                kind: Kind::RAW,
                channels: 1,
                width,
                height,
                bayer: tile.number(),
                bits,
                ..abi::Value::NONE
            },
            Self::Image {
                width,
                height,
                channels,
                sample,
            } => abi::Value {
                kind: match sample {
                    Sample::U8 => Kind::U8,
                    Sample::U16 => Kind::U16,
                    Sample::F32 => Kind::F32,
                },
                channels,
                width,
                height,
                ..abi::Value::NONE
            },
        }
    }

    /// How many bytes its samples take: or why there is no such frame.
    pub fn bytes(&self) -> Result<usize, String> {
        let size = match self {
            Self::Image {
                sample: Sample::U8, ..
            } => 1,
            Self::Image {
                sample: Sample::F32,
                ..
            } => 4,
            Self::Image { .. } | Self::Raw { .. } => 2,
        };
        Ok(samples_of(&self.spec())? * size)
    }
}

/// JSON has no NaN and no infinity, so those three numbers are sent as text.
mod number {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};

    #[derive(Deserialize)]
    #[serde(untagged)]
    pub(super) enum Sent {
        Number(f64),
        Text(String),
    }

    impl Sent {
        pub(super) fn number(self) -> Result<f64, String> {
            match self {
                Self::Number(n) => Ok(n),
                Self::Text(t) => match t.as_str() {
                    "nan" => Ok(f64::NAN),
                    "inf" => Ok(f64::INFINITY),
                    "-inf" => Ok(f64::NEG_INFINITY),
                    _ => Err(format!("`{t}` isn't a number")),
                },
            }
        }
    }

    pub(super) fn serialize<S: Serializer>(n: &f64, to: S) -> Result<S::Ok, S::Error> {
        if n.is_finite() {
            to.serialize_f64(*n)
        } else if n.is_nan() {
            to.serialize_str("nan")
        } else {
            to.serialize_str(if n.is_sign_positive() { "inf" } else { "-inf" })
        }
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<f64, D::Error> {
        Sent::deserialize(from)?.number().map_err(D::Error::custom)
    }
}

/// The same, for named numbers.
mod numbers {
    use super::number::{self, Sent};
    use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};
    use std::collections::BTreeMap;

    type Table = BTreeMap<String, f64>;

    #[derive(Serialize)]
    struct Number<'a>(#[serde(serialize_with = "number::serialize")] &'a f64);

    pub(super) fn serialize<S: Serializer>(table: &Table, to: S) -> Result<S::Ok, S::Error> {
        to.collect_map(table.iter().map(|(name, n)| (name, Number(n))))
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Table, D::Error> {
        BTreeMap::<String, Sent>::deserialize(from)?
            .into_iter()
            .map(|(name, sent)| Ok((name, sent.number().map_err(D::Error::custom)?)))
            .collect()
    }
}
