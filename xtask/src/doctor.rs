//! `cargo xtask doctor`: whether this machine has what the build and the gates need.
//! Required tools fail the check when missing; tools a later phase needs are reported only.

use crate::exec;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use tetera_tucsen::device::{self, Access};
use tetera_tucsen::sdk;

/// Whether a check's subject is needed now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Need {
    /// Needed now: missing fails the doctor.
    Now,
    /// Needed from a later phase, which this names.
    From(&'static str),
}

/// How a check came out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Present and as expected.
    Ok,
    /// Present, but worth a look.
    Warn,
    /// Not there.
    Missing,
}

/// One line of the doctor's report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    /// What was checked.
    pub name: &'static str,
    /// How it came out.
    pub status: Status,
    /// What was found, or what to do.
    pub detail: String,
    /// When it is needed.
    pub need: Need,
}

/// Runs every check for the workspace at `root`, prints the report, and returns whether
/// everything needed now is there.
pub fn run(root: &Path) -> Result<bool, String> {
    let checks = checks(root);
    for c in &checks {
        let status = match c.status {
            Status::Ok => "ok",
            Status::Warn => "warn",
            Status::Missing => "MISSING",
        };
        let need = match c.need {
            Need::Now => String::new(),
            Need::From(when) => format!(" (needed {when})"),
        };
        println!("  {status:<8} {:<16} {}{need}", c.name, c.detail);
    }
    let ok = passes(&checks);
    println!(
        "\n{}",
        if ok {
            "Everything needed now is here."
        } else {
            "Something needed now is missing."
        }
    );
    Ok(ok)
}

/// Whether nothing needed now is missing.
pub fn passes(checks: &[Check]) -> bool {
    !checks
        .iter()
        .any(|c| c.need == Need::Now && c.status == Status::Missing)
}

fn checks(root: &Path) -> Vec<Check> {
    let run = |program: &str, args: &[&str]| exec::output(program, args, Some(root));
    let first_line = |s: String| s.lines().next().unwrap_or_default().to_string();
    let tool = |name: &'static str, program: &str, args: &[&str], need: Need| -> Check {
        match run(program, args) {
            Some(out) => Check {
                name,
                status: Status::Ok,
                detail: first_line(out),
                need,
            },
            None => Check {
                name,
                status: Status::Missing,
                detail: format!("`{program}` isn't there"),
                need,
            },
        }
    };

    let mut out = Vec::new();
    let wanted = std::fs::read_to_string(root.join("rust-toolchain.toml"))
        .ok()
        .and_then(|t| toolchain_channel(&t));
    out.push(rustc_check(run("rustc", &["--version"]), wanted));
    out.push(tool("rustfmt", "cargo", &["fmt", "--version"], Need::Now));
    out.push(tool("clippy", "cargo", &["clippy", "--version"], Need::Now));
    out.push(tool("clang", "clang", &["--version"], Need::Now));
    out.push(tool("mold", "mold", &["--version"], Need::Now));
    // libjpeg-turbo is built from source, with its SIMD code (P1.05b).
    out.push(tool("cmake", "cmake", &["--version"], Need::Now));
    out.push(tool("nasm", "nasm", &["-v"], Need::Now));
    out.push(tool(
        "cargo-deny",
        "cargo",
        &["deny", "--version"],
        Need::Now,
    ));
    out.push(tool(
        "cargo-mutants",
        "cargo",
        &["mutants", "--version"],
        Need::Now,
    ));
    out.push(tool("taskset", "taskset", &["--version"], Need::Now));

    let name = run("git", &["config", "user.name"]).unwrap_or_default();
    let email = run("git", &["config", "user.email"]).unwrap_or_default();
    out.push(identity_check(&name, &email));
    out.push(match run("git", &["config", "core.autocrlf"]).as_deref() {
        Some("true") => warn(
            "core.autocrlf",
            "true: it writes CRLF; set it to input".into(),
            Need::Now,
        ),
        Some(v) => ok("core.autocrlf", v.to_string()),
        None => ok("core.autocrlf", "unset".to_string()),
    });
    out.push(if root.starts_with("/mnt/") {
        warn(
            "location",
            format!(
                "{} is on a Windows drive: builds are slow; clone into WSL",
                root.display()
            ),
            Need::Now,
        )
    } else {
        ok("location", root.display().to_string())
    });

    out.push(disk_check(
        run("df", &["-Pk", "."]).and_then(|s| df_available_kb(&s)),
    ));
    let cpus = std::thread::available_parallelism().map_or(1, |n| n.get());
    let mem_kb = std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|s| meminfo_total_kb(&s));
    out.push(memory_check(mem_kb, cpus));

    let gpu = ["--query-gpu=name,driver_version", "--format=csv,noheader"];
    out.push(tool(
        "nvidia-smi",
        "nvidia-smi",
        &gpu,
        Need::From("from P1.04"),
    ));
    out.push(gpu_clock_check(
        run(
            "nvidia-smi",
            &[crate::soak::CLOCKS_QUERY, "--format=csv,noheader,nounits"],
        )
        .as_deref(),
        last_soak_clocks(&root.join("target/soak")).as_deref(),
    ));
    out.push(tool(
        "nvcc",
        "nvcc",
        &["--version"],
        Need::From("from P1.04"),
    ));
    out.push(node_check(run("node", &["--version"])));
    out.push(tool("npm", "npm", &["--version"], Need::Now));
    let browsers =
        std::fs::read_to_string(root.join("web/node_modules/playwright-core/browsers.json")).ok();
    let folder = browsers_folder(
        std::env::var_os("PLAYWRIGHT_BROWSERS_PATH"),
        std::env::var_os("HOME"),
    );
    for browser in [CHROMIUM, FIREFOX] {
        out.push(browser_check(browser, browsers.as_deref(), &folder));
    }
    out.push(tool("uv", "uv", &["--version"], Need::Now));
    out.extend(camera_checks(&Places {
        sys: Path::new(device::SYS),
        dev: Path::new(device::DEV),
        sdk_var: std::env::var_os(sdk::SDK_VAR),
        home: std::env::var_os("HOME").map(PathBuf::from),
        config: Path::new(sdk::CONFIG),
        ids: (sdk::VENDOR, sdk::MICHROME_20),
    }));
    out
}

