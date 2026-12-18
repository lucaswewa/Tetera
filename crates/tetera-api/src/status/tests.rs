//! The status: each subsystem's rules at their thresholds; the roll-up; what the status
//! remembers between reads; and the `status` Thing over HTTP, faults injected into the virtual
//! camera and stage showing in the health and its roll-up, and clearing when they do; the
//! camera held by a hardware job, its silence the job's (P2.00); and the camera disconnected,
//! as its driver says it, then back (P5.03c″).

use super::*;
use crate::server::{Roots, build};
use crate::tests::{Scratch, invoke, serve};
use serde_json::{Value, json};
use teta_wot::testing::TestClient;
use tetera_core::{StagePos, Timestamp, Um};

fn reading(state: StageState) -> tetera_core::Result<StageReading> {
    Ok(StageReading {
        position: StagePos::new(Um(0.0), Um(0.0), Um(0.0)),
        state,
        at: Timestamp(0),
    })
}

fn named(name: &str, level: Level) -> Subsystem {
    Subsystem {
        name: name.into(),
        level,
        reasons: Vec::new(),
    }
}

#[test]
fn the_roll_up_is_the_worst_subsystems_level() {
    // Broken on purpose: a roll-up of the best level failed this.
    let at = UtcTime::from_unix_nanos(0);
    let of =
        |levels: &[Level]| Status::of(levels.iter().map(|&l| named("x", l)).collect(), at).level;
    assert_eq!(of(&[]), Level::Ok);
    assert_eq!(of(&[Level::Ok, Level::Ok]), Level::Ok);
    assert_eq!(
        of(&[Level::Ok, Level::Degraded, Level::Ok]),
        Level::Degraded
    );
    assert_eq!(
        of(&[Level::Degraded, Level::Fault, Level::Ok]),
        Level::Fault
    );
    assert_eq!(of(&[Level::Fault, Level::Degraded]), Level::Fault);
    assert!(Level::Ok < Level::Degraded && Level::Degraded < Level::Fault);
    assert_eq!(
        serde_json::to_value(Level::Degraded).unwrap(),
        json!("degraded")
    );
}

#[test]
fn the_camera_is_a_fault_streaming_without_frames_and_degraded_dropping_a_tenth() {
    let seen = |silent_ms: u64, delivered, dropped| Seen {
        silent: Some(Duration::from_millis(silent_ms)),
        delivered,
        dropped,
    };
    let still = camera(false, Seen::default(), None);
    assert_eq!(
        (still.level, still.reasons[0].as_str()),
        (Level::Ok, "not streaming")
    );
    assert_eq!(camera(true, seen(1_990, 0, 0), None).level, Level::Ok);
    let stalled = camera(true, seen(2_000, 0, 0), None);
    assert_eq!(stalled.level, Level::Fault);
    assert!(
        stalled.reasons[0].contains("no frame for 2.0 s"),
        "{stalled:?}"
    );
    // A tenth of the frames since the last look dropped is still fine; more isn't.
    assert_eq!(camera(true, seen(0, 45, 5), None).level, Level::Ok);
    let dropping = camera(true, seen(0, 44, 6), None);
    assert_eq!(dropping.level, Level::Degraded);
    assert!(
        dropping.reasons[1].contains("6 of 50 frames dropped"),
        "{dropping:?}"
    );
    assert_eq!(
        camera(true, seen(4_000, 0, 3), None).level,
        Level::Fault,
        "the worst"
    );
}

#[test]
fn a_disconnected_camera_is_a_fault_saying_since_when_how_long_and_why() {
    let since: UtcTime = "2026-12-18T07:01:02.75Z".parse().unwrap();
    let gone = Disconnection {
        since,
        why: "its USB device has gone".into(),
    };
    let now = since.saturating_add(Duration::from_millis(12_900));
    let said = disconnected(&gone, now);
    assert_eq!(
        (said.name.as_str(), said.level, said.reasons.as_slice()),
        (
            "camera",
            Level::Fault,
            [
                "disconnected since 2026-12-18T07:01:02Z, 12 s ago: its USB device has gone"
                    .to_string()
            ]
            .as_slice()
        )
    );
    // A clock stepped back says no time, not a negative one.
    let before = since.saturating_add(Duration::ZERO);
    assert!(
        disconnected(
            &gone,
            UtcTime::from_unix_nanos(before.unix_nanos() - 5_000_000_000)
        )
        .reasons[0]
            .contains(", 0 s ago")
    );
}

