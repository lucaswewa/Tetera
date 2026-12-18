//! Sessions (P5.03a, Q102, ADR-0046): an [`Sdk`]'s calls and answers, recorded on the camera
//! and played back without it, so the driver is tested where the camera isn't.
//!
//! - **A session is text,** JSON lines: a header, then a line for each call with its answer,
//!   in the order they were made.
//! - **Frames are kept as their sizes and a seed, never their pixels:** no Tucsen image enters
//!   the repository (ADR-0002). Played back, a frame is a checkerboard of its size and depth,
//!   its squares swapping with the seed's parity, lent when the camera lent its own: each wait
//!   is answered no sooner than it was, from the capture's start.
//! - **A replay answers only the session's calls, in its order;** any other is refused,
//!   naming the call it expected and the one it got. A capture stopped before its recorded
//!   frames run out skips the rest, as the camera would make them for no one.
//! - **Calls are recorded in the order they finish,** so a session of one thread's calls
//!   replays as it was made.
//! - **An abort is a signal, not a call** (P5.03b): recorded nowhere, it ends a replay's wait
//!   in progress as it ended the camera's. A wait the recording aborted, or one it never made,
//!   as its capture was stopped first, holds until an abort; a frame's wait ends early at one.
//! - **Where the camera is plugged in is a signal too** (P5.03c): polled, it is recorded only
//!   when it changes, as a line of its own after the calls it came after, with its time since
//!   the last of them; a replay answers it as the recording saw it, once those calls are
//!   answered and that time has passed. A session without one answers a device that never
//!   changes. A restart of the SDK is a call.

use crate::sdk::{CapabilityRange, Format, FrameInfo, Handle, PropertyRange, Roi, Sdk, UsbAddress};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use tetera_core::{Error, ErrorKind, Result};

/// The format of a session's text; a session of another is refused.
pub const FORMAT: u32 = 1;

/// A session's first line: what it was recorded from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Header {
    /// Its text's format, [`FORMAT`].
    pub session: u32,
    /// The kit's version it was recorded with, if known.
    pub kit: Option<String>,
    /// How many cameras the SDK found.
    pub cameras: u32,
    /// What was recorded, for people.
    pub about: String,
    /// The options of the program that recorded it, so it can run again as it did.
    #[serde(default)]
    pub args: Vec<String>,
}

/// A call to an [`Sdk`], with its arguments.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "call", rename_all = "snake_case")]
#[allow(missing_docs)]
pub enum Call {
    Open {
        index: u32,
    },
    Close {
        camera: Handle,
    },
    Info {
        camera: Handle,
        id: i32,
    },
    CapabilityRange {
        camera: Handle,
        id: i32,
    },
    Capability {
        camera: Handle,
        id: i32,
    },
    SetCapability {
        camera: Handle,
        id: i32,
        value: i32,
    },
    CapabilityText {
        camera: Handle,
        id: i32,
        value: i32,
    },
    PropertyRange {
        camera: Handle,
        id: i32,
        channel: i32,
    },
    Property {
        camera: Handle,
        id: i32,
        channel: i32,
    },
    SetProperty {
        camera: Handle,
        id: i32,
        channel: i32,
        value: f64,
    },
    Roi {
        camera: Handle,
    },
    SetRoi {
        camera: Handle,
        roi: Roi,
    },
    Start {
        camera: Handle,
        format: Format,
    },
    Wait {
        camera: Handle,
        timeout_ms: i32,
    },
    Stop {
        camera: Handle,
    },
    Restart,
}

impl Call {
    /// The call as a session's line has it.
    fn text(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| format!("{self:?}"))
    }
}

