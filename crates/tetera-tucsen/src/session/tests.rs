use super::*;
use crate::probe::{self, Settings};
use crate::sdk::{capability, property};
use std::sync::atomic::{AtomicI32, AtomicU32, AtomicU64, Ordering};

/// A made-up SDK: two cameras, the first numbered 77, answering each call by a rule; its
/// frames a checkerboard, by the mode and depth set; its wait numbered `timeout` (the third,
/// unless said) times out, and setting capability `0x99` fails.
struct Fake {
    timeout: u32,
    /// Every wait from this one on times out, as when the camera stops sending.
    silent: u32,
    /// Frames of this width and height instead, at 16 bits, lent this many bytes short.
    malformed: Option<(u16, u16, usize)>,
    waits: AtomicU32,
    waited: AtomicI32,
    mode: AtomicI32,
    bits: AtomicI32,
    exposure: AtomicU64,
    /// Where it is plugged in.
    plugged: Mutex<Option<UsbAddress>>,
    restarts: AtomicU32,
}

impl Default for Fake {
    fn default() -> Self {
        Fake {
            timeout: 2,
            silent: u32::MAX,
            malformed: None,
            waits: AtomicU32::new(0),
            waited: AtomicI32::new(i32::MAX),
            mode: AtomicI32::new(2),
            bits: AtomicI32::new(8),
            exposure: AtomicU64::new(0),
            plugged: Mutex::new(Some(UsbAddress { bus: 2, address: 3 })),
            restarts: AtomicU32::new(0),
        }
    }
}

/// Each mode's frames: mode 2's the smallest.
const SIZES: [(u16, u16); 3] = [(192, 128), (96, 64), (64, 48)];

impl Sdk for Fake {
    fn cameras(&self) -> u32 {
        2
    }
    /// Finds one camera fewer each time, and none at the third.
    fn restart(&self) -> Result<u32> {
        match self.restarts.fetch_add(1, Ordering::Relaxed) {
            n @ 0..2 => Ok(1 - n),
            _ => Err(Error::hardware("TUCAM_Api_Init returned 0x80000000")),
        }
    }
    fn device(&self) -> Option<UsbAddress> {
        *self.plugged.lock().unwrap()
    }
    fn open(&self, index: u32) -> Result<Handle> {
        match index {
            0 => Ok(Handle(77)),
            _ => Err(Error::not_found(format!("no camera {index}"))),
        }
    }
    fn close(&self, _: Handle) -> Result<()> {
        Ok(())
    }
    fn info(&self, _: Handle, id: i32) -> Result<(i32, String)> {
        Ok((id * 10, format!("info {id}")))
    }
    fn capability_range(&self, _: Handle, id: i32) -> Result<CapabilityRange> {
        Ok(CapabilityRange {
            id,
            min: 0,
            max: 2,
            default: 0,
            step: 1,
        })
    }
    fn capability(&self, _: Handle, _: i32) -> Result<i32> {
        Ok(2)
    }
    fn set_capability(&self, _: Handle, id: i32, value: i32) -> Result<()> {
        match id {
            capability::RESOLUTION => self.mode.store(value, Ordering::Relaxed),
            capability::BIT_DEPTH => self.bits.store(value, Ordering::Relaxed),
            0x99 => return Err(Error::hardware("NOT_SUPPORT")),
            _ => {}
        }
        Ok(())
    }
    fn capability_text(&self, _: Handle, _: i32, value: i32) -> Result<String> {
        Ok(format!("mode {value}"))
    }
    fn property_range(&self, _: Handle, id: i32, channel: i32) -> Result<PropertyRange> {
        Ok(PropertyRange {
            id,
            channel,
            min: 0.018,
            max: 100.0,
            default: 1.0,
            step: 0.5,
        })
    }
    fn property(&self, _: Handle, _: i32, channel: i32) -> Result<f64> {
        Ok(256.0 + f64::from(channel))
    }
    fn set_property(&self, _: Handle, id: i32, _: i32, value: f64) -> Result<()> {
        if id == property::EXPOSURE_MS {
            self.exposure.store(value.to_bits(), Ordering::Relaxed);
        }
        Ok(())
    }
    fn roi(&self, _: Handle) -> Result<Roi> {
        Ok(Roi {
            enabled: 0,
            x: 0,
            y: 0,
            width: 64,
            height: 48,
        })
    }
    fn set_roi(&self, _: Handle, _: Roi) -> Result<()> {
        Ok(())
    }
    fn start(&self, _: Handle, _: Format) -> Result<()> {
        Ok(())
    }
    fn wait(
        &self,
        _: Handle,
        timeout_ms: i32,
        frame: &mut dyn FnMut(FrameInfo, &[u8]),
    ) -> Result<()> {
        self.waited.fetch_min(timeout_ms, Ordering::Relaxed);
        let n = self.waits.fetch_add(1, Ordering::Relaxed);
        if n == self.timeout || n >= self.silent {
            return Err(Error::timeout("TIMEOUT"));
        }
        let (mut width, mut height) = SIZES[self.mode.load(Ordering::Relaxed) as usize];
        let mut bytes = (self.bits.load(Ordering::Relaxed) / 8) as u8;
        let mut short = 0;
        if let Some((w, h, s)) = self.malformed {
            (width, height, bytes, short) = (w, h, 2, s);
        }
        let info = FrameInfo {
            width,
            height,
            depth: if bytes == 2 { 2 } else { 0 },
            channels: 1,
            element_bytes: bytes,
            index: 0,
            size: u32::from(width) * u32::from(height) * u32::from(bytes),
        };
        let data = pattern(&info, n % 2 == 1);
        frame(info, &data[..data.len() - short]);
        Ok(())
    }
    fn stop(&self, _: Handle) -> Result<()> {
        Ok(())
    }

