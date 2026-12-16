//! The probe (P5.01b): the MIChrome 20 through USB/IP and Tucsen's Linux SDK, in one mode, at
//! one depth, raw or RGB, for a time; each frame copied out as a driver would, and the rate,
//! the intervals, the gaps and the broken frames printed, and logged to
//! `target/tucsen-probe/probe.log`.
//!
//! Run it with `cargo run --release -p tetera-tucsen --example probe -- [options]`, the camera
//! attached to WSL and `TETERA_TUCSEN_SDK` naming the kit's `sdk` folder:
//!
//! - `--mode 0|1|2`, `--bits 8|16`, `--rgb`, `--seconds S`, `--exposure MS`: one run; mode 2,
//!   8 bits, raw, 5 s and 1 ms unless said.
//! - `--table`: each mode at 8 bits and then 16, raw, for `--seconds` each.
//! - `--field`: the checkerboard's edges in each mode, so a mode that crops is known.
//! - `--smoke`: one run of 5 s in mode 2, only with `TETERA_TUCSEN=1`; skipped otherwise.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tetera_core::{Error, Result};
use tetera_tucsen::probe::{self, Field, MODES, Report, SAME_FIELD, Settings};
use tetera_tucsen::sdk::{self, Device, Format, Sdk, info};

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |flag: &str| args.iter().any(|a| a == flag);
    let value = |flag: &str| -> Result<Option<f64>> {
        let Some(at) = args.iter().position(|a| a == flag) else {
            return Ok(None);
        };
        let text = args.get(at + 1).map(String::as_str).unwrap_or("");
        text.parse()
            .map(Some)
            .map_err(|_| Error::invalid_argument(format!("`{flag}` wants a number, not `{text}`")))
    };
    if has("--smoke") && !tetera_tucsen::tests_enabled() {
        println!("The probe needs the camera: skipped. Set TETERA_TUCSEN=1 to run it.");
        return Ok(());
    }
    let mut settings = Settings::default();
    if let Some(mode) = value("--mode")? {
        settings.mode = mode as i32;
    }
    if let Some(bits) = value("--bits")? {
        settings.bits = bits as u8;
    }
    if has("--rgb") {
        settings.format = Format::Rgb888;
    }
    if let Some(seconds) = value("--seconds")? {
        settings.duration = Duration::from_secs_f64(seconds);
    }
    if let Some(ms) = value("--exposure")? {
        settings.exposure_ms = ms;
    }

    let out = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/tucsen-probe");
    std::fs::create_dir_all(&out)
        .map_err(|e| Error::internal(format!("{}: {e}", out.display())))?;
    let dir = sdk::sdk_dir(std::env::var_os(sdk::SDK_VAR))?;
    let sdk = Sdk::load(&dir, &out)?;
    println!(
        "The SDK, from {}, found {} camera(s).",
        dir.display(),
        sdk.cameras()
    );
    let mut device = sdk.open(0)?;
    describe(&mut device)?;

    let mut log = Log(out.join("probe.log"));
    if has("--field") {
        let fields = probe::field(&mut device, settings.exposure_ms)?;
        for line in compare(&fields) {
            log.line(&line)?;
        }
        return Ok(());
    }
    let runs: Vec<Settings> = if has("--table") {
        MODES
            .iter()
            .flat_map(|&mode| {
                [8, 16].map(|bits| Settings {
                    mode,
                    bits,
                    ..settings
                })
            })
            .collect()
    } else {
        vec![settings]
    };
    for run in runs {
        let report: Report = probe::run(&mut device, &run)?;
        log.line(&report.to_string())?;
    }
    Ok(())
}

/// Prints what the SDK says of the camera.
fn describe(device: &mut Device<'_>) -> Result<()> {
    let (bus, _) = device.info(info::BUS)?;
    let (vendor, _) = device.info(info::VENDOR)?;
    let (product, _) = device.info(info::PRODUCT)?;
    let (api, api_text) = device.info(info::VERSION_API)?;
    let modes = device.capability_range(sdk::capability::RESOLUTION)?;
    let exposure = device.property_range(sdk::property::EXPOSURE_MS)?;
    println!(
        "The camera: {vendor:04x}:{product:04x} on a bus of {bus:#x}; the SDK's version {api} \
         `{api_text}`; modes {} to {}; exposure {:.4} to {:.0} ms.",
        modes.min, modes.max, exposure.min, exposure.max
    );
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
