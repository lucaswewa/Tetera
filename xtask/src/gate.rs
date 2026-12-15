//! The local gates of plan §8: the steps each level runs, and why. [`plan`] decides; the
//! [`runner`](crate::runner) runs.

use crate::e2e::Specs;
use crate::reach::Reach;
use std::path::{Path, PathBuf};

/// A gate's level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    /// G0, before each commit: the changed packages only.
    Quick,
    /// G1, before a pull request: everything the change reaches.
    Phase,
    /// G2, at a checkpoint: everything, on a fresh clone.
    Checkpoint,
    /// G3, at a milestone's end: the checkpoint, and the release's checks.
    Milestone,
}

impl Level {
    /// Reads a level from its name.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "quick" => Some(Self::Quick),
            "phase" => Some(Self::Phase),
            "checkpoint" => Some(Self::Checkpoint),
            "milestone" => Some(Self::Milestone),
            _ => None,
        }
    }

    /// Its name, as typed.
    pub fn name(self) -> &'static str {
        match self {
            Self::Quick => "quick",
            Self::Phase => "phase",
            Self::Checkpoint => "checkpoint",
            Self::Milestone => "milestone",
        }
    }

    /// Its number in plan §8, G0 to G3.
    pub fn gate(self) -> &'static str {
        match self {
            Self::Quick => "G0",
            Self::Phase => "G1",
            Self::Checkpoint => "G2",
            Self::Milestone => "G3",
        }
    }

    /// Whether it runs on a fresh clone of the commit.
    pub fn on_fresh_clone(self) -> bool {
        matches!(self, Self::Checkpoint | Self::Milestone)
    }
}

/// A gate run's options.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// The level.
    pub level: Level,
    /// The ref whose merge base with `HEAD` the change is measured from, if one was given;
    /// otherwise [`crate::reach::default_base`]'s.
    pub base: Option<String>,
    /// Run the CUDA tests even if no reached package has a `cuda` feature.
    pub cuda: bool,
    /// Run the Python tests.
    pub python: bool,
    /// How many runs go side by side in the stress step; 0 picks from the CPUs.
    pub jobs: usize,
    /// At a checkpoint or milestone, run `cargo mutants` on the change.
    pub mutants: bool,
    /// Set when the gate runs inside its fresh clone.
    pub in_clone: bool,
    /// Inside the clone: the change as a diff, for `cargo mutants --in-diff`.
    pub mutants_diff: Option<PathBuf>,
}

impl Options {
    /// The options for `level`, with every other choice at its default.
    pub fn new(level: Level) -> Self {
        Self {
            level,
            base: None,
            cuda: false,
            python: false,
            jobs: 0,
            mutants: false,
            in_clone: false,
            mutants_diff: None,
        }
    }

    /// The ref the change is measured from in the repository at `root`.
    pub fn base_in(&self, root: &Path) -> String {
        match &self.base {
            Some(base) => base.clone(),
            None => crate::reach::default_base(root).to_string(),
        }
    }
}

/// What a step does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Runs cargo.
    Cargo {
        /// Its arguments.
        args: Vec<String>,
        /// Environment variables to set.
        env: Vec<(String, String)>,
        /// A time limit in seconds, after which it fails.
        limit_secs: Option<u64>,
    },
    /// Runs uv, for Python (P2.04a).
    Uv {
        /// Its arguments.
        args: Vec<String>,
        /// A time limit in seconds, after which it fails.
        limit_secs: u64,
    },
    /// Runs npm in the app's folder, `web/` (P4.01a).
    Npm {
        /// Its arguments.
        args: Vec<String>,
        /// A time limit in seconds, after which it fails.
        limit_secs: u64,
    },
    /// Runs `npm ci` in `web/` when `node_modules` wasn't made from the lock, and records the
    /// lock it was made from.
    NpmCi,
    /// Runs the app's unit tests several times side by side, two CPUs each (P4.01a′).
    WebStress {
        /// How many runs.
        repeats: usize,
    },
    /// Checks the layer rules.
    Layering,
    /// Checks the relative links and anchors in the Markdown (P4.12b).
    Links,
    /// Runs the packages' test binaries several times side by side, two CPUs each.
    Stress {
        /// The packages whose test binaries run.
        packages: Vec<String>,
        /// How many times each binary runs.
        repeats: usize,
    },
    /// Runs `cargo mutants` with these arguments, through the wrapper that builds each
    /// mutant's package from clean (`cargo xtask mutants`).
    Mutants {
        /// cargo-mutants' arguments.
        args: Vec<String>,
    },
    /// Clones the commit into a clean folder, and runs the gate there.
    FreshClone,
    /// Runs nothing, for this reason.
    Skip(String),
}

/// One step of a gate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// A short name, for the terminal and the summary.
    pub name: String,
    /// Why it runs, or why not.
    pub why: String,
    /// What it does.
    pub action: Action,
}

impl Step {
    fn new(name: impl Into<String>, why: impl Into<String>, action: Action) -> Self {
        Self {
            name: name.into(),
            why: why.into(),
            action,
        }
    }
}

/// A member, as the plan of steps sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackageInfo {
    /// Its name.
    pub name: String,
    /// Whether it has a library.
    pub has_lib: bool,
    /// Whether it has binaries.
    pub has_bins: bool,
    /// Its examples.
    pub examples: Vec<String>,
    /// Whether it has a `cuda` feature.
    pub cuda: bool,
    /// The examples that run Python, if its tests do.
    pub python: Option<Vec<String>>,
}

