//! The messages to and from a worker: what they look like, how they go over the socket, what
//! is refused, frames in shared memory; and the whole of it with Python (`TETERA_PYTHON=1`).

use super::{python, python_or_skip};
use crate::Data;
use crate::worker::{
    Body, Broken, Channel, Failed, Frame, MAX_MESSAGE, MemoryFor, Message, Outputs, PROTOCOL, Pool,
    Sample, Sent, Value,
};
use serde_json::json;
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;
use tetera_ext_sdk::abi::bayer;

/// So that a test that goes wrong fails, and doesn't hang.
const LONG: Duration = Duration::from_secs(60);

/// A channel, and the other end of its socket.
fn pair() -> (Channel, UnixStream) {
    let (ours, theirs) = UnixStream::pair().unwrap();
    let channel = Channel::new(ours);
    channel.set_timeout(Some(LONG)).unwrap();
    theirs.set_read_timeout(Some(LONG)).unwrap();
    (channel, theirs)
}

/// `json` as it goes over the socket.
fn framed(json: &str) -> Vec<u8> {
    let length = u32::try_from(json.len()).unwrap();
    [&length.to_le_bytes()[..], json.as_bytes()].concat()
}

fn image(width: u32, height: u32, channels: u32, sample: Sample) -> Frame {
    Frame::Image {
        width,
        height,
        channels,
        sample,
    }
}

#[test]
fn each_message_is_the_json_it_should_be() {
    let frame = image(4, 2, 3, Sample::U16);
    let cases = [
        (
            Body::Hello {
                protocol: 1,
                sdk: "0.1.0".into(),
                python: "3.12.3".into(),
            },
            json!({ "id": 7, "type": "hello", "protocol": 1, "sdk": "0.1.0", "python": "3.12.3" }),
        ),
        (Body::Ping, json!({ "id": 7, "type": "ping" })),
        (Body::Describe, json!({ "id": 7, "type": "describe" })),
        (
            Body::Run {
                node: "a.b".into(),
                params: json!({ "x": 1 }),
                inputs: vec![
                    Value::Frame {
                        segment: "tetera-1-2".into(),
                        frame: frame.clone(),
                    },
                    Value::Scalar { value: 0.5 },
                ],
            },
            json!({
                "id": 7, "type": "run", "node": "a.b", "params": { "x": 1 },
                "inputs": [
                    { "kind": "frame", "segment": "tetera-1-2", "frame": {
                        "format": "image", "width": 4, "height": 2, "channels": 3, "sample": "u16" } },
                    { "kind": "scalar", "value": 0.5 },
                ],
            }),
        ),
        (
            Body::Output {
                index: 1,
                frame: Frame::Raw {
                    width: 2,
                    height: 2,
                    tile: serde_json::from_value(json!("grbg")).unwrap(),
                    bits: 12,
                },
            },
            json!({ "id": 7, "type": "output", "index": 1, "frame": {
                "format": "raw", "width": 2, "height": 2, "tile": "grbg", "bits": 12 } }),
        ),
        (
            Body::Check {
                node: "a.b".into(),
                params: json!({ "x": 1 }),
            },
            json!({ "id": 7, "type": "check", "node": "a.b", "params": { "x": 1 } }),
        ),
        (
            Body::Work {
                workflow: "a.b".into(),
                params: json!({ "n": 1 }),
            },
            json!({ "id": 7, "type": "work", "workflow": "a.b", "params": { "n": 1 } }),
        ),
        (
            Body::CheckWorkflow {
                workflow: "a.b".into(),
                params: json!({}),
            },
            json!({ "id": 7, "type": "check_workflow", "workflow": "a.b", "params": {} }),
        ),
        (
            Body::Instrument {
                request: json!({ "call": "state" }),
            },
            json!({ "id": 7, "type": "instrument", "request": { "call": "state" } }),
        ),
        (
            Body::Artifact {
                request: json!({ "call": "finish", "id": "a" }),
            },
            json!({ "id": 7, "type": "artifact", "request": { "call": "finish", "id": "a" } }),
        ),
        (
            Body::Memory {
                artifact: "a".into(),
                of: MemoryFor::Part { part: 2 },
            },
            json!({ "id": 7, "type": "memory", "artifact": "a", "part": 2 }),
        ),
        (
            Body::Memory {
                artifact: "a".into(),
                of: MemoryFor::Region {
                    at: [512, 0],
                    size: [256, 128],
                },
            },
            json!({ "id": 7, "type": "memory", "artifact": "a", "at": [512, 0], "size": [256, 128] }),
        ),
        (Body::Cancelled, json!({ "id": 7, "type": "cancelled" })),
        (
            Body::Done { value: json!([1]) },
            json!({ "id": 7, "type": "done", "value": [1] }),
        ),
        (
            Body::Error {
                message: "no".into(),
                trace: "line 1".into(),
            },
            json!({ "id": 7, "type": "error", "message": "no", "trace": "line 1" }),
        ),
    ];
    for (body, json) in cases {
        assert_eq!(json["type"], body.name());
        let message = Message { id: 7, body };
        assert_eq!(serde_json::to_value(&message).unwrap(), json);
        assert_eq!(serde_json::from_value::<Message>(json).unwrap(), message);
    }
    // An answer may leave out what is empty.
    let short = |json| serde_json::from_value::<Message>(json).unwrap().body;
    let null = Body::Done { value: json!(null) };
    assert_eq!(short(json!({ "id": 1, "type": "done" })), null);
    let Body::Error { trace, .. } = short(json!({ "id": 1, "type": "error", "message": "x" }))
    else {
        panic!()
    };
    assert!(trace.is_empty());
}

