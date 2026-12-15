//! The app's side of the gates (P4.01a, ADR-0035): where it is, and whether its `node_modules`
//! must be made again from the lock before its checks run; and the checkpoints' workflows, run
//! on their own (P4.12a).

use crate::app::Cmd;
use crate::{e2e, exec, stress};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Instant;

/// The app's folder, from the workspace's root.
pub const DIR: &str = "web";

/// What the gate leaves in `node_modules` after `npm ci`: a copy of the lock it was made from.
pub const RECORD: &str = "node_modules/.tetera-lock.json";

/// The lock.
pub const LOCK: &str = "package-lock.json";

/// The npm script that runs the checkpoints' workflows, Playwright's project `workflows`
/// (P4.12a, ADR-0036).
pub const WORKFLOWS: &str = "e2e:workflows";

/// Whether the repository at `root` holds the app: its `package.json`. A workspace without it,
/// such as the gate's own tests' scratch workspaces, has no app to check.
pub fn present(root: &Path) -> bool {
    root.join(DIR).join("package.json").is_file()
}

/// npm, or the program `TETERA_NPM` names.
pub fn npm() -> String {
    std::env::var("TETERA_NPM").unwrap_or_else(|_| "npm".to_string())
}

/// Why `npm ci` must run, given the lock, the gate's record of the lock `node_modules` was made
/// from, and whether `node_modules` is there; `None` when it matches the lock.
pub fn ci_reason(lock: &[u8], record: Option<&[u8]>, has_modules: bool) -> Option<&'static str> {
    if !has_modules {
        Some("`node_modules` is missing")
    } else if record.is_none() {
        Some("`node_modules` has no record of the lock it was made from")
    } else if record != Some(lock) {
        Some("the lock changed since `node_modules` was made")
    } else {
        None
    }
}

/// Why `npm ci` must run in the app's folder `web`, or `None`.
pub fn ci_needed(web: &Path) -> Result<Option<&'static str>, String> {
    let lock = std::fs::read(web.join(LOCK))
        .map_err(|e| format!("can't read {}: {e}", web.join(LOCK).display()))?;
    let record = std::fs::read(web.join(RECORD)).ok();
    Ok(ci_reason(
        &lock,
        record.as_deref(),
        web.join("node_modules").is_dir(),
    ))
}

/// Records that `node_modules` in `web` was made from its lock, after `npm ci`.
pub fn record_lock(web: &Path) -> Result<(), String> {
    std::fs::copy(web.join(LOCK), web.join(RECORD))
        .map(drop)
        .map_err(|e| {
            format!(
                "can't record the lock in {}: {e}",
                web.join(RECORD).display()
            )
        })
}

/// Vitest in `web`, `repeats` times side by side, each pinned to two CPUs as the test binaries'
/// stress runs are (P4.01a′). Returns whether all passed, and a line for the summary; each run's
/// tail goes to `log`.
pub fn stress(web: &Path, repeats: usize, log: &Path) -> Result<(bool, String), String> {
    let cpus = std::thread::available_parallelism().map_or(1, |n| n.get());
    let slots = stress::slots(repeats, cpus);
    let results: Vec<(bool, String)> = std::thread::scope(|scope| {
        let runs: Vec<_> = (0..repeats)
            .map(|k| {
                scope.spawn(move || {
                    let pin = stress::cpus_of_slot(k % slots, cpus);
                    let start = Instant::now();
                    let out = Command::new("taskset")
                        .args(["-c", &pin, "npx", "--no-install", "vitest", "run"])
                        .current_dir(web)
                        .env("NO_COLOR", "1")
                        .stdin(Stdio::null())
                        .output();
                    let took = exec::human(start.elapsed());
                    match out {
                        Ok(o) if o.status.success() => (
                            true,
                            format!("pass vitest #{} on CPUs {pin}, {took}\n", k + 1),
                        ),
                        Ok(o) => (
                            false,
                            format!(
                                "FAIL vitest #{} on CPUs {pin}, {took}\n{}{}\n",
                                k + 1,
                                String::from_utf8_lossy(&o.stdout),
                                String::from_utf8_lossy(&o.stderr)
                            ),
                        ),
                        Err(e) => (false, format!("vitest #{} didn't start: {e}\n", k + 1)),
                    }
                })
            })
            .collect();
        runs.into_iter()
            .map(|r| r.join().unwrap_or((false, "a run panicked\n".to_string())))
            .collect()
    });
    let failed = results.iter().filter(|(passed, _)| !passed).count();
    for (_, line) in &results {
        exec::append(log, line).map_err(|e| e.to_string())?;
    }
    let note = format!("Vitest × {repeats} on {slots} slots of 2 CPUs; {failed} failed");
    Ok((failed == 0, note))
}

