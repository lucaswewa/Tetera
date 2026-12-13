//! The mutants wrapper, broken on purpose: a mutated file dated before its last build, as
//! WSL's clock steps leave one (R11), is tested stale by cargo, and fresh through the
//! wrapper; and cargo-mutants, on a scratch crate whose files are so dated before each build,
//! misses every mutant run as `cargo mutants`, and catches every one run as
//! `cargo xtask mutants`.

use std::fs;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, Instant, SystemTime};
use xtask::mutants;

const LIB: &str = "//! A scratch crate.

/// The answer.
pub fn answer() -> u32 {
    42
}

#[test]
fn the_answer_is_42() {
    assert_eq!(answer(), 42);
}
";

/// The cargo running these tests: the workspace's, on its own toolchain.
fn real_cargo() -> PathBuf {
    PathBuf::from(env!("CARGO"))
}

/// A scratch folder outside the workspace, removed when dropped, holding a crate, `stale`,
/// in `stale/`, and the programs the tests run in `bin/`.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("xtask-mutants-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let ws = Self(dir);
        fs::create_dir_all(ws.krate().join("src")).unwrap();
        fs::create_dir_all(ws.0.join("bin")).unwrap();
        fs::write(
            ws.krate().join("Cargo.toml"),
            "[package]\nname = \"stale\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[workspace]\n",
        )
        .unwrap();
        fs::write(ws.krate().join("src/lib.rs"), LIB).unwrap();
        ws
    }

    /// The crate's folder.
    fn krate(&self) -> PathBuf {
        self.0.join("stale")
    }

    /// Mutates the answer to `value`, and dates the file in 2001, older than any build.
    fn mutate_backdated(&self, value: u32) {
        let path = self.krate().join("src/lib.rs");
        fs::write(&path, LIB.replace("    42\n", &format!("    {value}\n"))).unwrap();
        let file = fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(978_307_200))
            .unwrap();
    }

    /// The wrapper, as `cargo xtask mutants` makes it: a copy of xtask's binary.
    fn wrapper(&self) -> PathBuf {
        let path = self.0.join("bin").join(mutants::WRAPPER);
        fs::copy(env!("CARGO_BIN_EXE_xtask"), &path).unwrap();
        path
    }

    /// Runs `program` in the crate's folder on the workspace's toolchain, with nothing of
    /// the outer build's.
    fn command(&self, program: &Path) -> Command {
        let mut cmd = Command::new(program);
        cmd.current_dir(self.krate())
            .env_remove("CARGO_TARGET_DIR")
            .env(mutants::REAL_CARGO, real_cargo());
        if let Some(toolchain) = mutants::toolchain_of(&real_cargo()) {
            cmd.env("RUSTUP_TOOLCHAIN", toolchain);
        }
        cmd
    }

    /// Runs `program`, which may have just been written: see [`unbusy`].
    fn run(&self, program: &Path, args: &[&str]) -> Output {
        unbusy(self.command(program).args(args))
    }
}