#[test]
fn a_camera_held_by_a_job_is_ok_however_long_it_is_silent() {
    let silent = Seen {
        silent: Some(Duration::from_secs(600)),
        delivered: 0,
        dropped: 0,
    };
    for streaming in [true, false] {
        let held = camera(streaming, silent, Some("scan"));
        assert_eq!(
            (held.level, held.reasons.as_slice()),
            (Level::Ok, ["held by `scan`".to_string()].as_slice()),
            "streaming {streaming}"
        );
    }
    assert_eq!(camera(true, silent, None).level, Level::Fault, "not held");
}

#[test]
fn the_hardware_job_running_holds_the_camera() {
    let hardware = |name, state| {
        let mut j = job(name, state, 0.0);
        j.kind = JobKind::Hardware;
        j
    };
    assert_eq!(holder(&[]), None);
    assert_eq!(
        holder(&[job("batch", JobState::Running, 0.2)]),
        None,
        "a compute job doesn't"
    );
    assert_eq!(
        holder(&[hardware("scan", JobState::Queued)]),
        None,
        "nor one queued"
    );
    let active = [
        job("batch", JobState::Running, 0.2),
        hardware("scan", JobState::Queued),
        hardware("capture", JobState::Running),
    ];
    assert_eq!(holder(&active), Some("capture"));
}

#[test]
fn the_stage_is_a_fault_in_alarm_or_unread() {
    assert_eq!(stage(reading(StageState::Idle)).level, Level::Ok);
    assert_eq!(stage(reading(StageState::Moving)).reasons, ["moving"]);
    let alarm = stage(reading(StageState::Alarm));
    assert_eq!(alarm.level, Level::Fault);
    assert!(alarm.reasons[0].contains("home it"), "{alarm:?}");
    let unread = stage(Err(tetera_core::Error::timeout("no report")));
    assert_eq!(unread.level, Level::Fault);
    assert!(unread.reasons[0].contains("no report"), "{unread:?}");
}

fn cuda() -> Compute {
    Compute {
        backend: "cuda".into(),
        device: Some("NVIDIA RTX A2000 12GB".into()),
        memory: Some(12 << 30),
        compute_capability: Some("8.6".into()),
        driver_cuda: None,
        reason: None,
        sensor: [5_472, 3_648],
    }
}

fn cpu(reason: &str) -> Compute {
    Compute {
        backend: "cpu".into(),
        device: None,
        memory: None,
        compute_capability: None,
        driver_cuda: None,
        reason: Some(reason.into()),
        sensor: [96, 72],
    }
}

#[test]
fn nvidia_smi_says_the_gpus_temperature_and_memory() {
    assert_eq!(
        parse_nvidia_smi("54, 1234, 12282\n61, 10, 8192\n"),
        Some(GpuNow {
            temperature_c: 54.0,
            used_mib: 1_234.0,
            total_mib: 12_282.0
        }),
        "the first GPU"
    );
    for bad in ["", "54, 1234", "[N/A], 1, 2", "hot, 1, 2"] {
        assert_eq!(parse_nvidia_smi(bad), None, "{bad:?}");
    }
}