/// What `cargo xtask web workflows` runs in the workspace at `root` (P4.12a): `npm ci` when
/// `install` says so; the debug server and the fixture extensions the specs install; the app's
/// build; then npm's `script`, a suite of Playwright's on them.
pub fn suite(root: &Path, script: &str, install: bool) -> Vec<Cmd> {
    let web = root.join(DIR);
    let mut server = vec!["build", "--locked", "-p", e2e::SERVER];
    server.extend(e2e::FIXTURES.iter().flat_map(|fixture| ["-p", *fixture]));
    let mut cmds = Vec::new();
    if install {
        cmds.push(Cmd::new(npm(), &["ci"], &web));
    }
    cmds.push(Cmd::new("cargo", &server, root));
    cmds.push(Cmd::new(npm(), &["run", "build"], &web));
    cmds.push(Cmd::new(npm(), &["run", script], &web));
    cmds
}

/// `cargo xtask web workflows`: the checkpoints' workflows, after what they need is built.
/// Whether they passed.
pub fn workflows(root: &Path) -> Result<bool, String> {
    let web = root.join(DIR);
    for cmd in suite(root, WORKFLOWS, ci_needed(&web)?.is_some()) {
        println!("web: {cmd}");
        let status = cmd
            .command()
            .status()
            .map_err(|e| format!("{} didn't start: {e}", cmd.program))?;
        if !status.success() {
            return Ok(false);
        }
        if cmd.args == ["ci"] {
            record_lock(&web)?;
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_workflows_run_on_the_debug_server_and_the_apps_build_made_first() {
        let root = Path::new("/w");
        let shown = |cmds: Vec<Cmd>| {
            cmds.iter()
                .map(|c| format!("{} in {}", c, c.dir.display()))
                .collect::<Vec<_>>()
        };
        let npm = npm();
        assert_eq!(
            shown(suite(root, WORKFLOWS, false)),
            [
                "cargo build --locked -p tetera-server -p ext-fixture-artifacts -p ext-fixture-workflow in /w".to_string(),
                format!("{npm} run build in /w/web"),
                format!("{npm} run e2e:workflows in /w/web"),
            ]
        );
        // `node_modules` made again first, when it wasn't made from the lock.
        assert_eq!(
            shown(suite(root, WORKFLOWS, true))[0],
            format!("{npm} ci in /w/web")
        );
    }

    #[test]
    fn npm_ci_runs_when_node_modules_is_missing_unrecorded_or_older_than_the_lock() {
        let lock = b"{\"lockfileVersion\": 3}";
        assert_eq!(
            ci_reason(lock, None, false),
            Some("`node_modules` is missing")
        );
        assert_eq!(
            ci_reason(lock, Some(lock), false),
            Some("`node_modules` is missing")
        );
        assert_eq!(
            ci_reason(lock, None, true),
            Some("`node_modules` has no record of the lock it was made from")
        );
        assert_eq!(
            ci_reason(lock, Some(b"{}"), true),
            Some("the lock changed since `node_modules` was made")
        );
        assert_eq!(ci_reason(lock, Some(lock), true), None);
    }

    #[test]
    fn the_app_is_present_when_its_package_is() {
        let root = std::env::temp_dir().join(format!("xtask-web-app-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(DIR)).unwrap();
        assert!(!present(&root), "a folder alone");
        std::fs::write(root.join(DIR).join("package.json"), "{}").unwrap();
        assert!(present(&root));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_record_is_read_and_written_beside_the_modules() {
        let dir = std::env::temp_dir().join(format!("xtask-web-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("node_modules")).unwrap();
        assert!(ci_needed(&dir).unwrap_err().contains("package-lock.json"));
        std::fs::write(dir.join(LOCK), "{\"a\": 1}").unwrap();
        assert!(ci_needed(&dir).unwrap().is_some());
        record_lock(&dir).unwrap();
        assert_eq!(ci_needed(&dir).unwrap(), None);
        std::fs::write(dir.join(LOCK), "{\"a\": 2}").unwrap();
        assert_eq!(
            ci_needed(&dir).unwrap(),
            Some("the lock changed since `node_modules` was made")
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
