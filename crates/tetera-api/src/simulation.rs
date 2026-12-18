//! The `simulation` Thing: what only a simulated instrument has. The sample on the stage,
//! loaded from a seed or taken away, and its ground truth; a calibration target in its
//! place; the imperfections calibration finds, its truths; and the devices' faults, shown on
//! demand. What acts on a device that isn't virtual is refused, saying why (P5.01a): with a
//! camera that isn't the simulator's, there is no sample, target or ground truth, and no
//! camera's stall.

use crate::error;
use crate::ground_truth::{GroundTruth, SlideRegion};
use crate::instrument::{
    Devices, Instrument, LoadedTarget, PieceTruth, Sample, SurfaceTruth, TargetKind, TruthsReport,
};
use anyhow::Context;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, OnceLock};
use teta_wot::prelude::*;
use tetera_sim::VirtualStageFault;

/// An imperfection the simulation shows when asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Imperfection {
    /// The stage's next move stalls: it says it is moving, and goes nowhere.
    StageStall,
    /// An alarm stops the stage; homing clears it.
    StageAlarm,
    /// A hard limit stops the stage; homing clears it.
    StageLimit,
    /// The camera's stream stalls: it streams, and gives no frame; `clear` ends it (P1.20a).
    CameraStall,
}

/// The simulation: the sample on the stage, and imperfections on demand.
#[derive(Thing)]
pub struct Simulation {
    /// The sample on the stage: its seed and section, or `null` with no slide.
    #[property(readonly, default = None)]
    sample: Prop<Option<Sample>>,
    /// The calibration target on the stage in the sample's place, or `null` (P1.18a).
    #[property(readonly, default = None)]
    target: Prop<Option<LoadedTarget>>,
    /// Which driver each device is: the sample, the target, the truths and the camera's
    /// faults are the simulator's camera's, the stage's faults the virtual stage's (P5.03c″).
    #[property(readonly, default = Devices::default())]
    devices: Prop<Devices>,
    instrument: OnceLock<Arc<Instrument>>,
}

impl Simulation {
    fn instrument(&self) -> Result<&Arc<Instrument>, ActionError> {
        self.instrument
            .get()
            .ok_or_else(|| ActionError::handled("the simulation hasn't started"))
    }
}

#[thing_impl]
impl Simulation {
    /// Finds the instrument, and shows what is on its stage.
    #[on_start]
    async fn start(&self, ctx: ThingCtx) -> anyhow::Result<()> {
        let instrument = ctx
            .server()
            .service::<Instrument>()
            .context("the server has no instrument")?;
        self.sample.set(instrument.sample())?;
        self.target.set(instrument.target())?;
        self.devices.set(instrument.devices())?;
        let _ = self.instrument.set(instrument);
        Ok(())
    }

    /// What the simulator truly does, for calibration to be checked against: the camera's
    /// rotation, each objective's true magnification and pixel, the sensor's fixed pattern
    /// and crosstalk, and the targets' layouts and values (P1.18a). Refused, saying why, when
    /// the camera isn't the simulator's (P5.01a): they are its truths.
    #[property]
    async fn truths(&self) -> Result<TruthsReport, PropertyError> {
        let instrument = self
            .instrument
            .get()
            .ok_or_else(|| PropertyError::failed(anyhow::anyhow!("not started")))?;
        if instrument.virtual_camera().is_none() {
            return Err(error::property(
                tetera_core::Error::not_found(
                    "the camera isn't the simulator's, so the simulator knows no truths of it",
                ),
                None,
            ));
        }
        Ok(instrument.truths())
    }

    /// Puts an H&E sample on the stage, grown from `seed`: a section `thickness` µm thick,
    /// 3 to 5, folded in places if `folds`, its lower face `surface` if given, else the
    /// simulator's truths' (P3.05a), in `pieces` if given, else over the whole slide (P3.09b″).
    /// The camera sees it from its next frame.
    #[action(global_lock = false)]
    async fn load(
        &self,
        seed: u64,
        #[param(default = 4.0)] thickness: f32,
        #[param(default = false)] folds: bool,
        #[param(default)] surface: Option<SurfaceTruth>,
        #[param(default)] pieces: Vec<PieceTruth>,
    ) -> Result<Sample, ActionError> {
        let sample = Sample {
            seed,
            thickness,
            folds,
            surface,
            pieces,
        };
        sample.check().map_err(error::action)?;
        let instrument = self.instrument()?.clone();
        let loaded = sample.clone();
        tokio::task::spawn_blocking(move || instrument.load(loaded))
            .await
            .map_err(anyhow::Error::from)?
            .map_err(error::action)?;
        self.sample.set(Some(sample.clone()))?;
        self.target.set(None)?;
        Ok(sample)
    }