#[test]
fn the_gpu_is_degraded_warm_full_or_missed_and_a_fault_hot() {
    let at = |t: f64, used: f64| GpuNow {
        temperature_c: t,
        used_mib: used,
        total_mib: 1_000.0,
    };
    let fine = gpu(&cuda(), true, true, Some(at(84.9, 940.0)));
    assert_eq!(fine.level, Level::Ok, "{fine:?}");
    assert!(fine.reasons[0].contains("RTX A2000"));
    assert!(
        fine.reasons.iter().any(|r| r == "940 of 1000 MiB in use"),
        "{fine:?}"
    );
    assert_eq!(
        gpu(&cuda(), true, true, Some(at(85.0, 10.0))).level,
        Level::Degraded
    );
    let hot = gpu(&cuda(), true, true, Some(at(95.0, 10.0)));
    assert_eq!(hot.level, Level::Fault);
    assert!(hot.reasons[1].contains("95 °C, hot"), "{hot:?}");
    let full = gpu(&cuda(), true, true, Some(at(40.0, 950.0)));
    assert_eq!(full.level, Level::Degraded);
    assert!(full.reasons[2].contains("memory nearly full"), "{full:?}");
    let silent = gpu(&cuda(), true, true, None);
    assert_eq!(silent.level, Level::Ok);
    assert_eq!(silent.reasons[1], "nvidia-smi doesn't answer");
    // The CPU: fine when it was asked for, degraded when the GPU was.
    let asked = gpu(
        &cpu("the configuration asks for the CPU"),
        true,
        false,
        None,
    );
    assert_eq!(asked.level, Level::Ok);
    assert_eq!(
        asked.reasons,
        ["on the CPU: the configuration asks for the CPU"]
    );
    let missed = gpu(&cpu("no CUDA device"), true, true, None);
    assert_eq!(missed.level, Level::Degraded);
    assert!(missed.reasons[0].contains("though the GPU was asked for: no CUDA device"));
}

fn disk(role: &str, free_gib: f64, total_gib: f64) -> Disk {
    Disk {
        role: role.into(),
        path: format!("/{role}"),
        total: (total_gib * f64::from(1u32 << 30)) as u64,
        free: (free_gib * f64::from(1u32 << 30)) as u64,
    }
}

#[test]
fn a_disk_is_degraded_low_and_a_fault_nearly_full() {
    let level = |free: f64, total: f64| disks(&[disk("data", free, total)]).level;
    assert_eq!(level(50.0, 100.0), Level::Ok);
    // Below 10 GiB, or a twentieth.
    assert_eq!(level(10.0, 100.0), Level::Ok);
    assert_eq!(level(9.9, 100.0), Level::Degraded);
    assert_eq!(level(40.0, 1_000.0), Level::Degraded, "4 %");
    // Below 1 GiB, or a hundredth.
    assert_eq!(level(1.0, 50.0), Level::Degraded);
    assert_eq!(level(0.9, 50.0), Level::Fault);
    assert_eq!(level(15.0, 2_000.0), Level::Fault, "0.75 %");
    // At the shares themselves: a hundredth is degraded, not a fault; a twentieth is fine.
    assert_eq!(level(20.0, 2_000.0), Level::Degraded, "1 %");
    assert_eq!(level(50.0, 1_000.0), Level::Ok, "5 %");
    let both = disks(&[disk("data", 500.0, 1_000.0), disk("scratch", 0.5, 100.0)]);
    assert_eq!(both.level, Level::Fault);
    assert!(both.reasons[0].starts_with("data, /data: 500.0 GiB free of 1000.0"));
    assert!(both.reasons[1].ends_with("nearly full"), "{both:?}");
    assert_eq!(disks(&[]).level, Level::Degraded);
}

fn job(name: &str, state: JobState, progress: f64) -> Job {
    let mut j: Job = serde_json::from_value(json!({
        "id": format!("id-{name}"), "kind": "compute", "name": name, "state": "running",
        "progress": 0.0, "message": "", "log": [], "result": null, "error": null,
        "cancel_requested": false, "vram": 0, "created": UtcTime::now(), "started": null,
        "finished": null
    }))
    .unwrap();
    j.state = state;
    j.progress = progress;
    j
}

#[test]
fn the_jobs_are_degraded_by_a_failure_lately_or_one_stuck() {
    assert_eq!(jobs(0, &[], &[]).level, Level::Ok);
    assert_eq!(jobs(3, &[], &[]).reasons, ["3 queued or running"]);
    let mut failed = job("batch", JobState::Failed, 0.4);
    failed.error = Some("out of disk".into());
    let s = jobs(0, &[failed], &[]);
    assert_eq!(s.level, Level::Degraded);
    assert!(
        s.reasons[1].contains("`batch` failed lately: out of disk"),
        "{s:?}"
    );
    let s = jobs(1, &[], &[("scan".into(), Duration::from_secs(900))]);
    assert_eq!(s.level, Level::Degraded);
    assert!(
        s.reasons[1].contains("`scan` has made no progress for 15 min"),
        "{s:?}"
    );
}

