//! A Thing's state kept across a restart (P4.11a): the objective fitted, the light, and the live
//! view's camera settings. Each is kept as JSON in its Thing's own folder in the settings folder,
//! `<settings>/<thing>/kept.json`, beside teta-wot's settings file. It is written whole or not at
//! all after each change a person makes through the Thing, and put back once the Thing's device
//! has started.
//!
//! These aren't teta-wot's settings: teta-wot loads those before a Thing starts, when its device
//! isn't there yet to take them.
//!
//! A file that can't be read is logged and left, and the device starts as it would without it;
//! so is a state the device no longer takes, which its Thing logs.

use anyhow::Context;
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};
use teta_wot::prelude::ThingCtx;

/// The file a Thing's state is kept in, in its folder.
pub const FILE: &str = "kept.json";

/// A Thing's state, of type `T`, kept in its folder.
#[derive(Debug)]
pub(crate) struct Kept<T> {
    path: PathBuf,
    /// Held through a write, so two at once don't cross.
    writing: Mutex<()>,
    kept: PhantomData<fn() -> T>,
}

impl<T: Serialize + DeserializeOwned> Kept<T> {
    /// The state kept in `folder`, the Thing's own.
    pub(crate) fn new(folder: &Path) -> Self {
        Self {
            path: folder.join(FILE),
            writing: Mutex::new(()),
            kept: PhantomData,
        }
    }

    /// The state of the Thing `ctx` starts, kept in its folder in the server's settings folder.
    pub(crate) fn of(ctx: &ThingCtx) -> anyhow::Result<Self> {
        let roots = ctx
            .server()
            .service::<crate::server::Roots>()
            .context("the server has no roots")?;
        Ok(Self::new(&roots.settings().join(ctx.name())))
    }

    /// What is kept: none if nothing is, or if it can't be read, which is logged.
    pub(crate) fn read(&self) -> Option<T> {
        let text = match std::fs::read_to_string(&self.path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
            Err(e) => {
                tracing::warn!(path = %self.path.display(), error = %e, "a kept state won't open");
                return None;
            }
        };
        serde_json::from_str(&text)
            .inspect_err(|e| {
                tracing::warn!(path = %self.path.display(), error = %e, "a kept state can't be read");
            })
            .ok()
    }

    /// Keeps `state`, whole or not at all: written to a file of its own, renamed over the last.
    /// One that can't be written is logged: the change was made, and only its keeping is lost.
    pub(crate) fn keep(&self, state: &T) {
        let _writing = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        if let Err(e) = self.write(state) {
            tracing::warn!(path = %self.path.display(), error = %e, "a state can't be kept");
        }
    }

