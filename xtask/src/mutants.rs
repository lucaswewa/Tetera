//! `cargo xtask mutants`: cargo-mutants, with each mutant built from clean.
//!
//! Under WSL, the wall clock is stepped now and then (plan risk R11). A file cargo-mutants
//! has just mutated can then carry an mtime no newer than its package's last build, and
//! cargo, which tells a stale build by mtimes, doesn't build it again: the mutant is tested
//! against the binary before, the original's (a false "missed") or the last mutant's (a
//! false "caught"). In P2.02b, 9 of a run's 10 "missed" mutants were caught when built from
//! clean.
//!
//! So cargo-mutants runs with `CARGO` set to [`WRAPPER`], a copy of this binary, which
//! cleans the packages a build names before handing it to the real cargo: they're built
//! again whatever the clock says, and their dependencies stay built. A test run that
//! follows its own build, as cargo-mutants' does, runs on that build without cleaning again.
//!
//! The toolchain is pinned too, with `RUSTUP_TOOLCHAIN`, for cargo-mutants and all it starts:
//! a test that runs cargo in a scratch folder outside the workspace would otherwise get
//! rustup's default toolchain, and in P2.02b rustup set about updating it, twice at once.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The wrapper's file name. Run under this name, xtask's binary is the wrapper.
pub const WRAPPER: &str = "cargo-clean-first";
/// The variable naming the real cargo, for the wrapper.
pub const REAL_CARGO: &str = "TETERA_CARGO";
/// Where the wrapper keeps the last test build it cleaned for, under the folder cargo runs in.
pub const RECORD: &str = "target/cargo-clean-first.last";

/// What the wrapper does with a cargo command line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    /// Not a build: hand it to cargo as it is.
    Pass,
    /// A build: clean first with `clean`, cargo's arguments after `clean`; then, for a test
    /// build, keep `record` for the test run that follows.
    Clean {
        /// The arguments of `cargo clean`.
        clean: Vec<String>,
        /// What to keep, or nothing.
        record: Option<String>,
    },
    /// The test run of the build just made: run it on that build.
    Reuse,
    /// A build that names no package, refused with this reason: the wrapper can't tell
    /// which to build again.
    Refuse(String),
}

/// What the wrapper does with cargo's arguments `args`, `last` being the test build it
/// cleaned for last, if it kept one.
pub fn decide(args: &[String], last: Option<&str>) -> Decision {
    let Some(command) = args.first().map(String::as_str) else {
        return Decision::Pass;
    };
    if !matches!(command, "build" | "check" | "test" | "nextest") {
        return Decision::Pass;
    }
    // What follows `--` goes to the test binaries, not the build.
    let build = args.split(|a| a == "--").next().unwrap_or_default();
    let tests = matches!(command, "test" | "nextest");
    let no_run = build.iter().any(|a| a == "--no-run");
    let key: Vec<&str> = build
        .iter()
        .map(String::as_str)
        .filter(|a| *a != "--no-run")
        .collect();
    let key = key.join("\n");
    if tests && !no_run && last == Some(key.as_str()) {
        return Decision::Reuse;
    }
    let clean = clean_args(build);
    if !clean.iter().any(|a| a == "-p") {
        return Decision::Refuse(format!(
            "`cargo {}` names no package, so {WRAPPER} can't tell which to build again: \
             run cargo-mutants without `--test-workspace`",
            build.join(" ")
        ));
    }
    Decision::Clean {
        clean,
        record: (tests && no_run).then_some(key),
    }
}

/// `cargo clean`'s arguments for a build's: its packages, and what picks its output's folder.
fn clean_args(build: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut args = build.iter();
    while let Some(arg) = args.next() {
        // `--name=value`, `-pvalue`, or a flag whose value, if it takes one, follows.
        let (name, attached) = if let Some((name, value)) = arg.split_once('=')
            && name.starts_with("--")
        {
            (name, Some(value.to_string()))
        } else if let Some(value) = arg.strip_prefix("-p")
            && !value.is_empty()
            && !arg.starts_with("--")
        {
            ("-p", Some(value.to_string()))
        } else {
            (arg.as_str(), None)
        };
        let flag = match name {
            "-p" | "--package" => "-p",
            "--profile" | "--target" | "--target-dir" => name,
            "--release" | "-r" => {
                out.push("--release".to_string());
                continue;
            }
            _ => continue,
        };
        if let Some(value) = attached.or_else(|| args.next().cloned()) {
            out.extend([flag.to_string(), value]);
        }
    }
    out
}