#[test]
fn wsl_is_degraded_short_of_memory_or_drifted_and_a_fault_out_of_memory() {
    let memory = |available: u64| {
        Some(Memory {
            total: 1_000 << 20,
            available: available << 20,
        })
    };
    assert_eq!(wsl(memory(500), 0).level, Level::Ok);
    assert_eq!(wsl(memory(100), 0).level, Level::Ok, "a tenth");
    assert_eq!(wsl(memory(99), 0).level, Level::Degraded);
    assert_eq!(wsl(memory(34), 0).level, Level::Degraded);
    assert_eq!(wsl(memory(33), 0).level, Level::Fault, "below a thirtieth");
    let thirtieth = Some(Memory {
        total: 3_000 << 20,
        available: 100 << 20,
    });
    assert_eq!(
        wsl(thirtieth, 0).level,
        Level::Degraded,
        "a thirtieth itself"
    );
    assert_eq!(wsl(None, 0).level, Level::Degraded);
    assert_eq!(wsl(memory(500), 999_000_000).level, Level::Ok);
    let drifted = wsl(memory(500), -1_500_000_000);
    assert_eq!(drifted.level, Level::Degraded);
    assert!(drifted.reasons[1].contains("drifted -1.5 s"), "{drifted:?}");
}

#[test]
fn the_watch_times_a_silent_camera_and_a_job_without_progress() {
    let t0 = Instant::now();
    let mut w = Watch::default();
    let count = |delivered, dropped| FrameCount { delivered, dropped };
    let seen = |silent: Option<Duration>, delivered, dropped| Seen {
        silent,
        delivered,
        dropped,
    };
    assert_eq!(w.camera(t0, false, count(0, 0), false), Seen::default());
    assert_eq!(
        w.camera(t0, true, count(5, 0), false),
        seen(Some(Duration::ZERO), 0, 0)
    );
    // The same count three seconds on, a frame dropped: silent that long.
    let later = t0 + Duration::from_secs(3);
    assert_eq!(
        w.camera(later, true, count(5, 1), false),
        seen(Some(Duration::from_secs(3)), 0, 1)
    );
    // Four new frames, two dropped since: silent no longer.
    assert_eq!(
        w.camera(later, true, count(9, 2), false),
        seen(Some(Duration::ZERO), 4, 2)
    );
    // Stopped, then started: it starts afresh.
    assert_eq!(w.camera(later, false, count(9, 2), false), Seen::default());
    assert_eq!(
        w.camera(later + STALL, true, count(9, 2), false),
        seen(Some(Duration::ZERO), 0, 0)
    );
    // Held by a job, silent past the stall: nothing said, and the last frame forgotten, so
    // that the silence is timed from the hold's end.
    let held = later + STALL * 10;
    assert_eq!(w.camera(held, true, count(9, 2), true), Seen::default());
    let freed = held + STALL;
    assert_eq!(
        w.camera(freed, true, count(9, 2), false),
        seen(Some(Duration::ZERO), 0, 0)
    );
    assert_eq!(
        w.camera(freed + STALL, true, count(9, 2), false),
        seen(Some(STALL), 0, 0)
    );
    // A job whose progress stands still ten minutes is stuck; one that moves isn't; one that
    // ended is forgotten.
    let scan = job("scan", JobState::Running, 0.5);
    assert!(w.jobs(t0, std::slice::from_ref(&scan)).is_empty());
    let on = t0 + STUCK;
    assert_eq!(
        w.jobs(on, std::slice::from_ref(&scan)),
        [("scan".to_string(), STUCK)]
    );
    let moved = job("scan", JobState::Running, 0.6);
    assert!(w.jobs(on, &[moved]).is_empty());
    assert!(
        w.jobs(on + STUCK, &[job("scan", JobState::Succeeded, 1.0)])
            .is_empty()
    );
    assert!(w.jobs.is_empty());
}

