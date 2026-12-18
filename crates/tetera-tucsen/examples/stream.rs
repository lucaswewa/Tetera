//! Frames streamed from the camera by Tetera's driver, and checked (P5.03b′): the camera's rate
//! against the capability's, from the rows' time the open read; the intervals between frames;
//! the gaps, broken frames and other drops the driver said, by their reasons; and when the first
//! frame came.
//!
//! Run it with `cargo run --release -p tetera-tucsen --example stream -- [options]`, the camera
//! attached to WSL and the kit under `~/sdk/tucam`, or where `TETERA_TUCSEN_SDK` says. The SDK
//! keeps its profile of the camera in `target/tucsen-stream`.
//!
//! - `--mode N`, `--bits N`, `--exposure MS`, `--gain G`, `--roi X,Y,WIDTH,HEIGHT`: the
//!   configuration, as the open left the camera but for these; the exposure 1 ms and the gain 0
//!   unless said.
//! - `--frames N`, or `--seconds S`: how long each run streams, 10 s unless said.
//! - `--each`: a run in each mode at each depth, the whole frame.
//! - `--unplug` (P5.03c′): the camera unplugged by `usbipd detach` while it streams, `--frames
//!   N` before and after, 20 unless said: when the driver said it gone, when its device came
//!   back, when the driver said it back, and when its first frame came again, into the same
//!   sink.
//! - `--record PATH`: the session, its calls and answers, written to `PATH`.
//! - `--replay PATH`: the session at `PATH` played back, without the camera, with the options
//!   it was recorded with; by frames, as a replay holds once its frames are spent.
//! - `--smoke`: 30 frames in mode 2 at 8 bits, 5 ms, an ROI of 912 × 608, on the camera with
//!   `TETERA_TUCSEN=1`; without it, the crate's session of that, `tests/sessions/stream.jsonl`,
//!   played back.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};
use tetera_core::{Error, Rect, Result};
use tetera_hal::camera::{Camera, CameraConfig};
use tetera_hal::contract::camera::channel_sink;
use tetera_tucsen::capabilities;
use tetera_tucsen::device;
use tetera_tucsen::driver::Tucsen;
use tetera_tucsen::kit::Kit;
use tetera_tucsen::measure::{self, Tally};
use tetera_tucsen::sdk::{self, Sdk};
use tetera_tucsen::session::{Recorder, Replay};
use tetera_tucsen::unplug::{self, Streamed};

/// Frames streamed before and after the camera is unplugged, unless `--frames` says.
const UNPLUG_FRAMES: u64 = 20;

/// The example's options.
#[derive(Debug, Clone, Default)]
struct Options {
    record: Option<PathBuf>,
    replay: Option<PathBuf>,
    smoke: bool,
    mode: Option<u32>,
    bits: Option<u8>,
    exposure_ms: Option<f64>,
    gain: Option<f64>,
    roi: Option<Rect>,
    frames: Option<u64>,
    seconds: Option<f64>,
    each: bool,
    unplug: bool,
}

