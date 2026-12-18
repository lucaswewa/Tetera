//! The camera opened by Tetera's driver (P5.03a′): what it can do, read at open (P5.03a″), then
//! each setting it offers printed as the open found it and left it, and those it doesn't offer,
//! so nothing is left to what the SDK remembers; then, if asked, configured (P5.03a‴), and
//! each setting printed as it reads back; then, if asked, frames streamed (P5.03b), or the
//! HAL's contract checked on it.
//!
//! Run it with `cargo run --release -p tetera-tucsen --example cameras -- [options]`, the
//! camera attached to WSL and the kit under `~/sdk/tucam`, or where `TETERA_TUCSEN_SDK` says.
//! The SDK keeps its profile of the camera in `target/tucsen-cameras`.
//!
//! - `--mode N`, `--bits N`, `--exposure MS`, `--gain G`, `--roi X,Y,WIDTH,HEIGHT`: the
//!   camera configured as the open left it but for these.
//! - `--frames N`: N frames streamed, each's number, size and times printed, and what the
//!   camera said meanwhile.
//! - `--contract`: `tetera-hal`'s contract for a camera, each of its checks on the camera.
//! - `--unplug`: the camera unplugged while it streams (P5.03c), by `usbipd detach`: `--frames`
//!   frames, 20 unless said, then the times its device took to go and come back, its stream
//!   to stop and it to close, and the SDK's restarts to open it again, and `--frames` more.
//! - `--record PATH`: the session, its calls and answers, written to `PATH`.
//! - `--replay PATH`: the session at `PATH` played back, without the camera.
//! - `--smoke`: configured as `--mode 2 --bits 8 --exposure 5 --gain 10 --roi 0,0,912,608`,
//!   on the camera with `TETERA_TUCSEN=1`; without it, the crate's session of that,
//!   `tests/sessions/configured.jsonl`, played back.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tetera_core::{Error, Rect, Result};
use tetera_hal::camera::{Camera, CameraConfig};
use tetera_hal::contract::camera as contract;
use tetera_tucsen::capabilities::{Capabilities, MICHROME_20};
use tetera_tucsen::configure;
use tetera_tucsen::device;
use tetera_tucsen::driver::Tucsen;
use tetera_tucsen::kit::Kit;
use tetera_tucsen::sdk::{self, Sdk};
use tetera_tucsen::session::{Recorder, Replay};
use tetera_tucsen::unplug;

/// Frames streamed before and after the camera is unplugged, unless `--frames` says.
const UNPLUG_FRAMES: u32 = 20;

