//! A saved frame developed to be looked at (P4.08b, ADR-0042): what deep zoom shows of any
//! frame of any dataset.
//!
//! - **A raw frame** goes through the stock recipe `raw-to-colour`, with its dataset's own
//!   calibration.
//! - **What the calibration lacks is left out,** where a batch refuses the frame: to look at a
//!   frame is to see it as well as it can be shown. Without a master dark for its settings its
//!   dark isn't taken away, without a flat it isn't evened, and without colours it isn't
//!   balanced.
//! - **White** is the most its own bits hold, as the recipe is written for 12.
//! - **Any other frame** is as it is, 8 or 16 bits, grey or colour.

use crate::batch::{COLOUR_NODE, DARK, FLAT, frame_value};
use crate::masters::{self, Given};
use std::collections::BTreeMap;
use tetera_compute::Compute;
use tetera_core::frame::meta::FrameMeta;
use tetera_core::{Error, ErrorKind, Result};
use tetera_imaging::{Image, Mosaic};
use tetera_pipeline::{Context, Plan, Recipe, Registry, Value, recipe};
use tetera_store::calibration::{Calibrations, Masters};
use tetera_store::{DatasetSpec, Pixels, Region, Store};

/// The stock recipe a raw frame goes through.
pub const RECIPE: &str = "raw-to-colour";

/// What a frame is developed with.
#[derive(Clone, Copy)]
pub struct Darkroom<'a> {
    /// The saved datasets.
    pub store: &'a Store,
    /// The calibration sets that datasets name.
    pub calibrations: Option<&'a Calibrations>,
    /// The nodes the recipe uses.
    pub registry: &'a Registry,
    /// Where it runs.
    pub compute: &'a Compute,
}

/// Frame `index` of dataset `id`, developed: a plane for each channel.
pub fn develop(rig: Darkroom<'_>, id: &str, index: u64) -> Result<Region> {
    let reader = rig.store.read(id)?;
    if index >= reader.frames() {
        return Err(Error::not_found(format!(
            "dataset {id} has {} frames, from 0: there is no frame {index}",
            reader.frames()
        )));
    }
    let metadata = reader.metadata();
    let frame = frame_value(reader.read(index)?, &metadata.spec)?;
    let frame = match frame {
        Value::Raw(mosaic) => {
            let meta = metadata.frames.get(index as usize).cloned();
            coloured(rig, &metadata.spec, &meta.unwrap_or_default(), mosaic)?
        }
        other => other,
    };
    match frame {
        Value::U8(image) => Ok(region(image, Pixels::U8)),
        Value::U16(image) => Ok(region(image, Pixels::U16)),
        other => Err(Error::internal(format!("a frame developed as {other:?}"))),
    }
}

/// Raw `mosaic`, of `meta`, in colour, with as much of its dataset's calibration as there is.
fn coloured(
    rig: Darkroom<'_>,
    spec: &DatasetSpec,
    meta: &FrameMeta,
    mosaic: Mosaic,
) -> Result<Value> {
    let set = there(masters::named(rig.calibrations, spec))?.flatten();
    let masters = match (&set, rig.calibrations) {
        (Some(set), Some(calibrations)) => there(calibrations.masters(set))?,
        _ => None,
    };
    let mut recipe = recipe::stock()
        .into_iter()
        .find(|r| r.name == RECIPE)
        .ok_or_else(|| Error::internal(format!("no stock recipe `{RECIPE}`")))?;
    let given = Given::of(&recipe, None, "the viewer")?;
    let mut inputs = BTreeMap::new();
    for (master, one) in [
        (
            DARK,
            Given {
                flat: false,
                ..given.clone()
            },
        ),
        (
            FLAT,
            Given {
                dark: false,
                ..given.clone()
            },
        ),
    ] {
        if !has(masters.as_ref(), master, &one, &mut inputs, meta, &mosaic)? {
            without(&mut recipe, master);
        }
    }
    masters::colour_from(&mut recipe, set.as_ref());
    white_at(&mut recipe, (1 << mosaic.layout().significant_bits) - 1);
    inputs.insert(given.frames, Value::Raw(mosaic));
    let context = Context {
        compute: rig.compute,
    };
    let outputs = Plan::new(&recipe, rig.registry)?.run(&context, inputs)?;
    outputs
        .into_values()
        .next()
        .ok_or_else(|| Error::internal(format!("`{RECIPE}` gave nothing")))
}

/// What was asked for, or nothing if there is no such thing: any other error stays one.
fn there<T>(found: Result<T>) -> Result<Option<T>> {
    match found {
        Ok(found) => Ok(Some(found)),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// Puts `master` in `inputs` if `masters` has one for a frame of `meta`: whether it has.
fn has(
    masters: Option<&Masters>,
    master: &str,
    one: &Given,
    inputs: &mut BTreeMap<String, Value>,
    meta: &FrameMeta,
    mosaic: &Mosaic,
) -> Result<bool> {
    let Some(masters) = masters else {
        return Ok(false);
    };
    if master == FLAT && masters.flat.is_none() {
        return Ok(false);
    }
    if there(masters::given(inputs, masters, one, meta, mosaic.layout()))?.is_none() {
        return Ok(false);
    }
    // A flat of another size, which the recipe would refuse, isn't this frame's.
    let size = |m: &Mosaic| (m.layout().width, m.layout().height);
    let fits = matches!(inputs.get(master), Some(Value::Raw(m)) if size(m) == size(mosaic));
    if !fits {
        inputs.remove(master);
    }
    Ok(fits)
}

/// Takes the node fed `master` out of `recipe`: what took its output takes its frame.
fn without(recipe: &mut Recipe, master: &str) {
    recipe.inputs.remove(master);
    let Some(at) = recipe
        .nodes
        .iter()
        .position(|n| n.inputs.values().any(|from| from == master))
    else {
        return;
    };
    let gone = recipe.nodes.remove(at);
    let Some(frame) = gone.inputs.into_values().find(|from| from != master) else {
        return;
    };
    let gave = format!("{}.", gone.id);
    for from in recipe.nodes.iter_mut().flat_map(|n| n.inputs.values_mut()) {
        if from.starts_with(&gave) {
            from.clone_from(&frame);
        }
    }
}

/// Has each of `recipe`'s colour nodes show `white` as white.
fn white_at(recipe: &mut Recipe, white: u32) {
    for node in recipe.nodes.iter_mut().filter(|n| n.node == COLOUR_NODE) {
        for level in node.params["levels"].as_array_mut().into_iter().flatten() {
            level["white"] = white.into();
        }
    }
}

/// `image`'s planes, its channels no longer interleaved.
fn region<T: Copy>(image: Image<T>, pixels: impl Fn(Vec<T>) -> Pixels) -> Region {
    let (size, channels) = ([image.width(), image.height()], image.channels());
    let samples = image.into_data();
    let n = usize::from(channels);
    let planes = (0..n)
        .flat_map(|c| samples.iter().skip(c).step_by(n).copied())
        .collect();
    Region {
        size,
        channels,
        planes: pixels(planes),
    }
}

#[cfg(test)]
mod tests;
