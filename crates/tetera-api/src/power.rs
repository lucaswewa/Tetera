//! Power (P1.20c, plan §6.14, [ADR-0024]): restart the service, restart WSL, and reboot or
//! shut down the Windows PC, each confirmed in two steps, logged, and with a dry run that
//! executes nothing.
//!
//! - **The commands** are [`PowerOptions::commands`]': `systemctl restart --no-block` for the
//!   service; for WSL, a Windows task that shuts it down and starts it again, run by
//!   `schtasks.exe`; for the PC, `shutdown.exe`, through WSL's interop.
//! - **Two steps:** [`Power::request`] answers with a token, which [`Power::confirm`] must give
//!   back within [`CONFIRM_WITHIN`], once; only then do the commands run.
//! - **A dry run** goes through both steps and logs each command instead of running it. A
//!   request asks for one, or the server makes every request one (`[power] dry_run`).
//! - **A hardware job** queued or running refuses a request, and its confirmation, naming the
//!   job, unless the request is forced (P4.11d): an action would cut it short. A dry run is
//!   refused too, so that it shows what the action would meet.
//! - **The runner** runs a command: [`Spawn`], in the server binary; [`Refuse`], which refuses
//!   every one, in the servers tests and examples build.
//!
//! [ADR-0024]: ../../../docs/adr/0024-power-actions-under-wsl2.md

use crate::error;
use anyhow::Context;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::io::Read;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};
use teta_wot::prelude::*;
use tetera_core::{Error, Result, UtcTime};
use tetera_jobs::{Job, JobKind, JobService};

/// How long a request waits for its confirmation.
pub const CONFIRM_WITHIN: Duration = Duration::from_secs(30);

/// A power action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum PowerAction {
    /// Restart Tetera's service.
    RestartService,
    /// Restart WSL, and with it the service.
    RestartWsl,
    /// Reboot the Windows PC.
    Reboot,
    /// Shut the Windows PC down.
    Shutdown,
}

impl PowerAction {
    /// Every action, in the Power tab's order.
    pub const ALL: [Self; 4] = [
        Self::RestartService,
        Self::RestartWsl,
        Self::Reboot,
        Self::Shutdown,
    ];

    /// Its name, as the API takes it.
    pub fn name(self) -> &'static str {
        match self {
            Self::RestartService => "restart_service",
            Self::RestartWsl => "restart_wsl",
            Self::Reboot => "reboot",
            Self::Shutdown => "shutdown",
        }
    }

    /// What it does, for a person.
    pub fn what(self) -> &'static str {
        match self {
            Self::RestartService => {
                "Restarts Tetera's service: unfinished work is cancelled, and it is back in seconds"
            }
            Self::RestartWsl => {
                "Restarts WSL, and with it the service, through a Windows task: every Linux process stops"
            }
            Self::Reboot => "Reboots the Windows PC, and with it WSL and the service",
            Self::Shutdown => "Shuts the Windows PC down: someone must switch it on again",
        }
    }
}

impl fmt::Display for PowerAction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// The power actions' options: `[power]`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
#[serde(default, deny_unknown_fields)]
pub struct PowerOptions {
    /// Every request a dry run, whatever it asks: for a server that mustn't act.
    pub dry_run: bool,
    /// The service's systemd unit.
    pub unit: String,
    /// Whether the unit is the user's, `systemctl --user`, rather than the system's.
    pub user_unit: bool,
    /// Windows's `System32`, through WSL's interop.
    pub windows: PathBuf,
    /// The Windows task that restarts WSL.
    pub wsl_task: String,
    /// Seconds Windows waits before it reboots or shuts down, in which `shutdown.exe /a`
    /// cancels it.
    pub delay_s: u32,
}

impl Default for PowerOptions {
    /// Acting, on `tetera.service`, Windows in `/mnt/c/Windows/System32`, its task
    /// `Tetera restart WSL`, and 5 s before a reboot or a shutdown.
    fn default() -> Self {
        Self {
            dry_run: false,
            unit: "tetera.service".into(),
            user_unit: false,
            windows: PathBuf::from("/mnt/c/Windows/System32"),
            wsl_task: "Tetera restart WSL".into(),
            delay_s: 5,
        }
    }
}

