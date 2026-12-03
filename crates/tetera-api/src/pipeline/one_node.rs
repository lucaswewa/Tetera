//! A recipe of one node, for a panel's button (P2.07b′): it takes a dataset's frames, as they
//! are or demosaiced, and keeps all that the node gives.

use std::collections::BTreeMap;
use tetera_core::{Error, Result};
use tetera_pipeline::node::Descriptor;
use tetera_pipeline::recipe::NodeUse;
use tetera_pipeline::{PortSpec, PortType, Recipe, SampleType};
use tetera_store::DatasetSpec;
use tetera_workflows::batch::frame_type;

/// What turns a raw frame into an image, and what it gives.
const DEMOSAIC: &str = "tetera.demosaic";
const RGB: PortType = PortType::Image {
    channels: Some(3),
    sample: Some(SampleType::U16),
};

/// The recipe named `name` of `node` with `params`, over frames of `spec`. A node that takes an
/// image gets a raw frame demosaiced.
pub(super) fn recipe(
    name: &str,
    node: &Descriptor,
    params: serde_json::Value,
    spec: &DatasetSpec,
) -> Result<Recipe> {
    let [port] = &node.inputs[..] else {
        return Err(Error::invalid_argument(format!(
            "node `{}` takes {} inputs: a panel can give it one, the frame",
            node.id,
            node.inputs.len()
        )));
    };
    let frames = frame_type(spec);
    let fed = |from: &str, to: &str| BTreeMap::from([(to.to_owned(), from.to_owned())]);
    let use_of = |id: &str, node: &str, params, inputs| NodeUse {
        id: id.to_owned(),
        node: node.to_owned(),
        version: None,
        params,
        inputs,
    };
    let mut nodes = Vec::new();
    let from = if port.ty.accepts(&frames) {
        "frame"
    } else if frames == PortType::Raw && port.ty.accepts(&RGB) {
        let none = serde_json::json!({});
        nodes.push(use_of("rgb", DEMOSAIC, none, fed("frame", "raw")));
        "rgb.image"
    } else {
        return Err(Error::invalid_argument(format!(
            "node `{}` takes {} as `{}`; the dataset's frames are {frames}",
            node.id, port.ty, port.name
        )));
    };
    nodes.push(use_of("node", &node.id, params, fed(from, &port.name)));
    let output = |p: &PortSpec| (p.name.to_string(), format!("node.{}", p.name));
    Ok(Recipe {
        name: name.to_owned(),
        summary: String::new(),
        inputs: BTreeMap::from([("frame".to_owned(), frames)]),
        nodes,
        outputs: node.outputs.iter().map(output).collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tetera_core::PixelFormat;
    use tetera_core::frame::format::BayerPattern;

    fn frames(format: PixelFormat) -> DatasetSpec {
        DatasetSpec {
            name: "frames".into(),
            kind: "capture".into(),
            format,
            width: 64,
            height: 48,
            frames: 1,
            pixel_size_um: 0.5,
            interval_s: 0.0,
            z_step_um: None,
            instrument: serde_json::json!({}),
        }
    }

    fn raw() -> DatasetSpec {
        frames(PixelFormat::bayer16(BayerPattern::Rggb, 12).unwrap())
    }

    /// A node of `inputs` inputs of `ty`, which gives an image and a number.
    fn node(inputs: usize, ty: PortType) -> Descriptor {
        let mut d = Descriptor::new("a.node", 1, "A node.");
        for name in ["a", "b"].into_iter().take(inputs) {
            d = d.input(PortSpec::new(name, ty, "An input."));
        }
        d.output(PortSpec::new("image", RGB, "An image."))
            .output(PortSpec::new("count", PortType::Scalar, "A number."))
    }

    fn one(ty: PortType, spec: &DatasetSpec) -> Result<Recipe> {
        let params = serde_json::json!({ "level": 3 });
        recipe("Panel: Button", &node(1, ty), params, spec)
    }

    /// The recipe's nodes, each with what it is fed.
    fn nodes(recipe: &Recipe) -> Vec<(&str, &str, &str)> {
        recipe
            .nodes
            .iter()
            .map(|n| {
                let (port, from) = n.inputs.first_key_value().unwrap();
                (n.node.as_str(), port.as_str(), from.as_str())
            })
            .collect()
    }

    #[test]
    fn a_node_is_fed_the_frame_as_it_is_if_it_takes_it() {
        let grey = PortType::image(1, SampleType::U8);
        for (ty, spec) in [
            (grey, frames(PixelFormat::Mono8)),
            (PortType::ANY_IMAGE, frames(PixelFormat::Rgb16)),
            (PortType::Raw, raw()),
        ] {
            let made = one(ty, &spec).unwrap();
            assert_eq!(nodes(&made), [("a.node", "a", "frame")], "{ty}");
            assert_eq!(made.inputs["frame"], frame_type(&spec));
        }
        let made = one(PortType::ANY_IMAGE, &frames(PixelFormat::Mono8)).unwrap();
        assert_eq!(made.name, "Panel: Button");
        assert_eq!(made.nodes[0].params, serde_json::json!({ "level": 3 }));
        let outputs: Vec<_> = made.outputs.into_iter().collect();
        let all = [("count", "node.count"), ("image", "node.image")]
            .map(|(a, b)| (a.to_owned(), b.to_owned()));
        assert_eq!(outputs, all);
    }

    #[test]
    fn a_raw_frame_is_demosaiced_for_a_node_that_takes_an_image() {
        for ty in [PortType::ANY_IMAGE, RGB] {
            let made = one(ty, &raw()).unwrap();
            assert_eq!(
                nodes(&made),
                [
                    ("tetera.demosaic", "raw", "frame"),
                    ("a.node", "a", "rgb.image")
                ],
                "{ty}"
            );
            assert_eq!(made.nodes[0].params, serde_json::json!({}), "its own");
            assert_eq!(made.inputs["frame"], PortType::Raw);
        }
    }

    #[test]
    fn a_node_that_cant_take_the_frame_is_refused() {
        let grey = PortType::image(1, SampleType::U8);
        for (ty, spec, said) in [
            (
                grey,
                frames(PixelFormat::Mono16),
                "the dataset's frames are",
            ),
            (grey, raw(), "the dataset's frames are a raw frame"),
            // Grey in 16 bits isn't demosaiced.
            (RGB, frames(PixelFormat::Mono16), "the dataset's frames are"),
            (
                PortType::Raw,
                frames(PixelFormat::Mono8),
                "node `a.node` takes a raw frame as `a`",
            ),
            (
                PortType::Table,
                raw(),
                "the dataset's frames are a raw frame",
            ),
        ] {
            let why = one(ty, &spec).unwrap_err();
            assert_eq!(why.kind(), tetera_core::ErrorKind::InvalidArgument, "{why}");
            assert!(why.to_string().contains(said), "{why}");
        }
        for inputs in [0, 2] {
            let node = node(inputs, PortType::ANY_IMAGE);
            let why = recipe("n", &node, serde_json::json!({}), &raw()).unwrap_err();
            let said = format!("node `a.node` takes {inputs} inputs");
            assert!(why.to_string().contains(&said), "{why}");
        }
    }
}