#[test]
fn numbers_that_json_hasnt_are_sent_as_text() {
    let cases = [
        (f64::NAN, json!("nan")),
        (f64::INFINITY, json!("inf")),
        (f64::NEG_INFINITY, json!("-inf")),
        (-1.25, json!(-1.25)),
    ];
    for (number, sent) in cases {
        let scalar = Value::Scalar { value: number };
        let table = Value::Table {
            values: BTreeMap::from([("n".to_owned(), number)]),
        };
        let json = [
            json!({ "kind": "scalar", "value": sent }),
            json!({ "kind": "table", "values": { "n": sent } }),
        ];
        for (value, json) in [scalar, table].into_iter().zip(json) {
            assert_eq!(serde_json::to_value(&value).unwrap(), json);
            let back = match serde_json::from_value(json).unwrap() {
                Value::Scalar { value } => value,
                Value::Table { values } => values["n"],
                Value::Frame { .. } => panic!(),
            };
            assert!(
                back == number || (back.is_nan() && number.is_nan()),
                "{back}"
            );
        }
    }
    for bad in [json!("NaN"), json!("1"), json!(null), json!(true)] {
        let scalar = json!({ "kind": "scalar", "value": bad });
        assert!(serde_json::from_value::<Value>(scalar).is_err(), "{bad}");
        let table = json!({ "kind": "table", "values": { "n": bad } });
        assert!(serde_json::from_value::<Value>(table).is_err(), "{bad}");
    }
}

#[test]
fn a_frame_says_how_many_bytes_it_takes_or_why_it_is_none() {
    assert_eq!(image(4, 2, 3, Sample::U8).bytes(), Ok(24));
    assert_eq!(image(4, 2, 3, Sample::U16).bytes(), Ok(48));
    assert_eq!(image(4, 2, 1, Sample::F32).bytes(), Ok(32));
    let raw = |bits| Frame::Raw {
        width: 4,
        height: 2,
        tile: serde_json::from_value(json!("rggb")).unwrap(),
        bits,
    };
    assert_eq!(raw(16).bytes(), Ok(16));
    assert!(raw(0).bytes().unwrap_err().contains("0 significant bits"));
    assert!(image(0, 2, 1, Sample::U8).bytes().is_err());
    assert!(image(4, 2, 2, Sample::U8).bytes().is_err());
    assert!(image(u32::MAX, u32::MAX, 4, Sample::F32).bytes().is_err());
}