impl PowerOptions {
    /// The commands `action` runs, in order.
    pub fn commands(&self, action: PowerAction) -> Vec<Command> {
        let windows = |program: &str, args: &[&str]| Command {
            program: self.windows.join(program),
            args: args.iter().map(ToString::to_string).collect(),
            dir: Some(self.windows.clone()),
        };
        let delay = self.delay_s.to_string();
        match action {
            PowerAction::RestartService => {
                let mut args = Vec::new();
                if self.user_unit {
                    args.push("--user".to_string());
                }
                args.extend(["restart", "--no-block", &self.unit].map(String::from));
                vec![Command {
                    program: PathBuf::from("systemctl"),
                    args,
                    dir: None,
                }]
            }
            PowerAction::RestartWsl => {
                vec![windows("schtasks.exe", &["/Run", "/TN", &self.wsl_task])]
            }
            PowerAction::Reboot => vec![windows(
                "shutdown.exe",
                &["/r", "/t", &delay, "/c", "Tetera: the PC restarts"],
            )],
            PowerAction::Shutdown => vec![windows(
                "shutdown.exe",
                &["/s", "/t", &delay, "/c", "Tetera: the PC shuts down"],
            )],
        }
    }
}

/// A command a power action runs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Command {
    /// The program: a name `PATH` finds, or a path.
    pub program: PathBuf,
    /// Its arguments.
    pub args: Vec<String>,
    /// Its working folder, if not the server's.
    pub dir: Option<PathBuf>,
}

impl fmt::Display for Command {
    /// As a shell would take it: an argument with a space or a quote in it quoted.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let quoted = |s: &str| {
            if s.is_empty() || s.contains([' ', '"', '\'']) {
                format!("'{}'", s.replace('\'', r"'\''"))
            } else {
                s.to_string()
            }
        };
        write!(f, "{}", quoted(&self.program.to_string_lossy()))?;
        for arg in &self.args {
            write!(f, " {}", quoted(arg))?;
        }
        Ok(())
    }
}

/// What runs a power action's commands.
pub trait Runner: Send + Sync {
    /// Runs `command` to its end: its output, or why it failed.
    fn run(&self, command: &Command) -> Result<String>;
}

/// Runs each command as a process, and waits for it, within `within`.
#[derive(Debug, Clone, Copy)]
pub struct Spawn {
    /// How long a command may take.
    pub within: Duration,
}

impl Default for Spawn {
    /// Within 10 s: each command only asks something else to act, and returns.
    fn default() -> Self {
        Self {
            within: Duration::from_secs(10),
        }
    }
}

impl Runner for Spawn {
    fn run(&self, command: &Command) -> Result<String> {
        let mut process = std::process::Command::new(&command.program);
        process
            .args(&command.args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        if let Some(dir) = &command.dir {
            process.current_dir(dir);
        }
        let child = process
            .spawn()
            .map_err(|e| Error::hardware(format!("`{command}` won't start: {e}")))?;
        let (sent, came) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = sent.send(child.wait_with_output());
        });
        let text = |bytes: &[u8]| {
            String::from_utf8_lossy(bytes)
                .replace('\r', "")
                .trim()
                .to_string()
        };
        match came.recv_timeout(self.within) {
            Ok(Ok(out)) if out.status.success() => Ok(text(&out.stdout)),
            Ok(Ok(out)) => Err(Error::hardware(format!(
                "`{command}` failed, {}: {}",
                out.status,
                text(&out.stderr)
            ))),
            Ok(Err(e)) => Err(Error::hardware(format!("`{command}`: {e}"))),
            Err(_) => Err(Error::timeout(format!(
                "`{command}` didn't finish within {} s",
                self.within.as_secs_f64()
            ))),
        }
    }
}

/// Refuses every command: the runner of a server that mustn't act, as those tests and
/// examples build are.
#[derive(Debug, Clone, Copy, Default)]
pub struct Refuse;

impl Runner for Refuse {
    fn run(&self, command: &Command) -> Result<String> {
        Err(Error::invalid_argument(format!(
            "this server acts on no power, so `{command}` wasn't run: only tetera-server's does"
        )))
    }
}

/// A request, waiting for its confirmation.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Request {
    /// What confirms it, once.
    pub token: String,
    /// The action.
    pub action: PowerAction,
    /// Whether it is a dry run.
    pub dry_run: bool,
    /// The commands it would run.
    pub commands: Vec<String>,
    /// When it expires, unconfirmed.
    pub expires: UtcTime,
}

/// A confirmed request's end.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Outcome {
    /// The action.
    pub action: PowerAction,
    /// Whether it was a dry run, which ran nothing.
    pub dry_run: bool,
    /// The commands it ran, or would have.
    pub commands: Vec<String>,
    /// Each command's output, none for a dry run.
    pub output: Vec<String>,
}

/// An action as the Power tab shows it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct ActionInfo {
    /// The action.
    pub action: PowerAction,
    /// What it does.
    pub what: String,
    /// The commands it runs.
    pub commands: Vec<String>,
}

/// The actions, and whether the server makes every one a dry run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema)]
pub struct Actions {
    /// Every request a dry run.
    pub dry_run: bool,
    /// How long a request waits for its confirmation, s.
    pub confirm_within_s: f64,
    /// Each action.
    pub actions: Vec<ActionInfo>,
}

