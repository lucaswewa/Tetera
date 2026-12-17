//! The driver: Tucsen's camera opened through the [`Sdk`] trait, its capabilities read
//! (P5.03a″), set as Tetera says (P5.03a′), and configured as the HAL says (P5.03a‴). Frames
//! come in P5.03b, when it becomes `tetera-hal`'s `Camera`.

use crate::capabilities::{self, Capabilities};
use crate::configure::{self, Configured};
use crate::sdk::{Handle, MICHROME_20, Sdk, VENDOR, info};
use crate::settings::{self, Read};
use std::sync::{Arc, Mutex, MutexGuard};
use tetera_core::Result;
use tetera_hal::camera::CameraConfig;

/// A Tucsen camera, open; closed when it drops.
pub struct Tucsen {
    sdk: Arc<dyn Sdk>,
    camera: Handle,
    model: String,
    capabilities: Capabilities,
    settings: Vec<Read>,
    /// As last configured, or as the open left it; held while a configuration is set.
    config: Mutex<CameraConfig>,
}

impl Tucsen {
    /// Opens the camera numbered `index` of those the SDK found, reads its capabilities, and
    /// sets each of [`settings::AT_OPEN`]: refused, and the camera closed again, if a
    /// capability can't be read or a setting doesn't hold. The capabilities are read first, as
    /// reading them sets each mode at each depth, and the settings are Tetera's last word.
    pub fn open(sdk: Arc<dyn Sdk>, index: u32) -> Result<Tucsen> {
        let camera = sdk.open(index)?;
        let opened = (|| {
            let vendor = sdk.info(camera, info::VENDOR)?.0;
            let product = sdk.info(camera, info::PRODUCT)?.0;
            let model = model(vendor, product);
            let capabilities = capabilities::read(sdk.as_ref(), camera, &model)?;
            let settings = settings::apply(sdk.as_ref(), camera)?;
            let config = configure::at_open(&settings)?;
            Ok((model, capabilities, settings, config))
        })();
        match opened {
            Ok((model, capabilities, settings, config)) => Ok(Tucsen {
                sdk,
                camera,
                model,
                capabilities,
                settings,
                config: Mutex::new(config),
            }),
            Err(e) => {
                let _ = sdk.close(camera);
                Err(e)
            }
        }
    }

    /// Its model, by its USB ids: the Linux SDK gives no text for it.
    pub fn model(&self) -> &str {
        &self.model
    }

    /// What it can do, as read at open.
    pub fn capabilities(&self) -> &Capabilities {
        &self.capabilities
    }

    /// Each setting set at open, as it was found and left.
    pub fn settings(&self) -> &[Read] {
        &self.settings
    }

    /// How it is set: as last configured, or as the open left it.
    pub fn config(&self) -> CameraConfig {
        lock(&self.config).clone()
    }

    /// Sets it to `config`. Checked first, against its capabilities and the gain's step in the
    /// mode's own range, and refused as an invalid argument before the SDK is called. Then each
    /// setting set in order and read back ([`configure`]): one that doesn't hold refuses the
    /// configuration, by its name, and the camera is set back as it was. Returns each setting
    /// as found and left.
    pub fn configure(&self, config: &CameraConfig) -> Result<Configured> {
        let mut current = lock(&self.config);
        configure::check(&self.capabilities, config)?;
        match configure::apply(self.sdk.as_ref(), self.camera, config) {
            Ok(done) => {
                *current = config.clone();
                Ok(done)
            }
            Err(e) => Err(
                match configure::apply(self.sdk.as_ref(), self.camera, &current) {
                    Ok(_) => e.context("configuring the camera, which was set back as it was"),
                    Err(back) => e.context(format!(
                        "configuring the camera, which couldn't be set back as it was: {back}"
                    )),
                },
            ),
        }
    }
}

/// The lock, even if a thread panicked holding it: a configuration is whole or not set.
fn lock(config: &Mutex<CameraConfig>) -> MutexGuard<'_, CameraConfig> {
    config
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A camera's model, by its USB ids.
pub fn model(vendor: i32, product: i32) -> String {
    match (u16::try_from(vendor), u16::try_from(product)) {
        (Ok(VENDOR), Ok(MICHROME_20)) => "Tucsen MIChrome 20".to_string(),
        _ => format!("a Tucsen camera, {vendor:04x}:{product:04x}"),
    }
}

impl Drop for Tucsen {
    fn drop(&mut self) {
        let _ = self.sdk.close(self.camera);
    }
}

#[cfg(test)]
mod tests;
