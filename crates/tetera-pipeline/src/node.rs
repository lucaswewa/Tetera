//! Nodes: what each declares, its descriptor, and how it runs, prepared once with its
//! parameters and then stepped value by value.

use crate::port::{PortSpec, PortType, Value};
use schemars::JsonSchema;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use tetera_compute::Compute;
use tetera_core::{Error, Result};
use tetera_store::MadeArtifact;

/// The backends a node can run on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Backends {
    /// The CPU.
    pub cpu: bool,
    /// CUDA.
    pub cuda: bool,
}

/// What a node declares: its id and version, its ports, its parameters' JSON Schema, its
/// backends, and whether the fusion pass may fold it into a fused kernel. Its names are owned
/// or static: an extension's node is described at run time (P2.03a), a stock node in code.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Descriptor {
    /// Its stable id, such as `tetera.crop`.
    pub id: Cow<'static, str>,
    /// Its version: a recipe may ask for one.
    pub version: u32,
    /// What it does, in a sentence.
    pub summary: Cow<'static, str>,
    /// Its inputs, in the order its step takes them.
    pub inputs: Vec<PortSpec>,
    /// Its outputs, in the order its step gives them.
    pub outputs: Vec<PortSpec>,
    /// Its parameters' JSON Schema.
    pub parameters: serde_json::Value,
    /// The backends it runs on.
    pub backends: Backends,
    /// Whether the fusion pass may fold it into a fused kernel.
    pub fusable: bool,
    /// Whether its step keeps state from one run to the next, so it runs every time even on
    /// held inputs.
    pub stateful: bool,
    /// The extension that gives it, and its version; none for a stock node (P2.03a).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extension: Option<Origin>,
}

/// The extension that gives a node, and its version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Origin {
    /// The extension's id.
    pub id: String,
    /// Its version.
    pub version: String,
}

/// The parameters of a node that takes none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoParameters {}

impl Descriptor {
    /// A node with no ports yet, taking no parameters, on the CPU alone, not fusable.
    pub fn new(
        id: impl Into<Cow<'static, str>>,
        version: u32,
        summary: impl Into<Cow<'static, str>>,
    ) -> Self {
        Self {
            id: id.into(),
            version,
            summary: summary.into(),
            extension: None,
            inputs: Vec::new(),
            outputs: Vec::new(),
            parameters: schema::<NoParameters>(),
            backends: Backends {
                cpu: true,
                cuda: false,
            },
            fusable: false,
            stateful: false,
        }
    }

    /// The same, with `port` as its next input.
    pub fn input(mut self, port: PortSpec) -> Self {
        self.inputs.push(port);
        self
    }

    /// The same, with `port` as its next output.
    pub fn output(mut self, port: PortSpec) -> Self {
        self.outputs.push(port);
        self
    }

    /// The same, on CUDA as well as the CPU: its step takes frames and images on the GPU and
    /// gives its own there.
    pub fn on_cuda(mut self) -> Self {
        self.backends.cuda = true;
        self
    }

    /// The same, fusable: the fusion pass may fold it into a fused kernel.
    pub fn fusable(mut self) -> Self {
        self.fusable = true;
        self
    }

    /// The same, stateful: its step keeps state from one run to the next.
    pub fn stateful(mut self) -> Self {
        self.stateful = true;
        self
    }

    /// The same, its parameters those of `P`.
    pub fn parameters<P: JsonSchema>(mut self) -> Self {
        self.parameters = schema::<P>();
        self
    }