/// The rustup toolchain a cargo belongs to: `1.98.1-x86_64-unknown-linux-gnu` for
/// `~/.rustup/toolchains/1.98.1-x86_64-unknown-linux-gnu/bin/cargo`; none for a cargo
/// outside rustup's toolchains.
pub fn toolchain_of(cargo: &Path) -> Option<String> {
    let bin = cargo.parent()?;
    let toolchain = bin.parent()?;
    let toolchains = toolchain.parent()?;
    (bin.file_name()? == "bin" && toolchains.file_name()? == "toolchains")
        .then(|| toolchain.file_name()?.to_str().map(str::to_string))
        .flatten()
}

/// The real cargo `cargo`, run on its own toolchain whatever folder it runs in.
fn real(cargo: &Path) -> Command {
    let mut cmd = Command::new(cargo);
    if let Some(toolchain) = toolchain_of(cargo) {
        cmd.env("RUSTUP_TOOLCHAIN", toolchain);
    }
    cmd
}

/// Whether `cargo` can be the wrapper's real cargo: a whole path, and not the wrapper, as it
/// is in `CARGO` when xtask runs under cargo-mutants.
fn is_real_cargo(cargo: &Path) -> bool {
    cargo.is_absolute() && !is_wrapper(&cargo.to_string_lossy())
}

/// Whether the program run as `program`, its first argument, is the wrapper.
pub fn is_wrapper(program: &str) -> bool {
    Path::new(program).file_name().is_some_and(|n| n == WRAPPER)
}

/// The wrapper: cleans what a build of `args` builds, then becomes the real cargo, named by
/// [`REAL_CARGO`]. Returns only if it can't, with the reason.
pub fn wrap(args: &[String]) -> String {
    use std::os::unix::process::CommandExt;
    let Some(cargo) = std::env::var_os(REAL_CARGO).map(PathBuf::from) else {
        return format!("{WRAPPER}: set {REAL_CARGO} to the real cargo");
    };
    let record = Path::new(RECORD);
    let last = std::fs::read_to_string(record).ok();
    match decide(args, last.as_deref()) {
        Decision::Pass => {}
        Decision::Reuse => {
            let _ = std::fs::remove_file(record);
        }
        Decision::Clean { clean, record: key } => {
            let _ = std::fs::remove_file(record);
            match real(&cargo)
                .arg("clean")
                .arg("--quiet")
                .args(&clean)
                .status()
            {
                Ok(s) if s.success() => {}
                Ok(s) => return format!("{WRAPPER}: cargo clean {}: {s}", clean.join(" ")),
                Err(e) => return format!("{WRAPPER}: {}: {e}", cargo.display()),
            }
            if let Some(key) = key {
                let written = record
                    .parent()
                    .map_or(Ok(()), std::fs::create_dir_all)
                    .and_then(|()| std::fs::write(record, key));
                if let Err(e) = written {
                    return format!("{WRAPPER}: writing {RECORD}: {e}");
                }
            }
        }
        Decision::Refuse(why) => return format!("{WRAPPER}: {why}"),
    }
    let e = real(&cargo).args(args).exec();
    format!("{WRAPPER}: {}: {e}", cargo.display())
}

/// cargo-mutants made ready to run through the wrapper.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wrapped {
    /// The wrapper, a copy of this binary.
    pub wrapper: PathBuf,
    /// The real cargo.
    pub cargo: PathBuf,
}

impl Wrapped {
    /// Copies this binary to `<target>/mutants-cargo/`, as the wrapper, and finds the real
    /// cargo. A copy, as a mutant of xtask built into the same target folder mustn't become
    /// the wrapper.
    pub fn prepare(target: &Path, root: &Path) -> Result<Self, String> {
        // The running binary itself, which `/proc/self/exe` opens even when a build has
        // replaced the file it started from, as a gate's builds replace xtask's before its
        // mutants step: `current_exe` then names a file that's gone.
        let me = Path::new("/proc/self/exe");
        let dir = target.join("mutants-cargo");
        std::fs::create_dir_all(&dir).map_err(|e| format!("creating {}: {e}", dir.display()))?;
        let wrapper = dir.join(WRAPPER);
        // Removed first: a wrapper still running from an earlier run keeps its own copy.
        let _ = std::fs::remove_file(&wrapper);
        std::fs::copy(me, &wrapper)
            .map_err(|e| format!("copying xtask's binary to {}: {e}", wrapper.display()))?;
        let from_run = std::env::var_os("CARGO").map(PathBuf::from);
        Ok(Self {
            wrapper,
            cargo: real_cargo(from_run, root)?,
        })
    }