/// A request not yet confirmed.
#[derive(Debug, Clone)]
struct Pending {
    token: String,
    action: PowerAction,
    dry_run: bool,
    force: bool,
    made: Instant,
}

/// The power actions: their options, their runner, and the requests waiting.
pub struct Power {
    options: PowerOptions,
    runner: Arc<dyn Runner>,
    pending: Mutex<Vec<Pending>>,
}

impl fmt::Debug for Power {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Power")
            .field("options", &self.options)
            .finish_non_exhaustive()
    }
}

impl Power {
    /// The power actions as `options` says, run by `runner`.
    pub fn new(options: PowerOptions, runner: Arc<dyn Runner>) -> Self {
        Self {
            options,
            runner,
            pending: Mutex::new(Vec::new()),
        }
    }

    /// Their options.
    pub fn options(&self) -> &PowerOptions {
        &self.options
    }

    /// Each action, what it does and its commands.
    pub fn actions(&self) -> Actions {
        Actions {
            dry_run: self.options.dry_run,
            confirm_within_s: CONFIRM_WITHIN.as_secs_f64(),
            actions: PowerAction::ALL
                .iter()
                .map(|&action| ActionInfo {
                    action,
                    what: action.what().into(),
                    commands: self.lines(action),
                })
                .collect(),
        }
    }

    fn lines(&self, action: PowerAction) -> Vec<String> {
        self.options
            .commands(action)
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    /// Asks for `action`, a dry run if `dry_run` or the options say so: the request, which
    /// [`confirm`](Self::confirm) must confirm within [`CONFIRM_WITHIN`].
    pub fn request(&self, action: PowerAction, dry_run: bool) -> Result<Request> {
        self.request_at(action, dry_run, Instant::now())
    }

    /// The same, made at `now`.
    pub fn request_at(&self, action: PowerAction, dry_run: bool, now: Instant) -> Result<Request> {
        self.request_during(action, dry_run, false, &[], now)
    }

    /// The same, made at `now` while the jobs `hardware` are queued or running: refused, naming
    /// them, unless `force`.
    pub fn request_during(
        &self,
        action: PowerAction,
        dry_run: bool,
        force: bool,
        hardware: &[Job],
        now: Instant,
    ) -> Result<Request> {
        let dry_run = dry_run || self.options.dry_run;
        guard(action, force, hardware)?;
        let token = token()?;
        {
            let mut pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
            pending.retain(|p| waiting(p, now));
            pending.push(Pending {
                token: token.clone(),
                action,
                dry_run,
                force,
                made: now,
            });
        }
        tracing::info!(
            action = action.name(),
            dry_run,
            "power: {action} requested; confirm within {} s",
            CONFIRM_WITHIN.as_secs()
        );
        Ok(Request {
            token,
            action,
            dry_run,
            commands: self.lines(action),
            expires: UtcTime::now().saturating_add(CONFIRM_WITHIN),
        })
    }

    /// Confirms the request `token` names, and runs its commands, or for a dry run logs
    /// them: its outcome. A token is taken once; one unknown, used or expired is refused.
    pub fn confirm(&self, token: &str) -> Result<Outcome> {
        self.confirm_at(token, Instant::now())
    }

    /// The same, confirmed at `now`.
    pub fn confirm_at(&self, token: &str, now: Instant) -> Result<Outcome> {
        self.confirm_during(token, &[], now)
    }

    /// The same, confirmed at `now` while the jobs `hardware` are queued or running: refused,
    /// naming them, unless its request was forced. A job may have started since the request.
    /// The request is taken all the same, so it must be asked for again.
    pub fn confirm_during(&self, token: &str, hardware: &[Job], now: Instant) -> Result<Outcome> {
        let found = {
            let mut pending = self.pending.lock().unwrap_or_else(PoisonError::into_inner);
            pending.retain(|p| waiting(p, now));
            let at = pending.iter().position(|p| p.token == token);
            at.map(|at| pending.remove(at))
        };
        let Some(request) = found else {
            tracing::info!("power: a confirmation refused, its token unknown, used or expired");
            return Err(Error::not_found(format!(
                "no request waits for the token {token:?}: it was confirmed already, it expired {} s after it was made, or there was none; request again",
                CONFIRM_WITHIN.as_secs()
            )));
        };
        guard(request.action, request.force, hardware)?;
        let action = request.action.name();
        let commands = self.options.commands(request.action);
        let mut output = Vec::new();
        for command in &commands {
            if request.dry_run {
                tracing::info!(action, command = %command, "power: a dry run, so nothing was run");
                continue;
            }
            tracing::warn!(action, command = %command, "power: running");
            match self.runner.run(command) {
                Ok(out) => output.push(out),
                Err(e) => {
                    tracing::error!(action, command = %command, "power: failed: {e}");
                    return Err(e);
                }
            }
        }
        Ok(Outcome {
            action: request.action,
            dry_run: request.dry_run,
            commands: commands.iter().map(ToString::to_string).collect(),
            output,
        })
    }
}

/// Refuses `action` while the jobs `hardware` are queued or running, naming each, unless
/// `force`, when it warns that it goes on regardless.
fn guard(action: PowerAction, force: bool, hardware: &[Job]) -> Result<()> {
    if hardware.is_empty() {
        return Ok(());
    }
    let named = hardware
        .iter()
        .map(|job| format!("{} ({}, job {})", job.name, job.state.name(), job.id))
        .collect::<Vec<_>>()
        .join(", ");
    if force {
        tracing::warn!(
            action = action.name(),
            "power: {action} forced while hardware jobs are queued or running: {named}"
        );
        return Ok(());
    }
    tracing::info!(
        action = action.name(),
        "power: {action} refused while hardware jobs are queued or running: {named}"
    );
    let (jobs, them) = if hardware.len() == 1 {
        ("a hardware job is", "it")
    } else {
        ("hardware jobs are", "them")
    };
    Err(Error::busy(format!(
        "{action} is refused while {jobs} queued or running: {named}. Wait for {them} to end, cancel {them}, or force the action"
    )))
}

/// Whether `p`, made when it was, still waits at `now`.
fn waiting(p: &Pending, now: Instant) -> bool {
    now.saturating_duration_since(p.made) < CONFIRM_WITHIN
}

/// 128 random bits, in hex.
fn token() -> Result<String> {
    let mut bytes = [0u8; 16];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut bytes))
        .map_err(|e| Error::internal(format!("no random token: /dev/urandom: {e}")))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