/// When the camera's checks are needed: on the instrument, not to build.
const INSTRUMENT: Need = Need::From("on the instrument");

/// Where the camera's checks look, so tests can make up their own.
pub struct Places<'a> {
    /// `/sys/bus/usb/devices`.
    pub sys: &'a Path,
    /// `/dev/bus/usb`.
    pub dev: &'a Path,
    /// `TETERA_TUCSEN_SDK`'s value.
    pub sdk_var: Option<OsString>,
    /// The user's home.
    pub home: Option<PathBuf>,
    /// The SDK's configuration, `/etc/tucam/tuusb.conf`.
    pub config: &'a Path,
    /// The camera's USB ids.
    pub ids: (u16, u16),
}

/// The camera attached to WSL, its device open to this user, Tucsen's SDK and its configuration
/// (P5.01c, ADR-0045): each needed on the instrument only, and each saying what to do.
pub fn camera_checks(places: &Places<'_>) -> Vec<Check> {
    let (vendor, product) = places.ids;
    let mut out = Vec::new();
    let found = device::find(places.sys, places.dev, vendor, product);
    match found.first() {
        None => out.push(missing(
            "camera",
            &format!(
                "no {vendor:04x}:{product:04x} in WSL: attach it from Windows, `usbipd attach --wsl \
                 --hardware-id {vendor:04x}:{product:04x}`, as the logon task in packaging/windows \
                 does by itself"
            ),
            INSTRUMENT,
        )),
        Some(camera) => {
            let what = format!(
                "{} ({vendor:04x}:{product:04x}) on bus {}, device {}",
                camera.product.as_deref().unwrap_or("the camera"),
                camera.bus,
                camera.address
            );
            out.push(match camera.speed_mbps {
                Some(speed) if speed < 5000 => warn(
                    "camera",
                    format!("{what}, at {speed} Mb/s: plug it into a USB 3 socket"),
                    INSTRUMENT,
                ),
                speed => ok(
                    "camera",
                    format!("{what}, at {} Mb/s", speed.map_or("?".into(), |s| s.to_string())),
                ),
            });
            let node = camera.node.display();
            let rule = "install packaging/wsl/99-tetera-tucsen.rules with sudo, and be in \
                        `plugdev` (packaging/wsl/README.md)";
            out.push(match device::access(&camera.node) {
                Access::Open => ok("camera device", format!("{node}, open to this user")),
                Access::Denied => missing(
                    "camera device",
                    &format!("{node} isn't open to this user: {rule}"),
                    INSTRUMENT,
                ),
                Access::Missing => missing(
                    "camera device",
                    &format!("{node} isn't there: {rule}"),
                    INSTRUMENT,
                ),
                Access::Failed(why) => missing(
                    "camera device",
                    &format!("{node} doesn't open ({why}): {rule}"),
                    INSTRUMENT,
                ),
            });
        }
    }
    out.push(
        match sdk::locate(places.sdk_var.clone(), places.home.as_deref()) {
            Ok(dir) => ok(
                "tucsen sdk",
                format!(
                    "{}, version {}",
                    dir.display(),
                    sdk::version(&dir).as_deref().unwrap_or("unread")
                ),
            ),
            Err(e) => missing("tucsen sdk", e.message(), INSTRUMENT),
        },
    );
    out.push(match sdk::check_config(places.config, vendor, product) {
        Ok(()) => ok(
            "tuusb.conf",
            format!(
                "{} lists {vendor:04x}:{product:04x}",
                places.config.display()
            ),
        ),
        Err(e) => missing("tuusb.conf", e.message(), INSTRUMENT),
    });
    out
}