/// What a call answered.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    /// It succeeded, with nothing to say.
    Done,
    /// A camera opened.
    Handle(Handle),
    /// An `info` id's number and text.
    Info {
        /// Its number.
        value: i32,
        /// Its text.
        text: String,
    },
    /// A capability's range.
    CapabilityRange(CapabilityRange),
    /// A capability's value.
    Value(i32),
    /// A value's text.
    Text(String),
    /// A property's range.
    PropertyRange(PropertyRange),
    /// A property's value.
    Number(f64),
    /// The region read out.
    Roi(Roi),
    /// How many cameras the SDK found.
    Cameras(u32),
    /// A frame, by its sizes and a seed, `at_us` after its capture started.
    Frame {
        /// Its sizes.
        info: FrameInfo,
        /// Its number in the session: its pattern's squares swap with its parity.
        seed: u64,
        /// When it came, in µs from its capture's start.
        at_us: u64,
    },
    /// It failed.
    Error {
        /// How.
        kind: ErrorKind,
        /// What it said.
        message: String,
    },
}

/// A session's line after its header: a call and its answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Entry {
    #[serde(flatten)]
    call: Call,
    answer: Answer,
}

/// A session's line after its header: a signal, as the recording saw it change, `after_ms`
/// after the last call before its line finished, or the recording began.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "signal", rename_all = "snake_case")]
enum Signal {
    /// Where the camera is plugged in, if it is.
    Device {
        device: Option<UsbAddress>,
        after_ms: u64,
    },
}

/// The device a replay answers when its session records none: one that never changes.
pub const UNCHANGING: UsbAddress = UsbAddress { bus: 0, address: 0 };

/// A lock that a panic elsewhere doesn't make useless.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What a [`Recorder`] has so far.
#[derive(Default)]
struct Log {
    entries: Vec<Entry>,
    /// Each signal, after the calls before it.
    signals: Vec<(usize, Signal)>,
    /// The device last recorded, once one is.
    device: Option<Option<UsbAddress>>,
    /// When the last call finished, once one has.
    last: Option<Instant>,
    // The inner SDK's handles, by the session's numbers for them.
    handles: BTreeMap<Handle, Handle>,
    next: u64,
    started: BTreeMap<Handle, Instant>,
    frames: u64,
}

impl Log {
    /// Records a call, as it finishes.
    fn push(&mut self, entry: Entry) {
        self.entries.push(entry);
        self.last = Some(Instant::now());
    }

    /// The session's number for the inner SDK's `camera`.
    fn number(&self, camera: Handle) -> Handle {
        self.handles.get(&camera).copied().unwrap_or(camera)
    }
}

/// An [`Sdk`] that passes each call to another and records it, with its answer.
pub struct Recorder {
    inner: Arc<dyn Sdk>,
    header: Header,
    log: Mutex<Log>,
    began: Instant,
}

impl Recorder {
    /// Records the calls made to `inner`, a kit of version `kit` if known, by a program run
    /// with `args`; the session said to be `about` what it holds.
    pub fn new(
        inner: Arc<dyn Sdk>,
        kit: Option<String>,
        about: impl Into<String>,
        args: Vec<String>,
    ) -> Recorder {
        let header = Header {
            session: FORMAT,
            kit,
            cameras: inner.cameras(),
            about: about.into(),
            args,
        };
        Recorder {
            inner,
            header,
            log: Mutex::new(Log::default()),
            began: Instant::now(),
        }
    }

    /// The session so far, as text.
    pub fn text(&self) -> String {
        let log = lock(&self.log);
        let mut text = line(&self.header);
        let mut signals = log.signals.iter().peekable();
        for n in 0..=log.entries.len() {
            while let Some((_, signal)) = signals.next_if(|(at, _)| *at == n) {
                text.push_str(&line(signal));
            }
            if let Some(entry) = log.entries.get(n) {
                text.push_str(&line(entry));
            }
        }
        text
    }

    /// Writes the session so far to `path`, making its folder.
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(|e| {
                Error::internal(format!("`{}` can't be made: {e}", folder.display()))
            })?;
        }
        std::fs::write(path, self.text())
            .map_err(|e| Error::internal(format!("`{}` can't be written: {e}", path.display())))
    }

    /// Records the call `call` makes of the session's number for the inner SDK's `camera`,
    /// with its answer.
    fn record<T>(
        &self,
        camera: Handle,
        call: impl FnOnce(Handle) -> Call,
        result: &Result<T>,
        answer: impl FnOnce(&T) -> Answer,
    ) {
        let mut log = lock(&self.log);
        let call = call(log.number(camera));
        let answer = match result {
            Ok(value) => answer(value),
            Err(e) => error(e),
        };
        log.push(Entry { call, answer });
    }
}