/// How many times the phase gate runs each reached test binary (plan §8).
pub const STRESS_REPEATS: usize = 3;
/// How many mutants `cargo mutants` builds and tests side by side.
pub const MUTANTS_JOBS: &str = "4";
/// How long an example's smoke run may take before it fails.
pub const SMOKE_LIMIT_SECS: u64 = 120;
/// How long the Python SDK's tests may take before they fail, uv's downloads among it.
pub const PYTEST_LIMIT_SECS: u64 = 300;
/// The Python SDK's folder.
pub const PYTHON_SDK: &str = "python/tetera-ext";
/// The first-party Python extensions' folders, each with its own tests (P3.08).
pub const PYTHON_EXTENSIONS: &[&str] = &["extensions/python/ext-py-nuclei"];
/// How long `npm ci` may take, its downloads among it.
pub const NPM_CI_LIMIT_SECS: u64 = 600;
/// How long each of the app's other steps may take.
pub const NPM_LIMIT_SECS: u64 = 300;

/// How long the app's end-to-end specs may take, in seconds: each test starts a server.
pub const E2E_LIMIT_SECS: u64 = 900;

/// The steps a gate with `opts` runs, for a change that reaches `reach`.
pub fn plan(opts: &Options, reach: &Reach, packages: &[PackageInfo]) -> Vec<Step> {
    if opts.level.on_fresh_clone() && !opts.in_clone {
        return vec![Step::new(
            "fresh clone",
            format!(
                "{} runs everything on a fresh clone of the commit",
                opts.level.gate()
            ),
            Action::FreshClone,
        )];
    }
    let whole = opts.level.on_fresh_clone();
    let reached: Vec<&PackageInfo> = packages
        .iter()
        .filter(|p| whole || reach.packages.contains_key(&p.name))
        .collect();
    let why = if whole {
        "every package, as a checkpoint runs".to_string()
    } else {
        describe(&reached)
    };
    let select = selection(whole, &reached);

    let mut steps = vec![
        Step::new(
            "fmt",
            "formatting is checked across the workspace",
            cargo(&["fmt", "--all", "--check"]),
        ),
        Step::new(
            "layering",
            "the layer rules hold for every crate",
            Action::Layering,
        ),
        Step::new(
            "links",
            "the Markdown's relative links and anchors hold",
            Action::Links,
        ),
    ];
    if reached.is_empty() {
        let skip = Action::Skip("no package is reached".to_string());
        steps.push(Step::new("clippy", "nothing to lint", skip.clone()));
        steps.push(Step::new("tests", "nothing to test", skip));
        if opts.level == Level::Phase {
            steps.push(deny_step());
            steps.extend(python_steps(opts, reach, packages, &reached));
        } else if let Some(why) = &reach.python {
            steps.extend(pytest_steps(why));
        }
        steps.extend(web_steps(opts, reach));
        return steps;
    }

    let mut clippy = vec!["clippy", "--locked", "--all-targets"];
    clippy.extend(select.iter().map(String::as_str));
    clippy.extend(["--", "-D", "warnings"]);
    steps.push(Step::new("clippy", why.clone(), cargo(&clippy)));

    if opts.level == Level::Quick {
        for p in &reached {
            steps.push(unit_tests(p));
        }
        if let Some(why) = &reach.python {
            steps.extend(pytest_steps(why));
        }
        steps.extend(web_steps(opts, reach));
        return steps;
    }

    let mut test = vec!["test", "--locked"];
    test.extend(select.iter().map(String::as_str));
    steps.push(Step::new("tests", why.clone(), cargo(&test)));

    for p in &reached {
        for example in &p.examples {
            let args = [
                "run",
                "--locked",
                "-p",
                &p.name,
                "--example",
                example,
                "--",
                "--smoke",
            ];
            let mut action = cargo(&args);
            if let Action::Cargo { limit_secs, .. } = &mut action {
                *limit_secs = Some(SMOKE_LIMIT_SECS);
            }
            steps.push(Step::new(
                format!("smoke {}/{example}", p.name),
                format!("an example of `{}`", p.name),
                action,
            ));
        }
    }

    let mut doc = vec!["doc", "--locked", "--no-deps"];
    doc.extend(select.iter().map(String::as_str));
    let mut doc = cargo(&doc);
    if let Action::Cargo { env, .. } = &mut doc {
        env.push(("RUSTDOCFLAGS".to_string(), "-D warnings".to_string()));
    }
    steps.push(Step::new("docs", why.clone(), doc));
    steps.push(deny_step());

    if opts.level == Level::Phase {
        steps.push(Step::new(
            "stress",
            format!("{why}; each test binary {STRESS_REPEATS} times side by side, on 2 CPUs each"),
            Action::Stress {
                packages: reached.iter().map(|p| p.name.clone()).collect(),
                repeats: STRESS_REPEATS,
            },
        ));
    }

    steps.extend(cuda_steps(opts, &reached));
    steps.extend(python_steps(opts, reach, packages, &reached));
    steps.extend(web_steps(opts, reach));

    if whole {
        steps.push(match &opts.mutants_diff {
            Some(diff) => Step::new(
                "mutants",
                "cargo mutants on the change, to find tests that pass for the wrong reason; \
                 each mutant's package built from clean, as WSL's clock steps (R11)",
                Action::Mutants {
                    args: [
                        "--in-diff",
                        &diff.display().to_string(),
                        "--jobs",
                        MUTANTS_JOBS,
                    ]
                    .iter()
                    .map(|a| a.to_string())
                    .collect(),
                },
            ),
            None => Step::new(
                "mutants",
                "cargo mutants on the change",
                Action::Skip("pass --mutants to run it".to_string()),
            ),
        });
    }
    if opts.level == Level::Milestone {
        steps.push(Step::new(
            "licences",
            "the licence report of every dependency",
            cargo(&["deny", "list"]),
        ));
        steps.push(Step::new(
            "release build",
            "the workspace builds for release",
            cargo(&["build", "--locked", "--workspace", "--release"]),
        ));
        steps.push(Step::new(
            "perf",
            "the budgets of plan §6.15, each met or explained",
            cargo(&["xtask", "perf"]),
        ));
        steps.push(Step::new(
            "soak",
            "an hour of the virtual instrument under load, nothing growing",
            cargo(&["xtask", "soak", "--hours", "1"]),
        ));
    }
    steps
}

