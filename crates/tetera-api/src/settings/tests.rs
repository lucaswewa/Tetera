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
        assert_eq!(view["restart_needed"], false);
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
        assert_eq!(set["output"]["restart_needed"], true, "{set}");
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
        view["restart_needed"], true,
        "this server still runs on its own roots"
    );
    let shown = client.get("/preview/defaults").await.json();
    assert_eq!(
        (&shown["width"], &shown["quality"]),
        (&json!(320), &json!(60))
    );
    // Set back to the configuration's: no restart needed.
    let back = invoke(&client, "/settings/set_roots", json!({})).await;
    assert_eq!(back["output"]["restart_needed"], false, "{back}");
}