#[test]
fn a_message_goes_as_its_length_and_its_json() {
    let (mut channel, mut theirs) = pair();
    channel
        .send(&Message {
            id: 3,
            body: Body::Ping,
        })
        .unwrap();
    let expected = framed(r#"{"id":3,"type":"ping"}"#);
    let mut got = vec![0; expected.len()];
    theirs.read_exact(&mut got).unwrap();
    assert_eq!(got, expected);
    // It is read whole, however it comes, and no further.
    for byte in framed(r#"{"id":4,"type":"ping"}"#) {
        theirs.write_all(&[byte]).unwrap();
    }
    theirs
        .write_all(&framed(r#"{"id":5,"type":"describe"}"#))
        .unwrap();
    assert_eq!(channel.receive().unwrap().id, 4);
    assert_eq!(channel.receive().unwrap().body, Body::Describe);
    drop(theirs);
    assert!(matches!(channel.receive(), Err(Broken::Closed)));
}

#[test]
fn the_longest_message_goes_and_one_longer_is_refused_on_both_sides() {
    let (mut channel, theirs) = pair();
    let reader = std::thread::spawn(move || Channel::new(theirs).receive().unwrap());
    let with = |n: usize| Message {
        id: 1,
        body: Body::Error {
            message: "x".repeat(n),
            trace: String::new(),
        },
    };
    let empty = serde_json::to_vec(&with(0)).unwrap().len();
    let longest = MAX_MESSAGE as usize - empty;
    channel.send(&with(longest)).unwrap();
    assert_eq!(reader.join().unwrap(), with(longest));

    let (mut channel, mut theirs) = pair();
    let error = channel.send(&with(longest + 1)).unwrap_err().to_string();
    assert!(error.contains("is longer than 16777216"), "{error}");
    // Told of one, it doesn't wait for it, nor make room for it.
    theirs.write_all(&(MAX_MESSAGE + 1).to_le_bytes()).unwrap();
    let error = channel.receive().unwrap_err();
    assert_eq!(
        error.to_string(),
        "it broke the protocol: a message of 16777217 bytes is longer than 16777216"
    );
}

#[test]
fn what_isnt_a_message_breaks_the_protocol() {
    let received = |bytes: &[u8]| {
        let (mut channel, mut theirs) = pair();
        theirs.write_all(bytes).unwrap();
        drop(theirs);
        channel.receive().unwrap_err().to_string()
    };
    let whole = framed(r#"{"id":1,"type":"ping"}"#);
    for cut in [1, 3, 4, whole.len() - 1] {
        assert_eq!(
            received(&whole[..cut]),
            "it broke the protocol: a message cut short",
            "at {cut}"
        );
    }
    assert_eq!(received(&[]), "it closed the channel");
    for json in [
        "",
        "{",
        "[]",
        r#"{"id":1}"#,
        r#"{"type":"ping"}"#,
        r#"{"id":-1,"type":"ping"}"#,
        r#"{"id":1,"type":"dance"}"#,
        r#"{"id":1,"type":"output","index":0,"frame":{"format":"jpeg"}}"#,
        "{\"id\":1,\"type\":\"\u{0}",
    ] {
        let why = received(&framed(json));
        assert!(
            why.starts_with("it broke the protocol: what it sent isn't a message"),
            "{json}: {why}"
        );
    }
    let why = received(&[4, 0, 0, 0, 0xff, 0xfe, 0xff, 0xfe]);
    assert!(why.contains("isn't a message"), "not UTF-8: {why}");
}

#[test]
fn a_side_that_says_nothing_takes_too_long() {
    let (mut channel, _theirs) = pair();
    channel
        .set_timeout(Some(Duration::from_millis(20)))
        .unwrap();
    assert_eq!(
        channel.receive().unwrap_err().to_string(),
        "it took too long"
    );
}

#[test]
fn a_side_that_says_nothing_is_pinged_and_may_take_its_time() {
    let (mut channel, theirs) = pair();
    let mut other = Channel::new(theirs);
    channel.set_pings(Duration::from_millis(10), LONG).unwrap();
    let side = std::thread::spawn(move || {
        let Message { id, body } = other.receive().unwrap();
        assert_eq!(body, Body::Describe);
        for n in 1..=3 {
            let ping = other.receive().unwrap();
            assert_eq!((ping.id, ping.body), (id + n, Body::Ping));
            // A question of its own, under the ping's number, with the ping not answered yet.
            other
                .send(&Message {
                    id: ping.id,
                    body: Body::Ping,
                })
                .unwrap();
            let answer = other.receive().unwrap();
            assert_eq!(answer.id, ping.id);
            other.answer(ping.id, Ok(json!(null))).unwrap();
        }
        other.answer(id, Ok(json!("at last"))).unwrap();
        other
    });
    let mut asked = 0;
    let answer = channel.ask(Body::Describe, |_| {
        asked += 1;
        Ok(json!(null))
    });
    assert_eq!((answer.unwrap(), asked), (json!("at last"), 3));
    drop(side.join().unwrap());
    // One that closed is seen at once.
    let answer = channel.ask(Body::Describe, |_| Ok(json!(null)));
    assert!(
        matches!(answer, Err(Failed::Broken(Broken::Closed))),
        "{answer:?}"
    );
}

#[test]
fn a_side_that_answers_no_ping_breaks_the_channel() {
    let (mut channel, mut theirs) = pair();
    let limit = Duration::from_millis(50);
    channel.set_pings(Duration::ZERO, limit).unwrap();
    let why = |channel: &mut Channel| {
        let answer = channel.ask(Body::Describe, |_| Ok(json!(null)));
        answer.unwrap_err().to_string()
    };
    assert_eq!(why(&mut channel), "it didn't answer a ping within 0.05 s");
    // Nor one that stops in the middle of a message.
    theirs.write_all(&[9, 0, 0, 0, b'{']).unwrap();
    assert_eq!(why(&mut channel), "it took too long");
}

/// Asks a ping, the other side sending `sends`; its questions, and the answer.
fn asked(sends: &[&str]) -> (Vec<Body>, Result<serde_json::Value, Failed>, Vec<Message>) {
    let (mut channel, mut theirs) = pair();
    for json in sends {
        theirs.write_all(&framed(json)).unwrap();
    }
    let mut questions = Vec::new();
    let answer = channel.ask(Body::Ping, |q| {
        questions.push(q.clone());
        match q {
            Body::Describe => Ok(json!("yes")),
            other => Err(format!("no `{}`", other.name()).into()),
        }
    });
    drop(channel);
    let mut said = Vec::new();
    let mut other = Channel::new(theirs);
    while let Ok(message) = other.receive() {
        said.push(message);
    }
    (questions, answer, said)
}

#[test]
fn a_question_is_answered_with_its_id_after_the_other_sides_own() {
    let (questions, answer, said) = asked(&[
        r#"{"id":1,"type":"describe"}"#,
        r#"{"id":9,"type":"ping"}"#,
        r#"{"id":1,"type":"done","value":5}"#,
    ]);
    assert_eq!(answer.unwrap(), json!(5));
    assert_eq!(questions, [Body::Describe, Body::Ping]);
    let answers = [
        (1, Body::Ping),
        (
            1,
            Body::Done {
                value: json!("yes"),
            },
        ),
        (
            9,
            Body::Error {
                message: "no `ping`".into(),
                trace: String::new(),
            },
        ),
    ];
    assert_eq!(said, answers.map(|(id, body)| Message { id, body }));

    let (_, answer, _) = asked(&[r#"{"id":1,"type":"error","message":"broke","trace":"at 2"}"#]);
    let Err(failed) = answer else { panic!() };
    assert_eq!(failed.to_string(), "broke");
    let Failed::Answer { trace, .. } = failed else {
        panic!("{failed:?}")
    };
    assert_eq!(trace, "at 2");
    let broken = Failed::Broken(Broken::Closed);
    assert_eq!(broken.to_string(), "it closed the channel");
}

#[test]
fn each_question_has_its_own_id() {
    let (mut channel, mut theirs) = pair();
    for id in 1..=3 {
        theirs
            .write_all(&framed(&format!(
                r#"{{"id":{id},"type":"done","value":{id}}}"#
            )))
            .unwrap();
        let answer = channel.ask(Body::Ping, |_| Err("none".into())).unwrap();
        assert_eq!(answer, json!(id));
    }
}

#[test]
fn an_answer_to_another_question_breaks_the_protocol() {
    for wrong in [
        r#"{"id":2,"type":"done"}"#,
        r#"{"id":0,"type":"error","message":"x"}"#,
        r#"{"id":2,"type":"cancelled"}"#,
    ] {
        let (_, answer, _) = asked(&[wrong]);
        let Err(Failed::Broken(why)) = answer else {
            panic!("{answer:?}")
        };
        assert!(why.to_string().contains("when 1 was asked"), "{why}");
    }
    let (mut channel, theirs) = pair();
    drop(theirs);
    let answer = channel.ask(Body::Ping, |_| Err("none".into()));
    assert!(
        matches!(answer, Err(Failed::Broken(Broken::Closed))),
        "{answer:?}"
    );
}

#[test]
fn a_worker_is_welcomed_if_it_speaks_this_protocol() {
    let greet = |json: &str| {
        let (mut channel, mut theirs) = pair();
        theirs.write_all(&framed(json)).unwrap();
        let hello = channel.welcome().map_err(|e| e.to_string());
        (hello, Channel::new(theirs).receive_if_any(channel))
    };
    let (hello, said) =
        greet(r#"{"id":1,"type":"hello","protocol":1,"sdk":"0.1.0","python":"3.12.3"}"#);
    let hello = hello.unwrap();
    assert_eq!(
        (hello.sdk.as_str(), hello.python.as_str()),
        ("0.1.0", "3.12.3")
    );
    assert_eq!(said.unwrap().body, Body::Done { value: json!(null) });
    assert_eq!(PROTOCOL, 1);
    let (hello, said) =
        greet(r#"{"id":4,"type":"hello","protocol":2,"sdk":"9","python":"3.12.3"}"#);
    let why = "it speaks version 2, and this Tetera 1";
    assert_eq!(hello.unwrap_err(), format!("it broke the protocol: {why}"));
    let said = said.unwrap();
    assert!(matches!(said.body, Body::Error { message, .. } if message == why));
    assert_eq!(said.id, 4);
    let (hello, said) = greet(r#"{"id":1,"type":"ping"}"#);
    assert_eq!(
        hello.unwrap_err(),
        "it broke the protocol: its first message is `ping`, not `hello`"
    );
    assert!(said.is_none());
}

impl Channel {
    /// What `other`, dropped, sent to this one last.
    fn receive_if_any(mut self, other: Channel) -> Option<Message> {
        drop(other);
        self.receive().ok()
    }
}

#[test]
fn a_program_gets_the_other_end_as_its_descriptor_3() {
    // It sends back whatever comes on descriptor 3, and says something on its standard output.
    let mut command = Command::new("sh");
    command
        .args(["-c", "echo stray; exec cat <&3 >&3"])
        .stdout(Stdio::piped());
    let (mut child, mut channel) = Channel::spawn(command).unwrap();
    channel.set_timeout(Some(LONG)).unwrap();
    let message = Message {
        id: 5,
        body: Body::Describe,
    };
    channel.send(&message).unwrap();
    assert_eq!(channel.receive().unwrap(), message);
    // Closed here, the program's input ends, and so does the program.
    drop(channel);
    let mut said = String::new();
    child
        .stdout
        .take()
        .unwrap()
        .read_to_string(&mut said)
        .unwrap();
    assert_eq!(said, "stray\n");
    assert!(child.wait().unwrap().success());
    // Ended there, the channel closes here: no copy of that end is left in this process.
    let (mut child, mut channel) = Channel::spawn(Command::new("true")).unwrap();
    channel.set_timeout(Some(LONG)).unwrap();
    child.wait().unwrap();
    assert!(matches!(channel.receive(), Err(Broken::Closed)));
    assert!(Channel::spawn(Command::new("/no/such/program")).is_err());
}

/// One of each kind.
fn all() -> Vec<Data> {
    vec![
        Data::Raw {
            width: 4,
            height: 2,
            bayer: bayer::GBRG,
            bits: 12,
            sites: (0..8).map(|i| i * 500).collect(),
        },
        Data::U8 {
            width: 2,
            height: 2,
            channels: 3,
            samples: (0..12).map(|i| i * 20).collect(),
        },
        Data::U16 {
            width: 3,
            height: 1,
            channels: 1,
            samples: vec![0, 1, u16::MAX],
        },
        Data::F32 {
            width: 1,
            height: 2,
            channels: 4,
            samples: (0..8).map(|i| i as f32 / 3.0 - 1.0).collect(),
        },
        Data::Scalar(-2.5),
        Data::Table(BTreeMap::from([("a".into(), 1.0), ("b".into(), -0.5)])),
    ]
}

#[test]
fn each_kind_of_value_goes_into_a_message_and_out_of_one() {
    for data in all() {
        let sent = Sent::new(&data, &mut Pool::default()).unwrap();
        let value = sent.value.clone();
        // Taken as if a worker had asked for that memory, and written the same into it.
        let mut outputs = Outputs::default();
        if let Value::Frame { segment, frame } = &value {
            let input = sent.segment.as_ref().unwrap();
            assert_eq!(
                (segment.as_str(), Ok(input.bytes())),
                (input.name(), frame.bytes())
            );
            let made = outputs
                .make(0, frame.clone(), &mut Pool::default())
                .unwrap();
            let from = Path::new("/dev/shm").join(segment);
            let to = Path::new("/dev/shm").join(&made);
            std::fs::write(to, std::fs::read(from).unwrap()).unwrap();
            let value = Value::Frame {
                segment: made,
                frame: frame.clone(),
            };
            assert_eq!(outputs.take(vec![value]).unwrap(), [data]);
        } else {
            assert!(sent.segment.is_none());
            assert_eq!(outputs.take(vec![value]).unwrap(), [data]);
        }
    }
    for (number, name) in [(0, "rggb"), (1, "bggr"), (2, "grbg"), (3, "gbrg")] {
        let raw = Data::Raw {
            width: 2,
            height: 2,
            bayer: number,
            bits: 16,
            sites: vec![0; 4],
        };
        let json =
            serde_json::to_value(Sent::new(&raw, &mut Pool::default()).unwrap().value).unwrap();
        assert_eq!(json["frame"]["tile"], name);
    }
    let short = Data::U8 {
        width: 2,
        height: 2,
        channels: 1,
        samples: vec![0; 3],
    };
    assert!(
        Sent::new(&short, &mut Pool::default())
            .unwrap_err()
            .contains("3 samples")
    );
}

#[test]
fn an_inputs_memory_goes_with_it_and_an_outputs_with_the_run() {
    let exists = |name: &str| Path::new("/dev/shm").join(name).exists();
    let sent = Sent::new(&all()[1], &mut Pool::default()).unwrap();
    let name = sent.segment.as_ref().unwrap().name().to_owned();
    assert!(exists(&name));
    drop(sent);
    assert!(!exists(&name));
    let mut outputs = Outputs::default();
    let names = [0, 2].map(|i| {
        outputs
            .make(i, image(1, 1, 1, Sample::U8), &mut Pool::default())
            .unwrap()
    });
    assert!(names.iter().all(|n| exists(n)));
    assert!(outputs.take(Vec::new()).is_err());
    drop(outputs);
    assert!(!names.iter().any(|n| exists(n)));
}

#[test]
fn memory_is_used_again_and_grown_when_a_frame_needs_more() {
    let mut pool = Pool::default();
    let one = pool.take(100).unwrap();
    let name = one.name().to_owned();
    pool.give(one);
    // As large, or smaller: the same.
    for bytes in [100, 1, 60] {
        let again = pool.take(bytes).unwrap();
        assert_eq!(again.name(), name);
        pool.give(again);
    }
    assert_eq!(pool.made(), 1);
    // Larger: a new one, and the smaller one goes.
    let larger = pool.take(101).unwrap();
    assert!((larger.name() != name, larger.bytes()) == (true, 101));
    assert!(!Path::new("/dev/shm").join(&name).exists());
    pool.give(larger);
    // Two at once; then the smallest that will do.
    let (a, b) = (pool.take(101).unwrap(), pool.take(500).unwrap());
    let small = a.name().to_owned();
    pool.give(b);
    pool.give(a);
    assert_eq!(pool.made(), 3);
    assert_eq!(pool.take(50).unwrap().name(), small);
    assert!(pool.take(0).is_ok(), "the one left");
    assert!(pool.take(0).unwrap_err().contains("no bytes"));
    // No more than eight are kept.
    let many: Vec<_> = (0..10).map(|_| pool.take(1).unwrap()).collect();
    let names: Vec<_> = many.iter().map(|s| s.name().to_owned()).collect();
    many.into_iter().for_each(|s| pool.give(s));
    let kept = |n: &&String| Path::new("/dev/shm").join(n).exists();
    assert_eq!(names.iter().filter(kept).count(), 8);
}

#[test]
fn memory_is_made_once_for_each_output_and_only_for_a_frame() {
    let mut outputs = Outputs::default();
    let one = image(2, 2, 1, Sample::U8);
    outputs.make(1, one.clone(), &mut Pool::default()).unwrap();
    assert_eq!(
        outputs
            .make(1, one.clone(), &mut Pool::default())
            .unwrap_err(),
        "output 1 has its memory already"
    );
    assert_eq!(
        outputs
            .make(64, one.clone(), &mut Pool::default())
            .unwrap_err(),
        "a run makes at most 64 outputs"
    );
    outputs.make(63, one, &mut Pool::default()).unwrap();
    assert_eq!(
        outputs
            .make(2, image(2, 2, 2, Sample::U8), &mut Pool::default())
            .unwrap_err(),
        "output 2: it has 2 channels"
    );
}

#[test]
fn outputs_that_arent_what_was_asked_for_are_refused() {
    let one = image(2, 2, 1, Sample::U8);
    let frame = |segment: &str, frame: &Frame| Value::Frame {
        segment: segment.into(),
        frame: frame.clone(),
    };
    // Output 0's memory is made; `gives` is the answer, from its name.
    let refused = |gives: &dyn Fn(&str) -> Vec<Value>| {
        let mut outputs = Outputs::default();
        let name = outputs.make(0, one.clone(), &mut Pool::default()).unwrap();
        outputs.take(gives(&name)).unwrap_err()
    };
    assert_eq!(
        refused(&|_| vec![]),
        "it asked for output 0's memory, and gave 0 outputs"
    );
    assert_eq!(
        refused(&|_| vec![Value::Scalar { value: 1.0 }]),
        "output 0: it asked for a frame's memory, and gave none"
    );
    let other = "output 0: it isn't the frame its memory was made for";
    assert_eq!(refused(&|_| vec![frame("tetera-1-1", &one)]), other);
    let taller = image(2, 3, 1, Sample::U8);
    assert_eq!(refused(&|name| vec![frame(name, &taller)]), other);
    assert_eq!(
        refused(&|name| vec![frame(name, &one), frame(name, &one)]),
        "output 1: a frame in memory it never asked for"
    );
    let most = vec![Value::Scalar { value: 0.0 }; 64];
    assert_eq!(Outputs::default().take(most).unwrap().len(), 64);
    let many = vec![Value::Scalar { value: 0.0 }; 65];
    assert_eq!(
        Outputs::default().take(many).unwrap_err(),
        "a run makes at most 64 outputs"
    );
}

/// A worker whose nodes copy their inputs, or go wrong as their names say.
const WORKER: &str = r#"
import os, sys
import numpy as np
from tetera_ext import protocol, values
channel = protocol.Channel.to_host()
print("a stray print")
channel.hello()

def run(message):
    inputs = [values.read(v) for v in message["inputs"]]
    node = message["node"]
    if node == "copy":
        made = inputs
    elif node == "fail":
        raise ValueError("no good")
    elif node == "write_input":
        inputs[0][0, 0] = 1
    elif node == "exit":
        os._exit(3)
    elif node == "ask_ping":
        channel.ask("ping")
    elif node == "too_big":
        channel.ask("output", index=0, frame={"format": "image", "width": 2**31, "height": 2**31, "channels": 4, "sample": "f32"})
    elif node == "other_memory":
        return {"outputs": [message["inputs"][0]]}
    elif node == "nothing":
        return None
    elif node == "garbage":
        os.write(3, b"\xff\xff\xff\xff")
        os._exit(0)
    elif node == "params":
        made = [message["params"]["n"]]
    return {"outputs": [values.write(channel, i, m) for i, m in enumerate(made)]}

channel.serve({"describe": lambda _: {"nodes": ["copy"]}, "run": run})
"#;

/// A worker, welcomed.
fn worker() -> (Child, Channel) {
    let mut command = python::python(["-c", WORKER]);
    command.stdout(Stdio::null());
    let (child, mut channel) = Channel::spawn(command).unwrap();
    channel.set_timeout(Some(LONG)).unwrap();
    let hello = channel.welcome().unwrap();
    assert_eq!(hello.sdk, "0.1.0");
    assert!(hello.python.starts_with("3.12"), "{}", hello.python);
    (child, channel)
}

#[test]
fn each_kind_of_value_goes_to_python_and_back() {
    python_or_skip!();
    let (mut child, mut channel) = worker();
    let none = |_| Err("none".into());
    assert_eq!(channel.ask(Body::Ping, none).unwrap(), json!(null));
    let described = channel.ask(Body::Describe, none).unwrap();
    assert_eq!(described, json!({ "nodes": ["copy"] }));
    for _ in 0..2 {
        assert_eq!(channel.run("copy", json!({}), &all()).unwrap(), all());
    }
    let odd = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY].map(Data::Scalar);
    let back = channel.run("copy", json!({}), &odd).unwrap();
    assert_eq!(format!("{back:?}"), format!("{odd:?}"));
    let made = channel.run("params", json!({ "n": 4.5 }), &[]).unwrap();
    assert_eq!(made, [Data::Scalar(4.5)]);
    drop(channel);
    assert!(
        child.wait().unwrap().success(),
        "it ends when the channel closes"
    );
}

#[test]
fn its_memory_is_used_again_from_run_to_run_whatever_they_hold() {
    python_or_skip!();
    let (mut child, mut channel) = worker();
    assert_eq!((channel.segments_made(), channel.cost()), (0, None));
    let image = |n: u8, size: u32| Data::U8 {
        width: size,
        height: 1,
        channels: 1,
        samples: vec![n; size as usize],
    };
    for n in 0..20 {
        // Each frame is its own, though its memory was another's.
        let frame = [image(n, 4000)];
        assert_eq!(channel.run("copy", json!({}), &frame).unwrap(), frame);
        let smaller = [image(100 + n, 10)];
        assert_eq!(channel.run("copy", json!({}), &smaller).unwrap(), smaller);
    }
    assert_eq!(channel.segments_made(), 2, "one in, and one out");
    let larger = [image(7, 9000)];
    assert_eq!(channel.run("copy", json!({}), &larger).unwrap(), larger);
    assert_eq!(channel.segments_made(), 4, "grown");
    // A run that fails gives its memory back too.
    for _ in 0..5 {
        channel.run("fail", json!({}), &larger).unwrap_err();
    }
    assert_eq!(channel.run("copy", json!({}), &larger).unwrap(), larger);
    assert_eq!(channel.segments_made(), 4);
    drop(channel);
    child.wait().unwrap();
}

#[test]
fn a_frame_of_20_megapixels_goes_to_python_and_back_unchanged() {
    python_or_skip!();
    let (mut child, mut channel) = worker();
    let (width, height) = (5_472, 3_648);
    let frame = Data::Raw {
        width,
        height,
        bayer: bayer::RGGB,
        bits: 12,
        sites: (0..width * height).map(|i| (i % 4_093) as u16).collect(),
    };
    let back = channel
        .run("copy", json!({}), std::slice::from_ref(&frame))
        .unwrap();
    assert!(back == [frame], "unchanged");
    drop(channel);
    child.wait().unwrap();
}

#[test]
fn a_step_that_goes_wrong_in_python_is_its_error_and_the_next_runs() {
    python_or_skip!();
    let (mut child, mut channel) = worker();
    let input = [all().swap_remove(2)];
    let mut fails = |node: &str| match channel.run(node, json!({}), &input) {
        Err(Failed::Answer { message, trace }) => (message, trace),
        other => panic!("{node}: {other:?}"),
    };
    let (message, trace) = fails("fail");
    assert_eq!(message, "ValueError: no good");
    assert!(
        trace.contains("in run") && trace.contains("no good"),
        "{trace}"
    );
    for (node, why) in [
        ("write_input", "read-only"),
        ("ask_ping", "a run can't ask `ping`"),
        ("too_big", "output 0: 2147483648"),
        (
            "other_memory",
            "output 0: a frame in memory it never asked for",
        ),
        ("nothing", "its outputs can't be read"),
    ] {
        let (message, _) = fails(node);
        assert!(message.contains(why), "{node}: {message}");
    }
    let empty = [Data::U8 {
        width: 0,
        height: 1,
        channels: 1,
        samples: vec![],
    }];
    let Err(Failed::Answer { message, .. }) = channel.run("copy", json!({}), &empty) else {
        panic!()
    };
    assert_eq!(message, "input 0: it is 0 × 1");
    assert_eq!(channel.run("copy", json!({}), &input).unwrap(), input);
    drop(channel);
    child.wait().unwrap();
}

#[test]
fn a_worker_that_ends_or_talks_nonsense_breaks_the_channel() {
    python_or_skip!();
    for (node, why) in [
        ("exit", "it closed the channel"),
        (
            "garbage",
            "it broke the protocol: a message of 4294967295 bytes",
        ),
    ] {
        let (mut child, mut channel) = worker();
        let Err(Failed::Broken(broken)) = channel.run(node, json!({}), &[]) else {
            panic!("{node}")
        };
        assert!(broken.to_string().starts_with(why), "{node}: {broken}");
        drop(channel);
        child.wait().unwrap();
    }
}