/// One line of a session's text.
fn line(value: &impl Serialize) -> String {
    let mut text = serde_json::to_string(value).unwrap_or_default();
    text.push('\n');
    text
}

/// An error, as a session answers it.
fn error(e: &Error) -> Answer {
    Answer::Error {
        kind: e.kind(),
        message: e.message().to_string(),
    }
}

impl Sdk for Recorder {
    fn cameras(&self) -> u32 {
        self.inner.cameras()
    }

    fn restart(&self) -> Result<u32> {
        let result = self.inner.restart();
        let answer = match &result {
            Ok(found) => Answer::Cameras(*found),
            Err(e) => error(e),
        };
        lock(&self.log).push(Entry {
            call: Call::Restart,
            answer,
        });
        result
    }

    fn device(&self) -> Option<UsbAddress> {
        let device = self.inner.device();
        let mut log = lock(&self.log);
        if log.device != Some(device) {
            log.device = Some(device);
            let since = log.last.unwrap_or(self.began);
            let after_ms = since.elapsed().as_millis() as u64;
            let at = log.entries.len();
            log.signals.push((at, Signal::Device { device, after_ms }));
        }
        device
    }

    fn open(&self, index: u32) -> Result<Handle> {
        let result = self.inner.open(index);
        let mut log = lock(&self.log);
        let answer = match &result {
            Ok(camera) => {
                log.next += 1;
                let number = Handle(log.next);
                log.handles.insert(*camera, number);
                Answer::Handle(number)
            }
            Err(e) => error(e),
        };
        log.push(Entry {
            call: Call::Open { index },
            answer,
        });
        result
    }

    fn close(&self, camera: Handle) -> Result<()> {
        let result = self.inner.close(camera);
        self.record(
            camera,
            |camera| Call::Close { camera },
            &result,
            |_| Answer::Done,
        );
        result
    }

    fn info(&self, camera: Handle, id: i32) -> Result<(i32, String)> {
        let result = self.inner.info(camera, id);
        self.record(
            camera,
            |camera| Call::Info { camera, id },
            &result,
            |(value, text)| Answer::Info {
                value: *value,
                text: text.clone(),
            },
        );
        result
    }

    fn capability_range(&self, camera: Handle, id: i32) -> Result<CapabilityRange> {
        let result = self.inner.capability_range(camera, id);
        self.record(
            camera,
            |camera| Call::CapabilityRange { camera, id },
            &result,
            |r| Answer::CapabilityRange(*r),
        );
        result
    }

    fn capability(&self, camera: Handle, id: i32) -> Result<i32> {
        let result = self.inner.capability(camera, id);
        self.record(
            camera,
            |camera| Call::Capability { camera, id },
            &result,
            |v| Answer::Value(*v),
        );
        result
    }

    fn set_capability(&self, camera: Handle, id: i32, value: i32) -> Result<()> {
        let result = self.inner.set_capability(camera, id, value);
        self.record(
            camera,
            |camera| Call::SetCapability { camera, id, value },
            &result,
            |_| Answer::Done,
        );
        result
    }

    fn capability_text(&self, camera: Handle, id: i32, value: i32) -> Result<String> {
        let result = self.inner.capability_text(camera, id, value);
        self.record(
            camera,
            |camera| Call::CapabilityText { camera, id, value },
            &result,
            |t| Answer::Text(t.clone()),
        );
        result
    }

    fn property_range(&self, camera: Handle, id: i32, channel: i32) -> Result<PropertyRange> {
        let result = self.inner.property_range(camera, id, channel);
        let call = |camera| Call::PropertyRange {
            camera,
            id,
            channel,
        };
        self.record(camera, call, &result, |r| Answer::PropertyRange(*r));
        result
    }