fn cargo(args: &[&str]) -> Action {
    Action::Cargo {
        args: args.iter().map(|a| a.to_string()).collect(),
        env: Vec::new(),
        limit_secs: None,
    }
}

fn deny_step() -> Step {
    Step::new(
        "deny",
        "licences, advisories, bans and sources",
        cargo(&["deny", "check"]),
    )
}

fn unit_tests(p: &PackageInfo) -> Step {
    let name = format!("unit tests {}", p.name);
    if !p.has_lib && !p.has_bins {
        return Step::new(
            name,
            "changed",
            Action::Skip("no library or binary".to_string()),
        );
    }
    let mut args = vec!["test", "--locked", "-p", p.name.as_str()];
    if p.has_lib {
        args.push("--lib");
    }
    if p.has_bins {
        args.push("--bins");
    }
    Step::new(name, format!("`{}` changed", p.name), cargo(&args))
}

/// G1c: for the reached crates with a `cuda` feature, clippy, the tests and each example's
/// smoke run with the feature on, the tests and examples with `TETERA_CUDA=1`. Without the
/// feature, a crate's CUDA code isn't compiled, so the other steps never see it.
fn cuda_steps(opts: &Options, reached: &[&PackageInfo]) -> Vec<Step> {
    let with_cuda: Vec<&PackageInfo> = reached.iter().copied().filter(|p| p.cuda).collect();
    if with_cuda.is_empty() {
        let reason = if opts.cuda {
            "--cuda was given, but no reached package has a `cuda` feature"
        } else {
            "no reached package has a `cuda` feature"
        };
        return vec![Step::new(
            "cuda",
            "the CUDA twins",
            Action::Skip(reason.to_string()),
        )];
    }
    let names: Vec<&str> = with_cuda.iter().map(|p| p.name.as_str()).collect();
    let why = format!("reached with a `cuda` feature: {}", names.join(", "));
    let features: Vec<String> = names.iter().map(|n| format!("{n}/cuda")).collect();
    let select: Vec<&str> = names
        .iter()
        .zip(&features)
        .flat_map(|(name, feature)| ["-p", *name, "--features", feature.as_str()])
        .collect();
    let on_gpu = |mut action: Action| {
        if let Action::Cargo { env, .. } = &mut action {
            env.push(("TETERA_CUDA".to_string(), "1".to_string()));
        }
        action
    };

    let mut clippy = vec!["clippy", "--locked", "--all-targets"];
    clippy.extend(&select);
    clippy.extend(["--", "-D", "warnings"]);
    let mut test = vec!["test", "--locked"];
    test.extend(&select);
    let mut steps = vec![
        Step::new("cuda clippy", why.clone(), cargo(&clippy)),
        Step::new("cuda tests", why, on_gpu(cargo(&test))),
    ];
    for p in &with_cuda {
        let feature = format!("{}/cuda", p.name);
        for example in &p.examples {
            let args = [
                "run",
                "--locked",
                "-p",
                &p.name,
                "--features",
                &feature,
                "--example",
                example,
                "--",
                "--smoke",
            ];
            let mut action = on_gpu(cargo(&args));
            if let Action::Cargo { limit_secs, .. } = &mut action {
                *limit_secs = Some(SMOKE_LIMIT_SECS);
            }
            steps.push(Step::new(
                format!("cuda smoke {}/{example}", p.name),
                format!("an example of `{}`, with CUDA", p.name),
                action,
            ));
        }
    }
    steps
}