    fn write(&self, state: &T) -> std::io::Result<()> {
        if let Some(folder) = self.path.parent() {
            std::fs::create_dir_all(folder)?;
        }
        let part = self.path.with_extension("json.part");
        std::fs::write(&part, serde_json::to_vec_pretty(state)?)?;
        std::fs::rename(&part, &self.path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tests::{Scratch, client, invoke};
    use serde::Deserialize;
    use serde_json::json;
    use tetera_hal::camera::Camera;
    use tetera_hal::objective::ObjectiveMount;

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct State {
        on: bool,
        level: f64,
    }

    #[test]
    fn a_state_is_kept_whole_and_read_back_and_one_unread_is_none() {
        let scratch = Scratch::new();
        let folder = scratch.0.join("settings/light");
        let kept = Kept::<State>::new(&folder);
        // Nothing kept yet: none, and no folder made by reading.
        assert_eq!(kept.read(), None);
        assert!(!folder.exists());
        // Kept, in a folder made for it; and kept again over it, nothing left beside it.
        kept.keep(&State {
            on: true,
            level: 0.25,
        });
        kept.keep(&State {
            on: false,
            level: 0.5,
        });
        assert_eq!(
            Kept::<State>::new(&folder).read(),
            Some(State {
                on: false,
                level: 0.5
            })
        );
        let files: Vec<_> = std::fs::read_dir(&folder)
            .unwrap()
            .map(|f| f.unwrap().file_name())
            .collect();
        assert_eq!(files, [FILE]);
        // A file that isn't one, or is of another shape: none, as if nothing were kept.
        std::fs::write(folder.join(FILE), "{ on: ").unwrap();
        assert_eq!(kept.read(), None);
        std::fs::write(folder.join(FILE), r#"{ "on": "yes" }"#).unwrap();
        assert_eq!(kept.read(), None);
    }

    /// The messages of what `work` logs at warning and above.
    fn warned(work: impl FnOnce()) -> Vec<String> {
        let config = tetera_log::LogConfig {
            stderr: tetera_log::Toggle::Off,
            journald: tetera_log::Toggle::Off,
            ..tetera_log::LogConfig::default()
        };
        let env = tetera_log::Env {
            rust_log: None,
            under_systemd: false,
            journald_socket: PathBuf::from("/nonexistent/journal.sock"),
        };
        let (subscriber, handle) = tetera_log::build(&config, &env).unwrap();
        tracing::subscriber::with_default(subscriber, work);
        handle
            .ring()
            .snapshot()
            .into_iter()
            .filter(|entry| entry.record.level >= tetera_core::log::LogLevel::Warn)
            .map(|entry| entry.record.message)
            .collect()
    }

    #[test]
    fn nothing_kept_is_quiet_and_what_cant_be_read_is_warned_of() {
        let scratch = Scratch::new();
        let folder = scratch.0.join("settings/light");
        let kept = Kept::<State>::new(&folder);
        assert_eq!(
            warned(|| assert_eq!(kept.read(), None)),
            Vec::<String>::new()
        );
        // A file that won't open, here a folder in its place; and one that isn't a state.
        std::fs::create_dir_all(folder.join(FILE)).unwrap();
        assert_eq!(
            warned(|| assert_eq!(kept.read(), None)),
            ["a kept state won't open"]
        );
        std::fs::remove_dir(folder.join(FILE)).unwrap();
        std::fs::write(folder.join(FILE), "{ on: ").unwrap();
        assert_eq!(
            warned(|| assert_eq!(kept.read(), None)),
            ["a kept state can't be read"]
        );
    }

    #[test]
    fn a_state_that_cant_be_written_is_lost_not_fatal() {
        let scratch = Scratch::new();
        // Its folder is a file: nothing can be written there.
        std::fs::create_dir_all(&scratch.0).unwrap();
        let blocked = scratch.0.join("blocked");
        std::fs::write(&blocked, "").unwrap();
        let kept = Kept::<State>::new(&blocked);
        kept.keep(&State {
            on: true,
            level: 1.0,
        });
        assert_eq!(kept.read(), None);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn the_objective_the_light_and_the_camera_are_as_they_were_set_after_a_restart() {
        let scratch = Scratch::new();
        {
            let (client, instrument) = client(&scratch).await;
            // As a person sets them, through the Things.
            for (path, value) in [
                ("/objective/fitted", json!("50x")),
                ("/illumination/on", json!(true)),
                ("/illumination/intensity", json!(0.4)),
                ("/illumination/colour_temperature", json!(4_200.0)),
                ("/camera/exposure", json!(12.5)),
                ("/camera/gain", json!(2.0)),
            ] {
                let set = client.put_json(path, &value).await;
                assert!(set.status.is_success(), "{path}: {}", set.json());
            }
            // A value refused is not kept: the last one taken is.
            let refused = client.put_json("/camera/exposure", &json!(-1.0)).await;
            assert!(refused.status.is_client_error(), "{}", refused.status);
            // What a job sets for itself, through the devices, is not kept either.
            instrument.objectives.fit(Some("5x")).unwrap();
            let mut config = instrument.camera.config();
            config.gain = 1.0;
            instrument.camera.configure(&config).unwrap();
            client.stop().await;
        }
        let kept = scratch.0.join("data/settings");
        for thing in ["objective", "illumination", "camera"] {
            assert!(
                kept.join(thing).join(FILE).is_file(),
                "{thing}'s state kept"
            );
        }
        // Started again, on a fresh instrument, in the same folder.
        let (client, instrument) = client(&scratch).await;
        assert_eq!(client.get("/objective/fitted").await.json(), json!("50x"));
        assert_eq!(
            instrument.objectives.fitted().map(|o| o.name).as_deref(),
            Some("50x")
        );
        let light = client.get("/illumination/state").await.json();
        assert_eq!(
            light,
            json!({ "on": true, "intensity": 0.4, "colour_temperature_k": 4_200.0 })
        );
        assert_eq!(client.get("/camera/exposure").await.json(), json!(12.5));
        assert_eq!(client.get("/camera/gain").await.json(), json!(2.0));
        assert_eq!(
            client.get("/camera/configured").await.json()["gain"],
            json!(2.0),
            "the configuration observed is the one put back"
        );
        // None fitted is kept too.
        let removed = invoke(&client, "/objective/remove", json!({})).await;
        assert_eq!(removed["status"], "completed", "{removed}");
        client.stop().await;
        let (client, _) = crate::tests::client(&scratch).await;
        assert_eq!(client.get("/objective/fitted").await.json(), json!(null));
        client.stop().await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_state_kept_that_the_device_wont_take_is_left_and_the_thing_starts() {
        let scratch = Scratch::new();
        let kept = scratch.0.join("data/settings");
        for (thing, state) in [
            ("objective", json!({ "fitted": "1000x" })),
            (
                "illumination",
                json!({ "on": false, "intensity": 7.0, "colour_temperature_k": null }),
            ),
            ("camera", json!({ "mode": 99 })),
        ] {
            std::fs::create_dir_all(kept.join(thing)).unwrap();
            std::fs::write(kept.join(thing).join(FILE), state.to_string()).unwrap();
        }
        let (client, instrument) = client(&scratch).await;
        assert_eq!(
            client.get("/objective/fitted").await.json(),
            json!(instrument.objectives.fitted().map(|o| o.name))
        );
        // The virtual light as it starts: on, at full intensity.
        assert_eq!(client.get("/illumination/on").await.json(), json!(true));
        assert_eq!(
            client.get("/illumination/intensity").await.json(),
            json!(1.0)
        );
        assert_eq!(
            client.get("/camera/configured").await.json(),
            serde_json::to_value(instrument.camera.config()).unwrap()
        );
        client.stop().await;
    }
}