    /// `cargo-mutants mutants <args>`, run through the wrapper on the workspace's toolchain.
    pub fn command(&self, args: &[String]) -> Command {
        let mut cmd = Command::new("cargo-mutants");
        cmd.arg("mutants")
            .args(args)
            .env("CARGO", &self.wrapper)
            .env(REAL_CARGO, &self.cargo);
        if let Some(toolchain) = toolchain_of(&self.cargo) {
            cmd.env("RUSTUP_TOOLCHAIN", toolchain);
        }
        cmd
    }
}

/// The workspace's cargo: `from_run`, the one running xtask as `cargo run` names it in
/// `CARGO`, or else rustup's for the workspace at `root` (never asked from anywhere else).
fn real_cargo(from_run: Option<PathBuf>, root: &Path) -> Result<PathBuf, String> {
    if let Some(cargo) = from_run.filter(|c| is_real_cargo(c)) {
        return Ok(cargo);
    }
    crate::exec::output("rustup", &["which", "cargo"], Some(root))
        .map(PathBuf::from)
        .ok_or_else(|| "can't find the workspace's cargo: run this as `cargo xtask`".to_string())
}

/// `cargo xtask mutants <args>`: cargo-mutants, with `args` its own, through the wrapper, in
/// the workspace holding `cwd`. Returns whether it passed: every mutant caught or unviable.
pub fn run(cwd: &Path, args: &[String]) -> Result<bool, String> {
    let meta = crate::metadata::Metadata::load(cwd)?;
    run_in(&meta.workspace_root, &meta.target_directory, args, None)
}