/// The free disk space the checkpoint gate wants, in GB.
pub const MIN_FREE_GB: u64 = 40;

/// Less memory than this, in GB, is worth a warning.
pub const LOW_MEMORY_GB: f64 = 8.0;

/// The check of `rustc --version`'s output against the channel `rust-toolchain.toml` pins.
pub fn rustc_check(found: Option<String>, wanted: Option<String>) -> Check {
    match (found, wanted) {
        (Some(v), Some(w)) if v.starts_with(&format!("rustc {w} ")) => ok("rustc", v),
        (Some(v), Some(w)) => warn(
            "rustc",
            format!("{v}, but rust-toolchain.toml pins {w}"),
            Need::Now,
        ),
        (Some(v), None) => warn(
            "rustc",
            format!("{v}; rust-toolchain.toml has no channel"),
            Need::Now,
        ),
        (None, _) => missing(
            "rustc",
            "install rustup: docs/setup/toolchain.md",
            Need::Now,
        ),
    }
}

/// The check of git's `user.name` and `user.email`: both must be set.
pub fn identity_check(name: &str, email: &str) -> Check {
    if name.is_empty() || email.is_empty() {
        missing("git identity", "set user.name and user.email", Need::Now)
    } else {
        ok("git identity", format!("{name} <{email}>"))
    }
}

/// The check of the free disk space, given in kilobytes.
pub fn disk_check(free_kb: Option<u64>) -> Check {
    match free_kb.map(|kb| kb / 1_048_576) {
        Some(gb) if gb >= MIN_FREE_GB => ok("disk", format!("{gb} GB free")),
        Some(gb) => warn(
            "disk",
            format!("{gb} GB free; the checkpoint gate wants {MIN_FREE_GB}"),
            Need::Now,
        ),
        None => warn("disk", "df gave nothing readable".into(), Need::Now),
    }
}

/// The check of the memory, given in kilobytes, with the build jobs it suggests.
pub fn memory_check(total_kb: Option<u64>, cpus: usize) -> Check {
    let Some(kb) = total_kb else {
        return warn("memory", "/proc/meminfo isn't readable".into(), Need::Now);
    };
    let gb = kb as f64 / 1_048_576.0;
    let detail = format!(
        "{gb:.1} GB, {cpus} CPUs; suggested CARGO_BUILD_JOBS={}",
        suggested_jobs(gb, cpus)
    );
    if gb < LOW_MEMORY_GB {
        warn("memory", detail, Need::Now)
    } else {
        ok("memory", detail)
    }
}

/// The check of `node --version`'s output: the app, in `web/`, needs 24 or newer (P4.01a).
pub fn node_check(found: Option<String>) -> Check {
    let need = Need::Now;
    match found {
        Some(v) if node_major(&v).is_some_and(|m| m >= 24) => ok("node", v).needed(need),
        Some(v) => warn("node", format!("{v}; the app needs 24 or newer"), need),
        None => missing("node", "install Node 24 LTS", need),
    }
}

/// Where Playwright keeps its browsers: `PLAYWRIGHT_BROWSERS_PATH`, given as `set`, or its
/// cache in the `home` folder.
pub fn browsers_folder(
    set: Option<std::ffi::OsString>,
    home: Option<std::ffi::OsString>,
) -> std::path::PathBuf {
    match set {
        Some(path) => path.into(),
        None => std::path::PathBuf::from(home.unwrap_or_default()).join(".cache/ms-playwright"),
    }
}

/// A browser of Playwright's that the app's tests run in: its name, the builds `browsers.json`
/// names for it, each with its folder's prefix, and what it is for.
#[derive(Debug, Clone, Copy)]
pub struct Browser {
    /// Its name, in the doctor's list and to `npx playwright install`.
    pub name: &'static str,
    /// Each build it needs: its name in `browsers.json`, and its folder's prefix.
    pub builds: &'static [(&'static str, &'static str)],
    /// What it is for.
    pub purpose: &'static str,
}

/// Chromium, the browser and its headless shell, for the specs and the workflows (P4.01b).
pub const CHROMIUM: Browser = Browser {
    name: "chromium",
    builds: &[
        ("chromium", "chromium-"),
        ("chromium-headless-shell", "chromium_headless_shell-"),
    ],
    purpose: "for the app's specs",
};

/// Firefox, for the main workflows in it, which G3 runs (P4.12a′).
pub const FIREFOX: Browser = Browser {
    name: "firefox",
    builds: &[("firefox", "firefox-")],
    purpose: "for the workflows in Firefox",
};

