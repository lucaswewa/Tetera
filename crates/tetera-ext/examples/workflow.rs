//! A Rust extension's workflow on a pretend instrument (P2.06a, ADR-0029): it is described; its
//! bad parameters are refused; it runs, moving the stage and reading frames; it is refused
//! without the `instrument` permission; and it is cancelled half-way.
//!
//! Run it with `cargo run -p tetera-ext --example workflow`. `-- --smoke` is the same.

use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use tetera_core::{ErrorKind, Result};
use tetera_ext::workflows::GRACE;
use tetera_ext::{Answer, Data, ExtensionWorkflow, Extensions, Instrument, Run, Writer};
use tetera_ext_sdk::instrument::{Camera, Focused, Light, Made, Position, Request, Snapped, State};

#[allow(
    dead_code,
    reason = "the example takes what it needs of the tests' library builder"
)]
#[path = "../src/tests/libraries.rs"]
mod libraries;

type Fallible<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// The instrument: where its stage is, and how often it was asked.
#[derive(Default)]
struct Pretend {
    at: Position,
    frames: u64,
    calls: usize,
    /// Cancels the run at this call.
    cancel_at: Option<usize>,
    cancel: std::sync::Arc<AtomicBool>,
}

impl Instrument for Pretend {
    fn ask(&mut self, request: Request) -> Result<Answer> {
        self.calls += 1;
        if self.cancel_at == Some(self.calls) {
            self.cancel.store(true, Ordering::Relaxed);
        }
        match request {
            Request::State => Answer::of(&State {
                position: self.at,
                objective: None,
                lights: vec![Light {
                    channel: "white".into(),
                    ..Light::default()
                }],
                camera: Camera::default(),
                field: [1310.0, 870.0],
            }),
            Request::Move { to } => {
                self.at = to;
                Answer::of(&to)
            }
            Request::Light(light) => Answer::of(&light),
            Request::Camera(camera) => Answer::of(&camera),
            Request::Snap(how) if how.recipe.as_deref() == Some("missing") => Err(
                tetera_core::Error::not_found("there is no recipe `missing`"),
            ),
            Request::Snap(_) => {
                self.frames += 1;
                let mut answer = Answer::of(&Snapped {
                    frame: self.frames,
                    position: self.at,
                    ..Snapped::default()
                })?;
                answer.frame = Some(Data::Raw {
                    width: 64,
                    height: 48,
                    bayer: 0,
                    bits: 12,
                    sites: vec![100; 64 * 48],
                });
                Ok(answer)
            }
            Request::Autofocus => Answer::of(&Focused {
                z: Some(12.0),
                why: None,
            }),
            Request::Finish => Answer::of(&Made {
                id: "pretend".into(),
                frames: 1,
            }),
            Request::Add { .. } => Answer::of(&1),
            Request::Release { .. } | Request::Dataset(_) | Request::Progress { .. } => {
                Answer::of(&())
            }
        }
    }
}

/// Installs the fixture under `root`, and loads it.
fn loaded(root: &std::path::Path, permissions: &str) -> Fallible<Extensions> {
    let manifest = format!(
        r#"id = "org.example.workflow"
name = "Workflow"
publisher = "Example"
version = "0.1.0"
license = "MIT"
description = "A workflow that does as its parameters say."
extension-api = "^1"
kind = "rust"
{permissions}

[provides]
workflows = ["fixture.does"]

[rust]
library = "lib/libext_fixture_workflow.so"
"#
    );
    let mut writer = Writer::new();
    writer.file("manifest.toml", manifest.as_bytes())?.file(
        "lib/libext_fixture_workflow.so",
        &std::fs::read(libraries::library("ext-fixture-workflow"))?,
    )?;
    let package = std::io::Cursor::new(writer.finish()?);
    Extensions::open(root)?.install(package)?;
    let mut extensions = Extensions::open(root)?;
    extensions.load();
    extensions.register_workflows();
    Ok(extensions)
}

/// Runs `workflow` on `pretend`.
fn run(
    workflow: &ExtensionWorkflow,
    params: &serde_json::Value,
    pretend: &mut Pretend,
) -> Result<serde_json::Value> {
    let cancel = pretend.cancel.clone();
    let run = Run {
        instrument: pretend,
        cancelled: &|| cancel.load(Ordering::Relaxed),
        overdue: &|| println!("it still runs"),
        grace: GRACE,
    };
    workflow.run(params, run)
}

fn main() -> Fallible<()> {
    let root = std::env::temp_dir().join(format!("tetera-workflow-{}", std::process::id()));
    let result = show(&root);
    let _ = std::fs::remove_dir_all(&root);
    result
}

fn show(root: &std::path::Path) -> Fallible<()> {
    let extensions = loaded(&root.join("with"), "permissions = [\"instrument\"]")?;
    let workflow = extensions.workflow("fixture.does")?;
    println!(
        "`{}`, from {}: {}",
        workflow.id,
        workflow.extension(),
        workflow.summary
    );

    let refused = |params| workflow.check(&params).map_err(|e| e.message().to_owned());
    let Err(why) = refused(json!({ "does": "tour", "x": -1 })) else {
        return Err("bad parameters were taken".into());
    };
    println!("Bad parameters are refused: {why}");

    let mut pretend = Pretend::default();
    let tour = run(workflow, &json!({ "does": "tour", "x": 250 }), &mut pretend)?;
    println!(
        "A run: the stage at x = {}, {} frames taken, their samples' sums {}, {} calls",
        pretend.at.x, pretend.frames, tour["sums"], pretend.calls
    );
    if pretend.at.x != 250.0 || tour["sums"][0] != json!(64 * 48 * 100) {
        return Err(format!("the run went wrong: {tour}").into());
    }

    let without = loaded(&root.join("without"), "")?;
    let mut pretend = Pretend::default();
    let moves = json!({ "does": "moves" });
    let Err(why) = run(without.workflow("fixture.does")?, &moves, &mut pretend) else {
        return Err("it ran without the permission".into());
    };
    println!(
        "Without the permission: {} ({} calls reached the instrument)",
        why.message(),
        pretend.calls
    );

    let mut pretend = Pretend {
        cancel_at: Some(1000),
        ..Pretend::default()
    };
    match run(workflow, &moves, &mut pretend) {
        Err(e) if e.kind() == ErrorKind::Cancelled => {
            println!("Cancelled at its call {}: {}", pretend.calls, e.message());
            Ok(())
        }
        other => Err(format!("it wasn't cancelled: {other:?}").into()),
    }
}
