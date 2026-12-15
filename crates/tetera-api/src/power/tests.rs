//! Power: the commands each action runs; the two steps, at times given, a token taken once
//! and only within 30 s; a dry run that runs nothing and logs what it would have; the
//! runners; a hardware job refusing an action, unless forced (P4.11d); and the `power` Thing
//! over HTTP, a recording runner in place of the real one.

use super::*;
use crate::instrument::tests::instrument;
use crate::server::{Options, Roots, build_from};
use crate::tests::{Scratch, ended, holding, invoke};
use serde_json::json;
use std::path::Path;
use teta_wot::testing::TestClient;
use tetera_core::ErrorKind;
use tetera_jobs::JobState;

/// Records each command it is given, and runs none.
#[derive(Default)]
struct Recorder(Mutex<Vec<Command>>);

impl Runner for Recorder {
    fn run(&self, command: &Command) -> Result<String> {
        self.0.lock().unwrap().push(command.clone());
        Ok(format!("ran {}", command.program.display()))
    }
}

impl Recorder {
    fn ran(&self) -> Vec<String> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .map(ToString::to_string)
            .collect()
    }
}

/// Fails each command.
struct Failing;

impl Runner for Failing {
    fn run(&self, command: &Command) -> Result<String> {
        Err(Error::hardware(format!(
            "`{command}` failed, exit status: 1"
        )))
    }
}

fn recorded(options: PowerOptions) -> (Power, Arc<Recorder>) {
    let recorder = Arc::new(Recorder::default());
    (Power::new(options, recorder.clone()), recorder)
}

fn lines(options: &PowerOptions, action: PowerAction) -> Vec<String> {
    options
        .commands(action)
        .iter()
        .map(ToString::to_string)
        .collect()
}

#[test]
fn each_action_runs_its_commands_under_wsl() {
    let o = PowerOptions::default();
    assert_eq!(
        lines(&o, PowerAction::RestartService),
        ["systemctl restart --no-block tetera.service"]
    );
    assert_eq!(
        lines(&o, PowerAction::RestartWsl),
        ["/mnt/c/Windows/System32/schtasks.exe /Run /TN 'Tetera restart WSL'"]
    );
    assert_eq!(
        lines(&o, PowerAction::Reboot),
        ["/mnt/c/Windows/System32/shutdown.exe /r /t 5 /c 'Tetera: the PC restarts'"]
    );
    assert_eq!(
        lines(&o, PowerAction::Shutdown),
        ["/mnt/c/Windows/System32/shutdown.exe /s /t 5 /c 'Tetera: the PC shuts down'"]
    );
    // The Windows programs from Windows's folder, as their own; systemctl from the server's.
    for action in [
        PowerAction::RestartWsl,
        PowerAction::Reboot,
        PowerAction::Shutdown,
    ] {
        let c = &o.commands(action)[0];
        assert_eq!(c.dir.as_deref(), Some(Path::new("/mnt/c/Windows/System32")));
    }
    assert_eq!(o.commands(PowerAction::RestartService)[0].dir, None);
    // As the options say.
    let mine = PowerOptions {
        unit: "tetera-dev.service".into(),
        user_unit: true,
        windows: PathBuf::from("/mnt/d/Win/System32"),
        wsl_task: "Restart it".into(),
        delay_s: 0,
        ..PowerOptions::default()
    };
    assert_eq!(
        lines(&mine, PowerAction::RestartService),
        ["systemctl --user restart --no-block tetera-dev.service"]
    );
    assert_eq!(
        mine.commands(PowerAction::RestartWsl)[0].args,
        ["/Run", "/TN", "Restart it"]
    );
    assert_eq!(
        lines(&mine, PowerAction::Shutdown),
        ["/mnt/d/Win/System32/shutdown.exe /s /t 0 /c 'Tetera: the PC shuts down'"]
    );
    // The names the API takes, and what each does, for a person.
    for action in PowerAction::ALL {
        assert_eq!(json!(action), json!(action.name()));
        assert_eq!(action.to_string(), action.name());
    }
    assert!(PowerAction::Shutdown.what().contains("switch it on again"));
    assert!(PowerAction::RestartWsl.what().contains("Windows task"));
    let whats: std::collections::BTreeSet<_> = PowerAction::ALL.map(PowerAction::what).into();
    assert_eq!(whats.len(), 4, "each its own");
}

