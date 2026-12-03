//! The safe workflow trait (P2.06a, ADR-0029): a workflow in safe Rust, its parameters read
//! through serde and described by their JSON Schema, as a node's are.
//!
//! An extension of workflows is exported with `export!(workflows: [A, B])`, or with nodes,
//! `export!(nodes: [A], workflows: [B])`.

use crate::Item;
use crate::instrument::{Instrument, Stop};
use schemars::JsonSchema;
use serde::de::DeserializeOwned;

/// A workflow, in safe Rust.
pub trait Workflow: Send + Sync + 'static {
    /// Its parameters, described by their JSON Schema to the catalogue and, in M4, to forms.
    type Params: DeserializeOwned + JsonSchema;

    /// What it is.
    fn descriptor(&self) -> WorkflowDescriptor;

    /// Whether it can run with `params`: or why not. It is asked before a run is queued.
    fn check(&self, params: &Self::Params) -> Result<(), String> {
        let _ = params;
        Ok(())
    }

    /// Runs on `instrument`: its result, as JSON. An instrument call that says *cancelled* must
    /// end it, which `?` does.
    fn run(
        &self,
        instrument: &Instrument<'_>,
        params: Self::Params,
    ) -> Result<serde_json::Value, Stop>;
}

/// What a workflow declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkflowDescriptor {
    /// Its ID: lower-case words joined by dots, one of its manifest's `provides.workflows`.
    pub id: String,
    /// What it does, in a sentence.
    pub summary: String,
}

impl WorkflowDescriptor {
    /// Workflow `id`, doing `summary`.
    pub fn new(id: &str, summary: &str) -> Self {
        Self {
            id: id.to_owned(),
            summary: summary.to_owned(),
        }
    }
}

/// A workflow, its parameters' type forgotten: what the extension keeps.
pub(crate) trait Erased: Send + Sync {
    fn item(&self) -> Item;
    fn check_json(&self, params: &str) -> Result<(), String>;
    fn run_json(
        &self,
        instrument: &Instrument<'_>,
        params: &str,
    ) -> Result<serde_json::Value, Stop>;
}

fn read<P: DeserializeOwned>(params: &str) -> Result<P, String> {
    serde_json::from_str(params).map_err(|e| format!("its parameters don't parse: {e}"))
}

impl<W: Workflow> Erased for W {
    fn item(&self) -> Item {
        let WorkflowDescriptor { id, summary } = self.descriptor();
        let parameters =
            serde_json::to_value(schemars::schema_for!(W::Params)).expect("a schema is JSON");
        let mut item = Item::new(&id);
        item.more.insert("summary".into(), summary.into());
        item.more.insert("parameters".into(), parameters);
        item
    }

    fn check_json(&self, params: &str) -> Result<(), String> {
        self.check(&read(params)?)
    }

    fn run_json(
        &self,
        instrument: &Instrument<'_>,
        params: &str,
    ) -> Result<serde_json::Value, Stop> {
        let params = read(params)?;
        self.check(&params)?;
        self.run(instrument, params)
    }
}