/// The status, once `done` says so, within 30 s.
async fn until(client: &TestClient, done: impl Fn(&Value) -> bool) -> Value {
    let mut status = Value::Null;
    for _ in 0..3_000 {
        status = client.get("/status/status").await.json();
        if done(&status) {
            return status;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("the status never came to it: {status}");
}

/// How long ago the camera went, in whole seconds, as `status`'s camera line says while it is
/// disconnected: "disconnected since …, n s ago: why"; none otherwise.
fn ago(status: &Value) -> Option<u64> {
    let reason = of(status, "camera")["reasons"][0].as_str()?;
    let after = reason
        .strip_prefix("disconnected since ")?
        .split_once(", ")?
        .1;
    after.split_once(" s ago")?.0.parse().ok()
}

/// Subsystem `name` of `status`, or null before the status's first read, which has none.
fn of<'a>(status: &'a Value, name: &str) -> &'a Value {
    static NONE: Value = Value::Null;
    status["subsystems"]
        .as_array()
        .and_then(|s| s.iter().find(|s| s["name"] == name))
        .unwrap_or(&NONE)
}

#[tokio::test(flavor = "multi_thread")]
async fn faults_injected_show_in_the_health_and_its_roll_up_and_clear_when_they_do() {
    let _cpu = crate::tests::CPU.read().await;
    let scratch = Scratch::new();
    // In real time, so the CPU keeps up with the camera.
    let instrument = Instrument::new(
        &crate::instrument::SimulatorConfig {
            gpu: false,
            sensor: crate::instrument::SensorSize::Tiny,
            clock_rate: 1.0,
            ..crate::instrument::SimulatorConfig::default()
        },
        &crate::instrument::ObjectivesConfig::default(),
    )
    .unwrap();
    let (client, _) = serve(&scratch, instrument).await;
    let mut events = client.events("/status/changed").await;
    // Read, each subsystem there; the camera streaming.
    let first = until(&client, |s| {
        s["subsystems"].as_array().is_some_and(|v| v.len() == 7)
    })
    .await;
    let names: Vec<&str> = first["subsystems"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "camera",
            "stage",
            "gpu",
            "disks",
            "jobs",
            "wsl",
            "extensions"
        ]
    );
    assert_eq!(
        of(&first, "gpu")["level"],
        "ok",
        "the CPU, as configured: {first}"
    );
    invoke(&client, "/camera/start_streaming", json!({})).await;
    until(&client, |s| of(s, "camera")["reasons"][0] == "streaming").await;
    // The camera stalls: a fault, and the roll-up with it, said by an event.
    invoke(
        &client,
        "/simulation/inject",
        json!({ "imperfection": "camera_stall" }),
    )
    .await;
    let stalled = until(&client, |s| of(s, "camera")["level"] == "fault").await;
    assert_eq!(stalled["level"], "fault");
    assert!(
        of(&stalled, "camera")["reasons"][0]
            .as_str()
            .unwrap()
            .contains("no frame")
    );
    loop {
        let e = events
            .next_within(Duration::from_secs(30))
            .await
            .expect("an event");
        if e["level"] == "fault" {
            break;
        }
    }
    // Cleared: frames again, no longer a fault (on the CPU it may drop some).
    invoke(&client, "/simulation/clear", json!({})).await;
    until(&client, |s| {
        of(s, "camera")["level"] != "fault" && of(s, "camera")["reasons"][0] == "streaming"
    })
    .await;
    // The stage in alarm: a fault until it is homed.
    invoke(
        &client,
        "/simulation/inject",
        json!({ "imperfection": "stage_alarm" }),
    )
    .await;
    let alarm = until(&client, |s| of(s, "stage")["level"] == "fault").await;
    assert_eq!(alarm["level"], "fault");
    assert!(
        of(&alarm, "stage")["reasons"][0]
            .as_str()
            .unwrap()
            .contains("alarm")
    );
    let homed = invoke(&client, "/stage/home", json!({})).await;
    assert_eq!(homed["status"], "completed", "{homed}");
    until(&client, |s| of(s, "stage")["level"] == "ok").await;
    invoke(&client, "/camera/stop_streaming", json!({})).await;
}