    /// Whether it is sound: an id of lower-case words joined by dots; ports named uniquely on
    /// each side; and each output's type either complete or following an input that exists.
    pub fn check(&self) -> Result<()> {
        let bad = |why: String| {
            Err(Error::invalid_argument(format!(
                "node `{}`: {why}",
                self.id
            )))
        };
        let word = |w: &str| {
            !w.is_empty()
                && w.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
        };
        if !self.id.split('.').all(word) || !self.id.contains('.') {
            return bad("an id is lower-case words joined by dots, such as `tetera.crop`".into());
        }
        for (side, ports) in [("input", &self.inputs), ("output", &self.outputs)] {
            for (i, port) in ports.iter().enumerate() {
                if !word(&port.name) {
                    return bad(format!("{side} `{}` isn't a lower-case word", port.name));
                }
                if ports[..i].iter().any(|p| p.name == port.name) {
                    return bad(format!("two {side}s are named `{}`", port.name));
                }
            }
        }
        for port in &self.outputs {
            match &port.follows {
                Some(input) if !self.inputs.iter().any(|p| p.name == *input) => {
                    return bad(format!(
                        "output `{}` follows `{input}`, which is no input",
                        port.name
                    ));
                }
                None if !port.ty.is_concrete() => {
                    return bad(format!(
                        "output `{}` leaves its type open, and follows no input",
                        port.name
                    ));
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// The types of its outputs, given the types of its inputs, in order.
    pub fn output_types(&self, inputs: &[PortType]) -> Vec<PortType> {
        self.outputs
            .iter()
            .map(|port| match &port.follows {
                Some(name) => {
                    let i = self.inputs.iter().position(|p| p.name == *name);
                    i.map_or(port.ty, |i| port.ty.following(&inputs[i]))
                }
                None => port.ty,
            })
            .collect()
    }
}

/// `P`'s JSON Schema, as JSON.
fn schema<P: JsonSchema>() -> serde_json::Value {
    serde_json::to_value(schemars::schema_for!(P)).expect("a schema is JSON")
}

/// What a step runs with.
#[derive(Debug, Clone, Copy)]
pub struct Context<'a> {
    /// The backends chosen.
    pub compute: &'a Compute,
}

impl Context<'_> {
    /// Whether it runs on the GPU the steps that can: the backends have one, and the nodes
    /// were built with their CUDA paths.
    pub fn gpu(&self) -> bool {
        #[cfg(feature = "cuda")]
        let gpu = self.compute.cuda().is_some();
        #[cfg(not(feature = "cuda"))]
        let gpu = false;
        gpu
    }
}

/// A node in the registry: its descriptor, and a step made from its parameters.
pub trait Node: Send + Sync {
    /// What it declares.
    fn descriptor(&self) -> &Descriptor;

    /// A step that runs it with `parameters`, or why they won't do, in a phrase.
    fn prepare(&self, parameters: &serde_json::Value) -> Result<Box<dyn Step>>;
}

/// A node prepared with its parameters, run on one set of inputs after another. It may keep
/// state from one to the next, as temporal averaging does.
pub trait Step: Send {
    /// Its outputs, from `inputs`, which are of the types its node declared, in order.
    fn run(&mut self, context: &Context, inputs: &[&Value]) -> Result<Vec<Value>>;

    /// How far, in pixels, an output pixel reaches into its inputs around it, for tiling: 0
    /// for a pixel's own, 2 for a 5 × 5 window. `None`, the default, when it needs the whole
    /// image, or changes its size.
    fn reach(&self) -> Option<u32> {
        None
    }

    /// The artifacts its last run made, taken: none, the default, for a node that makes none
    /// (P2.07a′).
    fn artifacts(&mut self) -> Vec<MadeArtifact> {
        Vec::new()
    }
}

/// `parameters` read as `P`, or serde's words for why not, such as ``missing field `width` ``,
/// with where in them serde was, as an [`At`]: ``/levels/0/black``; a field they don't take at
/// its own name, ``/depth``; and the root, the empty pointer, for what is missing from them.
pub fn parameters<P: DeserializeOwned>(parameters: &serde_json::Value) -> Result<P> {
    serde_path_to_error::deserialize(parameters.clone()).map_err(|e| {
        let pointer = pointer(e.path());
        Error::invalid_argument(e.into_inner().to_string()).with_source(At(pointer))
    })
}

/// Where in a node's parameters something is wrong: a JSON Pointer (RFC 6901), carried as an
/// error's source so that the check places it by structure, not from its words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct At(pub String);

impl std::fmt::Display for At {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.0.as_str() {
            "" => f.write_str("at the whole"),
            pointer => write!(f, "at `{pointer}`"),
        }
    }
}

impl std::error::Error for At {}

/// An error in a node's parameters at `pointer`, a JSON Pointer such as `/width`.
pub fn wrong_at(pointer: impl Into<String>, message: impl Into<String>) -> Error {
    Error::invalid_argument(message).with_source(At(pointer.into()))
}

/// Where in its node's parameters `error` is, if it says.
pub fn pointer_of(error: &Error) -> Option<&str> {
    std::error::Error::source(error)?
        .downcast_ref::<At>()
        .map(|at| at.0.as_str())
}

/// serde's path as a JSON Pointer: each key or index after a `/`, `~` as `~0` and `/` as `~1`.
fn pointer(path: &serde_path_to_error::Path) -> String {
    use serde_path_to_error::Segment;
    path.iter()
        .filter_map(|segment| match segment {
            Segment::Seq { index } => Some(index.to_string()),
            Segment::Map { key } => Some(key.clone()),
            Segment::Enum { variant } => Some(variant.clone()),
            Segment::Unknown => None,
        })
        .map(|part| format!("/{}", part.replace('~', "~0").replace('/', "~1")))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::port::SampleType;

    fn image(name: &'static str) -> PortSpec {
        PortSpec::new(name, PortType::ANY_IMAGE, "an image")
    }

    #[derive(Debug, serde::Deserialize, JsonSchema)]
    #[serde(deny_unknown_fields)]
    struct Gain {
        /// The factor.
        gain: f64,
    }

    #[test]
    fn a_descriptor_gives_its_outputs_types_from_its_inputs() {
        let d = Descriptor::new("test.convert", 1, "converts")
            .input(image("image"))
            .input(PortSpec::new("gain", PortType::Scalar, "a gain"))
            .output(
                PortSpec::new(
                    "image",
                    PortType::Image {
                        channels: None,
                        sample: Some(SampleType::U8),
                    },
                    "it in 8 bits",
                )
                .following("image"),
            )
            .output(PortSpec::new("count", PortType::Scalar, "pixels"));
        d.check().unwrap();
        let given = [PortType::image(3, SampleType::U16), PortType::Scalar];
        assert_eq!(
            d.output_types(&given),
            [PortType::image(3, SampleType::U8), PortType::Scalar]
        );
        let json = serde_json::to_value(&d).unwrap();
        assert_eq!(json["outputs"][0]["follows"], "image");
        assert_eq!(json["outputs"][0]["type"]["sample"], "u8");
        assert!(json["outputs"][1].get("follows").is_none());
        assert_eq!(json["backends"]["cpu"], true);
    }

    #[test]
    fn a_descriptor_that_isnt_sound_is_refused() {
        let ok = || Descriptor::new("test.ok", 1, "fine").input(image("image"));
        let message = |d: Descriptor| d.check().unwrap_err().to_string();
        for id in ["crop", "Test.Crop", "test..crop", "test.crop-it", ".crop"] {
            assert!(Descriptor::new(id, 1, "x").check().is_err(), "{id}");
        }
        assert!(Descriptor::new("tetera.crop_2", 1, "x").check().is_ok());
        assert_eq!(
            message(ok().input(image("image"))),
            "node `test.ok`: two inputs are named `image`"
        );
        assert_eq!(
            message(ok().output(image("out"))),
            "node `test.ok`: output `out` leaves its type open, and follows no input"
        );
        assert_eq!(
            message(ok().output(image("out").following("picture"))),
            "node `test.ok`: output `out` follows `picture`, which is no input"
        );
        assert_eq!(
            message(ok().input(image("Big"))),
            "node `test.ok`: input `Big` isn't a lower-case word"
        );
        let two_outputs = ok()
            .output(image("a").following("image"))
            .output(image("a").following("image"));
        assert_eq!(
            message(two_outputs),
            "node `test.ok`: two outputs are named `a`"
        );
        assert!(ok().output(image("out").following("image")).check().is_ok());
    }

    #[test]
    fn parameters_are_read_with_serdes_own_words_and_have_a_schema() {
        let gain: Gain = parameters(&serde_json::json!({"gain": 2.5})).unwrap();
        assert_eq!(gain.gain, 2.5);
        let err = |v| parameters::<Gain>(&v).unwrap_err().to_string();
        assert_eq!(err(serde_json::json!({})), "missing field `gain`");
        // Where, as the error's source says it to a reader of its chain.
        let source = |v| {
            let e = parameters::<Gain>(&v).unwrap_err();
            std::error::Error::source(&e).map(ToString::to_string)
        };
        assert_eq!(
            source(serde_json::json!({})).as_deref(),
            Some("at the whole")
        );
        assert_eq!(
            source(serde_json::json!({"gain": "high"})).as_deref(),
            Some("at `/gain`")
        );
        assert_eq!(
            err(serde_json::json!({"gain": 1.0, "offset": 2})),
            "unknown field `offset`, expected `gain`"
        );
        assert_eq!(
            err(serde_json::json!({"gain": "high"})),
            "invalid type: string \"high\", expected f64"
        );
        let d = Descriptor::new("test.gain", 2, "gains").parameters::<Gain>();
        assert_eq!(d.parameters["properties"]["gain"]["type"], "number");
        let none = Descriptor::new("test.none", 1, "nothing");
        assert_eq!(none.parameters["type"], "object");
        assert!(parameters::<NoParameters>(&serde_json::json!({})).is_ok());
        assert!(parameters::<NoParameters>(&serde_json::json!({"x": 1})).is_err());
    }
}