    fn abort(&self, _: Handle) {}
}

/// What the probe says of `sdk`'s camera, and a run of `frames` frames; the camera closed
/// after.
fn probed(sdk: &dyn Sdk, frames: usize) -> (Vec<String>, probe::Report) {
    let camera = sdk.open(0).unwrap();
    let described = probe::describe(sdk, camera).unwrap();
    let settings = Settings {
        frames: Some(frames),
        ..Settings::default()
    };
    let report = probe::run(sdk, camera, &settings).unwrap();
    sdk.close(camera).unwrap();
    (described, report)
}

fn recorder(inner: Arc<dyn Sdk>) -> Recorder {
    let args = vec!["--frames".to_string(), "5".to_string()];
    Recorder::new(inner, Some("2.0.7.0".into()), "the probe, made up", args)
}

/// A session of the probe, five frames, on the made-up SDK.
fn recorded() -> String {
    let recorder = recorder(Arc::new(Fake::default()));
    probed(&recorder, 5);
    recorder.text()
}

#[test]
fn a_session_replays_the_same_calls_with_the_same_answers() {
    let text = recorded();
    let (described, report) = probed(&Fake::default(), 5);

    let replay = Arc::new(Replay::parse(&text).unwrap());
    assert!(!replay.finished());
    assert_eq!(replay.cameras(), 2, "as the SDK found");
    let shown = format!("{replay:?}");
    assert!(
        shown.contains("the probe, made up") && shown.contains("next: 0"),
        "{shown}"
    );
    assert_eq!(replay.header().kit.as_deref(), Some("2.0.7.0"));
    assert_eq!(replay.header().args, ["--frames", "5"]);
    assert_eq!(replay.frames(), 5);
    // Played back through a recorder: the same calls, with the same answers.
    let again = recorder(replay.clone());
    assert_eq!(again.cameras(), 2);
    let (replayed, replayed_report) = probed(&again, 5);
    assert!(replay.finished(), "every call made");
    compare(&text, &again.text()).unwrap();

    assert_eq!(replayed, described);
    assert_eq!(replayed[1], "Its modes: 0 mode 0; 1 mode 1; 2 mode 2.");
    assert_eq!(
        replayed[2],
        "Its region: 64 × 48 at (0, 0), off; its colours' gains: R 257, G 258, B 259."
    );
    assert_eq!(replayed_report.size, report.size);
    assert_eq!(replayed_report.bytes, report.bytes);
    assert_eq!(
        replayed_report.timeouts, 1,
        "the timeout recorded is replayed"
    );
    assert_eq!(replayed_report.broken, 0);
    let green = replayed_report.lowest_green.unwrap();
    assert!((green - 1.0).abs() < 1e-9, "{green}");
}