/// The check of one of Playwright's browsers (P4.01b, P4.12a′): each build the installed
/// Playwright's `browsers.json` asks for, installed whole in `folder`.
pub fn browser_check(browser: Browser, browsers: Option<&str>, folder: &Path) -> Check {
    let Some(text) = browsers else {
        return warn(
            browser.name,
            "Playwright isn't installed yet: `npm ci` in web/".to_string(),
            Need::Now,
        );
    };
    let revision = |name: &str| -> Option<String> {
        let json: serde_json::Value = serde_json::from_str(text).ok()?;
        json["browsers"]
            .as_array()?
            .iter()
            .find(|b| b["name"] == name)?["revision"]
            .as_str()
            .map(str::to_string)
    };
    let Some(builds) = browser
        .builds
        .iter()
        .map(|(name, prefix)| revision(name).map(|r| format!("{prefix}{r}")))
        .collect::<Option<Vec<_>>>()
    else {
        return warn(
            browser.name,
            format!("Playwright's browsers.json names no {}", browser.name),
            Need::Now,
        );
    };
    // The browser's own build, the first, is the one named.
    let build = &builds[0][browser.builds[0].1.len()..];
    let whole = |dir: &String| folder.join(dir).join("INSTALLATION_COMPLETE").is_file();
    if builds.iter().all(whole) {
        ok(browser.name, format!("build {build}, {}", browser.purpose))
    } else {
        Check {
            name: browser.name,
            status: Status::Missing,
            detail: format!(
                "build {build} isn't installed: `npx playwright install {}` in web/",
                browser.name
            ),
            need: Need::Now,
        }
    }
}

/// The newest soak's GPU clocks under its load, as it kept them in `soaks`, the soaks' folder.
fn last_soak_clocks(soaks: &Path) -> Option<String> {
    let newest = std::fs::read_dir(soaks)
        .ok()?
        .flatten()
        .map(|e| e.path().join(crate::soak::GPU_JSON))
        .filter(|p| p.is_file())
        .max()?;
    std::fs::read_to_string(newest).ok()
}

/// The GPU's clocks: `now`, `nvidia-smi`'s answer to the soak's query, and under the last
/// soak's load, `last`, its `gpu.json` (P5.06b). Reported, not changed: Windows' power settings
/// are the owner's (Q106). A warning when the graphics clock's median under load was under half
/// its most.
pub fn gpu_clock_check(now: Option<&str>, last: Option<&str>) -> Check {
    const NAME: &str = "gpu clock";
    const NEED: Need = Need::From("from P5.06b");
    let Some(now) = now.and_then(crate::soak::Clocks::parse) else {
        return missing(NAME, "`nvidia-smi` gave no clocks", NEED);
    };
    let mut detail = format!(
        "{:.0} of {:.0} MHz now, {}",
        now.graphics, now.graphics_max, now.state
    );
    let last: Option<serde_json::Value> = last.and_then(|t| serde_json::from_str(t).ok());
    let number = |v: &serde_json::Value, key: &str| v[key].as_f64();
    let under = last.as_ref().and_then(|v| {
        Some((
            v["soak"].as_str().unwrap_or("?").to_string(),
            v["camera"].as_bool() == Some(true),
            number(v, "graphics_mhz")?,
            number(v, "graphics_max_mhz")?,
            number(v, "memory_mhz")?,
            number(v, "memory_max_mhz")?,
            v["states"].as_str().unwrap_or("").to_string(),
        ))
    });
    let Some((soak, camera, graphics, most, memory, memory_most, states)) = under else {
        detail += "; no soak has said it under load: `cargo xtask soak`";
        return ok(NAME, detail).needed(NEED);
    };
    detail += &format!(
        "; under the {}soak of {soak}'s load a median {graphics:.0} of {most:.0}, the memory's \
         {memory:.0} of {memory_most:.0}, {states}",
        if camera { "camera's " } else { "" }
    );
    if graphics < most / 2.0 {
        detail += ": the driver keeps it low between bursts, as Windows' power settings, the \
                   owner's, say (Q106)";
        warn(NAME, detail, NEED)
    } else {
        ok(NAME, detail).needed(NEED)
    }
}

fn ok(name: &'static str, detail: String) -> Check {
    Check {
        name,
        status: Status::Ok,
        detail,
        need: Need::Now,
    }
}

fn warn(name: &'static str, detail: String, need: Need) -> Check {
    Check {
        name,
        status: Status::Warn,
        detail,
        need,
    }
}

fn missing(name: &'static str, detail: &str, need: Need) -> Check {
    Check {
        name,
        status: Status::Missing,
        detail: detail.to_string(),
        need,
    }
}

impl Check {
    fn needed(mut self, need: Need) -> Self {
        self.need = need;
        self
    }
}

/// The `channel` that a `rust-toolchain.toml` pins.
pub fn toolchain_channel(text: &str) -> Option<String> {
    text.lines()
        .filter_map(|l| l.trim().strip_prefix("channel"))
        .filter_map(|rest| rest.trim().strip_prefix('='))
        .map(|v| v.trim().trim_matches('"').to_string())
        .next()
}

