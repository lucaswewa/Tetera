//! Artifacts (P2.07a′): what the SDK asks of the host, one dropped unless it is finished, and
//! what the host in memory keeps of them.

use super::gpu::REFUSING;
use crate::abi::{Ctx, HostTable, Kind, Status, Str, Value};
use crate::artifact::*;
use crate::instrument::{Instrument, Stop};
use crate::{Host, Input, Node, NodeDescriptor, Outputs, Step};
use serde_json::json;

/// A host that keeps what it was asked, and answers with the last status it has, or that it is
/// well.
#[derive(Default)]
struct Fake {
    asked: Vec<(serde_json::Value, Option<String>)>,
    answers: Vec<(Status, &'static [u8])>,
}

unsafe extern "C" fn fake_artifact(
    ctx: Ctx,
    request: Str,
    pixels: *const Value,
    reply: *mut Str,
) -> Status {
    // SAFETY: each test lends its `Fake`, and the SDK the rest, for the call.
    let (fake, request, pixels) =
        unsafe { (&mut *ctx.cast::<Fake>(), request.as_str(), pixels.as_ref()) };
    let request = serde_json::from_str(request.unwrap()).unwrap();
    // SAFETY: the SDK lends the samples for the call.
    let given = pixels.map(|v| match unsafe { Input::read(v) }.unwrap() {
        Input::U8(i) => format!("{:?}", i.row(0)),
        Input::U16(i) => format!("{:?}", i.row(0)),
        Input::F32(i) => format!("{:?}", i.row(0)),
        _ => panic!("not an image"),
    });
    fake.asked.push((request, given));
    let (status, text) = fake.answers.pop().unwrap_or((Status::OK, b"a1"));
    // SAFETY: the SDK lends the reply's place, and the text is static.
    unsafe {
        reply.write(Str {
            ptr: text.as_ptr(),
            len: text.len(),
        });
    }
    status
}

static FAKE: HostTable = HostTable {
    artifact: fake_artifact,
    ..REFUSING
};

/// Runs `f` on the artifacts of a host that gives `answers`, the last first: what it was asked.
fn asking(
    answers: &[(Status, &'static [u8])],
    f: impl FnOnce(Artifacts<'_>),
) -> Vec<(serde_json::Value, Option<String>)> {
    let mut fake = Fake {
        answers: answers.to_vec(),
        ..Fake::default()
    };
    // SAFETY: the table is static, and the fake outlives the instrument, on this thread.
    let instrument = unsafe { Instrument::new(&FAKE, (&raw mut fake).cast()) };
    f(instrument.artifacts());
    fake.asked
}

fn report(name: &str) -> NewArtifact {
    NewArtifact::new(
        name,
        Contents::Report {
            markdown: "# Cells".into(),
            shows: vec!["a0".into()],
        },
    )
}

#[test]
fn each_kind_and_each_request_has_one_json() {
    let image = |sample| {
        let contents = Contents::Image {
            width: 2,
            height: 1,
            channels: 1,
            sample,
            pixel_size_um: None,
        };
        NewArtifact::new("mask", contents).summary("What was found.")
    };
    let asked = asking(&[], |artifacts| {
        for (sample, pixels) in [
            (SampleType::U8, Pixels::U8(&[1, 2])),
            (SampleType::U16, Pixels::U16(&[300, 2])),
            (SampleType::F32, Pixels::F32(&[0.5, 2.0])),
        ] {
            let artifact = artifacts.begin(&image(sample)).unwrap();
            assert_eq!(artifact.id(), "a1");
            let id = artifact.part(0, pixels).unwrap().finish().unwrap();
            assert_eq!(id, "a1");
        }
        artifacts.begin(&report("summary")).unwrap();
    });
    let mut want = Vec::new();
    for (sample, pixels) in [
        ("u8", "Some([1, 2])"),
        ("u16", "Some([300, 2])"),
        ("f32", "Some([0.5, 2.0])"),
    ] {
        let artifact = json!({
            "name": "mask", "summary": "What was found.",
            "contents": { "kind": "image", "width": 2, "height": 1, "channels": 1,
                          "sample": sample, "pixel_size_um": null },
        });
        want.push((json!({ "call": "begin", "artifact": artifact }), None));
        want.push((
            json!({ "call": "part", "id": "a1", "part": 0 }),
            Some(pixels),
        ));
        want.push((json!({ "call": "finish", "id": "a1" }), None));
    }
    let artifact = json!({
        "name": "summary", "summary": "",
        "contents": { "kind": "report", "markdown": "# Cells", "shows": ["a0"] },
    });
    want.push((json!({ "call": "begin", "artifact": artifact }), None));
    // Begun, and dropped: the host is told.
    want.push((json!({ "call": "drop", "id": "a1" }), None));
    let asked: Vec<_> = asked
        .iter()
        .map(|(request, given)| {
            let given = given.as_ref().map(|g| format!("Some({g})"));
            (request.clone(), given)
        })
        .collect();
    let want: Vec<_> = want
        .into_iter()
        .map(|(request, given)| (request, given.map(str::to_owned)))
        .collect();
    assert_eq!(asked, want);
}

#[test]
fn parts_are_lent_as_one_row_of_their_type() {
    for (pixels, kind, len) in [
        (Pixels::U8(&[1, 2, 3]), Kind::U8, 3),
        (Pixels::U16(&[1, 2, 3]), Kind::U16, 6),
        (Pixels::F32(&[1.0, 2.0, 3.0]), Kind::F32, 12),
    ] {
        let lent = pixels.lend().unwrap();
        assert_eq!((lent.kind, lent.channels), (kind, 1));
        assert_eq!((lent.width, lent.height, lent.stride), (3, 1, len));
        assert_eq!(lent.len, len);
    }
}

#[test]
fn a_refusal_is_its_words_a_cancel_is_a_cancel_and_one_begun_is_dropped() {
    let refused = asking(&[(Status::FAILED, b"it has no name")], |artifacts| {
        let Err(Stop::Failed(why)) = artifacts.begin(&report("")) else {
            panic!("not refused")
        };
        assert_eq!(why, "it has no name");
    });
    assert_eq!(refused.len(), 1, "one that wasn't begun isn't dropped");
    let odd = asking(&[(Status::OK, b"\xff")], |artifacts| {
        let Err(Stop::Failed(why)) = artifacts.begin(&report("a")) else {
            panic!("not refused")
        };
        assert_eq!(why, "the host's answer isn't UTF-8");
    });
    assert_eq!(odd.len(), 1);
    let cancelled = asking(
        &[(Status::CANCELLED, b"cancelled"), (Status::OK, b"a1")],
        |artifacts| {
            let artifact = artifacts.begin(&report("a")).unwrap();
            assert!(matches!(artifact.finish(), Err(Stop::Cancelled)));
        },
    );
    let calls: Vec<_> = cancelled.iter().map(|(r, _)| r["call"].clone()).collect();
    assert_eq!(calls, ["begin", "finish", "drop"]);
}

#[test]
fn a_column_of_numbers_has_its_unit_and_a_stop_its_words() {
    let column = serde_json::to_value(Column::number("area", "µm²")).unwrap();
    assert_eq!(
        column,
        json!({ "name": "area", "type": "number", "unit": "µm²" })
    );
    let column = serde_json::to_value(Column::new("note", CellType::Text)).unwrap();
    assert_eq!(column, json!({ "name": "note", "type": "text" }));
    assert_eq!(String::from(Stop::Failed("no room".into())), "no room");
    assert!(!String::from(Stop::Cancelled).is_empty());
}

/// A node that makes a report for each name it is given, and fails at `bad`.
struct Reports;

impl Node for Reports {
    type Params = Vec<String>;

    fn descriptor(&self) -> NodeDescriptor {
        NodeDescriptor::new("test.reports", "Makes reports.")
    }

    fn prepare(&self, names: Vec<String>) -> Result<Box<dyn Step>, String> {
        Ok(Box::new(Reporting(names)))
    }
}

struct Reporting(Vec<String>);

impl Step for Reporting {
    fn run(&mut self, host: &Host<'_>, _: &[Input<'_>], _: &mut Outputs<'_>) -> Result<(), String> {
        for name in &self.0 {
            let artifact = host.artifacts().begin(&report(name))?;
            let artifact = artifact.part(0, Pixels::U8(&[1]))?;
            match name.as_str() {
                "dropped" => drop(artifact),
                "bad" => return Err("a bad name".into()),
                _ => drop(artifact.finish()?),
            }
        }
        Ok(())
    }
}

#[test]
fn the_host_in_memory_keeps_those_that_its_runs_finish() {
    let names = |names: &[&str]| names.iter().map(|n| (*n).to_owned()).collect();
    let prepare = |given: &[&str]| crate::prepare_in_memory(&Reports, names(given)).unwrap();
    let mut step = prepare(&["first", "dropped", "second"]);
    step.run(&[]).unwrap();
    assert_eq!(step.artifacts(), [report("first"), report("second")]);
    step.run(&[]).unwrap();
    assert_eq!(step.artifacts().len(), 4);
    // Those of a run that fails aren't kept.
    let mut step = prepare(&["first", "bad"]);
    let why = step.run(&[]).unwrap_err();
    assert!(why.contains("a bad name"), "{why}");
    assert_eq!(step.artifacts(), []);
}

#[test]
fn a_workflows_artifact_may_name_the_dataset_it_is_kept_with() {
    let named = serde_json::to_value(report("r").dataset("d1")).unwrap();
    assert_eq!(named["dataset"], "d1");
    // Unnamed, it says nothing, as a host of 1.0 expects.
    let unnamed = serde_json::to_value(report("r")).unwrap();
    assert!(unnamed.get("dataset").is_none(), "{unnamed}");
    let back: NewArtifact = serde_json::from_value(named).unwrap();
    assert_eq!(back, report("r").dataset("d1"));
}

#[test]
fn a_pyramid_by_regions_is_begun_by_its_size_and_given_a_region_at_a_time() {
    let asked = asking(&[], |artifacts| {
        let pyramid = NewPyramid::new("mosaic", [40_000, 30_000], 3, SampleType::U8)
            .summary("Stitched.")
            .dataset("d1")
            .pixel_size_um(0.65);
        let artifact = artifacts.begin_by_regions(&pyramid).unwrap();
        artifact
            .region([2_048, 0], [2, 1], Pixels::U8(&[1, 2, 3, 4, 5, 6]))
            .unwrap();
        artifact.finish().unwrap();
    });
    let artifact = json!({
        "name": "mosaic", "summary": "Stitched.", "dataset": "d1",
        "contents": { "kind": "pyramid", "size": [40_000, 30_000], "channels": 3,
                      "sample": "u8", "pixel_size_um": 0.65 },
    });
    let region = json!({ "call": "region", "id": "a1", "at": [2_048, 0], "size": [2, 1] });
    assert_eq!(
        asked,
        [
            (json!({ "call": "begin", "artifact": artifact }), None),
            (region, Some("[1, 2, 3, 4, 5, 6]".to_owned())),
            (json!({ "call": "finish", "id": "a1" }), None),
        ]
    );
}