/// G1w: the app's steps (P4.01a), when the change reaches it. `npm ci` when `node_modules`
/// wasn't made from the lock; lint and Prettier's check; the type check; Vitest; and from the
/// phase gate up, the build, the licences and the advisories (P4.01a′). The phase gate runs
/// Vitest side by side too, as it does the test binaries.
fn web_steps(opts: &Options, reach: &Reach) -> Vec<Step> {
    let why = match &reach.web {
        _ if opts.level.on_fresh_clone() => "a checkpoint runs everything".to_string(),
        Some(why) => why.clone(),
        None => {
            return vec![Step::new(
                "web",
                "the app's lint, types, tests and build",
                Action::Skip("the change reaches no file of the app, in `web/`".to_string()),
            )];
        }
    };
    let npm = |script: &str| Action::Npm {
        args: ["run", script].map(str::to_string).to_vec(),
        limit_secs: NPM_LIMIT_SECS,
    };
    let mut steps = vec![
        Step::new("web npm ci", why.clone(), Action::NpmCi),
        Step::new("web lint", why.clone(), npm("lint")),
        Step::new("web types", why.clone(), npm("typecheck")),
        Step::new("web tests", why.clone(), npm("test")),
    ];
    if opts.level != Level::Quick {
        let xtask = |task: &str| cargo(&["xtask", "web", task]);
        steps.push(Step::new("web build", why.clone(), npm("build")));
        steps.push(Step::new(
            "web licences",
            format!("{why}; what ships by deny.toml's list, the tools also MPL-2.0, BlueOak or Python-2.0"),
            xtask("licences"),
        ));
        steps.push(Step::new(
            "web advisories",
            format!("{why}; none in what ships, a tool's only if listed"),
            xtask("advisories"),
        ));
        // The debug server: the API's document comes from it (P4.03a), and the specs serve it;
        // and the fixture extensions two specs install on theirs (P4.03a′, P4.07c′).
        let mut server = vec!["build", "--locked", "-p", crate::e2e::SERVER];
        server.extend(
            crate::e2e::FIXTURES
                .iter()
                .flat_map(|fixture| ["-p", *fixture]),
        );
        steps.push(Step::new(
            "web server",
            "the debug server: the API's document, and each spec's servers; and the fixture extensions two specs install",
            cargo(&server),
        ));
        steps.push(Step::new(
            "web api",
            format!("{why}; the API's types made again from the server's document, and compared"),
            npm("api:check"),
        ));
        steps.push(e2e_step(&reach.specs));
    }
    if opts.level == Level::Milestone {
        for suite in crate::web::SUITES {
            steps.push(Step::new(
                format!("web {}", suite.name),
                suite.about,
                Action::Npm {
                    args: vec!["run".to_string(), suite.script.to_string()],
                    limit_secs: suite.limit_secs,
                },
            ));
        }
    }
    if opts.level == Level::Phase {
        steps.push(Step::new(
            "web stress",
            format!("{why}; Vitest {STRESS_REPEATS} times side by side, on 2 CPUs each"),
            Action::WebStress {
                repeats: STRESS_REPEATS,
            },
        ));
    }
    steps
}

/// The app's end-to-end specs the change reaches, on the debug server, after the app's build
/// (P4.01b, ADR-0036).
fn e2e_step(specs: &Specs) -> Step {
    let (files, why) = match specs {
        Specs::None => {
            return Step::new(
                "web e2e",
                "the app's end-to-end specs",
                Action::Skip("the change reaches no spec".to_string()),
            );
        }
        Specs::All(why) => (&[][..], format!("{why}; every spec")),
        Specs::Some(files, why) => (&files[..], format!("{why}; {}", files.join(", "))),
    };
    let mut args = vec!["run".to_string(), "e2e".to_string()];
    if !files.is_empty() {
        args.push("--".to_string());
        args.extend(files.iter().cloned());
    }
    Step::new(
        "web e2e",
        why,
        Action::Npm {
            args,
            limit_secs: E2E_LIMIT_SECS,
        },
    )
}

/// The Python SDK's tests, and each first-party Python extension's own, by pytest in its own
/// environment.
fn pytest_steps(why: &str) -> Vec<Step> {
    let pytest = |dir: &str| Action::Uv {
        args: ["run", "--locked", "--directory", dir, "pytest"]
            .map(str::to_string)
            .to_vec(),
        limit_secs: PYTEST_LIMIT_SECS,
    };
    let mut steps = vec![Step::new(
        "python sdk",
        format!("the Python SDK's tests; {why}"),
        pytest(PYTHON_SDK),
    )];
    for dir in PYTHON_EXTENSIONS {
        let name = dir.rsplit('/').next().unwrap_or(dir);
        steps.push(Step::new(
            format!("python {name}"),
            format!("`{name}`'s own tests; {why}"),
            pytest(dir),
        ));
    }
    steps
}

/// G1p: the Python SDK's tests; and with `TETERA_PYTHON=1`, the tests of the packages whose
/// tests run Python, and the smoke runs of their examples that do. All of them when the change
/// reaches Python code, and otherwise those it reaches.
fn python_steps(
    opts: &Options,
    reach: &Reach,
    packages: &[PackageInfo],
    reached: &[&PackageInfo],
) -> Vec<Step> {
    let whole = opts.level.on_fresh_clone();
    let every = match &reach.python {
        _ if whole => Some("a checkpoint runs everything".to_string()),
        Some(why) => Some(why.clone()),
        None => opts.python.then(|| "--python was given".to_string()),
    };
    let with_python: Vec<(&PackageInfo, &Vec<String>)> = packages
        .iter()
        .filter(|p| every.is_some() || reached.contains(p))
        .filter_map(|p| p.python.as_ref().map(|examples| (p, examples)))
        .collect();
    let names: Vec<&str> = with_python.iter().map(|(p, _)| p.name.as_str()).collect();
    let why = match every {
        Some(why) => why,
        None if names.is_empty() => {
            return vec![Step::new(
                "python",
                "the Python SDK and what runs Python",
                Action::Skip("the change reaches no Python".to_string()),
            )];
        }
        None => format!("reached, and its tests run Python: {}", names.join(", ")),
    };
    let mut steps = pytest_steps(&why);
    if names.is_empty() {
        return steps;
    }
    let with_switch = |args: &[&str], limit: Option<u64>| {
        let mut action = cargo(args);
        if let Action::Cargo {
            env, limit_secs, ..
        } = &mut action
        {
            env.push(("TETERA_PYTHON".to_string(), "1".to_string()));
            *limit_secs = limit;
        }
        action
    };
    let mut test = vec!["test", "--locked"];
    test.extend(names.iter().flat_map(|name| ["-p", name]));
    steps.push(Step::new("python tests", why, with_switch(&test, None)));
    for (p, examples) in with_python {
        for example in examples {
            let args = [
                "run",
                "--locked",
                "-p",
                &p.name,
                "--example",
                example,
                "--",
                "--smoke",
            ];
            steps.push(Step::new(
                format!("python smoke {}/{example}", p.name),
                format!("an example of `{}`, with Python", p.name),
                with_switch(&args, Some(SMOKE_LIMIT_SECS)),
            ));
        }
    }
    steps
}