    fn property(&self, camera: Handle, id: i32, channel: i32) -> Result<f64> {
        let result = self.inner.property(camera, id, channel);
        let call = |camera| Call::Property {
            camera,
            id,
            channel,
        };
        self.record(camera, call, &result, |v| Answer::Number(*v));
        result
    }

    fn set_property(&self, camera: Handle, id: i32, channel: i32, value: f64) -> Result<()> {
        let result = self.inner.set_property(camera, id, channel, value);
        let call = |camera| Call::SetProperty {
            camera,
            id,
            channel,
            value,
        };
        self.record(camera, call, &result, |_| Answer::Done);
        result
    }

    fn roi(&self, camera: Handle) -> Result<Roi> {
        let result = self.inner.roi(camera);
        self.record(
            camera,
            |camera| Call::Roi { camera },
            &result,
            |r| Answer::Roi(*r),
        );
        result
    }

    fn set_roi(&self, camera: Handle, roi: Roi) -> Result<()> {
        let result = self.inner.set_roi(camera, roi);
        self.record(
            camera,
            |camera| Call::SetRoi { camera, roi },
            &result,
            |_| Answer::Done,
        );
        result
    }

    fn start(&self, camera: Handle, format: Format) -> Result<()> {
        let result = self.inner.start(camera, format);
        if result.is_ok() {
            let mut log = lock(&self.log);
            let number = log.number(camera);
            log.started.insert(number, Instant::now());
        }
        self.record(
            camera,
            |camera| Call::Start { camera, format },
            &result,
            |_| Answer::Done,
        );
        result
    }

    fn wait(
        &self,
        camera: Handle,
        timeout_ms: i32,
        frame: &mut dyn FnMut(FrameInfo, &[u8]),
    ) -> Result<()> {
        let mut came = None;
        let result = self.inner.wait(camera, timeout_ms, &mut |info, data| {
            came = Some((info, Instant::now()));
            frame(info, data);
        });
        let mut log = lock(&self.log);
        let number = log.number(camera);
        let answer = match (&result, came) {
            (Ok(()), Some((info, at))) => {
                let start = log.started.get(&number).copied().unwrap_or(at);
                let seed = log.frames;
                log.frames += 1;
                Answer::Frame {
                    info,
                    seed,
                    at_us: at.saturating_duration_since(start).as_micros() as u64,
                }
            }
            (Ok(()), None) => Answer::Done,
            (Err(e), _) => error(e),
        };
        log.push(Entry {
            call: Call::Wait {
                camera: number,
                timeout_ms,
            },
            answer,
        });
        result
    }

    fn stop(&self, camera: Handle) -> Result<()> {
        let result = self.inner.stop(camera);
        self.record(
            camera,
            |camera| Call::Stop { camera },
            &result,
            |_| Answer::Done,
        );
        result
    }

    fn abort(&self, camera: Handle) {
        self.inner.abort(camera);
    }
}

/// Where a [`Replay`] is.
struct State {
    entries: Vec<Entry>,
    /// Each call's line in the session's text.
    lines: Vec<usize>,
    next: usize,
    /// When each call made so far was answered, by its place.
    answered: Vec<Instant>,
    /// Each device signal: after the calls before it, its time after the last of them, and
    /// where the camera was.
    signals: Vec<(usize, Duration, Option<UsbAddress>)>,
    /// When the replay began.
    began: Instant,
    /// How many cameras the SDK finds, as it found them last.
    cameras: u32,
    started: BTreeMap<Handle, Instant>,
    // Each camera whose capture was aborted since it started.
    aborted: BTreeSet<Handle>,
    // Each frame size's two patterns, drawn once.
    patterns: Vec<(FrameInfo, [Arc<Vec<u8>>; 2])>,
}

/// An [`Sdk`] that plays a session back: it answers the session's calls, in order, as the SDK
/// answered them.
pub struct Replay {
    header: Header,
    state: Mutex<State>,
    // Told of each abort, and each frame's time.
    changed: Condvar,
}

impl std::fmt::Debug for Replay {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let state = lock(&self.state);
        f.debug_struct("Replay")
            .field("header", &self.header)
            .field("calls", &state.entries.len())
            .field("next", &state.next)
            .finish()
    }
}

