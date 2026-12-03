//! The safe node trait (P2.02c, ADR-0026): a node in safe Rust, its descriptor in the pipeline's
//! JSON, its parameters read through serde and described by their JSON Schema.
//!
//! An extension of nodes is exported with `export!(nodes: [A, B])`: the SDK makes the
//! extension, its description from the nodes' descriptors, and each step from its node's
//! parameters.

use crate::instrument::{Instrument, Stop};
use crate::workflow::{self, Workflow};
use crate::{Description, Extension, Item, Step};
use schemars::JsonSchema;
use serde::Serialize;
use serde::de::DeserializeOwned;

/// A node, in safe Rust: its descriptor, and its steps from its parameters.
pub trait Node: Send + Sync + 'static {
    /// Its parameters, read from the recipe's JSON through serde, and described by their JSON
    /// Schema to the catalogue and, in M4, to forms.
    type Params: DeserializeOwned + JsonSchema;

    /// What it is: its id, its ports, what it does.
    fn descriptor(&self) -> NodeDescriptor;

    /// A step for `params`: or why not.
    fn prepare(&self, params: Self::Params) -> Result<Box<dyn Step>, String>;
}

/// What a node declares: the pipeline's descriptor, less what the SDK fills in (its
/// parameters' schema, that it isn't fusable).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NodeDescriptor {
    /// Its id: lower-case words joined by dots, one of its manifest's `provides.nodes`.
    pub id: String,
    /// Its version: a recipe may ask for one.
    pub version: u32,
    /// What it does, in a sentence.
    pub summary: String,
    /// Its inputs, in the order its step takes them.
    pub inputs: Vec<Port>,
    /// Its outputs, in the order its step makes them.
    pub outputs: Vec<Port>,
    /// Whether its step keeps state from one run to the next.
    pub stateful: bool,
    /// Where it runs: the CPU, the GPU, or both (P2.03c).
    #[serde(skip)]
    pub backends: Backends,
}

/// Where a node runs. On the GPU, its step is given frames and images there, as
/// [`crate::DeviceValue`]s, and makes its own there: its extension's manifest must name the
/// `gpu` permission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Backends {
    /// The CPU: its step is given values on the host, as when there is no GPU.
    pub cpu: bool,
    /// The host's GPU, when the server has one.
    pub gpu: bool,
}

impl NodeDescriptor {
    /// Node `id`, version 1, doing `summary`, with no ports yet.
    pub fn new(id: &str, summary: &str) -> Self {
        Self {
            id: id.to_owned(),
            version: 1,
            summary: summary.to_owned(),
            inputs: Vec::new(),
            outputs: Vec::new(),
            stateful: false,
            backends: Backends {
                cpu: true,
                gpu: false,
            },
        }
    }

    /// The same, with an input.
    pub fn input(mut self, port: Port) -> Self {
        self.inputs.push(port);
        self
    }

    /// The same, with an output.
    pub fn output(mut self, port: Port) -> Self {
        self.outputs.push(port);
        self
    }

    /// The same, its step keeping state between runs.
    pub fn stateful(mut self) -> Self {
        self.stateful = true;
        self
    }

    /// The same, on the GPU as well as the CPU: on the GPU when the server has one, its step
    /// given frames and images there.
    pub fn on_gpu(mut self) -> Self {
        self.backends.gpu = true;
        self
    }

    /// The same, on the GPU alone: without a GPU, unavailable, and the catalogue says why.
    pub fn on_gpu_alone(mut self) -> Self {
        self.backends = Backends {
            cpu: false,
            gpu: true,
        };
        self
    }
}

/// A port: its name, its type, what it is for.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Port {
    /// Its name: a lower-case word, unique on its side.
    pub name: String,
    /// What it carries.
    #[serde(rename = "type")]
    pub ty: PortType,
    /// On an output, the input whose type fills in what its own leaves open.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub follows: Option<String>,
    /// What it is for, in a sentence.
    pub summary: String,
}

impl Port {
    /// Port `name` of type `ty`, for `summary`.
    pub fn new(name: &str, ty: PortType, summary: &str) -> Self {
        Self {
            name: name.to_owned(),
            ty,
            follows: None,
            summary: summary.to_owned(),
        }
    }

    /// The same, its type filled in from input `input`'s.
    pub fn follows(mut self, input: &str) -> Self {
        self.follows = Some(input.to_owned());
        self
    }
}

