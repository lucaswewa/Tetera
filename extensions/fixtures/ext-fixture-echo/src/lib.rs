//! A fixture for the calls' tests (P2.02b): nodes that copy each kind of value, keep state,
//! and misbehave on purpose, each as a node of its own.
//!
//! - `echo.copy`: each input to the output of its index, whatever its kind;
//! - `echo.count`: how many times it has run, as its one output: a step keeps its state;
//! - `echo.twice`: output 0 made twice;
//! - `echo.wrong`: output 0, an image of 2 channels, which ABI 1 doesn't have;
//! - `echo.gap`: output 1 made, output 0 not;
//! - `echo.fail`: fails, with why;
//! - `echo.panic`: panics.

use tetera_ext_sdk::{
    Description, Extension, Host, ImageMut, Input, Item, NodeDescriptor, Outputs, Port, PortType,
    Step,
};

const NODES: [&str; 7] = [
    "echo.copy",
    "echo.count",
    "echo.twice",
    "echo.wrong",
    "echo.gap",
    "echo.fail",
    "echo.panic",
];

/// The extension.
struct Echo;

impl Extension for Echo {
    fn describe(&self) -> Description {
        // Each takes an image, as a recipe sees it; `echo.count` gives a number, the rest an
        // image of the input's type (P2.03a).
        let nodes = NODES
            .iter()
            .map(|&id| {
                let d = NodeDescriptor::new(id, "A fixture's node.").input(Port::new(
                    "image",
                    PortType::ANY_IMAGE,
                    "An image.",
                ));
                let d = if id == "echo.count" {
                    d.output(Port::new("count", PortType::Scalar, "Its runs."))
                        .stateful()
                } else {
                    d.output(Port::new("image", PortType::ANY_IMAGE, "An image.").follows("image"))
                };
                Item::node(d, serde_json::json!({ "type": "object" }))
            })
            .collect();
        Description {
            nodes,
            ..Description::default()
        }
    }

    fn prepare(&self, node: &str, _params: &str) -> Result<Box<dyn Step>, String> {
        if NODES.contains(&node) {
            Ok(Box::new(Node {
                node: node.to_owned(),
                runs: 0,
            }))
        } else {
            Err(format!("the fixture runs no node `{node}`"))
        }
    }
}

struct Node {
    node: String,
    runs: u32,
}

/// Copies `rows` into `out`, row by row.
fn copy<'a, T: Copy + 'a>(rows: impl Iterator<Item = &'a [T]>, mut out: ImageMut<'_, T>) {
    for (y, row) in (0..).zip(rows) {
        out.row_mut(y).copy_from_slice(row);
    }
}

impl Step for Node {
    fn run(
        &mut self,
        _host: &Host<'_>,
        inputs: &[Input<'_>],
        outputs: &mut Outputs<'_>,
    ) -> Result<(), String> {
        self.runs += 1;
        match self.node.as_str() {
            "echo.copy" => {
                for (i, input) in inputs.iter().enumerate() {
                    match input {
                        Input::Raw(raw) => {
                            let s = raw.sites;
                            let out = outputs.raw(i, s.width(), s.height(), raw.bayer, raw.bits)?;
                            copy(s.rows(), out.sites);
                        }
                        Input::U8(m) => copy(
                            m.rows(),
                            outputs.u8(i, m.width(), m.height(), m.channels())?,
                        ),
                        Input::U16(m) => copy(
                            m.rows(),
                            outputs.u16(i, m.width(), m.height(), m.channels())?,
                        ),
                        Input::F32(m) => copy(
                            m.rows(),
                            outputs.f32(i, m.width(), m.height(), m.channels())?,
                        ),
                        Input::Scalar(value) => outputs.scalar(i, *value)?,
                        Input::Table(table) => outputs.table(i, table)?,
                        _ => return Err(format!("input {i}: a kind `echo.copy` doesn't copy")),
                    }
                }
                Ok(())
            }
            "echo.count" => outputs.scalar(0, f64::from(self.runs)),
            "echo.twice" => {
                outputs.scalar(0, 1.0)?;
                outputs.scalar(0, 2.0)
            }
            "echo.wrong" => outputs.u8(0, 4, 4, 2).map(|_| ()),
            "echo.gap" => outputs.scalar(1, 1.0),
            "echo.fail" => Err("a fixture's step fails".to_owned()),
            _ => panic!("a fixture's step panics"),
        }
    }
}

tetera_ext_sdk::export!(Echo);