fn selection(whole: bool, reached: &[&PackageInfo]) -> Vec<String> {
    if whole {
        return vec!["--workspace".to_string()];
    }
    reached
        .iter()
        .flat_map(|p| ["-p".to_string(), p.name.clone()])
        .collect()
}

fn describe(reached: &[&PackageInfo]) -> String {
    let names: Vec<&str> = reached.iter().map(|p| p.name.as_str()).collect();
    match names.len() {
        0 => "nothing is reached".to_string(),
        1..=5 => format!("reached: {}", names.join(", ")),
        n => format!("reached: {} and {} more", names[..4].join(", "), n - 4),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(name: &str, examples: &[&str], cuda: bool) -> PackageInfo {
        PackageInfo {
            name: name.to_string(),
            has_lib: name != "xtask-bin-only",
            has_bins: name == "xtask" || name == "xtask-bin-only",
            examples: examples.iter().map(|e| e.to_string()).collect(),
            cuda,
            python: None,
        }
    }

    fn workspace() -> Vec<PackageInfo> {
        vec![
            info("tetera-core", &["hello"], false),
            info("tetera-compute", &["info"], true),
            info("xtask", &[], false),
        ]
    }

    fn reach(names: &[&str]) -> Reach {
        Reach {
            everything: None,
            packages: names
                .iter()
                .map(|n| (n.to_string(), "changed".to_string()))
                .collect(),
            python: None,
            web: None,
            specs: Specs::None,
        }
    }

    /// The workspace, and two packages whose tests run Python.
    fn with_python() -> Vec<PackageInfo> {
        let python = |name: &str, examples: &[&str]| PackageInfo {
            python: Some(examples.iter().map(|e| e.to_string()).collect()),
            ..info(name, &["plain"], false)
        };
        let mut all = workspace();
        all.push(python("tetera-ext", &[]));
        all.push(python("tetera-shm", &["segment"]));
        all
    }

    /// The names of the Python steps among `steps`.
    fn python_names(steps: &[Step]) -> Vec<&str> {
        let mut found = names(steps);
        found.retain(|name| name.starts_with("python"));
        found
    }

    /// The first step called `name`'s Python action.
    fn action<'a>(steps: &'a [Step], name: &str) -> &'a Action {
        &steps.iter().find(|s| s.name == name).unwrap().action
    }

    fn names(steps: &[Step]) -> Vec<&str> {
        steps.iter().map(|s| s.name.as_str()).collect()
    }

    #[test]
    fn quick_lints_and_unit_tests_the_changed_packages_only() {
        let steps = plan(
            &Options::new(Level::Quick),
            &reach(&["tetera-core"]),
            &workspace(),
        );
        assert_eq!(
            names(&steps),
            [
                "fmt",
                "layering",
                "links",
                "clippy",
                "unit tests tetera-core",
                "web"
            ]
        );
        assert_eq!(
            steps[4].action,
            cargo(&["test", "--locked", "-p", "tetera-core", "--lib"])
        );
        let Action::Cargo { args, .. } = &steps[3].action else {
            panic!()
        };
        assert!(args.windows(2).any(|w| w == ["-p", "tetera-core"]));
        assert!(!args.contains(&"tetera-compute".to_string()));
    }

    #[test]
    fn quick_with_nothing_reached_still_checks_formatting_and_layers() {
        let steps = plan(&Options::new(Level::Quick), &reach(&[]), &workspace());
        assert_eq!(
            names(&steps),
            ["fmt", "layering", "links", "clippy", "tests", "web"]
        );
        assert!(matches!(steps[3].action, Action::Skip(_)));
    }

    #[test]
    fn phase_runs_tests_smoke_docs_deny_stress_and_cuda_for_the_reach() {
        let steps = plan(
            &Options::new(Level::Phase),
            &reach(&["tetera-core", "tetera-compute"]),
            &workspace(),
        );
        assert_eq!(
            names(&steps),
            [
                "fmt",
                "layering",
                "links",
                "clippy",
                "tests",
                "smoke tetera-core/hello",
                "smoke tetera-compute/info",
                "docs",
                "deny",
                "stress",
                "cuda clippy",
                "cuda tests",
                "cuda smoke tetera-compute/info",
                "python",
                "web"
            ]
        );
        let smoke = &steps[5].action;
        assert_eq!(
            *smoke,
            Action::Cargo {
                args: [
                    "run",
                    "--locked",
                    "-p",
                    "tetera-core",
                    "--example",
                    "hello",
                    "--",
                    "--smoke"
                ]
                .iter()
                .map(|s| s.to_string())
                .collect(),
                env: vec![],
                limit_secs: Some(SMOKE_LIMIT_SECS),
            }
        );
        let Action::Cargo { env, .. } = &steps[7].action else {
            panic!()
        };
        assert_eq!(
            env,
            &[("RUSTDOCFLAGS".to_string(), "-D warnings".to_string())]
        );
        assert_eq!(
            steps[9].action,
            Action::Stress {
                packages: vec!["tetera-core".into(), "tetera-compute".into()],
                repeats: 3
            }
        );
        let Action::Cargo { args, env, .. } = &steps[10].action else {
            panic!("{:?}", steps[10])
        };
        assert!(
            args.windows(4)
                .any(|w| w == ["-p", "tetera-compute", "--features", "tetera-compute/cuda"]),
            "{args:?}"
        );
        assert_eq!(args.last().map(String::as_str), Some("warnings"));
        assert!(env.is_empty(), "clippy needs no GPU");
        let Action::Cargo { args, env, .. } = &steps[11].action else {
            panic!("{:?}", steps[11])
        };
        assert_eq!(args[0], "test");
        assert_eq!(env, &[("TETERA_CUDA".to_string(), "1".to_string())]);
        let Action::Cargo {
            args,
            env,
            limit_secs,
        } = &steps[12].action
        else {
            panic!("{:?}", steps[12])
        };
        assert_eq!(
            args,
            &[
                "run",
                "--locked",
                "-p",
                "tetera-compute",
                "--features",
                "tetera-compute/cuda",
                "--example",
                "info",
                "--",
                "--smoke"
            ]
        );
        assert_eq!((env.len(), *limit_secs), (1, Some(SMOKE_LIMIT_SECS)));
    }

    #[test]
    fn phase_with_nothing_reached_still_checks_the_licences() {
        let steps = plan(&Options::new(Level::Phase), &reach(&[]), &workspace());
        assert_eq!(
            names(&steps),
            [
                "fmt", "layering", "links", "clippy", "tests", "deny", "python", "web"
            ]
        );
        assert!(matches!(steps[6].action, Action::Skip(_)));
        assert_eq!(
            steps[7].action,
            Action::Skip("the change reaches no file of the app, in `web/`".to_string())
        );
    }

    /// A reach of `names` and the app.
    fn with_web(names: &[&str]) -> Reach {
        Reach {
            web: Some("changed: `web/src/main.ts`".to_string()),
            ..reach(names)
        }
    }

    #[test]
    fn quick_on_the_app_alone_lints_types_and_tests_it_after_npm_ci() {
        let steps = plan(&Options::new(Level::Quick), &with_web(&[]), &workspace());
        assert_eq!(
            names(&steps),
            [
                "fmt",
                "layering",
                "links",
                "clippy",
                "tests",
                "web npm ci",
                "web lint",
                "web types",
                "web tests"
            ]
        );
        assert_eq!(steps[5].action, Action::NpmCi);
        assert_eq!(
            steps[6].action,
            Action::Npm {
                args: vec!["run".to_string(), "lint".to_string()],
                limit_secs: NPM_LIMIT_SECS,
            }
        );
        assert_eq!(steps[8].why, "changed: `web/src/main.ts`");
    }

    #[test]
    fn quick_on_a_package_and_the_app_checks_both() {
        let steps = plan(
            &Options::new(Level::Quick),
            &with_web(&["tetera-core"]),
            &workspace(),
        );
        let found = names(&steps);
        assert!(found.contains(&"unit tests tetera-core"));
        assert_eq!(
            found[found.len() - 4..],
            ["web npm ci", "web lint", "web types", "web tests"]
        );
    }

    #[test]
    fn phase_builds_checks_and_stresses_the_app_too() {
        for reached in [&[][..], &["tetera-core"][..]] {
            let steps = plan(
                &Options::new(Level::Phase),
                &with_web(reached),
                &workspace(),
            );
            let found = names(&steps);
            assert_eq!(
                found[found.len() - 11..],
                [
                    "web npm ci",
                    "web lint",
                    "web types",
                    "web tests",
                    "web build",
                    "web licences",
                    "web advisories",
                    "web server",
                    "web api",
                    "web e2e",
                    "web stress"
                ],
                "{reached:?}"
            );
            assert_eq!(
                action(&steps, "web e2e"),
                &Action::Skip("the change reaches no spec".to_string())
            );
            assert_eq!(
                action(&steps, "web licences"),
                &cargo(&["xtask", "web", "licences"])
            );
            // The API's types, whatever the change reaches of the app: the server's document is
            // made by the server built before them, with the fixtures two specs install.
            assert_eq!(
                action(&steps, "web server"),
                &cargo(&[
                    "build",
                    "--locked",
                    "-p",
                    "tetera-server",
                    "-p",
                    "ext-fixture-artifacts",
                    "-p",
                    "ext-fixture-workflow"
                ])
            );
            assert_eq!(
                action(&steps, "web api"),
                &Action::Npm {
                    args: ["run", "api:check"].map(str::to_string).to_vec(),
                    limit_secs: NPM_LIMIT_SECS,
                }
            );
            assert_eq!(
                action(&steps, "web stress"),
                &Action::WebStress {
                    repeats: STRESS_REPEATS
                }
            );
        }
    }

    #[test]
    fn the_specs_reached_run_after_the_apps_build_on_the_debug_server() {
        let some = Reach {
            specs: Specs::Some(
                vec!["e2e/a.spec.ts".to_string(), "e2e/b.spec.ts".to_string()],
                "changed: `web/src/a.ts`, which `e2e/a.spec.ts` covers".to_string(),
            ),
            ..with_web(&[])
        };
        let steps = plan(&Options::new(Level::Phase), &some, &workspace());
        let found = names(&steps);
        let at = |name: &str| found.iter().position(|n| *n == name).unwrap();
        assert!(at("web build") < at("web server"));
        assert!(at("web server") < at("web api") && at("web api") < at("web e2e"));
        let server = [
            "build",
            "--locked",
            "-p",
            "tetera-server",
            "-p",
            "ext-fixture-artifacts",
            "-p",
            "ext-fixture-workflow",
        ];
        assert_eq!(action(&steps, "web server"), &cargo(&server));
        assert_eq!(
            action(&steps, "web e2e"),
            &Action::Npm {
                args: ["run", "e2e", "--", "e2e/a.spec.ts", "e2e/b.spec.ts"]
                    .map(str::to_string)
                    .to_vec(),
                limit_secs: E2E_LIMIT_SECS,
            }
        );
        let step = steps.iter().find(|s| s.name == "web e2e").unwrap();
        assert!(
            step.why.ends_with("covers; e2e/a.spec.ts, e2e/b.spec.ts"),
            "{}",
            step.why
        );

        let mut opts = Options::new(Level::Checkpoint);
        opts.in_clone = true;
        let all = Reach {
            specs: Specs::All("G2 runs everything".to_string()),
            ..with_web(&[])
        };
        let steps = plan(&opts, &all, &workspace());
        assert_eq!(
            action(&steps, "web e2e"),
            &Action::Npm {
                args: vec!["run".to_string(), "e2e".to_string()],
                limit_secs: E2E_LIMIT_SECS,
            }
        );
        let quick = plan(&Options::new(Level::Quick), &all, &workspace());
        assert!(!names(&quick).contains(&"web e2e"), "not at G0");
        assert!(
            !names(&quick).contains(&"web api"),
            "not at G0, which builds no server"
        );
    }

    #[test]
    fn a_checkpoint_outside_its_clone_only_makes_the_clone() {
        let steps = plan(&Options::new(Level::Checkpoint), &reach(&[]), &workspace());
        assert_eq!(names(&steps), ["fresh clone"]);
        assert_eq!(steps[0].action, Action::FreshClone);
    }

    #[test]
    fn a_checkpoint_in_its_clone_runs_the_whole_workspace_without_stress() {
        let mut opts = Options::new(Level::Checkpoint);
        opts.in_clone = true;
        let steps = plan(&opts, &reach(&[]), &workspace());
        assert_eq!(
            names(&steps),
            [
                "fmt",
                "layering",
                "links",
                "clippy",
                "tests",
                "smoke tetera-core/hello",
                "smoke tetera-compute/info",
                "docs",
                "deny",
                "cuda clippy",
                "cuda tests",
                "cuda smoke tetera-compute/info",
                "python sdk",
                "python ext-py-nuclei",
                "web npm ci",
                "web lint",
                "web types",
                "web tests",
                "web build",
                "web licences",
                "web advisories",
                "web server",
                "web api",
                "web e2e",
                "mutants"
            ]
        );
        let Action::Cargo { args, .. } = &steps[4].action else {
            panic!()
        };
        assert_eq!(args, &["test", "--locked", "--workspace"]);
        assert!(matches!(steps.last().unwrap().action, Action::Skip(_)));

        opts.mutants_diff = Some(PathBuf::from("/tmp/change.diff"));
        let steps = plan(&opts, &reach(&[]), &workspace());
        assert_eq!(
            steps.last().unwrap().action,
            Action::Mutants {
                args: ["--in-diff", "/tmp/change.diff", "--jobs", MUTANTS_JOBS]
                    .iter()
                    .map(|a| a.to_string())
                    .collect()
            }
        );
    }

    #[test]
    fn a_reached_package_that_runs_python_brings_the_sdks_tests_its_own_and_its_examples() {
        let phase = Options::new(Level::Phase);
        let steps = plan(&phase, &reach(&["tetera-shm"]), &with_python());
        assert_eq!(
            python_names(&steps),
            [
                "python sdk",
                "python ext-py-nuclei",
                "python tests",
                "python smoke tetera-shm/segment"
            ]
        );
        // The SDK's tests, and each first-party extension's own, each in its own environment.
        for (name, dir) in [
            ("python sdk", PYTHON_SDK),
            ("python ext-py-nuclei", "extensions/python/ext-py-nuclei"),
        ] {
            assert_eq!(
                *action(&steps, name),
                Action::Uv {
                    args: ["run", "--locked", "--directory", dir, "pytest"]
                        .map(str::to_string)
                        .to_vec(),
                    limit_secs: PYTEST_LIMIT_SECS,
                }
            );
        }
        let switch = [("TETERA_PYTHON".to_string(), "1".to_string())];
        let Action::Cargo { args, env, .. } = action(&steps, "python tests") else {
            panic!()
        };
        assert_eq!(args, &["test", "--locked", "-p", "tetera-shm"]);
        assert_eq!(env, &switch);
        let Action::Cargo {
            args,
            env,
            limit_secs,
        } = action(&steps, "python smoke tetera-shm/segment")
        else {
            panic!()
        };
        assert_eq!(
            args[2..],
            ["-p", "tetera-shm", "--example", "segment", "--", "--smoke"]
        );
        assert_eq!(
            (env, *limit_secs),
            (&switch.to_vec(), Some(SMOKE_LIMIT_SECS))
        );
        // The same examples run without the switch too, and nothing else's tests run Python.
        assert!(names(&steps).contains(&"smoke tetera-shm/plain"));
        let steps = plan(&phase, &reach(&["tetera-core"]), &with_python());
        assert_eq!(python_names(&steps), ["python"]);
        assert!(matches!(action(&steps, "python"), Action::Skip(_)));
    }

    #[test]
    fn changed_python_code_brings_every_package_that_runs_python() {
        let mut change = reach(&[]);
        change.python = Some("changed: `python/a.py`".into());
        let every = [
            "python sdk",
            "python ext-py-nuclei",
            "python tests",
            "python smoke tetera-shm/segment",
        ];
        // Even with no package reached, and each step says why.
        let steps = plan(&Options::new(Level::Phase), &change, &with_python());
        assert_eq!(python_names(&steps), every);
        let Action::Cargo { args, .. } = action(&steps, "python tests") else {
            panic!()
        };
        assert_eq!(args[2..], ["-p", "tetera-ext", "-p", "tetera-shm"]);
        assert!(steps.iter().any(|s| s.why.contains("python/a.py")));
        change.packages = reach(&["tetera-core"]).packages;
        let steps = plan(&Options::new(Level::Phase), &change, &with_python());
        assert_eq!(python_names(&steps), every);
        // Before a commit, the SDK's own tests are enough, whatever else changed.
        for packages in [&["tetera-core"][..], &[]] {
            change.packages = reach(packages).packages;
            let steps = plan(&Options::new(Level::Quick), &change, &with_python());
            assert_eq!(
                python_names(&steps),
                ["python sdk", "python ext-py-nuclei"],
                "{packages:?}"
            );
        }
        let steps = plan(
            &Options::new(Level::Quick),
            &reach(&["tetera-shm"]),
            &with_python(),
        );
        assert!(python_names(&steps).is_empty(), "no Python code changed");
    }

    #[test]
    fn a_checkpoint_and_the_python_option_run_every_python_step() {
        let mut checkpoint = Options::new(Level::Checkpoint);
        checkpoint.in_clone = true;
        let mut asked = Options::new(Level::Phase);
        asked.python = true;
        for opts in [checkpoint, asked] {
            let steps = plan(&opts, &reach(&["tetera-core"]), &with_python());
            assert_eq!(
                python_names(&steps),
                [
                    "python sdk",
                    "python ext-py-nuclei",
                    "python tests",
                    "python smoke tetera-shm/segment"
                ],
                "{:?}",
                opts.level
            );
        }
    }

    #[test]
    fn a_milestone_adds_the_release_checks() {
        let mut opts = Options::new(Level::Milestone);
        opts.in_clone = true;
        let steps = plan(&opts, &reach(&[]), &workspace());
        assert!(names(&steps).ends_with(&["mutants", "licences", "release build", "perf", "soak"]));
        // The checkpoints' workflows, then E's and F's in Firefox, then axe on every route and
        // dialog, then the tabs' baselines, after the specs, at G3 alone (P4.12a, P4.12a′, P4.12b).
        let web: Vec<&str> = names(&steps)
            .into_iter()
            .filter(|name| name.starts_with("web"))
            .collect();
        assert!(
            web.ends_with(&[
                "web e2e",
                "web workflows",
                "web firefox",
                "web axe",
                "web baselines"
            ]),
            "{web:?}"
        );
        assert_eq!(
            action(&steps, "web firefox"),
            &Action::Npm {
                args: vec!["run".to_string(), "e2e:firefox".to_string()],
                limit_secs: 1_200,
            }
        );
        assert_eq!(
            action(&steps, "web axe"),
            &Action::Npm {
                args: vec!["run".to_string(), "e2e:axe".to_string()],
                limit_secs: 900,
            }
        );
        for level in [Level::Phase, Level::Checkpoint] {
            let mut opts = Options::new(level);
            opts.in_clone = level.on_fresh_clone();
            let steps = plan(&opts, &with_web(&[]), &workspace());
            for suite in ["web workflows", "web firefox", "web axe", "web baselines"] {
                assert!(!names(&steps).contains(&suite), "{level:?}: {suite}");
            }
        }
        // The budgets, and an hour's soak, each run for real (P1.21).
        let args = |name: &str| match &steps.iter().find(|s| s.name == name).unwrap().action {
            Action::Cargo { args, .. } => args.join(" "),
            other => panic!("{name}: {other:?}"),
        };
        assert_eq!(args("perf"), "xtask perf");
        assert_eq!(args("soak"), "xtask soak --hours 1");
    }

    #[test]
    fn a_package_without_a_library_runs_its_binaries_tests() {
        let step = unit_tests(&info("xtask-bin-only", &[], false));
        assert_eq!(
            step.action,
            cargo(&["test", "--locked", "-p", "xtask-bin-only", "--bins"])
        );
    }

    #[test]
    fn long_reaches_are_shortened() {
        let many: Vec<PackageInfo> = (0..7).map(|i| info(&format!("p{i}"), &[], false)).collect();
        let refs: Vec<&PackageInfo> = many.iter().collect();
        assert_eq!(describe(&refs), "reached: p0, p1, p2, p3 and 3 more");
    }

    #[test]
    fn levels_read_and_print_their_names() {
        for level in [
            Level::Quick,
            Level::Phase,
            Level::Checkpoint,
            Level::Milestone,
        ] {
            assert_eq!(Level::parse(level.name()), Some(level));
        }
        assert_eq!(Level::parse("full"), None);
        assert_eq!(Level::Checkpoint.gate(), "G2");
    }
}
