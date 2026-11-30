//! The power actions' log: each request, each command run or, in a dry run, not run, and
//! each failure. In a test process of its own, as `tracing` caches whether a callsite is
//! wanted for every thread at once, and the unit tests' servers log from the same callsites
//! on threads without this test's subscriber.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tetera_api::power::{Command, Power, PowerAction, PowerOptions, Runner};
use tetera_core::{Error, LogLevel, Result};
use tetera_log::{Env, LogConfig, Toggle};

/// Records each command, and runs none; fails each one if `fail`.
struct Recorder {
    ran: Mutex<Vec<String>>,
    fail: bool,
}

impl Runner for Recorder {
    fn run(&self, command: &Command) -> Result<String> {
        self.ran.lock().unwrap().push(command.to_string());
        if self.fail {
            return Err(Error::hardware(format!(
                "`{command}` failed, exit status: 1"
            )));
        }
        Ok(String::new())
    }
}

fn power(fail: bool) -> (Power, Arc<Recorder>) {
    let recorder = Arc::new(Recorder {
        ran: Mutex::new(Vec::new()),
        fail,
    });
    (
        Power::new(PowerOptions::default(), recorder.clone()),
        recorder,
    )
}

#[test]
fn each_step_is_logged_and_a_dry_run_logs_what_it_would_have_run() {
    let (subscriber, logs) = tetera_log::build(
        &LogConfig {
            stderr: Toggle::Off,
            ..LogConfig::default()
        },
        &Env {
            rust_log: None,
            under_systemd: false,
            journald_socket: PathBuf::from("/nonexistent/journal.sock"),
        },
    )
    .unwrap();
    let (dry, dry_ran) = power(false);
    let (real, real_ran) = power(false);
    let (failing, _) = power(true);
    tracing::subscriber::with_default(subscriber, || {
        for action in PowerAction::ALL {
            let request = dry.request(action, true).unwrap();
            dry.confirm(&request.token).unwrap();
        }
        let request = real.request(PowerAction::RestartService, false).unwrap();
        real.confirm(&request.token).unwrap();
        let request = failing.request(PowerAction::RestartWsl, false).unwrap();
        failing.confirm(&request.token).unwrap_err();
        dry.confirm("not a token").unwrap_err();
    });
    assert!(dry_ran.ran.lock().unwrap().is_empty(), "a dry run ran");
    assert_eq!(real_ran.ran.lock().unwrap().len(), 1);
    let records = logs.ring().snapshot();
    let with = |message: &str| -> Vec<_> {
        records
            .iter()
            .filter(|e| e.record.message.starts_with(message))
            .map(|e| &e.record)
            .collect()
    };
    let all: Vec<_> = records.iter().map(|e| &e.record.message).collect();
    // Each request, at info, saying how long it waits.
    let asked = with("power: ");
    let asked: Vec<_> = asked
        .iter()
        .filter(|r| r.message.ends_with("requested; confirm within 30 s"))
        .collect();
    assert_eq!(asked.len(), 6, "{all:?}");
    assert!(asked.iter().all(|r| r.level == LogLevel::Info));
    assert_eq!(asked[0].fields["dry_run"], "true");
    assert_eq!(
        asked[1].message,
        "power: restart_wsl requested; confirm within 30 s"
    );
    assert_eq!(asked[4].fields["dry_run"], "false");
    // A dry run's commands, at info, each as it would have run.
    let dry_runs = with("power: a dry run, so nothing was run");
    assert_eq!(dry_runs.len(), 4, "{all:?}");
    assert!(dry_runs.iter().all(|r| r.level == LogLevel::Info));
    assert_eq!(dry_runs[2].fields["action"], "reboot");
    assert_eq!(
        dry_runs[2].fields["command"],
        "/mnt/c/Windows/System32/shutdown.exe /r /t 5 /c 'Tetera: the PC restarts'"
    );
    // What runs, at warn, before it runs; what fails, at error.
    let running = with("power: running");
    assert_eq!(running.len(), 2, "{all:?}");
    assert!(running.iter().all(|r| r.level == LogLevel::Warn));
    assert_eq!(
        running[0].fields["command"],
        "systemctl restart --no-block tetera.service"
    );
    let failed = with("power: failed");
    assert_eq!(failed.len(), 1, "{all:?}");
    assert_eq!(failed[0].level, LogLevel::Error);
    assert_eq!(failed[0].fields["action"], "restart_wsl");
    // A token refused, said.
    assert_eq!(with("power: a confirmation refused").len(), 1, "{all:?}");
}