#[test]
fn failed_jobs_count_for_an_hour_and_nvidia_smi_is_asked_every_fifth_read_with_cuda() {
    let now = UtcTime::now();
    let ended = |name: &str, state: JobState, ago_s: i64| {
        let mut j = job(name, state, 1.0);
        j.finished = Some(UtcTime::from_unix_nanos(
            now.unix_nanos() - ago_s * 1_000_000_000,
        ));
        j
    };
    let recent = vec![
        ended("a", JobState::Failed, 60),
        ended("b", JobState::Failed, 3_600),
        ended("c", JobState::Failed, 3_601),
        ended("d", JobState::Succeeded, 60),
        ended("e", JobState::Cancelled, 60),
        job("f", JobState::Failed, 0.0),
    ];
    let names: Vec<String> = failed_lately(recent, now)
        .into_iter()
        .map(|j| j.name)
        .collect();
    assert_eq!(names, ["a", "b"], "failed within the hour, and ended");
    let asked: Vec<u32> = (0..12).filter(|&n| asks_gpu(n, "cuda")).collect();
    assert_eq!(asked, [0, 5, 10]);
    assert!((0..12).all(|n| !asks_gpu(n, "cpu")));
}

#[test]
fn the_instrument_says_whether_the_configuration_asked_for_the_gpu() {
    use crate::instrument::{ObjectivesConfig, SensorSize, SimulatorConfig};
    for wanted in [false, true] {
        let i = Instrument::new(
            &SimulatorConfig {
                gpu: wanted,
                sensor: SensorSize::Tiny,
                ..SimulatorConfig::default()
            },
            &ObjectivesConfig::default(),
        )
        .unwrap();
        assert_eq!(i.gpu_wanted(), wanted);
        // Asked for and missed, degraded; had, or not asked for, fine.
        let level = gpu(i.compute(), true, i.gpu_wanted(), None).level;
        let missed = wanted && i.compute().backend == "cpu";
        assert_eq!(level == Level::Degraded, missed, "{:?}", i.compute());
    }
}