#[test]
fn a_session_numbers_its_cameras_and_keeps_no_pixels() {
    let text = recorded();
    assert!(text.contains(r#""answer":{"handle":1}"#), "{text}");
    // The SDK's own number, 77, is kept nowhere a camera is named: not in a call's `camera`,
    // nor in `open`'s answer. (Not "nowhere in the text": a frame's time may hold "77".)
    let mut named = 0;
    for line in text.lines().skip(1) {
        let entry: serde_json::Value = serde_json::from_str(line).unwrap();
        for number in [&entry["camera"], &entry["answer"]["handle"]] {
            if !number.is_null() {
                assert_eq!(number, 1, "the SDK's own number isn't kept: {line}");
                named += 1;
            }
        }
    }
    assert!(named > 10, "{named}");
    let first = text.lines().next().unwrap();
    assert!(
        first.starts_with(r#"{"session":1,"kit":"2.0.7.0","cameras":2,"#),
        "{first}"
    );
    let frame = text
        .lines()
        .find(|l| l.contains(r#""answer":{"frame""#))
        .unwrap();
    assert!(frame.len() < 300, "sizes and a seed, not samples: {frame}");
    assert!(frame.contains(r#""seed":0"#), "{frame}");
}

#[test]
fn a_call_out_of_order_is_refused_naming_both() {
    let replay = Replay::parse(&recorded()).unwrap();
    let camera = replay.open(0).unwrap();
    // The session's next call is the bus's info; the exposure's range isn't it.
    let e = replay
        .property_range(camera, property::EXPOSURE_MS, 0)
        .unwrap_err();
    assert_eq!(e.kind(), ErrorKind::InvalidArgument);
    let m = e.message();
    assert!(
        m.contains(r#"call 2 (line 3) is `{"call":"info","camera":1,"id":1}`"#),
        "{m}"
    );
    assert!(
        m.contains(r#"not `{"call":"property_range","camera":1,"id":1,"channel":0}`"#),
        "{m}"
    );
    // The same call with another value is another call.
    let e = replay.info(camera, crate::sdk::info::VENDOR).unwrap_err();
    assert!(
        e.message()
            .contains(r#"not `{"call":"info","camera":1,"id":2}`"#),
        "{e}"
    );
    // Refused, the call isn't taken: the right one still answers, and the next is the next.
    let bus = replay.info(camera, crate::sdk::info::BUS).unwrap();
    assert_eq!(bus, (10, "info 1".into()));
    let e = replay.open(1).unwrap_err();
    assert!(e.message().contains("call 3 (line 4)"), "{e}");
}

#[test]
fn a_call_past_the_sessions_end_is_refused() {
    let text = recorded();
    let replay = Replay::parse(&text).unwrap();
    probed(&replay, 5);
    assert!(replay.finished());
    let e = replay.open(0).unwrap_err();
    assert_eq!(e.kind(), ErrorKind::InvalidArgument);
    let calls = text.lines().count() - 1;
    let m = e.message();
    assert!(m.contains(&format!("ended after its {calls} calls")), "{m}");
    assert!(m.contains(r#"`{"call":"open","index":0}`"#), "{m}");
}

#[test]
fn an_error_is_replayed_as_its_kind_and_message() {
    let recorder = Recorder::new(Arc::new(Fake::default()), None, "errors", vec![]);
    let camera = recorder.open(0).unwrap();
    assert!(recorder.open(3).is_err());
    assert!(recorder.set_capability(camera, 0x99, 1).is_err());
    let replay = Replay::parse(&recorder.text()).unwrap();
    assert_eq!(replay.open(0).unwrap(), Handle(1));
    let e = replay.open(3).unwrap_err();
    assert_eq!(
        (e.kind(), e.message()),
        (ErrorKind::NotFound, "no camera 3")
    );
    let e = replay.set_capability(Handle(1), 0x99, 1).unwrap_err();
    assert_eq!(
        (e.kind(), e.message()),
        (ErrorKind::Hardware, "NOT_SUPPORT")
    );
}

#[test]
fn a_capture_stopped_early_skips_the_frames_it_recorded_after() {
    let replay = Replay::parse(&recorded()).unwrap();
    let (_, report) = probed(&replay, 2);
    assert_eq!(report.intervals.map(|i| i.frames), Some(2));
    assert!(
        replay.finished(),
        "the rest of the capture was skipped at its stop"
    );
}

#[test]
fn a_wait_after_its_captures_stop_is_refused_at_once_not_held() {
    let recorder = Recorder::new(Arc::new(Fake::default()), None, "stopped", vec![]);
    let camera = recorder.open(0).unwrap();
    recorder.start(camera, Format::Raw).unwrap();
    recorder.wait(camera, 1_000, &mut |_, _| {}).unwrap();
    recorder.stop(camera).unwrap();
    let replay = Replay::parse(&recorder.text()).unwrap();
    let camera = replay.open(0).unwrap();
    replay.start(camera, Format::Raw).unwrap();
    replay.wait(camera, 1_000, &mut |_, _| {}).unwrap();
    replay.stop(camera).unwrap();
    // Held, as a capture's would be, it would wait for an abort no stream will send.
    let e = replay.wait(camera, 1_000, &mut |_, _| {}).unwrap_err();
    assert_eq!(e.kind(), ErrorKind::InvalidArgument);
    assert!(
        e.message().contains("ended after its 4 calls"),
        "{}",
        e.message()
    );
}

#[test]
fn a_frame_comes_no_sooner_than_it_did() {
    let text = [
        r#"{"session":1,"kit":null,"cameras":1,"about":"one frame, late"}"#,
        r#"{"call":"open","index":0,"answer":{"handle":1}}"#,
        r#"{"call":"start","camera":1,"format":"raw","answer":"done"}"#,
        r#"{"call":"wait","camera":1,"timeout_ms":1000,"answer":{"frame":{"info":{"width":4,"height":2,"depth":2,"channels":1,"element_bytes":2,"index":0,"size":16},"seed":1,"at_us":40000}}}"#,
    ]
    .join("\n");
    let replay = Replay::parse(&text).unwrap();
    assert!(replay.header().args.is_empty(), "no options, none kept");
    let camera = replay.open(0).unwrap();
    let started = Instant::now();
    replay.start(camera, Format::Raw).unwrap();
    let mut lent = Vec::new();
    replay
        .wait(camera, 1_000, &mut |info, data| {
            assert_eq!(info.size as usize, data.len());
            lent = data.to_vec();
        })
        .unwrap();
    let took = started.elapsed();
    assert!(took >= Duration::from_millis(40), "{took:?}");
    // 16 bits, little-endian: an odd seed starts bright, at three quarters of full scale.
    assert_eq!(&lent[..4], &[0xFF, 0xBF, 0xFF, 0xBF]);
}

#[test]
fn a_frames_pattern_has_its_size_and_depth_and_swaps_with_its_seed() {
    let info = FrameInfo {
        width: 40,
        height: 20,
        depth: 0,
        channels: 3,
        element_bytes: 1,
        index: 0,
        size: 40 * 20 * 3,
    };
    let even = pattern(&info, false);
    let odd = pattern(&info, true);
    assert_eq!(even.len(), 2_400);
    // Squares of 4 pixels, an eighth of 40, in whole cells; each pixel's channels alike.
    assert_eq!(&even[..3], &[63, 63, 63]);
    assert_eq!(&even[4 * 3..4 * 3 + 3], &[191, 191, 191]);
    assert_eq!(
        even[4 * 40 * 3],
        191,
        "the next row of squares starts bright"
    );
    assert!(even.iter().zip(&odd).all(|(a, b)| a + b == 254), "swapped");
    // Short of its samples, a frame's pattern stops where its bytes do.
    let short = FrameInfo { size: 10, ..info };
    assert_eq!(pattern(&short, false), vec![63; 10]);
    // A raw mosaic's sites are alike: its colours even.
    let raw = FrameInfo {
        channels: 1,
        size: 800,
        ..info
    };
    let data = pattern(&raw, false);
    let sites = crate::measure::sites(&data, 40, 20, 1, crate::measure::Mosaic::Rggb, 1);
    assert_eq!((sites.red, sites.green), (sites.blue, sites.blue));
}

#[test]
fn a_session_that_isnt_one_is_refused_by_its_line() {
    let e = Replay::parse("").unwrap_err();
    assert!(e.message().contains("empty"), "{e}");
    let e = Replay::parse(r#"{"session":2,"kit":null,"cameras":1,"about":""}"#).unwrap_err();
    assert!(
        e.message().contains("format 2; this replay reads format 1"),
        "{e}"
    );
    let text = recorded().replace(r#""call":"stop""#, r#""call":"halt""#);
    let line = text.lines().position(|l| l.contains("halt")).unwrap() + 1;
    let e = Replay::parse(&text).unwrap_err();
    assert!(
        e.message().contains(&format!("line {line} isn't one")),
        "{e}"
    );
    let e = Replay::load(Path::new("/nowhere/session.jsonl")).unwrap_err();
    assert_eq!(e.kind(), ErrorKind::NotFound);
}

#[test]
fn a_session_saved_loads_again() {
    let scratch = crate::testing::Scratch::new();
    let recorder = Recorder::new(Arc::new(Fake::default()), None, "saved", vec![]);
    let camera = recorder.open(0).unwrap();
    recorder.roi(camera).unwrap();
    recorder.set_roi(camera, Roi::default()).unwrap();
    recorder.capability(camera, capability::RESOLUTION).unwrap();
    let path = scratch.0.join("a/b/session.jsonl");
    recorder.save(&path).unwrap();
    let replay = Replay::load(&path).unwrap();
    let camera = replay.open(0).unwrap();
    assert_eq!(camera, Handle(1));
    assert_eq!(replay.roi(camera).unwrap().width, 64);
    replay.set_roi(camera, Roi::default()).unwrap();
    let mode = replay.capability(camera, capability::RESOLUTION).unwrap();
    assert_eq!(mode, 2);
    assert!(replay.finished());
}

#[test]
fn sessions_compare_by_their_calls_and_answers_not_their_times() {
    let text = recorded();
    let later = text.replace(r#""at_us":"#, r#""at_us":1"#);
    assert_ne!(later, text);
    compare(&text, &later).unwrap();
    let other = text.replace(r#""value":20,"#, r#""value":21,"#);
    let line = other
        .lines()
        .position(|l| l.contains(r#""value":21,"#))
        .unwrap()
        + 1;
    let e = compare(&text, &other).unwrap_err();
    assert!(
        e.message().contains(&format!("differ at line {line}: `")),
        "{e}"
    );
    let shorter: String = text.lines().take(5).map(|l| format!("{l}\n")).collect();
    let e = compare(&text, &shorter).unwrap_err();
    assert!(e.message().contains("calls, the other 4"), "{e}");
}

#[test]
fn the_field_runs_on_a_session_as_on_the_sdk() {
    let fake = Arc::new(Fake {
        timeout: u32::MAX,
        ..Fake::default()
    });
    let recorder = Recorder::new(fake.clone(), None, "the field, made up", vec![]);
    let camera = recorder.open(0).unwrap();
    let fields = probe::field(&recorder, camera, 3.0).unwrap();
    recorder.close(camera).unwrap();
    // Each mode's own frames, at 16 bits and the exposure asked for.
    let sizes: Vec<_> = fields.iter().map(|f| (f.mode, f.size)).collect();
    assert_eq!(sizes, [(0, SIZES[0]), (1, SIZES[1]), (2, SIZES[2])]);
    assert_eq!(fake.bits.load(Ordering::Relaxed), 16);
    assert_eq!(f64::from_bits(fake.exposure.load(Ordering::Relaxed)), 3.0);
    let least = fake.waited.load(Ordering::Relaxed);
    assert_eq!(least, 3_000, "each wait long, as a mode's change is slow");
    // Squares of an eighth of the width: edges at eighths across, and at that side down.
    for f in &fields {
        let on = |edges: &Vec<f64>, step: f64| {
            edges.len() >= 5
                && edges
                    .iter()
                    .all(|x| ((x / step).round() * step - x).abs() < 0.01)
        };
        let down = f64::from(f.size.0) / 8.0 / f64::from(f.size.1);
        assert!(f.across.iter().all(|e| on(e, 0.125)), "{f:?}");
        assert!(f.down.iter().all(|e| on(e, down)), "{f:?}");
        assert!(
            f.shift(&fields[0]).is_some_and(|d| d < probe::SAME_FIELD),
            "{f:?}"
        );
    }
    // Played back, frames of three sizes in one session: each its own pattern.
    let replay = Replay::parse(&recorder.text()).unwrap();
    let camera = replay.open(0).unwrap();
    assert_eq!(probe::field(&replay, camera, 3.0).unwrap(), fields);
    replay.close(camera).unwrap();
    assert!(replay.finished());
}

#[test]
fn an_answer_of_the_wrong_kind_is_refused() {
    let text = [
        r#"{"session":1,"kit":null,"cameras":1,"about":"answers mixed up"}"#,
        r#"{"call":"open","index":0,"answer":{"value":3}}"#,
        r#"{"call":"set_capability","camera":1,"id":0,"value":2,"answer":{"value":2}}"#,
    ]
    .join("\n");
    let replay = Replay::parse(&text).unwrap();
    let e = replay.open(0).unwrap_err();
    assert_eq!(e.kind(), ErrorKind::InvalidArgument);
    assert!(
        e.message()
            .contains("answered with Value(3), where a camera was wanted"),
        "{e}"
    );
    let e = replay.set_capability(Handle(1), 0, 2).unwrap_err();
    assert!(e.message().contains("where nothing was wanted"), "{e}");
}

#[test]
fn the_field_refuses_a_frame_short_of_its_size_or_of_odd_sides() {
    for malformed in [(64, 48, 1), (63, 48, 0), (64, 47, 0)] {
        let fake = Fake {
            timeout: u32::MAX,
            malformed: Some(malformed),
            ..Fake::default()
        };
        let e = probe::field(&fake, Handle(77), 1.0).unwrap_err();
        assert_eq!(e.kind(), ErrorKind::Hardware, "{malformed:?}");
        let (w, h, _) = malformed;
        let said = format!("a raw frame of {w} × {h} at 2 bytes came with");
        assert!(e.message().contains(&said), "{e}");
    }
}

#[test]
fn a_run_by_frames_gives_up_when_the_camera_stops_sending() {
    let fake = Fake {
        silent: 4,
        ..Fake::default()
    };
    let settings = Settings {
        frames: Some(10),
        ..Settings::default()
    };
    // Frames 0, 1 and 3 came, 2 timed out alone; from 4 on, nothing.
    let e = probe::run(&fake, Handle(77), &settings).unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Timeout);
    let m = e.message();
    assert!(
        m.contains("no frame came in 5 waits of 1000 ms in a row, after 3 frames"),
        "{m}"
    );
    assert_eq!(
        fake.waits.load(Ordering::Relaxed),
        4 + probe::GIVE_UP as u32
    );
    // By time, the run ends at its time, counting its timeouts.
    let fake = Fake {
        silent: 0,
        ..Fake::default()
    };
    let by_time = Settings {
        duration: Duration::from_millis(20),
        ..Settings::default()
    };
    let report = probe::run(&fake, Handle(77), &by_time).unwrap();
    assert_eq!(report.intervals, None);
    assert!(report.timeouts > probe::GIVE_UP, "{report}");
}

#[test]
fn a_float_replays_to_the_bit() {
    // Mode 2's row at 16 bits on 2026-12-17, which the default parser read a unit off in its last
    // place, so an open replayed had other capabilities than the one recorded (P5.03a″).
    let row = 0.009194444546665181_f64;
    let text = format!(
        "{{\"session\":1,\"kit\":\"2.0.7.0\",\"cameras\":1,\"about\":\"a row\",\"args\":[]}}\n\
         {{\"call\":\"open\",\"index\":0,\"answer\":{{\"handle\":1}}}}\n\
         {{\"call\":\"property_range\",\"camera\":1,\"id\":1,\"channel\":0,\"answer\":\
         {{\"property_range\":{{\"id\":1,\"channel\":0,\"min\":{row},\"max\":9640.92678451538,\
         \"default\":7.631388803943992,\"step\":{row}}}}}}}\n"
    );
    assert!(text.contains("0.009194444546665181"), "{text}");
    let replay = Replay::parse(&text).unwrap();
    let camera = replay.open(0).unwrap();
    let range = replay.property_range(camera, 1, 0).unwrap();
    assert_eq!(
        (range.min.to_bits(), range.step.to_bits()),
        (row.to_bits(), row.to_bits())
    );
    assert!(replay.finished());
}

/// The lines of `text` that are device signals, by their place after the header.
fn signals(text: &str) -> Vec<(usize, String)> {
    text.lines()
        .skip(1)
        .enumerate()
        .filter(|(_, l)| l.contains(r#""signal":"device""#))
        .map(|(n, l)| (n, l.to_string()))
        .collect()
}

#[test]
fn a_device_is_recorded_only_when_it_changes_after_the_calls_before_it() {
    let fake = Arc::new(Fake::default());
    let recorder = Recorder::new(fake.clone(), None, "unplugged", vec![]);
    let at = |address| Some(UsbAddress { bus: 2, address });
    for _ in 0..3 {
        assert_eq!(recorder.device(), at(3));
    }
    let camera = recorder.open(0).unwrap();
    *fake.plugged.lock().unwrap() = None;
    for _ in 0..3 {
        assert_eq!(recorder.device(), None);
    }
    *fake.plugged.lock().unwrap() = at(4);
    assert_eq!(recorder.device(), at(4));
    recorder.close(camera).unwrap();
    assert_eq!(recorder.restart().unwrap(), 1);
    let text = recorder.text();
    let found = signals(&text);
    let places: Vec<usize> = found.iter().map(|(n, _)| *n).collect();
    assert_eq!(places, [0, 2, 3], "{text}");
    assert!(
        found[0].1.contains(r#""device":{"bus":2,"address":3}"#),
        "{text}"
    );
    assert!(found[1].1.contains(r#""device":null"#), "{text}");
    assert!(found[2].1.contains(r#""address":4"#), "{text}");
    let last = text.lines().last().unwrap();
    assert_eq!(last, r#"{"call":"restart","answer":{"cameras":1}}"#);
    // Played back: the same calls, the signals aside.
    let replay = Replay::parse(&text).unwrap();
    let again = Recorder::new(Arc::new(replay), None, "again", vec![]);
    let camera = again.open(0).unwrap();
    again.close(camera).unwrap();
    again.restart().unwrap();
    compare(&text, &again.text()).unwrap();
}

/// A session of a camera unplugged while it streamed, and plugged in again at another
/// address 400 ms after its frame: by hand, so its times are known.
const UNPLUGGED: &str = r#"{"session":1,"kit":null,"cameras":1,"about":"unplugged"}
{"signal":"device","device":{"bus":2,"address":3},"after_ms":0}
{"call":"open","index":0,"answer":{"handle":1}}
{"call":"start","camera":1,"format":"raw","answer":"done"}
{"call":"wait","camera":1,"timeout_ms":1000,"answer":{"frame":{"info":{"width":4,"height":2,"depth":0,"channels":1,"element_bytes":1,"index":0,"size":8},"seed":0,"at_us":0}}}
{"signal":"device","device":null,"after_ms":150}
{"signal":"device","device":{"bus":2,"address":4},"after_ms":400}
{"call":"wait","camera":1,"timeout_ms":1000,"answer":{"error":{"kind":"cancelled","message":"the SDK's TUCAM_Buf_WaitForFrame returned 0x80000207, ABORT"}}}
{"call":"stop","camera":1,"answer":"done"}
{"call":"close","camera":1,"answer":"done"}
{"call":"restart","answer":{"cameras":1}}
{"call":"open","index":0,"answer":{"handle":2}}
"#;

/// When `replay` first answers `device`, polled from `since`.
fn when(replay: &Replay, device: Option<UsbAddress>, since: Instant) -> Duration {
    while replay.device() != device {
        assert!(
            since.elapsed() < Duration::from_secs(10),
            "never {device:?}"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    since.elapsed()
}

#[test]
fn a_device_is_replayed_once_the_calls_before_it_are_answered_and_its_time_has_passed() {
    let replay = Arc::new(Replay::parse(UNPLUGGED).unwrap());
    let at = |address| Some(UsbAddress { bus: 2, address });
    assert_eq!(replay.device(), at(3));
    let camera = replay.open(0).unwrap();
    replay.start(camera, Format::Raw).unwrap();
    assert_eq!(replay.device(), at(3));
    // Not before its calls are answered, though its time has passed.
    let due = Replay::parse(&UNPLUGGED.replace(r#""after_ms":150"#, r#""after_ms":0"#)).unwrap();
    let early = due.open(0).unwrap();
    due.start(early, Format::Raw).unwrap();
    assert_eq!(due.device(), at(3));
    due.wait(early, 1_000, &mut |_, _| {}).unwrap();
    assert_eq!(due.device(), None);
    let before = Instant::now();
    replay.wait(camera, 1_000, &mut |_, _| {}).unwrap();
    // As the camera's, the next wait holds until aborted.
    let held = {
        let replay = replay.clone();
        std::thread::spawn(move || replay.wait(camera, 1_000, &mut |_, _| {}))
    };
    assert!(when(&replay, None, before) >= Duration::from_millis(150));
    assert!(when(&replay, at(4), before) >= Duration::from_millis(400));
    replay.abort(camera);
    let e = held.join().unwrap().unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Cancelled);
    replay.stop(camera).unwrap();
    replay.close(camera).unwrap();
    assert_eq!(replay.cameras(), 1);
    assert_eq!(replay.restart().unwrap(), 1);
    assert_eq!(replay.open(0).unwrap(), Handle(2));
    assert!(replay.finished());
    assert_eq!(replay.device(), at(4));
}

#[test]
fn a_session_without_a_signal_answers_a_device_that_never_changes() {
    let replay = Replay::parse(&recorded()).unwrap();
    assert_eq!(replay.device(), Some(UNCHANGING));
    probed(&replay, 5);
    assert!(replay.finished());
    assert_eq!(replay.device(), Some(UNCHANGING));
}

#[test]
fn a_restart_is_recorded_and_replayed_with_the_cameras_it_found_or_its_error() {
    let recorder = Recorder::new(Arc::new(Fake::default()), None, "restarted", vec![]);
    let found: Vec<_> = (0..3).map(|_| recorder.restart()).collect();
    let replay = Replay::parse(&recorder.text()).unwrap();
    assert_eq!(replay.cameras(), 2, "as the SDK found at first");
    assert_eq!(replay.restart().unwrap(), 1);
    assert_eq!(replay.cameras(), 1);
    assert_eq!(replay.restart().unwrap(), 0);
    assert_eq!(replay.cameras(), 0);
    let e = replay.restart().unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Hardware);
    assert_eq!(e.message(), found[2].as_ref().unwrap_err().message());
    assert_eq!(replay.cameras(), 0, "an error leaves it");
}

#[test]
fn a_signal_that_isnt_one_is_refused_by_its_line() {
    let text = UNPLUGGED.replace(r#""after_ms":150"#, r#""after_ms":"soon""#);
    let e = Replay::parse(&text).unwrap_err();
    assert!(e.message().contains("line 6 isn't one"), "{}", e.message());
}