/// The power actions.
#[derive(Thing)]
pub struct PowerThing {
    power: OnceLock<Arc<Power>>,
    jobs: OnceLock<Arc<JobService>>,
}

impl PowerThing {
    fn power(&self) -> Result<Arc<Power>> {
        self.power
            .get()
            .cloned()
            .ok_or_else(|| Error::busy("the power actions haven't started"))
    }

    /// The hardware jobs queued and running now, oldest first.
    fn hardware(&self) -> Vec<Job> {
        let mut jobs = self.jobs.get().map(|j| j.active()).unwrap_or_default();
        jobs.retain(|job| job.kind == JobKind::Hardware);
        jobs
    }
}

#[thing_impl]
impl PowerThing {
    /// Finds the power actions.
    #[on_start]
    async fn find_power(&self, ctx: ThingCtx) -> anyhow::Result<()> {
        let power = ctx
            .server()
            .service::<Power>()
            .context("the server has no power actions")?;
        let jobs = ctx
            .server()
            .service::<JobService>()
            .context("the server has no job service")?;
        let _ = self.power.set(power);
        let _ = self.jobs.set(jobs);
        Ok(())
    }

    /// Each action, what it does and the commands it runs; whether the server makes every
    /// request a dry run; and how long a request waits for its confirmation.
    #[property]
    async fn actions(&self) -> Result<Actions, PropertyError> {
        self.power()
            .map(|p| p.actions())
            .map_err(|e| error::property(e, None))
    }

    /// Asks for `action`, `restart_service`, `restart_wsl`, `reboot` or `shutdown`, a dry run
    /// if `dry_run`: the request, its token, the commands it would run, and when it expires.
    /// Nothing runs until `confirm` gives the token back, within 30 s. Refused while a hardware
    /// job is queued or running, naming it, unless `force`.
    #[action(global_lock = false)]
    async fn request(
        &self,
        action: PowerAction,
        #[param(default)] dry_run: bool,
        #[param(default)] force: bool,
    ) -> Result<Request, ActionError> {
        let hardware = self.hardware();
        self.power()
            .and_then(|p| p.request_during(action, dry_run, force, &hardware, Instant::now()))
            .map_err(error::action)
    }

    /// Confirms the request `token` names, within 30 s of it, once: runs its commands, or for
    /// a dry run logs them. Its outcome: the commands, and each one's output. Refused, the
    /// request taken, if a hardware job is queued or running now, unless the request was forced.
    #[action(global_lock = false)]
    async fn confirm(&self, token: String) -> Result<Outcome, ActionError> {
        let power = self.power().map_err(error::action)?;
        let hardware = self.hardware();
        tokio::task::spawn_blocking(move || power.confirm_during(&token, &hardware, Instant::now()))
            .await
            .map_err(|e| ActionError::from(anyhow::Error::new(e)))?
            .map_err(error::action)
    }
}

#[cfg(test)]
mod tests;