/// What a port carries, as the pipeline names it. On an input, an image's channels or sample
/// type left out means any; on an output that follows an input, they are the input's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum PortType {
    /// A raw mosaic.
    Raw,
    /// An image of interleaved channels.
    Image {
        /// Its channels to a pixel.
        #[serde(skip_serializing_if = "Option::is_none")]
        channels: Option<u8>,
        /// Its samples' type.
        #[serde(skip_serializing_if = "Option::is_none")]
        sample: Option<Sample>,
    },
    /// One number.
    Scalar,
    /// Named numbers.
    Table,
}

impl PortType {
    /// An image of any channels and samples.
    pub const ANY_IMAGE: Self = Self::Image {
        channels: None,
        sample: None,
    };
}

/// An image's sample type.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Sample {
    /// 8 bits, unsigned.
    U8,
    /// 16 bits, unsigned.
    U16,
    /// 32-bit floats.
    F32,
}

/// A node, its parameters' type forgotten: what the extension of nodes keeps.
trait Erased: Send + Sync {
    fn item(&self) -> Item;
    fn id(&self) -> String;
    fn prepare_json(&self, params: &str) -> Result<Box<dyn Step>, String>;
}

impl<N: Node> Erased for N {
    fn item(&self) -> Item {
        Item::node(
            self.descriptor(),
            serde_json::to_value(schemars::schema_for!(N::Params)).expect("a schema is JSON"),
        )
    }

    fn id(&self) -> String {
        self.descriptor().id
    }

    fn prepare_json(&self, params: &str) -> Result<Box<dyn Step>, String> {
        let params =
            serde_json::from_str(params).map_err(|e| format!("its parameters don't parse: {e}"))?;
        self.prepare(params)
    }
}

/// An extension made of nodes and workflows, as `export!(nodes: […], workflows: […])` makes it.
#[derive(Default)]
pub struct Nodes {
    nodes: Vec<Box<dyn Erased>>,
    workflows: Vec<Box<dyn workflow::Erased>>,
}

impl Nodes {
    /// None yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// The same, with `node`.
    pub fn with<N: Node>(mut self, node: N) -> Self {
        self.nodes.push(Box::new(node));
        self
    }

    /// The same, with `workflow`.
    pub fn with_workflow<W: Workflow>(mut self, workflow: W) -> Self {
        self.workflows.push(Box::new(workflow));
        self
    }

    fn workflow(&self, id: &str) -> Result<&dyn workflow::Erased, String> {
        self.workflows
            .iter()
            .find(|w| w.item().id == id)
            .map(AsRef::as_ref)
            .ok_or_else(|| format!("this extension has no workflow `{id}`"))
    }
}

impl Extension for Nodes {
    fn describe(&self) -> Description {
        Description {
            nodes: self.nodes.iter().map(|n| n.item()).collect(),
            workflows: self.workflows.iter().map(|w| w.item()).collect(),
            ..Description::default()
        }
    }

    fn prepare(&self, node: &str, params: &str) -> Result<Box<dyn Step>, String> {
        self.nodes
            .iter()
            .find(|n| n.id() == node)
            .ok_or_else(|| format!("this extension has no node `{node}`"))?
            .prepare_json(params)
    }

    fn check(&self, workflow: &str, params: &str) -> Result<(), String> {
        self.workflow(workflow)?.check_json(params)
    }

    fn work(
        &self,
        workflow: &str,
        params: &str,
        instrument: &Instrument<'_>,
    ) -> Result<serde_json::Value, Stop> {
        self.workflow(workflow)?.run_json(instrument, params)
    }
}

impl Item {
    /// A node's item: its descriptor, its parameters' JSON Schema, its backends, and not
    /// fusable. For an extension of its own, not of [`Node`]s.
    pub fn node(descriptor: NodeDescriptor, parameters: serde_json::Value) -> Self {
        let serde_json::Value::Object(mut more) =
            serde_json::to_value(&descriptor).expect("a descriptor is JSON")
        else {
            unreachable!("a descriptor is an object");
        };
        more.remove("id");
        more.insert("parameters".into(), parameters);
        let Backends { cpu, gpu } = descriptor.backends;
        more.insert(
            "backends".into(),
            serde_json::json!({ "cpu": cpu, "cuda": gpu }),
        );
        more.insert("fusable".into(), false.into());
        Self {
            id: descriptor.id,
            more,
        }
    }
}