/// cargo-mutants with `args`, through the wrapper, in the workspace at `root` whose builds go
/// to `target`; its output to `log`, or else to the terminal. Returns whether it passed.
pub fn run_in(
    root: &Path,
    target: &Path,
    args: &[String],
    log: Option<&Path>,
) -> Result<bool, String> {
    let mut cmd = Wrapped::prepare(target, root)?.command(args);
    cmd.current_dir(root);
    match log {
        Some(log) => crate::exec::run_logged(cmd, log, None).map(|o| o.success),
        None => cmd.status().map(|s| s.success()),
    }
    .map_err(|e| format!("cargo-mutants didn't start: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(line: &str) -> Vec<String> {
        line.split_whitespace().map(str::to_string).collect()
    }

    fn clean(line: &str) -> Vec<String> {
        args(line)
    }

    #[test]
    fn a_test_build_cleans_its_package_and_is_kept_for_its_run() {
        let build = args("test --no-run --verbose --package=tetera-core@0.1.0");
        assert_eq!(
            decide(&build, None),
            Decision::Clean {
                clean: clean("-p tetera-core@0.1.0"),
                record: Some("test\n--verbose\n--package=tetera-core@0.1.0".into()),
            }
        );
        let Decision::Clean {
            record: Some(key), ..
        } = decide(&build, None)
        else {
            unreachable!()
        };
        let run = args("test --verbose --package=tetera-core@0.1.0");
        assert_eq!(decide(&run, Some(&key)), Decision::Reuse);
        // The test binaries' own arguments aren't the build's.
        let run = args("test --verbose --package=tetera-core@0.1.0 -- --test-threads 1");
        assert_eq!(decide(&run, Some(&key)), Decision::Reuse);
    }

    #[test]
    fn a_test_run_without_its_build_cleans_first() {
        let run = args("test --verbose --package=tetera-core@0.1.0");
        let fresh = Decision::Clean {
            clean: clean("-p tetera-core@0.1.0"),
            record: None,
        };
        assert_eq!(decide(&run, None), fresh);
        let other = "test\n--verbose\n--package=tetera-log@0.1.0";
        assert_eq!(decide(&run, Some(other)), fresh);
        let featured = "test\n--verbose\n--package=tetera-core@0.1.0\n--features=cuda";
        assert_eq!(decide(&run, Some(featured)), fresh);
    }

    #[test]
    fn a_check_or_build_cleans_and_keeps_nothing() {
        assert_eq!(
            decide(&args("check --tests --verbose -p a -p b"), Some("x")),
            Decision::Clean {
                clean: clean("-p a -p b"),
                record: None,
            }
        );
        assert_eq!(
            decide(&args("build --package b --package=c -pd --profile x"), None),
            Decision::Clean {
                clean: clean("-p b -p c -p d --profile x"),
                record: None,
            }
        );
    }

    #[test]
    fn the_output_folder_is_cleaned_where_the_build_puts_it() {
        let build = args(
            "test --no-run --profile=mutants --target x86_64-unknown-linux-gnu \
             --target-dir=/t -pa --features=cuda -j 4",
        );
        let Decision::Clean { clean: got, .. } = decide(&build, None) else {
            panic!()
        };
        assert_eq!(
            got,
            clean("--profile mutants --target x86_64-unknown-linux-gnu --target-dir /t -p a")
        );
        let Decision::Clean { clean: got, .. } = decide(&args("build -r -p a"), None) else {
            panic!()
        };
        assert_eq!(got, clean("--release -p a"));
    }

    #[test]
    fn a_build_of_no_package_is_refused() {
        for line in [
            "test --no-run --workspace",
            "build",
            "check --tests --all",
            "build --release",
            "test --no-run --profile=mutants --workspace",
        ] {
            let Decision::Refuse(why) = decide(&args(line), None) else {
                panic!("{line}")
            };
            assert!(why.contains("names no package"), "{why}");
        }
    }

    #[test]
    fn other_commands_pass_through() {
        for line in [
            "metadata --format-version 1",
            "locate-project",
            "clean -p a",
            "",
        ] {
            assert_eq!(decide(&args(line), Some("x")), Decision::Pass, "{line}");
        }
    }

    #[test]
    fn the_toolchain_is_read_from_the_cargo_path() {
        let cargo =
            Path::new("/home/u/.rustup/toolchains/1.98.1-x86_64-unknown-linux-gnu/bin/cargo");
        assert_eq!(
            toolchain_of(cargo).as_deref(),
            Some("1.98.1-x86_64-unknown-linux-gnu")
        );
        assert_eq!(toolchain_of(Path::new("/usr/bin/cargo")), None);
        assert_eq!(toolchain_of(Path::new("/opt/toolchains/x/lib/cargo")), None);
        assert_eq!(toolchain_of(Path::new("cargo")), None);
    }

    #[test]
    fn the_real_cargo_is_a_whole_path_and_not_the_wrapper() {
        let real = Path::new("/h/.rustup/toolchains/1.98.1-x86_64-unknown-linux-gnu/bin/cargo");
        assert!(is_real_cargo(real));
        assert!(!is_real_cargo(Path::new("cargo")));
        assert!(!is_real_cargo(Path::new(
            "/w/target/mutants-cargo/cargo-clean-first"
        )));
        assert_eq!(
            real_cargo(Some(real.to_path_buf()), Path::new("/nowhere")),
            Ok(real.to_path_buf())
        );
    }

    #[test]
    fn the_wrapper_is_known_by_its_name() {
        assert!(is_wrapper("/x/target/mutants-cargo/cargo-clean-first"));
        assert!(is_wrapper(WRAPPER));
        assert!(!is_wrapper("/x/target/debug/xtask"));
        assert!(!is_wrapper("cargo-clean-first-not"));
    }

    #[test]
    fn cargo_mutants_runs_through_the_wrapper_on_the_cargo_s_toolchain() {
        let wrapped = Wrapped {
            wrapper: PathBuf::from("/w/target/mutants-cargo/cargo-clean-first"),
            cargo: PathBuf::from("/h/.rustup/toolchains/1.98.1-x86_64-unknown-linux-gnu/bin/cargo"),
        };
        let cmd = wrapped.command(&args("-p tetera-core -f src/lib.rs"));
        assert_eq!(cmd.get_program(), "cargo-mutants");
        let got: Vec<_> = cmd.get_args().map(|a| a.to_string_lossy()).collect();
        assert_eq!(got, ["mutants", "-p", "tetera-core", "-f", "src/lib.rs"]);
        let env: Vec<(String, String)> = cmd
            .get_envs()
            .map(|(k, v)| {
                (
                    k.to_string_lossy().into_owned(),
                    v.map(|v| v.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                )
            })
            .collect();
        let get = |key: &str| env.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str());
        assert_eq!(
            get("CARGO"),
            Some("/w/target/mutants-cargo/cargo-clean-first")
        );
        assert_eq!(
            get(REAL_CARGO),
            Some("/h/.rustup/toolchains/1.98.1-x86_64-unknown-linux-gnu/bin/cargo")
        );
        assert_eq!(
            get("RUSTUP_TOOLCHAIN"),
            Some("1.98.1-x86_64-unknown-linux-gnu")
        );
    }
}
