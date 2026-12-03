//! Extension nodes in the pipeline (P2.03a): an extension's node as a pipeline node, beside
//! the stock nodes in one registry.
//!
//! - **Its descriptor** is read from the extension's description, the pipeline's own JSON, its
//!   extension and version added for the catalogue.
//! - **At the start,** each loaded extension's nodes are checked, as the registry checks stock
//!   nodes, and must clash with no node already registered. An extension whose node fails is
//!   refused whole: its nodes aren't registered, and its plan says why.
//! - **Its steps** call the extension across the boundary (P2.02b). The pipeline moves a value
//!   from the GPU to the host, and counts the copy, before a step of a node on the CPU alone,
//!   so such a step converts host values only.
//! - **A node on the GPU** (P2.03c), from an extension whose manifest names `gpu`, is run there
//!   when the backends have one: its frames and images are lent where they are, and its own
//!   are made there, so nothing is copied to the host. Without the permission, a node on both
//!   runs on the CPU alone, and one on the GPU alone is refused.
//! - **A step's failure,** or its panic, is its frame's or its job's, never the server's.

use crate::calls::{Lend, Step as ExtensionStep};
use crate::host::Made;
use crate::installed::Extensions;
use crate::loader::Loaded;
use crate::worker::Supervised;
use std::borrow::Cow;
use std::sync::Arc;
use tetera_compute::imaging::MosaicLayout;
use tetera_core::frame::format::BayerPattern;
use tetera_core::{Error, Result};
use tetera_ext_sdk::{Data, Item, abi};
use tetera_imaging::{Image, Mosaic};
use tetera_pipeline::node::Origin;
use tetera_pipeline::{Context, Descriptor, Node, PortType, Registry, Step, Value};
use tetera_store::MadeArtifact;

/// An extension's node, as a pipeline node.
pub struct ExtensionNode {
    loaded: Arc<Loaded>,
    descriptor: Descriptor,
}

impl ExtensionNode {
    /// The node `item` describes, given by `loaded`: or why it can't be one.
    pub fn new(loaded: Arc<Loaded>, item: &Item) -> std::result::Result<Self, String> {
        let mut descriptor = descriptor(item)?;
        if descriptor.backends.cuda && !loaded.gpu.permitted() {
            if !descriptor.backends.cpu {
                return Err(format!(
                    "node `{}` runs on the GPU alone, which needs the `gpu` permission, and {}'s \
                     manifest doesn't name it",
                    item.id, loaded.id
                ));
            }
            tracing::warn!(
                extension = %loaded.id,
                "node `{}` runs on the GPU too, which needs the `gpu` permission its manifest \
                 doesn't name: it runs on the CPU alone",
                item.id
            );
            descriptor.backends.cuda = false;
        }
        descriptor.extension = Some(Origin {
            id: loaded.id.clone(),
            version: loaded.version.clone(),
        });
        Ok(Self { loaded, descriptor })
    }
}

/// The descriptor `item` gives, checked: a node the pipeline can take from an extension.
pub(crate) fn descriptor(item: &Item) -> std::result::Result<Descriptor, String> {
    let mut json = item.more.clone();
    json.insert("id".into(), item.id.clone().into());
    let descriptor: Descriptor = serde_json::from_value(json.into())
        .map_err(|e| format!("node `{}`'s descriptor isn't the pipeline's: {e}", item.id))?;
    descriptor.check().map_err(|e| e.message().to_owned())?;
    if !descriptor.backends.cpu && !descriptor.backends.cuda {
        return Err(format!(
            "node `{}` runs neither on the CPU nor on the GPU",
            item.id
        ));
    }
    if descriptor.fusable {
        return Err(format!(
            "node `{}` says it is fusable: fusion is the stock nodes'",
            item.id
        ));
    }
    let ports = descriptor.inputs.iter().chain(&descriptor.outputs);
    if let Some(port) = ports
        .into_iter()
        .find(|p| matches!(p.ty, PortType::Encoded { .. }))
    {
        return Err(format!(
            "node `{}`'s port `{}` carries an encoded image, which ABI 1 doesn't",
            item.id, port.name
        ));
    }
    Ok(descriptor)
}

impl Node for ExtensionNode {
    fn descriptor(&self) -> &Descriptor {
        &self.descriptor
    }

    fn prepare(&self, parameters: &serde_json::Value) -> Result<Box<dyn Step>> {
        let step = self
            .loaded
            .prepare(&self.descriptor.id, &parameters.to_string())
            .map_err(|why| Error::invalid_argument(format!("{}: {why}", self.loaded.id)))?;
        Ok(Box::new(Running {
            id: self.loaded.id.clone(),
            step,
            on_gpu: self.descriptor.backends.cuda,
        }))
    }
}