#[test]
fn a_command_is_shown_as_a_shell_takes_it() {
    let c = Command {
        program: PathBuf::from("/opt/a b/run"),
        args: vec!["plain".into(), "it's".into(), String::new(), "\"q\"".into()],
        dir: None,
    };
    assert_eq!(c.to_string(), r#"'/opt/a b/run' plain 'it'\''s' '' '"q"'"#);
}

#[test]
fn a_request_is_confirmed_once_and_only_within_30_s() {
    // Broken on purpose: a confirmation that ignored the expiry failed this.
    let (power, recorder) = recorded(PowerOptions::default());
    let t0 = Instant::now();
    let request = power.request_at(PowerAction::Reboot, false, t0).unwrap();
    assert_eq!(request.token.len(), 32);
    assert!(request.token.bytes().all(|b| b.is_ascii_hexdigit()));
    assert!(!request.dry_run);
    assert_eq!(
        request.commands,
        lines(power.options(), PowerAction::Reboot)
    );
    let left = request.expires.nanos_since(UtcTime::now());
    // WSL steps its wall clock by about 1.65 s at times (R11): within 25 s and 30 s.
    assert!((25_000_000_000..=30_000_000_000).contains(&left), "{left}");
    // Not yet run: a request runs nothing.
    assert!(recorder.ran().is_empty());
    // Confirmed just within its 30 s.
    let just = t0 + CONFIRM_WITHIN - Duration::from_millis(1);
    let outcome = power.confirm_at(&request.token, just).unwrap();
    assert_eq!(outcome.action, PowerAction::Reboot);
    assert!(!outcome.dry_run);
    assert_eq!(outcome.commands, request.commands);
    assert_eq!(outcome.output, ["ran /mnt/c/Windows/System32/shutdown.exe"]);
    assert_eq!(recorder.ran(), request.commands);
    // Once.
    let again = power.confirm_at(&request.token, just).unwrap_err();
    assert_eq!(again.kind(), ErrorKind::NotFound);
    assert!(again.to_string().contains("request again"), "{again}");
    // At 30 s, too late; and a token never given.
    let late = power.request_at(PowerAction::Shutdown, false, t0).unwrap();
    let e = power
        .confirm_at(&late.token, t0 + CONFIRM_WITHIN)
        .unwrap_err();
    assert_eq!(e.kind(), ErrorKind::NotFound, "{e}");
    assert!(power.confirm_at("0123", t0).is_err());
    assert_eq!(recorder.ran().len(), 1, "neither ran");
    // Two waiting at once, each its own, confirmed in either order; tokens all different.
    let a = power
        .request_at(PowerAction::RestartService, false, t0)
        .unwrap();
    let b = power
        .request_at(PowerAction::RestartWsl, false, t0)
        .unwrap();
    assert_ne!(a.token, b.token);
    assert_ne!(a.token, request.token);
    assert_eq!(
        power.confirm_at(&b.token, t0).unwrap().action,
        PowerAction::RestartWsl
    );
    assert_eq!(
        power.confirm_at(&a.token, t0).unwrap().action,
        PowerAction::RestartService
    );
    // An expired one is forgotten when the next comes.
    power.request_at(PowerAction::Reboot, false, t0).unwrap();
    power
        .request_at(PowerAction::Reboot, false, t0 + CONFIRM_WITHIN)
        .unwrap();
    assert_eq!(power.pending.lock().unwrap().len(), 1);
}

#[test]
fn a_dry_run_runs_nothing() {
    // Broken on purpose: a confirmation that ran a dry run's commands failed this. That it
    // logs what it would have run is `tests/power_logs.rs`'s, in a process of its own.
    let (power, recorder) = recorded(PowerOptions::default());
    for action in PowerAction::ALL {
        let request = power.request(action, true).unwrap();
        assert!(request.dry_run);
        let outcome = power.confirm(&request.token).unwrap();
        assert!(outcome.dry_run);
        assert_eq!(outcome.commands, lines(power.options(), action));
        assert!(outcome.output.is_empty());
    }
    assert!(
        recorder.ran().is_empty(),
        "a dry run ran {:?}",
        recorder.ran()
    );
    // The server's switch makes every request one, whatever it asks.
    let (forced, recorder) = recorded(PowerOptions {
        dry_run: true,
        ..PowerOptions::default()
    });
    let request = forced.request(PowerAction::Shutdown, false).unwrap();
    assert!(request.dry_run);
    assert!(forced.confirm(&request.token).unwrap().dry_run);
    assert!(recorder.ran().is_empty());
    assert!(forced.actions().dry_run && forced.options().dry_run);
}

#[test]
fn a_commands_failure_is_the_confirmations() {
    let failing = Power::new(PowerOptions::default(), Arc::new(Failing));
    let r = failing.request(PowerAction::RestartWsl, false).unwrap();
    let e = failing.confirm(&r.token).unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Hardware);
    assert!(e.to_string().contains("exit status: 1"), "{e}");
}

