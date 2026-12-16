//! The driver: Tucsen's camera opened through the [`Sdk`] trait, and set as Tetera says
//! (P5.03a′). Its capabilities, `configure` and frames come in P5.03a″, P5.03a‴ and P5.03b,
//! when it becomes `tetera-hal`'s `Camera`.

use crate::sdk::{Handle, MICHROME_20, Sdk, VENDOR, info};
use crate::settings::{self, Read};
use std::sync::Arc;
use tetera_core::Result;

/// A Tucsen camera, open; closed when it drops.
pub struct Tucsen {
    sdk: Arc<dyn Sdk>,
    camera: Handle,
    model: String,
    settings: Vec<Read>,
}

impl Tucsen {
    /// Opens the camera numbered `index` of those the SDK found, and sets each of
    /// [`settings::AT_OPEN`]: refused, and the camera closed again, if one doesn't hold.
    pub fn open(sdk: Arc<dyn Sdk>, index: u32) -> Result<Tucsen> {
        let camera = sdk.open(index)?;
        let opened = (|| {
            let vendor = sdk.info(camera, info::VENDOR)?.0;
            let product = sdk.info(camera, info::PRODUCT)?.0;
            let model = model(vendor, product);
            let settings = settings::apply(sdk.as_ref(), camera)?;
            Ok((model, settings))
        })();
        match opened {
            Ok((model, settings)) => Ok(Tucsen {
                sdk,
                camera,
                model,
                settings,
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

    /// Each setting set at open, as it was found and left.
    pub fn settings(&self) -> &[Read] {
        &self.settings
    }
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