/// The example's options.
#[derive(Debug, Default)]
struct Options {
    record: Option<PathBuf>,
    replay: Option<PathBuf>,
    smoke: bool,
    mode: Option<u32>,
    bits: Option<u8>,
    exposure_ms: Option<f64>,
    gain: Option<f64>,
    roi: Option<Rect>,
    frames: Option<u32>,
    contract: bool,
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
                "--contract" => options.contract = true,
                "--unplug" => options.unplug = true,
                other => {
                    return Err(Error::invalid_argument(format!(
                        "no option {other}: --mode N, --bits N, --exposure MS, --gain G, --roi \
                         X,Y,WIDTH,HEIGHT, --frames N, --contract, --unplug, --record PATH, \
                         --replay PATH or --smoke"
                    )));
                }
            }
        }
        if options.smoke && !options.configures() {
            (
                options.mode,
                options.bits,
                options.exposure_ms,
                options.gain,
            ) = (Some(2), Some(8), Some(5.0), Some(10.0));
            options.roi = Some(Rect::new(0, 0, 912, 608));
        }
        if options.contract && (options.configures() || options.frames.is_some() || options.unplug)
        {
            return Err(Error::invalid_argument(
                "the contract configures the camera, and streams, as it checks them: --contract \
                 goes alone",
            ));
        }
        if options.record.is_some() && options.replay.is_some() {
            return Err(Error::invalid_argument(
                "a session is recorded on the camera, or played back, not both",
            ));
        }
        Ok(options)
    }

    /// Whether it asks for a configuration.
    fn configures(&self) -> bool {
        self.mode.is_some()
            || self.bits.is_some()
            || self.exposure_ms.is_some()
            || self.gain.is_some()
            || self.roi.is_some()
    }

    /// What a session of it holds, for people.
    fn about(&self) -> String {
        if self.contract {
            return "the HAL's contract, each check on the camera".to_string();
        }
        let mut done = vec!["the camera opened"];
        if self.configures() {
            done.push("configured");
        }
        if self.unplug {
            done.push("unplugged while it streamed, and opened again");
        } else if self.frames.is_some() {
            done.push("streamed");
        }
        match done.split_last() {
            Some((last, [first, rest @ ..])) if !rest.is_empty() => {
                format!("{first}, {}, and {last}", rest.join(", "))
            }
            Some((last, [first])) => format!("{first} and {last}"),
            _ => done.join(""),
        }
    }

    /// `config` but for what it asks.
    fn config(&self, config: CameraConfig) -> Result<CameraConfig> {
        let exposure = match self.exposure_ms {
            Some(ms) => Duration::try_from_secs_f64(ms / 1e3)
                .map_err(|_| Error::invalid_argument(format!("no exposure of {ms} ms")))?,
            None => config.exposure,
        };
        Ok(CameraConfig {
            mode: self.mode.unwrap_or(config.mode),
            bit_depth: self.bits.unwrap_or(config.bit_depth),
            roi: self.roi.or(config.roi),
            exposure,
            gain: self.gain.unwrap_or(config.gain),
            ..config
        })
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

/// What the camera can do, as lines: each mode, then the span every mode takes.
fn describe(capabilities: &Capabilities) -> Vec<String> {
    let hal = &capabilities.hal;
    let mut lines = vec!["Its modes:".to_string()];
    let mut slowed = false;
    for mode in &hal.modes {
        let ranges: Vec<String> = mode
            .bit_depths
            .iter()
            .filter_map(|&bits| capabilities.ranges(mode.id, bits))
            .map(|r| {
                format!(
                    "at {} bits {:.4} to {:.0} ms, gain {} to {}",
                    r.bits, r.exposure_ms.min, r.exposure_ms.max, r.gain.min, r.gain.max
                )
            })
            .collect();
        // Its share of the rate read out in full, said when the SDK has slowed it.
        let share = MICHROME_20
            .iter()
            .find(|k| (k.width, k.height) == (mode.width, mode.height))
            .map_or(1.0, |k| mode.max_fps_16 / k.fps_16);
        let share = if share < 0.95 {
            slowed = true;
            format!(" ({:.0}% of its full rate)", share * 100.0)
        } else {
            String::new()
        };
        lines.push(format!(
            "  {}, {}: {} × {}, {:.1} µm a pixel, {:.2} fps at 8 bits and {:.2} at 16{share}; {}.",
            mode.id,
            mode.name,
            mode.width,
            mode.height,
            mode.pixel_um.unwrap_or(f64::NAN),
            mode.max_fps,
            mode.max_fps_16,
            ranges.join("; ")
        ));
    }
    if slowed {
        lines.push(
            "The SDK has slowed the camera's readout, for the USB link the camera reported at \
             its open: another socket may bring the full rate back (docs/hardware.md)."
                .to_string(),
        );
    }
    let (across, down) = hal.roi_step.unwrap_or_default();
    let triggers: Vec<String> = hal.triggers.iter().map(|t| format!("{t:?}")).collect();
    lines.push(format!(
        "Every mode takes {:.4} to {:.0} ms and a gain of {} to {}; {}; an ROI in steps of \
         {across} × {down}; triggers: {}.",
        hal.exposure_ms.min,
        hal.exposure_ms.max,
        hal.gain.min,
        hal.gain.max,
        format!("{:?}", hal.pattern).to_uppercase(),
        triggers.join(", ")
    ));
    lines
}

/// `count` frames streamed from `camera`, each printed as it came, then what the camera said.
fn stream(camera: &Tucsen, count: u32) -> Result<()> {
    let events = camera.subscribe();
    let (sink, frames) = contract::channel_sink();
    let began = Instant::now();
    camera.start(sink)?;
    let mut first = None;
    for _ in 0..count {
        let frame = frames
            .recv_timeout(Duration::from_secs(10))
            .map_err(|_| Error::timeout("no frame came in 10 s"))?;
        let came = began.elapsed();
        let meta = frame.meta();
        let first = *first.get_or_insert(meta.exposure_start);
        let at = |t: tetera_core::Timestamp| t.saturating_since(first).as_secs_f64() * 1e3;
        println!(
            "  frame {}: {} × {}, exposed from {:.1} to {:.1} ms, came {:.0} ms after the start, \
             {} dropped before it",
            meta.seq,
            frame.layout().width,
            frame.layout().height,
            at(meta.exposure_start),
            at(meta.exposure_end),
            came.as_secs_f64() * 1e3,
            meta.dropped_before
        );
    }
    Camera::stop(camera)?;
    let said: Vec<String> = events.try_iter().map(|e| format!("{e:?}")).collect();
    println!("The camera said: {}.", said.join(", "));
    Ok(())
}

/// What the camera did, unplugged while it streamed, as lines.
fn unplugged(frames: u32, u: &unplug::Unplugged) {
    let ms = |d: Duration| d.as_secs_f64() * 1e3;
    println!(
        "Streamed {frames} frames, then unplugged: {} frame(s) came after; from its last frame, \
         its device went in {:.0} ms and came back in {:.0} ms, from bus {} address {} to bus {} \
         address {}.",
        u.late,
        ms(u.gone),
        ms(u.back),
        u.before.bus,
        u.before.address,
        u.after.bus,
        u.after.address
    );
    println!(
        "Its stream stopped in {:.0} ms and it closed in {:.0} ms; the SDK restarted and it \
         opened {:.0} ms after its device came back, in {} {}; {frames} frames streamed again, \
         the first {:.0} ms after the start.",
        ms(u.stopped),
        ms(u.closed),
        ms(u.reopened),
        u.tries,
        if u.tries == 1 { "try" } else { "tries" },
        ms(u.first)
    );
}

/// One of the contract's checks.
type Check = fn(&dyn Camera);

/// `tetera-hal`'s contract for a camera, each of its checks on `camera`, said as it passes.
fn check(camera: &Tucsen) {
    let checks: [(&str, Check); 7] = [
        (
            "its capabilities are sound",
            contract::capabilities_are_sound,
        ),
        (
            "configurations round-trip",
            contract::configurations_round_trip,
        ),
        (
            "bad configurations are refused",
            contract::bad_configurations_are_refused,
        ),
        (
            "a snap is the configured frame",
            contract::a_snap_is_the_configured_frame,
        ),
        (
            "a stream runs in order and stops dead",
            contract::a_stream_runs_in_order_and_stops_dead,
        ),
        (
            "stopping a camera not streaming does nothing",
            contract::stopping_a_camera_not_streaming_does_nothing,
        ),
        (
            "a software trigger gives one frame each, if it has one",
            contract::a_software_trigger_gives_one_frame_each,
        ),
    ];
    for (name, check) in checks {
        check(camera);
        println!("  {name}: held");
    }
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut options = Options::parse(&args)?;
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    if options.smoke && options.replay.is_none() && !tetera_tucsen::tests_enabled() {
        println!("No camera asked for (TETERA_TUCSEN=1 asks): the crate's session played back.");
        options.replay = Some(crate_dir.join("tests/sessions/configured.jsonl"));
    }

    let mut recorder = None;
    let sdk: Arc<dyn Sdk> = if let Some(path) = &options.replay {
        let replay = Replay::load(path)?;
        let header = replay.header();
        println!(
            "Playing back `{}`: {}, recorded with kit {}.",
            path.display(),
            header.about,
            header.kit.as_deref().unwrap_or("unknown")
        );
        Arc::new(replay)
    } else {
        let profile = crate_dir.join("../../target/tucsen-cameras");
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
                    options.about(),
                    Vec::new(),
                ));
                recorder = Some(r.clone());
                r
            }
            None => kit,
        }
    };

    let began = Instant::now();
    let camera = Tucsen::open(sdk.clone(), 0)?;
    let took = began.elapsed();
    let settings = camera.settings();
    let offered = settings.iter().filter(|r| r.values.is_some()).count();
    let changed = settings.iter().filter(|r| r.changed()).count();
    println!(
        "Opened the {} in {} ms: {offered} settings read back as Tetera set them, {changed} \
         of them changed; {} not offered.",
        camera.model(),
        took.as_millis(),
        settings.len() - offered
    );
    for line in describe(&camera.capabilities()) {
        println!("{line}");
    }
    println!("Its settings:");
    for read in settings {
        println!("  {read}");
    }
    if options.configures() {
        let config = options.config(camera.config())?;
        println!(
            "Configured as mode {} at {} bits, {} ms, a gain of {}, {}; read back:",
            config.mode,
            config.bit_depth,
            config.exposure.as_secs_f64() * 1e3,
            config.gain,
            config
                .roi
                .map_or("the whole frame".to_string(), |r| format!(
                    "the ROI {} × {} at ({}, {})",
                    r.width, r.height, r.x, r.y
                ))
        );
        let done = camera.configure(&config)?;
        for read in &done.settings {
            println!("  {read}");
        }
        println!("  the ROI: {}", configure::text(&done.roi));
    }
    let camera = if options.unplug {
        let frames = options.frames.unwrap_or(UNPLUG_FRAMES);
        let live = options.replay.is_none();
        let (camera, u) = unplug::run(&sdk, camera, frames, || match live {
            true => device::detach(),
            false => Ok(()),
        })?;
        unplugged(frames, &u);
        camera
    } else {
        if let Some(count) = options.frames {
            println!("Streamed {count} frames:");
            stream(&camera, count)?;
        }
        camera
    };
    if options.contract {
        println!("The HAL's contract, each check on the camera:");
        check(&camera);
    }
    drop(camera);
    if let (Some(recorder), Some(path)) = (recorder, &options.record) {
        recorder.save(path)?;
        println!("The session is in `{}`.", path.display());
    }
    Ok(())
}