impl Replay {
    /// The session in `text`, or what is wrong with it, by its line.
    pub fn parse(text: &str) -> Result<Replay> {
        let mut lines = text
            .lines()
            .enumerate()
            .filter(|(_, l)| !l.trim().is_empty());
        let bad = |n: usize, e: serde_json::Error| {
            Error::invalid_argument(format!("the session's line {} isn't one: {e}", n + 1))
        };
        let (n, first) = lines
            .next()
            .ok_or_else(|| Error::invalid_argument("the session is empty"))?;
        let header: Header = serde_json::from_str(first).map_err(|e| bad(n, e))?;
        if header.session != FORMAT {
            return Err(Error::invalid_argument(format!(
                "the session is of format {}; this replay reads format {FORMAT}",
                header.session
            )));
        }
        let (mut entries, mut signals, mut numbers) = (Vec::new(), Vec::new(), Vec::new());
        for (n, l) in lines {
            let value: serde_json::Value = serde_json::from_str(l).map_err(|e| bad(n, e))?;
            if value.get("signal").is_some() {
                let Signal::Device { device, after_ms } =
                    serde_json::from_value(value).map_err(|e| bad(n, e))?;
                signals.push((entries.len(), Duration::from_millis(after_ms), device));
            } else {
                entries.push(serde_json::from_value::<Entry>(value).map_err(|e| bad(n, e))?);
                numbers.push(n + 1);
            }
        }
        Ok(Replay {
            state: Mutex::new(State {
                entries,
                lines: numbers,
                next: 0,
                answered: Vec::new(),
                signals,
                began: Instant::now(),
                cameras: header.cameras,
                started: BTreeMap::new(),
                aborted: BTreeSet::new(),
                patterns: Vec::new(),
            }),
            header,
            changed: Condvar::new(),
        })
    }

    /// The session in the file at `path`.
    pub fn load(path: &Path) -> Result<Replay> {
        let text = std::fs::read_to_string(path).map_err(|e| {
            Error::not_found(format!(
                "the session `{}` can't be read: {e}",
                path.display()
            ))
        })?;
        Replay::parse(&text).map_err(|e| e.context(format!("in `{}`", path.display())))
    }

    /// What the session was recorded from.
    pub fn header(&self) -> &Header {
        &self.header
    }

    /// How many frames the session holds.
    pub fn frames(&self) -> usize {
        lock(&self.state)
            .entries
            .iter()
            .filter(|e| matches!(e.answer, Answer::Frame { .. }))
            .count()
    }

    /// Whether every call of the session has been made.
    pub fn finished(&self) -> bool {
        let state = lock(&self.state);
        state.next == state.entries.len()
    }

    /// The session's answer to `call`, which must be its next, or a refusal naming both; an
    /// error the SDK answered, returned as one.
    fn answer(&self, call: Call) -> Result<Answer> {
        match self.next(call)? {
            Answer::Error { kind, message } => Err(Error::new(kind, message)),
            answer => Ok(answer),
        }
    }

    /// The session's answer to `call`, as recorded, or a refusal naming both.
    fn next(&self, call: Call) -> Result<Answer> {
        let mut state = lock(&self.state);
        if let Call::Stop { camera } = call {
            // The camera made the frames recorded after this point for no one.
            while matches!(
                state.entries.get(state.next),
                Some(Entry { call: Call::Wait { camera: c, .. }, .. }) if *c == camera
            ) {
                state.next += 1;
                state.answered.push(Instant::now());
            }
        }
        let n = state.next;
        let Some(entry) = state.entries.get(n) else {
            return Err(Error::invalid_argument(format!(
                "the session ended after its {n} calls: `{}` has no answer in it",
                call.text()
            )));
        };
        if entry.call != call {
            return Err(Error::invalid_argument(format!(
                "the session's call {} (line {}) is `{}`, not `{}`",
                n + 1,
                n + 2,
                entry.call.text(),
                call.text()
            )));
        }
        let answer = entry.answer.clone();
        state.next += 1;
        state.answered.push(Instant::now());
        match (&call, &answer) {
            (Call::Start { camera, .. }, Answer::Done) => {
                state.started.insert(*camera, Instant::now());
                state.aborted.remove(camera);
            }
            (Call::Stop { camera }, _) => {
                state.started.remove(camera);
                state.aborted.remove(camera);
            }
            (Call::Restart, Answer::Cameras(found)) => state.cameras = *found,
            _ => {}
        }
        Ok(answer)
    }

