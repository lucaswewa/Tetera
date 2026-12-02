//! `ext-hello`, the smallest Rust extension of Tetera (ADR-0026): one node, `hello.greet`,
//! which counts what it is given (P2.02b). Its crate needs no unsafe code: the SDK's
//! `export!` makes its library's symbol and table.

use std::collections::BTreeMap;
use tetera_ext_sdk::{
    Description, Extension, Host, Input, Item, Level, NodeDescriptor, Outputs, Port, PortType, Step,
};

/// The extension.
struct Hello;

impl Extension for Hello {
    fn describe(&self) -> Description {
        let greet = NodeDescriptor::new("hello.greet", "Counts what it is given.")
            .input(Port::new(
                "image",
                PortType::ANY_IMAGE,
                "An image to count.",
            ))
            .output(Port::new(
                "counts",
                PortType::Table,
                "Its inputs, images, samples and sum.",
            ));
        let parameters = serde_json::json!({
            "type": "object",
            "properties": { "greeting": { "type": "string", "description": "What it logs." } },
            "additionalProperties": false,
        });
        Description {
            nodes: vec![Item::node(greet, parameters)],
            ..Description::default()
        }
    }

    fn prepare(&self, node: &str, params: &str) -> Result<Box<dyn Step>, String> {
        if node != "hello.greet" {
            return Err(format!("ext-hello runs no node `{node}`"));
        }
        let params: serde_json::Value =
            serde_json::from_str(params).map_err(|e| format!("its parameters aren't JSON: {e}"))?;
        let greeting = params["greeting"].as_str().unwrap_or("hello").to_owned();
        Ok(Box::new(Greet { greeting }))
    }
}

/// `hello.greet`: logs its greeting, and makes one output, a table counting its inputs, their
/// images and samples, and the sum of their scalars.
struct Greet {
    greeting: String,
}

impl Step for Greet {
    fn run(
        &mut self,
        host: &Host<'_>,
        inputs: &[Input<'_>],
        outputs: &mut Outputs<'_>,
    ) -> Result<(), String> {
        host.log(Level::Info, &self.greeting);
        let mut counts = BTreeMap::from([
            ("inputs".to_owned(), inputs.len() as f64),
            ("images".to_owned(), 0.0),
            ("samples".to_owned(), 0.0),
            ("sum".to_owned(), 0.0),
        ]);
        let mut add = |name: &str, by: f64| *counts.entry(name.to_owned()).or_default() += by;
        for input in inputs {
            let samples = match input {
                Input::Raw(raw) => raw.sites.rows().map(<[u16]>::len).sum::<usize>(),
                Input::U8(image) => image.rows().map(<[u8]>::len).sum(),
                Input::U16(image) => image.rows().map(<[u16]>::len).sum(),
                Input::F32(image) => image.rows().map(<[f32]>::len).sum(),
                Input::Scalar(value) => {
                    add("sum", *value);
                    continue;
                }
                Input::Table(_) => continue,
                _ => return Err("`hello.greet` runs on the CPU, and was given another kind".into()),
            };
            add("images", 1.0);
            add("samples", samples as f64);
        }
        outputs.table(0, &counts)
    }
}

tetera_ext_sdk::export!(Hello);
