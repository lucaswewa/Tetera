//! The probe (P5.01b): the MIChrome 20 through USB/IP and Tucsen's Linux SDK, in one mode, at
//! one depth, raw or RGB, for a time; each frame copied out as a driver would, and the rate,
//! the intervals, the gaps and the broken frames printed, and logged to
//! `target/tucsen-probe/probe.log`.
//!
//! Run it with `cargo run --release -p tetera-tucsen --example probe -- [options]`, the camera
//! attached to WSL and the kit under `~/sdk/tucam`, or where `TETERA_TUCSEN_SDK` says:
//!
//! - `--mode 0|1|2`, `--bits 8|16`, `--rgb`, `--seconds S`, `--exposure MS`, `--frames N`: one
//!   run; mode 2, 8 bits, raw, 5 s and 1 ms unless said; `--frames` counts frames, not time.
//! - `--table`: each mode at 8 bits and then 16, raw, for `--seconds` each.
//! - `--field`: the checkerboard's edges in each mode, so a mode that crops is known.
//! - `--record PATH`: the run's session, its calls and answers, written to `PATH`
//!   (P5.03a); with `--frames`, as a replay waits for as many as were recorded.
//! - `--replay PATH`: the session at `PATH` played back, without the camera, with the options
//!   it was recorded with.
//! - `--smoke`: on the camera with `TETERA_TUCSEN=1`, one run of 5 s in mode 2; without it,
//!   the crate's session, `tests/sessions/probe.jsonl`, played back.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tetera_core::{Error, Result};
use tetera_tucsen::kit::Kit;
use tetera_tucsen::probe::{self, Field, MODES, Options, Report, SAME_FIELD, Settings};
use tetera_tucsen::sdk::{self, Sdk};
use tetera_tucsen::session::{Recorder, Replay};

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut options = Options::parse(&args)?;
    let crate_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    if options.smoke && options.replay.is_none() && !tetera_tucsen::tests_enabled() {
        println!("No camera asked for (TETERA_TUCSEN=1 asks): the crate's session played back.");
        options.replay = Some(crate_dir.join("tests/sessions/probe.jsonl"));
    }
    let out = crate_dir.join("../../target/tucsen-probe");
    std::fs::create_dir_all(&out)
        .map_err(|e| Error::internal(format!("{}: {e}", out.display())))?;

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
        let recorded = Options::parse(&header.args)?;
        options = Options {
            replay: options.replay.clone(),
            smoke: options.smoke,
            ..recorded
        };
        Arc::new(replay)
    } else {
        let dir = sdk::locate_from_env()?;
        let kit = Kit::shared(&dir, &out)?;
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
                    "the probe",
                    Options::recorded(&args),
                ));
                recorder = Some(r.clone());
                r
            }
            None => kit,
        }
    };
    let camera = sdk.open(0)?;
    for line in probe::describe(sdk.as_ref(), camera)? {
        println!("{line}");
    }

    let mut log = Log(out.join("probe.log"));
    if options.field {
        let fields = probe::field(sdk.as_ref(), camera, options.settings.exposure_ms)?;
        for line in compare(&fields) {
            log.line(&line)?;
        }
    } else {
        let runs: Vec<Settings> = if options.table {
            MODES
                .iter()
                .flat_map(|&mode| {
                    [8, 16].map(|bits| Settings {
                        mode,
                        bits,
                        ..options.settings
                    })
                })
                .collect()
        } else {
            vec![options.settings]
        };
        for run in runs {
            let report: Report = probe::run(sdk.as_ref(), camera, &run)?;
            log.line(&report.to_string())?;
        }
    }
    sdk.close(camera)?;
    if let (Some(recorder), Some(path)) = (recorder, &options.record) {
        recorder.save(path)?;
        println!("The session is in `{}`.", path.display());
    }
    Ok(())
}

/// Each mode's edges, and whether it sees mode 0's field.
fn compare(fields: &[Field]) -> Vec<String> {
    let Some(first) = fields.first() else {
        return Vec::new();
    };
    let list = |lines: &[Vec<f64>]| {
        lines
            .iter()
            .map(|edges| {
                let at: Vec<String> = edges.iter().map(|x| format!("{x:.4}")).collect();
                format!("[{}]", at.join(" "))
            })
            .collect::<Vec<_>>()
            .join(" ")
    };
    fields
        .iter()
        .map(|f| {
            let verdict = match f.shift(first) {
                Some(d) if d < SAME_FIELD => {
                    format!("mode 0's field, its edges {:.2}% from mode 0's", 100.0 * d)
                }
                Some(d) => format!(
                    "not mode 0's field: its edges {:.1}% from mode 0's",
                    100.0 * d
                ),
                None => "no edges to compare: is the checkerboard under the objective?".to_string(),
            };
            format!(
                "mode {} ({} × {}): edges across {}; down {}: {verdict}",
                f.mode,
                f.size.0,
                f.size.1,
                list(&f.across),
                list(&f.down)
            )
        })
        .collect()
}

/// The probe's log: each line printed, and appended to its file.
struct Log(PathBuf);

impl Log {
    fn line(&mut self, line: &str) -> Result<()> {
        println!("{line}");
        let when = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.0)
            .and_then(|mut f| writeln!(f, "{when}\t{line}"))
            .map_err(|e| Error::internal(format!("{}: {e}", self.0.display())))
    }
}