/// An extension node's step, in the pipeline.
struct Running {
    id: String,
    step: ExtensionStep,
    /// Whether its node runs on the GPU when the backends have one.
    on_gpu: bool,
}

impl Step for Running {
    fn run(&mut self, context: &Context, inputs: &[&Value]) -> Result<Vec<Value>> {
        #[cfg(feature = "cuda")]
        let gpu = context.compute.cuda().filter(|_| self.on_gpu).cloned();
        #[cfg(not(feature = "cuda"))]
        let _ = (context, self.on_gpu);
        let lends = inputs
            .iter()
            .enumerate()
            .map(|(i, v)| {
                #[cfg(feature = "cuda")]
                if let Some(lent) = gpu.as_ref().and_then(|gpu| crate::device::lend(gpu, v)) {
                    return Ok(Lend::Lent(lent));
                }
                to_data(v)
                    .map(|d| Lend::Host(Cow::Owned(d)))
                    .map_err(|why| self.failed(&format!("input {i}: {why}")))
            })
            .collect::<Result<Vec<_>>>()?;
        let made = self
            .step
            .call(&lends, |_call| {
                #[cfg(feature = "cuda")]
                {
                    _call.device = gpu.clone();
                }
            })
            .map_err(|why| self.failed(&why))?;
        made.into_iter()
            .map(|made| match made {
                Made::Host(data) => from_data(data),
                #[cfg(feature = "cuda")]
                Made::Device(value) => Ok(value),
            })
            .collect()
    }

    fn artifacts(&mut self) -> Vec<MadeArtifact> {
        self.step.artifacts()
    }
}

impl Running {
    fn failed(&self, why: &str) -> Error {
        Error::internal(format!("extension {}: {why}", self.id))
    }
}

/// A Python extension's node, as a pipeline node (P2.05). It runs on the CPU, in its worker.
pub struct PythonNode {
    worker: Arc<Supervised>,
    descriptor: Descriptor,
}

impl PythonNode {
    /// The node `item` describes, run by `worker`: or why it can't be one.
    pub fn new(worker: Arc<Supervised>, item: &Item) -> std::result::Result<Self, String> {
        let mut descriptor = descriptor(item)?;
        let manifest = &worker.extension().manifest;
        descriptor.extension = Some(Origin {
            id: manifest.id.clone(),
            version: manifest.version.to_string(),
        });
        Ok(Self { worker, descriptor })
    }
}

impl Node for PythonNode {
    fn descriptor(&self) -> &Descriptor {
        &self.descriptor
    }

    /// Its worker checks the parameters, so that a recipe's are refused when it is made.
    fn prepare(&self, parameters: &serde_json::Value) -> Result<Box<dyn Step>> {
        let id = &self.worker.extension().manifest.id;
        self.worker
            .check(&self.descriptor.id, parameters.clone())
            .map_err(|why| Error::invalid_argument(format!("{id}: {why}")))?;
        Ok(Box::new(RunningPython {
            worker: self.worker.clone(),
            node: self.descriptor.id.to_string(),
            parameters: parameters.clone(),
            artifacts: Vec::new(),
        }))
    }
}

/// A Python node's step, in the pipeline.
struct RunningPython {
    worker: Arc<Supervised>,
    node: String,
    parameters: serde_json::Value,
    /// Those that its last run finished.
    artifacts: Vec<MadeArtifact>,
}

impl Step for RunningPython {
    fn run(&mut self, _: &Context, inputs: &[&Value]) -> Result<Vec<Value>> {
        self.artifacts.clear();
        let id = &self.worker.extension().manifest.id;
        let failed = |why: String| Error::internal(format!("extension {id}: {why}"));
        let data = inputs
            .iter()
            .enumerate()
            .map(|(i, v)| to_data(v).map_err(|why| failed(format!("input {i}: {why}"))))
            .collect::<Result<Vec<_>>>()?;
        let (made, artifacts) = self
            .worker
            .run_making(&self.node, self.parameters.clone(), &data)
            .map_err(failed)?;
        self.artifacts = artifacts;
        made.into_iter().map(from_data).collect()
    }

    fn artifacts(&mut self) -> Vec<MadeArtifact> {
        std::mem::take(&mut self.artifacts)
    }
}

/// ABI 1's tile for a pattern.
pub(crate) fn tile(pattern: BayerPattern) -> u32 {
    match pattern {
        BayerPattern::Rggb => abi::bayer::RGGB,
        BayerPattern::Bggr => abi::bayer::BGGR,
        BayerPattern::Grbg => abi::bayer::GRBG,
        BayerPattern::Gbrg => abi::bayer::GBRG,
    }
}