/// Runs `cmd`, whose program, or one that it runs, was just written. Such a one can't be run
/// while a child that another test forked still holds it open for writing, until that child's
/// exec closes it: Linux says "Text file busy" (ETXTBSY). It is tried again until it runs, for
/// 10 s at most.
fn unbusy(cmd: &mut Command) -> Output {
    let until = Instant::now() + Duration::from_secs(10);
    loop {
        let out = cmd.output();
        let busy = match &out {
            Err(e) => e.kind() == ErrorKind::ExecutableFileBusy,
            Ok(out) => !out.status.success() && text(out).contains("Text file busy"),
        };
        if !busy || Instant::now() > until {
            return out.unwrap();
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Writes `text` to `path` as a program that may be run.
fn script(path: &Path, text: &str) {
    fs::write(path, text).unwrap();
    let mut permissions = fs::metadata(path).unwrap().permissions();
    std::os::unix::fs::PermissionsExt::set_mode(&mut permissions, 0o755);
    fs::set_permissions(path, permissions).unwrap();
}

fn text(out: &Output) -> String {
    format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    )
}

#[test]
fn a_backdated_mutant_is_tested_stale_by_cargo_and_fresh_through_the_wrapper() {
    let ws = Scratch::new("stale");
    let cargo = real_cargo();
    let package = "--package=stale@0.1.0";
    let out = ws.run(&cargo, &["test", package]);
    assert!(out.status.success(), "{}", text(&out));

    // Broken on purpose: cargo alone builds nothing again, and the mutant passes.
    ws.mutate_backdated(43);
    let out = ws.run(&cargo, &["test", package]);
    assert!(
        out.status.success(),
        "cargo built the backdated mutant again: if it no longer judges by mtimes, the \
         wrapper may be unneeded\n{}",
        text(&out)
    );

    // Through the wrapper, as cargo-mutants runs it: the build cleans, the run reuses it,
    // and the mutant fails.
    let wrapper = ws.wrapper();
    let out = ws.run(&wrapper, &["test", "--no-run", package]);
    assert!(out.status.success(), "{}", text(&out));
    assert!(text(&out).contains("Compiling stale"), "{}", text(&out));
    let record = ws.krate().join(mutants::RECORD);
    assert!(record.exists(), "the test build is kept for its run");
    let out = ws.run(&wrapper, &["test", package]);
    assert!(!out.status.success(), "the mutant passed:\n{}", text(&out));
    assert!(text(&out).contains("the_answer_is_42"), "{}", text(&out));
    assert!(
        !text(&out).contains("Compiling stale"),
        "the run builds nothing again:\n{}",
        text(&out)
    );
    assert!(!record.exists(), "the record is used once");

    // A run with no build before it cleans first: the next mutant, backdated, fails too.
    ws.mutate_backdated(44);
    let out = ws.run(&wrapper, &["test", package]);
    assert!(text(&out).contains("Compiling stale"), "{}", text(&out));
    assert!(!out.status.success(), "the mutant passed:\n{}", text(&out));
}

#[test]
fn the_wrapper_refuses_a_build_of_no_package_stops_at_a_failed_clean_and_needs_the_real_cargo() {
    let ws = Scratch::new("refuse");
    let wrapper = ws.wrapper();
    let out = ws.run(&wrapper, &["test", "--workspace"]);
    assert!(!out.status.success());
    assert!(text(&out).contains("names no package"), "{}", text(&out));

    // A clean that fails stops the wrapper before the build, and keeps no record.
    let out = ws.run(&wrapper, &["test", "--no-run", "--package=nosuch@0.1.0"]);
    assert!(!out.status.success());
    assert!(
        text(&out).contains("cargo-clean-first: cargo clean -p nosuch@0.1.0"),
        "{}",
        text(&out)
    );
    assert!(!ws.krate().join(mutants::RECORD).exists());

    let out = ws
        .command(&wrapper)
        .env_remove(mutants::REAL_CARGO)
        .arg("metadata")
        .output()
        .unwrap();
    assert!(!out.status.success());
    assert!(text(&out).contains(mutants::REAL_CARGO), "{}", text(&out));
}

/// cargo-mutants' outcomes in `out`: how many mutants were caught, and how many missed.
fn outcomes(out: &Path) -> (usize, usize) {
    let count = |name: &str| {
        fs::read_to_string(out.join("mutants.out").join(name))
            .unwrap_or_else(|e| panic!("{name}: {e}"))
            .lines()
            .count()
    };
    (count("caught.txt"), count("missed.txt"))
}

#[test]
fn cargo_mutants_misses_backdated_mutants_alone_and_catches_them_through_xtask() {
    let ws = Scratch::new("cargo-mutants");
    // Stands in for WSL's clock step: before each build, every source file in the folder
    // cargo runs in is dated 2001, as a mutated file is when the clock has stepped back.
    // Each build it so dates is written to $BACKDATED.
    let backdate = ws.0.join("bin").join("backdate-cargo");
    script(
        &backdate,
        "#!/bin/bash\ncase \"$1\" in test|build|check) \
         find . -path ./target -prune -o -name '*.rs' -exec touch -d 2001-01-01 {} + ; \
         echo \"$*\" >> \"$BACKDATED\" ;; esac\n\
         exec \"$NEXT_CARGO\" \"$@\"\n",
    );
    // How many test builds were backdated, into `log`.
    let backdated = |log: &Path| {
        fs::read_to_string(log)
            .unwrap_or_default()
            .lines()
            .filter(|l| l.starts_with("test --no-run"))
            .count()
    };

    // Without the wrapper, as `cargo mutants` runs: every mutant is tested on the build
    // before it, and passes.
    let out = ws.0.join("without");
    let result = ws
        .command(Path::new("cargo-mutants"))
        .args(["mutants", "-o"])
        .arg(&out)
        .env("CARGO", &backdate)
        .env("NEXT_CARGO", real_cargo())
        .env("BACKDATED", ws.0.join("without.log"))
        .output()
        .expect("cargo-mutants runs: `cargo xtask doctor` checks it's installed");
    assert_eq!(outcomes(&out), (0, 2), "{}", text(&result));
    assert_eq!(
        backdated(&ws.0.join("without.log")),
        3,
        "the baseline and each mutant"
    );

    // With it, as `cargo xtask mutants` runs, the files dated so after each clean: every
    // mutant is built, and fails. xtask takes the stand-in for the real cargo from `CARGO`,
    // as it takes the real one from `cargo run`.
    let out = ws.0.join("with");
    let result = ws
        .command(Path::new(env!("CARGO_BIN_EXE_xtask")))
        .args(["mutants", "-o"])
        .arg(&out)
        .env("CARGO", &backdate)
        .env("NEXT_CARGO", real_cargo())
        .env("BACKDATED", ws.0.join("with.log"))
        .output()
        .unwrap();
    assert_eq!(outcomes(&out), (2, 0), "{}", text(&result));
    assert_eq!(
        backdated(&ws.0.join("with.log")),
        3,
        "the baseline and each mutant"
    );
    assert!(
        ws.krate()
            .join("target/mutants-cargo")
            .join(mutants::WRAPPER)
            .exists()
    );
    assert!(result.status.success(), "{}", text(&result));
}

#[test]
fn the_wrapper_is_made_from_xtask_running_after_a_build_replaced_its_binary() {
    // In a gate, the build steps before the mutants rebuild `target/debug/xtask` while the
    // gate runs from it: the file it started from is gone, and `current_exe` names it
    // "… (deleted)". xtask is started here from a copy deleted before it runs, as that
    // leaves it.
    let ws = Scratch::new("replaced");
    let gone = ws.0.join("bin").join("xtask-replaced");
    fs::copy(env!("CARGO_BIN_EXE_xtask"), &gone).unwrap();
    let binary = fs::File::open(&gone).unwrap();
    fs::remove_file(&gone).unwrap();
    // A stand-in for cargo-mutants, which notes the `CARGO` it was given.
    script(
        &ws.0.join("bin").join("cargo-mutants"),
        "#!/bin/sh\necho \"$CARGO\" > \"$GIVEN\"\n",
    );
    let path = std::env::join_paths(
        std::iter::once(ws.0.join("bin"))
            .chain(std::env::split_paths(&std::env::var_os("PATH").unwrap())),
    )
    .unwrap();
    let fd = std::os::fd::AsRawFd::as_raw_fd(&binary);
    let result = unbusy(
        ws.command(Path::new(&format!("/proc/self/fd/{fd}")))
            .arg("mutants")
            .env("PATH", path)
            .env("GIVEN", ws.0.join("given")),
    );
    drop(binary);
    assert!(result.status.success(), "{}", text(&result));
    let wrapper = ws
        .krate()
        .join("target/mutants-cargo")
        .join(mutants::WRAPPER);
    assert_eq!(
        fs::read(&wrapper).unwrap(),
        fs::read(env!("CARGO_BIN_EXE_xtask")).unwrap(),
        "the wrapper is the running xtask"
    );
    assert_eq!(
        fs::read_to_string(ws.0.join("given")).unwrap().trim(),
        wrapper.display().to_string()
    );
}