    /// Holds a wait until its camera's capture is aborted, then answers it as the SDK does:
    /// with `message`, as recorded, or the kit's. A wait held [`HOLD`] without an abort is
    /// refused as a session that doesn't fit its driver, not as a timeout, which a stream waits
    /// past: the test fails rather than hangs.
    fn held(
        &self,
        mut state: MutexGuard<'_, State>,
        camera: Handle,
        message: Option<String>,
    ) -> Result<()> {
        let until = Instant::now() + HOLD;
        while !state.aborted.contains(&camera) {
            let now = Instant::now();
            if now >= until {
                return Err(Error::invalid_argument(format!(
                    "the session's wait for a frame held {HOLD:?} without an abort: a wait \
                     past its recorded frames, or one it recorded aborted, holds until one"
                )));
            }
            state = self
                .changed
                .wait_timeout(state, until - now)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
        Err(message.map_or_else(aborted, |m| Error::new(ErrorKind::Cancelled, m)))
    }

    /// The pattern of a frame of `info`'s sizes, for `seed`.
    fn pattern(&self, info: FrameInfo, seed: u64) -> Arc<Vec<u8>> {
        let mut state = lock(&self.state);
        let odd = (seed % 2) as usize;
        if let Some((_, drawn)) = state.patterns.iter().find(|(i, _)| *i == info) {
            return drawn[odd].clone();
        }
        let drawn = [
            Arc::new(pattern(&info, false)),
            Arc::new(pattern(&info, true)),
        ];
        let chosen = drawn[odd].clone();
        state.patterns.push((info, drawn));
        chosen
    }
}

/// Whether two sessions hold the same calls with the same answers, the times their frames came
/// and their signals aside; if not, their first difference, by its line in the first.
pub fn compare(first: &str, second: &str) -> Result<()> {
    let entries = |text: &str| -> Result<(Vec<Entry>, Vec<usize>)> {
        let replay = Replay::parse(text)?;
        let mut state = lock(&replay.state);
        let mut entries = std::mem::take(&mut state.entries);
        for entry in &mut entries {
            if let Answer::Frame { at_us, .. } = &mut entry.answer {
                *at_us = 0;
            }
        }
        Ok((entries, std::mem::take(&mut state.lines)))
    };
    let ((a, lines), (b, _)) = (entries(first)?, entries(second)?);
    for (n, pair) in a.iter().zip(&b).enumerate() {
        if pair.0 != pair.1 {
            return Err(Error::invalid_argument(format!(
                "the sessions differ at line {}: `{}` and `{}`",
                lines[n],
                line(pair.0).trim_end(),
                line(pair.1).trim_end()
            )));
        }
    }
    if a.len() != b.len() {
        return Err(Error::invalid_argument(format!(
            "one session has {} calls, the other {}",
            a.len(),
            b.len()
        )));
    }
    Ok(())
}

/// A checkerboard of `info`'s sizes and depth: squares of an eighth of its longer side,
/// rounded to whole 2 × 2 cells, at a quarter and three quarters of full scale, the first
/// square dark, or bright if `odd`. Each sample's channels are the same, so a raw mosaic's
/// colours are even.
pub fn pattern(info: &FrameInfo, odd: bool) -> Vec<u8> {
    let width = usize::from(info.width);
    let channels = usize::from(info.channels.max(1));
    let bytes = usize::from(info.element_bytes.clamp(1, 2));
    let full: u32 = if bytes == 2 { 65_535 } else { 255 };
    let side = ((width.max(usize::from(info.height)) / 8) & !1).max(2);
    let sample = |bright: bool| -> Vec<u8> {
        let value = if bright { full * 3 / 4 } else { full / 4 };
        let one = if bytes == 2 {
            (value as u16).to_le_bytes().to_vec()
        } else {
            vec![value as u8]
        };
        one.repeat(channels)
    };
    let (dark, bright) = (sample(false), sample(true));
    // A row of squares, its first dark unless `flip`.
    let row = |flip: bool| -> Vec<u8> {
        (0..width)
            .flat_map(|x| {
                if ((x / side) % 2 == 1) != flip {
                    bright.iter()
                } else {
                    dark.iter()
                }
            })
            .copied()
            .collect()
    };
    let rows = [row(odd), row(!odd)];
    let size = info.size as usize;
    let mut data = Vec::with_capacity(size + rows[0].len());
    for y in 0..usize::from(info.height) {
        if data.len() >= size {
            break;
        }
        data.extend_from_slice(&rows[(y / side) % 2]);
    }
    data.resize(size, 0);
    data
}

/// The answer, as `T`, or a refusal naming what came instead.
fn expect<T>(answer: Answer, want: &str, take: impl FnOnce(Answer) -> Option<T>) -> Result<T> {
    let text = format!("{answer:?}");
    take(answer).ok_or_else(|| {
        Error::invalid_argument(format!(
            "the session answered with {text}, where {want} was wanted"
        ))
    })
}

fn done(answer: Answer) -> Result<()> {
    expect(answer, "nothing", |a| {
        matches!(a, Answer::Done).then_some(())
    })
}

impl Sdk for Replay {
    fn cameras(&self) -> u32 {
        lock(&self.state).cameras
    }

