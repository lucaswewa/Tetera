//! Settings: version 1 read and written back the same, odd text among it; version 0 migrated,
//! its old file kept; what isn't settings refused; and the `settings` Thing over HTTP, the log
//! filter in force at once, the roots for the next start, and the display defaults, all kept
//! across a restart.

use super::*;
use crate::instrument::tests::instrument;
use crate::server::{Options, Roots, build_from};
use crate::tests::{Scratch, invoke};
use serde_json::json;
use std::sync::Arc;
use teta_wot::testing::TestClient;
use tetera_ext::installed::{Pending, Side};

fn some() -> Settings {
    Settings {
        data: DataSettings {
            root: Some(PathBuf::from("/srv/tetera \"data\"\\é")),
            scratch: Some(PathBuf::from("/scratch/tetera")),
        },
        log: LogSettings {
            filter: Some("info,tetera_api=debug".into()),
        },
    }
}

#[test]
fn version_1_reads_back_what_it_writes() {
    for settings in [Settings::default(), some()] {
        let text = write(&settings);
        assert!(text.starts_with("version = 1\n"), "{text}");
        assert_eq!(parse(&text).unwrap(), (settings.clone(), 1), "{text}");
    }
    // A control character in a value, escaped.
    let tab = Settings {
        log: LogSettings {
            filter: Some("a\tb\u{1}".into()),
        },
        ..Settings::default()
    };
    let text = write(&tab);
    assert!(text.contains(r#"filter = "a\tb\u0001""#), "{text}");
    assert_eq!(parse(&text).unwrap().0, tab);
}

#[test]
fn version_0_is_migrated() {
    // Broken on purpose: a reader that took a file without a version for no settings, or
    // refused it, failed this.
    let v0 = "data_root = \"/old/data\"\nscratch_root = \"/old/scratch\"\nlog_filter = \"warn\"\n";
    let (settings, version) = parse(v0).unwrap();
    assert_eq!(version, 0);
    assert_eq!(settings.data.root, Some(PathBuf::from("/old/data")));
    assert_eq!(settings.data.scratch, Some(PathBuf::from("/old/scratch")));
    assert_eq!(settings.log.filter.as_deref(), Some("warn"));
    let (partial, _) = parse("log_filter = \"debug\"\n").unwrap();
    assert_eq!(partial.log.filter.as_deref(), Some("debug"));
    assert_eq!(partial.data, DataSettings::default());
    assert_eq!(parse("").unwrap(), (Settings::default(), 0));
}

#[test]
fn what_isnt_settings_is_refused() {
    for (text, says) in [
        ("version = 9\n", "newer Tetera"),
        ("version = \"one\"\n", "a settings version"),
        ("version = -1\n", "a settings version"),
        ("data_root = \"/a\"\ncolour = \"red\"\n", "no key `colour`"),
        (
            "version = 1\n[data]\nroot = \"/a\"\nrooot = \"/b\"\n",
            "the settings",
        ),
        ("version = 1\n[display]\n", "the settings"),
        ("version = 1\n[data\n", "not TOML"),
    ] {
        let e = parse(text).unwrap_err();
        assert!(e.to_string().contains(says), "{text:?}: {e}");
    }
}

#[test]
fn a_folder_keeps_its_settings_and_migrates_an_older_file_keeping_it() {
    let scratch = Scratch::new();
    let folder = scratch.0.join("settings");
    assert_eq!(load(&folder).unwrap(), Settings::default(), "none yet");
    save(&folder, &some()).unwrap();
    assert_eq!(load(&folder).unwrap(), some());
    assert!(!folder.join("settings.toml.part").exists());
    assert_eq!(migrate(&folder).unwrap(), (some(), None), "the newest");
    std::fs::write(folder.join(FILE), "log_filter = \"trace\"\n").unwrap();
    let (migrated, from) = migrate(&folder).unwrap();
    assert_eq!(from, Some(0));
    assert_eq!(migrated.log.filter.as_deref(), Some("trace"));
    assert_eq!(
        std::fs::read_to_string(folder.join("settings.toml.v0")).unwrap(),
        "log_filter = \"trace\"\n"
    );
    assert!(
        std::fs::read_to_string(folder.join(FILE))
            .unwrap()
            .starts_with("version = 1")
    );
    assert_eq!(load(&folder).unwrap(), migrated);
    std::fs::write(folder.join(FILE), "version = 2\n").unwrap();
    assert!(load(&folder).is_err());
    // One that won't be read is an error, not the defaults: only one not there is none.
    let unreadable = scratch.0.join("unreadable");
    std::fs::create_dir_all(unreadable.join(FILE)).unwrap();
    let e = load(&unreadable).unwrap_err();
    assert!(e.to_string().contains(FILE), "{e}");
    // A server's roots keep their settings where they are told to.
    let roots = Roots::make(scratch.0.join("data"), scratch.0.join("scratch")).unwrap();
    assert_eq!(roots.settings(), scratch.0.join("data/settings"));
    assert_eq!(roots.with_settings(folder.clone()).settings(), folder);
}

/// A server on `scratch`'s roots, its logs `logs`.
async fn served(scratch: &Scratch, logs: LogHandle) -> TestClient {
    let roots = Roots::make(scratch.0.join("data"), scratch.0.join("scratch")).unwrap();
    let service = build_from(
        Arc::new(instrument()),
        roots,
        Options {
            logs,
            ..Options::default()
        },
    )
    .unwrap();
    TestClient::start(service.into_inner()).await.unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn the_settings_thing_applies_the_filter_at_once_keeps_the_roots_and_both_survive_a_restart()
{
    let scratch = Scratch::new();
    let elsewhere = scratch.0.join("elsewhere");
    {
        let logs = LogHandle::detached(64, "info");
        let client = served(&scratch, logs.clone()).await;
        let view = client.get("/settings/settings").await.json();
        assert_eq!(
            view["settings"],
            json!({ "data": { "root": null, "scratch": null }, "log": { "filter": null } })
        );
        assert_eq!(view["log_filter"], "info");
        assert_eq!(view["log_filter_configured"], "info");
        assert_eq!(view["restart_needed"], json!([]));
        assert_eq!(
            view["data_root"],
            scratch.0.join("data").to_string_lossy().as_ref()
        );
        // The filter, at once.
        let set = invoke(
            &client,
            "/settings/set_log_filter",
            json!({ "filter": "debug" }),
        )
        .await;
        assert_eq!(set["status"], "completed", "{set}");
        assert_eq!(logs.filter(), "debug");
        assert_eq!(client.get("/logs/filter").await.json(), "debug");
        // A filter that isn't one, and a root that isn't absolute: refused, nothing changed.
        let bad = invoke(
            &client,
            "/settings/set_log_filter",
            json!({ "filter": "x=loud" }),
        )
        .await;
        assert!(
            bad["error"].to_string().contains("isn't a log filter"),
            "{bad}"
        );
        let bad = invoke(
            &client,
            "/settings/set_roots",
            json!({ "data": "relative/data" }),
        )
        .await;
        assert!(bad["error"].to_string().contains("isn't absolute"), "{bad}");
        assert_eq!(logs.filter(), "debug");
        // The roots, for the next start.
        let set = invoke(&client, "/settings/set_roots", json!({ "data": elsewhere })).await;
        assert_eq!(
            set["output"]["restart_needed"],
            json!([{
                "what": "data_root",
                "why": format!(
                    "The data root moves to {} at the next start: it is {} now.",
                    elsewhere.display(),
                    scratch.0.join("data").display()
                )
            }]),
            "{set}"
        );
        assert_eq!(
            set["output"]["data_root"],
            scratch.0.join("data").to_string_lossy().as_ref()
        );
        // The display defaults: the preview's, which teta-wot keeps in the same folder.
        let shown = client
            .put_json("/preview/defaults", &json!({ "width": 320, "quality": 60 }))
            .await;
        assert!(shown.status.is_success(), "{}", shown.status);
        let kept = std::fs::read_to_string(scratch.0.join("data/settings/settings.toml")).unwrap();
        assert!(
            kept.contains("filter = \"debug\"") && kept.contains("elsewhere"),
            "{kept}"
        );
    }
    // Started again: the filter in force from the start, the roots still kept.
    let logs = LogHandle::detached(64, "info");
    let client = served(&scratch, logs.clone()).await;
    let view = client.get("/settings/settings").await.json();
    assert_eq!(logs.filter(), "debug");
    assert_eq!(view["log_filter"], "debug");
    assert_eq!(
        view["settings"]["data"]["root"],
        elsewhere.to_string_lossy().as_ref()
    );
    assert_eq!(
        view["restart_needed"][0]["what"], "data_root",
        "this server still runs on its own roots"
    );
    let shown = client.get("/preview/defaults").await.json();
    assert_eq!(
        (&shown["width"], &shown["quality"]),
        (&json!(320), &json!(60))
    );
    // Nothing given changes nothing.
    let same = invoke(&client, "/settings/set_roots", json!({})).await;
    assert_eq!(
        same["output"]["settings"]["data"]["root"],
        elsewhere.to_string_lossy().as_ref()
    );
    // Set back to the configuration's: this start took the other, so a restart is still needed.
    let back = invoke(&client, "/settings/set_roots", json!({ "data": null })).await;
    assert_eq!(back["output"]["settings"]["data"]["root"], json!(null));
    assert_eq!(
        back["output"]["restart_needed"][0]["why"],
        format!(
            "The data root goes back to the configuration's at the next start: it is {} now.",
            scratch.0.join("data").display()
        ),
        "{back}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_root_changes_alone_the_filter_goes_back_to_the_configurations_and_each_change_is_told() {
    let scratch = Scratch::new();
    let logs = LogHandle::detached(64, "info").with_configured("warn");
    let client = served(&scratch, logs.clone()).await;
    let mut changes = client.events("/settings/changed").await;
    let mut next = async || {
        changes
            .next_within(std::time::Duration::from_secs(10))
            .await
            .expect("a change")
    };
    let data = scratch.0.join("moved/data");
    let spare = scratch.0.join("moved/scratch");
    // One root, then the other: the first kept.
    let set = invoke(&client, "/settings/set_roots", json!({ "data": data })).await;
    assert_eq!(set["status"], "completed", "{set}");
    assert_eq!(next().await, set["output"]);
    let set = invoke(&client, "/settings/set_roots", json!({ "scratch": spare })).await;
    let view = &set["output"];
    assert_eq!(
        view["settings"]["data"],
        json!({ "root": data, "scratch": spare })
    );
    let waits: Vec<_> = view["restart_needed"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["what"].clone())
        .collect();
    assert_eq!(waits, [json!("data_root"), json!("scratch_root")]);
    assert_eq!(next().await, *view);
    // The scratch root back to the configuration's, the data root left.
    let set = invoke(&client, "/settings/set_roots", json!({ "scratch": null })).await;
    assert_eq!(
        set["output"]["settings"]["data"],
        json!({ "root": data, "scratch": null })
    );
    assert_eq!(next().await, set["output"]);
    // A filter, then none: the configuration's, which the handle was told is `warn`.
    let set = invoke(
        &client,
        "/settings/set_log_filter",
        json!({ "filter": "debug" }),
    )
    .await;
    assert_eq!(set["output"]["log_filter"], "debug", "{set}");
    assert_eq!(next().await["log_filter"], "debug");
    let reset = invoke(&client, "/settings/set_log_filter", json!({})).await;
    assert_eq!(reset["output"]["settings"]["log"]["filter"], json!(null));
    assert_eq!(reset["output"]["log_filter"], "warn", "{reset}");
    assert_eq!(reset["output"]["log_filter_configured"], "warn");
    assert_eq!(logs.filter(), "warn");
    assert_eq!(next().await["log_filter"], "warn");
    // A refusal is told of nothing, and changes nothing.
    let bad = invoke(
        &client,
        "/settings/set_roots",
        json!({ "data": "relative" }),
    )
    .await;
    assert!(bad["error"].to_string().contains("isn't absolute"), "{bad}");
    assert_eq!(
        changes
            .next_within(std::time::Duration::from_millis(300))
            .await,
        None
    );
    // A root it doesn't know is refused before it runs.
    let unknown = client
        .post_json("/settings/set_roots", Some(&json!({ "logs": "/x" })))
        .await;
    assert_eq!(unknown.status, 422, "{}", unknown.json());
    client.stop().await;
}

fn pending(id: &str, now: Side, next: Side) -> Pending {
    Pending {
        id: id.to_owned(),
        now,
        next,
    }
}

#[test]
fn the_reasons_to_restart_name_each_root_and_extension_that_waits() {
    let roots = Roots::make(
        std::env::temp_dir().join("tetera-reasons/data"),
        std::env::temp_dir().join("tetera-reasons/scratch"),
    )
    .unwrap();
    let at = |p: &str| Some(PathBuf::from(p));
    let data = |root: Option<PathBuf>, scratch: Option<PathBuf>| DataSettings { root, scratch };
    let whys = |kept: DataSettings, took: DataSettings, pending: &[Pending]| {
        restart_reasons(&kept, &took, &roots, pending)
            .into_iter()
            .map(|r| r.why)
            .collect::<Vec<_>>()
    };
    let none = data(None, None);
    // Nothing kept, nothing taken: nothing waits.
    assert!(whys(none.clone(), none.clone(), &[]).is_empty());
    // Kept and taken, the server on it: nothing waits.
    let running = data(Some(roots.data.clone()), Some(roots.scratch.clone()));
    assert!(whys(running.clone(), running.clone(), &[]).is_empty());
    // Moved since this start; back to the configuration's; and a root a start didn't take.
    let here = roots.data.display();
    assert_eq!(
        whys(data(at("/new"), None), none.clone(), &[]),
        [format!(
            "The data root moves to /new at the next start: it is {here} now."
        )]
    );
    assert_eq!(
        whys(none.clone(), data(None, at("/old")), &[]),
        [format!(
            "The scratch root goes back to the configuration's at the next start: it is {} now.",
            roots.scratch.display()
        )]
    );
    assert_eq!(
        whys(data(at("/new"), None), data(at("/new"), None), &[]).len(),
        1,
        "the server runs elsewhere"
    );
    // Each extension's change, after the roots.
    let load = |v: &str| Some((v.to_owned(), Outcome::Load));
    let reasons = restart_reasons(
        &data(at("/new"), None),
        &none,
        &roots,
        &[
            pending("a", None, load("1.0.0")),
            pending("b", load("1.0.0"), load("2.0.0")),
            pending(
                "c",
                load("1.0.0"),
                Some(("1.0.0".into(), Outcome::Disabled)),
            ),
            pending("d", load("1.0.0"), None),
            pending(
                "e",
                Some(("1.0.0".into(), Outcome::Disabled)),
                Some(("1.0.0".into(), Outcome::Failed("no library".into()))),
            ),
            pending("f", load("1.0.0"), Some(("1.0.0".into(), Outcome::Removed))),
        ],
    );
    let told: Vec<_> = reasons
        .iter()
        .map(|r| (r.what, r.extension.as_deref(), r.why.as_str()))
        .collect();
    assert_eq!(told[0].0, Waits::DataRoot);
    assert_eq!(
        &told[1..],
        [
            (
                Waits::Extension,
                Some("a"),
                "a 1.0.0 is installed: it loads at the next start."
            ),
            (
                Waits::Extension,
                Some("b"),
                "b 2.0.0 replaces 1.0.0: it loads at the next start."
            ),
            (
                Waits::Extension,
                Some("c"),
                "c is disabled at the next start."
            ),
            (Waits::Extension, Some("d"), "d is gone at the next start."),
            (
                Waits::Extension,
                Some("e"),
                "e can't load: no library at the next start."
            ),
            (
                Waits::Extension,
                Some("f"),
                "f is removed at the next start."
            ),
        ]
    );
}