#[test]
fn the_actions_are_listed_with_their_commands() {
    let power = Power::new(PowerOptions::default(), Arc::new(Refuse));
    let actions = power.actions();
    assert!(!actions.dry_run);
    assert_eq!(actions.confirm_within_s, 30.0);
    let names: Vec<_> = actions.actions.iter().map(|a| a.action).collect();
    assert_eq!(names, PowerAction::ALL);
    assert_eq!(
        actions.actions[0].commands,
        ["systemctl restart --no-block tetera.service"]
    );
    assert!(format!("{power:?}").contains("tetera.service"));
}

#[test]
fn spawn_runs_a_command_and_says_why_one_failed() {
    let spawn = Spawn::default();
    let sh = |script: &str, dir: Option<&Path>| Command {
        program: PathBuf::from("sh"),
        args: vec!["-c".into(), script.into()],
        dir: dir.map(Path::to_path_buf),
    };
    assert_eq!(spawn.run(&sh("printf 'one\\r\\n'", None)).unwrap(), "one");
    let scratch = Scratch::new();
    std::fs::create_dir_all(&scratch.0).unwrap();
    assert_eq!(
        spawn.run(&sh("pwd", Some(&scratch.0))).unwrap(),
        scratch.0.to_string_lossy()
    );
    let e = spawn
        .run(&sh("echo out; echo 'it broke' >&2; exit 3", None))
        .unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Hardware);
    assert!(
        e.to_string().contains("exit status: 3") && e.to_string().contains("it broke"),
        "{e}"
    );
    let missing = Command {
        program: PathBuf::from("/nonexistent/shutdown.exe"),
        args: vec![],
        dir: None,
    };
    let e = spawn.run(&missing).unwrap_err();
    assert!(e.to_string().contains("won't start"), "{e}");
    // One that doesn't finish in time is a timeout, not a wait forever.
    let quick = Spawn {
        within: Duration::from_millis(50),
    };
    let e = quick.run(&sh("sleep 5", None)).unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Timeout, "{e}");
    // Refuse refuses, and says why.
    let e = Refuse.run(&missing).unwrap_err();
    assert!(e.to_string().contains("acts on no power"), "{e}");
}

/// A hardware job `name`, in `state`.
fn hardware(name: &str, state: JobState) -> Job {
    let mut job: Job = serde_json::from_value(json!({
        "id": format!("id-{name}"), "kind": "hardware", "name": name, "state": "running",
        "progress": 0.0, "message": "", "log": [], "result": null, "error": null,
        "cancel_requested": false, "vram": 0, "created": UtcTime::now(), "started": null,
        "finished": null
    }))
    .unwrap();
    job.state = state;
    job
}

#[test]
fn a_hardware_job_refuses_an_action_naming_it_unless_it_is_forced() {
    // Broken on purpose: a guard that let every request by failed this.
    let (power, recorder) = recorded(PowerOptions::default());
    let t0 = Instant::now();
    let scan = [hardware("scan", JobState::Running)];
    for dry_run in [false, true] {
        let e = power
            .request_during(PowerAction::Reboot, dry_run, false, &scan, t0)
            .unwrap_err();
        assert_eq!(e.kind(), ErrorKind::Busy, "{e}");
        assert_eq!(
            e.message(),
            "reboot is refused while a hardware job is queued or running: scan (running, job id-scan). Wait for it to end, cancel it, or force the action"
        );
    }
    // Two, each named, the one waiting too.
    let two = [
        hardware("scan", JobState::Running),
        hardware("autofocus", JobState::Queued),
    ];
    let e = power
        .request_during(PowerAction::Shutdown, false, false, &two, t0)
        .unwrap_err();
    assert_eq!(
        e.message(),
        "shutdown is refused while hardware jobs are queued or running: scan (running, job id-scan), autofocus (queued, job id-autofocus). Wait for them to end, cancel them, or force the action"
    );
    // Forced, it is asked, and confirmed while the job still runs.
    let forced = power
        .request_during(PowerAction::Reboot, false, true, &scan, t0)
        .unwrap();
    let outcome = power.confirm_during(&forced.token, &scan, t0).unwrap();
    assert_eq!(outcome.action, PowerAction::Reboot);
    assert_eq!(recorder.ran().len(), 1);
    // Asked with none running, then a job started before the confirmation: refused, and the
    // request taken.
    let asked = power
        .request_during(PowerAction::RestartService, false, false, &[], t0)
        .unwrap();
    let e = power.confirm_during(&asked.token, &scan, t0).unwrap_err();
    assert_eq!(e.kind(), ErrorKind::Busy, "{e}");
    assert!(
        e.message().starts_with("restart_service is refused while"),
        "{e}"
    );
    let taken = power.confirm_during(&asked.token, &[], t0).unwrap_err();
    assert_eq!(taken.kind(), ErrorKind::NotFound, "{taken}");
    assert_eq!(recorder.ran().len(), 1, "the refused ran nothing");
    // None running: asked and confirmed, as ever.
    let asked = power
        .request_during(PowerAction::RestartService, false, false, &[], t0)
        .unwrap();
    power.confirm_during(&asked.token, &[], t0).unwrap();
    assert_eq!(recorder.ran().len(), 2);
}