    fn restart(&self) -> Result<u32> {
        let answer = self.answer(Call::Restart)?;
        expect(answer, "the cameras found", |a| match a {
            Answer::Cameras(n) => Some(n),
            _ => None,
        })
    }

    /// As the recording saw it change: each signal once the calls before it are answered and
    /// its time has passed since the last of them; before the first, the first's device.
    fn device(&self) -> Option<UsbAddress> {
        let state = lock(&self.state);
        let now = Instant::now();
        let mut seen = state.signals.first().map_or(Some(UNCHANGING), |s| s.2);
        for &(at, after, device) in &state.signals {
            let since = match at {
                0 => state.began,
                _ => match state.answered.get(at - 1) {
                    Some(answered) => *answered,
                    None => break,
                },
            };
            if now < since + after {
                break;
            }
            seen = device;
        }
        seen
    }

    fn open(&self, index: u32) -> Result<Handle> {
        let answer = self.answer(Call::Open { index })?;
        expect(answer, "a camera", |a| match a {
            Answer::Handle(h) => Some(h),
            _ => None,
        })
    }

    fn close(&self, camera: Handle) -> Result<()> {
        done(self.answer(Call::Close { camera })?)
    }

    fn info(&self, camera: Handle, id: i32) -> Result<(i32, String)> {
        let answer = self.answer(Call::Info { camera, id })?;
        expect(answer, "an info", |a| match a {
            Answer::Info { value, text } => Some((value, text)),
            _ => None,
        })
    }

    fn capability_range(&self, camera: Handle, id: i32) -> Result<CapabilityRange> {
        let answer = self.answer(Call::CapabilityRange { camera, id })?;
        expect(answer, "a capability's range", |a| match a {
            Answer::CapabilityRange(r) => Some(r),
            _ => None,
        })
    }

    fn capability(&self, camera: Handle, id: i32) -> Result<i32> {
        let answer = self.answer(Call::Capability { camera, id })?;
        expect(answer, "a capability's value", |a| match a {
            Answer::Value(v) => Some(v),
            _ => None,
        })
    }

    fn set_capability(&self, camera: Handle, id: i32, value: i32) -> Result<()> {
        done(self.answer(Call::SetCapability { camera, id, value })?)
    }

    fn capability_text(&self, camera: Handle, id: i32, value: i32) -> Result<String> {
        let answer = self.answer(Call::CapabilityText { camera, id, value })?;
        expect(answer, "a value's text", |a| match a {
            Answer::Text(t) => Some(t),
            _ => None,
        })
    }

