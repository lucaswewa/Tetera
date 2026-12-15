//! The `system` Thing: what Tetera runs on. Its version, and what it is built from; how long it
//! has run (P4.11c′); the platform, WSL's version among it; where the camera renders; the host's
//! memory; the disks of the data and scratch roots.

use crate::about::{Build, BuildInfo};
use crate::host::{self, Disk, Memory, Platform};
use crate::instrument::{Compute, Instrument};
use crate::server::Roots;
use anyhow::Context;
use std::sync::{Arc, OnceLock};
use std::time::Instant;
use teta_wot::prelude::*;

/// What Tetera runs on.
#[derive(Thing)]
pub struct System {
    instrument: OnceLock<Arc<Instrument>>,
    roots: OnceLock<Arc<Roots>>,
    platform: OnceLock<Platform>,
    build: OnceLock<Arc<Build>>,
    started: OnceLock<Instant>,
}

#[thing_impl]
impl System {
    /// Finds the instrument and the roots, and reads the platform once: asking Windows for
    /// WSL's version takes a moment.
    #[on_start]
    async fn start(&self, ctx: ThingCtx) -> anyhow::Result<()> {
        let _ = self.started.set(Instant::now());
        let server = ctx.server();
        let instrument = server
            .service::<Instrument>()
            .context("the server has no instrument")?;
        let roots = server
            .service::<Roots>()
            .context("the server has no roots")?;
        let build = server
            .service::<Build>()
            .context("the server has no build")?;
        let platform = tokio::task::spawn_blocking(host::platform).await?;
        let _ = self.instrument.set(instrument);
        let _ = self.roots.set(roots);
        let _ = self.platform.set(platform);
        let _ = self.build.set(build);
        Ok(())
    }

    /// Tetera's version.
    #[property]
    async fn version(&self) -> String {
        env!("CARGO_PKG_VERSION").to_string()
    }

    /// What it is built from: the commit, the commit's date, and where its source is kept.
    #[property]
    async fn build(&self) -> Result<BuildInfo, PropertyError> {
        self.build
            .get()
            .map(|b| BuildInfo::from(&**b))
            .ok_or_else(|| PropertyError::failed(anyhow::anyhow!("not started")))
    }

    /// How long the server has run, whole seconds.
    #[property]
    async fn uptime(&self) -> Result<u64, PropertyError> {
        self.started
            .get()
            .map(|started| started.elapsed().as_secs())
            .ok_or_else(|| PropertyError::failed(anyhow::anyhow!("not started")))
    }

    /// The operating system: the kernel, the distribution, and WSL's version.
    #[property]
    async fn platform(&self) -> Result<Platform, PropertyError> {
        self.platform
            .get()
            .cloned()
            .ok_or_else(|| PropertyError::failed(anyhow::anyhow!("not started")))
    }

    /// Where the camera renders: the GPU, its memory and driver, or the CPU and why.
    #[property]
    async fn compute(&self) -> Result<Compute, PropertyError> {
        self.instrument
            .get()
            .map(|i| i.compute().clone())
            .ok_or_else(|| PropertyError::failed(anyhow::anyhow!("not started")))
    }

    /// The host's memory, bytes.
    #[property(blocking)]
    fn memory(&self) -> Result<Memory, PropertyError> {
        host::memory()
            .ok_or_else(|| PropertyError::failed(anyhow::anyhow!("the host's memory is unknown")))
    }

    /// The disks of the data root and the scratch root: their size and free space, bytes.
    #[property(blocking)]
    fn disks(&self) -> Vec<Disk> {
        let Some(roots) = self.roots.get() else {
            return Vec::new();
        };
        [("data", &roots.data), ("scratch", &roots.scratch)]
            .into_iter()
            .filter_map(|(role, path)| host::disk(role, path))
            .collect()
    }
}
