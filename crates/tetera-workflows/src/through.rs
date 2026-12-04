//! A workflow's frames through recipes (P2.06a′, P3.02b): a frame it took, or one it read from
//! a saved dataset.
//!
//! - **What a recipe takes:** the raw frame, and its `dark` and `flat` if it asks for them. The
//!   calibration set gives those: the one in use for a frame taken, and the dataset's own for a
//!   frame read. The master dark is the one that matches the frame's mode, binning, gain and
//!   exposure.
//! - **The colour:** each `tetera.colour` node takes the set's white balance and matrix.
//! - **What it gives:** one image or frame, and any numbers. A table's numbers are named
//!   `output.name`.
//! - **Each recipe is planned once for each calibration set,** and each set's masters are read
//!   once a run.

use crate::masters::{self, Given};
use std::collections::BTreeMap;
use tetera_compute::Compute;
use tetera_core::frame::meta::FrameMeta;
use tetera_core::{Error, Result};
use tetera_pipeline::{Context, Plan, PortType, Recipe, Registry, Value};
use tetera_store::calibration::{CalibrationSet, Calibrations, Masters};

/// A recipe planned for a calibration set, and how its inputs are given.
struct Planned {
    given: Given,
    plan: Plan,
}

/// The recipes a run's frames go through.
pub(crate) struct Recipes<'a> {
    /// Finds a recipe by its name.
    find: &'a dyn Fn(&str) -> Result<Recipe>,
    registry: &'a Registry,
    compute: &'a Compute,
    /// The calibration sets, for the masters.
    calibrations: Option<&'a Calibrations>,
    /// Each recipe used, once for each set, by its key.
    plans: BTreeMap<String, Planned>,
    /// Each set's masters, by its objective and version.
    masters: BTreeMap<(String, u32), Masters>,
}

impl<'a> Recipes<'a> {
    pub(crate) fn new(
        find: &'a dyn Fn(&str) -> Result<Recipe>,
        registry: &'a Registry,
        compute: &'a Compute,
        calibrations: Option<&'a Calibrations>,
    ) -> Self {
        Self {
            find,
            registry,
            compute,
            calibrations,
            plans: BTreeMap::new(),
            masters: BTreeMap::new(),
        }
    }

    /// Plans recipe `name` for frames that `set` calibrates, if it can take them: its key.
    /// `whose` names the set in an error: "the calibration in use", say.
    pub(crate) fn plan(
        &mut self,
        name: &str,
        set: Option<&CalibrationSet>,
        whose: &str,
    ) -> Result<String> {
        let key = match set {
            Some(s) => format!("{name}, with {} version {}", s.objective, s.version),
            None => name.to_owned(),
        };
        if !self.plans.contains_key(&key) {
            let planned = planned(&(self.find)(name)?, self.registry, set, whose)?;
            if planned.given.masters() && self.calibrations.is_none() {
                return Err(Error::invalid_argument(
                    "a recipe that takes masters needs the calibration sets",
                ));
            }
            self.plans.insert(key.clone(), planned);
        }
        Ok(key)
    }

    /// How many recipes are planned, each once for each set.
    #[cfg(test)]
    pub(crate) fn planned(&self) -> usize {
        self.plans.len()
    }

    /// Raw `frame`, of `meta`, through the recipe that `key` names, planned for `set`: its
    /// image, and its numbers.
    pub(crate) fn run(
        &mut self,
        key: &str,
        frame: Value,
        meta: &FrameMeta,
        set: Option<&CalibrationSet>,
    ) -> Result<(Value, BTreeMap<String, f64>)> {
        let given = self.plans[key].given.clone();
        let mut inputs = BTreeMap::new();
        if let (Some(set), Some(calibrations), true) = (set, self.calibrations, given.masters()) {
            let id = (set.objective.clone(), set.version);
            if !self.masters.contains_key(&id) {
                self.masters.insert(id.clone(), calibrations.masters(set)?);
            }
            let Value::Raw(mosaic) = &frame else {
                return Err(Error::internal("a workflow's frame that isn't raw"));
            };
            masters::given(
                &mut inputs,
                &self.masters[&id],
                &given,
                meta,
                mosaic.layout(),
            )?;
        }
        inputs.insert(given.frames, frame);
        let context = Context {
            compute: self.compute,
        };
        let plan = &mut self.plans.get_mut(key).expect("planned before").plan;
        let outputs = plan.run(&context, inputs)?;
        let mut image = None;
        let mut numbers = BTreeMap::new();
        for (output, value) in outputs {
            match value {
                Value::Scalar(v) => {
                    numbers.insert(output, v);
                }
                Value::Table(table) => {
                    let named = table.into_iter().map(|(k, v)| (format!("{output}.{k}"), v));
                    numbers.extend(named);
                }
                value => image = Some(value),
            }
        }
        // JSON has no such number.
        if let Some((number, v)) = numbers.iter().find(|(_, v)| !v.is_finite()) {
            return Err(Error::internal(format!(
                "recipe `{key}` gave {v} as its number `{number}`"
            )));
        }
        let image =
            image.ok_or_else(|| Error::internal(format!("recipe `{key}` gave no image")))?;
        Ok((image, numbers))
    }
}

/// `recipe`, planned for frames that `set` calibrates, if it can take a workflow's frame.
fn planned(
    recipe: &Recipe,
    registry: &Registry,
    set: Option<&CalibrationSet>,
    whose: &str,
) -> Result<Planned> {
    let refused = || {
        Error::invalid_argument(format!(
            "recipe `{}` can't take a workflow's frame: such a recipe takes one raw frame, and may take its `dark` and `flat`; it gives one frame or image, and numbers",
            recipe.name
        ))
    };
    let given = Given::of(recipe, None, "a workflow").map_err(|_| refused())?;
    let mut recipe = recipe.clone();
    masters::colour_from(&mut recipe, set);
    let plan = Plan::new(&recipe, registry)?;
    let raw = plan
        .inputs()
        .any(|(name, t)| name == given.frames && *t == PortType::Raw);
    let images = plan
        .outputs()
        .filter(|(_, t)| matches!(t, PortType::Raw | PortType::Image { .. }))
        .count();
    let numbers = plan
        .outputs()
        .filter(|(_, t)| matches!(t, PortType::Scalar | PortType::Table))
        .count();
    if !raw || images != 1 || images + numbers != plan.outputs().count() {
        return Err(refused());
    }
    masters::has_masters(set, &given, whose)?;
    Ok(Planned { given, plan })
}