    fn property_range(&self, camera: Handle, id: i32, channel: i32) -> Result<PropertyRange> {
        let answer = self.answer(Call::PropertyRange {
            camera,
            id,
            channel,
        })?;
        expect(answer, "a property's range", |a| match a {
            Answer::PropertyRange(r) => Some(r),
            _ => None,
        })
    }

    fn property(&self, camera: Handle, id: i32, channel: i32) -> Result<f64> {
        let answer = self.answer(Call::Property {
            camera,
            id,
            channel,
        })?;
        expect(answer, "a property's value", |a| match a {
            Answer::Number(v) => Some(v),
            _ => None,
        })
    }

    fn set_property(&self, camera: Handle, id: i32, channel: i32, value: f64) -> Result<()> {
        done(self.answer(Call::SetProperty {
            camera,
            id,
            channel,
            value,
        })?)
    }

    fn roi(&self, camera: Handle) -> Result<Roi> {
        let answer = self.answer(Call::Roi { camera })?;
        expect(answer, "an ROI", |a| match a {
            Answer::Roi(r) => Some(r),
            _ => None,
        })
    }

    fn set_roi(&self, camera: Handle, roi: Roi) -> Result<()> {
        done(self.answer(Call::SetRoi { camera, roi })?)
    }

    fn start(&self, camera: Handle, format: Format) -> Result<()> {
        done(self.answer(Call::Start { camera, format })?)
    }

    fn wait(
        &self,
        camera: Handle,
        timeout_ms: i32,
        frame: &mut dyn FnMut(FrameInfo, &[u8]),
    ) -> Result<()> {
        let call = Call::Wait { camera, timeout_ms };
        {
            let state = lock(&self.state);
            let next = state.entries.get(state.next).map(|e| &e.call);
            if next != Some(&call) && state.started.contains_key(&camera) {
                // One the recording didn't make, its capture stopped first: as the camera's
                // would, it holds until the stop aborts it.
                return self.held(state, camera, None);
            }
        }
        let (info, seed, at_us) = match self.next(call)? {
            Answer::Frame { info, seed, at_us } => (info, seed, at_us),
            Answer::Error {
                kind: ErrorKind::Cancelled,
                message,
            } => return self.held(lock(&self.state), camera, Some(message)),
            Answer::Error { kind, message } => return Err(Error::new(kind, message)),
            answer => return expect(answer, "a frame", |_| None::<()>),
        };
        // Drawn first, so the time it takes doesn't make the frame late.
        let data = self.pattern(info, seed);
        let mut state = lock(&self.state);
        if let Some(due) = state
            .started
            .get(&camera)
            .map(|s| *s + Duration::from_micros(at_us))
        {
            // The camera lent this frame no sooner: neither does its replay, unless an abort
            // comes first.
            loop {
                if state.aborted.contains(&camera) {
                    return Err(aborted());
                }
                let now = Instant::now();
                if now >= due {
                    break;
                }
                state = self
                    .changed
                    .wait_timeout(state, due - now)
                    .unwrap_or_else(PoisonError::into_inner)
                    .0;
            }
        }
        drop(state);
        frame(info, &data);
        Ok(())
    }

    fn stop(&self, camera: Handle) -> Result<()> {
        done(self.answer(Call::Stop { camera })?)
    }

    fn abort(&self, camera: Handle) {
        let mut state = lock(&self.state);
        if state.started.contains_key(&camera) {
            state.aborted.insert(camera);
            self.changed.notify_all();
        }
    }
}

/// How long a replay's wait holds for an abort before it is refused.
pub const HOLD: Duration = Duration::from_secs(30);

/// A wait's answer when it is aborted, as the kit gives it.
fn aborted() -> Error {
    match crate::sdk::Code(0x8000_0207).check("TUCAM_Buf_WaitForFrame") {
        Err(e) => e,
        Ok(()) => Error::new(ErrorKind::Cancelled, "aborted"),
    }
}

#[cfg(test)]
mod tests;