#[test]
fn nvidia_smi_answers_on_a_gpu() {
    if std::env::var("TETERA_CUDA").as_deref() != Ok("1") {
        eprintln!("skipped: set TETERA_CUDA=1 to run CUDA tests");
        return;
    }
    let now = nvidia_smi().expect("TETERA_CUDA=1 promises a GPU nvidia-smi sees");
    assert!((1.0..120.0).contains(&now.temperature_c), "{now:?}");
    assert!(
        now.total_mib > 1_000.0 && now.used_mib <= now.total_mib,
        "{now:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_hardware_job_holding_the_camera_keeps_its_silence_from_a_fault_until_it_ends() {
    let _cpu = crate::tests::CPU.read().await;
    let scratch = Scratch::new();
    let instrument = Instrument::new(
        &crate::instrument::SimulatorConfig {
            gpu: false,
            sensor: crate::instrument::SensorSize::Tiny,
            clock_rate: 1.0,
            ..crate::instrument::SimulatorConfig::default()
        },
        &crate::instrument::ObjectivesConfig::default(),
    )
    .unwrap();
    let roots = Roots::make(scratch.0.join("data"), scratch.0.join("scratch")).unwrap();
    let service = build(Arc::new(instrument), roots).unwrap();
    let jobs: Arc<JobService> = service.jobs().clone();
    let client = TestClient::start(service.into_inner()).await.unwrap();
    invoke(&client, "/camera/start_streaming", json!({})).await;
    until(&client, |s| of(s, "camera")["reasons"][0] == "streaming").await;
    // A hardware job holds the camera, and no frame comes, as between a scan's tiles.
    let (go, gate) = std::sync::mpsc::channel::<()>();
    jobs.submit(JobKind::Hardware, "scan", 0, move |_| {
        gate.recv().unwrap();
        Ok(json!({}))
    })
    .unwrap();
    invoke(
        &client,
        "/simulation/inject",
        json!({ "imperfection": "camera_stall" }),
    )
    .await;
    let held = until(&client, |s| {
        of(s, "camera")["reasons"][0] == "held by `scan`"
    })
    .await;
    let since: Status = serde_json::from_value(held).unwrap();
    // Read again past twice the stall: still held, and OK.
    let later = until(&client, |s| {
        serde_json::from_value::<Status>(s.clone())
            .is_ok_and(|s| s.at.unix_nanos() - since.at.unix_nanos() > 2 * STALL.as_nanos() as i64)
    })
    .await;
    assert_eq!(of(&later, "camera")["level"], "ok", "{later}");
    assert_eq!(of(&later, "camera")["reasons"][0], "held by `scan`");
    // The job ends, and the stall is the camera's again: a fault.
    go.send(()).unwrap();
    let stalled = until(&client, |s| of(s, "camera")["level"] == "fault").await;
    assert!(
        of(&stalled, "camera")["reasons"][0]
            .as_str()
            .unwrap()
            .contains("no frame"),
        "{stalled}"
    );
    invoke(&client, "/simulation/clear", json!({})).await;
    invoke(&client, "/camera/stop_streaming", json!({})).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_camera_disconnected_is_a_fault_until_its_driver_says_it_back_then_streams_again() {
    use crate::instrument::{CameraDriver, Devices, ObjectivesConfig, SimulatorConfig};
    use tetera_hal::fake::{CameraFault, FakeCamera};
    let _cpu = crate::tests::CPU.read().await;
    let scratch = Scratch::new();
    let mut instrument = Instrument::build(
        Devices {
            camera: CameraDriver::Fake,
            ..Devices::default()
        },
        &SimulatorConfig {
            gpu: false,
            ..SimulatorConfig::default()
        },
        &ObjectivesConfig::default(),
    )
    .unwrap();
    // The instrument's fake camera, kept to be unplugged, as the driver's watch would find it.
    let fake = Arc::new(FakeCamera::new(instrument.clock.clone(), 50.0));
    instrument.camera = fake.clone();
    let (client, _) = serve(&scratch, instrument).await;
    invoke(&client, "/camera/start_streaming", json!({})).await;
    until(&client, |s| of(s, "camera")["reasons"][0] == "streaming").await;
    assert_eq!(client.get("/camera/disconnected").await.json(), Value::Null);
    fake.inject(CameraFault::Disconnect);
    let gone = until(&client, |s| of(s, "camera")["level"] == "fault").await;
    let why = of(&gone, "camera")["reasons"][0]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        why.starts_with("disconnected since ")
            && why.ends_with(": the fake camera was disconnected"),
        "{why}"
    );
    let said = client.get("/camera/disconnected").await.json();
    assert_eq!(said["why"], "the fake camera was disconnected", "{said}");
    assert!(
        why.contains(&said["since"].as_str().unwrap()[..19]),
        "since when, to the second: {why} {said}"
    );
    // Its stream's wish kept: the stream runs again once the camera is back.
    assert_eq!(client.get("/camera/streaming").await.json(), true);
    // Gone for longer than a stall, as the status says, and its first frames once back lost,
    // so the first look after it finds none: it isn't said stalled, as its silence is timed
    // again from its return, not from its last frame before it went.
    let stall = (STALL + EVERY).as_secs();
    until(&client, |s| ago(s).is_some_and(|n| n >= stall)).await;
    fake.inject(CameraFault::DropFrames(250));
    fake.inject(CameraFault::Reconnect);
    let back = until(&client, |s| {
        of(s, "camera") != &Value::Null && ago(s).is_none()
    })
    .await;
    assert_eq!(of(&back, "camera")["reasons"][0], "streaming", "{back}");
    assert_eq!(of(&back, "camera")["level"], "ok", "{back}");
    assert_eq!(client.get("/camera/disconnected").await.json(), Value::Null);
    let counted = client.get("/camera/frames").await.json()["delivered"]
        .as_u64()
        .unwrap();
    for _ in 0..3_000 {
        let now = client.get("/camera/frames").await.json()["delivered"]
            .as_u64()
            .unwrap();
        if now > counted {
            break;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    assert!(
        client.get("/camera/frames").await.json()["delivered"]
            .as_u64()
            .unwrap()
            > counted,
        "frames again"
    );
    invoke(&client, "/camera/stop_streaming", json!({})).await;
}