    /// Puts a calibration target on the stage in the sample's place (P1.18a): a stage
    /// micrometer, or the colour chart, centred at (`x`, `y`) on the slide, µm, or under the
    /// objective when not given. The camera sees it from its next frame.
    #[action(global_lock = false)]
    async fn load_target(
        &self,
        kind: TargetKind,
        #[param(default)] x: Option<f64>,
        #[param(default)] y: Option<f64>,
    ) -> Result<LoadedTarget, ActionError> {
        let centre = match (x, y) {
            (Some(x), Some(y)) => Some([x, y]),
            (None, None) => None,
            _ => {
                return Err(error::action(tetera_core::Error::invalid_argument(
                    "a target's centre: both x and y, or neither",
                )));
            }
        };
        let instrument = self.instrument()?.clone();
        let loaded = tokio::task::spawn_blocking(move || instrument.load_target(kind, centre))
            .await
            .map_err(anyhow::Error::from)?
            .map_err(error::action)?;
        self.sample.set(None)?;
        self.target.set(Some(loaded))?;
        Ok(loaded)
    }

    /// The ground truth of the sample on the stage, for what finds focus, tissue or nuclei to
    /// be checked against (P3.05a′). On a grid `step` µm apart over `region`, from its least
    /// x and y: the stage's z at which the section's lower face and its middle are in focus,
    /// and how much of each point's column is tissue. And, if `nuclei`, the nuclei whose
    /// centres lie in the region, each with the stage's z at which it is in focus. At most
    /// 250,000 points, and the nuclei of about 10 mm². Kept a minute once answered: a large
    /// grid's answer is megabytes.
    #[action(global_lock = false, retention = 60)]
    async fn ground_truth(
        &self,
        region: SlideRegion,
        step: f64,
        #[param(default = true)] nuclei: bool,
    ) -> Result<GroundTruth, ActionError> {
        let instrument = self.instrument()?.clone();
        tokio::task::spawn_blocking(move || instrument.ground_truth(region, step, nuclei))
            .await
            .map_err(anyhow::Error::from)?
            .map_err(error::action)
    }

    /// Takes the slide off the stage: the camera sees the light alone.
    #[action(global_lock = false)]
    async fn unload(&self) -> Result<(), ActionError> {
        self.instrument()?.unload().map_err(error::action)?;
        self.sample.set(None)?;
        self.target.set(None)?;
        Ok(())
    }

    /// Shows `imperfection` now, as the device would.
    #[action(global_lock = false)]
    async fn inject(&self, imperfection: Imperfection) -> Result<(), ActionError> {
        let instrument = self.instrument()?;
        let fault = match imperfection {
            Imperfection::StageStall => VirtualStageFault::Stall,
            Imperfection::StageAlarm => VirtualStageFault::Alarm,
            Imperfection::StageLimit => VirtualStageFault::LimitHit,
            Imperfection::CameraStall => {
                virtual_device(instrument.virtual_camera(), "camera")?.stall(true);
                return Ok(());
            }
        };
        virtual_device(instrument.virtual_stage(), "stage")?.inject(fault);
        Ok(())
    }

    /// Clears the imperfections that last until cleared: the camera's stall. The stage's
    /// alarm and limit clear when it is homed.
    #[action(global_lock = false)]
    async fn clear(&self) -> Result<(), ActionError> {
        if let Some(camera) = self.instrument()?.virtual_camera() {
            camera.stall(false);
        }
        Ok(())
    }
}

/// The virtual `device`, `what` it is; refused, saying why, when it isn't the simulator's.
fn virtual_device<'a, T>(
    device: Option<&'a Arc<T>>,
    what: &str,
) -> Result<&'a Arc<T>, ActionError> {
    device.ok_or_else(|| {
        error::action(tetera_core::Error::invalid_argument(format!(
            "the {what} isn't the simulator's, so it shows no simulated fault"
        )))
    })
}

#[cfg(test)]
mod tests;
