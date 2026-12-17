//! The camera opened by Tetera's driver (P5.03a′): what it can do, read at open (P5.03a″), then
//! each setting it offers printed as the open found it and left it, and those it doesn't offer,
//! so nothing is left to what the SDK remembers.
//!
//! Run it with `cargo run --release -p tetera-tucsen --example cameras -- [options]`, the
//! camera attached to WSL and the kit under `~/sdk/tucam`, or where `TETERA_TUCSEN_SDK` says.
//! The SDK keeps its profile of the camera in `target/tucsen-cameras`.
//!
//! - `--record PATH`: the open's session, its calls and answers, written to `PATH`.
//! - `--replay PATH`: the session at `PATH` played back, without the camera.
//! - `--smoke`: on the camera with `TETERA_TUCSEN=1`; without it, the crate's session,
//!   `tests/sessions/opened.jsonl`, played back.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use tetera_core::{Error, Result};
use tetera_tucsen::capabilities::{Capabilities, MICHROME_20};
use tetera_tucsen::driver::Tucsen;
use tetera_tucsen::kit::Kit;
use tetera_tucsen::sdk::{self, Sdk};
use tetera_tucsen::session::{Recorder, Replay};

/// The example's options.
#[derive(Debug, Default)]
struct Options {
    record: Option<PathBuf>,
    replay: Option<PathBuf>,
    smoke: bool,
}

impl Options {
    fn parse(args: &[String]) -> Result<Options> {
        let mut options = Options::default();
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            let mut path = || {
                args.next()
                    .map(PathBuf::from)
                    .ok_or_else(|| Error::invalid_argument(format!("{arg} wants a path")))
            };
            match arg.as_str() {
                "--record" => options.record = Some(path()?),
                "--replay" => options.replay = Some(path()?),
                "--smoke" => options.smoke = true,
                other => {
                    return Err(Error::invalid_argument(format!(
                        "no option {other}: --record PATH, --replay PATH or --smoke"
                    )));
                }
            }
        }
        if options.record.is_some() && options.replay.is_some() {
            return Err(Error::invalid_argument(
                "a session is recorded on the camera, or played back, not both",
            ));
        }
        Ok(options)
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

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut options = Options::parse(&args)?;
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    if options.smoke && options.replay.is_none() && !tetera_tucsen::tests_enabled() {
        println!("No camera asked for (TETERA_TUCSEN=1 asks): the crate's session played back.");
        options.replay = Some(crate_dir.join("tests/sessions/opened.jsonl"));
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
                    "the camera opened",
                    Vec::new(),
                ));
                recorder = Some(r.clone());
                r
            }
            None => kit,
        }
    };

    let began = Instant::now();
    let camera = Tucsen::open(sdk, 0)?;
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
    for line in describe(camera.capabilities()) {
        println!("{line}");
    }
    println!("Its settings:");
    for read in settings {
        println!("  {read}");
    }
    drop(camera);
    if let (Some(recorder), Some(path)) = (recorder, &options.record) {
        recorder.save(path)?;
        println!("The session is in `{}`.", path.display());
    }
    Ok(())
}