impl Options {
    fn parse(args: &[String]) -> Result<Options> {
        let mut options = Options::default();
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            let mut value = || {
                args.next()
                    .map(String::as_str)
                    .ok_or_else(|| Error::invalid_argument(format!("{arg} wants a value")))
            };
            match arg.as_str() {
                "--record" => options.record = Some(PathBuf::from(value()?)),
                "--replay" => options.replay = Some(PathBuf::from(value()?)),
                "--smoke" => options.smoke = true,
                "--mode" => options.mode = Some(number(arg, value()?)?),
                "--bits" => options.bits = Some(number(arg, value()?)?),
                "--exposure" => options.exposure_ms = Some(number(arg, value()?)?),
                "--gain" => options.gain = Some(number(arg, value()?)?),
                "--roi" => options.roi = Some(rect(value()?)?),
                "--frames" => options.frames = Some(number(arg, value()?)?),
                "--seconds" => options.seconds = Some(number(arg, value()?)?),
                "--each" => options.each = true,
                "--unplug" => options.unplug = true,
                other => {
                    return Err(Error::invalid_argument(format!(
                        "no option {other}: --mode N, --bits N, --exposure MS, --gain G, --roi \
                         X,Y,WIDTH,HEIGHT, --frames N, --seconds S, --each, --unplug, --record \
                         PATH, --replay PATH or --smoke"
                    )));
                }
            }
        }
        if options.smoke {
            options.mode = options.mode.or(Some(2));
            options.bits = options.bits.or(Some(8));
            options.exposure_ms = options.exposure_ms.or(Some(5.0));
            options.roi = options.roi.or(Some(Rect::new(0, 0, 912, 608)));
            if options.seconds.is_none() {
                options.frames = options.frames.or(Some(30));
            }
        }
        if options.frames.is_some() && options.seconds.is_some() {
            return Err(Error::invalid_argument(
                "a run streams --frames N or --seconds S, not both",
            ));
        }
        if options.each
            && (options.mode.is_some() || options.bits.is_some() || options.roi.is_some())
        {
            return Err(Error::invalid_argument(
                "--each runs every mode at each depth, the whole frame: not with --mode, --bits \
                 or --roi",
            ));
        }
        if options.unplug && (options.each || options.seconds.is_some() || options.smoke) {
            return Err(Error::invalid_argument(
                "--unplug streams --frames N before and after: not with --each, --seconds or \
                 --smoke",
            ));
        }
        if options.record.is_some() && options.replay.is_some() {
            return Err(Error::invalid_argument(
                "a session is recorded on the camera, or played back, not both",
            ));
        }
        Ok(options)
    }

    /// `args` as a session keeps them: all but where it is recorded or played back from.
    fn recorded(args: &[String]) -> Vec<String> {
        let mut kept = Vec::new();
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            if arg == "--record" || arg == "--replay" {
                args.next();
            } else {
                kept.push(arg.clone());
            }
        }
        kept
    }

    /// The runs it asks for, each a configuration: `config` but for what it says.
    fn runs(&self, camera: &Tucsen, config: CameraConfig) -> Result<Vec<CameraConfig>> {
        let ms = self.exposure_ms.unwrap_or(1.0);
        let exposure = Duration::try_from_secs_f64(ms / 1e3)
            .map_err(|_| Error::invalid_argument(format!("no exposure of {ms} ms")))?;
        let base = CameraConfig {
            exposure,
            gain: self.gain.unwrap_or(0.0),
            ..config
        };
        if !self.each {
            return Ok(vec![CameraConfig {
                mode: self.mode.unwrap_or(base.mode),
                bit_depth: self.bits.unwrap_or(base.bit_depth),
                roi: self.roi,
                ..base
            }]);
        }
        Ok(camera
            .capabilities()
            .hal
            .modes
            .iter()
            .flat_map(|mode| {
                mode.bit_depths.iter().map(|&bits| CameraConfig {
                    mode: mode.id,
                    bit_depth: bits,
                    roi: None,
                    ..base.clone()
                })
            })
            .collect())
    }

    /// Whether a run of `tally` has streamed long enough.
    fn enough(&self, tally: &Tally) -> bool {
        match self.frames {
            Some(frames) => tally.frames >= frames,
            None => tally.seconds() >= self.seconds.unwrap_or(10.0),
        }
    }
}

/// An option's number.
fn number<T: std::str::FromStr>(option: &str, text: &str) -> Result<T> {
    text.parse()
        .map_err(|_| Error::invalid_argument(format!("{option} wants a number, not `{text}`")))
}

/// An ROI from `X,Y,WIDTH,HEIGHT`.
fn rect(text: &str) -> Result<Rect> {
    let parts: Vec<u32> = text
        .split(',')
        .map(|p| number("--roi", p.trim()))
        .collect::<Result<_>>()?;
    match parts[..] {
        [x, y, width, height] => Ok(Rect::new(x, y, width, height)),
        _ => Err(Error::invalid_argument(format!(
            "--roi wants X,Y,WIDTH,HEIGHT, not `{text}`"
        ))),
    }
}