/// The pattern for ABI 1's tile.
pub(crate) fn pattern(tile: u32) -> Result<BayerPattern> {
    Ok(match tile {
        abi::bayer::RGGB => BayerPattern::Rggb,
        abi::bayer::BGGR => BayerPattern::Bggr,
        abi::bayer::GRBG => BayerPattern::Grbg,
        abi::bayer::GBRG => BayerPattern::Gbrg,
        other => {
            return Err(Error::internal(format!(
                "a mosaic's tile {other}, which ABI 1 doesn't have"
            )));
        }
    })
}

/// A pipeline value on the host, as the host's value for a step.
pub(crate) fn to_data(value: &Value) -> std::result::Result<Data, String> {
    Ok(match value {
        Value::Raw(m) => {
            let layout = m.layout();
            Data::Raw {
                width: layout.width,
                height: layout.height,
                bayer: tile(layout.pattern),
                bits: u32::from(layout.significant_bits),
                sites: m.sites().to_vec(),
            }
        }
        Value::U8(i) => Data::U8 {
            width: i.width(),
            height: i.height(),
            channels: u32::from(i.channels()),
            samples: i.data().to_vec(),
        },
        Value::U16(i) => Data::U16 {
            width: i.width(),
            height: i.height(),
            channels: u32::from(i.channels()),
            samples: i.data().to_vec(),
        },
        Value::F32(i) => Data::F32 {
            width: i.width(),
            height: i.height(),
            channels: u32::from(i.channels()),
            samples: i.data().to_vec(),
        },
        Value::Scalar(v) => Data::Scalar(*v),
        Value::Table(t) => Data::Table(t.clone()),
        other => {
            return Err(format!(
                "a value of type {}, which an extension's node doesn't take",
                other.port_type()
            ));
        }
    })
}

/// A step's output, as a pipeline value.
pub(crate) fn from_data(data: Data) -> Result<Value> {
    let channels =
        |c: u32| u8::try_from(c).map_err(|_| Error::internal(format!("an image of {c} channels")));
    Ok(match data {
        Data::Raw {
            width,
            height,
            bayer,
            bits,
            sites,
        } => {
            let layout = MosaicLayout {
                width,
                height,
                pattern: pattern(bayer)?,
                significant_bits: u8::try_from(bits)
                    .map_err(|_| Error::internal(format!("a mosaic of {bits} bits")))?,
            };
            Value::Raw(Mosaic::new(layout, sites)?)
        }
        Data::U8 {
            width,
            height,
            channels: c,
            samples,
        } => Value::U8(Image::new(width, height, channels(c)?, samples)?),
        Data::U16 {
            width,
            height,
            channels: c,
            samples,
        } => Value::U16(Image::new(width, height, channels(c)?, samples)?),
        Data::F32 {
            width,
            height,
            channels: c,
            samples,
        } => Value::F32(Image::new(width, height, channels(c)?, samples)?),
        Data::Scalar(v) => Value::Scalar(v),
        Data::Table(t) => Value::Table(t),
    })
}

impl Extensions {
    /// Registers each extension's nodes in `registry`, Rust's and then Python's, beside the nodes
    /// already there. An extension whose node isn't sound, or clashes with a node already
    /// registered, is refused whole: none of its nodes is registered, and its plan says why. How
    /// many nodes were registered.
    pub fn register_nodes(&mut self, registry: &mut Registry) -> usize {
        type Made = std::result::Result<Vec<Arc<dyn Node>>, String>;
        fn each<N: Node + 'static>(
            items: &[Item],
            make: impl Fn(&Item) -> std::result::Result<N, String>,
        ) -> Made {
            let node = |item| Ok(Arc::new(make(item)?) as Arc<dyn Node>);
            items.iter().map(node).collect()
        }
        let mut all: Vec<(String, Made)> = Vec::new();
        for loaded in &self.loaded {
            let shared = Arc::new(loaded.clone());
            let make = |item: &Item| ExtensionNode::new(shared.clone(), item);
            all.push((loaded.id.clone(), each(&loaded.description.nodes, make)));
        }
        for worker in &self.python {
            let extension = worker.extension();
            let make = |item: &Item| PythonNode::new(worker.clone(), item);
            let nodes = each(&extension.description.nodes, make);
            all.push((extension.manifest.id.clone(), nodes));
        }
        let mut registered = 0;
        for (id, nodes) in all {
            let added = nodes.and_then(|nodes| {
                for node in &nodes {
                    let node = &node.descriptor().id;
                    if registry.find(node, None).is_ok() {
                        return Err(format!(
                            "node `{node}` is registered already, by Tetera or another extension"
                        ));
                    }
                }
                let n = nodes.len();
                for node in nodes {
                    registry
                        .register(node)
                        .map_err(|e| e.message().to_owned())?;
                }
                Ok(n)
            });
            match added {
                Ok(n) => registered += n,
                Err(why) => self.refuse(&id, why),
            }
        }
        registered
    }
}
