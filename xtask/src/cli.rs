//! The command line: `cargo xtask <task> [options]`.

use crate::gate::{Level, Options};
use crate::metadata::Metadata;
use crate::{advisories, app, doctor, layering, licences, links, mutants, perf, runner, soak, web};
use std::path::{Path, PathBuf};
use std::process::Command;

/// What `cargo xtask help` prints.
pub const USAGE: &str = "\
usage: cargo xtask <task>

tasks:
  layering                  check the layer rules (ADR-0005)
  links                     check the relative links and anchors in the Markdown (P4.12b)
  gate <level> [options]    run a local gate (plan §8):
                              quick (G0)       the changed packages: fmt, layering, clippy, unit tests;
                                               the app in web/: its lint, types and tests
                              phase (G1)       everything the change reaches, with stress runs, and
                                               the app's build and the end-to-end specs it reaches
                              checkpoint (G2)  everything, on a fresh clone of the commit
                              milestone (G3)   the checkpoint, and the release's checks
      --base <ref>          measure the change from this ref's merge base (default: origin/main,
                            or main in a repository without it)
      --cuda                run the CUDA tests even where no reached package has a `cuda` feature
      --python              run the Python tests
      --jobs <n>            runs side by side in the stress step (default: one per 2 CPUs, at most 8)
      --mutants             checkpoint and milestone: run cargo mutants on the change
  mutants [options]         cargo mutants, each mutant's package built from clean: WSL's clock
                            steps (R11) can leave a mutant untested; the options are its own,
                            for example: -p <crate> -f <file>, or --in-diff <diff>
  ext <new|pack|install>    make an extension of Tetera from a template, pack one, or install
                            one on a server (P2.08a); `ext help` says more
  web licences              the app's packages, each under a licence the owner allows: what ships
                            (in the built bundle) by deny.toml's list, the tools also MPL-2.0,
                            BlueOak-1.0.0 and Python-2.0
  web advisories            npm audit: none in what ships; a tool's only if web/advisories.toml
                            lists it, with a reason and the owner's date
  web workflows             the checkpoints' workflows, by pointer and by keyboard, on the debug
                            server and the app's build, each made first (G3's step)
  web firefox               Checkpoints E's and F's workflows in Firefox, the same way (G3's)
  web axe                   axe on every route and every dialog, in both themes (G3's)
  web baselines             each tab's picture in each theme, against the one kept (G3's)
  app [options]             build the app and serve it from the release server, with
                            configs/tetera.toml, at http://localhost:8310/:
      --port <port>         another port
      --dev                 the server, then Vite on 8380 with the app's sources
      --smoke               the debug server on a port of its own: the page and each file
                            it names loaded, their types checked, then stopped
  doctor                    check this machine's tools, disk and memory
  perf [--app | --camera]   run the budget examples and the app's measures against the release
                            server, and write docs/performance/m4-baseline.md; with --app, the
                            app's alone, and no baseline written; with --camera and
                            TETERA_TUCSEN=1, the real camera's, into
                            docs/performance/m5-camera-baseline.md
  soak [options]            the release server under load, watched for growth:
      --hours <h>           how long (default 1); or --minutes <m>
      --every <s>           seconds between samples (default 10)
      --leak                the server leaking on purpose, for the soak to catch
      --leak-node           an extension's node leaking on purpose, the same
      --leak-vram           the server leaking the GPU's memory on purpose
      --camera              the real camera beside the virtual stage, three
                            pages at their own rates, and their share judged
  help                      print this
";

/// Runs the task `args` names. Returns whether it passed.
pub fn run(args: &[String]) -> Result<bool, String> {
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    match args.first().map(String::as_str) {
        Some("layering") => {
            let found = layering::check_workspace(&cwd)?;
            if found.is_empty() {
                println!("The layer rules hold.");
            }
            for line in &found {
                println!("{line}");
            }
            Ok(found.is_empty())
        }
        Some("links") => {
            let found = links::check_workspace(&cwd)?;
            if found.is_empty() {
                println!("The Markdown's links hold.");
            }
            for line in &found {
                println!("{line}");
            }
            Ok(found.is_empty())
        }
        Some("gate") => runner::run(&parse_gate(&args[1..])?),
        Some("mutants") => mutants::run(&cwd, &args[1..]),
        Some("doctor") => doctor::run(&cwd),
        Some("app") => {
            let root = Metadata::load(&cwd)?.workspace_root;
            app::run(&root, &app::parse(&args[1..])?)
        }
        Some("ext") => ext("cargo", &cwd, &args[1..]),
        Some("web") => {
            let root = Metadata::load(&cwd)?.workspace_root;
            match web_task(args.get(1).map(String::as_str)) {
                Some(Web::Licences) => licences::run(&root),
                Some(Web::Advisories) => advisories::run(&root),
                Some(Web::Suite(suite)) => web::run_suite(&root, suite),
                None => Err(format!(
                    "usage: cargo xtask web <licences|advisories|workflows|firefox|axe|baselines>\n\n{USAGE}"
                )),
            }
        }
        Some("perf") => perf::run(&cwd, perf::parse_args(&args[1..])?),
        Some("soak") => soak::run(&cwd, &soak::parse(&args[1..])?),
        Some("help" | "--help" | "-h") => {
            print!("{USAGE}");
            Ok(true)
        }
        None => {
            print!("{USAGE}");
            Ok(false)
        }
        Some(other) => Err(format!("unknown task `{other}`\n\n{USAGE}")),
    }
}

/// Runs the extension kit with `args` through `cargo`, in `cwd`, so that its paths are the
/// caller's: whether it did as asked.
fn ext(cargo: &str, cwd: &Path, args: &[String]) -> Result<bool, String> {
    let root = Metadata::load(cwd)?.workspace_root;
    let mut kit = Command::new(cargo);
    kit.args(ext_args(&root, args)).current_dir(cwd);
    let status = kit.status().map_err(|e| format!("{cargo}: {e}"))?;
    Ok(status.success())
}

/// Cargo's arguments that run the kit of the workspace at `root` with `args`.
fn ext_args(root: &Path, args: &[String]) -> Vec<String> {
    let manifest = root.join("Cargo.toml").display().to_string();
    ["run", "--quiet", "--locked", "--manifest-path", &manifest]
        .into_iter()
        .chain(["-p", "tetera-kit", "--"])
        .map(str::to_string)
        .chain(args.iter().cloned())
        .collect()
}

/// Reads the gate's level and options.
pub fn parse_gate(args: &[String]) -> Result<Options, String> {
    let mut args = args.iter();
    let level = args
        .next()
        .ok_or("gate needs a level: quick, phase, checkpoint or milestone")?;
    let level = Level::parse(level).ok_or_else(|| {
        format!("`{level}` isn't a level: choose quick, phase, checkpoint or milestone")
    })?;
    let mut opts = Options::new(level);
    while let Some(arg) = args.next() {
        let mut value = || args.next().cloned().ok_or(format!("{arg} needs a value"));
        match arg.as_str() {
            "--base" => opts.base = Some(value()?),
            "--jobs" => {
                let v = value()?;
                opts.jobs = v
                    .parse()
                    .map_err(|_| format!("--jobs takes a number, not `{v}`"))?;
            }
            "--cuda" => opts.cuda = true,
            "--python" => opts.python = true,
            "--mutants" => opts.mutants = true,
            // Set by the gate itself, when it runs inside its fresh clone.
            "--in-clone" => opts.in_clone = true,
            "--mutants-diff" => opts.mutants_diff = Some(PathBuf::from(value()?)),
            other => return Err(format!("unknown option `{other}` for gate\n\n{USAGE}")),
        }
    }
    Ok(opts)
}

/// What `cargo xtask web <what>` runs.
#[derive(Debug, PartialEq, Eq)]
enum Web {
    Licences,
    Advisories,
    /// One of Playwright's suites beside the specs (P4.12a, P4.12a′).
    Suite(web::Suite),
}

/// The task `cargo xtask web <what>` names, if it names one.
fn web_task(what: Option<&str>) -> Option<Web> {
    match what? {
        "licences" => Some(Web::Licences),
        "advisories" => Some(Web::Advisories),
        name => web::suite_named(name).map(Web::Suite),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn web_names_its_checks_and_each_suite() {
        assert_eq!(web_task(Some("licences")), Some(Web::Licences));
        assert_eq!(web_task(Some("advisories")), Some(Web::Advisories));
        for suite in web::SUITES {
            assert_eq!(web_task(Some(suite.name)), Some(Web::Suite(suite)));
        }
        assert_eq!(web_task(Some("specs")), None);
        assert_eq!(web_task(None), None);
    }

    fn parse(args: &[&str]) -> Result<Options, String> {
        parse_gate(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>())
    }

    #[test]
    fn the_kit_is_run_with_the_callers_own_arguments() {
        let given = ["new", "rust", "org.example.mine"].map(str::to_string);
        let args = ext_args(Path::new("/ws"), &given);
        assert_eq!(
            args.join(" "),
            "run --quiet --locked --manifest-path /ws/Cargo.toml -p tetera-kit -- new rust org.example.mine"
        );
    }

    #[test]
    fn the_kits_failure_is_the_tasks() {
        let here = Path::new(env!("CARGO_MANIFEST_DIR"));
        assert_eq!(ext("true", here, &[]), Ok(true));
        assert_eq!(ext("false", here, &[]), Ok(false));
        let why = ext("/no/cargo", here, &[]).unwrap_err();
        assert!(why.starts_with("/no/cargo: "), "{why}");
    }

    #[test]
    fn the_level_comes_first_and_options_follow() {
        let opts = parse(&["phase", "--base", "origin/main", "--jobs", "4", "--cuda"]).unwrap();
        assert_eq!(opts.level, Level::Phase);
        assert_eq!(opts.base.as_deref(), Some("origin/main"));
        assert_eq!(opts.jobs, 4);
        assert!(opts.cuda && !opts.python && !opts.mutants && !opts.in_clone);
    }

    #[test]
    fn without_a_base_the_gate_picks_it() {
        let opts = parse(&["quick"]).unwrap();
        assert_eq!(opts, Options::new(Level::Quick));
        assert_eq!(opts.base, None);
    }

    #[test]
    fn mistakes_are_explained() {
        assert!(parse(&[]).unwrap_err().contains("needs a level"));
        assert!(parse(&["full"]).unwrap_err().contains("isn't a level"));
        assert!(
            parse(&["phase", "--jobs", "x"])
                .unwrap_err()
                .contains("takes a number")
        );
        assert!(
            parse(&["phase", "--base"])
                .unwrap_err()
                .contains("needs a value")
        );
        assert!(
            parse(&["phase", "--fast"])
                .unwrap_err()
                .contains("unknown option")
        );
    }

    #[test]
    fn the_clones_own_options_are_read() {
        let opts = parse(&["checkpoint", "--in-clone", "--mutants-diff", "/tmp/d"]).unwrap();
        assert!(opts.in_clone);
        assert_eq!(opts.mutants_diff, Some(PathBuf::from("/tmp/d")));
    }
}