/// One run: `camera` configured as `config`, streamed until `options` say it has streamed
/// enough, or its stream ends; what it gave, and how long after the start its first frame came.
fn run(camera: &Tucsen, config: &CameraConfig, options: &Options) -> Result<(Tally, f64)> {
    camera.configure(config)?;
    let events = camera.subscribe();
    let (sink, frames) = channel_sink();
    let began = Instant::now();
    camera.start(sink)?;
    let mut tally = Tally::default();
    let mut first = None;
    loop {
        match frames.recv_timeout(Duration::from_millis(100)) {
            Ok(frame) => {
                first.get_or_insert(began.elapsed().as_secs_f64());
                tally.frame(frame.meta());
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => break,
        }
        for event in events.try_iter() {
            tally.event(&event);
        }
        // Enough, or ended by a fault, which it said.
        if options.enough(&tally) || !camera.is_streaming() {
            break;
        }
    }
    Camera::stop(camera)?;
    for event in events.try_iter() {
        tally.event(&event);
    }
    Ok((tally, first.unwrap_or(f64::NAN)))
}

/// A run's line: what it gave, against what the camera's rows say it should.
fn line(camera: &Tucsen, config: &CameraConfig, tally: &Tally, first: f64) -> String {
    let size = match config.roi {
        Some(roi) => format!("{} × {}", roi.width, roi.height),
        None => camera
            .capabilities()
            .hal
            .mode(config.mode)
            .map(|m| format!("{} × {}", m.width, m.height))
            .unwrap_or_default(),
    };
    let expected = camera
        .capabilities()
        .ranges(config.mode, config.bit_depth)
        .and_then(|r| capabilities::rate(&r.exposure_ms))
        .unwrap_or(f64::NAN);
    let rate = tally.rate().unwrap_or(f64::NAN);
    let intervals = measure::intervals(&tally.ends).map_or_else(
        || "too few frames for intervals".to_string(),
        |i| {
            format!(
                "intervals {:.2} ms median, {:.2} p99, {:.2} most",
                i.median_ms, i.p99_ms, i.max_ms
            )
        },
    );
    let errors = if tally.errors.is_empty() {
        String::new()
    } else {
        format!("; it said: {}", tally.errors.join("; "))
    };
    format!(
        "  mode {} at {} bits, {size}, {} ms: {} frames in {:.1} s, {rate:.2} fps, {:.1}% of the \
         {expected:.2} its rows give; {intervals}; {} gap(s), {} frame(s) missed; {} broken; {} \
         dropped for want of a buffer, {} not as configured; the first {first:.2} s after the \
         start{errors}",
        config.mode,
        config.bit_depth,
        config.exposure.as_secs_f64() * 1e3,
        tally.frames,
        tally.seconds(),
        100.0 * rate / expected,
        tally.gaps,
        tally.missed,
        tally.broken,
        tally.no_buffer,
        tally.malformed,
    )
}

/// What a stream unplugged did.
fn unplugged(frames: u32, s: &Streamed) -> String {
    let at = |device: Option<tetera_tucsen::sdk::UsbAddress>| match device {
        Some(d) => format!("bus {} address {}", d.bus, d.address),
        None => "a device the SDK can't tell".into(),
    };
    let back = match s.back {
        Some(back) => format!("its device came back {} ms after it", back.as_millis()),
        None => "when its device came back the SDK can't tell".into(),
    };
    format!(
        "Streamed {frames} frames, then unplugged: {} frame(s) came after; from its last frame, \
         the driver said it gone in {} ms, and {back}, from {} to {}; the driver said it back \
         {} ms after that, and its first frame came again, into the same sink, {} ms after that; \
         {frames} frames streamed again.",
        s.late,
        s.said.as_millis(),
        at(s.before),
        at(s.after),
        s.reconnected.as_millis(),
        s.first.as_millis(),
    )
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut options = Options::parse(&args)?;
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    if options.smoke && options.replay.is_none() && !tetera_tucsen::tests_enabled() {
        println!("No camera asked for (TETERA_TUCSEN=1 asks): the crate's session played back.");
        options.replay = Some(crate_dir.join("tests/sessions/stream.jsonl"));
    }

    let mut recorder = None;
    let sdk: Arc<dyn Sdk> = if let Some(path) = &options.replay {
        let replay = Replay::load(path)?;
        let header = replay.header().clone();
        println!(
            "Playing back `{}`: {}, recorded with kit {} and `{}`.",
            path.display(),
            header.about,
            header.kit.as_deref().unwrap_or("unknown"),
            header.args.join(" ")
        );
        // The session's own options: its calls are theirs.
        options = Options {
            replay: options.replay.clone(),
            ..Options::parse(&header.args)?
        };
        Arc::new(replay)
    } else {
        let profile = crate_dir.join("../../target/tucsen-stream");
        std::fs::create_dir_all(&profile)
            .map_err(|e| Error::internal(format!("{}: {e}", profile.display())))?;
        let dir = sdk::locate_from_env()?;
        let kit = Kit::shared(&dir, &profile)?;
        println!(
            "The SDK, {}, from {}, found {} camera(s).",
            sdk::version(&dir).unwrap_or_default(),
            dir.display(),
            kit.cameras()
        );
        match &options.record {
            Some(_) => {
                let r = Arc::new(Recorder::new(
                    kit,
                    sdk::version(&dir),
                    "frames streamed, and checked",
                    Options::recorded(&args),
                ));
                recorder = Some(r.clone());
                r
            }
            None => kit,
        }
    };

    let camera = Tucsen::open(sdk.clone(), 0)?;
    println!("{}, opened.", camera.model());
    for config in options.runs(&camera, camera.config())? {
        if options.unplug {
            camera.configure(&config)?;
            let frames = options.frames.unwrap_or(UNPLUG_FRAMES);
            let frames = u32::try_from(frames).unwrap_or(u32::MAX);
            let live = options.replay.is_none();
            let s = unplug::streamed(&sdk, &camera, frames, || match live {
                true => device::detach(),
                false => Ok(()),
            })?;
            println!("{}", unplugged(frames, &s));
            continue;
        }
        let (tally, first) = run(&camera, &config, &options)?;
        println!("{}", line(&camera, &config, &tally, first));
    }
    drop(camera);
    if let (Some(recorder), Some(path)) = (recorder, &options.record) {
        recorder.save(path)?;
        println!("The session is in `{}`.", path.display());
    }
    Ok(())
}