async fn served(scratch: &Scratch, power: Power) -> TestClient {
    let roots = Roots::make(scratch.0.join("data"), scratch.0.join("scratch")).unwrap();
    let options = Options {
        power,
        ..Options::default()
    };
    let service = build_from(Arc::new(instrument()), roots, options).unwrap();
    TestClient::start(service.into_inner()).await.unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn the_power_thing_asks_then_runs_and_a_dry_run_runs_nothing() {
    let scratch = Scratch::new();
    let (power, recorder) = recorded(PowerOptions::default());
    let client = served(&scratch, power).await;
    let actions = client.get("/power/actions").await.json();
    assert_eq!(actions["actions"].as_array().unwrap().len(), 4);
    assert_eq!(actions["actions"][2]["action"], "reboot");
    // A dry run, both steps.
    let asked = invoke(
        &client,
        "/power/request",
        json!({ "action": "reboot", "dry_run": true }),
    )
    .await;
    assert_eq!(asked["status"], "completed", "{asked}");
    let token = asked["output"]["token"].as_str().unwrap().to_string();
    let done = invoke(&client, "/power/confirm", json!({ "token": token })).await;
    assert_eq!(done["status"], "completed", "{done}");
    assert_eq!(done["output"]["dry_run"], true);
    assert!(recorder.ran().is_empty());
    // Its token, used.
    let again = invoke(&client, "/power/confirm", json!({ "token": token })).await;
    assert!(again["error"].to_string().contains("not_found"), "{again}");
    // For real: the command runs, here into the recorder.
    let asked = invoke(
        &client,
        "/power/request",
        json!({ "action": "restart_service" }),
    )
    .await;
    assert_eq!(asked["output"]["dry_run"], false);
    let token = asked["output"]["token"].as_str().unwrap();
    let done = invoke(&client, "/power/confirm", json!({ "token": token })).await;
    assert_eq!(done["output"]["output"], json!(["ran systemctl"]), "{done}");
    assert_eq!(
        recorder.ran(),
        ["systemctl restart --no-block tetera.service"]
    );
    // An action that isn't one.
    let bad = client
        .post_json("/power/request", Some(&json!({ "action": "explode" })))
        .await;
    assert_eq!(bad.status, 422);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_librarys_server_refuses_to_act() {
    let scratch = Scratch::new();
    let roots = Roots::make(scratch.0.join("data"), scratch.0.join("scratch")).unwrap();
    let service = crate::server::build(Arc::new(instrument()), roots).unwrap();
    let client = TestClient::start(service.into_inner()).await.unwrap();
    let asked = invoke(&client, "/power/request", json!({ "action": "shutdown" })).await;
    let token = asked["output"]["token"].as_str().unwrap();
    let refused = invoke(&client, "/power/confirm", json!({ "token": token })).await;
    assert!(
        refused["error"].to_string().contains("acts on no power"),
        "{refused}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn the_power_thing_refuses_while_a_hardware_job_runs_naming_it_unless_forced() {
    let scratch = Scratch::new();
    let (client, _instrument, id, go) = holding(&scratch, "scan").await;
    let asked = invoke(
        &client,
        "/power/request",
        json!({ "action": "restart_service", "dry_run": true }),
    )
    .await;
    assert_eq!(asked["status"], "error", "{asked}");
    let said = asked["error"].to_string();
    assert!(
        said.contains("busy: restart_service is refused while a hardware job is queued or running")
            && said.contains(&format!("scan (running, job {id})")),
        "{said}"
    );
    // Forced: asked, and confirmed while the job runs.
    let forced = invoke(
        &client,
        "/power/request",
        json!({ "action": "restart_service", "dry_run": true, "force": true }),
    )
    .await;
    assert_eq!(forced["status"], "completed", "{forced}");
    let token = forced["output"]["token"].as_str().unwrap();
    let done = invoke(&client, "/power/confirm", json!({ "token": token })).await;
    assert_eq!(done["status"], "completed", "{done}");
    assert_eq!(done["output"]["dry_run"], true);
    // The job ended: asked and confirmed, unforced.
    drop(go);
    assert_eq!(ended(&client, &id).await["state"], "succeeded");
    let asked = invoke(
        &client,
        "/power/request",
        json!({ "action": "reboot", "dry_run": true }),
    )
    .await;
    assert_eq!(asked["status"], "completed", "{asked}");
    let token = asked["output"]["token"].as_str().unwrap();
    let done = invoke(&client, "/power/confirm", json!({ "token": token })).await;
    assert_eq!(done["status"], "completed", "{done}");
    client.stop().await;
}