/// The available kilobytes in `df -Pk`'s output.
pub fn df_available_kb(text: &str) -> Option<u64> {
    text.lines().nth(1)?.split_whitespace().nth(3)?.parse().ok()
}

/// `MemTotal` in kilobytes, from `/proc/meminfo`.
pub fn meminfo_total_kb(text: &str) -> Option<u64> {
    text.lines()
        .find_map(|l| l.strip_prefix("MemTotal:"))?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

/// Build jobs that fit in `mem_gb`, at about 1.5 GB a job, and no more than `cpus`.
pub fn suggested_jobs(mem_gb: f64, cpus: usize) -> usize {
    ((mem_gb / 1.5) as usize).clamp(1, cpus.max(1))
}

/// The major version in `node --version`'s output, such as 24 from `v24.11.0`.
pub fn node_major(version: &str) -> Option<u32> {
    version
        .trim()
        .trim_start_matches('v')
        .split('.')
        .next()?
        .parse()
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pinned_channel_is_read() {
        let text = "[toolchain]\n# a comment\nchannel = \"1.98.1\"\ncomponents = [\"rustfmt\"]\n";
        assert_eq!(toolchain_channel(text).as_deref(), Some("1.98.1"));
        assert_eq!(toolchain_channel("[toolchain]\n"), None);
    }

    #[test]
    fn disk_and_memory_are_read_from_df_and_meminfo() {
        let df = "Filesystem     1024-blocks      Used Available Capacity Mounted on\n/dev/sdd 1055762868 5452184 996594300 1% /\n";
        assert_eq!(df_available_kb(df), Some(996_594_300));
        assert_eq!(df_available_kb("garbage"), None);
        let meminfo = "MemTotal:       11963340 kB\nMemFree:         9000000 kB\n";
        assert_eq!(meminfo_total_kb(meminfo), Some(11_963_340));
    }

    #[test]
    fn build_jobs_fit_memory_and_cpus() {
        assert_eq!(suggested_jobs(11.4, 16), 7);
        assert_eq!(suggested_jobs(64.0, 16), 16);
        assert_eq!(suggested_jobs(1.0, 16), 1);
    }

    #[test]
    fn node_versions_are_read() {
        assert_eq!(node_major("v24.11.0"), Some(24));
        assert_eq!(node_major("v18.19.1\n"), Some(18));
        assert_eq!(node_major("node"), None);
    }

    #[test]
    fn rustc_must_be_the_pinned_version() {
        let pinned = Some("1.98.1".to_string());
        let found = |v: &str| Some(v.to_string());
        assert_eq!(
            rustc_check(found("rustc 1.98.1 (48a229cea 2026-09-01)"), pinned.clone()).status,
            Status::Ok
        );
        let other = rustc_check(found("rustc 1.98.10 (x)"), pinned.clone());
        assert_eq!(other.status, Status::Warn);
        assert!(other.detail.contains("pins 1.98.1"));
        assert_eq!(
            rustc_check(found("rustc 1.98.1 (x)"), None).status,
            Status::Warn
        );
        assert_eq!(rustc_check(None, pinned).status, Status::Missing);
    }

    #[test]
    fn a_git_identity_needs_a_name_and_an_email() {
        assert_eq!(
            identity_check("Lucas", "l@example.invalid").status,
            Status::Ok
        );
        assert_eq!(identity_check("Lucas", "").status, Status::Missing);
        assert_eq!(
            identity_check("", "l@example.invalid").status,
            Status::Missing
        );
    }

    #[test]
    fn the_gpus_clock_is_said_now_and_under_the_last_soaks_load() {
        let now = Some("210, 2100, 405, 10501, P8\n");
        let c = gpu_clock_check(None, None);
        assert_eq!(
            (c.status, c.need),
            (Status::Missing, Need::From("from P5.06b"))
        );
        let c = gpu_clock_check(now, None);
        assert_eq!(c.status, Status::Ok);
        assert!(
            c.detail.starts_with("210 of 2100 MHz now, P8; no soak"),
            "{}",
            c.detail
        );
        // Under the camera's load, a median under half its most: a warning, nothing changed.
        let low = r#"{"soak":"20261220-120000","camera":true,"samples":360,"graphics_mhz":780.0,
            "graphics_max_mhz":2100.0,"memory_mhz":810.0,"memory_max_mhz":10501.0,
            "states":"P2 61 %, P5 39 %"}"#;
        let c = gpu_clock_check(now, Some(low));
        assert_eq!(c.status, Status::Warn, "{}", c.detail);
        assert!(
            c.detail.contains(
                "under the camera's soak of 20261220-120000's load a median 780 of 2100, the \
                 memory's 810 of 10501, P2 61 %, P5 39 %"
            ) && c.detail.contains("Q106"),
            "{}",
            c.detail
        );
        // At half its most or more: as it should be.
        let high = low
            .replace("780.0", "1050.0")
            .replace(r#""camera":true"#, r#""camera":false"#);
        let c = gpu_clock_check(now, Some(&high));
        assert_eq!(c.status, Status::Ok, "{}", c.detail);
        assert!(c.detail.contains("under the soak of"), "{}", c.detail);
        // A record it can't read is no record.
        let c = gpu_clock_check(now, Some("{"));
        assert!(c.detail.contains("no soak"), "{}", c.detail);
    }

    #[test]
    fn the_newest_soaks_clocks_are_read() {
        let soaks = std::env::temp_dir().join(format!("xtask-doctor-soaks-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&soaks);
        assert_eq!(last_soak_clocks(&soaks), None, "no folder");
        for (stamp, text) in [("20261219-100000", "old"), ("20261220-090000", "new")] {
            std::fs::create_dir_all(soaks.join(stamp)).unwrap();
            std::fs::write(soaks.join(stamp).join(crate::soak::GPU_JSON), text).unwrap();
        }
        // A later soak that kept none, as one that never sampled.
        std::fs::create_dir_all(soaks.join("20261221-000000")).unwrap();
        assert_eq!(last_soak_clocks(&soaks).as_deref(), Some("new"));
        let _ = std::fs::remove_dir_all(&soaks);
    }

    #[test]
    fn the_checkpoint_wants_forty_gigabytes_free() {
        let gb = |n: u64| Some(n * 1_048_576);
        let plenty = disk_check(gb(947));
        assert_eq!(
            (plenty.status, plenty.detail.as_str()),
            (Status::Ok, "947 GB free")
        );
        assert_eq!(disk_check(gb(MIN_FREE_GB)).status, Status::Ok);
        assert_eq!(disk_check(gb(MIN_FREE_GB - 1)).status, Status::Warn);
        assert_eq!(disk_check(None).status, Status::Warn);
    }

    #[test]
    fn little_memory_is_worth_a_warning() {
        let enough = memory_check(Some(12_268_000), 16);
        assert_eq!(enough.status, Status::Ok);
        assert_eq!(
            enough.detail,
            "11.7 GB, 16 CPUs; suggested CARGO_BUILD_JOBS=7"
        );
        assert_eq!(memory_check(Some(8 * 1_048_576), 16).status, Status::Ok);
        assert_eq!(
            memory_check(Some(8 * 1_048_576 - 1), 16).status,
            Status::Warn
        );
        assert_eq!(memory_check(None, 16).status, Status::Warn);
    }

    #[test]
    fn playwrights_chromium_is_the_build_its_browsers_json_names() {
        let folder = std::env::temp_dir().join(format!("xtask-chromium-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        // The two builds differ here, so one can't be taken for the other.
        let browsers = r#"{"browsers": [
            {"name": "chromium-headless-shell", "revision": "1247"},
            {"name": "chromium", "revision": "1248"},
            {"name": "firefox", "revision": "1555"}]}"#;
        let missing = browser_check(CHROMIUM, Some(browsers), &folder);
        assert_eq!(missing.status, Status::Missing);
        assert!(missing.detail.contains("build 1248"), "{}", missing.detail);
        assert!(!passes(&[missing]), "needed now");
        for dir in ["chromium-1248", "chromium_headless_shell-1247"] {
            std::fs::create_dir_all(folder.join(dir)).unwrap();
        }
        assert_eq!(
            browser_check(CHROMIUM, Some(browsers), &folder).status,
            Status::Missing,
            "a folder without its marker is a download cut short"
        );
        std::fs::write(folder.join("chromium-1248/INSTALLATION_COMPLETE"), "").unwrap();
        assert_eq!(
            browser_check(CHROMIUM, Some(browsers), &folder).status,
            Status::Missing,
            "the browser without its headless shell"
        );
        std::fs::write(
            folder.join("chromium_headless_shell-1247/INSTALLATION_COMPLETE"),
            "",
        )
        .unwrap();
        let found = browser_check(CHROMIUM, Some(browsers), &folder);
        assert_eq!(
            (found.status, found.detail.as_str()),
            (Status::Ok, "build 1248, for the app's specs")
        );
        let other = browsers.replace("1247", "1250");
        assert_eq!(
            browser_check(CHROMIUM, Some(&other), &folder).status,
            Status::Missing,
            "another build"
        );
        assert_eq!(
            browser_check(CHROMIUM, None, &folder).status,
            Status::Warn,
            "npm ci not yet run"
        );
        assert_eq!(
            browser_check(CHROMIUM, Some("{}"), &folder).status,
            Status::Warn
        );
        assert_eq!(
            browsers_folder(Some("/opt/pw".into()), Some("/home/u".into())),
            std::path::PathBuf::from("/opt/pw")
        );
        assert_eq!(
            browsers_folder(None, Some("/home/u".into())),
            std::path::PathBuf::from("/home/u/.cache/ms-playwright")
        );
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn playwrights_firefox_is_its_build_installed_whole_beside_chromium() {
        let folder = std::env::temp_dir().join(format!("xtask-firefox-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let browsers = r#"{"browsers": [
            {"name": "chromium", "revision": "1248"},
            {"name": "chromium-headless-shell", "revision": "1248"},
            {"name": "firefox", "revision": "1555"}]}"#;
        // Chromium installed whole says nothing of Firefox.
        for dir in ["chromium-1248", "chromium_headless_shell-1248"] {
            std::fs::create_dir_all(folder.join(dir)).unwrap();
            std::fs::write(folder.join(dir).join("INSTALLATION_COMPLETE"), "").unwrap();
        }
        assert_eq!(
            browser_check(CHROMIUM, Some(browsers), &folder).status,
            Status::Ok
        );
        let missing = browser_check(FIREFOX, Some(browsers), &folder);
        assert_eq!(
            (missing.name, missing.status, missing.detail.as_str()),
            (
                "firefox",
                Status::Missing,
                "build 1555 isn't installed: `npx playwright install firefox` in web/"
            )
        );
        assert!(
            !passes(&[missing]),
            "needed now: G3 runs the workflows in it"
        );
        // Renamed, as the folder of another build, it isn't the one asked for.
        std::fs::create_dir_all(folder.join("firefox-1554")).unwrap();
        std::fs::write(folder.join("firefox-1554/INSTALLATION_COMPLETE"), "").unwrap();
        assert_eq!(
            browser_check(FIREFOX, Some(browsers), &folder).status,
            Status::Missing
        );
        std::fs::create_dir_all(folder.join("firefox-1555")).unwrap();
        assert_eq!(
            browser_check(FIREFOX, Some(browsers), &folder).status,
            Status::Missing,
            "a folder without its marker is a download cut short"
        );
        std::fs::write(folder.join("firefox-1555/INSTALLATION_COMPLETE"), "").unwrap();
        let found = browser_check(FIREFOX, Some(browsers), &folder);
        assert_eq!(
            (found.status, found.detail.as_str()),
            (Status::Ok, "build 1555, for the workflows in Firefox")
        );
        let none = browser_check(FIREFOX, Some(r#"{"browsers": []}"#), &folder);
        assert_eq!(
            (none.status, none.detail.as_str()),
            (Status::Warn, "Playwright's browsers.json names no firefox")
        );
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn node_24_is_needed_now() {
        let found = |v: &str| Some(v.to_string());
        let current = node_check(found("v24.0.0"));
        assert_eq!((current.status, current.need), (Status::Ok, Need::Now));
        assert_eq!(node_check(found("v26.1.0")).status, Status::Ok);
        let old = node_check(found("v23.9.0"));
        assert_eq!(old.status, Status::Warn);
        assert_eq!(old.detail, "v23.9.0; the app needs 24 or newer");
        let none = node_check(None);
        assert_eq!(none.status, Status::Missing);
        assert!(!passes(&[none]), "Node is needed now");
    }

    #[test]
    fn only_a_missing_tool_needed_now_fails() {
        let later = Check {
            name: "uv",
            status: Status::Missing,
            detail: String::new(),
            need: Need::From("from M2"),
        };
        let warned = Check {
            name: "disk",
            status: Status::Warn,
            detail: String::new(),
            need: Need::Now,
        };
        assert!(passes(&[later.clone(), warned]));
        let now = Check {
            name: "mold",
            status: Status::Missing,
            detail: String::new(),
            need: Need::Now,
        };
        assert!(!passes(&[later, now]));
    }

    /// A made-up instrument of the test's own: `/sys` and `/dev` trees, a home with a kit, and
    /// the SDK's configuration; removed when it drops.
    struct Rig(PathBuf);

    impl Rig {
        fn new(name: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("xtask-camera-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            for dir in ["sys", "dev", "home/sdk/tucam/kit/sdk"] {
                std::fs::create_dir_all(root.join(dir)).unwrap();
            }
            for library in ["libTUCam.so.1", "libphxapi-x86_64.so"] {
                std::fs::write(
                    root.join("home/sdk/tucam/kit/sdk").join(library),
                    b"2.0.7.0\0",
                )
                .unwrap();
            }
            std::fs::write(
                root.join("tuusb.conf"),
                "<VPD>\n5453  EC0B  MIchrome 20\n</VPD>\n",
            )
            .unwrap();
            Self(root)
        }

        /// The camera attached at `speed`, its node made if `node`.
        fn camera(&self, speed: &str, node: bool) {
            let dir = self.0.join("sys/2-1");
            std::fs::create_dir_all(&dir).unwrap();
            for (file, text) in [
                ("idVendor", "5453"),
                ("idProduct", "ec0b"),
                ("busnum", "2"),
                ("devnum", "7"),
                ("speed", speed),
                ("product", "20MP USB3.0 camera"),
            ] {
                std::fs::write(dir.join(file), format!("{text}\n")).unwrap();
            }
            if node {
                std::fs::create_dir_all(self.0.join("dev/002")).unwrap();
                std::fs::write(self.0.join("dev/002/007"), "").unwrap();
            }
        }

        fn checks(&self) -> Vec<Check> {
            camera_checks(&Places {
                sys: &self.0.join("sys"),
                dev: &self.0.join("dev"),
                sdk_var: None,
                home: Some(self.0.join("home")),
                config: &self.0.join("tuusb.conf"),
                ids: (sdk::VENDOR, sdk::MICHROME_20),
            })
        }
    }

    impl Drop for Rig {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn line<'a>(checks: &'a [Check], name: &str) -> &'a Check {
        checks
            .iter()
            .find(|c| c.name == name)
            .unwrap_or_else(|| panic!("no {name}: {checks:?}"))
    }

    #[test]
    fn the_camera_attached_and_open_with_its_sdk_is_all_well() {
        let rig = Rig::new("well");
        rig.camera("5000", true);
        let checks = rig.checks();
        let names: Vec<&str> = checks.iter().map(|c| c.name).collect();
        assert_eq!(
            names,
            ["camera", "camera device", "tucsen sdk", "tuusb.conf"]
        );
        assert!(checks.iter().all(|c| c.status == Status::Ok), "{checks:#?}");
        assert_eq!(
            line(&checks, "camera").detail,
            "20MP USB3.0 camera (5453:ec0b) on bus 2, device 7, at 5000 Mb/s"
        );
        assert!(
            line(&checks, "camera device")
                .detail
                .ends_with("dev/002/007, open to this user")
        );
        assert!(
            line(&checks, "tucsen sdk")
                .detail
                .ends_with("kit/sdk, version 2.0.7.0")
        );
    }

    #[test]
    fn no_camera_in_wsl_says_to_attach_it_and_fails_only_on_the_instrument() {
        let rig = Rig::new("absent");
        let checks = rig.checks();
        let camera = line(&checks, "camera");
        assert_eq!((camera.status, camera.need), (Status::Missing, INSTRUMENT));
        assert!(
            camera
                .detail
                .contains("`usbipd attach --wsl --hardware-id 5453:ec0b`"),
            "{camera:?}"
        );
        assert!(
            !checks.iter().any(|c| c.name == "camera device"),
            "no device to open"
        );
        assert!(passes(&checks), "a machine without the camera still builds");
    }

    #[test]
    fn a_device_that_isnt_the_users_says_how_to_give_it() {
        use std::os::unix::fs::PermissionsExt;
        let rig = Rig::new("denied");
        rig.camera("5000", true);
        let node = rig.0.join("dev/002/007");
        std::fs::set_permissions(&node, std::fs::Permissions::from_mode(0o444)).unwrap();
        let checks = rig.checks();
        let device = line(&checks, "camera device");
        assert_eq!(device.status, Status::Missing);
        assert!(
            device.detail.contains("isn't open to this user"),
            "{device:?}"
        );
        assert!(
            device
                .detail
                .contains("packaging/wsl/99-tetera-tucsen.rules"),
            "{device:?}"
        );
        assert!(device.detail.contains("`plugdev`"), "{device:?}");
    }

    #[test]
    fn a_device_without_its_node_or_on_usb_2_is_said_so() {
        let rig = Rig::new("slow");
        rig.camera("480", false);
        let checks = rig.checks();
        let camera = line(&checks, "camera");
        assert_eq!(camera.status, Status::Warn);
        assert!(
            camera
                .detail
                .ends_with("at 480 Mb/s: plug it into a USB 3 socket"),
            "{camera:?}"
        );
        let device = line(&checks, "camera device");
        assert!(device.detail.contains("isn't there"), "{device:?}");
    }

    #[test]
    fn no_sdk_and_no_camera_in_its_list_each_say_what_to_do() {
        let rig = Rig::new("bare");
        std::fs::remove_dir_all(rig.0.join("home/sdk")).unwrap();
        std::fs::write(
            rig.0.join("tuusb.conf"),
            "<VPD>\n5453  E422  FL 9BW\n</VPD>\n",
        )
        .unwrap();
        let checks = rig.checks();
        let found = line(&checks, "tucsen sdk");
        assert_eq!(found.status, Status::Missing);
        assert!(
            found.detail.contains("no kit is under `~/sdk/tucam`"),
            "{found:?}"
        );
        let conf = line(&checks, "tuusb.conf");
        assert_eq!(conf.status, Status::Missing);
        assert!(conf.detail.contains("add the line `5453  EC0B"), "{conf:?}");
    }
}
